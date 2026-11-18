use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema;

#[derive(Queryable, Selectable, Insertable)]
#[diesel(table_name = schema::entries)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Entry {
    pub id: Uuid,
    pub user_id: Uuid,
    pub task_id: Uuid,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    pub deleted: bool,
}

impl Entry {
    pub fn new(user_id: Uuid, entry: shared::sync::Entry) -> Self {
        Entry {
            id: entry.id,
            user_id,
            task_id: entry.task_id,
            started_at: entry.started_at,
            ended_at: entry.ended_at,
            updated_at: entry.updated_at,
            deleted: entry.deleted,
        }
    }
}

impl From<Entry> for shared::sync::Entry {
    fn from(entry: Entry) -> Self {
        shared::sync::Entry {
            id: entry.id,
            task_id: entry.task_id,
            started_at: entry.started_at,
            ended_at: entry.ended_at,
            updated_at: entry.updated_at,
            deleted: entry.deleted,
        }
    }
}
