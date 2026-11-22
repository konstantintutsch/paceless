use serde::{Deserialize, Serialize};

#[cfg(feature = "openapi")]
use utoipa::ToSchema;

/// Feedback for the admins, from a signed-in user or from anyone with an email address
#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FeedbackRequest {
    pub title: String,
    pub body: String,
    /// Required when signed out, the email address of the account otherwise
    pub email: Option<String>,
}
