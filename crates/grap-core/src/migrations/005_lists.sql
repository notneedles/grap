-- Lists group habits, e.g. "Morning" or "Health". A habit is in at most one.
CREATE TABLE lists (
    id         INTEGER PRIMARY KEY,
    name       TEXT    NOT NULL UNIQUE COLLATE NOCASE,
    created_at TEXT    NOT NULL -- RFC 3339, UTC
);

-- Deleting a list keeps its habits; they just leave the list.
ALTER TABLE habits ADD COLUMN list_id INTEGER REFERENCES lists (id) ON DELETE SET NULL;

CREATE INDEX habits_by_list ON habits (list_id);
