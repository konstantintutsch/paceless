-- Existing routines repeat weekly on their weekday
ALTER TABLE routines ADD COLUMN repeat SMALLINT NOT NULL DEFAULT 0;
ALTER TABLE routines ADD COLUMN weekdays SMALLINT NOT NULL DEFAULT 0;
ALTER TABLE routines ADD COLUMN day DATE;
UPDATE routines SET weekdays = 1 << weekday;
