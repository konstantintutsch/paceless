use chrono::{DateTime, Utc};
use diesel::prelude::*;
use serde_json::Value;
use uuid::Uuid;

use crate::database::schema;

#[derive(Queryable, Selectable, Insertable)]
#[diesel(table_name = schema::goals)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Goal {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub description: String,
    pub color: String,
    pub position: i32,
    pub archived: bool,
    pub updated_at: DateTime<Utc>,
    pub deleted: bool,
    /// When each field changed last
    pub changed_at: Value,
}

impl Goal {
    pub fn new(user_id: Uuid, goal: shared::sync::Goal) -> Self {
        Goal {
            id: goal.id,
            user_id,
            name: goal.name,
            description: goal.description,
            color: goal.color,
            position: goal.position,
            archived: goal.archived,
            updated_at: goal.updated_at,
            deleted: goal.deleted,
            changed_at: super::write_changed_at(&goal.changed_at),
        }
    }
}

impl From<Goal> for shared::sync::Goal {
    fn from(goal: Goal) -> Self {
        shared::sync::Goal {
            id: goal.id,
            name: goal.name,
            description: goal.description,
            color: goal.color,
            position: goal.position,
            archived: goal.archived,
            updated_at: goal.updated_at,
            deleted: goal.deleted,
            changed_at: super::read_changed_at(goal.changed_at),
        }
    }
}
