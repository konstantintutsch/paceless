use diesel::prelude::*;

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
        ))
        .load(conn)
}
