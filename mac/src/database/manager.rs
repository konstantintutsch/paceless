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

/// Queries of a synced table: `$column`s are the columns a newer row overwrites, besides
/// `updated_at` and `deleted`
macro_rules! synced {
    ($table:ident, $row:ty, $($column:ident),+) => {
        use diesel::upsert::excluded;

        /// Stores a row changed on this device, the next sync pushes it
        pub fn save(conn: &mut SqliteConnection, mut row: $row) -> QueryResult<()> {
            row.updated_at = chrono::Utc::now().naive_utc();
            row.dirty = true;

            diesel::replace_into($table::table)
                .values(&row)
                .execute(conn)
                .map(|_| ())
        }

        /// Stores rows from the sync server unless the stored row is newer
        pub fn pull(conn: &mut SqliteConnection, rows: Vec<$row>) -> QueryResult<()> {
            for row in rows {
                let statement = diesel::insert_into($table::table)
                    .values(&row)
                    .on_conflict($table::id)
                    .do_update()
                    .set((
                        $($table::$column.eq(excluded($table::$column)),)+
                        $table::updated_at.eq(excluded($table::updated_at)),
                        $table::deleted.eq(excluded($table::deleted)),
                        $table::dirty.eq(false),
                    ));
                // `filter` of an upsert, not of a query
                diesel::query_dsl::methods::FilterDsl::filter(
                    statement,
                    $table::updated_at.lt(excluded($table::updated_at)),
                )
                .execute(conn)?;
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
