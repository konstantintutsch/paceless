//! Order of the days: routines add their tasks on top of the days they repeat on, unfinished tasks move
//! below them on the next day. Due tasks move once to today, right below its recurring tasks on
//! top and the tasks due before them.

use chrono::{Datelike, NaiveDate};
use diesel::prelude::*;
use shared::sync::Change;

use crate::database::manager::{goals, routines, tasks};
use crate::models::tasks::Task;

/// Tasks of the day as listed: completed ones in the order they were completed, then the open
/// ones from the most important
pub fn sort(tasks: &mut [Task]) {
    tasks.sort_by_key(|task| {
        (
            task.completed_at.is_none(),
            task.completed_at,
            task.position,
        )
    });
}

pub fn weekday(day: NaiveDate) -> i16 {
    day.weekday().num_days_from_monday() as i16
}

/// Saves the tasks whose position changed, numbered in the given order
pub fn renumber(
    conn: &mut SqliteConnection,
    tasks: impl IntoIterator<Item = Task>,
    change: Change,
) -> QueryResult<()> {
    for (position, mut task) in tasks.into_iter().enumerate() {
        if task.position != position as i32 {
            task.position = position as i32;
            tasks::save_as(conn, task, change)?;
        }
    }

    Ok(())
}

/// Open tasks of the day by position
pub fn open(conn: &mut SqliteConnection, day: NaiveDate) -> QueryResult<Vec<Task>> {
    Ok(tasks::between(conn, day, day)?
        .into_iter()
        .filter(|task| task.completed_at.is_none())
        .collect())
}

/// Puts a task that became due right below the recurring tasks on top and the due tasks before
/// it, the most overdue first and those due on the same day in their order
fn raise(listed: &mut Vec<Task>, task: Task, today: NaiveDate) {
    let top = listed
        .iter()
        .take_while(|other| other.routine_id.is_some())
        .count();
    let before = listed[top..]
        .iter()
        .take_while(|other| other.due_on(today) && other.due <= task.due)
        .count();
    listed.insert(top + before, task);
}

/// Moves today's routine tasks and below them unfinished tasks of earlier days to the top of
/// today, then tasks that became due, also of coming days, right below the recurring tasks. Changes
/// nothing when run again on the same day.
pub fn prepare(conn: &mut SqliteConnection, today: NaiveDate) -> QueryResult<()> {
    let mut left = tasks::open_before(conn, today)?;
    left.extend(
        tasks::open_after(conn, today)?
            .into_iter()
            .filter(|task| !task.due_moved && task.due_on(today)),
    );
    for task in &mut left {
        task.day = today;
    }

    let mut top = Vec::new();

    for routine in routines::list(conn)? {
        let id = routine.task_id(today);
        if !routine.on(today)
            || tasks::exists(conn, &id)?
            // an unfinished task of the routine is done first, it keeps the variant
            || tasks::open_of_routine(conn, &routine.id)? > 0
            || left.iter().any(|task| task.routine_id.as_ref() == Some(&routine.id))
        {
            continue;
        }
        match goals::get(conn, &routine.goal_id).optional()? {
            Some(goal) if !goal.deleted && !goal.archived => {}
            _ => continue,
        }

        let mut task = Task::new(routine.goal_id.clone(), routine.task_title(0), today);
        task.id = id;
        task.routine_id = Some(routine.id);
        top.push(task);
    }
    top.append(&mut left);

    let (mut due, mut listed): (Vec<Task>, Vec<Task>) = top
        .iter()
        .cloned()
        .chain(open(conn, today)?)
        .partition(|task| !task.due_moved && task.due_on(today));
    if top.is_empty() && due.is_empty() {
        return Ok(());
    }
    for task in top {
        tasks::save_as(conn, task, Change::Automatic)?;
    }
    due.sort_by_key(|task| task.due);
    for mut task in due {
        task.due_moved = true;
        tasks::save_as(conn, task.clone(), Change::Automatic)?;
        raise(&mut listed, task, today);
    }

    renumber(conn, listed, Change::Automatic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::manager;
    use crate::models::goals::Goal;
    use crate::models::routines::Routine;

    fn connection() -> SqliteConnection {
        manager::open(std::path::Path::new(":memory:"))
    }

    fn day(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, day).unwrap()
    }

    fn titles(conn: &mut SqliteConnection, on: NaiveDate) -> Vec<String> {
        let mut tasks = tasks::between(conn, on, on).unwrap();
        sort(&mut tasks);
        tasks.into_iter().map(|task| task.title).collect()
    }

    #[test]
    fn unfinished_tasks_move_to_the_top_of_today() {
        let conn = &mut connection();
        let goal = Goal::new("Thesis".into(), "#8c9a7c".into(), 0);
        goals::save(conn, goal.clone()).unwrap();
        tasks::save(conn, Task::new(goal.id.clone(), "Planned".into(), day(18))).unwrap();
        tasks::save(
            conn,
            Task::new(goal.id.clone(), "Left over".into(), day(17)),
        )
        .unwrap();
        let mut done = Task::new(goal.id.clone(), "Done".into(), day(17));
        done.completed_at = Some(chrono::Utc::now().naive_utc());
        tasks::save(conn, done).unwrap();

        prepare(conn, day(18)).unwrap();

        assert_eq!(titles(conn, day(18)), ["Left over", "Planned"]);
        assert_eq!(titles(conn, day(17)), ["Done"]);
    }

    #[test]
    fn routines_add_one_task_per_day() {
        let conn = &mut connection();
        let goal = Goal::new("Training".into(), "#b8876c".into(), 0);
        goals::save(conn, goal.clone()).unwrap();
        let routine = Routine::new(
            goal.id.clone(),
            weekday(day(19)),
            "Quality",
            &["LT2", "VO2max"],
            0,
        );
        routines::save(conn, routine).unwrap();
        tasks::save(conn, Task::new(goal.id, "Planned".into(), day(19))).unwrap();

        prepare(conn, day(18)).unwrap();
        assert_eq!(titles(conn, day(18)), Vec::<String>::new());

        prepare(conn, day(19)).unwrap();
        prepare(conn, day(19)).unwrap();
        assert_eq!(titles(conn, day(19)), ["Quality: LT2", "Planned"]);
    }

    #[test]
    fn daily_routines_add_no_second_task_while_one_is_open() {
        let conn = &mut connection();
        let goal = Goal::new("Training".into(), "#b8876c".into(), 0);
        goals::save(conn, goal.clone()).unwrap();
        let mut routine = Routine::new(goal.id, 0, "Stretch", &[] as &[&str], 0);
        routine.set_repeat(crate::models::routines::DAILY, 1, day(19));
        routines::save(conn, routine).unwrap();

        prepare(conn, day(19)).unwrap();
        let mut task = open(conn, day(19)).unwrap().remove(0);
        task.completed_at = Some(chrono::Utc::now().naive_utc());
        tasks::save(conn, task).unwrap();
        prepare(conn, day(20)).unwrap();
        prepare(conn, day(21)).unwrap();

        assert_eq!(titles(conn, day(20)), Vec::<String>::new());
        assert_eq!(titles(conn, day(21)), ["Stretch"]);
    }

    #[test]
    fn unfinished_tasks_move_below_routine_tasks() {
        let conn = &mut connection();
        let goal = Goal::new("Training".into(), "#b8876c".into(), 0);
        goals::save(conn, goal.clone()).unwrap();
        let routine = Routine::new(goal.id.clone(), weekday(day(19)), "Quality", &["LT2"], 0);
        routines::save(conn, routine).unwrap();
        tasks::save(conn, Task::new(goal.id.clone(), "Planned".into(), day(19))).unwrap();
        tasks::save(conn, Task::new(goal.id, "Left over".into(), day(18))).unwrap();

        prepare(conn, day(19)).unwrap();

        assert_eq!(
            titles(conn, day(19)),
            ["Quality: LT2", "Left over", "Planned"]
        );
    }

    #[test]
    fn unfinished_routine_tasks_keep_their_variant() {
        let conn = &mut connection();
        let goal = Goal::new("Training".into(), "#b8876c".into(), 0);
        goals::save(conn, goal.clone()).unwrap();
        let routine = Routine::new(goal.id, weekday(day(19)), "Quality", &["LT2", "VO2max"], 0);
        routines::save(conn, routine).unwrap();

        prepare(conn, day(19)).unwrap();
        prepare(conn, day(26)).unwrap();

        assert_eq!(titles(conn, day(26)), ["Quality: LT2"]);
    }

    fn due(goal_id: &str, title: &str, on: NaiveDate, due: NaiveDate) -> Task {
        let mut task = Task::new(goal_id.into(), title.into(), on);
        task.due = Some(due);
        task
    }

    #[test]
    fn due_tasks_move_below_routine_tasks_most_overdue_first() {
        let conn = &mut connection();
        let goal = Goal::new("Training".into(), "#b8876c".into(), 0);
        goals::save(conn, goal.clone()).unwrap();
        let routine = Routine::new(goal.id.clone(), weekday(day(19)), "Quality", &["LT2"], 0);
        routines::save(conn, routine).unwrap();
        tasks::save(conn, due(&goal.id, "Overdue", day(18), day(17))).unwrap();
        tasks::save(
            conn,
            Task::new(goal.id.clone(), "Left over".into(), day(18)),
        )
        .unwrap();
        let mut planned = vec![
            Task::new(goal.id.clone(), "Planned".into(), day(19)),
            due(&goal.id, "Due first", day(19), day(19)),
            due(&goal.id, "Due second", day(19), day(19)),
            due(&goal.id, "Later", day(19), day(21)),
        ];
        for (position, task) in planned.iter_mut().enumerate() {
            task.position = position as i32;
        }
        for task in planned {
            tasks::save(conn, task).unwrap();
        }

        prepare(conn, day(19)).unwrap();
        prepare(conn, day(19)).unwrap();

        assert_eq!(
            titles(conn, day(19)),
            [
                "Quality: LT2",
                "Overdue",
                "Due first",
                "Due second",
                "Left over",
                "Planned",
                "Later"
            ]
        );
    }

    #[test]
    fn due_tasks_of_coming_days_move_to_today() {
        let conn = &mut connection();
        let goal = Goal::new("Thesis".into(), "#8c9a7c".into(), 0);
        goals::save(conn, goal.clone()).unwrap();
        tasks::save(conn, Task::new(goal.id.clone(), "Planned".into(), day(19))).unwrap();
        let mut early = due(&goal.id, "Early", day(20), day(20));
        early.due_early = true;
        tasks::save(conn, early).unwrap();
        tasks::save(conn, due(&goal.id, "Not yet", day(20), day(20))).unwrap();
        tasks::save(conn, due(&goal.id, "Overdue", day(22), day(18))).unwrap();

        prepare(conn, day(19)).unwrap();

        assert_eq!(titles(conn, day(19)), ["Overdue", "Early", "Planned"]);
        assert_eq!(titles(conn, day(20)), ["Not yet"]);
    }

    #[test]
    fn due_tasks_move_up_only_once() {
        let conn = &mut connection();
        let goal = Goal::new("Thesis".into(), "#8c9a7c".into(), 0);
        goals::save(conn, goal.clone()).unwrap();
        tasks::save(conn, Task::new(goal.id.clone(), "Planned".into(), day(19))).unwrap();
        let mut late = due(&goal.id, "Due", day(19), day(19));
        late.position = 1;
        tasks::save(conn, late).unwrap();

        prepare(conn, day(19)).unwrap();
        assert_eq!(titles(conn, day(19)), ["Due", "Planned"]);

        let mut listed = open(conn, day(19)).unwrap();
        listed.reverse();
        renumber(conn, listed, Change::User).unwrap();
        prepare(conn, day(19)).unwrap();

        assert_eq!(titles(conn, day(19)), ["Planned", "Due"]);
    }

    #[test]
    fn due_tasks_move_up_below_those_due_before_them() {
        let conn = &mut connection();
        let goal = Goal::new("Thesis".into(), "#8c9a7c".into(), 0);
        goals::save(conn, goal.clone()).unwrap();
        tasks::save(conn, due(&goal.id, "Overdue", day(19), day(18))).unwrap();
        tasks::save(conn, Task::new(goal.id.clone(), "Planned".into(), day(19))).unwrap();
        prepare(conn, day(19)).unwrap();

        let mut early = due(&goal.id, "Early", day(19), day(20));
        early.due_early = true;
        early.position = 2;
        tasks::save(conn, early).unwrap();
        prepare(conn, day(19)).unwrap();

        assert_eq!(titles(conn, day(19)), ["Overdue", "Early", "Planned"]);
    }

    /// Rows of `from` as the server has them after a sync
    fn sync(from: &mut SqliteConnection, to: &mut SqliteConnection) {
        let rows = tasks::all(from).unwrap();
        tasks::pull(to, rows.into_iter().map(Into::into).collect()).unwrap();
    }

    #[test]
    fn tasks_completed_elsewhere_stay_completed_on_their_day() {
        let (here, elsewhere) = (&mut connection(), &mut connection());
        let goal = Goal::new("Training".into(), "#b8876c".into(), 0);
        let mut routine = Routine::new(goal.id.clone(), 0, "Stretch", &[] as &[&str], 0);
        routine.set_repeat(crate::models::routines::DAILY, 1, day(17));
        for conn in [&mut *here, &mut *elsewhere] {
            goals::save(conn, goal.clone()).unwrap();
            routines::save(conn, routine.clone()).unwrap();
        }
        tasks::save(here, Task::new(goal.id, "Write".into(), day(17))).unwrap();
        sync(here, elsewhere);

        // the other device completes both tasks before this one, signed out, prepares its days
        prepare(elsewhere, day(17)).unwrap();
        for mut task in open(elsewhere, day(17)).unwrap() {
            task.completed_at = Some(chrono::Utc::now().naive_utc());
            tasks::save_completed(elsewhere, task).unwrap();
        }
        prepare(here, day(17)).unwrap();
        prepare(here, day(18)).unwrap();
        assert_eq!(open(here, day(18)).unwrap().len(), 2);

        sync(elsewhere, here);

        assert_eq!(open(here, day(18)).unwrap().len(), 0);
        let mut done = titles(here, day(17));
        done.sort();
        assert_eq!(done, ["Stretch", "Write"]);
    }
}
