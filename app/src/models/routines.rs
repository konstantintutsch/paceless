use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

use crate::database::schema;

/// How often a routine repeats
pub const WEEKLY: i16 = 0;
pub const DAILY: i16 = 1;
pub const BIWEEKLY: i16 = 2;
pub const MONTHLY: i16 = 3;
pub const YEARLY: i16 = 4;

/// Rows of the plan after the weekdays, of the monthly and the yearly routines
pub const MONTHLY_ROW: i16 = 7;
pub const YEARLY_ROW: i16 = 8;

#[derive(Clone, Queryable, Selectable, Insertable)]
#[diesel(table_name = schema::routines)]
#[diesel(check_for_backend(diesel::sqlite::Sqlite))]
pub struct Routine {
    pub id: String,
    pub goal_id: String,
    pub title: String,
    /// First of `weekdays`, for devices older than them
    pub weekday: i16,
    /// One variant per line
    pub variants: String,
    pub next_variant: i32,
    pub position: i32,
    pub updated_at: NaiveDateTime,
    pub deleted: bool,
    pub dirty: bool,
    /// When each field changed last, as JSON
    pub changed_at: String,
    pub repeat: i16,
    /// Weekdays it repeats on weekly and every two weeks, bit 0 for Monday
    pub weekdays: i16,
    /// Day it repeats from: its week every two weeks, its day of the month monthly and its date
    /// yearly
    pub day: Option<NaiveDate>,
}

/// Bit of a weekday in `weekdays`
pub fn bit(weekday: i16) -> i16 {
    1 << weekday
}

/// First weekday of `weekdays`
fn first(weekdays: i16) -> i16 {
    weekdays.trailing_zeros().min(6) as i16
}

fn monday(day: NaiveDate) -> NaiveDate {
    day - Duration::days(day.weekday().num_days_from_monday() as i64)
}

/// Whether `day` is the day of the month of `from`, the last day in shorter months
fn same_day_of_month(day: NaiveDate, from: NaiveDate) -> bool {
    day.day() == from.day().min(day.num_days_in_month() as u32)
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
            changed_at: "{}".to_string(),
            repeat: WEEKLY,
            weekdays: bit(weekday),
            day: None,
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

    /// Sets how often it repeats, the weekdays of weekly ones and the day of the others
    pub fn set_repeat(&mut self, repeat: i16, weekdays: i16, day: NaiveDate) {
        self.repeat = repeat;
        self.weekdays = weekdays;
        self.weekday = first(weekdays);
        self.day = matches!(repeat, BIWEEKLY | MONTHLY | YEARLY).then_some(day);
    }

    /// Whether it adds a task on `day`
    pub fn on(&self, day: NaiveDate) -> bool {
        let weekday = self.weekdays & bit(day.weekday().num_days_from_monday() as i16) != 0;
        let from = || {
            self.day
                .expect("Routines repeating every two weeks, monthly or yearly have a day")
        };

        match self.repeat {
            DAILY => true,
            WEEKLY => weekday,
            BIWEEKLY => weekday && (monday(day) - monday(from())).num_weeks() % 2 == 0,
            MONTHLY => same_day_of_month(day, from()),
            YEARLY => day.month() == from().month() && same_day_of_month(day, from()),
            // repeats of newer devices
            _ => false,
        }
    }

    /// Day it repeats from as the editor shows it, every two weeks today in a week it repeats in or
    /// a week later, today without one
    pub fn shown_day(&self, today: NaiveDate) -> NaiveDate {
        match (self.repeat, self.day) {
            (BIWEEKLY, Some(from)) if (monday(today) - monday(from)).num_weeks() % 2 != 0 => {
                today + Duration::days(7)
            }
            (BIWEEKLY, _) | (_, None) => today,
            (_, Some(day)) => day,
        }
    }

    /// Days after `from` and before `to` it adds a task on
    pub fn between(&self, from: NaiveDate, to: NaiveDate) -> i32 {
        from.iter_days()
            .skip(1)
            .take_while(|day| *day < to)
            .filter(|day| self.on(*day))
            .count() as i32
    }

    /// Whether the plan lists it in a row: a weekday from Monday, `MONTHLY_ROW` or `YEARLY_ROW`
    pub fn in_row(&self, row: i16) -> bool {
        match self.repeat {
            MONTHLY => row == MONTHLY_ROW,
            YEARLY => row == YEARLY_ROW,
            DAILY => row < MONTHLY_ROW,
            _ => row < MONTHLY_ROW && self.weekdays & bit(row) != 0,
        }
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
            repeat: routine.repeat,
            weekdays: routine.weekdays,
            day: routine.day,
            next_variant: routine.next_variant,
            position: routine.position,
            updated_at: routine.updated_at.and_utc(),
            deleted: routine.deleted,
            changed_at: super::read_changed_at(&routine.changed_at),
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
            changed_at: super::write_changed_at(&routine.changed_at),
            repeat: routine.repeat,
            // devices older than them repeat on their weekday
            weekdays: match routine.weekdays {
                0 => bit(routine.weekday),
                weekdays => weekdays,
            },
            day: routine.day,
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

    fn day(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap()
    }

    fn days_on(routine: &Routine, from: NaiveDate, days: i64) -> Vec<NaiveDate> {
        from.iter_days()
            .take(days as usize)
            .filter(|day| routine.on(*day))
            .collect()
    }

    #[test]
    fn weekly_routines_repeat_on_their_weekdays() {
        let mut routine = Routine::new(String::new(), 0, "Run", &[] as &[&str], 0);
        // Monday and Thursday
        routine.set_repeat(WEEKLY, bit(0) | bit(3), day(11, 23));

        assert_eq!(routine.weekday, 0);
        assert_eq!(routine.day, None);
        assert_eq!(
            days_on(&routine, day(11, 23), 14),
            [day(11, 23), day(11, 26), day(11, 30), day(12, 3)]
        );
    }

    #[test]
    fn daily_routines_repeat_every_day() {
        let mut routine = Routine::new(String::new(), 0, "Stretch", &[] as &[&str], 0);
        routine.set_repeat(DAILY, bit(0), day(11, 23));

        assert_eq!(days_on(&routine, day(11, 23), 10).len(), 10);
        assert!((0..7).all(|row| routine.in_row(row)));
        assert!(!routine.in_row(MONTHLY_ROW));
    }

    #[test]
    fn biweekly_routines_repeat_every_other_week_from_their_day() {
        let mut routine = Routine::new(String::new(), 0, "Strength", &[] as &[&str], 0);
        // a Wednesday, so the Tuesday before is in the same week
        routine.set_repeat(BIWEEKLY, bit(1), day(11, 25));

        assert_eq!(
            days_on(&routine, day(11, 1), 45),
            [day(11, 10), day(11, 24), day(12, 8)]
        );
    }

    #[test]
    fn monthly_routines_repeat_on_their_day_or_the_last_one() {
        let mut routine = Routine::new(String::new(), 0, "Review", &[] as &[&str], 0);
        routine.set_repeat(MONTHLY, bit(0), day(1, 31));

        assert_eq!(
            days_on(&routine, day(1, 1), 120),
            [day(1, 31), day(2, 28), day(3, 31), day(4, 30)]
        );
        assert!(routine.in_row(MONTHLY_ROW));
        assert!(!routine.in_row(0));
    }

    #[test]
    fn yearly_routines_repeat_on_their_date() {
        let mut routine = Routine::new(String::new(), 0, "Taxes", &[] as &[&str], 0);
        routine.set_repeat(YEARLY, bit(0), day(3, 31));

        assert_eq!(
            days_on(&routine, day(1, 1), 1000),
            [
                day(3, 31),
                NaiveDate::from_ymd_opt(2027, 3, 31).unwrap(),
                NaiveDate::from_ymd_opt(2028, 3, 31).unwrap()
            ]
        );
    }

    #[test]
    fn days_between_leave_out_both_ends() {
        let mut routine = Routine::new(String::new(), 0, "Stretch", &[] as &[&str], 0);
        routine.set_repeat(DAILY, bit(0), day(11, 23));

        assert_eq!(routine.between(day(11, 23), day(11, 26)), 2);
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
