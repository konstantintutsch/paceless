//! State shared by the request handlers

use axum::extract::FromRef;
use diesel::PgConnection;

use crate::database::manager::DbPool;
use crate::error::ApiResult;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
}

impl FromRef<AppState> for Db {
    fn from_ref(state: &AppState) -> Db {
        state.db.clone()
    }
}

/// Database access of the request handlers
#[derive(Clone)]
pub struct Db {
    pool: DbPool,
}

impl Db {
    pub fn new(pool: DbPool) -> Db {
        Db { pool }
    }

    /// Runs `f` with a connection of the pool on the blocking thread pool, Diesel queries would
    /// block the async runtime otherwise. Use `conn.transaction` in `f` for several writes.
    pub async fn run<T, F>(&self, f: F) -> ApiResult<T>
    where
        F: FnOnce(&mut PgConnection) -> ApiResult<T> + Send + 'static,
        T: Send + 'static,
    {
        let pool = self.pool.clone();

        tokio::task::spawn_blocking(move || {
            let mut conn = pool.get()?;
            f(&mut conn)
        })
        .await?
    }
}
