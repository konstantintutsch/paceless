use chrono::{NaiveDate, NaiveDateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema;

#[derive(Clone, Queryable, Selectable, Insertable)]
#[diesel(table_name = schema::routines)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct Routine {
    pub id: String,
    pub goal_id: String,
    pub title: String,
    pub weekday: i16,
    /// One variant per line
    pub variants: String,
    pub next_variant: i32,
    pub position: i32,
    pub updated_at: NaiveDateTime,
    pub deleted: bool,
    pub dirty: bool,
}

impl Routine {
    pub fn new<S: AsRef<str>>(
        goal_id: String,
        weekday: i16,
        title: &str,
        variants: &[S],
        position: i32,
    ) -> Self {
        let mut routine = Routine {
            id: Uuid::new_v4().to_string(),
            goal_id,
            title: String::new(),
            weekday,
            variants: String::new(),
            next_variant: 0,
            position,
            updated_at: Utc::now().naive_utc(),
            deleted: false,
            dirty: true,
        };
        routine.set(title, variants);

        routine
    }

    pub fn variants(&self) -> Vec<&str> {
        self.variants.lines().collect()
    }

    /// Sets the title and the variants, leaving out empty ones
    pub fn set<S: AsRef<str>>(&mut self, title: &str, variants: &[S]) {
        let variants: Vec<&str> = variants
            .iter()
            .map(|variant| variant.as_ref().trim())
            .filter(|variant| !variant.is_empty())
            .collect();

        self.title = title.trim().to_string();
        self.variants = variants.join("\n");
    }

    /// Variant used `ahead` completions from now
    pub fn variant(&self, ahead: i32) -> Option<&str> {
        let variants = self.variants();
        match variants.len() {
            0 => None,
            len => Some(variants[(self.next_variant + ahead).rem_euclid(len as i32) as usize]),
        }
    }

    /// Title of the task made from the routine
    pub fn task_title(&self, ahead: i32) -> String {
        match self.variant(ahead) {
            Some(variant) => format!("{}: {variant}", self.title),
            None => self.title.clone(),
        }
    }

    /// The task of a day has the same ID on every device, so devices that create it before
    /// syncing do not duplicate it
    pub fn task_id(&self, day: NaiveDate) -> String {
        let id: Uuid = self.id.parse().expect("Stored IDs are UUIDs");
        Uuid::new_v5(&id, day.to_string().as_bytes()).to_string()
    }
}

impl From<Routine> for shared::sync::Routine {
    fn from(routine: Routine) -> Self {
        shared::sync::Routine {
            id: routine.id.parse().expect("Stored IDs are UUIDs"),
            goal_id: routine.goal_id.parse().expect("Stored IDs are UUIDs"),
            variants: routine.variants().into_iter().map(str::to_string).collect(),
            title: routine.title,
            weekday: routine.weekday,
            next_variant: routine.next_variant,
            position: routine.position,
            updated_at: routine.updated_at.and_utc(),
            deleted: routine.deleted,
        }
    }
}

impl From<shared::sync::Routine> for Routine {
    fn from(routine: shared::sync::Routine) -> Self {
        Routine {
            id: routine.id.to_string(),
            goal_id: routine.goal_id.to_string(),
            title: routine.title,
            weekday: routine.weekday,
            variants: routine.variants.join("\n"),
            next_variant: routine.next_variant,
            position: routine.position,
            updated_at: routine.updated_at.naive_utc(),
            deleted: routine.deleted,
            dirty: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_and_variants_are_trimmed() {
        let routine = Routine::new(String::new(), 3, " Quality ", &[" LT2", "", "VO2max "], 0);

        assert_eq!(routine.title, "Quality");
        assert_eq!(routine.variants(), ["LT2", "VO2max"]);
    }

    #[test]
    fn variants_alternate() {
        let mut routine = Routine::new(String::new(), 3, "Quality", &["LT2", "VO2max"], 0);
        routine.next_variant = 1;

        assert_eq!(routine.task_title(0), "Quality: VO2max");
        assert_eq!(routine.task_title(1), "Quality: LT2");
    }

    #[test]
    fn routines_without_variants_keep_their_title() {
        let routine = Routine::new(String::new(), 1, "Easy Run", &[] as &[&str], 0);

        assert_eq!(routine.task_title(5), "Easy Run");
    }

    #[test]
    fn task_ids_depend_on_routine_and_day() {
        let routine = Routine::new(String::new(), 1, "Easy Run", &[] as &[&str], 0);
        let day = NaiveDate::from_ymd_opt(2026, 11, 17).unwrap();

        assert_eq!(routine.task_id(day), routine.task_id(day));
        assert_ne!(
            routine.task_id(day),
            routine.task_id(day.succ_opt().unwrap())
        );
    }
}
