//! Changes made in the views

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, Timelike, Utc};
use diesel::prelude::*;
use shared::sync::Change;
use slint::{ComponentHandle, Model, SharedString, VecModel};
use std::rc::Rc;

use crate::app::{App, PALETTE, date, hex, model};
use crate::database::manager::{entries, goals, routines, tasks};
use crate::markdown;
use crate::models::entries::Entry;
use crate::models::goals::Goal;
use crate::models::routines::{BIWEEKLY, MONTHLY_ROW, Routine, WEEKLY, YEARLY_ROW, bit};
use crate::models::tasks::Task;
use crate::{Preferences, Store, today};

impl App {
    /// Connects the callbacks of the views
    pub fn connect(self: &Rc<Self>) {
        let window = self.window();
        let store = window.global::<Store>();

        macro_rules! on {
            ($setter:ident, |$app:ident $(, $arg:ident)*| $body:expr) => {{
                let weak = Rc::downgrade(self);
                store.$setter(move |$($arg),*| {
                    let $app = weak.upgrade().expect("App has been dropped");
                    $body
                });
            }};
        }

        on!(on_add, |app, task, offset, top| app
            .add(&task, offset, top)
            .into());
        on!(on_edit, |app, task, offset| app.edit(&task, offset));
        on!(on_remove, |app, id| app.remove(&id));
        store.on_markdown(|source| model(markdown::blocks(&source)));
        on!(on_check, |app, id, index| app.check(&id, index as usize));
        on!(on_move, |app, from, to| app
            .move_task(from as usize, to as usize));
        on!(on_toggle, |app| app.toggle());
        on!(on_done, |app| app.done());
        on!(on_complete, |app, id, start, end| app
            .complete(&id, start, end));
        store.on_clock(|text| {
            NaiveTime::parse_from_str(text.trim(), "%H:%M")
                .map_or(-1, |time| (time.hour() * 60 + time.minute()) as i32)
        });
        on!(on_show_day, |app, offset| {
            app.day.set(offset);
            app.refresh();
        });
        on!(on_navigator_turn, |app, by| {
            app.month.set(app.month.get() + by);
            app.refresh();
        });
        on!(on_navigator_show, |app, offset| {
            let today = app.today();
            let day = today + Duration::days(offset as i64);
            app.month.set(months(day) - months(today));
            app.refresh();
        });
        on!(on_date, |app, offset| {
            let today = app.today();
            date(today, today + Duration::days(offset as i64))
        });
        on!(on_statistics_turn, |app, by| {
            let window = app.window();
            let store = window.global::<Store>();
            store.set_statistics_shift((store.get_statistics_shift() + by).min(0));
            app.refresh();
        });
        on!(on_statistics_filter, |app, id| {
            let mut hidden = app.hidden.borrow_mut();
            if !hidden.remove(id.as_str()) {
                hidden.insert(id.into());
            }
            drop(hidden);
            app.refresh();
        });
        on!(on_goal_save, |app, id, name, description, color| app
            .goal_save(&id, &name, &description, color));
        on!(on_goal_archive, |app, id| app.goal_archive(&id));
        on!(on_goal_move, |app, from, to| app
            .goal_move(from as usize, to as usize));
        // Variants of the recurring task in the editor
        let variants = Rc::new(VecModel::<SharedString>::default());
        store.set_routine_variants(variants.clone().into());
        let draft = variants.clone();
        store.on_routine_draft(move |list| draft.set_vec(list.iter().collect::<Vec<_>>()));
        let draft = variants.clone();
        store.on_routine_variant_add(move || draft.push(SharedString::new()));
        let draft = variants.clone();
        store.on_routine_variant_set(move |index, variant| {
            if (index as usize) < draft.row_count() {
                draft.set_row_data(index as usize, variant);
            }
        });
        let draft = variants.clone();
        store.on_routine_variant_remove(move |index| {
            if (index as usize) < draft.row_count() {
                draft.remove(index as usize);
            }
        });
        on!(on_routine_save, |app,
                              id,
                              title,
                              repeat,
                              weekdays,
                              offset,
                              goal_id| {
            let variants: Vec<SharedString> = variants.iter().collect();
            let day = app.today() + Duration::days(offset as i64);
            app.routine_save(
                &id,
                &title,
                (repeat as i16, weekdays as i16, day),
                &goal_id,
                &variants,
            )
        });
        on!(on_routine_move, |app, from_row, from, to_row, to| app
            .routine_move(
                from_row as i16,
                from as usize,
                to_row as i16,
                to as usize
            ));
        on!(on_routine_remove, |app, id| app.routine_remove(&id));
        on!(on_goal_index, |app, id| {
            let window = app.window();
            let store = window.global::<Store>();
            store
                .get_goals()
                .iter()
                .take(store.get_active_goals() as usize)
                .position(|goal| goal.id == id)
                .map_or(-1, |index| index as i32)
        });
        on!(on_index_of, |app, id| {
            let window = app.window();
            window
                .global::<Store>()
                .get_tasks()
                .iter()
                .position(|task| task.id == id)
                .map_or(-1, |index| index as i32)
        });
        on!(on_routine, |app, id| {
            let window = app.window();
            window
                .global::<Store>()
                .get_routine_week()
                .iter()
                .flat_map(|day| day.routines.iter().collect::<Vec<_>>())
                .find(|routine| routine.id == id)
                .unwrap_or_default()
        });
        store.on_palette_index(|color| {
            PALETTE
                .iter()
                .position(|other| *other == hex(color))
                .map_or(-1, |index| index as i32)
        });

        let weak = Rc::downgrade(self);
        window.global::<Preferences>().on_save(move || {
            weak.upgrade()
                .expect("App has been dropped")
                .save_preferences();
        });

        self.connect_account();
    }

    fn today(&self) -> NaiveDate {
        Local::now().date_naive()
    }

    /// Day `offset` days from today, earlier days can't be changed
    fn coming(&self, offset: i32) -> Option<NaiveDate> {
        let today = self.today();

        Some(today + Duration::days(offset as i64)).filter(|day| *day >= today)
    }

    /// Due day of a task from the views
    fn due(&self, task: &crate::Task) -> Option<NaiveDate> {
        task.has_due
            .then(|| self.today() + Duration::days(task.due.offset as i64))
    }

    /// Returns the ID of the new task, which goes to today for a past day
    fn add(self: &Rc<Self>, draft: &crate::Task, offset: i32, top: bool) -> String {
        let day = self.coming(offset).unwrap_or_else(|| self.today());
        let mut task = Task::new(
            draft.goal_id.to_string(),
            draft.title.trim().to_string(),
            day,
        );
        task.description = draft.description.trim().to_string();
        task.due = self.due(draft);
        task.due_early = draft.due_early;
        let id = task.id.clone();

        self.change(|conn| {
            let mut open = today::open(conn, day)?;
            open.insert(if top { 0 } else { open.len() }, task.clone());
            tasks::save(conn, task)?;
            today::renumber(conn, open, Change::User)
        });

        id
    }

    /// An open task moved to another coming day goes to its end
    fn edit(self: &Rc<Self>, draft: &crate::Task, offset: i32) {
        let day = self.coming(offset);
        let due = self.due(draft);

        self.change(|conn| {
            let mut task = tasks::get(conn, &draft.id)?;
            task.title = draft.title.trim().to_string();
            task.description = draft.description.trim().to_string();
            // a new due day moves the task up again
            if task.due != due || task.due_early != draft.due_early {
                task.due_moved = false;
            }
            task.due = due;
            task.due_early = draft.due_early;
            task.goal_id = draft.goal_id.to_string();
            let Some(day) = day.filter(|day| *day != task.day && task.completed_at.is_none())
            else {
                return tasks::save(conn, task);
            };
            let from = task.day;
            task.day = day;
            task.position = today::open(conn, day)?.len() as i32;
            tasks::save(conn, task)?;
            let left = today::open(conn, from)?;
            today::renumber(conn, left, Change::User)
        });
    }

    fn remove(self: &Rc<Self>, id: &str) {
        self.change(|conn| {
            let mut task = tasks::get(conn, id)?;
            stop(conn, Some(id))?;
            task.deleted = true;
            tasks::save(conn, task)
        });
    }

    /// Ticks or unticks a check box of the task's description, none for an index past its boxes
    fn check(self: &Rc<Self>, id: &str, index: usize) {
        self.change(|conn| {
            let mut task = tasks::get(conn, id)?;
            let Some(description) = markdown::check(&task.description, index) else {
                return Ok(());
            };
            task.description = description;
            tasks::save(conn, task)
        });
    }

    /// Moves a task of the shown day's list, done ones first, so it ends up at `to`
    fn move_task(self: &Rc<Self>, from: usize, to: usize) {
        let Some(day) = self.coming(self.day.get()) else {
            return;
        };

        self.change(|conn| {
            let mut listed = tasks::between(conn, day, day)?;
            today::sort(&mut listed);
            let done = listed
                .iter()
                .filter(|task| task.completed_at.is_some())
                .count();
            let mut open = listed.split_off(done);
            let (Some(from), Some(to)) = (from.checked_sub(done), to.checked_sub(done)) else {
                return Ok(());
            };
            if from >= open.len() {
                return Ok(());
            }
            let task = open.remove(from);
            open.insert(to.min(open.len()), task);

            today::renumber(conn, open, Change::User)
        });
    }

    /// Starts or pauses working on the focus task
    pub fn toggle(self: &Rc<Self>) {
        let Some(focus) = self.focus() else {
            return;
        };

        self.change(|conn| match entries::running(conn)? {
            Some(_) => stop(conn, None),
            None => entries::save(conn, Entry::start(focus)),
        });
    }

    /// Completes the focus task, the next one becomes the focus
    pub fn done(self: &Rc<Self>) {
        let Some(focus) = self.focus() else {
            return;
        };

        self.change(|conn| {
            stop(conn, Some(&focus))?;
            complete(conn, &focus, Utc::now().naive_utc())
        });
    }

    /// Completes a task of today as worked on from `start` to `end`, minutes from today's midnight
    fn complete(self: &Rc<Self>, id: &str, start: i32, end: i32) {
        let today = self.today();
        let (Some(started_at), Some(ended_at)) = (at(today, start), at(today, end)) else {
            return;
        };
        if started_at >= ended_at || ended_at > Utc::now().naive_utc() {
            return;
        }

        self.change(|conn| {
            stop(conn, Some(id))?;
            let mut entry = Entry::start(id.to_string());
            entry.started_at = started_at;
            entry.ended_at = Some(ended_at);
            entries::save(conn, entry)?;
            complete(conn, id, ended_at)
        });
    }

    /// Saves a goal, a new one at the end of the active goals
    fn goal_save(self: &Rc<Self>, id: &str, name: &str, description: &str, color: slint::Color) {
        self.change(|conn| {
            let mut goal = match id.is_empty() {
                true => {
                    let active = goals::list(conn)?
                        .iter()
                        .filter(|goal| !goal.archived)
                        .count();
                    Goal::new(String::new(), String::new(), active as i32)
                }
                false => goals::get(conn, id)?,
            };
            goal.name = name.trim().to_string();
            goal.description = description.trim().to_string();
            goal.color = hex(color);
            goals::save(conn, goal)
        });
    }

    /// Archives an active goal or restores an archived one, at the end of its new list
    fn goal_archive(self: &Rc<Self>, id: &str) {
        self.change(|conn| {
            let mut goal = goals::get(conn, id)?;
            goal.archived = !goal.archived;
            goal.position = goals::list(conn)?
                .iter()
                .filter(|other| other.archived == goal.archived && other.id != goal.id)
                .map(|other| other.position + 1)
                .max()
                .unwrap_or_default();
            goals::save(conn, goal)
        });
    }

    /// Moves a goal so it ends up at `to`, only among the goals archived like it
    fn goal_move(self: &Rc<Self>, from: usize, to: usize) {
        self.change(|conn| {
            let all = goals::list(conn)?;
            let Some(archived) = all.get(from).map(|goal| goal.archived) else {
                return Ok(());
            };
            // active goals come first
            let offset = all.iter().take_while(|goal| !goal.archived).count();
            let offset = if archived { offset } else { 0 };
            let mut group: Vec<Goal> = all
                .into_iter()
                .filter(|goal| goal.archived == archived)
                .collect();
            let (Some(from), Some(to)) = (from.checked_sub(offset), to.checked_sub(offset)) else {
                return Ok(());
            };
            let goal = group.remove(from);
            group.insert(to.min(group.len()), goal);

            for (position, mut goal) in group.into_iter().enumerate() {
                if goal.position != position as i32 {
                    goal.position = position as i32;
                    goals::save(conn, goal)?;
                }
            }

            Ok(())
        });
    }

    /// Saves a recurring task, a new one without ID, from its title, (repeat, weekdays, day) and
    /// goal; one repeating on other days goes to their end
    fn routine_save(
        self: &Rc<Self>,
        id: &str,
        title: &str,
        (repeat, weekdays, day): (i16, i16, NaiveDate),
        goal_id: &str,
        variants: &[SharedString],
    ) {
        self.change(|conn| {
            let others = routines::list(conn)?;
            let mut routine = match id.is_empty() {
                true => Routine::new(goal_id.to_string(), 0, title, variants, 0),
                false => routines::get(conn, id)?,
            };
            let rows = |routine: &Routine| -> Vec<i16> {
                (0..=YEARLY_ROW)
                    .filter(|row| routine.in_row(*row))
                    .collect()
            };
            let before = rows(&routine);
            routine.set(title, variants);
            routine.goal_id = goal_id.to_string();
            routine.set_repeat(repeat, weekdays, day);
            let after = rows(&routine);
            if id.is_empty() || after != before {
                routine.position = others
                    .iter()
                    .filter(|other| other.id != routine.id)
                    .filter(|other| after.iter().any(|row| other.in_row(*row)))
                    .map(|other| other.position + 1)
                    .max()
                    .unwrap_or_default();
            }
            routines::save(conn, routine)
        });
    }

    fn routine_remove(self: &Rc<Self>, id: &str) {
        self.change(|conn| {
            let mut routine = routines::get(conn, id)?;
            routine.deleted = true;
            routines::save(conn, routine)
        });
    }

    /// Moves a recurring task from (row, index) to before (row, index) of the plan, only weekly ones
    /// and those every two weeks to another weekday
    fn routine_move(self: &Rc<Self>, from_row: i16, from: usize, to_row: i16, to: usize) {
        self.change(|conn| {
            let row = |all: Vec<Routine>, row: i16| -> Vec<Routine> {
                all.into_iter()
                    .filter(|routine| routine.in_row(row))
                    .collect()
            };
            let mut source = row(routines::list(conn)?, from_row);
            if from >= source.len() {
                return Ok(());
            }
            let mut routine = source.remove(from);

            if from_row == to_row {
                // the target index counts the moved routine when it stays in its row
                let to = if to > from { to - 1 } else { to };
                source.insert(to.min(source.len()), routine);
                return renumber(conn, source);
            }

            if !matches!(routine.repeat, WEEKLY | BIWEEKLY)
                || to_row >= MONTHLY_ROW
                || routine.in_row(to_row)
            {
                return Ok(());
            }
            let weekdays = routine.weekdays & !bit(from_row) | bit(to_row);
            let day = routine.day.unwrap_or_else(|| self.today());
            routine.set_repeat(routine.repeat, weekdays, day);
            routines::save(conn, routine.clone())?;
            renumber(conn, source)?;
            // the other routines of the target row as renumbered in the source row
            let mut target: Vec<Routine> = row(routines::list(conn)?, to_row)
                .into_iter()
                .filter(|other| other.id != routine.id)
                .collect();
            target.insert(to.min(target.len()), routine);
            renumber(conn, target)
        });
    }
}

/// Months since the start of the era, to count months between days
fn months(day: NaiveDate) -> i32 {
    day.year() * 12 + day.month0() as i32
}

/// Numbers the recurring tasks of a row of the plan in their order
fn renumber(conn: &mut SqliteConnection, day: Vec<Routine>) -> QueryResult<()> {
    for (position, mut routine) in day.into_iter().enumerate() {
        if routine.position != position as i32 {
            routine.position = position as i32;
            routines::save(conn, routine)?;
        }
    }

    Ok(())
}

/// Completes a task at `time`, the routine's next task uses its next variant
fn complete(conn: &mut SqliteConnection, id: &str, time: NaiveDateTime) -> QueryResult<()> {
    let mut task = tasks::get(conn, id)?;
    task.completed_at = Some(time);
    if let Some(routine_id) = &task.routine_id
        && let Some(mut routine) = routines::get(conn, routine_id).optional()?
    {
        routine.next_variant += 1;
        routines::save(conn, routine)?;
    }
    tasks::save_completed(conn, task)
}

/// Stored UTC time of the local time `minutes` from the midnight starting `day`
fn at(day: NaiveDate, minutes: i32) -> Option<NaiveDateTime> {
    let time = NaiveTime::from_num_seconds_from_midnight_opt(u32::try_from(minutes).ok()? * 60, 0)?;

    Some(
        day.and_time(time)
            .and_local_timezone(Local)
            .earliest()?
            .naive_utc(),
    )
}

/// Ends the running entry, only if it belongs to `task` when one is given
fn stop(conn: &mut SqliteConnection, task: Option<&str>) -> QueryResult<()> {
    match entries::running(conn)? {
        Some(mut entry) if task.is_none_or(|task| task == entry.task_id) => {
            entry.ended_at = Some(Utc::now().naive_utc());
            entries::save(conn, entry)
        }
        _ => Ok(()),
    }
}
