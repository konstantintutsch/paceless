use chrono::Utc;
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema::password_resets;
use crate::models::password_resets::PasswordReset;

/// Stores the reset, replacing an earlier one of the user
pub fn create(conn: &mut PgConnection, reset: PasswordReset) -> QueryResult<()> {
    diesel::insert_into(password_resets::table)
        .values(&reset)
        .on_conflict(password_resets::user_id)
        .do_update()
        .set(&reset)
        .execute(conn)
        .map(|_| ())
}

/// The unexpired reset of the user
pub fn get(conn: &mut PgConnection, user_id: Uuid) -> QueryResult<PasswordReset> {
    password_resets::table
        .find(user_id)
        .filter(password_resets::expires_at.gt(Utc::now()))
        .select(PasswordReset::as_select())
        .first(conn)
}

pub fn delete(conn: &mut PgConnection, user_id: Uuid) -> QueryResult<()> {
    diesel::delete(password_resets::table.find(user_id))
        .execute(conn)
        .map(|_| ())
}
