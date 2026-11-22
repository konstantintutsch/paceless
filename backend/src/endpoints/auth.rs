use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use chrono::{Duration, Utc};
use diesel::{Connection, PgConnection};
use shared::auth::{
    LoginRequest, PasswordResetConfirmation, PasswordResetRequest, RefreshRequest,
    RegisterConfirmation, RegisterRequest, Tokens,
};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::credentials_rate_limit;
use crate::app::{AppState, Db};
use crate::authentication::session::{self, Auth};
use crate::authentication::{credentials, totp};
use crate::database::manager;
use crate::error::{ApiResult, AppError};
use crate::models::password_resets::PasswordReset;
use crate::models::registrations::Registration;
use crate::models::users::{NewUser, User};
use crate::{config, mail};

pub fn router() -> OpenApiRouter<AppState> {
    let credentials = OpenApiRouter::new()
        .routes(routes!(register))
        .routes(routes!(confirm_registration))
        .routes(routes!(login))
        .routes(routes!(request_password_reset))
        .routes(routes!(confirm_password_reset));

    OpenApiRouter::new()
        .routes(routes!(refresh))
        .routes(routes!(logout))
        .merge(credentials_rate_limit(credentials))
}

#[utoipa::path(
    post,
    path = "/auth/register",
    request_body = RegisterRequest,
    responses(
        (status = NO_CONTENT, description = "Code sent to confirm the email address"),
        (status = BAD_REQUEST, description = "Invalid email address or too short password"),
        (status = CONFLICT, description = "An account with this email address exists"),
    )
)]
pub async fn register(
    State(db): State<Db>,
    Json(request): Json<RegisterRequest>,
) -> ApiResult<StatusCode> {
    let email = credentials::normalize_email(&request.email)?;
    credentials::check_password(&request.password)?;
    let code = credentials::random_code();
    let code_hash = credentials::hash_password(&code);

    let to = email.clone();
    db.run(move |conn| {
        if manager::users::by_email(conn, &email)?.is_some() {
            return Err(AppError::Conflict);
        }

        Ok(manager::registrations::create(
            conn,
            Registration {
                email,
                password_hash: credentials::hash_password(&request.password),
                code_hash,
                expires_at: Utc::now() + Duration::minutes(config::REGISTRATION_EXPIRE_MINUTES),
            },
        )?)
    })
    .await?;

    let body = config::REGISTRATION_BODY
        .replace(config::MAIL_CODE_KEY, &code)
        .replace(
            config::MAIL_MINUTES_KEY,
            &config::REGISTRATION_EXPIRE_MINUTES.to_string(),
        );
    mail::send(&to, config::REGISTRATION_SUBJECT, body).await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/auth/register/confirm",
    request_body = RegisterConfirmation,
    responses(
        (status = CREATED, description = "Account created and signed in", body = Tokens),
        (status = BAD_REQUEST, description = "Invalid email address"),
        (status = UNAUTHORIZED, description = "Wrong or expired code"),
        (status = CONFLICT, description = "An account with this email address exists"),
    )
)]
pub async fn confirm_registration(
    State(db): State<Db>,
    headers: HeaderMap,
    Json(request): Json<RegisterConfirmation>,
) -> ApiResult<(StatusCode, Json<Tokens>)> {
    let email = credentials::normalize_email(&request.email)?;

    let tokens = db
        .run(move |conn| {
            conn.transaction(|conn| {
                let registration = match manager::registrations::get(conn, &email) {
                    Err(diesel::result::Error::NotFound) => return Err(AppError::Unauthorized),
                    registration => registration?,
                };
                if !credentials::verify_password(&registration.code_hash, request.code.trim()) {
                    return Err(AppError::Unauthorized);
                }
                if manager::users::by_email(conn, &email)?.is_some() {
                    return Err(AppError::Conflict);
                }

                let user = manager::users::create(
                    conn,
                    NewUser {
                        email: registration.email,
                        password_hash: registration.password_hash,
                    },
                )?;
                manager::registrations::delete(conn, &email)?;

                session::create(conn, user.id, &headers)
            })
        })
        .await?;

    Ok((StatusCode::CREATED, Json(tokens)))
}

#[utoipa::path(
    post,
    path = "/auth/login",
    request_body = LoginRequest,
    responses(
        (status = OK, description = "Signed in", body = Tokens),
        (status = UNAUTHORIZED, description = "Wrong email address, password or code"),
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

            session::create(conn, user.id, &headers)
        })
        .await?;

    Ok(Json(tokens))
}

/// The user of a login, after checking the password and, if enabled, the two-factor
/// authentication code. `email` is the normalized address of the request.
pub fn check_login(conn: &mut PgConnection, email: &str, request: LoginRequest) -> ApiResult<User> {
    let user = manager::users::by_email(conn, email)?;
    let hash = user
        .as_ref()
        .map_or(credentials::dummy_hash(), |user| &user.password_hash);
    let valid = credentials::verify_password(hash, &request.password);
    let user = user.filter(|_| valid).ok_or(AppError::Unauthorized)?;

    if user.totp_enabled {
        let code = request.code.ok_or(AppError::PreconditionRequired)?;
        if !totp::verify(&user, &code) {
            return Err(AppError::Unauthorized);
        }
    }

    Ok(user)
}

#[utoipa::path(
    post,
    path = "/auth/refresh",
    request_body = RefreshRequest,
    responses(
        (status = OK, description = "New tokens, the refresh token was replaced", body = Tokens),
        (status = UNAUTHORIZED, description = "Unknown or expired refresh token"),
    )
)]
pub async fn refresh(
    State(db): State<Db>,
    Json(request): Json<RefreshRequest>,
) -> ApiResult<Json<Tokens>> {
    let tokens = db
        .run(move |conn| session::refresh(conn, &request.refresh_token))
        .await?;

    Ok(Json(tokens))
}

#[utoipa::path(
    post,
    path = "/auth/logout",
    security(("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Session signed out"),
        (status = UNAUTHORIZED, description = "Invalid access token"),
    )
)]
pub async fn logout(State(db): State<Db>, auth: Auth) -> ApiResult<StatusCode> {
    db.run(move |conn| {
        Ok(manager::sessions::delete(
            conn,
            auth.session_id,
            auth.user_id,
        )?)
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/auth/password-reset",
    request_body = PasswordResetRequest,
    responses(
        (status = NO_CONTENT, description = "Code sent if an account with this email address exists"),
        (status = BAD_REQUEST, description = "Invalid email address"),
    )
)]
pub async fn request_password_reset(
    State(db): State<Db>,
    Json(request): Json<PasswordResetRequest>,
) -> ApiResult<StatusCode> {
    let email = credentials::normalize_email(&request.email)?;
    let code = credentials::random_code();
    let code_hash = credentials::hash_password(&code);

    let user = db
        .run(move |conn| {
            let Some(user) = manager::users::by_email(conn, &email)? else {
                return Ok(None);
            };
            manager::password_resets::create(
                conn,
                PasswordReset {
                    user_id: user.id,
                    code_hash,
                    expires_at: Utc::now()
                        + Duration::minutes(config::PASSWORD_RESET_EXPIRE_MINUTES),
                },
            )?;

            Ok(Some(user))
        })
        .await?;

    if let Some(user) = user {
        let body = config::PASSWORD_RESET_BODY
            .replace(config::MAIL_CODE_KEY, &code)
            .replace(
                config::MAIL_MINUTES_KEY,
                &config::PASSWORD_RESET_EXPIRE_MINUTES.to_string(),
            );
        mail::send(&user.email, config::PASSWORD_RESET_SUBJECT, body).await?;
    }

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/auth/password-reset/confirm",
    request_body = PasswordResetConfirmation,
    responses(
        (status = NO_CONTENT, description = "Password set, all sessions signed out"),
        (status = BAD_REQUEST, description = "Invalid email address or too short password"),
        (status = UNAUTHORIZED, description = "Wrong or expired code"),
    )
)]
pub async fn confirm_password_reset(
    State(db): State<Db>,
    Json(request): Json<PasswordResetConfirmation>,
) -> ApiResult<StatusCode> {
    let email = credentials::normalize_email(&request.email)?;
    credentials::check_password(&request.password)?;

    db.run(move |conn| {
        conn.transaction(|conn| {
            let user = manager::users::by_email(conn, &email)?.ok_or(AppError::Unauthorized)?;
            let reset = match manager::password_resets::get(conn, user.id) {
                Err(diesel::result::Error::NotFound) => return Err(AppError::Unauthorized),
                reset => reset?,
            };
            if !credentials::verify_password(&reset.code_hash, request.code.trim()) {
                return Err(AppError::Unauthorized);
            }

            manager::users::set_password(
                conn,
                user.id,
                credentials::hash_password(&request.password),
            )?;
            manager::password_resets::delete(conn, user.id)?;
            manager::sessions::delete_others(conn, user.id, None)?;

            Ok(())
        })
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
