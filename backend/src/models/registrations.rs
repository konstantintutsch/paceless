use chrono::{DateTime, Utc};
use diesel::prelude::*;

use crate::database::schema;

#[derive(Queryable, Selectable, Insertable, AsChangeset)]
#[diesel(table_name = schema::registrations)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct Registration {
    pub email: String,
    pub password_hash: String,
    pub code_hash: String,
    pub expires_at: DateTime<Utc>,
}
