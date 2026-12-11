//! User preferences, stored with the rest of the data.

use chrono::Weekday;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::store::Store;

/// The row of the `settings` table that holds [`Settings`].
const KEY: &str = "app";

/// Light or dark colors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Follow the operating system.
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Theme::System => "Same as the system",
            Theme::Light => "Light",
            Theme::Dark => "Dark",
        }
    }
}

/// Everything the user can change in Settings.
///
/// Fields missing from the stored document take their default, so adding a
/// setting never needs a migration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    /// The day weeks start on, for "N times a week" habits and the calendar.
    pub first_day_of_week: Weekday,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            first_day_of_week: Weekday::Mon,
        }
    }
}

impl Store {
    /// The saved settings, or the defaults if none were saved. A stored
    /// document that can't be read also gives the defaults: settings are
    /// easy to set again and shouldn't stop the app from opening.
    pub fn settings(&self) -> Result<Settings> {
        let stored: Option<String> = self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [KEY], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(stored
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let json = serde_json::to_string(settings).expect("settings always serialize");
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![KEY, json],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_until_something_is_saved() {
        let store = Store::open_in_memory().unwrap();
        let settings = store.settings().unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(settings.first_day_of_week, Weekday::Mon);
        assert_eq!(settings.theme, Theme::System);
    }

    #[test]
    fn saved_settings_come_back() {
        let store = Store::open_in_memory().unwrap();
        let settings = Settings {
            theme: Theme::Dark,
            first_day_of_week: Weekday::Sun,
        };
        store.save_settings(&settings).unwrap();
        assert_eq!(store.settings().unwrap(), settings);

        let lighter = Settings {
            theme: Theme::Light,
            ..settings
        };
        store.save_settings(&lighter).unwrap();
        assert_eq!(store.settings().unwrap(), lighter);
    }

    #[test]
    fn missing_or_unknown_fields_are_tolerated() {
        let store = Store::open_in_memory().unwrap();
        store
            .conn
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)",
                params![KEY, r#"{"theme":"dark","from_the_future":true}"#],
            )
            .unwrap();
        let settings = store.settings().unwrap();
        assert_eq!(settings.theme, Theme::Dark);
        assert_eq!(settings.first_day_of_week, Weekday::Mon);
    }

    #[test]
    fn unreadable_settings_fall_back_to_defaults() {
        let store = Store::open_in_memory().unwrap();
        store
            .conn
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, 'not json')",
                [KEY],
            )
            .unwrap();
        assert_eq!(store.settings().unwrap(), Settings::default());
    }
}
