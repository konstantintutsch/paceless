//! Endpoints that manage users, only open to users with `admin` set

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use shared::auth::{LoginRequest, Tokens};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::auth::check_login;
use super::credentials_rate_limit;
use crate::app::{AppState, Db};
use crate::authentication::credentials;
use crate::authentication::session::{self, Admin};
use crate::database::manager;
use crate::error::{ApiResult, AppError};
use crate::models::users::UserOverview;

pub fn router() -> OpenApiRouter<AppState> {
    let credentials = OpenApiRouter::new().routes(routes!(login));

    OpenApiRouter::new()
        .routes(routes!(list_users))
        .routes(routes!(delete_user))
        .routes(routes!(set_admin))
        .routes(routes!(sign_out_user))
        .routes(routes!(disable_user_totp))
        .merge(credentials_rate_limit(credentials))
}

/// User in the admin dashboard
#[derive(Serialize, ToSchema)]
pub struct AdminUser {
    pub id: Uuid,
    pub email: String,
    pub totp_enabled: bool,
    pub admin: bool,
    pub created_at: DateTime<Utc>,
    /// Signed-in devices
    pub sessions: i64,
    /// Last use of any of its devices, none without one
    pub last_used_at: Option<DateTime<Utc>>,
}

impl From<UserOverview> for AdminUser {
    fn from(user: UserOverview) -> Self {
        AdminUser {
            id: user.id,
            email: user.email,
            totp_enabled: user.totp_enabled,
            admin: user.admin,
            created_at: user.created_at,
            sessions: user.sessions,
            last_used_at: user.last_used_at,
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct AdminRole {
    pub admin: bool,
}

#[utoipa::path(
    post,
    path = "/admin/login",
    request_body = LoginRequest,
    responses(
        (status = OK, description = "Admin signed in", body = Tokens),
        (status = UNAUTHORIZED, description = "Wrong email address, password or code"),
        (status = FORBIDDEN, description = "The user is no admin"),
        (status = PRECONDITION_REQUIRED, description = "Two-factor authentication code required"),
    )
)]
pub async fn login(
    State(db): State<Db>,
    headers: HeaderMap,
    Json(request): Json<LoginRequest>,
) -> ApiResult<Json<Tokens>> {
    let email = credentials::normalize_email(&request.email)?;

    let tokens = db
        .run(move |conn| {
            let user = check_login(conn, &email, request)?;
            if !user.admin {
                return Err(AppError::Forbidden);
            }

            session::create(conn, user.id, &headers)
        })
        .await?;

    Ok(Json(tokens))
}

#[utoipa::path(
    get,
    path = "/admin/users",
    security(("access_token" = [])),
    responses(
        (status = OK, description = "All users, newest first", body = Vec<AdminUser>),
        (status = UNAUTHORIZED, description = "Invalid access token"),
        (status = FORBIDDEN, description = "The user is no admin"),
    )
)]
pub async fn list_users(State(db): State<Db>, _: Admin) -> ApiResult<Json<Vec<AdminUser>>> {
    let users = db
        .run(move |conn| Ok(manager::users::overview(conn)?))
        .await?;

    Ok(Json(users.into_iter().map(AdminUser::from).collect()))
}

#[utoipa::path(
    delete,
    path = "/admin/users/{id}",
    params(
        ("id" = Uuid, Path, description = "User ID"),
    ),
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Account and all synced data deleted"),
        (status = UNAUTHORIZED, description = "Invalid access token"),
        (status = FORBIDDEN, description = "The user is no admin"),
        (status = NOT_FOUND, description = "No user with this ID"),
        (status = CONFLICT, description = "Admins cannot delete themselves here"),
    )
)]
pub async fn delete_user(
    State(db): State<Db>,
    Admin(auth): Admin,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    if id == auth.user_id {
        return Err(AppError::Conflict);
    }

    db.run(move |conn| {
        let user = manager::users::get(conn, id)?;

        Ok(manager::users::delete(conn, user.id)?)
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/admin/users/{id}/admin",
    params(
        ("id" = Uuid, Path, description = "User ID"),
    ),
    request_body = AdminRole,
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Admin role granted or taken away"),
        (status = UNAUTHORIZED, description = "Invalid access token"),
        (status = FORBIDDEN, description = "The user is no admin"),
        (status = NOT_FOUND, description = "No user with this ID"),
        (status = CONFLICT, description = "Admins cannot take the role from themselves"),
    )
)]
pub async fn set_admin(
    State(db): State<Db>,
    Admin(auth): Admin,
    Path(id): Path<Uuid>,
    Json(request): Json<AdminRole>,
) -> ApiResult<StatusCode> {
    // so that at least one admin always stays
    if id == auth.user_id && !request.admin {
        return Err(AppError::Conflict);
    }

    db.run(move |conn| Ok(manager::users::set_admin(conn, id, request.admin)?))
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/admin/users/{id}/sessions",
    params(
        ("id" = Uuid, Path, description = "User ID"),
    ),
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "All devices of the user signed out, except the admin's own"),
        (status = UNAUTHORIZED, description = "Invalid access token"),
        (status = FORBIDDEN, description = "The user is no admin"),
        (status = NOT_FOUND, description = "No user with this ID"),
    )
)]
pub async fn sign_out_user(
    State(db): State<Db>,
    Admin(auth): Admin,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let keep = (id == auth.user_id).then_some(auth.session_id);

    db.run(move |conn| {
        let user = manager::users::get(conn, id)?;

        Ok(manager::sessions::delete_others(conn, user.id, keep)?)
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/admin/users/{id}/totp",
    params(
        ("id" = Uuid, Path, description = "User ID"),
    ),
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Two-factor authentication disabled, e.g. after the authenticator was lost"),
        (status = UNAUTHORIZED, description = "Invalid access token"),
        (status = FORBIDDEN, description = "The user is no admin"),
        (status = NOT_FOUND, description = "No user with this ID"),
    )
)]
pub async fn disable_user_totp(
    State(db): State<Db>,
    _: Admin,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    db.run(move |conn| {
        let user = manager::users::get(conn, id)?;

        Ok(manager::users::set_totp(conn, user.id, None, false)?)
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
