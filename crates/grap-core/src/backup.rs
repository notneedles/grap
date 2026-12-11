//! Export everything to a JSON file and import it back.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::goal::GoalDraft;
use crate::habit::HabitDraft;
use crate::list::{self, ListId};
use crate::schedule::Schedule;
use crate::settings::Settings;
use crate::store::Store;

/// Written into every backup so other JSON files are recognized as such.
pub const BACKUP_FORMAT: &str = "grap-backup";
/// The backup layout this version writes and the newest it can read.
pub const BACKUP_VERSION: u32 = 1;

/// All of a user's data, ready to be written as JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    pub format: String,
    pub version: u32,
    pub exported_at: DateTime<Utc>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub lists: Vec<BackupList>,
    #[serde(default)]
    pub habits: Vec<BackupHabit>,
    #[serde(default)]
    pub goals: Vec<BackupGoal>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackupList {
    pub name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackupHabit {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub schedule: Schedule,
    pub start_date: NaiveDate,
    /// Optional, so backups made before reminders existed still load.
    #[serde(default)]
    pub reminder: Option<NaiveTime>,
    /// The name of the list it's in, one of the backup's `lists`.
    #[serde(default)]
    pub list: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub archived: bool,
    /// The days it was done.
    #[serde(default)]
    pub check_ins: Vec<NaiveDate>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackupGoal {
    pub name: String,
    #[serde(default)]
    pub unit: String,
    pub target: f64,
    #[serde(default)]
    pub deadline: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub entries: Vec<BackupEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackupEntry {
    pub date: NaiveDate,
    pub amount: f64,
}

/// What an import brought in, to tell the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportSummary {
    pub lists: usize,
    pub habits: usize,
    pub check_ins: usize,
    pub goals: usize,
    pub entries: usize,
}

impl Backup {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a backup always serializes")
    }

    /// Reads a backup, refusing files that aren't G.R.A.P. backups or come
    /// from a newer version.
    pub fn from_json(json: &str) -> Result<Self> {
        #[derive(Deserialize)]
        struct Header {
            format: Option<String>,
            version: Option<u32>,
        }
        let header: Header = serde_json::from_str(json)
            .map_err(|_| Error::InvalidBackup("This file isn't valid JSON.".into()))?;
        if header.format.as_deref() != Some(BACKUP_FORMAT) {
            return Err(Error::InvalidBackup(
                "This file isn't a G.R.A.P. backup.".into(),
            ));
        }
        match header.version {
            Some(version) if version > BACKUP_VERSION => {
                return Err(Error::InvalidBackup(format!(
                    "This backup comes from a newer version of G.R.A.P. (format {version}). \
                     Update the app to import it."
                )));
            }
            None => return Err(Error::InvalidBackup("The backup has no version.".into())),
            Some(_) => {}
        }
        serde_json::from_str(json)
            .map_err(|error| Error::InvalidBackup(format!("The backup is damaged: {error}")))
    }
}

impl Store {
    /// Collects all data into a [`Backup`].
    pub fn export_backup(&self) -> Result<Backup> {
        let lists = self.lists()?;
        let list_names: HashMap<ListId, &str> = lists
            .iter()
            .map(|list| (list.id, list.name.as_str()))
            .collect();
        let habits = self
            .habits(true)?
            .into_iter()
            .map(|habit| {
                Ok(BackupHabit {
                    check_ins: self.check_in_dates(habit.id)?,
                    name: habit.name,
                    description: habit.description,
                    schedule: habit.schedule,
                    start_date: habit.start_date,
                    reminder: habit.reminder,
                    list: habit
                        .list
                        .and_then(|id| list_names.get(&id))
                        .map(|name| (*name).to_owned()),
                    created_at: habit.created_at,
                    archived: habit.archived,
                })
            })
            .collect::<Result<_>>()?;

        let goals = self
            .goals(true)?
            .into_iter()
            .map(|goal| {
                let mut entries: Vec<BackupEntry> = self
                    .goal_entries(goal.id)?
                    .into_iter()
                    .map(|entry| BackupEntry {
                        date: entry.date,
                        amount: entry.amount,
                    })
                    .collect();
                entries.reverse(); // oldest first reads more naturally in a file
                Ok(BackupGoal {
                    name: goal.name,
                    unit: goal.unit,
                    target: goal.target,
                    deadline: goal.deadline,
                    created_at: goal.created_at,
                    archived: goal.archived,
                    entries,
                })
            })
            .collect::<Result<_>>()?;

        Ok(Backup {
            format: BACKUP_FORMAT.to_owned(),
            version: BACKUP_VERSION,
            exported_at: Utc::now(),
            settings: self.settings()?,
            lists: lists
                .iter()
                .map(|list| BackupList {
                    name: list.name.clone(),
                    created_at: list.created_at,
                })
                .collect(),
            habits,
            goals,
        })
    }

    /// Replaces **all** data with the backup's. Everything is checked first
    /// and written in one transaction: if anything is wrong, nothing changes.
    pub fn import_backup(&self, backup: &Backup) -> Result<ImportSummary> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch(
            "DELETE FROM check_ins; DELETE FROM habits; DELETE FROM lists;
             DELETE FROM goal_entries; DELETE FROM goals;",
        )?;

        let mut summary = ImportSummary::default();
        // List names are unique ignoring case, like in the database.
        let mut list_ids: HashMap<String, i64> = HashMap::new();
        for list in &backup.lists {
            let name = list::validated_name(&list.name)
                .map_err(|error| invalid_item("list", &list.name, error))?;
            if list_ids.contains_key(&name.to_lowercase()) {
                return Err(Error::InvalidBackup(format!(
                    "The list \"{name}\" appears twice."
                )));
            }
            tx.execute(
                "INSERT INTO lists (name, created_at) VALUES (?1, ?2)",
                params![name, list.created_at],
            )?;
            list_ids.insert(name.to_lowercase(), tx.last_insert_rowid());
            summary.lists += 1;
        }

        for habit in &backup.habits {
            let draft = HabitDraft {
                name: habit.name.clone(),
                description: habit.description.clone(),
                schedule: habit.schedule,
                start_date: habit.start_date,
                reminder: habit.reminder,
                list: None,
            }
            .validated()
            .map_err(|error| invalid_item("habit", &habit.name, error))?;
            let list_id = match &habit.list {
                None => None,
                Some(name) => {
                    Some(*list_ids.get(&name.trim().to_lowercase()).ok_or_else(|| {
                        Error::InvalidBackup(format!(
                            "The habit \"{}\" is in a list that isn't in the backup: \"{name}\".",
                            habit.name
                        ))
                    })?)
                }
            };
            tx.execute(
                "INSERT INTO habits
                 (name, description, schedule, start_date, created_at, archived, reminder, list_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    draft.name,
                    draft.description,
                    serde_json::to_string(&draft.schedule).expect("a schedule always serializes"),
                    draft.start_date,
                    habit.created_at,
                    habit.archived,
                    draft.reminder,
                    list_id,
                ],
            )?;
            let id = tx.last_insert_rowid();
            for date in &habit.check_ins {
                summary.check_ins += tx.execute(
                    "INSERT OR IGNORE INTO check_ins (habit_id, date) VALUES (?1, ?2)",
                    params![id, date],
                )?;
            }
            summary.habits += 1;
        }

        for goal in &backup.goals {
            let draft = GoalDraft {
                name: goal.name.clone(),
                unit: goal.unit.clone(),
                target: goal.target,
                deadline: goal.deadline,
            }
            .validated()
            .map_err(|error| invalid_item("goal", &goal.name, error))?;
            tx.execute(
                "INSERT INTO goals (name, unit, target, deadline, created_at, archived)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    draft.name,
                    draft.unit,
                    draft.target,
                    draft.deadline,
                    goal.created_at,
                    goal.archived,
                ],
            )?;
            let id = tx.last_insert_rowid();
            for entry in &goal.entries {
                if !entry.amount.is_finite() {
                    return Err(Error::InvalidBackup(format!(
                        "The goal \"{}\" has an amount that isn't a number.",
                        goal.name
                    )));
                }
                tx.execute(
                    "INSERT INTO goal_entries (goal_id, date, amount) VALUES (?1, ?2, ?3)",
                    params![id, entry.date, entry.amount],
                )?;
                summary.entries += 1;
            }
            summary.goals += 1;
        }

        tx.execute(
            "INSERT INTO settings (key, value) VALUES ('app', ?1)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [serde_json::to_string(&backup.settings).expect("settings always serialize")],
        )?;
        tx.commit()?;
        Ok(summary)
    }
}

fn invalid_item(kind: &str, name: &str, error: Error) -> Error {
    match error {
        Error::Invalid(reason) => {
            Error::InvalidBackup(format!("The {kind} \"{name}\" can't be imported: {reason}"))
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use chrono::Weekday;

    use super::*;
    use crate::settings::Theme;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    /// A store with a bit of everything in it.
    fn filled_store() -> Store {
        let store = Store::open_in_memory().unwrap();
        let evening = store.add_list("Evening").unwrap();
        store.add_list("Empty").unwrap();
        let mut draft = HabitDraft::new("Read", d(1));
        draft.schedule = Schedule::TimesPerWeek { times: 3 };
        draft.reminder = NaiveTime::from_hms_opt(20, 30, 0);
        draft.list = Some(evening.id);
        let read = store.add_habit(&draft).unwrap();
        store.set_done(read.id, d(2), true).unwrap();
        store.set_done(read.id, d(4), true).unwrap();
        let old = store.add_habit(&HabitDraft::new("Old", d(1))).unwrap();
        store.set_habit_archived(old.id, true).unwrap();

        let mut goal = GoalDraft::new("Run", 100.0);
        goal.unit = "km".into();
        goal.deadline = Some(d(31));
        let run = store.add_goal(&goal).unwrap();
        store.log_progress(run.id, d(3), 5.0).unwrap();
        store.log_progress(run.id, d(5), 7.5).unwrap();

        store
            .save_settings(&Settings {
                theme: Theme::Dark,
                first_day_of_week: Weekday::Sun,
            })
            .unwrap();
        store
    }

    /// The parts of a backup that should survive a round trip.
    fn comparable(mut backup: Backup) -> Backup {
        backup.exported_at = DateTime::<Utc>::MIN_UTC;
        backup
    }

    #[test]
    fn export_then_import_gives_the_same_data() {
        let source = filled_store();
        let backup = source.export_backup().unwrap();
        assert_eq!(backup.habits.len(), 2);
        assert_eq!(backup.habits[0].check_ins, [d(2), d(4)]);
        assert_eq!(backup.lists.len(), 2);
        assert_eq!(backup.habits[0].list.as_deref(), Some("Evening"));
        assert_eq!(backup.habits[1].list, None);
        assert_eq!(backup.goals[0].entries.len(), 2);
        assert_eq!(backup.goals[0].entries[0].date, d(3));

        let json = backup.to_json();
        let target = Store::open_in_memory().unwrap();
        let summary = target
            .import_backup(&Backup::from_json(&json).unwrap())
            .unwrap();
        assert_eq!(
            summary,
            ImportSummary {
                lists: 2,
                habits: 2,
                check_ins: 2,
                goals: 1,
                entries: 2
            }
        );
        assert_eq!(
            comparable(target.export_backup().unwrap()),
            comparable(backup)
        );
        assert_eq!(target.settings().unwrap().theme, Theme::Dark);
    }

    #[test]
    fn import_replaces_what_was_there() {
        let target = filled_store();
        let mut backup = target.export_backup().unwrap();
        backup.habits.truncate(1);
        backup.goals.clear();

        target.import_backup(&backup).unwrap();
        assert_eq!(target.habits(true).unwrap().len(), 1);
        assert!(target.goals(true).unwrap().is_empty());
    }

    #[test]
    fn a_bad_item_leaves_the_data_untouched() {
        let target = filled_store();
        let mut backup = target.export_backup().unwrap();
        backup.habits[1].name = "   ".into();

        let error = target.import_backup(&backup).unwrap_err();
        assert!(matches!(&error, Error::InvalidBackup(message) if message.contains("habit")));
        assert_eq!(target.habits(true).unwrap().len(), 2);
        assert_eq!(target.goals(true).unwrap().len(), 1);
    }

    #[test]
    fn lists_must_match_up() {
        let target = filled_store();
        let mut backup = target.export_backup().unwrap();
        backup.habits[0].list = Some("Nowhere".into());
        let error = target.import_backup(&backup).unwrap_err();
        assert!(matches!(&error, Error::InvalidBackup(message) if message.contains("Nowhere")));

        let mut backup = target.export_backup().unwrap();
        let mut twin = backup.lists[0].clone();
        twin.name = twin.name.to_uppercase();
        backup.lists.push(twin);
        let error = target.import_backup(&backup).unwrap_err();
        assert!(matches!(&error, Error::InvalidBackup(message) if message.contains("twice")));
        assert_eq!(target.lists().unwrap().len(), 2);
    }

    #[test]
    fn other_files_are_refused() {
        for (json, expected) in [
            ("not json", "isn't valid JSON"),
            (r#"{"hello": 1}"#, "isn't a G.R.A.P. backup"),
            (r#"{"format": "grap-backup"}"#, "no version"),
            (
                r#"{"format": "grap-backup", "version": 99}"#,
                "newer version",
            ),
            (
                r#"{"format": "grap-backup", "version": 1, "habits": 3}"#,
                "damaged",
            ),
        ] {
            match Backup::from_json(json) {
                Err(Error::InvalidBackup(message)) => {
                    assert!(message.contains(expected), "{json}: {message}");
                }
                other => panic!("{json}: expected InvalidBackup, got {other:?}"),
            }
        }
    }

    #[test]
    fn missing_lists_default_to_empty() {
        let json =
            r#"{"format": "grap-backup", "version": 1, "exported_at": "2026-12-11T10:00:00Z"}"#;
        let backup = Backup::from_json(json).unwrap();
        assert!(backup.lists.is_empty());
        assert!(backup.habits.is_empty());
        assert!(backup.goals.is_empty());
        assert_eq!(backup.settings, Settings::default());
    }
}
