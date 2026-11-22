use chrono::{NaiveDate, NaiveDateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema;

#[derive(Clone, Queryable, Selectable, Insertable)]
#[diesel(table_name = schema::tasks)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct Task {
    pub id: String,
    pub goal_id: String,
    pub routine_id: Option<String>,
    pub title: String,
    pub description: String,
    pub day: NaiveDate,
    pub position: i32,
    pub completed_at: Option<NaiveDateTime>,
    pub updated_at: NaiveDateTime,
    pub deleted: bool,
    pub dirty: bool,
}

impl Task {
    pub fn new(goal_id: String, title: String, day: NaiveDate) -> Self {
        Task {
            id: Uuid::new_v4().to_string(),
            goal_id,
            routine_id: None,
            title,
            description: String::new(),
            day,
            position: 0,
            completed_at: None,
            updated_at: Utc::now().naive_utc(),
            deleted: false,
            dirty: true,
        }
    }
}

impl From<Task> for shared::sync::Task {
    fn from(task: Task) -> Self {
        shared::sync::Task {
            id: task.id.parse().expect("Stored IDs are UUIDs"),
            goal_id: task.goal_id.parse().expect("Stored IDs are UUIDs"),
            routine_id: task
                .routine_id
                .map(|id| id.parse().expect("Stored IDs are UUIDs")),
            title: task.title,
            description: task.description,
            day: task.day,
            position: task.position,
            completed_at: task.completed_at.map(|time| time.and_utc()),
            updated_at: task.updated_at.and_utc(),
            deleted: task.deleted,
        }
    }
}

impl From<shared::sync::Task> for Task {
    fn from(task: shared::sync::Task) -> Self {
        Task {
            id: task.id.to_string(),
            goal_id: task.goal_id.to_string(),
            routine_id: task.routine_id.map(|id| id.to_string()),
            title: task.title,
            description: task.description,
            day: task.day,
            position: task.position,
            completed_at: task.completed_at.map(|time| time.naive_utc()),
            updated_at: task.updated_at.naive_utc(),
            deleted: task.deleted,
            dirty: false,
        }
    }
}
