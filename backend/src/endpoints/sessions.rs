use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use shared::auth::Session;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use crate::app::{AppState, Db};
use crate::authentication::session::Auth;
use crate::database::manager;
use crate::error::ApiResult;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_sessions))
        .routes(routes!(delete_session))
}

#[utoipa::path(
    get,
    path = "/sessions",
    security(("access_token" = [])),
    responses(
        (status = OK, description = "Signed-in devices, most recently used first", body = Vec<Session>),
        (status = UNAUTHORIZED, description = "Invalid access token"),
    )
)]
pub async fn list_sessions(State(db): State<Db>, auth: Auth) -> ApiResult<Json<Vec<Session>>> {
    let sessions = db
        .run(move |conn| Ok(manager::sessions::list(conn, auth.user_id)?))
        .await?;

    Ok(Json(
        sessions
            .into_iter()
            .map(|session| session.into_response(auth.session_id))
            .collect(),
    ))
}

#[utoipa::path(
    delete,
    path = "/sessions/{id}",
    params(
        ("id" = Uuid, Path, description = "Session ID"),
    ),
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Session signed out"),
        (status = UNAUTHORIZED, description = "Invalid access token"),
        (status = NOT_FOUND, description = "No session with this ID"),
    )
)]
pub async fn delete_session(
    State(db): State<Db>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    db.run(move |conn| Ok(manager::sessions::delete(conn, id, auth.user_id)?))
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
