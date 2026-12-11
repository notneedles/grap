//! The app's screens.

#[cfg(not(target_arch = "wasm32"))]
pub mod backup;
pub mod goals;
pub mod habits;
pub mod lists;
pub mod progress;
pub mod settings;
pub mod today;

use std::rc::Rc;

use chrono::NaiveDate;
use grap_core::{DaySummary, Habit, HabitId, HabitList, HabitStats, ListId, Settings, Store};

use crate::cache::Cache;

/// What every screen needs while drawing a frame.
pub struct Cx<'a> {
    pub store: &'a mut Store,
    /// The user's local date.
    pub today: NaiveDate,
    /// The user's settings, as saved. The Settings screen changes them.
    pub settings: &'a mut Settings,
    /// The text in the sidebar's search box. Lists show only what matches.
    pub search: &'a str,
    /// The list picked in the sidebar. Today and Habits show only its
    /// habits; `None` shows them all.
    pub list: Option<ListId>,
    /// Streaks and history, kept between frames.
    pub cache: &'a mut Cache,
    /// A message shown at the bottom of the window, such as a failed save.
    pub notice: &'a mut Option<String>,
}

impl Cx<'_> {
    /// Reads from the store. On failure, tells the user and returns `None`.
    pub fn load<T>(&mut self, read: impl FnOnce(&Store) -> grap_core::Result<T>) -> Option<T> {
        match read(self.store) {
            Ok(value) => Some(value),
            Err(error) => {
                *self.notice = Some(format!("Could not load your data: {error}"));
                None
            }
        }
    }

    /// A habit's streaks and rates as of today.
    pub fn stats(&mut self, habit: HabitId) -> Option<HabitStats> {
        let (today, first_day) = (self.today, self.settings.first_day_of_week);
        match self.cache.stats(self.store, today, first_day) {
            Ok(stats) => stats.get(&habit).copied(),
            Err(error) => {
                *self.notice = Some(format!("Could not load your data: {error}"));
                None
            }
        }
    }

    /// How each day from `from` to today went.
    pub fn summaries(&mut self, from: NaiveDate) -> Option<Rc<[DaySummary]>> {
        let (today, first_day) = (self.today, self.settings.first_day_of_week);
        match self.cache.summaries(self.store, from, today, first_day) {
            Ok(days) => Some(days),
            Err(error) => {
                *self.notice = Some(format!("Could not load your data: {error}"));
                None
            }
        }
    }

    /// Whether a habit belongs to the list picked in the sidebar.
    pub fn in_list(&self, habit: &Habit) -> bool {
        self.list.is_none() || habit.list == self.list
    }

    /// The list picked in the sidebar, if any.
    pub fn picked_list(&self) -> Option<HabitList> {
        // The sidebar unpicks a list that no longer exists, so there's
        // nothing to tell the user if it's gone.
        self.store.list(self.list?).ok()
    }

    /// Changes the store. On failure, tells the user.
    pub fn run(&mut self, change: impl FnOnce(&Store) -> grap_core::Result<()>) {
        if let Err(error) = change(self.store) {
            *self.notice = Some(format!("Could not save the change: {error}"));
        }
    }
}
