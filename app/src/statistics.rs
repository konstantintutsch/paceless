//! Time worked per goal, bucketed by day or month, and per day for the heatmap

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use std::collections::HashMap;

use crate::app::{local, model};
use crate::models::entries::Entry;
use crate::{Period, Segment, Square, Stat};

/// Axis steps in hours, the smallest one that needs at most `MAX_TICKS` ticks is used
const STEPS: [f32; 14] = [
    0.5, 1., 2., 4., 5., 10., 20., 25., 40., 50., 100., 200., 250., 500.,
];
const MAX_TICKS: f32 = 6.;
/// Shades of the heatmap for days with time
const LEVELS: f32 = 4.;

/// Periods shifted back by the statistics view, goal totals of the current week
pub struct Statistics {
    pub week: Period,
    pub month: Period,
    pub year: Period,
    pub week_totals: Vec<f32>,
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

    /// Hours of the shown goals in `hours`
    fn shown(hours: &[f32], shown: &[bool]) -> f32 {
        hours
            .iter()
            .zip(shown)
            .filter(|(_, shown)| **shown)
            .map(|(hours, _)| hours)
            .sum()
    }

    /// Bars of the shown goals from `first` to `last`, the totals of all goals
    fn period(
        &self,
        colors: &[slint::Color],
        shown: &[bool],
        first: NaiveDate,
        last: NaiveDate,
    ) -> Period {
        let totals = self.totals(colors.len());
        let max = self
            .hours
            .iter()
            .map(|hours| Self::shown(hours, shown))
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
                        total: Self::shown(hours, shown),
                        segments: model(
                            hours
                                .iter()
                                .zip(colors)
                                .zip(shown)
                                .filter(|((hours, _), shown)| **shown && **hours > 0.)
                                .map(|((hours, color), _)| Segment {
                                    hours: *hours,
                                    color: *color,
                                })
                                .collect(),
                        ),
                    })
                    .collect(),
            ),
            total: Self::shown(&totals, shown),
            totals: model(totals),
            squares: model(Vec::new()),
            columns: 0,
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

/// Squares of the days from `first` to `last` in columns of weeks, shaded by the hours in `days`
fn heatmap(
    days: &HashMap<NaiveDate, f32>,
    first: NaiveDate,
    last: NaiveDate,
    sunday: bool,
) -> (Vec<Square>, i32) {
    let start = week_start(first, sunday);
    let range: Vec<NaiveDate> = first.iter_days().take_while(|day| *day <= last).collect();
    let hours = |day: &NaiveDate| days.get(day).copied().unwrap_or_default();
    let max = range.iter().map(hours).fold(0., f32::max);

    let squares = range
        .iter()
        .map(|day| {
            let offset = (*day - start).num_days() as i32;

            Square {
                column: offset / 7,
                row: offset % 7,
                level: match max > 0. {
                    true => (hours(day) / max * LEVELS).ceil() as i32,
                    false => 0,
                },
                hours: hours(day),
                weekday: day.weekday().num_days_from_monday() as i32,
                date: day.day() as i32,
                month: day.month0() as i32,
            }
        })
        .collect();

    (
        squares,
        (week_start(last, sunday) - start).num_days() as i32 / 7 + 1,
    )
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

/// `goals` are the IDs, colors and whether they are shown in the order of the views, `task_goals`
/// the goal of each task, the periods are shifted by `shift` weeks, months and years from the
/// current ones
pub fn compute(
    goals: &[(&str, slint::Color, bool)],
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
    let colors: Vec<slint::Color> = goals.iter().map(|(_, color, _)| *color).collect();
    let shown: Vec<bool> = goals.iter().map(|(_, _, shown)| *shown).collect();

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
    let mut days: HashMap<NaiveDate, f32> = HashMap::new();

    for entry in entries {
        let Some(goal) = task_goals
            .get(entry.task_id.as_str())
            .and_then(|goal_id| goals.iter().position(|(id, _, _)| id == goal_id))
        else {
            continue;
        };
        let day = local(entry.started_at).date();
        let hours = entry.seconds(now) as f32 / 3600.;
        if shown[goal] {
            *days.entry(day).or_default() += hours;
        }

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

    // Only a year has a heatmap
    let year_last = year_start(today, shift + 1) - Duration::days(1);
    let (squares, columns) = heatmap(&days, year_first, year_last, sunday);

    Statistics {
        week_totals: this_week.totals(goals.len()),
        week: week.period(&colors, &shown, first, first + Duration::days(6)),
        month: month.period(&colors, &shown, month_first, month_last),
        year: Period {
            squares: model(squares),
            columns,
            ..year.period(&colors, &shown, year_first, year_last)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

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
        let period = buckets.period(&colors, &[true; 2], day, day);

        assert_eq!((period.step, period.ticks), (1., 6));
        assert_eq!(period.total, 6.75);
    }

    #[test]
    fn hidden_goals_leave_the_bars_but_keep_their_totals() {
        let mut buckets = Buckets::new(vec![0], 2);
        buckets.add(Some(0), 0, 3.);
        buckets.add(Some(0), 1, 2.);
        let colors = [slint::Color::default(); 2];

        let day = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        let period = buckets.period(&colors, &[true, false], day, day);

        assert_eq!(period.total, 3.);
        assert_eq!(period.stats.row_data(0).unwrap().segments.row_count(), 1);
        assert_eq!(period.totals.iter().collect::<Vec<_>>(), [3., 2.]);
    }

    #[test]
    fn heatmap_shades_days_in_columns_of_weeks() {
        let wednesday = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        let days = HashMap::from([(wednesday, 4.), (wednesday + Duration::days(5), 1.)]);

        let (squares, columns) = heatmap(&days, wednesday, wednesday + Duration::days(5), false);

        assert_eq!(columns, 2);
        assert_eq!(
            (squares[0].column, squares[0].row, squares[0].level),
            (0, 2, 4)
        );
        assert_eq!(
            (squares[1].column, squares[1].row, squares[1].level),
            (0, 3, 0)
        );
        assert_eq!(
            (squares[5].column, squares[5].row, squares[5].level),
            (1, 0, 1)
        );
        assert_eq!(
            (squares[5].weekday, squares[5].date, squares[5].month),
            (0, 23, 10)
        );
        assert_eq!(squares[5].hours, 1.);
    }

    #[test]
    fn empty_periods_have_one_tick() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        let period = Buckets::new(vec![0], 1).period(&[slint::Color::default()], &[true], day, day);

        assert_eq!((period.step, period.ticks), (0.5, 1));
    }
}
