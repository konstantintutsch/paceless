use chrono::NaiveDate;
use diesel::prelude::*;

use crate::database::schema::tasks;
use crate::models::tasks::Task;

super::synced!(tasks, Task);

/// Stores a task the user completed. Its day counts as changed too, so it stays on the day it was
/// completed on when a device that does not know of it yet has moved it to a later one.
pub fn save_completed(conn: &mut SqliteConnection, task: Task) -> QueryResult<()> {
    let id = task.id.clone();
    save(conn, task)?;

    let mut task = shared::sync::Task::from(get(conn, &id)?);
    task.changed_at.insert("day".to_string(), task.updated_at);
    let mut task = Task::from(task);
    task.dirty = true;
    replace(conn, &task)
}

/// Tasks of the days from `from` to `to`, by day and position
pub fn between(
    conn: &mut SqliteConnection,
    from: NaiveDate,
    to: NaiveDate,
) -> QueryResult<Vec<Task>> {
    tasks::table
        .filter(tasks::deleted.eq(false))
        .filter(tasks::day.between(from, to))
        .order((tasks::day, tasks::position))
        .select(Task::as_select())
        .load(conn)
}

/// Open tasks of the days before `day`, oldest first
pub fn open_before(conn: &mut SqliteConnection, day: NaiveDate) -> QueryResult<Vec<Task>> {
    tasks::table
        .filter(tasks::deleted.eq(false))
        .filter(tasks::completed_at.is_null())
        .filter(tasks::day.lt(day))
        .order((tasks::day, tasks::position))
        .select(Task::as_select())
        .load(conn)
}

/// Open tasks of the days after `day`, by day and position
pub fn open_after(conn: &mut SqliteConnection, day: NaiveDate) -> QueryResult<Vec<Task>> {
    tasks::table
        .filter(tasks::deleted.eq(false))
        .filter(tasks::completed_at.is_null())
        .filter(tasks::day.gt(day))
        .order((tasks::day, tasks::position))
        .select(Task::as_select())
        .load(conn)
}

/// Whether the task exists, deleted or not
pub fn exists(conn: &mut SqliteConnection, id: &str) -> QueryResult<bool> {
    diesel::select(diesel::dsl::exists(tasks::table.find(id))).get_result(conn)
}

/// Open tasks of the routine
pub fn open_of_routine(conn: &mut SqliteConnection, routine_id: &str) -> QueryResult<i64> {
    tasks::table
        .filter(tasks::deleted.eq(false))
        .filter(tasks::completed_at.is_null())
        .filter(tasks::routine_id.eq(routine_id))
        .count()
        .get_result(conn)
}

/// Every task, deleted or not, to find the goals of time entries
pub fn all(conn: &mut SqliteConnection) -> QueryResult<Vec<Task>> {
    tasks::table.select(Task::as_select()).load(conn)
}

pub fn get(conn: &mut SqliteConnection, id: &str) -> QueryResult<Task> {
    tasks::table.find(id).select(Task::as_select()).first(conn)
}
