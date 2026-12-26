use chrono::NaiveDateTime;
use diesel::prelude::*;

use crate::database::schema::entries;
use crate::models::entries::Entry;

super::synced!(entries, Entry);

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

/// Ends every running entry but the newest when the next one started, as devices that did not know
/// of each other's entry both keep one running. Returns whether there were any.
pub fn end_overlapped(conn: &mut SqliteConnection) -> QueryResult<bool> {
    let running: Vec<Entry> = entries::table
        .filter(entries::deleted.eq(false))
        .filter(entries::ended_at.is_null())
        .order((entries::started_at, entries::id))
        .select(Entry::as_select())
        .load(conn)?;

    for pair in running.windows(2) {
        let mut entry = pair[0].clone();
        entry.ended_at = Some(pair[1].started_at);
        save(conn, entry)?;
    }

    Ok(running.len() > 1)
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
