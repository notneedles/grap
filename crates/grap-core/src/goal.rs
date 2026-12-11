//! Goals: a target to reach, with progress logged along the way.

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{OptionalExtension, Row, params};

use crate::error::{Error, Result};
use crate::store::Store;

/// Identifies a goal in the database.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GoalId(pub i64);

/// Identifies one logged amount of progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryId(pub i64);

/// Something to reach, such as "Read 12 books" or "Run 100 km".
#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub id: GoalId,
    pub name: String,
    /// What the target counts, such as "books". May be empty.
    pub unit: String,
    pub target: f64,
    pub deadline: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
    pub archived: bool,
    /// The sum of every logged amount.
    pub progress: f64,
}

impl Goal {
    /// Progress as a share of the target, from 0.0 to 1.0.
    pub fn fraction(&self) -> f64 {
        (self.progress / self.target).clamp(0.0, 1.0)
    }

    pub fn is_reached(&self) -> bool {
        self.progress >= self.target
    }

    /// What is left to reach the target, never below zero.
    pub fn remaining(&self) -> f64 {
        (self.target - self.progress).max(0.0)
    }

    /// Days until the deadline, counting today, or `None` without one.
    /// Zero or less means the deadline has passed.
    pub fn days_left(&self, today: NaiveDate) -> Option<i64> {
        self.deadline
            .map(|deadline| (deadline - today).num_days() + 1)
    }

    /// How much is needed per day, today included, to make the deadline.
    /// `None` without a deadline, once it has passed, or when already reached.
    pub fn needed_per_day(&self, today: NaiveDate) -> Option<f64> {
        let days = self.days_left(today).filter(|days| *days > 0)?;
        (!self.is_reached()).then(|| self.remaining() / days as f64)
    }
}

/// The editable fields of a goal.
#[derive(Clone, Debug, PartialEq)]
pub struct GoalDraft {
    pub name: String,
    pub unit: String,
    pub target: f64,
    pub deadline: Option<NaiveDate>,
}

impl GoalDraft {
    pub fn new(name: impl Into<String>, target: f64) -> Self {
        Self {
            name: name.into(),
            unit: String::new(),
            target,
            deadline: None,
        }
    }

    pub(crate) fn validated(&self) -> Result<Self> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("Give the goal a name."));
        }
        if !self.target.is_finite() || self.target <= 0.0 {
            return Err(Error::Invalid("The target must be more than zero."));
        }
        Ok(Self {
            name: name.to_owned(),
            unit: self.unit.trim().to_owned(),
            ..self.clone()
        })
    }
}

impl From<&Goal> for GoalDraft {
    fn from(goal: &Goal) -> Self {
        Self {
            name: goal.name.clone(),
            unit: goal.unit.clone(),
            target: goal.target,
            deadline: goal.deadline,
        }
    }
}

/// One logged amount of progress.
#[derive(Clone, Debug, PartialEq)]
pub struct GoalEntry {
    pub id: EntryId,
    pub goal_id: GoalId,
    pub date: NaiveDate,
    pub amount: f64,
}

const GOAL_SELECT: &str = "
    SELECT g.id, g.name, g.unit, g.target, g.deadline, g.created_at, g.archived,
           COALESCE((SELECT SUM(e.amount) FROM goal_entries e WHERE e.goal_id = g.id), 0.0)
    FROM goals g";

fn goal_from_row(row: &Row<'_>) -> rusqlite::Result<Goal> {
    Ok(Goal {
        id: GoalId(row.get(0)?),
        name: row.get(1)?,
        unit: row.get(2)?,
        target: row.get(3)?,
        deadline: row.get(4)?,
        created_at: row.get(5)?,
        archived: row.get(6)?,
        progress: row.get(7)?,
    })
}

impl Store {
    pub fn add_goal(&self, draft: &GoalDraft) -> Result<Goal> {
        let draft = draft.validated()?;
        self.conn.execute(
            "INSERT INTO goals (name, unit, target, deadline, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                draft.name,
                draft.unit,
                draft.target,
                draft.deadline,
                Utc::now()
            ],
        )?;
        self.goal(GoalId(self.conn.last_insert_rowid()))
    }

    pub fn update_goal(&self, id: GoalId, draft: &GoalDraft) -> Result<Goal> {
        let draft = draft.validated()?;
        let changed = self.conn.execute(
            "UPDATE goals SET name = ?2, unit = ?3, target = ?4, deadline = ?5 WHERE id = ?1",
            params![id.0, draft.name, draft.unit, draft.target, draft.deadline],
        )?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        self.goal(id)
    }

    /// Archives or restores a goal. Its progress is kept either way.
    pub fn set_goal_archived(&self, id: GoalId, archived: bool) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE goals SET archived = ?2 WHERE id = ?1",
            params![id.0, archived],
        )?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    /// Deletes a goal and all of its logged progress.
    pub fn delete_goal(&self, id: GoalId) -> Result<()> {
        let changed = self
            .conn
            .execute("DELETE FROM goals WHERE id = ?1", [id.0])?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub fn goal(&self, id: GoalId) -> Result<Goal> {
        self.conn
            .query_row(
                &format!("{GOAL_SELECT} WHERE g.id = ?1"),
                [id.0],
                goal_from_row,
            )
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// All goals, oldest first, with their progress. Archived ones are
    /// included only if asked for.
    pub fn goals(&self, include_archived: bool) -> Result<Vec<Goal>> {
        let mut statement = self.conn.prepare_cached(&format!(
            "{GOAL_SELECT} WHERE g.archived = 0 OR ?1 ORDER BY g.id"
        ))?;
        let goals = statement
            .query_map([include_archived], goal_from_row)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(goals)
    }

    /// Logs progress on a goal. A negative amount corrects an earlier entry.
    pub fn log_progress(&self, goal: GoalId, date: NaiveDate, amount: f64) -> Result<GoalEntry> {
        if !amount.is_finite() || amount == 0.0 {
            return Err(Error::Invalid("Enter an amount other than zero."));
        }
        self.goal(goal)?;
        self.conn.execute(
            "INSERT INTO goal_entries (goal_id, date, amount) VALUES (?1, ?2, ?3)",
            params![goal.0, date, amount],
        )?;
        Ok(GoalEntry {
            id: EntryId(self.conn.last_insert_rowid()),
            goal_id: goal,
            date,
            amount,
        })
    }

    pub fn delete_entry(&self, id: EntryId) -> Result<()> {
        let changed = self
            .conn
            .execute("DELETE FROM goal_entries WHERE id = ?1", [id.0])?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    /// A goal's logged progress, newest first.
    pub fn goal_entries(&self, goal: GoalId) -> Result<Vec<GoalEntry>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, goal_id, date, amount FROM goal_entries
             WHERE goal_id = ?1 ORDER BY date DESC, id DESC",
        )?;
        let entries = statement
            .query_map([goal.0], |row| {
                Ok(GoalEntry {
                    id: EntryId(row.get(0)?),
                    goal_id: GoalId(row.get(1)?),
                    date: row.get(2)?,
                    amount: row.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn store() -> Store {
        Store::open_in_memory().unwrap()
    }

    #[test]
    fn add_and_read_back() {
        let store = store();
        let mut draft = GoalDraft::new("  Read 12 books ", 12.0);
        draft.unit = " books ".into();
        draft.deadline = Some(d(31));

        let goal = store.add_goal(&draft).unwrap();
        assert_eq!(goal.name, "Read 12 books");
        assert_eq!(goal.unit, "books");
        assert_eq!(goal.target, 12.0);
        assert_eq!(goal.deadline, Some(d(31)));
        assert_eq!(goal.progress, 0.0);
        assert_eq!(store.goals(false).unwrap(), vec![goal]);
    }

    #[test]
    fn rejects_invalid_drafts() {
        let store = store();
        assert!(matches!(
            store.add_goal(&GoalDraft::new(" ", 5.0)),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            store.add_goal(&GoalDraft::new("Run", 0.0)),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            store.add_goal(&GoalDraft::new("Run", f64::NAN)),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn progress_is_the_sum_of_entries() {
        let store = store();
        let goal = store.add_goal(&GoalDraft::new("Run", 100.0)).unwrap();
        store.log_progress(goal.id, d(1), 5.0).unwrap();
        let mistake = store.log_progress(goal.id, d(2), 50.0).unwrap();
        store.log_progress(goal.id, d(3), 7.5).unwrap();
        assert_eq!(store.goal(goal.id).unwrap().progress, 62.5);

        store.delete_entry(mistake.id).unwrap();
        store.log_progress(goal.id, d(3), -2.5).unwrap();
        assert_eq!(store.goal(goal.id).unwrap().progress, 10.0);

        let dates: Vec<NaiveDate> = store
            .goal_entries(goal.id)
            .unwrap()
            .iter()
            .map(|e| e.date)
            .collect();
        assert_eq!(dates, [d(3), d(3), d(1)]);
    }

    #[test]
    fn zero_amounts_and_unknown_goals_are_refused() {
        let store = store();
        let goal = store.add_goal(&GoalDraft::new("Run", 10.0)).unwrap();
        assert!(matches!(
            store.log_progress(goal.id, d(1), 0.0),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            store.log_progress(GoalId(99), d(1), 1.0),
            Err(Error::NotFound)
        ));
    }

    #[test]
    fn update_archive_and_delete() {
        let store = store();
        let goal = store.add_goal(&GoalDraft::new("Save", 500.0)).unwrap();
        store.log_progress(goal.id, d(1), 100.0).unwrap();

        let mut draft = GoalDraft::from(&goal);
        draft.target = 1000.0;
        let updated = store.update_goal(goal.id, &draft).unwrap();
        assert_eq!(updated.target, 1000.0);
        assert_eq!(updated.progress, 100.0);

        store.set_goal_archived(goal.id, true).unwrap();
        assert!(store.goals(false).unwrap().is_empty());
        assert_eq!(store.goals(true).unwrap().len(), 1);

        store.delete_goal(goal.id).unwrap();
        assert!(store.goals(true).unwrap().is_empty());
        assert!(store.goal_entries(goal.id).unwrap().is_empty());
    }

    fn goal(target: f64, progress: f64, deadline: Option<NaiveDate>) -> Goal {
        Goal {
            id: GoalId(1),
            name: "Test".into(),
            unit: String::new(),
            target,
            deadline,
            created_at: Utc::now(),
            archived: false,
            progress,
        }
    }

    #[test]
    fn fraction_and_remaining_stay_in_range() {
        assert_eq!(goal(10.0, 2.5, None).fraction(), 0.25);
        assert_eq!(goal(10.0, 15.0, None).fraction(), 1.0);
        assert_eq!(goal(10.0, -3.0, None).fraction(), 0.0);
        assert_eq!(goal(10.0, 15.0, None).remaining(), 0.0);
        assert!(goal(10.0, 10.0, None).is_reached());
    }

    #[test]
    fn pace_needed_for_the_deadline() {
        // 10 left, deadline on the 15th, today the 11th: 5 days counting today.
        let g = goal(20.0, 10.0, Some(d(15)));
        assert_eq!(g.days_left(d(11)), Some(5));
        assert_eq!(g.needed_per_day(d(11)), Some(2.0));
        // On the deadline itself there is still today.
        assert_eq!(g.days_left(d(15)), Some(1));
        // Past it: no pace to show.
        assert_eq!(g.days_left(d(16)), Some(0));
        assert_eq!(g.needed_per_day(d(16)), None);
        // No deadline, or already reached: none either.
        assert_eq!(goal(20.0, 10.0, None).needed_per_day(d(11)), None);
        assert_eq!(goal(20.0, 20.0, Some(d(15))).needed_per_day(d(11)), None);
    }
}
