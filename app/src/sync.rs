//! Client of the sync server. Requests run one after another on a worker, so a rotated refresh
//! token is never used twice.

use chrono::{DateTime, Local, NaiveDate, Utc};
use serde::Serialize;
use serde::de::DeserializeOwned;
use shared::auth::{RefreshRequest, Tokens};
use shared::sync::{Changes, SyncRequest, SyncResponse};
use slint::ComponentHandle;
use std::cell::{Cell, OnceCell};
use std::pin::Pin;
use std::rc::Rc;
use std::time::Duration;

use crate::Account;
use crate::app::{self, App};
use crate::database::manager::{entries, goals, preferences, routines, tasks};

/// Waits this long after a change before syncing, so typing does not sync every task
const DEBOUNCE: Duration = Duration::from_secs(2);
const INTERVAL: Duration = Duration::from_secs(60);
/// Shared by all addresses of the server, so an unreachable one, e.g. a broken IPv6 route, does
/// not stall a request until the system gives up after minutes
#[cfg(not(target_arch = "wasm32"))]
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Of a whole request to the sync server, so one that stops answering does not block the requests
/// after it
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
/// Bytes of an answer, a device pulls everything the account has when it signs in
#[cfg(not(target_arch = "wasm32"))]
const RESPONSE_LIMIT: u64 = 64 * 1024 * 1024;

/// Sync server of devices that have not chosen one, set by `PACELESS_SERVER` at build time, empty
/// without one
pub const DEFAULT_SERVER: &str = env!("PACELESS_DEFAULT_SERVER");
pub const SERVER_KEY: &str = "server";
pub const EMAIL_KEY: &str = "email";
pub const REFRESH_TOKEN_KEY: &str = "refresh_token";
const CURSOR_KEY: &str = "cursor";
const SYNCED_AT_KEY: &str = "synced_at";

#[derive(Debug)]
pub enum Error {
    /// The session ended, the device has to sign in again
    Unauthorized,
    Status(u16),
    Network,
}

/// Address of `server`, `sync.example.com` becomes `https://sync.example.com`
pub fn url(server: &str) -> String {
    match server.contains("://") {
        true => server.to_string(),
        false => format!("https://{server}"),
    }
}

/// HTTP client for the sync server and the updates from the website, whose downloads may take
/// longer than any `timeout` of a whole request
#[cfg(not(target_arch = "wasm32"))]
pub fn agent(timeout: Option<Duration>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(timeout)
        .build()
        .new_agent()
}

pub struct Client {
    #[cfg(not(target_arch = "wasm32"))]
    agent: ureq::Agent,
    /// Address of the sync server, changed in the settings while signed out
    pub server: String,
    pub refresh_token: Option<String>,
    access_token: Option<String>,
}

type Reply = Box<dyn FnOnce(&Rc<App>) + Send>;
type Job =
    Box<dyn for<'a> FnOnce(&'a mut Client) -> Pin<Box<dyn Future<Output = Reply> + 'a>> + Send>;

/// Answer of a successful request, empty answers, e.g. 204, are read as `()`
fn decode<R: DeserializeOwned>(status: u16, text: &str) -> Result<R, Error> {
    serde_json::from_str(if text.is_empty() { "null" } else { text })
        .map_err(|_| Error::Status(status))
}

impl Client {
    #[cfg(not(target_arch = "wasm32"))]
    async fn send<B: Serialize, R: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&B>,
    ) -> Result<R, Error> {
        let mut request = ureq::http::Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.server))
            .header("User-Agent", user_agent());
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }

        let response = match body {
            Some(body) => self.agent.run(
                request
                    .header("Content-Type", "application/json")
                    .body(serde_json::to_vec(body).expect("Failed to serialize request"))
                    .expect("Failed to build request"),
            ),
            None => self
                .agent
                .run(request.body(()).expect("Failed to build request")),
        };

        match response {
            Ok(mut response) => {
                let text = response
                    .body_mut()
                    .with_config()
                    .limit(RESPONSE_LIMIT)
                    .read_to_string()
                    .map_err(|_| Error::Network)?;
                decode(response.status().as_u16(), &text)
            }
            Err(ureq::Error::StatusCode(status)) => Err(Error::Status(status)),
            Err(_) => Err(Error::Network),
        }
    }

    /// The browser sends its own `User-Agent`, the server names the device from it
    #[cfg(target_arch = "wasm32")]
    async fn send<B: Serialize, R: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&B>,
    ) -> Result<R, Error> {
        let mut request = gloo_net::http::RequestBuilder::new(&format!("{}{path}", self.server))
            .method(method.parse().expect("Invalid HTTP method"))
            .abort_signal(Some(&web_sys::AbortSignal::timeout_with_u32(
                REQUEST_TIMEOUT.as_millis() as u32,
            )));
        if let Some(token) = token {
            request = request.header("Authorization", &format!("Bearer {token}"));
        }

        let request = match body {
            Some(body) => request
                .header("Content-Type", "application/json")
                .body(serde_json::to_string(body).expect("Failed to serialize request")),
            None => request.build(),
        }
        .expect("Failed to build request");

        let response = request.send().await.map_err(|_| Error::Network)?;
        if !response.ok() {
            return Err(Error::Status(response.status()));
        }
        let text = response.text().await.map_err(|_| Error::Network)?;
        decode(response.status(), &text)
    }

    /// Request without an account
    pub async fn public<B: Serialize, R: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        body: &B,
    ) -> Result<R, Error> {
        self.send(method, path, None, Some(body)).await
    }

    /// Request of the signed-in account, refreshes the access token when needed
    pub async fn call<B: Serialize, R: DeserializeOwned>(
        &mut self,
        method: &str,
        path: &str,
        body: Option<&B>,
    ) -> Result<R, Error> {
        if self.access_token.is_none() {
            self.refresh().await?;
        }

        let result = match self
            .send(method, path, self.access_token.as_deref(), body)
            .await
        {
            Err(Error::Status(401)) => {
                self.refresh().await?;
                self.send(method, path, self.access_token.as_deref(), body)
                    .await
            }
            result => result,
        };

        match result {
            Err(Error::Status(401)) => {
                self.sign_out();
                Err(Error::Unauthorized)
            }
            result => result,
        }
    }

    async fn refresh(&mut self) -> Result<(), Error> {
        let refresh_token = self.refresh_token.clone().ok_or(Error::Unauthorized)?;

        match self
            .public("POST", "/auth/refresh", &RefreshRequest { refresh_token })
            .await
        {
            Ok(tokens) => {
                self.sign_in(tokens);
                Ok(())
            }
            Err(Error::Status(401)) => {
                self.sign_out();
                Err(Error::Unauthorized)
            }
            Err(error) => Err(error),
        }
    }

    pub fn sign_in(&mut self, tokens: Tokens) {
        self.access_token = Some(tokens.access_token);
        self.refresh_token = Some(tokens.refresh_token);
    }

    pub fn sign_out(&mut self) {
        self.access_token = None;
        self.refresh_token = None;
    }

    /// Runs `job`, also returning the refresh token if the job changed it
    async fn work(&mut self, job: Job) -> (Option<Option<String>>, Reply) {
        let before = self.refresh_token.clone();
        let reply = job(self).await;
        let token = (self.refresh_token != before).then(|| self.refresh_token.clone());

        (token, reply)
    }
}

/// Stores a changed refresh token and runs the reply of a job, on the UI thread
fn answer(app: &Rc<App>, token: Option<Option<String>>, reply: Reply) {
    if let Some(token) = token {
        app.set_preference(REFRESH_TOKEN_KEY, token.as_deref());
    }
    reply(app);
}

#[cfg(not(target_arch = "wasm32"))]
fn user_agent() -> String {
    // the server names the device of a session and its system from it, as in the user agents of
    // browsers on the system
    let system = if cfg!(target_os = "macos") {
        "Macintosh; Intel Mac OS X".to_string()
    } else if cfg!(target_os = "windows") {
        match std::env::consts::ARCH {
            "aarch64" => "Windows NT 10.0; ARM64".to_string(),
            _ => "Windows NT 10.0; Win64; x64".to_string(),
        }
    } else {
        format!("X11; Linux {}", std::env::consts::ARCH)
    };

    format!("Paceless/{} ({system})", env!("CARGO_PKG_VERSION"))
}

#[derive(Default)]
pub struct Sync {
    jobs: OnceCell<async_channel::Sender<Job>>,
    /// A sync is waiting for its answer
    running: Cell<bool>,
    /// Another sync was asked for while one was running
    again: Cell<bool>,
    /// Day the last finished sync started on
    day: Cell<Option<NaiveDate>>,
    soon: slint::Timer,
    interval: slint::Timer,
}

impl Sync {
    pub fn start(&self, app: &Rc<App>) {
        let (sender, receiver) = async_channel::unbounded::<Job>();
        let mut client = Client {
            #[cfg(not(target_arch = "wasm32"))]
            agent: agent(Some(REQUEST_TIMEOUT)),
            server: url(&app.server()),
            refresh_token: app.preference(REFRESH_TOKEN_KEY),
            access_token: None,
        };

        // requests block the thread, so they run on their own
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            while let Ok(job) = receiver.recv_blocking() {
                let (token, reply) = pollster::block_on(client.work(job));
                slint::invoke_from_event_loop(move || app::with(|app| answer(app, token, reply)))
                    .expect("Event loop has stopped");
            }
        });
        // the browser runs requests without blocking, on the UI thread
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            while let Ok(job) = receiver.recv().await {
                let (token, reply) = client.work(job).await;
                app::with(|app| answer(app, token, reply));
            }
        });
        if self.jobs.set(sender).is_err() {
            panic!("Sync has been started already");
        }

        let weak = Rc::downgrade(app);
        self.interval
            .start(slint::TimerMode::Repeated, INTERVAL, move || {
                if let Some(app) = weak.upgrade() {
                    app.sync.now(&app);
                }
            });

        app.show_account();
        self.now(app);
    }

    /// Runs `job` on the worker, then its reply on the UI thread
    pub fn run<R: FnOnce(&Rc<App>) + Send + 'static>(
        &self,
        job: impl AsyncFnOnce(&mut Client) -> R + Send + 'static,
    ) {
        let job: Job =
            Box::new(move |client| Box::pin(async move { Box::new(job(client).await) as Reply }));
        self.jobs
            .get()
            .expect("Sync has not been started")
            .try_send(job)
            .expect("Sync worker has stopped");
    }

    /// Syncs shortly, after more changes had the chance to come in
    pub fn soon(&self, app: &Rc<App>) {
        let weak = Rc::downgrade(app);
        self.soon
            .start(slint::TimerMode::SingleShot, DEBOUNCE, move || {
                if let Some(app) = weak.upgrade() {
                    app.sync.now(&app);
                }
            });
    }

    /// Pushes the local changes and pulls the ones of other devices
    pub fn now(&self, app: &Rc<App>) {
        if app.preference(REFRESH_TOKEN_KEY).is_none() {
            return;
        }
        if self.running.replace(true) {
            self.again.set(true);
            return;
        }
        app.window().global::<Account>().set_state(1);

        let day = Local::now().date_naive();
        let cursor = app.preference(CURSOR_KEY).map_or(0, |cursor| {
            cursor.parse().expect("Stored cursor is a number")
        });
        let pushed = app.db(|conn| {
            Ok((
                goals::dirty(conn)?,
                tasks::dirty(conn)?,
                entries::dirty(conn)?,
                routines::dirty(conn)?,
            ))
        });
        let request = SyncRequest {
            cursor,
            changes: Changes {
                goals: pushed.0.iter().cloned().map(Into::into).collect(),
                tasks: pushed.1.iter().cloned().map(Into::into).collect(),
                entries: pushed.2.iter().cloned().map(Into::into).collect(),
                routines: pushed.3.iter().cloned().map(Into::into).collect(),
            },
        };

        self.run(async move |client| {
            let result: Result<SyncResponse, Error> =
                client.call("POST", "/sync", Some(&request)).await;

            move |app: &Rc<App>| {
                app.sync.running.set(false);
                let settled = app.sync.day.replace(Some(day)) < Some(day);
                let window = app.window();
                let account = window.global::<Account>();

                match result {
                    Ok(response) => {
                        let changes = response.changes;
                        let ended = app.db(|conn| {
                            goals::clean(conn, &pushed.0)?;
                            tasks::clean(conn, &pushed.1)?;
                            entries::clean(conn, &pushed.2)?;
                            routines::clean(conn, &pushed.3)?;
                            goals::pull(conn, changes.goals)?;
                            tasks::pull(conn, changes.tasks)?;
                            entries::pull(conn, changes.entries)?;
                            routines::pull(conn, changes.routines)?;
                            preferences::set(conn, CURSOR_KEY, &response.cursor.to_string())?;
                            preferences::set(conn, SYNCED_AT_KEY, &Utc::now().to_rfc3339())?;
                            entries::end_overlapped(conn)
                        });
                        if ended {
                            app.sync.soon(app);
                        }
                        account.set_state(2);
                        app.refresh();
                    }
                    Err(Error::Unauthorized) => app.signed_out(6),
                    Err(error) => {
                        eprintln!("Sync failed: {error:?}");
                        account.set_state(3);
                        // offline, the day is prepared with what this device has
                        if settled {
                            app.refresh();
                        }
                    }
                }

                if app.sync.again.replace(false) {
                    app.sync.now(app);
                }
            }
        });
    }

    /// Whether today's tasks may be prepared. A signed-in device first pulls the changes of
    /// other devices, or it moves tasks completed elsewhere to today and its newer rows win.
    pub fn pulled(&self, app: &App, today: NaiveDate) -> bool {
        app.preference(REFRESH_TOKEN_KEY).is_none() || self.day.get() >= Some(today)
    }

    /// Updates the time since the last sync
    pub fn tick(&self, app: &App) {
        let minutes = app.preference(SYNCED_AT_KEY).map_or(-1, |time| {
            let time = DateTime::parse_from_rfc3339(&time).expect("Stored sync time is RFC 3339");
            (Utc::now() - time.with_timezone(&Utc)).num_minutes() as i32
        });

        app.window().global::<Account>().set_synced_minutes(minutes);
    }

    /// Forgets the sync state of the account, so the next account starts from scratch
    pub fn reset(app: &App) {
        app.set_preference(CURSOR_KEY, None);
        app.set_preference(SYNCED_AT_KEY, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_to_a_server_that_stops_answering_end() {
        // accepts connections, but never answers
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = Client {
            agent: agent(Some(Duration::from_millis(200))),
            server: format!("http://{}", server.local_addr().unwrap()),
            refresh_token: Some("token".to_string()),
            access_token: None,
        };

        let result = pollster::block_on(client.call::<(), ()>("GET", "/users/me", None));

        assert!(matches!(result, Err(Error::Network)));
        assert!(client.refresh_token.is_some());
    }
}
