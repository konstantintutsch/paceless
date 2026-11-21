//! Changes made in the views

use chrono::{Local, NaiveDate, Utc};
use diesel::prelude::*;
use slint::{ComponentHandle, Model, SharedString, VecModel};
use std::rc::Rc;

use crate::app::{App, PALETTE, calendar_day, hex};
use crate::database::manager::{entries, goals, routines, tasks};
use crate::models::entries::Entry;
use crate::models::goals::Goal;
use crate::models::routines::Routine;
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

        on!(on_add, |app, task, top| app
            .add(&task.title, &task.goal_id, top)
            .into());
        on!(on_edit, |app, id, title, goal_id| app
            .edit(&id, &title, &goal_id));
        on!(on_remove, |app, id| app.remove(&id));
        on!(on_move, |app, from, to| app
            .move_task(from as usize, to as usize));
        on!(on_toggle, |app| app.toggle());
        on!(on_done, |app| app.done());
        on!(on_calendar_add, |app, day, task| app.calendar_add(
            day as i64,
            &task.title,
            &task.goal_id
        ));
        on!(on_calendar_move, |app, from_day, from, to_day, to| app
            .calendar_move(
                from_day as i64,
                from as usize,
                to_day as i64,
                to as usize
            ));
        on!(on_calendar_turn, |app, by| {
            let window = app.window();
            let store = window.global::<Store>();
            store.set_calendar_start(store.get_calendar_start() + by);
            app.refresh();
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
        on!(on_goal_add, |app, name| app.goal_add(&name));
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
        on!(on_routine_save, |app, id, title, weekday, goal_id| {
            let variants: Vec<SharedString> = variants.iter().collect();
            app.routine_save(&id, &title, weekday as i16, &goal_id, &variants)
        });
        on!(on_routine_move, |app,
                              from_weekday,
                              from,
                              to_weekday,
                              to| app
            .routine_move(
                from_weekday as i16,
                from as usize,
                to_weekday as i16,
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

    /// Returns the ID of the new task
    fn add(self: &Rc<Self>, title: &str, goal_id: &str, top: bool) -> String {
        let today = self.today();
        let task = Task::new(goal_id.to_string(), title.trim().to_string(), today);
        let id = task.id.clone();

        self.change(|conn| {
            let mut open = today::open(conn, today)?;
            open.insert(if top { 0 } else { open.len() }, task.clone());
            tasks::save(conn, task)?;
            today::renumber(conn, open)
        });

        id
    }

    fn edit(self: &Rc<Self>, id: &str, title: &str, goal_id: &str) {
        self.change(|conn| {
            let mut task = tasks::get(conn, id)?;
            task.title = title.trim().to_string();
            task.goal_id = goal_id.to_string();
            tasks::save(conn, task)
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

    /// Moves a task of today's list, done ones first, so it ends up at `to`
    fn move_task(self: &Rc<Self>, from: usize, to: usize) {
        let today = self.today();

        self.change(|conn| {
            let mut listed = tasks::between(conn, today, today)?;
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

            today::renumber(conn, open)
        });
    }

    /// Starts or pauses working on the focus task
    fn toggle(self: &Rc<Self>) {
        let Some(focus) = self.focus() else {
            return;
        };

        self.change(|conn| match entries::running(conn)? {
            Some(_) => stop(conn, None),
            None => entries::save(conn, Entry::start(focus)),
        });
    }

    /// Completes the focus task, the next one becomes the focus
    fn done(self: &Rc<Self>) {
        let Some(focus) = self.focus() else {
            return;
        };

        self.change(|conn| {
            stop(conn, Some(&focus))?;
            let mut task = tasks::get(conn, &focus)?;
            task.completed_at = Some(Utc::now().naive_utc());
            // the routine's next task uses its next variant
            if let Some(routine_id) = &task.routine_id
                && let Some(mut routine) = routines::get(conn, routine_id).optional()?
            {
                routine.next_variant += 1;
                routines::save(conn, routine)?;
            }
            tasks::save(conn, task)
        });
    }

    /// Day at `index` of the shown calendar days, only coming days can be changed
    fn calendar_day(&self, index: i64) -> Option<NaiveDate> {
        let today = self.today();
        let start = self.window().global::<Store>().get_calendar_start();

        Some(calendar_day(today, start, index)).filter(|day| *day > today)
    }

    fn calendar_add(self: &Rc<Self>, day: i64, title: &str, goal_id: &str) {
        let Some(day) = self.calendar_day(day) else {
            return;
        };

        self.change(|conn| {
            let mut task = Task::new(goal_id.to_string(), title.trim().to_string(), day);
            task.position = tasks::between(conn, day, day)?.len() as i32;
            tasks::save(conn, task)
        });
    }

    /// Moves a planned task from (day, index) to before (day, index)
    fn calendar_move(self: &Rc<Self>, from_day: i64, from: usize, to_day: i64, to: usize) {
        let (Some(from_day), Some(to_day)) =
            (self.calendar_day(from_day), self.calendar_day(to_day))
        else {
            return;
        };

        self.change(|conn| {
            let mut source = tasks::between(conn, from_day, from_day)?;
            if from >= source.len() {
                return Ok(());
            }
            let mut task = source.remove(from);
            task.day = to_day;

            if from_day == to_day {
                // the target index counts the moved task when it stays in its day
                let to = if to > from { to - 1 } else { to };
                source.insert(to.min(source.len()), task);
                return today::renumber(conn, source);
            }

            let mut target = tasks::between(conn, to_day, to_day)?;
            target.insert(to.min(target.len()), task.clone());
            tasks::save(conn, task)?;
            today::renumber(conn, source)?;
            today::renumber(conn, target)
        });
    }

    fn goal_add(self: &Rc<Self>, name: &str) {
        self.change(|conn| {
            let goals = goals::list(conn)?;
            let active = goals.iter().filter(|goal| !goal.archived).count();
            let color = PALETTE[goals.len() % PALETTE.len()];

            goals::save(
                conn,
                Goal::new(name.trim().to_string(), color.to_string(), active as i32),
            )
        });
    }

    fn goal_save(self: &Rc<Self>, id: &str, name: &str, description: &str, color: slint::Color) {
        self.change(|conn| {
            let mut goal = goals::get(conn, id)?;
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

    /// Saves a recurring task, a new one without ID; a new day puts it at the end of that day
    fn routine_save(
        self: &Rc<Self>,
        id: &str,
        title: &str,
        weekday: i16,
        goal_id: &str,
        variants: &[SharedString],
    ) {
        self.change(|conn| {
            let position = routines::list(conn)?
                .iter()
                .filter(|routine| routine.weekday == weekday && routine.id != id)
                .count() as i32;
            let mut routine = match id.is_empty() {
                true => Routine::new(goal_id.to_string(), weekday, title, variants, position),
                false => routines::get(conn, id)?,
            };
            routine.set(title, variants);
            routine.goal_id = goal_id.to_string();
            if routine.weekday != weekday {
                routine.weekday = weekday;
                routine.position = position;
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

    /// Moves a recurring task from (weekday, index) to before (weekday, index)
    fn routine_move(self: &Rc<Self>, from_weekday: i16, from: usize, to_weekday: i16, to: usize) {
        self.change(|conn| {
            let all = routines::list(conn)?;
            let day = |weekday: i16| -> Vec<Routine> {
                all.iter()
                    .filter(|routine| routine.weekday == weekday)
                    .cloned()
                    .collect()
            };
            let mut source = day(from_weekday);
            if from >= source.len() {
                return Ok(());
            }
            let mut routine = source.remove(from);
            routine.weekday = to_weekday;

            if from_weekday == to_weekday {
                // the target index counts the moved routine when it stays in its day
                let to = if to > from { to - 1 } else { to };
                source.insert(to.min(source.len()), routine);
                return renumber(conn, source);
            }

            let mut target = day(to_weekday);
            target.insert(to.min(target.len()), routine.clone());
            routines::save(conn, routine)?;
            renumber(conn, source)?;
            renumber(conn, target)
        });
    }
}

/// Numbers the recurring tasks of a day in their order
fn renumber(conn: &mut SqliteConnection, day: Vec<Routine>) -> QueryResult<()> {
    for (position, mut routine) in day.into_iter().enumerate() {
        if routine.position != position as i32 {
            routine.position = position as i32;
            routines::save(conn, routine)?;
        }
    }

    Ok(())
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
