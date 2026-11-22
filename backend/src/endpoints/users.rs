use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use diesel::Connection;
use shared::auth::{PasswordChange, PasswordConfirmation, TotpCode, TotpSetup, User};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::credentials_rate_limit;
use crate::app::{AppState, Db};
use crate::authentication::session::Auth;
use crate::authentication::{credentials, totp};
use crate::database::manager;
use crate::error::{ApiResult, AppError};

pub fn router() -> OpenApiRouter<AppState> {
    let credentials = OpenApiRouter::new()
        .routes(routes!(delete_me))
        .routes(routes!(change_password))
        .routes(routes!(enable_totp, disable_totp));

    OpenApiRouter::new()
        .routes(routes!(me))
        .routes(routes!(set_up_totp))
        .merge(credentials_rate_limit(credentials))
}

#[utoipa::path(
    get,
    path = "/users/me",
    security(("access_token" = [])),
    responses(
        (status = OK, description = "The signed-in user", body = User),
        (status = UNAUTHORIZED, description = "Invalid access token"),
    )
)]
pub async fn me(State(db): State<Db>, auth: Auth) -> ApiResult<Json<User>> {
    let user = db
        .run(move |conn| Ok(manager::users::get(conn, auth.user_id)?))
        .await?;

    Ok(Json(user.into()))
}

#[utoipa::path(
    delete,
    path = "/users/me",
    request_body = PasswordConfirmation,
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Account and all synced data deleted"),
        (status = UNAUTHORIZED, description = "Invalid access token or wrong password"),
    )
)]
pub async fn delete_me(
    State(db): State<Db>,
    auth: Auth,
    Json(request): Json<PasswordConfirmation>,
) -> ApiResult<StatusCode> {
    db.run(move |conn| {
        let user = manager::users::get(conn, auth.user_id)?;
        if !credentials::verify_password(&user.password_hash, &request.password) {
            return Err(AppError::Unauthorized);
        }

        Ok(manager::users::delete(conn, user.id)?)
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/users/me/password",
    request_body = PasswordChange,
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Password changed, other sessions signed out"),
        (status = BAD_REQUEST, description = "Too short password"),
        (status = UNAUTHORIZED, description = "Invalid access token or wrong current password"),
    )
)]
pub async fn change_password(
    State(db): State<Db>,
    auth: Auth,
    Json(request): Json<PasswordChange>,
) -> ApiResult<StatusCode> {
    credentials::check_password(&request.password)?;

    db.run(move |conn| {
        conn.transaction(|conn| {
            let user = manager::users::get(conn, auth.user_id)?;
            if !credentials::verify_password(&user.password_hash, &request.current) {
                return Err(AppError::Unauthorized);
            }

            manager::users::set_password(
                conn,
                user.id,
                credentials::hash_password(&request.password),
            )?;
            manager::sessions::delete_others(conn, user.id, Some(auth.session_id))?;

            Ok(())
        })
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/users/me/totp",
    security(("access_token" = [])),
    responses(
        (status = OK, description = "New secret, enabled once a code of it is confirmed", body = TotpSetup),
        (status = UNAUTHORIZED, description = "Invalid access token"),
        (status = CONFLICT, description = "Two-factor authentication is enabled already"),
    )
)]
pub async fn set_up_totp(State(db): State<Db>, auth: Auth) -> ApiResult<Json<TotpSetup>> {
    let setup = db
        .run(move |conn| {
            let user = manager::users::get(conn, auth.user_id)?;
            if user.totp_enabled {
                return Err(AppError::Conflict);
            }
            let (secret, url) = totp::generate(&user.email);
            manager::users::set_totp(conn, user.id, Some(totp::encrypt(&secret)), false)?;

            Ok(TotpSetup { secret, url })
        })
        .await?;

    Ok(Json(setup))
}

#[utoipa::path(
    put,
    path = "/users/me/totp",
    request_body = TotpCode,
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Two-factor authentication enabled"),
        (status = UNAUTHORIZED, description = "Invalid access token or wrong code"),
    )
)]
pub async fn enable_totp(
    State(db): State<Db>,
    auth: Auth,
    Json(request): Json<TotpCode>,
) -> ApiResult<StatusCode> {
    db.run(move |conn| {
        let user = manager::users::get(conn, auth.user_id)?;
        if !totp::verify(&user, &request.code) {
            return Err(AppError::Unauthorized);
        }

        Ok(manager::users::set_totp(
            conn,
            user.id,
            user.totp_secret,
            true,
        )?)
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/users/me/totp",
    request_body = TotpCode,
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Two-factor authentication disabled"),
        (status = UNAUTHORIZED, description = "Invalid access token or wrong code"),
    )
)]
pub async fn disable_totp(
    State(db): State<Db>,
    auth: Auth,
    Json(request): Json<TotpCode>,
) -> ApiResult<StatusCode> {
    db.run(move |conn| {
        let user = manager::users::get(conn, auth.user_id)?;
        if !user.totp_enabled || !totp::verify(&user, &request.code) {
            return Err(AppError::Unauthorized);
        }

        Ok(manager::users::set_totp(conn, user.id, None, false)?)
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
