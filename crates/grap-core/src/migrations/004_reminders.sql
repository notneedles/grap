-- When to remind about a habit on days it's due: local time, HH:MM:SS.
-- NULL means no reminder.
ALTER TABLE habits ADD COLUMN reminder TEXT;
