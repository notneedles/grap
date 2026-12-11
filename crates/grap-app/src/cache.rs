//! Keeps the expensive reads between frames.
//!
//! egui redraws the whole screen on every mouse move. Streaks and the
//! history calendar read every check-in, so they are computed once and kept
//! until the data, the date or the week start changes.

use std::collections::HashMap;
use std::rc::Rc;

use chrono::{NaiveDate, Weekday};
use grap_core::{DaySummary, HabitId, HabitStats, Result, Store};

/// What the kept results depend on.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    revision: u64,
    today: NaiveDate,
    first_day: Weekday,
}

#[derive(Default)]
pub struct Cache {
    key: Option<Key>,
    stats: Option<Rc<HashMap<HabitId, HabitStats>>>,
    /// The daily summaries from the given day up to today.
    summaries: Option<(NaiveDate, Rc<[DaySummary]>)>,
}

impl Cache {
    /// Forgets everything if anything it depends on changed.
    fn refresh(&mut self, store: &Store, today: NaiveDate, first_day: Weekday) {
        let key = Key {
            revision: store.revision(),
            today,
            first_day,
        };
        if self.key != Some(key) {
            *self = Self {
                key: Some(key),
                ..Self::default()
            };
        }
    }

    /// Every habit's stats as of `today`.
    pub fn stats(
        &mut self,
        store: &Store,
        today: NaiveDate,
        first_day: Weekday,
    ) -> Result<Rc<HashMap<HabitId, HabitStats>>> {
        self.refresh(store, today, first_day);
        if let Some(stats) = &self.stats {
            return Ok(Rc::clone(stats));
        }
        let stats = Rc::new(store.all_habit_stats(today, first_day)?);
        self.stats = Some(Rc::clone(&stats));
        Ok(stats)
    }

    /// How each day from `from` to `today` went.
    pub fn summaries(
        &mut self,
        store: &Store,
        from: NaiveDate,
        today: NaiveDate,
        first_day: Weekday,
    ) -> Result<Rc<[DaySummary]>> {
        self.refresh(store, today, first_day);
        if let Some((kept_from, days)) = &self.summaries
            && *kept_from == from
        {
            return Ok(Rc::clone(days));
        }
        let days: Rc<[DaySummary]> = store.daily_summaries(from, today, first_day)?.into();
        self.summaries = Some((from, Rc::clone(&days)));
        Ok(days)
    }
}

#[cfg(test)]
mod tests {
    use grap_core::HabitDraft;

    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    #[test]
    fn results_are_kept_until_the_data_changes() {
        let store = Store::open_in_memory().unwrap();
        let habit = store.add_habit(&HabitDraft::new("Read", d(1))).unwrap();
        let mut cache = Cache::default();

        let first = cache.stats(&store, d(10), Weekday::Mon).unwrap();
        let again = cache.stats(&store, d(10), Weekday::Mon).unwrap();
        assert!(Rc::ptr_eq(&first, &again));
        assert_eq!(first[&habit.id].total_done, 0);

        store.set_done(habit.id, d(10), true).unwrap();
        let after = cache.stats(&store, d(10), Weekday::Mon).unwrap();
        assert_eq!(after[&habit.id].total_done, 1);
    }

    #[test]
    fn a_new_day_or_week_start_reads_again() {
        let store = Store::open_in_memory().unwrap();
        let habit = store.add_habit(&HabitDraft::new("Read", d(1))).unwrap();
        store.set_done(habit.id, d(9), true).unwrap();
        let mut cache = Cache::default();

        let days = cache.summaries(&store, d(8), d(9), Weekday::Mon).unwrap();
        assert_eq!(days.len(), 2);
        let same = cache.summaries(&store, d(8), d(9), Weekday::Mon).unwrap();
        assert!(Rc::ptr_eq(&days, &same));

        let next_day = cache.summaries(&store, d(8), d(10), Weekday::Mon).unwrap();
        assert_eq!(next_day.len(), 3);
        let other_start = cache.summaries(&store, d(7), d(10), Weekday::Mon).unwrap();
        assert_eq!(other_start.len(), 4);
        let other_week = cache.summaries(&store, d(7), d(10), Weekday::Sun).unwrap();
        assert!(!Rc::ptr_eq(&other_start, &other_week));
    }
}
