-- When each field changed last, as JSON. Existing rows changed all of theirs at `updated_at`.
ALTER TABLE goals ADD COLUMN changed_at TEXT NOT NULL DEFAULT '{}';
ALTER TABLE tasks ADD COLUMN changed_at TEXT NOT NULL DEFAULT '{}';
ALTER TABLE entries ADD COLUMN changed_at TEXT NOT NULL DEFAULT '{}';
ALTER TABLE routines ADD COLUMN changed_at TEXT NOT NULL DEFAULT '{}';

UPDATE goals SET changed_at = json_object(
    'name', replace(updated_at, ' ', 'T') || 'Z',
    'description', replace(updated_at, ' ', 'T') || 'Z',
    'color', replace(updated_at, ' ', 'T') || 'Z',
    'position', replace(updated_at, ' ', 'T') || 'Z',
    'archived', replace(updated_at, ' ', 'T') || 'Z',
    'deleted', replace(updated_at, ' ', 'T') || 'Z'
);

UPDATE tasks SET changed_at = json_object(
    'goal_id', replace(updated_at, ' ', 'T') || 'Z',
    'routine_id', replace(updated_at, ' ', 'T') || 'Z',
    'title', replace(updated_at, ' ', 'T') || 'Z',
    'description', replace(updated_at, ' ', 'T') || 'Z',
    'day', replace(updated_at, ' ', 'T') || 'Z',
    'due', replace(updated_at, ' ', 'T') || 'Z',
    'due_early', replace(updated_at, ' ', 'T') || 'Z',
    'due_moved', replace(updated_at, ' ', 'T') || 'Z',
    'position', replace(updated_at, ' ', 'T') || 'Z',
    'completed_at', replace(updated_at, ' ', 'T') || 'Z',
    'deleted', replace(updated_at, ' ', 'T') || 'Z'
);

UPDATE entries SET changed_at = json_object(
    'task_id', replace(updated_at, ' ', 'T') || 'Z',
    'started_at', replace(updated_at, ' ', 'T') || 'Z',
    'ended_at', replace(updated_at, ' ', 'T') || 'Z',
    'deleted', replace(updated_at, ' ', 'T') || 'Z'
);

UPDATE routines SET changed_at = json_object(
    'goal_id', replace(updated_at, ' ', 'T') || 'Z',
    'title', replace(updated_at, ' ', 'T') || 'Z',
    'repeat', replace(updated_at, ' ', 'T') || 'Z',
    'variants', replace(updated_at, ' ', 'T') || 'Z',
    'next_variant', replace(updated_at, ' ', 'T') || 'Z',
    'position', replace(updated_at, ' ', 'T') || 'Z',
    'deleted', replace(updated_at, ' ', 'T') || 'Z'
);

-- Pulls every row again, with the fields this device did not know when it pulled them
DELETE FROM preferences WHERE key = 'cursor';
