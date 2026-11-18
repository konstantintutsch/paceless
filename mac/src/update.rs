//! Updates the app to the version of the sync server once the server is newer

use shared::release::{self, Release};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use crate::app::{self, App};
use crate::sync::SERVER_KEY;

const INTERVAL: Duration = Duration::from_secs(60 * 60);
/// Largest app archive downloaded
const ARCHIVE_LIMIT: u64 = 500 * 1024 * 1024;

#[derive(Default)]
pub struct Update {
    /// A check or install is running on its own thread
    running: Cell<bool>,
    /// The new version replaced the bundle, so the app opens it once it quits
    relaunch: Cell<Option<PathBuf>>,
    interval: slint::Timer,
}

impl Update {
    pub fn start(&self, app: &Rc<App>) {
        let weak = Rc::downgrade(app);
        self.interval
            .start(slint::TimerMode::Repeated, INTERVAL, move || {
                if let Some(app) = weak.upgrade() {
                    app.update.check(&app);
                }
            });

        self.check(app);
    }

    /// Asks the server for its version and installs it if it is newer
    pub fn check(&self, app: &App) {
        let Some(server) = app.preference(SERVER_KEY) else {
            return;
        };
        // `cargo run` has no bundle to replace
        let Some(bundle) = bundle() else {
            return;
        };
        if self.running.replace(true) {
            return;
        }

        std::thread::spawn(move || {
            let result = install(&server, &bundle);

            slint::invoke_from_event_loop(move || {
                app::with(|app| {
                    app.update.running.set(false);

                    match result {
                        Ok(true) => {
                            app.update.relaunch.set(Some(bundle));
                            slint::quit_event_loop().expect("Event loop has stopped");
                        }
                        Ok(false) => {}
                        Err(error) => eprintln!("Update failed: {error}"),
                    }
                })
            })
            .expect("Event loop has stopped");
        });
    }

    /// Opens the new version after the event loop has stopped
    pub fn relaunch(&self) {
        if let Some(bundle) = self.relaunch.take() {
            // `open` returns once the new version has launched
            let status = Command::new("open")
                .arg("-n")
                .arg(&bundle)
                .status()
                .unwrap_or_else(|err| panic!("Failed to open {}: {err}", bundle.display()));
            assert!(
                status.success(),
                "Failed to open {}: {status}",
                bundle.display()
            );
        }
    }
}

/// `Paceless.app` the app runs from
fn bundle() -> Option<PathBuf> {
    let executable = std::env::current_exe().expect("Failed to get the path of the app");
    // Paceless.app/Contents/MacOS/paceless
    let bundle = executable.ancestors().nth(3)?;

    (bundle.extension()? == "app").then(|| bundle.to_path_buf())
}

/// Replaces `bundle` with the server's version if it is newer, true once replaced
fn install(server: &str, bundle: &Path) -> Result<bool, String> {
    let agent = ureq::Agent::new_with_defaults();

    let release: Release = agent
        .get(format!("{server}/release"))
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .map_err(|err| format!("get the version of {server}: {err}"))?;
    if !release::newer(&release.version, env!("CARGO_PKG_VERSION")) {
        return Ok(false);
    }

    let archive = agent
        .get(format!("{server}/release/mac"))
        .call()
        .and_then(|mut response| {
            response
                .body_mut()
                .with_config()
                .limit(ARCHIVE_LIMIT)
                .read_to_vec()
        })
        .map_err(|err| format!("download version {}: {err}", release.version))?;

    // next to the bundle, so the new bundle moves into place on the same volume
    let parent = bundle.parent().expect("The bundle is in a directory");
    let staging = parent.join(format!(".Paceless-{}", release.version));
    remove(&staging)?;
    std::fs::create_dir(&staging).map_err(|err| format!("create {}: {err}", staging.display()))?;

    let zip = staging.join("Paceless.zip");
    std::fs::write(&zip, archive).map_err(|err| format!("write {}: {err}", zip.display()))?;
    // ditto keeps the signature of the bundle
    let status = Command::new("ditto")
        .args(["-x", "-k"])
        .arg(&zip)
        .arg(&staging)
        .status()
        .map_err(|err| format!("run ditto: {err}"))?;
    if !status.success() {
        return Err(format!(
            "unpack {}: ditto exited with {status}",
            zip.display()
        ));
    }

    let new = staging.join("Paceless.app");
    let old = staging.join("Paceless-old.app");
    std::fs::rename(bundle, &old)
        .map_err(|err| format!("move {} away: {err}", bundle.display()))?;
    std::fs::rename(&new, bundle).map_err(|err| {
        // keep the running version in place
        let restored = std::fs::rename(&old, bundle);
        format!(
            "move {} into place: {err}, restored: {restored:?}",
            new.display()
        )
    })?;
    remove(&staging)?;

    Ok(true)
}

fn remove(directory: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(directory) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("remove {}: {err}", directory.display()))
        }
        _ => Ok(()),
    }
}
