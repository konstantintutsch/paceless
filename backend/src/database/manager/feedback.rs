use chrono::Utc;
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema::feedback;
use crate::models::feedback::{FeedbackOverview, NewFeedback};

pub fn create(conn: &mut PgConnection, feedback: NewFeedback) -> QueryResult<()> {
    diesel::insert_into(feedback::table)
        .values(feedback)
        .execute(conn)
        .map(|_| ())
}

/// All feedback, newest first
pub fn overview(conn: &mut PgConnection) -> QueryResult<Vec<FeedbackOverview>> {
    feedback::table
        .order(feedback::created_at.desc())
        .select((
            feedback::id,
            feedback::email,
            feedback::user_id.is_not_null(),
            feedback::title,
            feedback::body,
            feedback::created_at,
            feedback::done_at,
        ))
        .load(conn)
}

/// Marks the feedback as done now, or as new again
pub fn set_done(conn: &mut PgConnection, id: Uuid, done: bool) -> QueryResult<()> {
    let done_at = done.then(Utc::now);

    diesel::update(feedback::table.find(id))
        .set(feedback::done_at.eq(done_at))
        .execute(conn)
        .and_then(|rows| match rows {
            0 => Err(diesel::result::Error::NotFound),
            _ => Ok(()),
        })
}
