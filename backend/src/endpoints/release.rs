use axum::Json;
use axum::http::header;
use axum::response::IntoResponse;
use log::{error, info};
use shared::release::{Release, newer};
use std::time::Duration;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::config;
use crate::error::{ApiResult, AppError};

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(release))
        .routes(routes!(mac))
        .routes(routes!(mac_signature))
        .routes(routes!(linux))
        .routes(routes!(linux_signature))
        .routes(routes!(windows))
        .routes(routes!(windows_signature))
        .routes(routes!(download_mac))
        .routes(routes!(download_linux))
        .routes(routes!(download_windows))
}

#[utoipa::path(
    get,
    path = "/release",
    responses(
        (status = OK, description = "Version of the server, apps of an older version update to it, any website may read it", body = Release),
    )
)]
pub async fn release() -> impl IntoResponse {
    // The website shows the version, asked from the visitor's browser
    (
        [(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")],
        Json(Release {
            version: env!("CARGO_PKG_VERSION").to_string(),
        }),
    )
}

#[utoipa::path(
    get,
    path = "/release/mac",
    responses(
        (status = OK, description = "Zip archive of `Paceless.app` of the server's version", content_type = "application/zip"),
        (status = NOT_FOUND, description = "The archive is missing from the release directory"),
    )
)]
pub async fn mac() -> ApiResult<impl IntoResponse> {
    let archive = read(config::MAC_RELEASE_FILE).await?;

    Ok(([(header::CONTENT_TYPE, "application/zip")], archive))
}

#[utoipa::path(
    get,
    path = "/release/mac/signature",
    responses(
        (status = OK, description = "minisign signature of the archive of `/release/mac`, its trusted comment is `Paceless <version>`", content_type = "text/plain"),
        (status = NOT_FOUND, description = "The signature is missing from the release directory"),
    )
)]
pub async fn mac_signature() -> ApiResult<impl IntoResponse> {
    let signature = read(config::MAC_SIGNATURE_FILE).await?;

    Ok(([(header::CONTENT_TYPE, "text/plain")], signature))
}

#[utoipa::path(
    get,
    path = "/release/linux",
    responses(
        (status = OK, description = "Archive of the Linux app for x86_64 of the server's version", content_type = "application/gzip"),
        (status = NOT_FOUND, description = "The archive is missing from the release directory"),
    )
)]
pub async fn linux() -> ApiResult<impl IntoResponse> {
    let archive = read(config::LINUX_ARCHIVE_FILE).await?;

    Ok(([(header::CONTENT_TYPE, "application/gzip")], archive))
}

#[utoipa::path(
    get,
    path = "/release/linux/signature",
    responses(
        (status = OK, description = "minisign signature of the archive of `/release/linux`, its trusted comment is `Paceless <version>`", content_type = "text/plain"),
        (status = NOT_FOUND, description = "The signature is missing from the release directory"),
    )
)]
pub async fn linux_signature() -> ApiResult<impl IntoResponse> {
    let signature = read(config::LINUX_ARCHIVE_SIGNATURE_FILE).await?;

    Ok(([(header::CONTENT_TYPE, "text/plain")], signature))
}

#[utoipa::path(
    get,
    path = "/release/windows",
    responses(
        (status = OK, description = "Zip archive of the Windows app for x86_64 of the server's version", content_type = "application/zip"),
        (status = NOT_FOUND, description = "The archive is missing from the release directory"),
    )
)]
pub async fn windows() -> ApiResult<impl IntoResponse> {
    let archive = read(config::WINDOWS_ARCHIVE_FILE).await?;

    Ok(([(header::CONTENT_TYPE, "application/zip")], archive))
}

#[utoipa::path(
    get,
    path = "/release/windows/signature",
    responses(
        (status = OK, description = "minisign signature of the archive of `/release/windows`, its trusted comment is `Paceless <version>`", content_type = "text/plain"),
        (status = NOT_FOUND, description = "The signature is missing from the release directory"),
    )
)]
pub async fn windows_signature() -> ApiResult<impl IntoResponse> {
    let signature = read(config::WINDOWS_ARCHIVE_SIGNATURE_FILE).await?;

    Ok(([(header::CONTENT_TYPE, "text/plain")], signature))
}

#[utoipa::path(
    get,
    path = "/download/mac",
    responses(
        (status = OK, description = "Disk image of `Paceless.app` of the newest version in the release directory, an older one while the server's version is missing, for downloads from the website", content_type = "application/x-apple-diskimage"),
        (status = NOT_FOUND, description = "The release directory has no disk image"),
    )
)]
pub async fn download_mac() -> ApiResult<impl IntoResponse> {
    download(config::MAC_DISK_IMAGE_FILE, "application/x-apple-diskimage").await
}

#[utoipa::path(
    get,
    path = "/download/linux",
    responses(
        (status = OK, description = "Archive of the Linux app for x86_64 of the newest version in the release directory, an older one while the server's version is missing, for downloads from the website", content_type = "application/gzip"),
        (status = NOT_FOUND, description = "The release directory has no archive of the Linux app"),
    )
)]
pub async fn download_linux() -> ApiResult<impl IntoResponse> {
    download(config::LINUX_ARCHIVE_FILE, "application/gzip").await
}

#[utoipa::path(
    get,
    path = "/download/windows",
    responses(
        (status = OK, description = "Archive of the Windows app for x86_64 of the newest version in the release directory, an older one while the server's version is missing, for downloads from the website", content_type = "application/zip"),
        (status = NOT_FOUND, description = "The release directory has no archive of the Windows app"),
    )
)]
pub async fn download_windows() -> ApiResult<impl IntoResponse> {
    download(config::WINDOWS_ARCHIVE_FILE, "application/zip").await
}

/// Answers the release file `file` of the newest version in the release directory as an attachment
async fn download(file: &str, content_type: &str) -> ApiResult<impl IntoResponse + use<>> {
    let names = release_files().await?;

    let version = newest_version(&names, file).ok_or(AppError::NotFound)?;
    let name = file.replace(config::RELEASE_VERSION_KEY, &version);
    let content = tokio::fs::read(config::get().release_directory.join(&name)).await?;

    Ok((
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        content,
    ))
}

/// Names of the files in the release directory
async fn release_files() -> std::io::Result<Vec<String>> {
    let mut entries = tokio::fs::read_dir(&config::get().release_directory).await?;
    let mut names = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        names.extend(entry.file_name().into_string());
    }

    Ok(names)
}

/// `MAJOR.MINOR.PATCH` of `name` if it follows the release file name `file`
fn version<'a>(file: &str, name: &'a str) -> Option<&'a str> {
    let (prefix, suffix) = file
        .split_once(config::RELEASE_VERSION_KEY)
        .expect("Failed to find the version in the release file name");
    let version = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
    let parts: Vec<&str> = version.split('.').collect();

    (parts.len() == 3 && parts.iter().all(|part| part.parse::<u64>().is_ok())).then_some(version)
}

fn newest<'a>(versions: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    versions.fold(None, |newest, version| match newest {
        Some(newest) if !newer(version, newest) => Some(newest),
        _ => Some(version),
    })
}

/// The newest `MAJOR.MINOR.PATCH` of the release file `file` among the file `names`
fn newest_version(names: &[String], file: &str) -> Option<String> {
    newest(names.iter().filter_map(|name| version(file, name))).map(str::to_string)
}

/// Release files among `names` of versions older than `current`, except those of the newest
/// version, so at least one release stays
fn outdated<'a>(names: &'a [String], current: &str) -> Vec<&'a str> {
    let versioned: Vec<(&str, &str)> = names
        .iter()
        .filter_map(|name| {
            config::RELEASE_FILES
                .iter()
                .find_map(|file| version(file, name))
                .map(|version| (name.as_str(), version))
        })
        .collect();
    let newest = newest(versioned.iter().map(|(_, version)| *version));

    versioned
        .into_iter()
        .filter(|(_, version)| newer(current, version) && Some(*version) != newest)
        .map(|(name, _)| name)
        .collect()
}

/// Removes the files of releases older than the server's version from the release directory,
/// at the start and then every `RELEASE_CLEANUP_MINUTES`
pub async fn clean_up() {
    let mut interval =
        tokio::time::interval(Duration::from_secs(config::RELEASE_CLEANUP_MINUTES * 60));

    loop {
        interval.tick().await;
        if let Err(err) = remove_outdated().await {
            error!("Failed to clean up the release directory: {err}");
        }
    }
}

async fn remove_outdated() -> std::io::Result<()> {
    let names = release_files().await?;

    for name in outdated(&names, env!("CARGO_PKG_VERSION")) {
        tokio::fs::remove_file(config::get().release_directory.join(name)).await?;
        info!("Removed the outdated release file {name}");
    }

    Ok(())
}

/// Reads `file` of the server's version from the release directory
async fn read(file: &str) -> ApiResult<Vec<u8>> {
    let path = config::get()
        .release_directory
        .join(file.replace(config::RELEASE_VERSION_KEY, env!("CARGO_PKG_VERSION")));

    Ok(tokio::fs::read(&path).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn picks_the_newest_disk_image() {
        let names = names(&[
            "Paceless-0.9.0.dmg",
            "Paceless-0.10.0.dmg",
            "Paceless-0.10.0.dmg.minisig",
            "Paceless-0.11.0.zip",
        ]);

        assert_eq!(
            newest_version(&names, config::MAC_DISK_IMAGE_FILE),
            Some("0.10.0".to_string())
        );
    }

    #[test]
    fn picks_the_newest_archive_of_each_system() {
        let names = names(&[
            "Paceless-0.10.0.dmg",
            "Paceless-0.10.0.zip",
            "Paceless-0.9.0-linux-x86_64.tar.gz",
            "Paceless-0.10.0-linux-aarch64.tar.gz",
            "Paceless-0.10.0-windows-x86_64.zip",
        ]);

        assert_eq!(
            newest_version(&names, config::LINUX_ARCHIVE_FILE),
            Some("0.9.0".to_string())
        );
        assert_eq!(
            newest_version(&names, config::WINDOWS_ARCHIVE_FILE),
            Some("0.10.0".to_string())
        );
        // The Windows app's archive is no update archive of the Mac app
        assert_eq!(
            newest_version(&names, config::MAC_RELEASE_FILE),
            Some("0.10.0".to_string())
        );
    }

    #[test]
    fn removes_linux_and_windows_releases_older_than_the_server() {
        let names = names(&[
            "Paceless-0.7.4-linux-x86_64.tar.gz",
            "Paceless-0.7.4-linux-x86_64.tar.gz.minisig",
            "Paceless-0.7.4-windows-x86_64.zip",
            "Paceless-0.7.4-windows-x86_64.zip.minisig",
            "Paceless-0.8.0-linux-x86_64.tar.gz",
            "Paceless-0.8.0-windows-x86_64.zip",
        ]);

        assert_eq!(
            outdated(&names, "0.8.0"),
            [
                "Paceless-0.7.4-linux-x86_64.tar.gz",
                "Paceless-0.7.4-linux-x86_64.tar.gz.minisig",
                "Paceless-0.7.4-windows-x86_64.zip",
                "Paceless-0.7.4-windows-x86_64.zip.minisig",
            ]
        );
    }

    #[test]
    fn ignores_other_files() {
        let names = names(&["Paceless-latest.dmg", "Paceless-1.0.dmg", ".DS_Store"]);

        assert_eq!(newest_version(&names, config::MAC_DISK_IMAGE_FILE), None);
    }

    #[test]
    fn removes_releases_older_than_the_server() {
        let names = names(&[
            "Paceless-0.7.4.zip",
            "Paceless-0.7.4.zip.minisig",
            "Paceless-0.7.4.dmg",
            "Paceless-0.7.4.dmg.minisig",
            "Paceless-0.8.0.zip",
            "Paceless-0.8.0.dmg",
            "Paceless-0.9.0.dmg",
            ".DS_Store",
        ]);

        assert_eq!(
            outdated(&names, "0.8.0"),
            [
                "Paceless-0.7.4.zip",
                "Paceless-0.7.4.zip.minisig",
                "Paceless-0.7.4.dmg",
                "Paceless-0.7.4.dmg.minisig",
            ]
        );
    }

    #[test]
    fn keeps_the_newest_release() {
        let names = names(&[
            "Paceless-0.7.3.dmg",
            "Paceless-0.7.4.zip",
            "Paceless-0.7.4.dmg",
        ]);

        assert_eq!(outdated(&names, "0.8.0"), ["Paceless-0.7.3.dmg"]);
    }
}
