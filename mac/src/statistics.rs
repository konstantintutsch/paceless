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

pub struct Statistics {
    pub week: Period,
    pub month: Period,
    pub year: Period,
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

    fn period(&self, colors: &[slint::Color]) -> Period {
        let totals: Vec<f32> = (0..colors.len())
            .map(|goal| self.hours.iter().map(|hours| hours[goal]).sum())
            .collect();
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

/// `goals` are the IDs and colors in the order of the views, `task_goals` the goal of each task
pub fn compute(
    goals: &[(&str, slint::Color)],
    entries: &[Entry],
    task_goals: &HashMap<&str, &str>,
    today: NaiveDate,
    sunday: bool,
    now: NaiveDateTime,
) -> Statistics {
    let first = week_start(today, sunday);
    let days_in_month = (1..=31)
        .filter(|day| today.with_day(*day).is_some())
        .count();
    let colors: Vec<slint::Color> = goals.iter().map(|(_, color)| *color).collect();

    let mut week = Buckets::new(
        (0..7)
            .map(|day| {
                (first + Duration::days(day))
                    .weekday()
                    .num_days_from_monday() as i32
            })
            .collect(),
        goals.len(),
    );
    let mut month = Buckets::new((1..=days_in_month as i32).collect(), goals.len());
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

        week.add(usize::try_from((day - first).num_days()).ok(), goal, hours);
        if day.year() == today.year() {
            year.add(Some(day.month0() as usize), goal, hours);
            if day.month() == today.month() {
                month.add(Some(day.day0() as usize), goal, hours);
            }
        }
    }

    Statistics {
        goal_weeks: (0..goals.len())
            .map(|goal| {
                let hours: Vec<f32> = week.hours.iter().map(|hours| hours[goal]).collect();
                GoalWeek {
                    max: hours.iter().copied().fold(0., f32::max),
                    hours: model(hours),
                }
            })
            .collect(),
        week: week.period(&colors),
        month: month.period(&colors),
        year: year.period(&colors),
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
    fn axis_fits_the_longest_bar() {
        let mut buckets = Buckets::new(vec![0, 1], 2);
        buckets.add(Some(0), 0, 3.);
        buckets.add(Some(0), 1, 2.75);
        buckets.add(Some(1), 1, 1.);
        let colors = [slint::Color::default(); 2];

        let period = buckets.period(&colors);

        assert_eq!((period.step, period.ticks), (1., 6));
        assert_eq!(period.total, 6.75);
    }

    #[test]
    fn empty_periods_have_one_tick() {
        let period = Buckets::new(vec![0], 1).period(&[slint::Color::default()]);

        assert_eq!((period.step, period.ticks), (0.5, 1));
    }
}
