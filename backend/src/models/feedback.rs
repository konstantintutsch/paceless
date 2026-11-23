use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema;

#[derive(Insertable)]
#[diesel(table_name = schema::feedback)]
pub struct NewFeedback {
    pub user_id: Option<Uuid>,
    pub email: String,
    pub title: String,
    pub body: String,
}

/// Feedback in the admin dashboard, with the email address of its sender
#[derive(Queryable)]
pub struct FeedbackOverview {
    pub id: Uuid,
    pub email: String,
    /// Sent while signed in
    pub account: bool,
    pub title: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
    /// None while the feedback is new
    pub done_at: Option<DateTime<Utc>>,
}
