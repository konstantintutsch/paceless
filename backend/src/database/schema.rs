// @generated automatically by Diesel CLI.

diesel::table! {
    entries (id) {
        id -> Uuid,
        user_id -> Uuid,
        revision -> Int8,
        task_id -> Uuid,
        started_at -> Timestamptz,
        ended_at -> Nullable<Timestamptz>,
        updated_at -> Timestamptz,
        deleted -> Bool,
    }
}

diesel::table! {
    feedback (id) {
        id -> Uuid,
        user_id -> Nullable<Uuid>,
        email -> Text,
        title -> Text,
        body -> Text,
        created_at -> Timestamptz,
        done_at -> Nullable<Timestamptz>,
    }
}

diesel::table! {
    goals (id) {
        id -> Uuid,
        user_id -> Uuid,
        revision -> Int8,
        name -> Text,
        color -> Text,
        position -> Int4,
        archived -> Bool,
        updated_at -> Timestamptz,
        deleted -> Bool,
        description -> Text,
    }
}

diesel::table! {
    password_resets (user_id) {
        user_id -> Uuid,
        code_hash -> Text,
        expires_at -> Timestamptz,
    }
}

diesel::table! {
    registrations (email) {
        email -> Text,
        password_hash -> Text,
        code_hash -> Text,
        expires_at -> Timestamptz,
    }
}

diesel::table! {
    routines (id) {
        id -> Uuid,
        user_id -> Uuid,
        revision -> Int8,
        goal_id -> Uuid,
        title -> Text,
        weekday -> Int2,
        variants -> Array<Text>,
        next_variant -> Int4,
        position -> Int4,
        updated_at -> Timestamptz,
        deleted -> Bool,
        repeat -> Int2,
        weekdays -> Int2,
        day -> Nullable<Date>,
    }
}

diesel::table! {
    sessions (id) {
        id -> Uuid,
        user_id -> Uuid,
        refresh_token_hash -> Text,
        device -> Nullable<Text>,
        operating_system -> Nullable<Text>,
        created_at -> Timestamptz,
        last_used_at -> Timestamptz,
        expires_at -> Timestamptz,
    }
}

diesel::table! {
    tasks (id) {
        id -> Uuid,
        user_id -> Uuid,
        revision -> Int8,
        goal_id -> Uuid,
        routine_id -> Nullable<Uuid>,
        title -> Text,
        day -> Date,
        position -> Int4,
        completed_at -> Nullable<Timestamptz>,
        updated_at -> Timestamptz,
        deleted -> Bool,
        description -> Text,
        due -> Nullable<Date>,
        due_early -> Bool,
        due_moved -> Bool,
    }
}

diesel::table! {
    users (id) {
        id -> Uuid,
        email -> Text,
        password_hash -> Text,
        totp_secret -> Nullable<Text>,
        totp_enabled -> Bool,
        created_at -> Timestamptz,
        admin -> Bool,
    }
}

diesel::joinable!(entries -> users (user_id));
diesel::joinable!(feedback -> users (user_id));
diesel::joinable!(goals -> users (user_id));
diesel::joinable!(password_resets -> users (user_id));
diesel::joinable!(routines -> users (user_id));
diesel::joinable!(sessions -> users (user_id));
diesel::joinable!(tasks -> users (user_id));

diesel::allow_tables_to_appear_in_same_query!(
    entries,
    feedback,
    goals,
    password_resets,
    registrations,
    routines,
    sessions,
    tasks,
    users,
);
