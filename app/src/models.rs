use shared::sync::ChangedAt;

pub mod entries;
pub mod goals;
pub mod routines;
pub mod tasks;

fn read_changed_at(json: &str) -> ChangedAt {
    serde_json::from_str(json).expect("Stored times of changes are JSON")
}

fn write_changed_at(changed_at: &ChangedAt) -> String {
    serde_json::to_string(changed_at).expect("Failed to serialize times of changes")
}
