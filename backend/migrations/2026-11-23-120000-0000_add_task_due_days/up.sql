-- Existing tasks start without a due day
ALTER TABLE tasks ADD COLUMN due DATE;
ALTER TABLE tasks ADD COLUMN due_early BOOLEAN NOT NULL DEFAULT FALSE;
