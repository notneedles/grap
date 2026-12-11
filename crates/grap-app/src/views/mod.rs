//! The app's screens.

pub mod goals;
pub mod habits;
pub mod progress;
pub mod settings;
pub mod today;

use chrono::NaiveDate;
use grap_core::{Settings, Store};

/// What every screen needs while drawing a frame.
pub struct Cx<'a> {
    pub store: &'a Store,
    /// The user's local date.
    pub today: NaiveDate,
    /// The user's settings, as saved. The Settings screen changes them.
    pub settings: &'a mut Settings,
    /// The text in the sidebar's search box. Lists show only what matches.
    pub search: &'a str,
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

    /// Changes the store. On failure, tells the user.
    pub fn run(&mut self, change: impl FnOnce(&Store) -> grap_core::Result<()>) {
        if let Err(error) = change(self.store) {
            *self.notice = Some(format!("Could not save the change: {error}"));
        }
    }
}
