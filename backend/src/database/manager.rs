use diesel::prelude::*;
use diesel::r2d2::{ConnectionManager, Pool};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};

pub mod entries;
pub mod goals;
pub mod password_resets;
pub mod registrations;
pub mod routines;
pub mod sessions;
pub mod tasks;
pub mod users;

type DbManager = ConnectionManager<PgConnection>;
pub type DbPool = Pool<DbManager>;

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!();

pub fn init_connection_pool(url: &str) -> DbPool {
    Pool::builder()
        .test_on_check_out(true)
        .build(DbManager::new(url))
        .expect("Failed to build database connection pool")
}

pub fn run_pending_migrations(pool: &DbPool) {
    pool.get()
        .expect("Failed to get database connection from pool")
        .run_pending_migrations(MIGRATIONS)
        .expect("Failed to run pending database migrations");
}

/// Queries of a synced table: `$column`s are the columns a merged row overwrites, besides
/// `updated_at`, `deleted` and `changed_at`
macro_rules! synced {
    ($table:ident, $row:ident, $($column:ident),+) => {
        use diesel::prelude::*;
        use diesel::upsert::excluded;
        use shared::sync::Record;
        use std::collections::HashMap;
        use uuid::Uuid;

        use crate::config;
        use crate::database::schema::$table;
        use crate::models::$table::$row;

        /// Merges the rows of a device into the stored ones, leaving out rows of other users
        pub fn push(
            conn: &mut PgConnection,
            user_id: Uuid,
            rows: &[shared::sync::$row],
        ) -> QueryResult<()> {
            for chunk in rows.chunks(config::SYNC_BATCH_ROWS) {
                let mut stored: HashMap<Uuid, shared::sync::$row> = $table::table
                    .filter($table::user_id.eq(user_id))
                    .filter($table::id.eq_any(chunk.iter().map(|row| row.id)))
                    .select($row::as_select())
                    .load(conn)?
                    .into_iter()
                    .map(|row| (row.id, row.into()))
                    .collect();
                let merged: Vec<$row> = chunk
                    .iter()
                    .filter_map(|row| {
                        let Some(stored) = stored.remove(&row.id) else {
                            return Some(row.clone());
                        };
                        let mut merged = stored.clone().merge(row.clone());
                        // devices older than `changed_at` only take rows with a newer `updated_at`
                        if merged != stored && merged.updated_at == stored.updated_at {
                            merged.updated_at += chrono::Duration::microseconds(1);
                        }
                        // written if the stored row changes or the device has to pull the merged one
                        (merged != stored || merged != *row).then_some(merged)
                    })
                    .map(|row| $row::new(user_id, row))
                    .collect();

                let statement = diesel::insert_into($table::table)
                    .values(&merged)
                    .on_conflict($table::id)
                    .do_update()
                    .set((
                        $($table::$column.eq(excluded($table::$column)),)+
                        $table::updated_at.eq(excluded($table::updated_at)),
                        $table::deleted.eq(excluded($table::deleted)),
                        $table::changed_at.eq(excluded($table::changed_at)),
                    ));
                // `filter` of an upsert, not of a query
                diesel::query_dsl::methods::FilterDsl::filter(
                    statement,
                    $table::user_id.eq(excluded($table::user_id)),
                )
                .execute(conn)?;
            }

            Ok(())
        }

        /// Rows of the user written after `revision`, and the newest revision among them
        pub fn changed(
            conn: &mut PgConnection,
            user_id: Uuid,
            revision: i64,
        ) -> QueryResult<(Vec<$row>, Option<i64>)> {
            let rows: Vec<($row, i64)> = $table::table
                .filter($table::user_id.eq(user_id))
                .filter($table::revision.gt(revision))
                .select((<$row>::as_select(), $table::revision))
                .load(conn)?;
            let newest = rows.iter().map(|(_, revision)| *revision).max();

            Ok((rows.into_iter().map(|(row, _)| row).collect(), newest))
        }
    };
}

pub(crate) use synced;
