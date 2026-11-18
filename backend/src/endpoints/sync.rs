use axum::Json;
use axum::extract::State;
use diesel::Connection;
use shared::sync::{Changes, SyncRequest, SyncResponse};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::{AppState, Db};
use crate::authentication::session::Auth;
use crate::database::manager;
use crate::error::{ApiResult, AppError};
use crate::models::entries::Entry;
use crate::models::goals::Goal;
use crate::models::routines::Routine;
use crate::models::tasks::Task;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(sync))
}

#[utoipa::path(
    post,
    path = "/sync",
    request_body = SyncRequest,
    security(("access_token" = [])),
    responses(
        (status = OK, description = "Rows changed since the cursor, including the pushed ones that were stored", body = SyncResponse),
        (status = UNAUTHORIZED, description = "Invalid access token"),
    )
)]
pub async fn sync(
    State(db): State<Db>,
    auth: Auth,
    Json(request): Json<SyncRequest>,
) -> ApiResult<Json<SyncResponse>> {
    let user = auth.user_id;
    let SyncRequest { cursor, changes } = request;

    let response = db
        .run(move |conn| {
            conn.transaction::<_, AppError, _>(|conn| {
                // revisions of the user only grow while no other sync of the user runs
                manager::users::lock(conn, user)?;

                manager::goals::upsert(conn, &rows(changes.goals, |row| Goal::new(user, row)))?;
                manager::tasks::upsert(conn, &rows(changes.tasks, |row| Task::new(user, row)))?;
                manager::entries::upsert(
                    conn,
                    &rows(changes.entries, |row| Entry::new(user, row)),
                )?;
                manager::routines::upsert(
                    conn,
                    &rows(changes.routines, |row| Routine::new(user, row)),
                )?;

                let (goals, goals_revision) = manager::goals::changed(conn, user, cursor)?;
                let (tasks, tasks_revision) = manager::tasks::changed(conn, user, cursor)?;
                let (entries, entries_revision) = manager::entries::changed(conn, user, cursor)?;
                let (routines, routines_revision) = manager::routines::changed(conn, user, cursor)?;

                Ok(SyncResponse {
                    cursor: [
                        goals_revision,
                        tasks_revision,
                        entries_revision,
                        routines_revision,
                    ]
                    .into_iter()
                    .flatten()
                    .max()
                    .unwrap_or(cursor),
                    changes: Changes {
                        goals: rows(goals, Into::into),
                        tasks: rows(tasks, Into::into),
                        entries: rows(entries, Into::into),
                        routines: rows(routines, Into::into),
                    },
                })
            })
        })
        .await?;

    Ok(Json(response))
}

fn rows<A, B>(rows: Vec<A>, convert: impl Fn(A) -> B) -> Vec<B> {
    rows.into_iter().map(convert).collect()
}
