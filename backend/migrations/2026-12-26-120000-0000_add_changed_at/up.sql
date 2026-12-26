-- When each field changed last. Existing rows changed all of theirs at `updated_at`. They keep
-- their revision, so devices do not pull all of them again.
ALTER TABLE goals ADD COLUMN changed_at JSONB NOT NULL DEFAULT '{}';
ALTER TABLE goals DISABLE TRIGGER goals_revision;
UPDATE goals SET changed_at = jsonb_build_object(
    'name', updated_at,
    'description', updated_at,
    'color', updated_at,
    'position', updated_at,
    'archived', updated_at,
    'deleted', updated_at
);
ALTER TABLE goals ENABLE TRIGGER goals_revision;
ALTER TABLE goals ALTER COLUMN changed_at DROP DEFAULT;

ALTER TABLE tasks ADD COLUMN changed_at JSONB NOT NULL DEFAULT '{}';
ALTER TABLE tasks DISABLE TRIGGER tasks_revision;
UPDATE tasks SET changed_at = jsonb_build_object(
    'goal_id', updated_at,
    'routine_id', updated_at,
    'title', updated_at,
    'description', updated_at,
    'day', updated_at,
    'due', updated_at,
    'due_early', updated_at,
    'due_moved', updated_at,
    'position', updated_at,
    'completed_at', updated_at,
    'deleted', updated_at
);
ALTER TABLE tasks ENABLE TRIGGER tasks_revision;
ALTER TABLE tasks ALTER COLUMN changed_at DROP DEFAULT;

ALTER TABLE entries ADD COLUMN changed_at JSONB NOT NULL DEFAULT '{}';
ALTER TABLE entries DISABLE TRIGGER entries_revision;
UPDATE entries SET changed_at = jsonb_build_object(
    'task_id', updated_at,
    'started_at', updated_at,
    'ended_at', updated_at,
    'deleted', updated_at
);
ALTER TABLE entries ENABLE TRIGGER entries_revision;
ALTER TABLE entries ALTER COLUMN changed_at DROP DEFAULT;

ALTER TABLE routines ADD COLUMN changed_at JSONB NOT NULL DEFAULT '{}';
ALTER TABLE routines DISABLE TRIGGER routines_revision;
UPDATE routines SET changed_at = jsonb_build_object(
    'goal_id', updated_at,
    'title', updated_at,
    'repeat', updated_at,
    'variants', updated_at,
    'next_variant', updated_at,
    'position', updated_at,
    'deleted', updated_at
);
ALTER TABLE routines ENABLE TRIGGER routines_revision;
ALTER TABLE routines ALTER COLUMN changed_at DROP DEFAULT;
