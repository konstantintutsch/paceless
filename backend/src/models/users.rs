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
