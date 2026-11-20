use chrono::Utc;
use diesel::prelude::*;

use crate::database::schema::registrations;
use crate::models::registrations::Registration;

/// Stores the registration, replacing an earlier one of the email address, and forgets the
/// expired ones
pub fn create(conn: &mut PgConnection, registration: Registration) -> QueryResult<()> {
    diesel::delete(registrations::table.filter(registrations::expires_at.le(Utc::now())))
        .execute(conn)?;

    diesel::insert_into(registrations::table)
        .values(&registration)
        .on_conflict(registrations::email)
        .do_update()
        .set(&registration)
        .execute(conn)
        .map(|_| ())
}

/// The unexpired registration of the email address
pub fn get(conn: &mut PgConnection, email: &str) -> QueryResult<Registration> {
    registrations::table
        .find(email)
        .filter(registrations::expires_at.gt(Utc::now()))
        .select(Registration::as_select())
        .first(conn)
}

pub fn delete(conn: &mut PgConnection, email: &str) -> QueryResult<()> {
    diesel::delete(registrations::table.find(email))
        .execute(conn)
        .map(|_| ())
}
