-- Reminders only fired while the app was open, so they were removed.
ALTER TABLE habits DROP COLUMN reminder;
