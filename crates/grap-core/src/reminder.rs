//! Which reminders to send, and when.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, Weekday};

use crate::day::DayItem;
use crate::error::Result;
use crate::habit::Habit;
use crate::store::Store;

/// A stretch of one day to send reminders for: times after `after` (or from
/// the start of the day when `None`) up to and including `until`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReminderWindow {
    pub date: NaiveDate,
    pub after: Option<NaiveTime>,
    pub until: NaiveTime,
}

impl ReminderWindow {
    pub fn contains(&self, time: NaiveTime) -> bool {
        self.after.is_none_or(|after| time > after) && time <= self.until
    }
}

/// Turns regular ticks into [`ReminderWindow`]s, so each reminder goes off
/// once even if ticks are late or irregular.
///
/// It starts at the time it's created: reminders that passed before the app
/// opened are not sent all at once.
#[derive(Clone, Copy, Debug)]
pub struct ReminderClock {
    last: NaiveDateTime,
}

impl ReminderClock {
    pub fn new(now: NaiveDateTime) -> Self {
        Self { last: now }
    }

    /// The stretch of time since the last tick. Across midnight it covers
    /// the new day from its start; reminders late on the previous day are
    /// skipped. Returns `None` when the clock hasn't moved forward, for
    /// example after it was set back.
    pub fn tick(&mut self, now: NaiveDateTime) -> Option<ReminderWindow> {
        let last = std::mem::replace(&mut self.last, now);
        if now <= last {
            return None;
        }
        let after = (now.date() == last.date()).then(|| last.time());
        Some(ReminderWindow {
            date: now.date(),
            after,
            until: now.time(),
        })
    }
}

/// The habits on a day's checklist that still need doing and whose
/// reminder falls in `window`.
pub fn due_reminders(items: &[DayItem], window: &ReminderWindow) -> Vec<Habit> {
    items
        .iter()
        .filter(|item| !item.done)
        .filter(|item| {
            item.habit
                .reminder
                .is_some_and(|time| window.contains(time))
        })
        .map(|item| item.habit.clone())
        .collect()
}

impl Store {
    /// The reminders to send for `window`. See [`due_reminders`].
    pub fn reminders_due(
        &self,
        window: &ReminderWindow,
        first_day_of_week: Weekday,
    ) -> Result<Vec<Habit>> {
        let items = self.day(window.date, first_day_of_week)?;
        Ok(due_reminders(&items, window))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::habit::HabitDraft;
    use crate::schedule::{Schedule, WeekdaySet};

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn t(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
    }

    fn at(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        d(day).and_time(t(hour, minute))
    }

    #[test]
    fn ticks_cover_the_time_since_the_last_one() {
        let mut clock = ReminderClock::new(at(11, 9, 0));
        let window = clock.tick(at(11, 9, 1)).unwrap();
        assert_eq!(window.after, Some(t(9, 0)));
        assert_eq!(window.until, t(9, 1));
        assert!(window.contains(t(9, 1)));
        assert!(!window.contains(t(9, 0)));
    }

    #[test]
    fn a_new_day_starts_from_midnight() {
        let mut clock = ReminderClock::new(at(11, 23, 59));
        let window = clock.tick(at(12, 0, 1)).unwrap();
        assert_eq!(window.date, d(12));
        assert_eq!(window.after, None);
        assert!(window.contains(t(0, 0)));
    }

    #[test]
    fn a_clock_set_back_sends_nothing() {
        let mut clock = ReminderClock::new(at(11, 10, 0));
        assert_eq!(clock.tick(at(11, 9, 0)), None);
        // It carries on from the new time.
        assert_eq!(clock.tick(at(11, 9, 1)).unwrap().after, Some(t(9, 0)));
    }

    #[test]
    fn reminders_go_to_due_habits_not_yet_done() {
        let store = Store::open_in_memory().unwrap();
        let add = |name: &str, schedule, reminder| {
            let mut draft = HabitDraft::new(name, d(1));
            draft.schedule = schedule;
            draft.reminder = reminder;
            store.add_habit(&draft).unwrap()
        };
        let read = add("Read", Schedule::Daily, Some(t(20, 0)));
        add("Walk", Schedule::Daily, Some(t(8, 0)));
        add("No reminder", Schedule::Daily, None);
        add(
            "Weekend",
            Schedule::Weekdays {
                days: WeekdaySet::WEEKEND,
            },
            Some(t(20, 0)),
        );

        // Friday the 11th, 19:59 to 20:00: only Read is due at that time.
        let window = ReminderWindow {
            date: d(11),
            after: Some(t(19, 59)),
            until: t(20, 0),
        };
        let names = |habits: Vec<Habit>| habits.into_iter().map(|h| h.name).collect::<Vec<_>>();
        assert_eq!(
            names(store.reminders_due(&window, Weekday::Mon).unwrap()),
            ["Read"]
        );

        // Once it's done, no reminder.
        store.set_done(read.id, d(11), true).unwrap();
        assert!(
            store
                .reminders_due(&window, Weekday::Mon)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn reminder_times_are_kept_to_the_minute() {
        let store = Store::open_in_memory().unwrap();
        let mut draft = HabitDraft::new("Stretch", d(1));
        draft.reminder = NaiveTime::from_hms_milli_opt(7, 15, 42, 500);
        let habit = store.add_habit(&draft).unwrap();
        assert_eq!(habit.reminder, Some(t(7, 15)));

        let mut cleared = HabitDraft::from(&habit);
        cleared.reminder = None;
        assert_eq!(
            store.update_habit(habit.id, &cleared).unwrap().reminder,
            None
        );
    }
}
