use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema;

#[derive(Clone, Queryable, Selectable)]
#[diesel(table_name = schema::users)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub password_hash: String,
    pub totp_secret: Option<String>,
    pub totp_enabled: bool,
    pub admin: bool,
}

/// User in the admin dashboard, with the devices signed in
#[derive(Queryable)]
pub struct UserOverview {
    pub id: Uuid,
    pub email: String,
    pub totp_enabled: bool,
    pub admin: bool,
    pub created_at: DateTime<Utc>,
    pub sessions: i64,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Insertable)]
#[diesel(table_name = schema::users)]
pub struct NewUser {
    pub email: String,
    pub password_hash: String,
}

impl From<User> for shared::auth::User {
    fn from(user: User) -> Self {
        shared::auth::User {
            email: user.email,
            totp_enabled: user.totp_enabled,
        }
    }
}
