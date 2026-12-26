//! Updates the app to the newest version on the website once the user agrees

use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

use crate::Updater;
use crate::app::{self, App};
use crate::sync;

const INTERVAL: Duration = Duration::from_secs(60 * 60);
/// Largest app archive downloaded
const ARCHIVE_LIMIT: u64 = 500 * 1024 * 1024;
/// Signs the archives in `just dmg` and `just cross`, the app only installs archives signed with its key
const PUBLIC_KEY: &str = include_str!("../bundle/minisign.pub");
/// Website whose `/releases/` holds the newest version, set by `PACELESS_WEBSITE` at build time
const WEBSITE: &str = env!("PACELESS_WEBSITE");
/// Archive of the app in `/releases/` of the website, with `{version}` replaced
#[cfg(target_os = "macos")]
const ARCHIVE: &str = "Paceless-{version}.zip";
#[cfg(target_os = "windows")]
const ARCHIVE: &str = "Paceless-{version}-windows-x86_64.zip";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const ARCHIVE: &str = "Paceless-{version}-linux-x86_64.tar.gz";
/// Executable in the archives of the Linux and Windows apps
#[cfg(target_os = "windows")]
const EXECUTABLE: &str = "paceless.exe";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const EXECUTABLE: &str = "paceless";

/// States of the update dialog, `Updater.state`
const CLOSED: i32 = 0;
const AVAILABLE: i32 = 1;
const DOWNLOADING: i32 = 2;
const INSTALLING: i32 = 3;
const FAILED: i32 = 4;

/// `/releases/release.json` of the website, written by each release once the archives are there
#[derive(Deserialize)]
struct Release {
    /// `MAJOR.MINOR.PATCH`
    version: String,
}

#[derive(Default)]
pub struct Update {
    /// A check or install is running on its own thread
    running: Cell<bool>,
    /// Version put off with Later, offered again at the next launch
    declined: RefCell<Option<String>>,
    /// The new version replaced the bundle or the executable, so the app opens it once it quits
    relaunch: Cell<Option<PathBuf>>,
    interval: slint::Timer,
}

impl Update {
    pub fn start(&self, app: &Rc<App>) {
        // The executable replaced by the last update, which Windows keeps while it runs
        #[cfg(target_os = "windows")]
        if let Some(executable) = installed() {
            let _ = std::fs::remove_file(executable.with_extension("exe.old"));
        }

        let window = app.window();
        let updater = window.global::<Updater>();
        let weak = Rc::downgrade(app);
        updater.on_install(move || {
            let app = weak.upgrade().expect("App has been dropped");
            app.update.install(&app);
        });
        let weak = Rc::downgrade(app);
        updater.on_dismiss(move || {
            let app = weak.upgrade().expect("App has been dropped");
            let window = app.window();
            let updater = window.global::<Updater>();
            if updater.get_state() == AVAILABLE {
                app.update
                    .declined
                    .replace(Some(updater.get_version().to_string()));
            }
            updater.set_state(CLOSED);
        });

        let weak = Rc::downgrade(app);
        self.interval
            .start(slint::TimerMode::Repeated, INTERVAL, move || {
                if let Some(app) = weak.upgrade() {
                    app.update.check(&app);
                }
            });

        self.check(app);
    }

    /// Asks the website for the newest version and offers it if it is newer
    pub fn check(&self, app: &App) {
        // `cargo run` has nothing to replace
        if installed().is_none() {
            return;
        }
        // The dialog is open
        if app.window().global::<Updater>().get_state() != CLOSED {
            return;
        }
        if self.running.replace(true) {
            return;
        }

        std::thread::spawn(move || {
            let result = newer();

            slint::invoke_from_event_loop(move || {
                app::with(|app| {
                    app.update.running.set(false);

                    match result {
                        Ok(Some(version)) => app.update.offer(app, version),
                        Ok(None) => {}
                        Err(error) => eprintln!("Update check failed: {error}"),
                    }
                })
            })
            .expect("Event loop has stopped");
        });
    }

    /// Asks whether to install `version`, unless it was put off
    fn offer(&self, app: &App, version: String) {
        if self.declined.borrow().as_ref() == Some(&version) {
            return;
        }

        let window = app.window();

        let updater = window.global::<Updater>();
        if updater.get_state() != CLOSED {
            return;
        }
        updater.set_version(version.into());
        updater.set_progress(0.);
        updater.set_error("".into());
        updater.set_state(AVAILABLE);
    }

    /// Installs the offered version, showing its progress in the dialog
    fn install(&self, app: &App) {
        let window = app.window();
        let updater = window.global::<Updater>();
        let Some(installed) = installed() else {
            updater.set_state(CLOSED);
            return;
        };
        if updater.get_state() != AVAILABLE || self.running.replace(true) {
            return;
        }
        let version = updater.get_version().to_string();
        updater.set_state(DOWNLOADING);

        std::thread::spawn(move || {
            let result = download(&version, |progress| {
                show(move |updater| updater.set_progress(progress))
            })
            .and_then(|archive| {
                show(|updater| updater.set_state(INSTALLING));
                replace(&installed, &version, archive)
            });

            slint::invoke_from_event_loop(move || {
                app::with(|app| {
                    app.update.running.set(false);

                    match result {
                        Ok(()) => {
                            app.update.relaunch.set(Some(installed));
                            slint::quit_event_loop().expect("Event loop has stopped");
                        }
                        Err(error) => {
                            eprintln!("Update failed: {error}");
                            let window = app.window();
                            let updater = window.global::<Updater>();
                            updater.set_error(error.into());
                            updater.set_state(FAILED);
                        }
                    }
                })
            })
            .expect("Event loop has stopped");
        });
    }

    /// Opens the new version after the event loop has stopped
    pub fn relaunch(&self) {
        let Some(installed) = self.relaunch.take() else {
            return;
        };

        // `open` returns once the new version has launched
        #[cfg(target_os = "macos")]
        {
            let status = Command::new("open")
                .arg("-n")
                .arg(&installed)
                .status()
                .unwrap_or_else(|err| panic!("Failed to open {}: {err}", installed.display()));
            assert!(
                status.success(),
                "Failed to open {}: {status}",
                installed.display()
            );
        }
        // The app quits right after, the new version outlives it
        #[cfg(not(target_os = "macos"))]
        #[allow(clippy::zombie_processes)]
        Command::new(&installed)
            .spawn()
            .unwrap_or_else(|err| panic!("Failed to open {}: {err}", installed.display()));
    }
}

/// Changes the dialog from the thread of an install
fn show(f: impl FnOnce(&Updater<'_>) + Send + 'static) {
    slint::invoke_from_event_loop(move || app::with(|app| f(&app.window().global::<Updater>())))
        .expect("Event loop has stopped");
}

/// `Paceless.app` the app runs from
#[cfg(target_os = "macos")]
fn installed() -> Option<PathBuf> {
    let executable = std::env::current_exe().expect("Failed to get the path of the app");
    // Paceless.app/Contents/MacOS/paceless
    let bundle = executable.ancestors().nth(3)?;

    (bundle.extension()? == "app").then(|| bundle.to_path_buf())
}

/// Executable the app runs from, only of release builds for x86_64, the architecture of the
/// website's archives
#[cfg(not(target_os = "macos"))]
fn installed() -> Option<PathBuf> {
    if cfg!(debug_assertions) || !cfg!(target_arch = "x86_64") {
        return None;
    }

    std::env::current_exe().ok()
}

/// Newest version on the website if it is newer than the app
fn newer() -> Result<Option<String>, String> {
    let release: Release = sync::agent(None)
        .get(format!("{WEBSITE}/releases/release.json"))
        .call()
        .and_then(|mut response| response.body_mut().read_json())
        .map_err(|err| format!("get the newest version from {WEBSITE}: {err}"))?;

    Ok(is_newer(&release.version, env!("CARGO_PKG_VERSION")).then_some(release.version))
}

/// Whether `version` comes after `current`, both `MAJOR.MINOR.PATCH`
fn is_newer(version: &str, current: &str) -> bool {
    parse(version) > parse(current)
}

/// `MAJOR.MINOR.PATCH`, none for anything else, which is never newer
fn parse(version: &str) -> Option<[u64; 3]> {
    let parts: Vec<u64> = version
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;

    parts.try_into().ok()
}

/// Downloads and verifies the archive of `version`, reporting the share downloaded from 0 to 1
fn download(version: &str, progress: impl Fn(f32)) -> Result<Vec<u8>, String> {
    let agent = sync::agent(None);
    let url = format!(
        "{WEBSITE}/releases/{}",
        ARCHIVE.replace("{version}", version)
    );

    let signature = agent
        .get(format!("{url}.minisig"))
        .call()
        .and_then(|mut response| response.body_mut().read_to_string())
        .map_err(|err| format!("get the signature of version {version}: {err}"))?;

    let mut response = agent
        .get(&url)
        .call()
        .map_err(|err| format!("download version {version}: {err}"))?;
    let total = response.body().content_length().filter(|&total| total > 0);
    let mut reader = response
        .body_mut()
        .with_config()
        .limit(ARCHIVE_LIMIT)
        .reader();

    let mut archive = Vec::new();
    let mut buffer = vec![0; 64 * 1024];
    // Reported in whole percent, so the dialog is not flooded
    let mut percent = 0;
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(format!("download version {version}: {err}")),
        };
        archive.extend_from_slice(&buffer[..read]);

        if let Some(total) = total {
            let downloaded = (archive.len() as u64 * 100 / total).min(100);
            if downloaded != percent {
                percent = downloaded;
                progress(percent as f32 / 100.);
            }
        }
    }
    verify(PUBLIC_KEY, &archive, &signature, version)?;

    Ok(archive)
}

/// Replaces `bundle` with the app in `archive`
#[cfg(target_os = "macos")]
fn replace(bundle: &Path, version: &str, archive: Vec<u8>) -> Result<(), String> {
    // next to the bundle, so the new bundle moves into place on the same volume
    let parent = bundle.parent().expect("The bundle is in a directory");
    let staging = parent.join(format!(".Paceless-{version}"));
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

    Ok(())
}

/// Replaces `executable` with the one in `archive`, which the running app keeps until it quits
#[cfg(not(target_os = "macos"))]
fn replace(executable: &Path, version: &str, archive: Vec<u8>) -> Result<(), String> {
    // next to the executable, so the new one moves into place on the same volume
    let parent = executable
        .parent()
        .expect("The executable is in a directory");
    let staging = parent.join(format!(".Paceless-{version}"));
    remove(&staging)?;
    std::fs::create_dir(&staging).map_err(|err| format!("create {}: {err}", staging.display()))?;

    let file = staging.join("Paceless.archive");
    std::fs::write(&file, archive).map_err(|err| format!("write {}: {err}", file.display()))?;
    let status = Command::new(tar())
        .arg("-x")
        .arg("-f")
        .arg(&file)
        .arg("-C")
        .arg(&staging)
        .status()
        .map_err(|err| format!("run tar: {err}"))?;
    if !status.success() {
        return Err(format!(
            "unpack {}: tar exited with {status}",
            file.display()
        ));
    }

    let new = staging.join(EXECUTABLE);
    // Windows can't replace a running executable, but move it away
    #[cfg(target_os = "windows")]
    {
        let old = executable.with_extension("exe.old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(executable, &old)
            .map_err(|err| format!("move {} away: {err}", executable.display()))?;
        std::fs::rename(&new, executable).map_err(|err| {
            // keep the running version in place
            let restored = std::fs::rename(&old, executable);
            format!(
                "move {} into place: {err}, restored: {restored:?}",
                new.display()
            )
        })?;
    }
    #[cfg(not(target_os = "windows"))]
    std::fs::rename(&new, executable)
        .map_err(|err| format!("move {} into place: {err}", new.display()))?;
    remove(&staging)?;

    Ok(())
}

/// tar of Windows 10 and newer, which also unpacks zip archives, not one of another program on the path
#[cfg(target_os = "windows")]
fn tar() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(
        || PathBuf::from("tar"),
        |root| PathBuf::from(root).join("System32").join("tar.exe"),
    )
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn tar() -> PathBuf {
    PathBuf::from("tar")
}

/// Checks that `archive` is signed with `key` as version `version`, so neither a forged archive
/// nor a signed archive of another version is installed
fn verify(key: &str, archive: &[u8], signature: &str, version: &str) -> Result<(), String> {
    let key = PublicKey::decode(key).expect("Failed to decode the public key of updates");
    let signature = Signature::decode(signature)
        .map_err(|err| format!("decode the signature of version {version}: {err}"))?;

    key.verify(archive, &signature, false)
        .map_err(|err| format!("verify version {version}: {err}"))?;

    let expected = trusted_comment(version);
    if signature.trusted_comment() != expected {
        return Err(format!(
            "verify version {version}: signed as {:?}, not {expected:?}",
            signature.trusted_comment()
        ));
    }

    Ok(())
}

/// Signed with the archive by `just dmg`
fn trusted_comment(version: &str) -> String {
    format!("Paceless {version}")
}

fn remove(directory: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(directory) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("remove {}: {err}", directory.display()))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "untrusted comment: minisign public key D682E621685A6DAA
RWSqbVpoIeaC1kZ99M0Wh01DmJEqu6ZF84DnH031SHqYTuJZWCmUy7Ea
";
    const OTHER_KEY: &str = "untrusted comment: minisign public key 4172F133B1F98314
RWQUg/mxM/FyQQ+WqCwRYRwFuuG243vtqIbeuIGlHJqo2oz9jRMkt15o
";
    /// `archive` signed with `KEY` by `minisign -S -t "Paceless 1.2.3"`
    const SIGNATURE: &str = "untrusted comment: signature from minisign secret key
RUSqbVpoIeaC1gz++/Fk/1gEEgVL/F4wK37Lkk0WhunILz6+EME0HWTZ9s3HypvWN2VJgkresZ87NROwnWpp51OAK+0x1MmS5Ak=
trusted comment: Paceless 1.2.3
TDeirJ9K0qQiTh4qOHypWfKjW5laTlMfOF5PrR0DJ7aqxeSUSUGbeLLyKhZSOVY/k5u46nBv2hGaiBLxBAaBDQ==
";

    #[test]
    fn accepts_signed_archive_of_the_version() {
        assert_eq!(verify(KEY, b"archive", SIGNATURE, "1.2.3"), Ok(()));
    }

    #[test]
    fn rejects_changed_archive() {
        assert!(verify(KEY, b"archivE", SIGNATURE, "1.2.3").is_err());
    }

    #[test]
    fn rejects_other_key() {
        assert!(verify(OTHER_KEY, b"archive", SIGNATURE, "1.2.3").is_err());
    }

    #[test]
    fn rejects_other_version() {
        assert!(verify(KEY, b"archive", SIGNATURE, "1.2.4").is_err());
    }

    #[test]
    fn rejects_changed_trusted_comment() {
        let signature = SIGNATURE.replace("Paceless 1.2.3", "Paceless 1.2.4");
        assert!(verify(KEY, b"archive", &signature, "1.2.4").is_err());
    }

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(is_newer("0.3.1", "0.3.0"));
    }

    #[test]
    fn same_older_or_invalid_version_is_not_newer() {
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("0.2.9", "0.3.0"));
        assert!(!is_newer("1.0", "0.3.0"));
    }

    #[test]
    fn decodes_public_key_of_updates() {
        PublicKey::decode(PUBLIC_KEY).expect("Failed to decode the public key of updates");
    }
}
