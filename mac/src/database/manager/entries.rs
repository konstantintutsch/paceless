use chrono::NaiveDateTime;
use diesel::prelude::*;

use crate::database::schema::entries;
use crate::models::entries::Entry;

super::synced!(entries, Entry, task_id, started_at, ended_at);

/// The entry of the task being worked on
pub fn running(conn: &mut SqliteConnection) -> QueryResult<Option<Entry>> {
    entries::table
        .filter(entries::deleted.eq(false))
        .filter(entries::ended_at.is_null())
        .order(entries::started_at.desc())
        .select(Entry::as_select())
        .first(conn)
        .optional()
}

/// Entries started from `from` on, oldest first
pub fn since(conn: &mut SqliteConnection, from: NaiveDateTime) -> QueryResult<Vec<Entry>> {
    entries::table
        .filter(entries::deleted.eq(false))
        .filter(entries::started_at.ge(from))
        .order(entries::started_at)
        .select(Entry::as_select())
        .load(conn)
}

pub fn of_task(conn: &mut SqliteConnection, task_id: &str) -> QueryResult<Vec<Entry>> {
    entries::table
        .filter(entries::deleted.eq(false))
        .filter(entries::task_id.eq(task_id))
        .select(Entry::as_select())
        .load(conn)
}
