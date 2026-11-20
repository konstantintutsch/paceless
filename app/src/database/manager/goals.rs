use diesel::prelude::*;

use crate::database::schema::goals;
use crate::models::goals::Goal;

super::synced!(goals, Goal, name, description, color, position, archived);

/// Active goals first, each in their order
pub fn list(conn: &mut SqliteConnection) -> QueryResult<Vec<Goal>> {
    goals::table
        .filter(goals::deleted.eq(false))
        .order((goals::archived, goals::position))
        .select(Goal::as_select())
        .load(conn)
}

pub fn get(conn: &mut SqliteConnection, id: &str) -> QueryResult<Goal> {
    goals::table.find(id).select(Goal::as_select()).first(conn)
}
