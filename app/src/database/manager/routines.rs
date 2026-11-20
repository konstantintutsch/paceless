use diesel::prelude::*;

use crate::database::schema::routines;
use crate::models::routines::Routine;

super::synced!(
    routines,
    Routine,
    goal_id,
    title,
    weekday,
    variants,
    next_variant,
    position
);

/// By weekday and position
pub fn list(conn: &mut SqliteConnection) -> QueryResult<Vec<Routine>> {
    routines::table
        .filter(routines::deleted.eq(false))
        .order((routines::weekday, routines::position))
        .select(Routine::as_select())
        .load(conn)
}

pub fn get(conn: &mut SqliteConnection, id: &str) -> QueryResult<Routine> {
    routines::table
        .find(id)
        .select(Routine::as_select())
        .first(conn)
}
