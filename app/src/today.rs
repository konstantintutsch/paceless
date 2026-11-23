//! Order of the days: routines add their tasks on top of their weekday, unfinished tasks move
//! below them on the next day. Due tasks move to today and right below its recurring tasks on top.

use chrono::{Datelike, NaiveDate};
use diesel::prelude::*;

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
) -> QueryResult<()> {
    for (position, mut task) in tasks.into_iter().enumerate() {
        if task.position != position as i32 {
            task.position = position as i32;
            tasks::save(conn, task)?;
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

/// Puts due tasks right below the recurring tasks on top, the most overdue first and those due on
/// the same day in their order
pub fn arrange(open: Vec<Task>, today: NaiveDate) -> Vec<Task> {
    let (mut due, mut rest): (Vec<Task>, Vec<Task>) = open
        .into_iter()
        .partition(|task| task.due_from().is_some_and(|from| from <= today));
    due.sort_by_key(|task| task.due);
    let top = rest
        .iter()
        .take_while(|task| task.routine_id.is_some())
        .count();
    rest.splice(top..top, due);
    rest
}

/// Moves today's routine tasks and below them unfinished tasks of earlier days to the top of
/// today, then due tasks of coming days to today and every due task right below the recurring
/// tasks. Changes nothing when run again on the same day.
pub fn prepare(conn: &mut SqliteConnection, today: NaiveDate) -> QueryResult<()> {
    let mut left = tasks::open_before(conn, today)?;
    left.extend(
        tasks::open_after(conn, today)?
            .into_iter()
            .filter(|task| task.due_from().is_some_and(|from| from <= today)),
    );
    for task in &mut left {
        task.day = today;
    }

    let mut top = Vec::new();

    for routine in routines::list(conn)? {
        let id = routine.task_id(today);
        if routine.weekday != weekday(today)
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

    let listed: Vec<Task> = top.iter().cloned().chain(open(conn, today)?).collect();
    let arranged = arrange(listed.clone(), today);
    if top.is_empty()
        && arranged
            .iter()
            .map(|task| &task.id)
            .eq(listed.iter().map(|task| &task.id))
    {
        return Ok(());
    }

    for task in top {
        tasks::save(conn, task)?;
    }

    renumber(conn, arranged)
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
}
