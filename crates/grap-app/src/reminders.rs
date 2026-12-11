//! Sends desktop notifications for habit reminders while the app is open.
//!
//! A background thread with its own database connection wakes up regularly,
//! asks `grap-core` which reminders fell due since it last looked, and shows a
//! notification for each. It only reads, so it never gets in the way of the
//! window.

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use chrono::{Local, Weekday};
use grap_core::{Habit, ReminderClock, Store};

/// How often to look for due reminders. Reminders are set to the minute, so
/// this keeps them at most this late.
const TICK: Duration = Duration::from_secs(20);

/// Starts the reminder thread for the database at `path`.
pub fn spawn(path: PathBuf) {
    let started = thread::Builder::new()
        .name("reminders".into())
        .spawn(move || run(&path));
    if let Err(error) = started {
        eprintln!("reminders are off: could not start their thread: {error}");
    }
}

fn run(path: &std::path::Path) {
    let store = match Store::open(path) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("reminders are off: could not open the database: {error}");
            return;
        }
    };
    let mut clock = ReminderClock::new(Local::now().naive_local());
    loop {
        thread::sleep(TICK);
        let Some(window) = clock.tick(Local::now().naive_local()) else {
            continue;
        };
        let first_day = store
            .settings()
            .map_or(Weekday::Mon, |settings| settings.first_day_of_week);
        match store.reminders_due(&window, first_day) {
            Ok(habits) => habits.iter().for_each(notify),
            Err(error) => eprintln!("could not check reminders: {error}"),
        }
    }
}

fn notify(habit: &Habit) {
    let (summary, body) = notification_text(habit);
    let shown = notify_rust::Notification::new()
        .appname(grap_core::APP_NAME)
        .summary(&summary)
        .body(&body)
        .show();
    if let Err(error) = shown {
        eprintln!("could not show a reminder for \"{}\": {error}", habit.name);
    }
}

/// The notification's title and text.
fn notification_text(habit: &Habit) -> (String, String) {
    let body = if habit.description.is_empty() {
        format!(
            "{}. Check it off on the Today screen once it's done.",
            habit.schedule
        )
    } else {
        habit.description.clone()
    };
    (format!("Time for: {}", habit.name), body)
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, Utc};
    use grap_core::{HabitId, Schedule};

    use super::*;

    fn habit(description: &str) -> Habit {
        Habit {
            id: HabitId(1),
            name: "Read".into(),
            description: description.into(),
            schedule: Schedule::Daily,
            start_date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            reminder: None,
            list: None,
            created_at: Utc::now(),
            archived: false,
        }
    }

    #[test]
    fn notification_uses_the_notes_when_there_are_some() {
        assert_eq!(
            notification_text(&habit("20 pages before bed")),
            (
                "Time for: Read".to_owned(),
                "20 pages before bed".to_owned()
            )
        );
        assert_eq!(
            notification_text(&habit("")).1,
            "Every day. Check it off on the Today screen once it's done."
        );
    }
}
