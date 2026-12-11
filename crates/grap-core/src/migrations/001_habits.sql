CREATE TABLE habits (
    id          INTEGER PRIMARY KEY,
    name        TEXT    NOT NULL,
    description TEXT    NOT NULL DEFAULT '',
    schedule    TEXT    NOT NULL, -- JSON, see grap_core::Schedule
    start_date  TEXT    NOT NULL, -- YYYY-MM-DD
    created_at  TEXT    NOT NULL, -- RFC 3339, UTC
    archived    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE check_ins (
    habit_id INTEGER NOT NULL REFERENCES habits (id) ON DELETE CASCADE,
    date     TEXT    NOT NULL, -- YYYY-MM-DD, the user's local date
    PRIMARY KEY (habit_id, date)
) WITHOUT ROWID;

CREATE INDEX check_ins_by_date ON check_ins (date);
