//! Habits and their daily check-ins.

use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, NaiveTime, Timelike, Utc};
use rusqlite::{OptionalExtension, Row, params};

use crate::error::{Error, Result};
use crate::list::ListId;
use crate::schedule::Schedule;
use crate::store::Store;

/// Identifies a habit in the database.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HabitId(pub i64);

/// Something to do regularly.
#[derive(Clone, Debug, PartialEq)]
pub struct Habit {
    pub id: HabitId,
    pub name: String,
    pub description: String,
    pub schedule: Schedule,
    /// The first day the habit counts.
    pub start_date: NaiveDate,
    /// When to send a reminder on days it's due, in local time.
    pub reminder: Option<NaiveTime>,
    /// The list the habit belongs to, if any.
    pub list: Option<ListId>,
    pub created_at: DateTime<Utc>,
    /// Archived habits are hidden from the daily view but keep their history.
    pub archived: bool,
}

/// The editable fields of a habit.
#[derive(Clone, Debug, PartialEq)]
pub struct HabitDraft {
    pub name: String,
    pub description: String,
    pub schedule: Schedule,
    pub start_date: NaiveDate,
    pub reminder: Option<NaiveTime>,
    pub list: Option<ListId>,
}

impl HabitDraft {
    pub fn new(name: impl Into<String>, start_date: NaiveDate) -> Self {
        Self {
            name: name.into(),
            description: String::new(),
            schedule: Schedule::default(),
            start_date,
            reminder: None,
            list: None,
        }
    }

    /// Trims the text fields and checks the draft can be saved.
    pub(crate) fn validated(&self) -> Result<Self> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("Give the habit a name."));
        }
        match self.schedule {
            Schedule::Weekdays { days } if days.is_empty() => {
                return Err(Error::Invalid("Pick at least one day of the week."));
            }
            Schedule::EveryNDays { n: 0 } => {
                return Err(Error::Invalid("The number of days must be at least 1."));
            }
            Schedule::TimesPerWeek { times } if !(1..=7).contains(&times) => {
                return Err(Error::Invalid("Choose between 1 and 7 times a week."));
            }
            _ => {}
        }
        Ok(Self {
            name: name.to_owned(),
            description: self.description.trim().to_owned(),
            // Reminders go off on the minute.
            reminder: self.reminder.map(|time| {
                NaiveTime::from_hms_opt(time.hour(), time.minute(), 0).expect("a valid time")
            }),
            ..self.clone()
        })
    }
}

impl From<&Habit> for HabitDraft {
    fn from(habit: &Habit) -> Self {
        Self {
            name: habit.name.clone(),
            description: habit.description.clone(),
            schedule: habit.schedule,
            start_date: habit.start_date,
            reminder: habit.reminder,
            list: habit.list,
        }
    }
}

const HABIT_COLUMNS: &str =
    "id, name, description, schedule, start_date, created_at, archived, reminder, list_id";

fn habit_from_row(row: &Row<'_>) -> rusqlite::Result<Habit> {
    let schedule: String = row.get(3)?;
    let schedule = serde_json::from_str(&schedule).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(Habit {
        id: HabitId(row.get(0)?),
        name: row.get(1)?,
        description: row.get(2)?,
        schedule,
        start_date: row.get(4)?,
        created_at: row.get(5)?,
        archived: row.get(6)?,
        reminder: row.get(7)?,
        list: row.get::<_, Option<i64>>(8)?.map(ListId),
    })
}

fn schedule_json(schedule: &Schedule) -> String {
    serde_json::to_string(schedule).expect("a schedule always serializes")
}

impl Store {
    /// Saves a new habit.
    pub fn add_habit(&self, draft: &HabitDraft) -> Result<Habit> {
        let draft = draft.validated()?;
        let created_at = Utc::now();
        self.conn.execute(
            "INSERT INTO habits
             (name, description, schedule, start_date, created_at, reminder, list_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                draft.name,
                draft.description,
                schedule_json(&draft.schedule),
                draft.start_date,
                created_at,
                draft.reminder,
                draft.list.map(|list| list.0),
            ],
        )?;
        self.habit(HabitId(self.conn.last_insert_rowid()))
    }

    /// Replaces the editable fields of a habit.
    pub fn update_habit(&self, id: HabitId, draft: &HabitDraft) -> Result<Habit> {
        let draft = draft.validated()?;
        let changed = self.conn.execute(
            "UPDATE habits
             SET name = ?2, description = ?3, schedule = ?4, start_date = ?5, reminder = ?6,
                 list_id = ?7
             WHERE id = ?1",
            params![
                id.0,
                draft.name,
                draft.description,
                schedule_json(&draft.schedule),
                draft.start_date,
                draft.reminder,
                draft.list.map(|list| list.0),
            ],
        )?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        self.habit(id)
    }

    /// Archives or restores a habit. Its history is kept either way.
    pub fn set_habit_archived(&self, id: HabitId, archived: bool) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE habits SET archived = ?2 WHERE id = ?1",
            params![id.0, archived],
        )?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    /// Deletes a habit and all of its check-ins.
    pub fn delete_habit(&self, id: HabitId) -> Result<()> {
        let changed = self
            .conn
            .execute("DELETE FROM habits WHERE id = ?1", [id.0])?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub fn habit(&self, id: HabitId) -> Result<Habit> {
        self.conn
            .query_row(
                &format!("SELECT {HABIT_COLUMNS} FROM habits WHERE id = ?1"),
                [id.0],
                habit_from_row,
            )
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// All habits, oldest first. Archived ones are included only if asked for.
    pub fn habits(&self, include_archived: bool) -> Result<Vec<Habit>> {
        let mut statement = self.conn.prepare_cached(&format!(
            "SELECT {HABIT_COLUMNS} FROM habits
             WHERE archived = 0 OR ?1
             ORDER BY id"
        ))?;
        let habits = statement
            .query_map([include_archived], habit_from_row)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(habits)
    }

    /// Marks a habit as done (or not done) on `date`.
    pub fn set_done(&self, id: HabitId, date: NaiveDate, done: bool) -> Result<()> {
        if done {
            self.conn.execute(
                "INSERT OR IGNORE INTO check_ins (habit_id, date) VALUES (?1, ?2)",
                params![id.0, date],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM check_ins WHERE habit_id = ?1 AND date = ?2",
                params![id.0, date],
            )?;
        }
        Ok(())
    }

    /// Every check-in between `from` and `to`, both included.
    pub fn check_ins_between(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<HashSet<(HabitId, NaiveDate)>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT habit_id, date FROM check_ins WHERE date BETWEEN ?1 AND ?2")?;
        let check_ins = statement
            .query_map(params![from, to], |row| {
                Ok((HabitId(row.get(0)?), row.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(check_ins)
    }

    /// The days a habit was done, oldest first.
    pub fn check_in_dates(&self, id: HabitId) -> Result<Vec<NaiveDate>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT date FROM check_ins WHERE habit_id = ?1 ORDER BY date")?;
        let dates = statement
            .query_map([id.0], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(dates)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::WeekdaySet;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn store() -> Store {
        Store::open_in_memory().unwrap()
    }

    #[test]
    fn add_and_read_back() {
        let store = store();
        let mut draft = HabitDraft::new("  Read  ", d(1));
        draft.description = " 20 pages ".into();
        draft.schedule = Schedule::EveryNDays { n: 2 };

        let habit = store.add_habit(&draft).unwrap();
        assert_eq!(habit.name, "Read");
        assert_eq!(habit.description, "20 pages");
        assert_eq!(habit.schedule, Schedule::EveryNDays { n: 2 });
        assert_eq!(habit.start_date, d(1));
        assert!(!habit.archived);
        assert_eq!(store.habits(false).unwrap(), vec![habit]);
    }

    #[test]
    fn rejects_invalid_drafts() {
        let store = store();
        let mut draft = HabitDraft::new("   ", d(1));
        assert!(matches!(store.add_habit(&draft), Err(Error::Invalid(_))));

        draft.name = "Gym".into();
        draft.schedule = Schedule::Weekdays {
            days: WeekdaySet::EMPTY,
        };
        assert!(matches!(store.add_habit(&draft), Err(Error::Invalid(_))));

        draft.schedule = Schedule::TimesPerWeek { times: 8 };
        assert!(matches!(store.add_habit(&draft), Err(Error::Invalid(_))));
        assert!(store.habits(true).unwrap().is_empty());
    }

    #[test]
    fn update_changes_the_fields() {
        let store = store();
        let habit = store.add_habit(&HabitDraft::new("Run", d(1))).unwrap();
        let mut draft = HabitDraft::from(&habit);
        draft.name = "Run 5 km".into();
        draft.schedule = Schedule::TimesPerWeek { times: 3 };

        let updated = store.update_habit(habit.id, &draft).unwrap();
        assert_eq!(updated.name, "Run 5 km");
        assert_eq!(updated.schedule, Schedule::TimesPerWeek { times: 3 });
        assert_eq!(updated.created_at, habit.created_at);
    }

    #[test]
    fn archived_habits_are_hidden_by_default() {
        let store = store();
        let habit = store.add_habit(&HabitDraft::new("Meditate", d(1))).unwrap();
        store.set_habit_archived(habit.id, true).unwrap();
        assert!(store.habits(false).unwrap().is_empty());
        assert_eq!(store.habits(true).unwrap().len(), 1);

        store.set_habit_archived(habit.id, false).unwrap();
        assert_eq!(store.habits(false).unwrap().len(), 1);
    }

    #[test]
    fn check_ins_toggle_and_are_idempotent() {
        let store = store();
        let habit = store.add_habit(&HabitDraft::new("Water", d(1))).unwrap();
        store.set_done(habit.id, d(3), true).unwrap();
        store.set_done(habit.id, d(3), true).unwrap();
        store.set_done(habit.id, d(5), true).unwrap();
        assert_eq!(store.check_in_dates(habit.id).unwrap(), [d(3), d(5)]);

        let week = store.check_ins_between(d(4), d(10)).unwrap();
        assert_eq!(week, HashSet::from([(habit.id, d(5))]));

        store.set_done(habit.id, d(3), false).unwrap();
        assert_eq!(store.check_in_dates(habit.id).unwrap(), [d(5)]);
    }

    #[test]
    fn deleting_a_habit_deletes_its_check_ins() {
        let store = store();
        let habit = store.add_habit(&HabitDraft::new("Stretch", d(1))).unwrap();
        store.set_done(habit.id, d(2), true).unwrap();
        store.delete_habit(habit.id).unwrap();

        assert!(matches!(store.habit(habit.id), Err(Error::NotFound)));
        assert!(store.check_ins_between(d(1), d(31)).unwrap().is_empty());
        assert!(matches!(store.delete_habit(habit.id), Err(Error::NotFound)));
    }
}
