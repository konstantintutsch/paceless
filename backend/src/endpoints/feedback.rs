use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use shared::feedback::FeedbackRequest;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::rate_limit;
use crate::app::{AppState, Db};
use crate::authentication::credentials;
use crate::authentication::session::Auth;
use crate::config;
use crate::database::manager;
use crate::error::{ApiResult, AppError};
use crate::models::feedback::NewFeedback;

pub fn router() -> OpenApiRouter<AppState> {
    rate_limit(
        OpenApiRouter::new().routes(routes!(send_feedback)),
        config::FEEDBACK_RATE_LIMIT_SLOTS,
        config::FEEDBACK_RATE_LIMIT_REPLENISH_SECONDS,
    )
}

#[utoipa::path(
    post,
    path = "/feedback",
    request_body = FeedbackRequest,
    security((), ("access_token" = [])),
    responses(
        (status = NO_CONTENT, description = "Feedback stored for the admins, with the account of a signed-in sender"),
        (status = BAD_REQUEST, description = "Empty or too long title or body, or a missing or invalid email address when signed out"),
        (status = UNAUTHORIZED, description = "Invalid access token"),
        (status = TOO_MANY_REQUESTS, description = "Too much feedback from this IP address"),
    )
)]
pub async fn send_feedback(
    State(db): State<Db>,
    auth: Option<Auth>,
    Json(request): Json<FeedbackRequest>,
) -> ApiResult<StatusCode> {
    let title = request.title.trim().to_string();
    let body = request.body.trim().to_string();
    if title.is_empty()
        || body.is_empty()
        || title.chars().count() > config::FEEDBACK_TITLE_MAX_LENGTH
        || body.chars().count() > config::FEEDBACK_BODY_MAX_LENGTH
    {
        return Err(AppError::BadRequest);
    }

    db.run(move |conn| {
        // the email address of a signed-in sender is the one of the account
        let (user_id, email) = match auth {
            Some(auth) => (
                Some(auth.user_id),
                manager::users::get(conn, auth.user_id)?.email,
            ),
            None => (
                None,
                credentials::normalize_email(request.email.as_deref().unwrap_or_default())?,
            ),
        };

        Ok(manager::feedback::create(
            conn,
            NewFeedback {
                user_id,
                email,
                title,
                body,
            },
        )?)
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
