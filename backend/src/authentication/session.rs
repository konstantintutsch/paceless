use axum::extract::{FromRef, FromRequestParts, OptionalFromRequestParts};
use axum::http::HeaderMap;
use axum::http::header::{AUTHORIZATION, USER_AGENT};
use axum::http::request::Parts;
use chrono::{Duration, Utc};
use diesel::PgConnection;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use shared::auth::Tokens;
use uuid::Uuid;

use super::{credentials, user_agent};
use crate::app::Db;
use crate::config;
use crate::database::manager;
use crate::error::{ApiResult, AppError};
use crate::models::sessions::NewSession;

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: Uuid,
    sid: Uuid,
    iat: i64,
    exp: i64,
}

/// Session of the user sending the request, from its bearer access token
#[derive(Clone, Copy)]
pub struct Auth {
    pub user_id: Uuid,
    pub session_id: Uuid,
}

impl<S> FromRequestParts<S> for Auth
where
    Db: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized)?;
        let key = DecodingKey::from_secret(config::get().jwt_secret.as_bytes())?;
        let claims = decode::<Claims>(token, &key, &Validation::default())
            .map_err(|_| AppError::Unauthorized)?
            .claims;
        let auth = Auth {
            user_id: claims.sub,
            session_id: claims.sid,
        };

        // a signed-out session ends at once, not when its access token expires
        Db::from_ref(state)
            .run(
                move |conn| match manager::sessions::touch(conn, auth.session_id, auth.user_id) {
                    Err(diesel::result::Error::NotFound) => Err(AppError::Unauthorized),
                    result => Ok(result?),
                },
            )
            .await?;

        Ok(auth)
    }
}

/// `Option<Auth>`: none without an access token, but an invalid one is still `Unauthorized`, so
/// the apps refresh it instead of acting signed out
impl<S> OptionalFromRequestParts<S> for Auth
where
    Db: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &S,
    ) -> Result<Option<Self>, Self::Rejection> {
        if !parts.headers.contains_key(AUTHORIZATION) {
            return Ok(None);
        }

        <Auth as FromRequestParts<S>>::from_request_parts(parts, state)
            .await
            .map(Some)
    }
}

/// Session of an admin sending the request, `Forbidden` for other users. Checked on every
/// request, so taking the admin role away takes effect at once.
#[derive(Clone, Copy)]
pub struct Admin(pub Auth);

impl<S> FromRequestParts<S> for Admin
where
    Db: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let auth = <Auth as FromRequestParts<S>>::from_request_parts(parts, state).await?;

        Db::from_ref(state)
            .run(
                move |conn| match manager::users::get(conn, auth.user_id)?.admin {
                    true => Ok(Admin(auth)),
                    false => Err(AppError::Forbidden),
                },
            )
            .await
    }
}

fn access_token(user_id: Uuid, session_id: Uuid) -> ApiResult<String> {
    let now = Utc::now();
    let claims = Claims {
        sub: user_id,
        sid: session_id,
        iat: now.timestamp(),
        exp: (now + Duration::minutes(config::ACCESS_TOKEN_EXPIRE_MINUTES)).timestamp(),
    };

    let key = EncodingKey::from_secret(config::get().jwt_secret.as_bytes())?;

    Ok(encode(&Header::default(), &claims, &key)?)
}

/// Signs in a new device of the user
pub fn create(conn: &mut PgConnection, user_id: Uuid, headers: &HeaderMap) -> ApiResult<Tokens> {
    let refresh_token = credentials::random_token();
    let (device, operating_system) = headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(user_agent::extract)
        .unwrap_or_default();

    let session = manager::sessions::create(
        conn,
        NewSession {
            user_id,
            refresh_token_hash: credentials::hash_token(&refresh_token),
            device,
            operating_system,
            expires_at: Utc::now() + Duration::days(config::SESSION_EXPIRE_DAYS),
        },
    )?;

    Ok(Tokens {
        access_token: access_token(user_id, session.id)?,
        refresh_token,
    })
}

/// Swaps a refresh token for new tokens. The old refresh token works until the new one is used, so
/// a device that never got the answer stays signed in.
pub fn refresh(conn: &mut PgConnection, refresh_token: &str) -> ApiResult<Tokens> {
    let used = credentials::hash_token(refresh_token);
    let session = match manager::sessions::by_token_hash(conn, &used) {
        Err(diesel::result::Error::NotFound) => return Err(AppError::Unauthorized),
        result => result?,
    };
    let refresh_token = credentials::random_token();

    manager::sessions::renew(
        conn,
        session.id,
        used,
        credentials::hash_token(&refresh_token),
        Utc::now() + Duration::days(config::SESSION_EXPIRE_DAYS),
    )?;

    Ok(Tokens {
        access_token: access_token(session.user_id, session.id)?,
        refresh_token,
    })
}
