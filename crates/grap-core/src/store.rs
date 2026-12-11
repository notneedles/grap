//! Local SQLite storage.

use std::path::Path;

use rusqlite::Connection;

use crate::error::{Error, Result};

/// Schema migrations, applied in order. The database's `user_version` pragma
/// records how many have run. Never edit a migration once released: add a
/// new one instead.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/001_habits.sql"),
    include_str!("migrations/002_goals.sql"),
    include_str!("migrations/003_settings.sql"),
    include_str!("migrations/004_reminders.sql"),
    include_str!("migrations/005_lists.sql"),
    include_str!("migrations/006_no_reminders.sql"),
];

/// A handle to the local database.
pub struct Store {
    pub(crate) conn: Connection,
    /// How many times a backup replaced the contents.
    pub(crate) replaced: u64,
}

impl Store {
    /// Opens (or creates) the database at `path` and brings its schema up to date.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init(conn)
    }

    /// Opens a fresh database that lives only in memory. Useful for tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    pub(crate) fn init(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        let mut store = Self { conn, replaced: 0 };
        store.migrate(MIGRATIONS)?;
        Ok(store)
    }

    /// The schema version of the open database.
    pub fn schema_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))?)
    }

    /// A number that grows every time this handle changes the data. While
    /// it stays the same, anything read earlier is still current, so
    /// callers can keep results instead of reading them again.
    pub fn revision(&self) -> u64 {
        self.conn.total_changes() + self.replaced
    }

    fn migrate(&mut self, migrations: &[&str]) -> Result<()> {
        let current = self.schema_version()?;
        let known = migrations.len() as i64;
        if current > known {
            return Err(Error::SchemaTooNew {
                found: current,
                known,
            });
        }

        let tx = self.conn.transaction()?;
        for (index, sql) in migrations.iter().enumerate().skip(current as usize) {
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", index as i64 + 1)?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_database_is_at_latest_schema() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len() as i64);
    }

    #[test]
    fn migrations_run_once_and_in_order() {
        // A bare database, without the app's own migrations applied.
        let mut store = Store {
            conn: Connection::open_in_memory().unwrap(),
            replaced: 0,
        };
        let steps = ["CREATE TABLE t (n INTEGER);", "INSERT INTO t VALUES (1);"];
        store.migrate(&steps).unwrap();
        store.migrate(&steps).unwrap();

        let rows: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM t", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1);
        assert_eq!(store.schema_version().unwrap(), 2);
    }

    #[test]
    fn a_database_from_0_1_1_keeps_its_habits() {
        // 0.1.1 stopped at migration 5 and habits could have a reminder.
        let mut store = Store {
            conn: Connection::open_in_memory().unwrap(),
            replaced: 0,
        };
        store.migrate(&MIGRATIONS[..5]).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO habits (name, description, schedule, start_date, created_at, reminder)
                 VALUES ('Read', '', '{\"kind\":\"daily\"}', '2026-12-01', '2026-12-01T08:00:00Z', '20:30:00')",
                [],
            )
            .unwrap();
        let schedule: String = store
            .conn
            .query_row("SELECT schedule FROM habits", [], |r| r.get(0))
            .unwrap();
        assert!(serde_json::from_str::<crate::Schedule>(&schedule).is_ok());

        store.migrate(MIGRATIONS).unwrap();
        let habits = store.habits(true).unwrap();
        assert_eq!(habits.len(), 1);
        assert_eq!(habits[0].name, "Read");
    }

    #[test]
    fn revision_grows_only_on_changes() {
        let store = Store::open_in_memory().unwrap();
        let before = store.revision();
        store.lists().unwrap();
        assert_eq!(store.revision(), before);
        store.add_list("Morning").unwrap();
        assert!(store.revision() > before);
    }

    #[test]
    fn refuses_a_newer_schema() {
        let mut store = Store::open_in_memory().unwrap();
        store.conn.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(
            store.migrate(&[]),
            Err(Error::SchemaTooNew {
                found: 99,
                known: 0
            })
        ));
    }

    #[test]
    fn open_creates_the_file_and_parent_folders() {
        let dir = std::env::temp_dir().join(format!("grap-test-{}", std::process::id()));
        let path = dir.join("nested").join("grap.sqlite3");
        Store::open(&path).unwrap();
        assert!(path.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
