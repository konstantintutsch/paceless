-- Existing goals start without a description
ALTER TABLE goals ADD COLUMN description TEXT NOT NULL DEFAULT '';
