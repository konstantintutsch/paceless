use axum::Json;
use axum::http::header;
use axum::response::IntoResponse;
use shared::release::Release;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::config;
use crate::error::ApiResult;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(release))
        .routes(routes!(mac))
        .routes(routes!(mac_signature))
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

/// Reads `file` of the server's version from the release directory
async fn read(file: &str) -> ApiResult<Vec<u8>> {
    let path = config::get()
        .release_directory
        .join(file.replace(config::RELEASE_VERSION_KEY, env!("CARGO_PKG_VERSION")));

    Ok(tokio::fs::read(&path).await?)
}
