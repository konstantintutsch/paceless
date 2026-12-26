use chrono::{NaiveDateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema;

#[derive(Clone, Queryable, Selectable, Insertable)]
#[diesel(table_name = schema::entries)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct Entry {
    pub id: String,
    pub task_id: String,
    pub started_at: NaiveDateTime,
    pub ended_at: Option<NaiveDateTime>,
    pub updated_at: NaiveDateTime,
    pub deleted: bool,
    pub dirty: bool,
    /// When each field changed last, as JSON
    pub changed_at: String,
}

impl Entry {
    /// Starts working on the task now
    pub fn start(task_id: String) -> Self {
        let now = Utc::now().naive_utc();

        Entry {
            id: Uuid::new_v4().to_string(),
            task_id,
            started_at: now,
            ended_at: None,
            updated_at: now,
            deleted: false,
            dirty: true,
            changed_at: "{}".to_string(),
        }
    }

    /// Seconds worked, up to `now` while running
    pub fn seconds(&self, now: NaiveDateTime) -> i64 {
        (self.ended_at.unwrap_or(now) - self.started_at)
            .num_seconds()
            .max(0)
    }
}

impl From<Entry> for shared::sync::Entry {
    fn from(entry: Entry) -> Self {
        shared::sync::Entry {
            id: entry.id.parse().expect("Stored IDs are UUIDs"),
            task_id: entry.task_id.parse().expect("Stored IDs are UUIDs"),
            started_at: entry.started_at.and_utc(),
            ended_at: entry.ended_at.map(|time| time.and_utc()),
            updated_at: entry.updated_at.and_utc(),
            deleted: entry.deleted,
            changed_at: super::read_changed_at(&entry.changed_at),
        }
    }
}

impl From<shared::sync::Entry> for Entry {
    fn from(entry: shared::sync::Entry) -> Self {
        Entry {
            id: entry.id.to_string(),
            task_id: entry.task_id.to_string(),
            started_at: entry.started_at.naive_utc(),
            ended_at: entry.ended_at.map(|time| time.naive_utc()),
            updated_at: entry.updated_at.naive_utc(),
            deleted: entry.deleted,
            dirty: false,
            changed_at: super::write_changed_at(&entry.changed_at),
        }
    }
}
