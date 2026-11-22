use diesel::prelude::*;
use diesel::r2d2::{ConnectionManager, Pool};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};

pub mod entries;
pub mod feedback;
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

/// Queries of a synced table: `$column`s are the columns a newer row overwrites, besides
/// `updated_at` and `deleted`
macro_rules! synced {
    ($table:ident, $row:ty, $($column:ident),+) => {
        use diesel::prelude::*;
        use diesel::upsert::excluded;
        use uuid::Uuid;

        use crate::config;
        use crate::database::schema::$table;

        /// Stores the rows unless the stored row is newer or belongs to another user
        pub fn upsert(conn: &mut PgConnection, rows: &[$row]) -> QueryResult<()> {
            for chunk in rows.chunks(config::SYNC_BATCH_ROWS) {
                let statement = diesel::insert_into($table::table)
                    .values(chunk)
                    .on_conflict($table::id)
                    .do_update()
                    .set((
                        $($table::$column.eq(excluded($table::$column)),)+
                        $table::updated_at.eq(excluded($table::updated_at)),
                        $table::deleted.eq(excluded($table::deleted)),
                    ));
                // `filter` of an upsert, not of a query
                diesel::query_dsl::methods::FilterDsl::filter(
                    statement,
                    $table::user_id
                        .eq(excluded($table::user_id))
                        .and($table::updated_at.lt(excluded($table::updated_at))),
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
