-- Existing tasks start without a description
ALTER TABLE tasks ADD COLUMN description TEXT NOT NULL DEFAULT '';
