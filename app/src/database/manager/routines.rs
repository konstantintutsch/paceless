use diesel::prelude::*;

use crate::database::schema::routines;
use crate::models::routines::Routine;

super::synced!(
    routines,
    Routine,
    goal_id,
    title,
    weekday,
    repeat,
    weekdays,
    day,
    variants,
    next_variant,
    position
);

/// By position, the order within each of their days
pub fn list(conn: &mut SqliteConnection) -> QueryResult<Vec<Routine>> {
    routines::table
        .filter(routines::deleted.eq(false))
        .order((routines::position, routines::id))
        .select(Routine::as_select())
        .load(conn)
}

pub fn get(conn: &mut SqliteConnection, id: &str) -> QueryResult<Routine> {
    routines::table
        .find(id)
        .select(Routine::as_select())
        .first(conn)
}
