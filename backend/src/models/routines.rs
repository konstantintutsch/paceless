use chrono::{DateTime, NaiveDate, Utc};
use diesel::prelude::*;
use serde_json::Value;
use uuid::Uuid;

use crate::database::schema;

#[derive(Queryable, Selectable, Insertable)]
#[diesel(table_name = schema::routines)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Routine {
    pub id: Uuid,
    pub user_id: Uuid,
    pub goal_id: Uuid,
    pub title: String,
    pub weekday: i16,
    pub repeat: i16,
    pub weekdays: i16,
    pub day: Option<NaiveDate>,
    pub variants: Vec<String>,
    pub next_variant: i32,
    pub position: i32,
    pub updated_at: DateTime<Utc>,
    pub deleted: bool,
    /// When each field changed last
    pub changed_at: Value,
}

impl Routine {
    pub fn new(user_id: Uuid, routine: shared::sync::Routine) -> Self {
        Routine {
            id: routine.id,
            user_id,
            goal_id: routine.goal_id,
            title: routine.title,
            weekday: routine.weekday,
            repeat: routine.repeat,
            weekdays: routine.weekdays,
            day: routine.day,
            variants: routine.variants,
            next_variant: routine.next_variant,
            position: routine.position,
            updated_at: routine.updated_at,
            deleted: routine.deleted,
            changed_at: super::write_changed_at(&routine.changed_at),
        }
    }
}

impl From<Routine> for shared::sync::Routine {
    fn from(routine: Routine) -> Self {
        shared::sync::Routine {
            id: routine.id,
            goal_id: routine.goal_id,
            title: routine.title,
            weekday: routine.weekday,
            repeat: routine.repeat,
            weekdays: routine.weekdays,
            day: routine.day,
            variants: routine.variants,
            next_variant: routine.next_variant,
            position: routine.position,
            updated_at: routine.updated_at,
            deleted: routine.deleted,
            changed_at: super::read_changed_at(routine.changed_at),
        }
    }
}
