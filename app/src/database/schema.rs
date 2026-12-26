// @generated automatically by Diesel CLI.

diesel::table! {
    entries (id) {
        id -> Text,
        task_id -> Text,
        started_at -> Timestamp,
        ended_at -> Nullable<Timestamp>,
        updated_at -> Timestamp,
        deleted -> Bool,
        dirty -> Bool,
        changed_at -> Text,
    }
}

diesel::table! {
    goals (id) {
        id -> Text,
        name -> Text,
        color -> Text,
        position -> Integer,
        archived -> Bool,
        updated_at -> Timestamp,
        deleted -> Bool,
        dirty -> Bool,
        description -> Text,
        changed_at -> Text,
    }
}

diesel::table! {
    preferences (key) {
        key -> Text,
        value -> Text,
    }
}

diesel::table! {
    routines (id) {
        id -> Text,
        goal_id -> Text,
        title -> Text,
        weekday -> SmallInt,
        variants -> Text,
        next_variant -> Integer,
        position -> Integer,
        updated_at -> Timestamp,
        deleted -> Bool,
        dirty -> Bool,
        repeat -> SmallInt,
        weekdays -> SmallInt,
        day -> Nullable<Date>,
        changed_at -> Text,
    }
}

diesel::table! {
    tasks (id) {
        id -> Text,
        goal_id -> Text,
        routine_id -> Nullable<Text>,
        title -> Text,
        day -> Date,
        position -> Integer,
        completed_at -> Nullable<Timestamp>,
        updated_at -> Timestamp,
        deleted -> Bool,
        dirty -> Bool,
        description -> Text,
        due -> Nullable<Date>,
        due_early -> Bool,
        due_moved -> Bool,
        changed_at -> Text,
    }
}

diesel::allow_tables_to_appear_in_same_query!(entries, goals, preferences, routines, tasks,);
