use axum::http::{Method, header};
use axum::middleware;
use log::{info, warn};
use std::net::SocketAddr;
use tower_http::cors::CorsLayer;
use utoipa::Modify;
use utoipa_swagger_ui::SwaggerUi;

mod app;
mod authentication;
mod config;
mod database;
mod endpoints;
mod error;
mod mail;
mod models;

#[tokio::main]
async fn main() {
    env_logger::init();

    let config = config::init();
    let address = format!("{}:{}", config.host, config.port);
    if config.smtp_url.is_none() {
        warn!(
            "No {}: emails, including their codes, are logged instead of sent",
            config::SMTP_URL_KEY
        );
    }

    authentication::user_agent::init();

    let pool = database::manager::init_connection_pool(&config.database_url);
    database::manager::run_pending_migrations(&pool);
    authentication::totp::encrypt_plaintext_secrets(&pool);
    let state = app::AppState {
        db: app::Db::new(pool),
    };

    let (router, mut api) = endpoints::router()
        .layer(middleware::from_fn(error::log_errors))
        .split_for_parts();
    endpoints::AccessTokenModification.modify(&mut api);

    let router = match config.openapi {
        true => router.merge(SwaggerUi::new("/swaggerui").url("/openapi.json", api)),
        false => router,
    }
    .layer(
        CorsLayer::new()
            .allow_origin(config.web_origins.clone())
            .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
            .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]),
    )
    .with_state(state);

    tokio::spawn(endpoints::release::clean_up());

    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .unwrap_or_else(|err| panic!("Failed to listen on {address}: {err}"));

    info!("Serving on {address}");
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .expect("Failed to serve");
}
