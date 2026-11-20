-- Synced rows: `dirty` marks rows changed since they were last pushed to the sync server.
-- Timestamps are UTC.

CREATE TABLE goals (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    color TEXT NOT NULL,
    position INTEGER NOT NULL,
    archived BOOLEAN NOT NULL,
    updated_at TIMESTAMP NOT NULL,
    deleted BOOLEAN NOT NULL,
    dirty BOOLEAN NOT NULL
);

CREATE TABLE tasks (
    id TEXT PRIMARY KEY NOT NULL,
    goal_id TEXT NOT NULL,
    routine_id TEXT,
    title TEXT NOT NULL,
    day DATE NOT NULL,
    position INTEGER NOT NULL,
    completed_at TIMESTAMP,
    updated_at TIMESTAMP NOT NULL,
    deleted BOOLEAN NOT NULL,
    dirty BOOLEAN NOT NULL
);

CREATE INDEX tasks_day ON tasks (day);

CREATE TABLE entries (
    id TEXT PRIMARY KEY NOT NULL,
    task_id TEXT NOT NULL,
    started_at TIMESTAMP NOT NULL,
    ended_at TIMESTAMP,
    updated_at TIMESTAMP NOT NULL,
    deleted BOOLEAN NOT NULL,
    dirty BOOLEAN NOT NULL
);

CREATE INDEX entries_started_at ON entries (started_at);

CREATE TABLE routines (
    id TEXT PRIMARY KEY NOT NULL,
    goal_id TEXT NOT NULL,
    title TEXT NOT NULL,
    weekday SMALLINT NOT NULL,
    -- one variant per line
    variants TEXT NOT NULL,
    next_variant INTEGER NOT NULL,
    position INTEGER NOT NULL,
    updated_at TIMESTAMP NOT NULL,
    deleted BOOLEAN NOT NULL,
    dirty BOOLEAN NOT NULL
);

-- Settings and sync state of this device
CREATE TABLE preferences (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);
