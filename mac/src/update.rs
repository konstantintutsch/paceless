//! Updates the app to the version of the sync server once the server is newer

use minisign_verify::{PublicKey, Signature};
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
/// Signs the archives in `just dmg`, the app only installs archives signed with its key
const PUBLIC_KEY: &str = include_str!("../bundle/minisign.pub");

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

    let signature = agent
        .get(format!("{server}/release/mac/signature"))
        .call()
        .and_then(|mut response| response.body_mut().read_to_string())
        .map_err(|err| format!("get the signature of version {}: {err}", release.version))?;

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
    verify(PUBLIC_KEY, &archive, &signature, &release.version)?;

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
    fn decodes_public_key_of_updates() {
        PublicKey::decode(PUBLIC_KEY).expect("Failed to decode the public key of updates");
    }
}
