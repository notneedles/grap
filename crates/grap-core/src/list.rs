//! Lists that group habits, such as "Morning" or "Health".

use chrono::{DateTime, Utc};
use rusqlite::{OptionalExtension, Row, params};

use crate::error::{Error, Result};
use crate::store::Store;

/// Identifies a list in the database.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ListId(pub i64);

/// A named group of habits. A habit is in at most one list.
#[derive(Clone, Debug, PartialEq)]
pub struct HabitList {
    pub id: ListId,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

/// Trims a list name and checks it isn't empty.
pub(crate) fn validated_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("Give the list a name."));
    }
    Ok(name)
}

fn list_from_row(row: &Row<'_>) -> rusqlite::Result<HabitList> {
    Ok(HabitList {
        id: ListId(row.get(0)?),
        name: row.get(1)?,
        created_at: row.get(2)?,
    })
}

impl Store {
    /// Creates a list. Names are unique, ignoring case.
    pub fn add_list(&self, name: &str) -> Result<HabitList> {
        let name = validated_name(name)?;
        self.check_list_name_free(name, None)?;
        self.conn.execute(
            "INSERT INTO lists (name, created_at) VALUES (?1, ?2)",
            params![name, Utc::now()],
        )?;
        self.list(ListId(self.conn.last_insert_rowid()))
    }

    pub fn rename_list(&self, id: ListId, name: &str) -> Result<HabitList> {
        let name = validated_name(name)?;
        self.check_list_name_free(name, Some(id))?;
        let changed = self.conn.execute(
            "UPDATE lists SET name = ?2 WHERE id = ?1",
            params![id.0, name],
        )?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        self.list(id)
    }

    /// Deletes a list. Its habits are kept and no longer belong to a list.
    pub fn delete_list(&self, id: ListId) -> Result<()> {
        let changed = self
            .conn
            .execute("DELETE FROM lists WHERE id = ?1", [id.0])?;
        if changed == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    pub fn list(&self, id: ListId) -> Result<HabitList> {
        self.conn
            .query_row(
                "SELECT id, name, created_at FROM lists WHERE id = ?1",
                [id.0],
                list_from_row,
            )
            .optional()?
            .ok_or(Error::NotFound)
    }

    /// All lists, in alphabetical order.
    pub fn lists(&self) -> Result<Vec<HabitList>> {
        let mut statement = self
            .conn
            .prepare_cached("SELECT id, name, created_at FROM lists ORDER BY name, id")?;
        let lists = statement
            .query_map([], list_from_row)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(lists)
    }

    fn check_list_name_free(&self, name: &str, except: Option<ListId>) -> Result<()> {
        let taken: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM lists WHERE name = ?1 AND id IS NOT ?2)",
            params![name, except.map(|id| id.0)],
            |row| row.get(0),
        )?;
        if taken {
            return Err(Error::Invalid("There is already a list with that name."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::habit::HabitDraft;

    fn store() -> Store {
        Store::open_in_memory().unwrap()
    }

    #[test]
    fn lists_are_sorted_by_name() {
        let store = store();
        let morning = store.add_list("  Morning ").unwrap();
        let health = store.add_list("Health").unwrap();
        assert_eq!(morning.name, "Morning");
        assert_eq!(store.lists().unwrap(), vec![health, morning]);
    }

    #[test]
    fn names_must_be_given_and_unique() {
        let store = store();
        assert!(matches!(store.add_list("  "), Err(Error::Invalid(_))));
        let work = store.add_list("Work").unwrap();
        assert!(matches!(store.add_list("work"), Err(Error::Invalid(_))));

        let home = store.add_list("Home").unwrap();
        assert!(matches!(
            store.rename_list(home.id, "WORK"),
            Err(Error::Invalid(_))
        ));
        // Renaming a list to its own name, in another case, is fine.
        assert_eq!(store.rename_list(work.id, "WORK").unwrap().name, "WORK");
    }

    #[test]
    fn deleting_a_list_keeps_its_habits() {
        let store = store();
        let list = store.add_list("Morning").unwrap();
        let mut draft = HabitDraft::new("Stretch", NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        draft.list = Some(list.id);
        let habit = store.add_habit(&draft).unwrap();
        assert_eq!(habit.list, Some(list.id));

        store.delete_list(list.id).unwrap();
        assert!(store.lists().unwrap().is_empty());
        assert_eq!(store.habit(habit.id).unwrap().list, None);
        assert!(matches!(store.delete_list(list.id), Err(Error::NotFound)));
    }
}
