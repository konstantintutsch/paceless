use chrono::{NaiveDateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema;

#[derive(Clone, Queryable, Selectable, Insertable)]
#[diesel(table_name = schema::goals)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct Goal {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: String,
    pub position: i32,
    pub archived: bool,
    pub updated_at: NaiveDateTime,
    pub deleted: bool,
    pub dirty: bool,
}

impl Goal {
    pub fn new(name: String, color: String, position: i32) -> Self {
        Goal {
            id: Uuid::new_v4().to_string(),
            name,
            description: String::new(),
            color,
            position,
            archived: false,
            updated_at: Utc::now().naive_utc(),
            deleted: false,
            dirty: true,
        }
    }
}

impl From<Goal> for shared::sync::Goal {
    fn from(goal: Goal) -> Self {
        shared::sync::Goal {
            id: goal.id.parse().expect("Stored IDs are UUIDs"),
            name: goal.name,
            description: goal.description,
            color: goal.color,
            position: goal.position,
            archived: goal.archived,
            updated_at: goal.updated_at.and_utc(),
            deleted: goal.deleted,
        }
    }
}

impl From<shared::sync::Goal> for Goal {
    fn from(goal: shared::sync::Goal) -> Self {
        Goal {
            id: goal.id.to_string(),
            name: goal.name,
            description: goal.description,
            color: goal.color,
            position: goal.position,
            archived: goal.archived,
            updated_at: goal.updated_at.naive_utc(),
            deleted: goal.deleted,
            dirty: false,
        }
    }
}
