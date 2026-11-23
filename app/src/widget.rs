// The Mac widget of today's tasks only reads them from widget.json next to the database.
use chrono::NaiveDate;
use serde::Serialize;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

unsafe extern "C" {
    /// From widget.swift, which the build script compiles
    fn paceless_reload_widgets();
}

#[derive(Serialize)]
struct Snapshot<'a> {
    day: NaiveDate,
    tasks: Vec<Task<'a>>,
}

/// Task of today as the widget shows it
#[derive(Serialize)]
pub struct Task<'a> {
    pub title: &'a str,
    /// Color of its goal, none without one
    pub color: Option<&'a str>,
    pub done: bool,
}

pub struct Widget {
    path: PathBuf,
    /// Last written file, so the widget only reloads on changes
    written: RefCell<String>,
}

impl Widget {
    pub fn new(database: &Path) -> Self {
        Widget {
            path: database.with_file_name("widget.json"),
            written: RefCell::default(),
        }
    }

    /// Writes the tasks of `day` as listed and reloads the widget, if they changed
    pub fn show(&self, day: NaiveDate, tasks: Vec<Task>) {
        let json =
            serde_json::to_string(&Snapshot { day, tasks }).expect("Widget tasks are serializable");
        if *self.written.borrow() == json {
            return;
        }
        std::fs::write(&self.path, &json)
            .unwrap_or_else(|err| panic!("Failed to write {}: {err}", self.path.display()));
        unsafe { paceless_reload_widgets() };
        *self.written.borrow_mut() = json;
    }
}
