use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveDateTime, Timelike, Utc};
use diesel::prelude::*;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::database::manager::{self, entries, goals, preferences, routines, tasks};
use crate::models::entries::Entry;
use crate::models::tasks::Task;
use crate::statistics::{self, week_start};
use crate::sync::Sync;
#[cfg(not(target_arch = "wasm32"))]
use crate::update::Update;
use crate::{AppWindow, Block, CalendarDay, Day, Goal, Preferences, Routine, Store, Today, today};

/// Colors of new goals, in turn
pub const PALETTE: [&str; 6] = [
    "#8c9a7c", "#7d8b9c", "#b8876c", "#b9a27a", "#9a8a9c", "#7f9a96",
];
/// Days shown in the calendar
pub const CALENDAR_DAYS: i64 = 7;

pub struct App {
    pub window: slint::Weak<AppWindow>,
    conn: RefCell<SqliteConnection>,
    clock: RefCell<Clock>,
    pub sync: Sync,
    #[cfg(not(target_arch = "wasm32"))]
    pub update: Update,
    timer: slint::Timer,
    /// IDs of the goals left out of the statistics
    pub hidden: RefCell<HashSet<String>>,
}

/// What the ticking clock needs between refreshes
#[derive(Default)]
struct Clock {
    day: Option<NaiveDate>,
    focus: Option<String>,
    /// Seconds worked on the focus task without the running entry
    focus_seconds: i64,
    /// Seconds worked today without the running entry
    worked_seconds: i64,
    /// Start of the running entry of the focus task
    running: Option<NaiveDateTime>,
    /// Today's time blocks, the running one last
    blocks: Vec<Block>,
}

thread_local! {
    static APP: OnceCell<Rc<App>> = const { OnceCell::new() };
}

/// Runs `f` with the app, for callbacks from other threads
pub fn with(f: impl FnOnce(&Rc<App>)) {
    APP.with(|app| f(app.get().expect("App has not been started")));
}

pub fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

pub fn color(hex: &str) -> slint::Color {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16)
        .unwrap_or_else(|_| panic!("Failed to parse color {hex}"));

    slint::Color::from_argb_encoded(0xff000000 | value)
}

pub fn hex(color: slint::Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        color.red(),
        color.green(),
        color.blue()
    )
}

/// Local time of a stored UTC time
pub fn local(time: NaiveDateTime) -> NaiveDateTime {
    DateTime::<Utc>::from_naive_utc_and_offset(time, Utc)
        .with_timezone(&Local)
        .naive_local()
}

/// Stored UTC time of the local midnight starting `day`
pub fn midnight(day: NaiveDate) -> NaiveDateTime {
    day.and_hms_opt(0, 0, 0)
        .expect("Midnight exists")
        .and_local_timezone(Local)
        .earliest()
        .expect("Failed to find local midnight")
        .naive_utc()
}

fn hour(time: NaiveDateTime) -> f32 {
    time.hour() as f32 + time.minute() as f32 / 60. + time.second() as f32 / 3600.
}

impl App {
    pub fn start(window: &AppWindow, path: &std::path::Path) -> Rc<App> {
        let app = Rc::new(App {
            window: window.as_weak(),
            conn: RefCell::new(manager::open(path)),
            clock: RefCell::default(),
            sync: Sync::default(),
            #[cfg(not(target_arch = "wasm32"))]
            update: Update::default(),
            timer: slint::Timer::default(),
            hidden: RefCell::default(),
        });
        APP.with(|cell| {
            if cell.set(app.clone()).is_err() {
                panic!("App has been started already");
            }
        });

        app.load_preferences();
        app.connect();
        app.refresh();
        app.sync.start(&app);
        #[cfg(not(target_arch = "wasm32"))]
        app.update.start(&app);

        app
    }

    pub fn window(&self) -> AppWindow {
        self.window.upgrade().expect("Window has been closed")
    }

    /// Runs `f` in a transaction, failures are bugs
    pub fn db<T>(&self, f: impl FnOnce(&mut SqliteConnection) -> QueryResult<T>) -> T {
        self.conn
            .borrow_mut()
            .transaction(f)
            .unwrap_or_else(|err| panic!("Database query failed: {err}"))
    }

    /// Stores a change made on this device, shows it and syncs it
    pub fn change(self: &Rc<Self>, f: impl FnOnce(&mut SqliteConnection) -> QueryResult<()>) {
        self.db(f);
        self.refresh();
        self.sync.soon(self);
    }

    pub fn preference(&self, key: &str) -> Option<String> {
        self.db(|conn| preferences::get(conn, key))
    }

    pub fn set_preference(&self, key: &str, value: Option<&str>) {
        self.db(|conn| match value {
            Some(value) => preferences::set(conn, key, value),
            None => preferences::delete(conn, key),
        })
    }

    fn load_preferences(&self) {
        let window = self.window();
        let ui = window.global::<Preferences>();
        let int = |key: &str| {
            self.preference(key)
                .map(|value| value.parse::<i32>().expect("Stored preference is a number"))
        };

        if let Some(value) = int("theme") {
            ui.set_theme(value);
        }
        if let Some(value) = int("language") {
            ui.set_language(value);
        }
        if let Some(value) = int("week_start") {
            ui.set_week_start(value);
        }
        if let Some(value) = int("timeline_from") {
            ui.set_timeline_from(value);
        }
        if let Some(value) = int("timeline_to") {
            ui.set_timeline_to(value);
        }
        if let Some(value) = self.preference("seconds") {
            ui.set_seconds(value == "true");
        }
        select_language(ui.get_language());
    }

    pub fn save_preferences(&self) {
        let window = self.window();
        let ui = window.global::<Preferences>();

        for (key, value) in [
            ("theme", ui.get_theme().to_string()),
            ("language", ui.get_language().to_string()),
            ("week_start", ui.get_week_start().to_string()),
            ("timeline_from", ui.get_timeline_from().to_string()),
            ("timeline_to", ui.get_timeline_to().to_string()),
            ("seconds", ui.get_seconds().to_string()),
        ] {
            self.set_preference(key, Some(&value));
        }
        select_language(ui.get_language());
        self.refresh();
    }

    /// Shows the stored data
    pub fn refresh(&self) {
        let today = Local::now().date_naive();
        let now = Utc::now().naive_utc();
        let window = self.window();
        let store = window.global::<Store>();
        let sunday = window.global::<Preferences>().get_week_start() == 1;
        let first = week_start(today, sunday);
        let calendar_first = calendar_day(today, store.get_calendar_start(), 0);
        let shift = store.get_statistics_shift();

        let (goal_rows, all_tasks, routine_rows, entry_rows, running) = self.db(|conn| {
            today::prepare(conn, today)?;
            let from = midnight(statistics::first_day(today, sunday, shift).min(calendar_first));

            Ok((
                goals::list(conn)?,
                tasks::all(conn)?,
                routines::list(conn)?,
                entries::since(conn, from)?,
                entries::running(conn)?,
            ))
        });

        let goals: HashMap<&str, &crate::models::goals::Goal> = goal_rows
            .iter()
            .map(|goal| (goal.id.as_str(), goal))
            .collect();
        let task_goals: HashMap<&str, &str> = all_tasks
            .iter()
            .map(|task| (task.id.as_str(), task.goal_id.as_str()))
            .collect();
        let mut seconds: HashMap<&str, i64> = HashMap::new();
        for entry in &entry_rows {
            *seconds.entry(entry.task_id.as_str()).or_default() += entry.seconds(now);
        }
        let open_of_routine = |routine_id: &str| {
            all_tasks
                .iter()
                .filter(|task| !task.deleted && task.completed_at.is_none())
                .filter(|task| task.routine_id.as_deref() == Some(routine_id))
                .count() as i32
        };
        let view = |task: &Task| {
            let goal = goals.get(task.goal_id.as_str());
            crate::Task {
                id: task.id.as_str().into(),
                title: task.title.as_str().into(),
                goal_id: task.goal_id.as_str().into(),
                goal: goal
                    .map(|goal| goal.name.as_str())
                    .unwrap_or_default()
                    .into(),
                color: goal.map(|goal| color(&goal.color)).unwrap_or_default(),
                minutes: (seconds.get(task.id.as_str()).copied().unwrap_or_default() / 60) as i32,
                recurring: task.routine_id.is_some(),
                routine_id: task.routine_id.as_deref().unwrap_or_default().into(),
                preview: false,
                done: task.completed_at.is_some(),
            }
        };

        let shown: Vec<bool> = {
            let hidden = self.hidden.borrow();
            goal_rows
                .iter()
                .map(|goal| !hidden.contains(&goal.id))
                .collect()
        };
        let statistics = statistics::compute(
            &goal_rows
                .iter()
                .zip(&shown)
                .map(|(goal, shown)| (goal.id.as_str(), color(&goal.color), *shown))
                .collect::<Vec<_>>(),
            &entry_rows,
            &task_goals,
            today,
            sunday,
            now,
            shift,
        );
        let week_hours = |index: usize| {
            statistics
                .week_totals
                .get(index)
                .copied()
                .unwrap_or_default()
        };

        // Goals
        store.set_goals(model(
            goal_rows
                .iter()
                .enumerate()
                .map(|(index, goal)| Goal {
                    id: goal.id.as_str().into(),
                    name: goal.name.as_str().into(),
                    description: goal.description.as_str().into(),
                    color: color(&goal.color),
                    hours: week_hours(index),
                    archived: goal.archived,
                })
                .collect(),
        ));
        store.set_active_goals(goal_rows.iter().filter(|goal| !goal.archived).count() as i32);
        store.set_palette(model(PALETTE.iter().map(|hex| color(hex)).collect()));

        // Today
        let mut today_tasks: Vec<&Task> = all_tasks
            .iter()
            .filter(|task| !task.deleted && task.day == today)
            .collect();
        today_tasks.sort_by_key(|task| {
            (
                task.completed_at.is_none(),
                task.completed_at,
                task.position,
            )
        });
        let current = today_tasks
            .iter()
            .filter(|task| task.completed_at.is_some())
            .count();
        store.set_tasks(model(today_tasks.iter().map(|task| view(task)).collect()));
        store.set_current(current as i32);
        store.set_today(Today {
            weekday: today::weekday(today) as i32,
            date: today.day() as i32,
            month: today.month0() as i32,
        });

        // Focus: the task worked on, or the next one
        let running_task = running.as_ref().and_then(|entry| {
            all_tasks
                .iter()
                .find(|task| task.id == entry.task_id && !task.deleted)
        });
        let focus = running_task.or(today_tasks.get(current).copied());
        store.set_has_focus(focus.is_some());
        store.set_working(running_task.is_some());
        if let Some(task) = focus {
            store.set_focus(view(task));
        }
        let focus_seconds = focus
            .map(|task| {
                self.db(|conn| entries::of_task(conn, &task.id))
                    .iter()
                    .filter(|entry| entry.ended_at.is_some())
                    .map(|entry| entry.seconds(now))
                    .sum()
            })
            .unwrap_or_default();

        // Timeline
        let block = |entry: &Entry| {
            let goal = task_goals
                .get(entry.task_id.as_str())
                .and_then(|id| goals.get(id));
            Block {
                title: all_tasks
                    .iter()
                    .find(|task| task.id == entry.task_id)
                    .map(|task| task.title.as_str())
                    .unwrap_or_default()
                    .into(),
                start: hour(local(entry.started_at)),
                end: hour(local(entry.ended_at.unwrap_or(now))),
                color: goal.map(|goal| color(&goal.color)).unwrap_or_default(),
            }
        };
        let midnight = midnight(today);
        let todays: Vec<_> = entry_rows
            .iter()
            .filter(|entry| entry.started_at >= midnight)
            .collect();
        let blocks = todays.iter().map(|entry| block(entry)).collect();
        let worked_seconds = todays
            .iter()
            .filter(|entry| entry.ended_at.is_some())
            .map(|entry| entry.seconds(now))
            .sum();

        // Calendar: when was worked on past days, what is planned from today on
        let calendar = (0..CALENDAR_DAYS)
            .map(|index| {
                let day = calendar_first + Duration::days(index);
                let mut day_rows: Vec<Task> = all_tasks
                    .iter()
                    .filter(|task| !task.deleted && task.day == day)
                    .cloned()
                    .collect();
                match day > today {
                    true => day_rows.sort_by_key(|task| (task.position, task.id.clone())),
                    false => today::sort(&mut day_rows),
                }
                let mut day_tasks: Vec<crate::Task> = day_rows.iter().map(view).collect();
                let count = day_tasks.len() as i32;
                // routines only add tasks to coming days
                let upcoming = match day > today {
                    true => routine_rows.as_slice(),
                    false => &[],
                };
                day_tasks.extend(
                    upcoming
                        .iter()
                        .filter(|routine| routine.weekday == today::weekday(day))
                        .filter(|routine| {
                            goals
                                .get(routine.goal_id.as_str())
                                .is_some_and(|goal| !goal.archived)
                        })
                        .filter(|routine| !task_goals.contains_key(routine.task_id(day).as_str()))
                        .map(|routine| {
                            let goal = goals[routine.goal_id.as_str()];
                            crate::Task {
                                id: routine.task_id(day).into(),
                                // its earlier days in the calendar come first
                                title: routine
                                    .task_title(
                                        open_of_routine(&routine.id)
                                            + ((day - today).num_days() as i32 - 1) / 7,
                                    )
                                    .into(),
                                goal_id: goal.id.as_str().into(),
                                goal: goal.name.as_str().into(),
                                color: color(&goal.color),
                                minutes: 0,
                                recurring: true,
                                routine_id: routine.id.as_str().into(),
                                preview: true,
                                done: false,
                            }
                        }),
                );

                // from the day's midnight until the next
                let day_entries: Vec<&Entry> = entry_rows
                    .iter()
                    .filter(|entry| {
                        entry.started_at >= self::midnight(day)
                            && entry.started_at < self::midnight(day + Duration::days(1))
                    })
                    .collect();
                let day_seconds: i64 = day_entries.iter().map(|entry| entry.seconds(now)).sum();

                CalendarDay {
                    weekday: today::weekday(day) as i32,
                    date: day.day() as i32,
                    month: day.month0() as i32,
                    offset: (day - today).num_days() as i32,
                    tasks: model(day_tasks),
                    count,
                    blocks: model(day_entries.into_iter().map(block).collect()),
                    minutes: (day_seconds / 60) as i32,
                }
            })
            .collect();
        store.set_calendar(model(calendar));

        // Recurring tasks
        store.set_routine_week(model(
            (0..7)
                .map(|offset| {
                    let weekday = today::weekday(first + Duration::days(offset));
                    Day {
                        weekday: weekday as i32,
                        today: weekday == today::weekday(today),
                        routines: model(
                            routine_rows
                                .iter()
                                .filter(|routine| routine.weekday == weekday)
                                .map(|routine| {
                                    let goal = goals.get(routine.goal_id.as_str());
                                    Routine {
                                        id: routine.id.as_str().into(),
                                        title: routine.title.as_str().into(),
                                        goal_id: routine.goal_id.as_str().into(),
                                        color: goal
                                            .map(|goal| color(&goal.color))
                                            .unwrap_or_default(),
                                        weekday: routine.weekday as i32,
                                        variants: model(
                                            routine
                                                .variants()
                                                .into_iter()
                                                .map(SharedString::from)
                                                .collect(),
                                        ),
                                        summary: routine.variants().join(" / ").into(),
                                        next: routine
                                            .variant(open_of_routine(&routine.id))
                                            .unwrap_or_default()
                                            .into(),
                                    }
                                })
                                .collect(),
                        ),
                    }
                })
                .collect(),
        ));

        // Statistics
        store.set_statistics_shown(model(shown));
        store.set_week(statistics.week);
        store.set_month(statistics.month);
        store.set_year(statistics.year);

        *self.clock.borrow_mut() = Clock {
            day: Some(today),
            focus: focus.map(|task| task.id.clone()),
            focus_seconds,
            worked_seconds,
            running: running_task.and(running.map(|entry| entry.started_at)),
            blocks,
        };
        self.tick();
    }

    /// Updates the clocks every second
    fn tick(&self) {
        if self.clock.borrow().day != Some(Local::now().date_naive()) {
            return self.refresh();
        }

        let window = self.window();
        let store = window.global::<Store>();
        let clock = self.clock.borrow();
        let now = Utc::now().naive_utc();
        let running = clock
            .running
            .map(|start| (now - start).num_seconds().max(0))
            .unwrap_or_default();
        let hour = hour(local(now));

        store.set_elapsed((clock.focus_seconds + running) as i32);
        store.set_worked(((clock.worked_seconds + running) / 60) as i32);
        store.set_now(hour);

        let mut blocks = clock.blocks.clone();
        if let Some(block) = blocks.last_mut().filter(|_| clock.running.is_some()) {
            block.end = hour;
        }
        store.set_blocks(model(blocks));

        // Ticks just after the clock's next second, so no second is skipped or shown twice
        let millis = clock
            .running
            .map_or(now.and_utc().timestamp_subsec_millis(), |start| {
                (now - start).subsec_nanos().max(0) as u32 / 1_000_000
            });
        let delay = 1_010 - millis.min(999) as u64;
        self.timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(delay),
            || with(|app| app.tick()),
        );

        self.sync.tick(self);
    }

    /// ID of the task worked on, or the next one
    pub fn focus(&self) -> Option<String> {
        self.clock.borrow().focus.clone()
    }
}

/// Day at `index` of the calendar starting `start` days from today
pub fn calendar_day(today: NaiveDate, start: i32, index: i64) -> NaiveDate {
    today + Duration::days(start as i64 + index)
}

/// Bundled translation of the language preference: 0 system, 1 English, 2 German
fn select_language(language: i32) {
    let language = match language {
        1 => "en",
        2 => "de",
        _ if sys_locale::get_locale().is_some_and(|locale| locale.starts_with("de")) => "de",
        _ => "en",
    };

    slint::select_bundled_translation(language).expect("Failed to select translation");
}
