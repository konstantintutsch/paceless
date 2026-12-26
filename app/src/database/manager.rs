use diesel::prelude::*;
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use std::path::Path;

pub mod entries;
pub mod goals;
pub mod preferences;
pub mod routines;
pub mod tasks;

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!();

/// Opens the database of this device, creating it if needed
pub fn open(path: &Path) -> SqliteConnection {
    let url = path.to_str().expect("Database path is not UTF-8");
    let mut conn = SqliteConnection::establish(url)
        .unwrap_or_else(|err| panic!("Failed to open database {url}: {err}"));

    conn.run_pending_migrations(MIGRATIONS)
        .expect("Failed to run pending database migrations");

    conn
}

/// Queries of a synced table
macro_rules! synced {
    ($table:ident, $row:ident) => {
        /// The stored row with the ID, deleted or not
        fn stored(conn: &mut SqliteConnection, id: &str) -> QueryResult<Option<$row>> {
            $table::table
                .find(id)
                .select(<$row>::as_select())
                .first(conn)
                .optional()
        }

        fn replace(conn: &mut SqliteConnection, row: &$row) -> QueryResult<()> {
            diesel::replace_into($table::table)
                .values(row)
                .execute(conn)
                .map(|_| ())
        }

        /// Stores a row the user changed on this device, the next sync pushes it
        pub fn save(conn: &mut SqliteConnection, row: $row) -> QueryResult<()> {
            save_as(conn, row, shared::sync::Change::User)
        }

        /// Stores a row changed on this device, the next sync pushes it
        pub fn save_as(
            conn: &mut SqliteConnection,
            mut row: $row,
            change: shared::sync::Change,
        ) -> QueryResult<()> {
            row.updated_at = chrono::Utc::now().naive_utc();
            let stored = stored(conn, &row.id)?;
            let mut row = shared::sync::$row::from(row);
            shared::sync::Record::mark_changed(&mut row, stored.map(Into::into), change);

            let mut row = $row::from(row);
            row.dirty = true;
            replace(conn, &row)
        }

        /// Merges rows from the sync server into the stored ones
        pub fn pull(conn: &mut SqliteConnection, rows: Vec<shared::sync::$row>) -> QueryResult<()> {
            for pulled in rows {
                let row = match stored(conn, &pulled.id.to_string())? {
                    None => pulled.into(),
                    Some(stored) => {
                        let dirty = stored.dirty;
                        let merged = shared::sync::Record::merge(pulled.clone(), stored.into());
                        // changed since the push, the server does not have it yet
                        let dirty = dirty && merged != pulled;
                        let mut row = $row::from(merged);
                        row.dirty = dirty;
                        row
                    }
                };
                replace(conn, &row)?;
            }

            Ok(())
        }

        /// Rows changed since they were pushed last
        pub fn dirty(conn: &mut SqliteConnection) -> QueryResult<Vec<$row>> {
            $table::table
                .filter($table::dirty.eq(true))
                .select(<$row>::as_select())
                .load(conn)
        }

        /// Marks pushed rows as synced, unless they changed again since
        pub fn clean(conn: &mut SqliteConnection, rows: &[$row]) -> QueryResult<()> {
            for row in rows {
                diesel::update($table::table.find(&row.id))
                    .filter($table::updated_at.eq(row.updated_at))
                    .set($table::dirty.eq(false))
                    .execute(conn)?;
            }

            Ok(())
        }

        /// Pushes every row with the next sync, e.g. to a newly signed-in account
        pub fn mark_all_dirty(conn: &mut SqliteConnection) -> QueryResult<()> {
            diesel::update($table::table)
                .set($table::dirty.eq(true))
                .execute(conn)
                .map(|_| ())
        }
    };
}

pub(crate) use synced;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::entries::Entry;
    use crate::models::tasks::Task;
    use chrono::{Duration, NaiveDate, Utc};
    use shared::sync::{Change, Record};

    fn connection() -> SqliteConnection {
        open(Path::new(":memory:"))
    }

    fn task() -> Task {
        let day = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        Task::new(uuid::Uuid::new_v4().to_string(), "Write".into(), day)
    }

    /// The stored task after another device changed it
    fn changed_elsewhere(
        task: &Task,
        change: impl FnOnce(&mut shared::sync::Task),
    ) -> shared::sync::Task {
        let stored = shared::sync::Task::from(task.clone());
        let mut changed = stored.clone();
        change(&mut changed);
        changed.updated_at = Utc::now();
        changed.mark_changed(Some(stored), Change::User);
        changed
    }

    #[test]
    fn pulled_changes_keep_unpushed_ones_of_other_fields() {
        let conn = &mut connection();
        let task = task();
        tasks::save(conn, task.clone()).unwrap();
        let pushed = tasks::dirty(conn).unwrap();
        tasks::clean(conn, &pushed).unwrap();
        let stored = tasks::get(conn, &task.id).unwrap();

        let mut renamed = stored.clone();
        renamed.title = "Rewrite".into();
        tasks::save(conn, renamed).unwrap();
        let moved = changed_elsewhere(&stored, |task| task.position = 3);
        tasks::pull(conn, vec![moved]).unwrap();

        let merged = tasks::get(conn, &task.id).unwrap();
        assert_eq!((merged.title.as_str(), merged.position), ("Rewrite", 3));
        assert!(merged.dirty);

        tasks::pull(conn, vec![merged.into()]).unwrap();
        assert!(!tasks::get(conn, &task.id).unwrap().dirty);
    }

    #[test]
    fn only_the_newest_entry_keeps_running() {
        let conn = &mut connection();
        let task = uuid::Uuid::new_v4().to_string();
        let mut older = Entry::start(task.clone());
        older.started_at -= Duration::hours(2);
        let newer = Entry::start(task);
        entries::save(conn, newer.clone()).unwrap();
        entries::save(conn, older.clone()).unwrap();

        assert!(entries::end_overlapped(conn).unwrap());
        assert!(!entries::end_overlapped(conn).unwrap());

        assert_eq!(entries::running(conn).unwrap().unwrap().id, newer.id);
        let entries = entries::since(conn, older.started_at).unwrap();
        assert_eq!(entries[0].ended_at, Some(newer.started_at));
    }

    #[test]
    fn rows_stored_before_changed_at_take_the_values_of_the_server() {
        let conn = &mut connection();
        let task = task();
        tasks::save(conn, task.clone()).unwrap();
        preferences::set(conn, "cursor", "5").unwrap();
        conn.revert_last_migration(MIGRATIONS).unwrap();
        conn.run_pending_migrations(MIGRATIONS).unwrap();

        let mut pulled = shared::sync::Task::from(tasks::get(conn, &task.id).unwrap());
        assert_eq!(pulled.changed_at.len(), 11);
        assert!(
            pulled
                .changed_at
                .values()
                .all(|time| *time == pulled.updated_at)
        );
        assert_eq!(preferences::get(conn, "cursor").unwrap(), None);

        pulled.description = "Missed before the update".into();
        tasks::pull(conn, vec![pulled]).unwrap();
        assert_eq!(
            tasks::get(conn, &task.id).unwrap().description,
            "Missed before the update"
        );
    }
}
