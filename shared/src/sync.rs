use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[cfg(feature = "openapi")]
use utoipa::ToSchema;

/// When each field of a row changed last, by its name. A field without a time is unknown to the
/// device or server the row comes from.
pub type ChangedAt = BTreeMap<String, DateTime<Utc>>;

/// Who changed a row
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// The user, at `updated_at`
    User,
    /// A device on its own, e.g. moving unfinished tasks to today. It may not know what the user
    /// did on other devices, so it only wins over the value it replaces, not over a change of the
    /// user.
    Automatic,
}

/// Synced row: the newest change of each field wins on every device. Deleted rows stay as
/// tombstones with `deleted` set, so the deletion syncs too.
pub trait Record: Sized {
    /// Merges the row of the server with the one of a device. The server wins ties, so both end
    /// up with the same row.
    fn merge(self, device: Self) -> Self;

    /// Marks the fields that differ from the `stored` row as changed, all of a new one
    fn mark_changed(&mut self, stored: Option<Self>, change: Change);

    /// Marks the fields in `known` as changed at `updated_at`, for rows of devices and servers
    /// older than `changed_at`
    fn mark_known(&mut self, known: impl Fn(&str) -> bool);
}

/// Fields of a synced row. Those in brackets only make sense together with the field before them,
/// so they change and win with it.
macro_rules! record {
    ($name:ident, $($field:ident $([$($with:ident),+])?),+) => {
        impl Record for $name {
            fn merge(mut self, device: Self) -> Self {
                $(
                    let changed = device.changed_at.get(stringify!($field));
                    if changed > self.changed_at.get(stringify!($field)) {
                        self.$field = device.$field;
                        $($(self.$with = device.$with;)+)?
                        self.changed_at
                            .extend(changed.map(|time| (stringify!($field).to_string(), *time)));
                    }
                )+
                self.updated_at = self.updated_at.max(device.updated_at);

                self
            }

            fn mark_changed(&mut self, stored: Option<Self>, change: Change) {
                let same = |field: &str| match &stored {
                    None => false,
                    Some(stored) => match field {
                        $(stringify!($field) => {
                            self.$field == stored.$field
                                $($(&& self.$with == stored.$with)+)?
                        })+
                        _ => unreachable!("{field} is not a field"),
                    },
                };
                let time = |field: &str| match change {
                    Change::User => self.updated_at,
                    Change::Automatic => stored
                        .as_ref()
                        .and_then(|stored| stored.changed_at.get(field))
                        .map_or(DateTime::UNIX_EPOCH, |time| *time + Duration::microseconds(1)),
                };
                let changed: ChangedAt = [$(stringify!($field)),+]
                    .into_iter()
                    .filter(|field| !same(field))
                    .map(|field| (field.to_string(), time(field)))
                    .collect();

                self.changed_at = stored.map(|stored| stored.changed_at).unwrap_or_default();
                self.changed_at.extend(changed);
            }

            fn mark_known(&mut self, known: impl Fn(&str) -> bool) {
                self.changed_at = [$(stringify!($field)),+]
                    .into_iter()
                    .filter(|field| known(field))
                    .map(|field| (field.to_string(), self.updated_at))
                    .collect();
            }
        }
    };
}

record!(Goal, name, description, color, position, archived, deleted);
record!(
    Task,
    goal_id,
    routine_id,
    title,
    description,
    day,
    due,
    due_early,
    due_moved,
    position,
    completed_at,
    deleted
);
record!(Entry, task_id, started_at, ended_at, deleted);
record!(
    Routine,
    goal_id,
    title,
    repeat[weekday, weekdays, day],
    variants,
    next_variant,
    position,
    deleted
);

/// Reads rows, those without `changed_at` changed all the fields they have at `updated_at`
fn rows<'de, D: Deserializer<'de>, R: Record + DeserializeOwned>(
    deserializer: D,
) -> Result<Vec<R>, D::Error> {
    Vec::<Map<String, Value>>::deserialize(deserializer)?
        .into_iter()
        .map(|fields| {
            let known: BTreeSet<String> = fields.keys().cloned().collect();
            let mut row: R =
                serde_json::from_value(Value::Object(fields)).map_err(D::Error::custom)?;
            if !known.contains("changed_at") {
                row.mark_known(|field| known.contains(field));
            }
            Ok(row)
        })
        .collect()
}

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
    /// When each field changed last, by its name. Fields without a time are unknown to the sender
    /// and keep their stored value.
    #[serde(default)]
    pub changed_at: BTreeMap<String, DateTime<Utc>>,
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
    /// When each field changed last, by its name. Fields without a time are unknown to the sender
    /// and keep their stored value.
    #[serde(default)]
    pub changed_at: BTreeMap<String, DateTime<Utc>>,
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
    /// When each field changed last, by its name. Fields without a time are unknown to the sender
    /// and keep their stored value.
    #[serde(default)]
    pub changed_at: BTreeMap<String, DateTime<Utc>>,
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
    /// When each field changed last, by its name. Fields without a time are unknown to the sender
    /// and keep their stored value.
    #[serde(default)]
    pub changed_at: BTreeMap<String, DateTime<Utc>>,
}

#[cfg_attr(feature = "openapi", derive(ToSchema))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Changes {
    #[serde(deserialize_with = "rows")]
    pub goals: Vec<Goal>,
    #[serde(deserialize_with = "rows")]
    pub tasks: Vec<Task>,
    #[serde(deserialize_with = "rows")]
    pub entries: Vec<Entry>,
    #[serde(deserialize_with = "rows")]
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(minute: u32) -> DateTime<Utc> {
        format!("2026-12-01T12:{minute:02}:00Z").parse().unwrap()
    }

    fn task() -> Task {
        let mut task = Task {
            id: Uuid::nil(),
            goal_id: Uuid::nil(),
            routine_id: None,
            title: "Write".into(),
            description: "Notes".into(),
            day: "2026-12-01".parse().unwrap(),
            due: Some("2026-12-04".parse().unwrap()),
            due_early: false,
            due_moved: false,
            position: 0,
            completed_at: None,
            updated_at: at(0),
            deleted: false,
            changed_at: ChangedAt::new(),
        };
        task.mark_changed(None, Change::User);
        task
    }

    fn edit(task: &Task, minute: u32, change: impl FnOnce(&mut Task)) -> Task {
        let mut edited = task.clone();
        change(&mut edited);
        edited.updated_at = at(minute);
        edited.mark_changed(Some(task.clone()), Change::User);
        edited
    }

    #[test]
    fn changes_of_different_fields_are_both_kept() {
        let completed = edit(&task(), 1, |task| task.completed_at = Some(at(1)));
        let moved = edit(&task(), 2, |task| task.position = 3);

        let merged = moved.clone().merge(completed.clone());

        assert_eq!(merged.completed_at, Some(at(1)));
        assert_eq!(merged.position, 3);
        assert_eq!(merged, completed.merge(moved));
    }

    #[test]
    fn the_newest_change_of_a_field_wins() {
        let older = edit(&task(), 1, |task| task.title = "Older".into());
        let newer = edit(&task(), 2, |task| task.title = "Newer".into());

        assert_eq!(older.clone().merge(newer.clone()).title, "Newer");
        assert_eq!(newer.merge(older).title, "Newer");
    }

    #[test]
    fn fields_an_older_device_does_not_know_are_kept() {
        let changes: Changes = serde_json::from_value(json!({
            "goals": [], "entries": [], "routines": [],
            "tasks": [{
                "id": Uuid::nil(), "goal_id": Uuid::nil(), "routine_id": null, "title": "Renamed",
                "day": "2026-12-01", "position": 0, "completed_at": null,
                "updated_at": at(5), "deleted": false,
            }],
        }))
        .unwrap();

        let merged = task().merge(changes.tasks[0].clone());

        assert_eq!(merged.title, "Renamed");
        assert_eq!(merged.description, "Notes");
        assert_eq!(merged.due, task().due);
    }

    #[test]
    fn repeats_keep_the_day_they_need() {
        let mut monthly = Routine {
            id: Uuid::nil(),
            goal_id: Uuid::nil(),
            title: "Review".into(),
            weekday: 0,
            repeat: 3,
            weekdays: 1,
            day: Some("2026-12-01".parse().unwrap()),
            variants: Vec::new(),
            next_variant: 0,
            position: 0,
            updated_at: at(0),
            deleted: false,
            changed_at: ChangedAt::new(),
        };
        monthly.mark_changed(None, Change::User);
        let mut weekly = monthly.clone();
        (weekly.repeat, weekly.day, weekly.updated_at) = (0, None, at(1));
        weekly.mark_changed(Some(monthly.clone()), Change::User);
        let mut yearly = monthly.clone();
        (yearly.repeat, yearly.updated_at) = (4, at(2));
        yearly.mark_changed(Some(monthly.clone()), Change::User);

        let merged = weekly.merge(yearly);

        assert_eq!((merged.repeat, merged.day), (4, monthly.day));
    }
}
