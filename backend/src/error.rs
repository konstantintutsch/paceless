//! Errors of request handlers. A handler returns `ApiResult<T>` and uses `?`: the `From`
//! implementations log the error with the source location of the `?` and pick the status code.

use log::{error, warn};
use std::panic::Location;

use axum::extract::Request;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Answered with its status code only, the apps only evaluate the status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppError {
    BadRequest,
    Unauthorized,
    /// Signed in, but not allowed to, e.g. a user who is no admin
    Forbidden,
    NotFound,
    Conflict,
    /// The login needs a two-factor authentication code
    PreconditionRequired,
    Internal,
}

pub type ApiResult<T> = Result<T, AppError>;

impl AppError {
    pub fn status(self) -> StatusCode {
        match self {
            AppError::BadRequest => StatusCode::BAD_REQUEST,
            AppError::Unauthorized => StatusCode::UNAUTHORIZED,
            AppError::Forbidden => StatusCode::FORBIDDEN,
            AppError::NotFound => StatusCode::NOT_FOUND,
            AppError::Conflict => StatusCode::CONFLICT,
            AppError::PreconditionRequired => StatusCode::PRECONDITION_REQUIRED,
            AppError::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        self.status().into_response()
    }
}

impl From<diesel::result::Error> for AppError {
    #[track_caller]
    fn from(error: diesel::result::Error) -> Self {
        match error {
            diesel::result::Error::NotFound => AppError::NotFound,
            _ => {
                error!("{}: {error}", Location::caller());
                AppError::Internal
            }
        }
    }
}

impl From<diesel::r2d2::PoolError> for AppError {
    #[track_caller]
    fn from(error: diesel::r2d2::PoolError) -> Self {
        error!("{}: get database connection: {error}", Location::caller());

        AppError::Internal
    }
}

impl From<tokio::task::JoinError> for AppError {
    #[track_caller]
    fn from(error: tokio::task::JoinError) -> Self {
        error!("{}: blocking task failed: {error}", Location::caller());

        AppError::Internal
    }
}

impl From<jsonwebtoken::errors::Error> for AppError {
    #[track_caller]
    fn from(error: jsonwebtoken::errors::Error) -> Self {
        error!("{}: access token: {error}", Location::caller());

        AppError::Internal
    }
}

impl From<lettre::transport::smtp::Error> for AppError {
    #[track_caller]
    fn from(error: lettre::transport::smtp::Error) -> Self {
        error!("{}: send email: {error}", Location::caller());

        AppError::Internal
    }
}

impl From<lettre::error::Error> for AppError {
    #[track_caller]
    fn from(error: lettre::error::Error) -> Self {
        error!("{}: build email: {error}", Location::caller());

        AppError::Internal
    }
}

impl From<std::io::Error> for AppError {
    #[track_caller]
    fn from(error: std::io::Error) -> Self {
        error!("{}: read file: {error}", Location::caller());

        match error.kind() {
            std::io::ErrorKind::NotFound => AppError::NotFound,
            _ => AppError::Internal,
        }
    }
}

/// Logs requests answered with an error status
pub async fn log_errors(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();

    let response = next.run(request).await;
    let status = response.status();

    if status.is_server_error() {
        error!("{method} {path} -> {status}");
    } else if status.is_client_error() {
        warn!("{method} {path} -> {status}");
    }

    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn not_found() -> ApiResult<()> {
        Err(diesel::result::Error::NotFound)?
    }

    fn database_failure() -> ApiResult<()> {
        Err(diesel::result::Error::BrokenTransactionManager)?
    }

    #[test]
    fn missing_records_are_not_found() {
        assert_eq!(not_found(), Err(AppError::NotFound));
    }

    #[test]
    fn database_failures_are_internal() {
        assert_eq!(database_failure(), Err(AppError::Internal));
    }
}
