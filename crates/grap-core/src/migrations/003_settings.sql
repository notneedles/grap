-- App settings as one JSON document, see grap_core::Settings.
-- Missing fields take their defaults, so new settings need no migration.
CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) WITHOUT ROWID;
