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
    /// Day by which the task should be done
    pub due: Option<NaiveDate>,
    /// Moves up a day before it is due
    pub due_early: bool,
    /// Has moved up as due, it does so only once
    pub due_moved: bool,
    pub position: i32,
    pub completed_at: Option<NaiveDateTime>,
    pub updated_at: NaiveDateTime,
    pub deleted: bool,
    pub dirty: bool,
    /// When each field changed last, as JSON
    pub changed_at: String,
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
            due: None,
            due_early: false,
            due_moved: false,
            position: 0,
            completed_at: None,
            updated_at: Utc::now().naive_utc(),
            deleted: false,
            dirty: true,
            changed_at: "{}".to_string(),
        }
    }

    /// First day the task moves up as due, none without a due day
    pub fn due_from(&self) -> Option<NaiveDate> {
        self.due
            .map(|due| due - chrono::Duration::days(self.due_early as i64))
    }

    /// Whether the task is due on `day`, or a day early
    pub fn due_on(&self, day: NaiveDate) -> bool {
        self.due_from().is_some_and(|from| from <= day)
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
            due: task.due,
            due_early: task.due_early,
            due_moved: task.due_moved,
            position: task.position,
            completed_at: task.completed_at.map(|time| time.and_utc()),
            updated_at: task.updated_at.and_utc(),
            deleted: task.deleted,
            changed_at: super::read_changed_at(&task.changed_at),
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
            due: task.due,
            due_early: task.due_early,
            due_moved: task.due_moved,
            position: task.position,
            completed_at: task.completed_at.map(|time| time.naive_utc()),
            updated_at: task.updated_at.naive_utc(),
            deleted: task.deleted,
            dirty: false,
            changed_at: super::write_changed_at(&task.changed_at),
        }
    }
}
