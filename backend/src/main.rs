use axum::middleware;
use log::info;
use std::net::SocketAddr;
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

    authentication::user_agent::init();

    let pool = database::manager::init_connection_pool(&config.database_url);
    database::manager::run_pending_migrations(&pool);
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
