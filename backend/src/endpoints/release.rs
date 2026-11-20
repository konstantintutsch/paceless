use axum::Json;
use axum::http::header;
use axum::response::IntoResponse;
use shared::release::{Release, newer};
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
        .routes(routes!(download_mac))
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
    path = "/download/mac",
    responses(
        (status = OK, description = "Disk image of `Paceless.app` of the newest version in the release directory, an older one while the server's version is missing, for downloads from the website", content_type = "application/x-apple-diskimage"),
        (status = NOT_FOUND, description = "The release directory has no disk image"),
    )
)]
pub async fn download_mac() -> ApiResult<impl IntoResponse> {
    let mut entries = tokio::fs::read_dir(&config::get().release_directory).await?;
    let mut names = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        names.extend(entry.file_name().into_string());
    }

    let version = newest_version(&names).ok_or(AppError::NotFound)?;
    let name = config::MAC_DISK_IMAGE_FILE.replace(config::RELEASE_VERSION_KEY, &version);
    let disk_image = tokio::fs::read(config::get().release_directory.join(&name)).await?;

    Ok((
        [
            (
                header::CONTENT_TYPE,
                "application/x-apple-diskimage".to_string(),
            ),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        disk_image,
    ))
}

/// The newest `MAJOR.MINOR.PATCH` of the Mac app's disk images among the file `names`
fn newest_version(names: &[String]) -> Option<String> {
    let (prefix, suffix) = config::MAC_DISK_IMAGE_FILE
        .split_once(config::RELEASE_VERSION_KEY)
        .expect("Failed to find the version in the release file name");

    names
        .iter()
        .filter_map(|name| name.strip_prefix(prefix)?.strip_suffix(suffix))
        .filter(|version| {
            let parts: Vec<&str> = version.split('.').collect();
            parts.len() == 3 && parts.iter().all(|part| part.parse::<u64>().is_ok())
        })
        .fold(None, |newest: Option<&str>, version| match newest {
            Some(newest) if !newer(version, newest) => Some(newest),
            _ => Some(version),
        })
        .map(str::to_string)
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

        assert_eq!(newest_version(&names), Some("0.10.0".to_string()));
    }

    #[test]
    fn ignores_other_files() {
        let names = names(&["Paceless-latest.dmg", "Paceless-1.0.dmg", ".DS_Store"]);

        assert_eq!(newest_version(&names), None);
    }
}
