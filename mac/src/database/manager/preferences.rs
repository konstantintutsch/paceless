use diesel::prelude::*;

use crate::database::schema::preferences;

pub fn get(conn: &mut SqliteConnection, key: &str) -> QueryResult<Option<String>> {
    preferences::table
        .find(key)
        .select(preferences::value)
        .first(conn)
        .optional()
}

pub fn set(conn: &mut SqliteConnection, key: &str, value: &str) -> QueryResult<()> {
    diesel::replace_into(preferences::table)
        .values((preferences::key.eq(key), preferences::value.eq(value)))
        .execute(conn)
        .map(|_| ())
}

pub fn delete(conn: &mut SqliteConnection, key: &str) -> QueryResult<()> {
    diesel::delete(preferences::table.find(key))
        .execute(conn)
        .map(|_| ())
}
