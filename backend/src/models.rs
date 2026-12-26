use serde_json::Value;
use shared::sync::ChangedAt;

pub mod entries;
pub mod goals;
pub mod password_resets;
pub mod registrations;
pub mod routines;
pub mod sessions;
pub mod tasks;
pub mod users;

fn read_changed_at(json: Value) -> ChangedAt {
    serde_json::from_value(json).expect("Stored times of changes are valid")
}

fn write_changed_at(changed_at: &ChangedAt) -> Value {
    serde_json::to_value(changed_at).expect("Failed to serialize times of changes")
}
