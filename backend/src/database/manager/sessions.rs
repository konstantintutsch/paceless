use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema::sessions;
use crate::models::sessions::{NewSession, Session};

pub fn create(conn: &mut PgConnection, session: NewSession) -> QueryResult<Session> {
    diesel::insert_into(sessions::table)
        .values(session)
        .returning(Session::as_returning())
        .get_result(conn)
}

/// The unexpired session of a refresh token, its current one or the one replaced last
pub fn by_token_hash(conn: &mut PgConnection, hash: &str) -> QueryResult<Session> {
    sessions::table
        .filter(
            sessions::refresh_token_hash
                .eq(hash)
                .or(sessions::previous_token_hash.eq(hash)),
        )
        .filter(sessions::expires_at.gt(Utc::now()))
        .select(Session::as_select())
        .first(conn)
}

/// Replaces the refresh token `used` and extends the session
pub fn renew(
    conn: &mut PgConnection,
    id: Uuid,
    used: String,
    hash: String,
    expires_at: DateTime<Utc>,
) -> QueryResult<()> {
    diesel::update(sessions::table.find(id))
        .set((
            sessions::refresh_token_hash.eq(hash),
            sessions::previous_token_hash.eq(used),
            sessions::expires_at.eq(expires_at),
            sessions::last_used_at.eq(Utc::now()),
        ))
        .execute(conn)
        .map(|_| ())
}

/// Marks the session as used, `NotFound` once it was signed out or expired
pub fn touch(conn: &mut PgConnection, id: Uuid, user_id: Uuid) -> QueryResult<()> {
    diesel::update(sessions::table.find(id))
        .filter(sessions::user_id.eq(user_id))
        .filter(sessions::expires_at.gt(Utc::now()))
        .set(sessions::last_used_at.eq(Utc::now()))
        .execute(conn)
        .and_then(|rows| match rows {
            0 => Err(diesel::result::Error::NotFound),
            _ => Ok(()),
        })
}

pub fn list(conn: &mut PgConnection, user_id: Uuid) -> QueryResult<Vec<Session>> {
    sessions::table
        .filter(sessions::user_id.eq(user_id))
        .filter(sessions::expires_at.gt(Utc::now()))
        .order(sessions::last_used_at.desc())
        .select(Session::as_select())
        .load(conn)
}

pub fn delete(conn: &mut PgConnection, id: Uuid, user_id: Uuid) -> QueryResult<()> {
    diesel::delete(sessions::table.find(id))
        .filter(sessions::user_id.eq(user_id))
        .execute(conn)
        .and_then(|rows| match rows {
            0 => Err(diesel::result::Error::NotFound),
            _ => Ok(()),
        })
}

/// Signs out every session of the user but `keep`
pub fn delete_others(
    conn: &mut PgConnection,
    user_id: Uuid,
    keep: Option<Uuid>,
) -> QueryResult<()> {
    let sessions = sessions::table.filter(sessions::user_id.eq(user_id));

    match keep {
        Some(keep) => diesel::delete(sessions.filter(sessions::id.ne(keep))).execute(conn),
        None => diesel::delete(sessions).execute(conn),
    }
    .map(|_| ())
}
