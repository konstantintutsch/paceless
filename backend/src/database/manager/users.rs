use chrono::Utc;
use diesel::dsl::{count, max};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema::{sessions, users};
use crate::models::users::{NewUser, User, UserOverview};

pub fn create(conn: &mut PgConnection, user: NewUser) -> QueryResult<User> {
    diesel::insert_into(users::table)
        .values(user)
        .returning(User::as_returning())
        .get_result(conn)
}

pub fn get(conn: &mut PgConnection, id: Uuid) -> QueryResult<User> {
    users::table.find(id).select(User::as_select()).first(conn)
}

pub fn by_email(conn: &mut PgConnection, email: &str) -> QueryResult<Option<User>> {
    users::table
        .filter(users::email.eq(email))
        .select(User::as_select())
        .first(conn)
        .optional()
}

/// All users with their unexpired sessions, newest first
pub fn overview(conn: &mut PgConnection) -> QueryResult<Vec<UserOverview>> {
    users::table
        .left_join(
            sessions::table.on(sessions::user_id
                .eq(users::id)
                .and(sessions::expires_at.gt(Utc::now()))),
        )
        .group_by(users::id)
        .order(users::created_at.desc())
        .select((
            users::id,
            users::email,
            users::totp_enabled,
            users::admin,
            users::created_at,
            count(sessions::id.nullable()),
            max(sessions::last_used_at.nullable()),
        ))
        .load(conn)
}

pub fn set_admin(conn: &mut PgConnection, id: Uuid, admin: bool) -> QueryResult<()> {
    diesel::update(users::table.find(id))
        .set(users::admin.eq(admin))
        .execute(conn)
        .and_then(|rows| match rows {
            0 => Err(diesel::result::Error::NotFound),
            _ => Ok(()),
        })
}

/// Locks the user until the transaction ends, so syncs of the user run one after another
pub fn lock(conn: &mut PgConnection, id: Uuid) -> QueryResult<()> {
    users::table
        .find(id)
        .select(users::id)
        .for_update()
        .first::<Uuid>(conn)
        .map(|_| ())
}

pub fn set_password(conn: &mut PgConnection, id: Uuid, hash: String) -> QueryResult<()> {
    diesel::update(users::table.find(id))
        .set(users::password_hash.eq(hash))
        .execute(conn)
        .map(|_| ())
}

pub fn set_totp(
    conn: &mut PgConnection,
    id: Uuid,
    secret: Option<String>,
    enabled: bool,
) -> QueryResult<()> {
    diesel::update(users::table.find(id))
        .set((
            users::totp_secret.eq(secret),
            users::totp_enabled.eq(enabled),
        ))
        .execute(conn)
        .map(|_| ())
}

/// IDs and stored TOTP secrets of the users that have one
pub fn totp_secrets(conn: &mut PgConnection) -> QueryResult<Vec<(Uuid, String)>> {
    users::table
        .filter(users::totp_secret.is_not_null())
        .select((users::id, users::totp_secret.assume_not_null()))
        .load(conn)
}

pub fn set_totp_secret(conn: &mut PgConnection, id: Uuid, secret: String) -> QueryResult<()> {
    diesel::update(users::table.find(id))
        .set(users::totp_secret.eq(secret))
        .execute(conn)
        .map(|_| ())
}

pub fn delete(conn: &mut PgConnection, id: Uuid) -> QueryResult<()> {
    diesel::delete(users::table.find(id))
        .execute(conn)
        .map(|_| ())
}
