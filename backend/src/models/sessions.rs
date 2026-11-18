use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema;

#[derive(Clone, Queryable, Selectable)]
#[diesel(table_name = schema::sessions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Session {
    pub id: Uuid,
    pub user_id: Uuid,
    pub device: Option<String>,
    pub operating_system: Option<String>,
    pub last_used_at: DateTime<Utc>,
}

#[derive(Insertable)]
#[diesel(table_name = schema::sessions)]
pub struct NewSession {
    pub user_id: Uuid,
    pub refresh_token_hash: String,
    pub device: Option<String>,
    pub operating_system: Option<String>,
    pub expires_at: DateTime<Utc>,
}

impl Session {
    pub fn into_response(self, current: Uuid) -> shared::auth::Session {
        shared::auth::Session {
            id: self.id,
            device: self.device,
            operating_system: self.operating_system,
            last_used_at: self.last_used_at,
            current: self.id == current,
        }
    }
}
