//! What to do on a given day.

use std::collections::HashSet;

use chrono::{Days, NaiveDate, Weekday};

use crate::error::Result;
use crate::habit::{Habit, HabitId};
use crate::schedule::{Schedule, week_start};
use crate::store::Store;

/// One habit on a day's checklist.
#[derive(Clone, Debug, PartialEq)]
pub struct DayItem {
    pub habit: Habit,
    /// Whether it was checked off on that day.
    pub done: bool,
    /// For "N times a week" habits: how many times it was done that week
    /// (including that day) and how many times are wanted.
    pub week_progress: Option<(u32, u32)>,
}

/// Builds the checklist for `date`: every active habit that is due, plus any
/// already checked off that day. Unfinished items come first; otherwise the
/// habits keep their order.
pub fn day_plan(
    habits: &[Habit],
    check_ins: &HashSet<(HabitId, NaiveDate)>,
    date: NaiveDate,
    first_day_of_week: Weekday,
) -> Vec<DayItem> {
    let first_day = week_start(date, first_day_of_week);
    let week: Vec<NaiveDate> = (0..7).map(|i| first_day + Days::new(i)).collect();

    let mut items: Vec<DayItem> = habits
        .iter()
        .filter(|habit| !habit.archived)
        .filter_map(|habit| {
            let done = check_ins.contains(&(habit.id, date));
            let done_in_week = week
                .iter()
                .filter(|day| check_ins.contains(&(habit.id, **day)))
                .count() as u32;
            let due = habit
                .schedule
                .is_due(habit.start_date, date, done, done_in_week);
            if !due && !done {
                return None;
            }
            let week_progress = match habit.schedule {
                Schedule::TimesPerWeek { times } => Some((done_in_week, u32::from(times))),
                _ => None,
            };
            Some(DayItem {
                habit: habit.clone(),
                done,
                week_progress,
            })
        })
        .collect();

    // A stable sort keeps the habits' own order within each group.
    items.sort_by_key(|item| item.done);
    items
}

impl Store {
    /// The checklist for `date`. See [`day_plan`].
    pub fn day(&self, date: NaiveDate, first_day_of_week: Weekday) -> Result<Vec<DayItem>> {
        let habits = self.habits(false)?;
        let start = week_start(date, first_day_of_week);
        let check_ins = self.check_ins_between(start, start + Days::new(6))?;
        Ok(day_plan(&habits, &check_ins, date, first_day_of_week))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::habit::HabitDraft;
    use crate::schedule::WeekdaySet;

    // 2026-12-07 is a Monday.
    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn add(store: &Store, name: &str, schedule: Schedule) -> Habit {
        let mut draft = HabitDraft::new(name, d(1));
        draft.schedule = schedule;
        store.add_habit(&draft).unwrap()
    }

    fn names(items: &[DayItem]) -> Vec<&str> {
        items.iter().map(|item| item.habit.name.as_str()).collect()
    }

    #[test]
    fn lists_only_habits_due_that_day() {
        let store = Store::open_in_memory().unwrap();
        add(&store, "Daily", Schedule::Daily);
        add(
            &store,
            "Weekend",
            Schedule::Weekdays {
                days: WeekdaySet::WEEKEND,
            },
        );
        let wed = store.day(d(9), Weekday::Mon).unwrap();
        assert_eq!(names(&wed), ["Daily"]);
        let sat = store.day(d(12), Weekday::Mon).unwrap();
        assert_eq!(names(&sat), ["Daily", "Weekend"]);
    }

    #[test]
    fn done_items_go_last() {
        let store = Store::open_in_memory().unwrap();
        let first = add(&store, "First", Schedule::Daily);
        add(&store, "Second", Schedule::Daily);
        store.set_done(first.id, d(9), true).unwrap();

        let items = store.day(d(9), Weekday::Mon).unwrap();
        assert_eq!(names(&items), ["Second", "First"]);
        assert!(!items[0].done);
        assert!(items[1].done);
    }

    #[test]
    fn archived_habits_are_left_out() {
        let store = Store::open_in_memory().unwrap();
        let habit = add(&store, "Old", Schedule::Daily);
        store.set_habit_archived(habit.id, true).unwrap();
        assert!(store.day(d(9), Weekday::Mon).unwrap().is_empty());
    }

    #[test]
    fn weekly_quota_hides_the_habit_once_met() {
        let store = Store::open_in_memory().unwrap();
        let gym = add(&store, "Gym", Schedule::TimesPerWeek { times: 2 });
        store.set_done(gym.id, d(7), true).unwrap();

        // Once so far: still due on Tuesday.
        let tue = store.day(d(8), Weekday::Mon).unwrap();
        assert_eq!(tue[0].week_progress, Some((1, 2)));
        assert!(!tue[0].done);

        // Twice: shown as done on the day it was done, gone afterwards.
        store.set_done(gym.id, d(8), true).unwrap();
        let tue = store.day(d(8), Weekday::Mon).unwrap();
        assert_eq!(tue[0].week_progress, Some((2, 2)));
        assert!(tue[0].done);
        assert!(store.day(d(9), Weekday::Mon).unwrap().is_empty());

        // A new week starts over.
        let next_mon = store.day(d(14), Weekday::Mon).unwrap();
        assert_eq!(next_mon[0].week_progress, Some((0, 2)));
    }

    #[test]
    fn the_week_follows_the_chosen_first_day() {
        let store = Store::open_in_memory().unwrap();
        let gym = add(&store, "Gym", Schedule::TimesPerWeek { times: 1 });
        store.set_done(gym.id, d(6), true).unwrap(); // a Sunday

        // Weeks starting Monday: Sunday the 6th belongs to the previous week.
        assert_eq!(store.day(d(8), Weekday::Mon).unwrap().len(), 1);
        // Weeks starting Sunday: the 6th counts, so the quota is met.
        assert!(store.day(d(8), Weekday::Sun).unwrap().is_empty());
    }
}
