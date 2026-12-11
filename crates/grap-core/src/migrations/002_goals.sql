CREATE TABLE goals (
    id         INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL,
    unit       TEXT    NOT NULL DEFAULT '', -- e.g. "pages", "km"
    target     REAL    NOT NULL,
    deadline   TEXT,                        -- YYYY-MM-DD, optional
    created_at TEXT    NOT NULL,            -- RFC 3339, UTC
    archived   INTEGER NOT NULL DEFAULT 0
);

-- Progress is logged as amounts; a goal's progress is their sum.
-- Negative amounts correct earlier mistakes.
CREATE TABLE goal_entries (
    id      INTEGER PRIMARY KEY,
    goal_id INTEGER NOT NULL REFERENCES goals (id) ON DELETE CASCADE,
    date    TEXT    NOT NULL, -- YYYY-MM-DD, the user's local date
    amount  REAL    NOT NULL
);

CREATE INDEX goal_entries_by_goal ON goal_entries (goal_id, date);
