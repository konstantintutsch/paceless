use axum::http::StatusCode;
use tower_governor::GovernorLayer;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::SmartIpKeyExtractor;
use utoipa::Modify;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::config;

pub mod admin;
pub mod auth;
pub mod release;
pub mod sessions;
pub mod sync;
pub mod users;

/// Routes of all endpoints, each module registers its own
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(health))
        .merge(admin::router())
        .merge(auth::router())
        .merge(release::router())
        .merge(sessions::router())
        .merge(sync::router())
        .merge(users::router())
}

/// Limits requests that check credentials per client IP, the reverse proxy forwards the IP
pub fn credentials_rate_limit<S: Clone + Send + Sync + 'static>(
    router: OpenApiRouter<S>,
) -> OpenApiRouter<S> {
    let config = GovernorConfigBuilder::default()
        .key_extractor(SmartIpKeyExtractor)
        .per_second(config::CREDENTIALS_RATE_LIMIT_REPLENISH_SECONDS)
        .burst_size(config::CREDENTIALS_RATE_LIMIT_SLOTS)
        .finish()
        .expect("Failed to build rate limiter configuration");

    router.layer(GovernorLayer::new(config))
}

pub struct AccessTokenModification;

impl Modify for AccessTokenModification {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "access_token",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
        }
    }
}

#[utoipa::path(
    get,
    path = "/health",
    responses(
        (status = OK, description = "Up and running"),
    )
)]
pub async fn health() -> StatusCode {
    StatusCode::OK
}
