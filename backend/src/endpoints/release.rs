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
}

#[utoipa::path(
    get,
    path = "/release",
    responses(
        (status = OK, description = "Version of the server, apps of an older version update to it", body = Release),
    )
)]
pub async fn release() -> Json<Release> {
    Json(Release {
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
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
    let path = config::get().release_directory.join(
        config::MAC_RELEASE_FILE.replace(config::RELEASE_VERSION_KEY, env!("CARGO_PKG_VERSION")),
    );
    let archive = tokio::fs::read(&path).await?;

    Ok(([(header::CONTENT_TYPE, "application/zip")], archive))
}
