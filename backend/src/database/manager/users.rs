use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema::users;
use crate::models::users::{NewUser, User};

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

pub fn delete(conn: &mut PgConnection, id: Uuid) -> QueryResult<()> {
    diesel::delete(users::table.find(id))
        .execute(conn)
        .map(|_| ())
}
