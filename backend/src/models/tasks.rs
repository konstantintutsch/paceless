use chrono::{DateTime, NaiveDate, Utc};
use diesel::prelude::*;
use serde_json::Value;
use uuid::Uuid;

use crate::database::schema;

#[derive(Queryable, Selectable, Insertable)]
#[diesel(table_name = schema::tasks)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Task {
    pub id: Uuid,
    pub user_id: Uuid,
    pub goal_id: Uuid,
    pub routine_id: Option<Uuid>,
    pub title: String,
    pub description: String,
    pub day: NaiveDate,
    pub due: Option<NaiveDate>,
    pub due_early: bool,
    pub due_moved: bool,
    pub position: i32,
    pub completed_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    pub deleted: bool,
    /// When each field changed last
    pub changed_at: Value,
}

impl Task {
    pub fn new(user_id: Uuid, task: shared::sync::Task) -> Self {
        Task {
            id: task.id,
            user_id,
            goal_id: task.goal_id,
            routine_id: task.routine_id,
            title: task.title,
            description: task.description,
            day: task.day,
            due: task.due,
            due_early: task.due_early,
            due_moved: task.due_moved,
            position: task.position,
            completed_at: task.completed_at,
            updated_at: task.updated_at,
            deleted: task.deleted,
            changed_at: super::write_changed_at(&task.changed_at),
        }
    }
}

impl From<Task> for shared::sync::Task {
    fn from(task: Task) -> Self {
        shared::sync::Task {
            id: task.id,
            goal_id: task.goal_id,
            routine_id: task.routine_id,
            title: task.title,
            description: task.description,
            day: task.day,
            due: task.due,
            due_early: task.due_early,
            due_moved: task.due_moved,
            position: task.position,
            completed_at: task.completed_at,
            updated_at: task.updated_at,
            deleted: task.deleted,
            changed_at: super::read_changed_at(task.changed_at),
        }
    }
}
