-- Due tasks move up once; existing ones have not yet
ALTER TABLE tasks ADD COLUMN due_moved BOOLEAN NOT NULL DEFAULT FALSE;
