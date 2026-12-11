//! Backups: the whole database as the bytes of one SQLite file.
//!
//! A backup is the database itself, not a second description of it, so it
//! can never fall out of step with what the app stores.

use rusqlite::MAIN_DB;
use rusqlite::backup::{Backup, StepResult};

use crate::error::{Error, Result};
use crate::store::Store;

const NOT_A_BACKUP: &str = "This file is not a G.R.A.P. backup.";

impl Store {
    /// Everything in the database, as the bytes of a SQLite file.
    pub fn to_bytes(&mut self) -> Result<Vec<u8>> {
        Ok(self.conn.serialize(MAIN_DB)?.to_vec())
    }

    /// Opens the database held in `bytes`, such as a backup file, in memory
    /// and brings its schema up to date.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut bytes = bytes.to_vec();
        // Bytes 18 and 19 of a SQLite file say how it is journaled. A file
        // saved from the app says "write-ahead log", which a database in
        // memory can't use, so say "rollback journal" instead.
        if let Some(journal) = bytes.get_mut(18..20) {
            journal.fill(1);
        }
        let mut conn = rusqlite::Connection::open_in_memory()?;
        // Anything SQLite can't read as a database with our tables is refused.
        let ours = conn
            .deserialize_read_exact(MAIN_DB, bytes.as_slice(), bytes.len(), false)
            .and_then(|()| {
                conn.query_row(
                    "SELECT COUNT(*) FROM sqlite_schema WHERE name IN ('habits', 'check_ins')",
                    [],
                    |row| row.get::<_, i64>(0),
                )
            });
        if !matches!(ours, Ok(2)) {
            return Err(Error::InvalidBackup(NOT_A_BACKUP.to_owned()));
        }
        Self::init(conn)
    }

    /// Replaces everything in this database with the contents of `other`.
    pub fn replace_with(&mut self, other: &Store) -> Result<()> {
        let backup = Backup::new(&other.conn, &mut self.conn)?;
        // A negative number copies every page in one step.
        if backup.step(-1)? != StepResult::Done {
            return Err(Error::InvalidBackup(
                "The database is busy, so nothing was replaced.".to_owned(),
            ));
        }
        drop(backup);
        self.replaced += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, Weekday};

    use super::*;
    use crate::goal::GoalDraft;
    use crate::habit::HabitDraft;
    use crate::settings::{Settings, Theme};

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    /// A store with one of everything.
    fn fill(store: &Store) {
        let evening = store.add_list("Evening").unwrap();
        let mut draft = HabitDraft::new("Read", d(1));
        draft.list = Some(evening.id);
        let read = store.add_habit(&draft).unwrap();
        store.set_done(read.id, d(2), true).unwrap();
        store.set_done(read.id, d(4), true).unwrap();
        let goal = store
            .add_goal(&GoalDraft::new("Read 12 books", 12.0))
            .unwrap();
        store.log_progress(goal.id, d(3), 2.0).unwrap();
        store
            .save_settings(&Settings {
                theme: Theme::Dark,
                first_day_of_week: Weekday::Sun,
            })
            .unwrap();
    }

    /// Everything a user would see, as text, to compare two stores.
    fn contents(store: &Store) -> String {
        let habits = store.habits(true).unwrap();
        let check_ins: Vec<_> = habits
            .iter()
            .map(|habit| store.check_in_dates(habit.id).unwrap())
            .collect();
        let goals = store.goals(true).unwrap();
        let entries: Vec<_> = goals
            .iter()
            .map(|goal| store.goal_entries(goal.id).unwrap())
            .collect();
        format!(
            "{:?}\n{habits:?}\n{check_ins:?}\n{goals:?}\n{entries:?}\n{:?}",
            store.lists().unwrap(),
            store.settings().unwrap(),
        )
    }

    #[test]
    fn a_backup_holds_everything() {
        let mut original = Store::open_in_memory().unwrap();
        fill(&original);
        let copy = Store::from_bytes(&original.to_bytes().unwrap()).unwrap();
        assert_eq!(contents(&copy), contents(&original));
        assert!(contents(&copy).contains("Read 12 books"));
    }

    #[test]
    fn a_backup_of_a_database_on_disk_opens() {
        let path = std::env::temp_dir().join(format!("grap-test-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut on_disk = Store::open(&path).unwrap();
        fill(&on_disk);
        let bytes = on_disk.to_bytes().unwrap();
        let copy = Store::from_bytes(&bytes).unwrap();
        assert_eq!(contents(&copy), contents(&on_disk));

        // And back onto the disk, over other data.
        on_disk
            .delete_habit(on_disk.habits(true).unwrap()[0].id)
            .unwrap();
        assert_ne!(contents(&copy), contents(&on_disk));
        on_disk.replace_with(&copy).unwrap();
        assert_eq!(contents(&copy), contents(&on_disk));
        drop(on_disk);
        let reopened = Store::open(&path).unwrap();
        assert_eq!(contents(&copy), contents(&reopened));
        drop(reopened);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn replacing_changes_the_revision_and_keeps_the_store_usable() {
        let mut backup = Store::open_in_memory().unwrap();
        fill(&backup);
        let mut store = Store::open_in_memory().unwrap();
        store.add_habit(&HabitDraft::new("Old", d(1))).unwrap();
        let before = store.revision();

        store.replace_with(&backup).unwrap();
        assert!(store.revision() > before);
        assert_eq!(contents(&store), contents(&backup));

        // Still a working database: deleting a list frees its habits.
        let list = store.lists().unwrap()[0].id;
        store.delete_list(list).unwrap();
        assert_eq!(store.habits(true).unwrap()[0].list, None);
        // The backup it came from is untouched.
        assert_eq!(backup.to_bytes().unwrap().len() % 512, 0);
        assert_eq!(backup.lists().unwrap().len(), 1);
    }

    #[test]
    fn refuses_files_that_are_not_backups() {
        for bytes in [
            &b""[..],
            b"hello",
            b"{\"format\": \"grap-backup\"}",
            &[0u8; 4096],
        ] {
            assert!(matches!(
                Store::from_bytes(bytes),
                Err(Error::InvalidBackup(_))
            ));
        }
        // A real SQLite file, but someone else's.
        let mut other = rusqlite::Connection::open_in_memory().unwrap();
        other.execute_batch("CREATE TABLE t (n INTEGER);").unwrap();
        let bytes = other.serialize(MAIN_DB).unwrap().to_vec();
        assert!(matches!(
            Store::from_bytes(&bytes),
            Err(Error::InvalidBackup(_))
        ));
    }

    #[test]
    fn refuses_a_backup_from_a_newer_version() {
        let mut newer = Store::open_in_memory().unwrap();
        newer.conn.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(
            Store::from_bytes(&newer.to_bytes().unwrap()),
            Err(Error::SchemaTooNew { .. })
        ));
    }
}
