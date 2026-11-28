//! Account on the sync server, all optional

use chrono::Utc;
use qrcodegen::{QrCode, QrCodeEcc};
use shared::auth::{
    LoginRequest, PasswordChange, PasswordConfirmation, PasswordResetConfirmation,
    PasswordResetRequest, RegisterConfirmation, RegisterRequest, Session, Tokens, TotpCode,
    TotpSetup, User,
};
use shared::feedback::FeedbackRequest;
use slint::ComponentHandle;
use std::rc::Rc;

use crate::app::{App, model};
use crate::database::manager::{entries, goals, routines, tasks};
use crate::sync::{self, Client, DEFAULT_SERVER, EMAIL_KEY, Error, REFRESH_TOKEN_KEY, SERVER_KEY};
use crate::{Account, Device};

impl App {
    pub fn connect_account(self: &Rc<Self>) {
        let window = self.window();
        let account = window.global::<Account>();

        macro_rules! on {
            ($setter:ident, |$app:ident $(, $arg:ident)*| $body:expr) => {{
                let weak = Rc::downgrade(self);
                account.$setter(move |$($arg),*| {
                    let $app = weak.upgrade().expect("App has been dropped");
                    $body
                });
            }};
        }

        on!(on_sign_in, |app, email, password, code| {
            let request = LoginRequest {
                email: email.to_string(),
                password: password.to_string(),
                code: Some(code.trim().to_string()).filter(|code| !code.is_empty()),
            };
            let wrong = if request.code.is_some() { 7 } else { 1 };
            app.request(
                async move |client| {
                    let tokens: Tokens = client.public("POST", "/auth/login", &request).await?;
                    client.sign_in(tokens);
                    Ok(request.email)
                },
                |app, email| app.signed_in(&email),
                wrong,
            );
        });
        on!(on_register, |app, email, password| {
            let request = RegisterRequest {
                email: email.to_string(),
                password: password.to_string(),
            };
            app.request(
                async move |client| {
                    client
                        .public::<_, ()>("POST", "/auth/register", &request)
                        .await
                },
                |app, ()| app.window().global::<Account>().set_registration_sent(true),
                1,
            );
        });
        on!(on_confirm_registration, |app, email, code| {
            let request = RegisterConfirmation {
                email: email.to_string(),
                code: code.trim().to_string(),
            };
            app.request(
                async move |client| {
                    let tokens: Tokens = client
                        .public("POST", "/auth/register/confirm", &request)
                        .await?;
                    client.sign_in(tokens);
                    Ok(request.email)
                },
                |app, email| app.signed_in(&email),
                7,
            );
        });
        on!(on_sign_out, |app| {
            app.sync.run(async |client| {
                // the device signs out even when the server cannot be reached
                let _: Result<(), Error> = client.call::<(), _>("POST", "/auth/logout", None).await;
                client.sign_out();
                |app: &Rc<App>| app.signed_out(0)
            });
        });
        on!(on_request_reset, |app, email| {
            let request = PasswordResetRequest {
                email: email.to_string(),
            };
            app.request(
                async move |client| {
                    client
                        .public::<_, ()>("POST", "/auth/password-reset", &request)
                        .await
                },
                |app, ()| app.window().global::<Account>().set_reset_sent(true),
                1,
            );
        });
        on!(on_confirm_reset, |app, email, code, password| {
            let request = PasswordResetConfirmation {
                email: email.to_string(),
                code: code.trim().to_string(),
                password: password.to_string(),
            };
            app.request(
                async move |client| {
                    client
                        .public::<_, ()>("POST", "/auth/password-reset/confirm", &request)
                        .await?;
                    let login = LoginRequest {
                        email: request.email.clone(),
                        password: request.password,
                        code: None,
                    };
                    let tokens: Tokens = client.public("POST", "/auth/login", &login).await?;
                    client.sign_in(tokens);
                    Ok(request.email)
                },
                |app, email| app.signed_in(&email),
                7,
            );
        });
        on!(on_change_password, |app, current, password| {
            let request = PasswordChange {
                current: current.to_string(),
                password: password.to_string(),
            };
            app.request(
                async move |client| {
                    client
                        .call::<_, ()>("PUT", "/users/me/password", Some(&request))
                        .await
                },
                |app, ()| app.succeeded(),
                1,
            );
        });
        on!(on_totp_start, |app| {
            app.request(
                async |client| {
                    client
                        .call::<(), TotpSetup>("POST", "/users/me/totp", None)
                        .await
                },
                |app, setup| {
                    let qr = QrCode::encode_text(&setup.url, QrCodeEcc::Medium)
                        .expect("Failed to encode QR code");
                    let window = app.window();
                    let account = window.global::<Account>();
                    account.set_totp_secret(setup.secret.into());
                    account.set_totp_qr(qr_path(&qr).into());
                    account.set_totp_size(qr.size());
                },
                1,
            );
        });
        on!(on_totp_enable, |app, code| {
            let request = TotpCode {
                code: code.trim().to_string(),
            };
            app.request(
                async move |client| {
                    client
                        .call::<_, ()>("PUT", "/users/me/totp", Some(&request))
                        .await
                },
                |app, ()| {
                    let window = app.window();
                    let account = window.global::<Account>();
                    account.set_totp_enabled(true);
                    account.set_totp_secret("".into());
                    app.succeeded();
                },
                7,
            );
        });
        on!(on_totp_disable, |app, code| {
            let request = TotpCode {
                code: code.trim().to_string(),
            };
            app.request(
                async move |client| {
                    client
                        .call::<_, ()>("DELETE", "/users/me/totp", Some(&request))
                        .await
                },
                |app, ()| {
                    app.window().global::<Account>().set_totp_enabled(false);
                    app.succeeded();
                },
                7,
            );
        });
        on!(on_revoke, |app, id| {
            let path = format!("/sessions/{id}");
            app.request(
                async move |client| client.call::<(), ()>("DELETE", &path, None).await,
                |app, ()| app.load_account(),
                1,
            );
        });
        on!(on_delete_account, |app, password| {
            let request = PasswordConfirmation {
                password: password.to_string(),
            };
            app.request(
                async move |client| {
                    client
                        .call::<_, ()>("DELETE", "/users/me", Some(&request))
                        .await?;
                    client.sign_out();
                    Ok(())
                },
                |app, ()| app.signed_out(0),
                1,
            );
        });
        on!(on_send_feedback, |app, title, body, email| {
            // signed in, the feedback belongs to the account and has its email address
            let signed_in = app.preference(REFRESH_TOKEN_KEY).is_some();
            let request = FeedbackRequest {
                title: title.trim().to_string(),
                body: body.trim().to_string(),
                email: (!signed_in).then(|| email.trim().to_string()),
            };
            if request.title.is_empty()
                || request.body.is_empty()
                || request.email.as_ref().is_some_and(String::is_empty)
            {
                app.window().global::<Account>().set_error(8);
                return;
            }
            app.request(
                async move |client| {
                    match signed_in {
                        true => {
                            client
                                .call::<_, ()>("POST", "/feedback", Some(&request))
                                .await
                        }
                        false => client.public::<_, ()>("POST", "/feedback", &request).await,
                    }
                    // a too long title or body or an invalid email address, shown like an
                    // empty one instead of as invalid credentials
                    .map_err(|error| match error {
                        Error::Status(400) => Error::Status(401),
                        error => error,
                    })
                },
                |app, ()| app.succeeded(),
                8,
            );
        });
        on!(on_change_server, |app, server| {
            let server = server.trim().trim_end_matches('/');
            // the default is not stored, so the device follows the default of a new build
            app.set_preference(
                SERVER_KEY,
                Some(server).filter(|server| !server.is_empty() && *server != DEFAULT_SERVER),
            );
            let url = sync::url(&app.server());
            // queued before the requests of the account, which go to the new server
            app.sync.run(async move |client| {
                client.server = url;
                |_: &Rc<App>| {}
            });
        });
        on!(on_load, |app| app.load_account());
        on!(on_dismiss, |app| {
            let window = app.window();
            let account = window.global::<Account>();
            account.set_error(0);
            account.set_code_required(false);
            account.set_reset_sent(false);
            account.set_registration_sent(false);
        });
    }

    /// Runs a request of the account settings, showing failures there. `wrong` is the error
    /// shown for 401: wrong credentials or a wrong code.
    fn request<R: Send + 'static>(
        &self,
        job: impl AsyncFnOnce(&mut Client) -> Result<R, Error> + Send + 'static,
        done: impl FnOnce(&Rc<App>, R) + Send + 'static,
        wrong: i32,
    ) {
        let window = self.window();
        let account = window.global::<Account>();
        account.set_busy(true);
        account.set_error(0);

        self.sync.run(async move |client| {
            let result = job(client).await;

            move |app: &Rc<App>| {
                let window = app.window();
                let account = window.global::<Account>();
                account.set_busy(false);

                match result {
                    Ok(value) => done(app, value),
                    Err(Error::Unauthorized) => app.signed_out(6),
                    Err(Error::Status(428)) => account.set_code_required(true),
                    Err(error) => account.set_error(match error {
                        Error::Status(401) => wrong,
                        Error::Status(400) => 5,
                        Error::Status(409) => 4,
                        Error::Status(429) => 9,
                        Error::Network => 2,
                        _ => 3,
                    }),
                }
            }
        });
    }

    fn succeeded(&self) {
        let window = self.window();
        let account = window.global::<Account>();
        account.set_succeeded(account.get_succeeded() + 1);
    }

    /// Sync server chosen in the settings, `sync.example.com` or a full address
    pub fn server(&self) -> String {
        self.preference(SERVER_KEY)
            .unwrap_or_else(|| DEFAULT_SERVER.to_string())
    }

    /// Shows the stored account
    pub fn show_account(&self) {
        let window = self.window();
        let account = window.global::<Account>();
        let signed_in = self.preference(REFRESH_TOKEN_KEY).is_some();

        account.set_signed_in(signed_in);
        account.set_server(self.server().into());
        account.set_email(self.preference(EMAIL_KEY).unwrap_or_default().into());
        account.set_state(if signed_in { 2 } else { 0 });
    }

    fn signed_in(self: &Rc<Self>, email: &str) {
        self.set_preference(EMAIL_KEY, Some(email));
        sync::Sync::reset(self);
        // everything on this device goes to the account, merged with what it has
        self.db(|conn| {
            goals::mark_all_dirty(conn)?;
            tasks::mark_all_dirty(conn)?;
            entries::mark_all_dirty(conn)?;
            routines::mark_all_dirty(conn)
        });

        let window = self.window();

        let account = window.global::<Account>();
        account.set_code_required(false);
        account.set_reset_sent(false);
        account.set_registration_sent(false);
        self.show_account();
        self.sync.now(self);
        #[cfg(not(target_arch = "wasm32"))]
        self.update.check(self);
        self.load_account();
    }

    /// `error` explains why, 0 when the user signed out
    pub fn signed_out(&self, error: i32) {
        self.set_preference(REFRESH_TOKEN_KEY, None);
        sync::Sync::reset(self);

        let window = self.window();

        let account = window.global::<Account>();
        account.set_error(error);
        account.set_devices(model(Vec::new()));
        account.set_totp_enabled(false);
        account.set_totp_secret("".into());
        self.show_account();
    }

    fn load_account(&self) {
        self.request(
            async |client| {
                let user: User = client.call::<(), _>("GET", "/users/me", None).await?;
                let sessions: Vec<Session> = client.call::<(), _>("GET", "/sessions", None).await?;
                Ok((user, sessions))
            },
            |app, (user, sessions)| {
                let window = app.window();
                let account = window.global::<Account>();
                account.set_email(user.email.into());
                account.set_totp_enabled(user.totp_enabled);
                account.set_devices(model(
                    sessions
                        .into_iter()
                        .map(|session| Device {
                            id: session.id.to_string().into(),
                            name: [session.device, session.operating_system]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join(" · ")
                                .into(),
                            current: session.current,
                            minutes: (Utc::now() - session.last_used_at).num_minutes() as i32,
                        })
                        .collect(),
                ));
            },
            1,
        );
    }
}

/// Path commands drawing the dark modules, one unit each
fn qr_path(qr: &QrCode) -> String {
    let size = qr.size();

    (0..size)
        .flat_map(|y| (0..size).map(move |x| (x, y)))
        .filter(|(x, y)| qr.get_module(*x, *y))
        .map(|(x, y)| format!("M {x} {y} h 1 v 1 h -1 z "))
        .collect()
}
