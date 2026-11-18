//! Time worked per goal, bucketed by day or month

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use std::collections::HashMap;

use crate::app::{local, model};
use crate::models::entries::Entry;
use crate::{GoalWeek, Period, Segment, Stat};

/// Axis steps in hours, the smallest one that needs at most `MAX_TICKS` ticks is used
const STEPS: [f32; 14] = [
    0.5, 1., 2., 4., 5., 10., 20., 25., 40., 50., 100., 200., 250., 500.,
];
const MAX_TICKS: f32 = 6.;

/// Periods shifted back by the statistics view, goal totals of the current week
pub struct Statistics {
    pub week: Period,
    pub month: Period,
    pub year: Period,
    pub week_totals: Vec<f32>,
    pub goal_weeks: Vec<GoalWeek>,
}

/// Hours per bucket and goal
struct Buckets {
    labels: Vec<i32>,
    hours: Vec<Vec<f32>>,
}

impl Buckets {
    fn new(labels: Vec<i32>, goals: usize) -> Self {
        Buckets {
            hours: vec![vec![0.; goals]; labels.len()],
            labels,
        }
    }

    fn add(&mut self, bucket: Option<usize>, goal: usize, hours: f32) {
        if let Some(bucket) = bucket.filter(|bucket| *bucket < self.hours.len()) {
            self.hours[bucket][goal] += hours;
        }
    }

    fn totals(&self, goals: usize) -> Vec<f32> {
        (0..goals)
            .map(|goal| self.hours.iter().map(|hours| hours[goal]).sum())
            .collect()
    }

    /// Bars from `first` to `last`
    fn period(&self, colors: &[slint::Color], first: NaiveDate, last: NaiveDate) -> Period {
        let totals = self.totals(colors.len());
        let max = self
            .hours
            .iter()
            .map(|hours| hours.iter().sum::<f32>())
            .fold(0., f32::max);
        let step = STEPS
            .into_iter()
            .find(|step| (max / step).ceil() <= MAX_TICKS)
            .unwrap_or(STEPS[STEPS.len() - 1]);

        Period {
            stats: model(
                self.labels
                    .iter()
                    .zip(&self.hours)
                    .map(|(label, hours)| Stat {
                        label: *label,
                        total: hours.iter().sum(),
                        segments: model(
                            hours
                                .iter()
                                .zip(colors)
                                .filter(|(hours, _)| **hours > 0.)
                                .map(|(hours, color)| Segment {
                                    hours: *hours,
                                    color: *color,
                                })
                                .collect(),
                        ),
                    })
                    .collect(),
            ),
            total: totals.iter().sum(),
            totals: model(totals),
            step,
            ticks: ((max / step).ceil() as i32).max(1),
            date: first.day() as i32,
            month: first.month0() as i32,
            last_date: last.day() as i32,
            last_month: last.month0() as i32,
            year: first.year(),
        }
    }
}

/// First day of the week of `day`, weeks start on Monday or Sunday
pub fn week_start(day: NaiveDate, sunday: bool) -> NaiveDate {
    let offset = match sunday {
        true => day.weekday().num_days_from_sunday(),
        false => day.weekday().num_days_from_monday(),
    };

    day - Duration::days(offset as i64)
}

/// First day of the month `shift` months from the one of `day`
fn month_start(day: NaiveDate, shift: i32) -> NaiveDate {
    let months = day.year() * 12 + day.month0() as i32 + shift;

    NaiveDate::from_ymd_opt(months.div_euclid(12), months.rem_euclid(12) as u32 + 1, 1)
        .expect("Months have a first day")
}

/// First day of the year `shift` years from the one of `day`
fn year_start(day: NaiveDate, shift: i32) -> NaiveDate {
    NaiveDate::from_ymd_opt(day.year() + shift, 1, 1).expect("Years have a first day")
}

/// Earliest day the statistics need entries from, for periods `shift` back from the current ones
pub fn first_day(today: NaiveDate, sunday: bool, shift: i32) -> NaiveDate {
    let week = week_start(today, sunday);

    [
        week,
        week + Duration::weeks(shift as i64),
        month_start(today, shift),
        year_start(today, shift),
    ]
    .into_iter()
    .min()
    .expect("Days are given")
}

/// `goals` are the IDs and colors in the order of the views, `task_goals` the goal of each task,
/// the periods are shifted by `shift` weeks, months and years from the current ones
pub fn compute(
    goals: &[(&str, slint::Color)],
    entries: &[Entry],
    task_goals: &HashMap<&str, &str>,
    today: NaiveDate,
    sunday: bool,
    now: NaiveDateTime,
    shift: i32,
) -> Statistics {
    let current = week_start(today, sunday);
    let first = current + Duration::weeks(shift as i64);
    let month_first = month_start(today, shift);
    let month_last = month_start(today, shift + 1) - Duration::days(1);
    let year_first = year_start(today, shift);
    let colors: Vec<slint::Color> = goals.iter().map(|(_, color)| *color).collect();

    let weekdays: Vec<i32> = (0..7)
        .map(|day| {
            (first + Duration::days(day))
                .weekday()
                .num_days_from_monday() as i32
        })
        .collect();
    let mut this_week = Buckets::new(weekdays.clone(), goals.len());
    let mut week = Buckets::new(weekdays, goals.len());
    let mut month = Buckets::new((1..=month_last.day() as i32).collect(), goals.len());
    let mut year = Buckets::new((0..12).collect(), goals.len());

    for entry in entries {
        let Some(goal) = task_goals
            .get(entry.task_id.as_str())
            .and_then(|goal_id| goals.iter().position(|(id, _)| id == goal_id))
        else {
            continue;
        };
        let day = local(entry.started_at).date();
        let hours = entry.seconds(now) as f32 / 3600.;

        this_week.add(
            usize::try_from((day - current).num_days()).ok(),
            goal,
            hours,
        );
        week.add(usize::try_from((day - first).num_days()).ok(), goal, hours);
        if day.year() == year_first.year() {
            year.add(Some(day.month0() as usize), goal, hours);
        }
        if day.year() == month_first.year() && day.month() == month_first.month() {
            month.add(Some(day.day0() as usize), goal, hours);
        }
    }

    Statistics {
        goal_weeks: (0..goals.len())
            .map(|goal| {
                let hours: Vec<f32> = this_week.hours.iter().map(|hours| hours[goal]).collect();
                GoalWeek {
                    max: hours.iter().copied().fold(0., f32::max),
                    hours: model(hours),
                }
            })
            .collect(),
        week_totals: this_week.totals(goals.len()),
        week: week.period(&colors, first, first + Duration::days(6)),
        month: month.period(&colors, month_first, month_last),
        year: year.period(
            &colors,
            year_first,
            year_start(today, shift + 1) - Duration::days(1),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weeks_start_on_monday_or_sunday() {
        let wednesday = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();

        assert_eq!(
            week_start(wednesday, false),
            NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
        );
        assert_eq!(
            week_start(wednesday, true),
            NaiveDate::from_ymd_opt(2026, 11, 15).unwrap()
        );
    }

    #[test]
    fn months_and_years_shift_across_years() {
        let day = NaiveDate::from_ymd_opt(2026, 1, 18).unwrap();

        assert_eq!(
            month_start(day, -1),
            NaiveDate::from_ymd_opt(2025, 12, 1).unwrap()
        );
        assert_eq!(
            month_start(day, -13),
            NaiveDate::from_ymd_opt(2024, 12, 1).unwrap()
        );
        assert_eq!(
            year_start(day, -2),
            NaiveDate::from_ymd_opt(2024, 1, 1).unwrap()
        );
        assert_eq!(
            first_day(day, false, -1),
            NaiveDate::from_ymd_opt(2025, 1, 1).unwrap()
        );
    }

    #[test]
    fn axis_fits_the_longest_bar() {
        let mut buckets = Buckets::new(vec![0, 1], 2);
        buckets.add(Some(0), 0, 3.);
        buckets.add(Some(0), 1, 2.75);
        buckets.add(Some(1), 1, 1.);
        let colors = [slint::Color::default(); 2];

        let day = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        let period = buckets.period(&colors, day, day);

        assert_eq!((period.step, period.ticks), (1., 6));
        assert_eq!(period.total, 6.75);
    }

    #[test]
    fn empty_periods_have_one_tick() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        let period = Buckets::new(vec![0], 1).period(&[slint::Color::default()], day, day);

        assert_eq!((period.step, period.ticks), (0.5, 1));
    }
}
