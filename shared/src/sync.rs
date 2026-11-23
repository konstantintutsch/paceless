use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(feature = "openapi")]
use utoipa::ToSchema;

/// Synced row: the newest `updated_at` of a row wins on every device. Deleted rows stay as
/// tombstones with `deleted` set, so the deletion syncs too.
pub trait Record {
    fn id(&self) -> Uuid;
    fn updated_at(&self) -> DateTime<Utc>;
}

macro_rules! record {
    ($($name:ident),*) => {$(
        impl Record for $name {
            fn id(&self) -> Uuid {
                self.id
            }

            fn updated_at(&self) -> DateTime<Utc> {
                self.updated_at
            }
        }
    )*};
}

record!(Goal, Task, Entry, Routine);

#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub id: Uuid,
    pub name: String,
    /// Missing from devices older than goal descriptions
    #[serde(default)]
    pub description: String,
    /// Hex color, e.g. `#8c9a7c`
    pub color: String,
    pub position: i32,
    pub archived: bool,
    pub updated_at: DateTime<Utc>,
    pub deleted: bool,
}

#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: Uuid,
    pub goal_id: Uuid,
    /// Routine the task was created from
    pub routine_id: Option<Uuid>,
    pub title: String,
    /// Missing from devices older than task descriptions
    #[serde(default)]
    pub description: String,
    pub day: NaiveDate,
    /// Day by which the task should be done, missing from devices older than due days
    #[serde(default)]
    pub due: Option<NaiveDate>,
    /// Whether the task moves up a day before it is due, missing from devices older than due days
    #[serde(default)]
    pub due_early: bool,
    /// Whether the task has moved up as due, it does so only once; missing from devices older
    /// than it
    #[serde(default)]
    pub due_moved: bool,
    /// Order within the day, from most to least important
    pub position: i32,
    pub completed_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    pub deleted: bool,
}

/// Time worked on a task, still running without `ended_at`
#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    pub task_id: Uuid,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    pub deleted: bool,
}

/// Recurring session that becomes a task on the days it repeats on
#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Routine {
    pub id: Uuid,
    pub goal_id: Uuid,
    pub title: String,
    /// First of `weekdays` in days from Monday, the only one of devices older than them
    pub weekday: i16,
    /// How often it repeats: 0 weekly, 1 daily, 2 every two weeks, 3 monthly, 4 yearly; missing
    /// from devices older than it, which repeat weekly
    #[serde(default)]
    pub repeat: i16,
    /// Weekdays it repeats on weekly and every two weeks, bit 0 for Monday; missing from devices
    /// older than it, which repeat on `weekday`
    #[serde(default)]
    pub weekdays: i16,
    /// Day it repeats from: its week every two weeks, its day of the month monthly and its date
    /// yearly; missing from devices older than it
    #[serde(default)]
    pub day: Option<NaiveDate>,
    /// Alternatives used in turn, e.g. `LT2` and `VO2max`
    pub variants: Vec<String>,
    /// Index of the variant the next completed task used
    pub next_variant: i32,
    /// Order among the routines of the same day
    pub position: i32,
    pub updated_at: DateTime<Utc>,
    pub deleted: bool,
}

#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Changes {
    pub goals: Vec<Goal>,
    pub tasks: Vec<Task>,
    pub entries: Vec<Entry>,
    pub routines: Vec<Routine>,
}

/// Pushes the rows changed on a device and asks for the rows changed on the server since `cursor`
#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SyncRequest {
    /// `cursor` of the last response, 0 for everything
    pub cursor: i64,
    pub changes: Changes,
}

#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SyncResponse {
    pub cursor: i64,
    pub changes: Changes,
}
