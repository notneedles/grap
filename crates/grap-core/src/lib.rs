//! Domain logic and storage for G.R.A.P.
//!
//! This crate has no UI dependency, so the same logic can back the desktop
//! app today and other front ends (such as a web build) later.

pub mod backup;
pub mod day;
mod error;
pub mod goal;
pub mod habit;
pub mod list;
pub mod reminder;
pub mod schedule;
pub mod settings;
pub mod stats;
mod store;

pub use backup::{Backup, ImportSummary};
pub use day::{DayItem, DaySummary, day_plan};
pub use error::{Error, Result};
pub use goal::{EntryId, Goal, GoalDraft, GoalEntry, GoalId};
pub use habit::{Habit, HabitDraft, HabitId};
pub use list::{HabitList, ListId};
pub use reminder::{ReminderClock, ReminderWindow};
pub use schedule::{Schedule, WeekdaySet};
pub use settings::{Settings, Theme};
pub use stats::{HabitStats, StreakUnit};
pub use store::Store;

/// The application name shown to users.
pub const APP_NAME: &str = "G.R.A.P.";

/// File name of the database inside the app's data folder.
pub const DB_FILE_NAME: &str = "grap.sqlite3";
