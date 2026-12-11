//! Streaks and completion rates.

use std::collections::{BTreeSet, HashMap};

use chrono::{Days, NaiveDate, Weekday};

use crate::error::Result;
use crate::habit::{Habit, HabitId};
use crate::schedule::{Schedule, week_start};
use crate::store::Store;

/// How many days back the completion rate looks, today included.
pub const RATE_WINDOW_DAYS: u64 = 30;

/// What a streak counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreakUnit {
    /// Due days completed in a row.
    Times,
    /// Weeks in a row with the weekly quota met ("N times a week" habits).
    Weeks,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HabitStats {
    pub unit: StreakUnit,
    /// The run that is still going. A due day (or week) that isn't over yet
    /// doesn't break it.
    pub current_streak: u32,
    pub best_streak: u32,
    /// Every check-in ever recorded.
    pub total_done: u32,
    /// Share of what was due in the last [`RATE_WINDOW_DAYS`] days that was
    /// done, from 0.0 to 1.0. `None` when nothing was due yet.
    pub completion_rate: Option<f32>,
}

/// Works out a habit's stats as of `today`, from the dates it was done.
pub fn habit_stats(
    habit: &Habit,
    done: &BTreeSet<NaiveDate>,
    today: NaiveDate,
    first_day_of_week: Weekday,
) -> HabitStats {
    let total_done = done.range(..=today).count() as u32;
    let window_start = today - Days::new(RATE_WINDOW_DAYS - 1);

    match habit.schedule {
        Schedule::TimesPerWeek { times } => {
            let times = u32::from(times);
            // One entry per week: (first day, times done that week).
            let mut weeks: Vec<(NaiveDate, u32)> = Vec::new();
            let mut week = week_start(habit.start_date, first_day_of_week);
            while week <= today {
                let end = week + Days::new(6);
                let count = done.range(week..=end).count() as u32;
                weeks.push((week, count));
                week = week + Days::new(7);
            }
            // The current week is still open: leave it out unless the quota is met.
            if weeks.last().is_some_and(|&(_, count)| count < times) {
                weeks.pop();
            }

            let met: Vec<bool> = weeks.iter().map(|&(_, count)| count >= times).collect();
            let recent: Vec<&(NaiveDate, u32)> = weeks
                .iter()
                .filter(|(first, _)| *first + Days::new(6) >= window_start)
                .collect();
            let completion_rate = (!recent.is_empty()).then(|| {
                let got: u32 = recent.iter().map(|&&(_, count)| count.min(times)).sum();
                got as f32 / (recent.len() as u32 * times) as f32
            });

            HabitStats {
                unit: StreakUnit::Weeks,
                current_streak: trailing_run(&met),
                best_streak: longest_run(&met),
                total_done,
                completion_rate,
            }
        }
        schedule => {
            // One entry per due day: (date, done).
            let mut due: Vec<(NaiveDate, bool)> = habit
                .start_date
                .iter_days()
                .take_while(|date| *date <= today)
                .filter(|date| schedule.occurs_on(habit.start_date, *date))
                .map(|date| (date, done.contains(&date)))
                .collect();
            // Today isn't over: an unchecked today doesn't count yet.
            if due.last() == Some(&(today, false)) {
                due.pop();
            }

            let hits: Vec<bool> = due.iter().map(|&(_, done)| done).collect();
            let recent: Vec<bool> = due
                .iter()
                .filter(|(date, _)| *date >= window_start)
                .map(|&(_, done)| done)
                .collect();
            let completion_rate = (!recent.is_empty())
                .then(|| recent.iter().filter(|done| **done).count() as f32 / recent.len() as f32);

            HabitStats {
                unit: StreakUnit::Times,
                current_streak: trailing_run(&hits),
                best_streak: longest_run(&hits),
                total_done,
                completion_rate,
            }
        }
    }
}

/// How many `true` values end the slice.
fn trailing_run(values: &[bool]) -> u32 {
    values.iter().rev().take_while(|value| **value).count() as u32
}

/// The longest run of `true` values in the slice.
fn longest_run(values: &[bool]) -> u32 {
    let mut best = 0;
    let mut run = 0;
    for value in values {
        run = if *value { run + 1 } else { 0 };
        best = best.max(run);
    }
    best
}

impl Store {
    /// A habit's stats as of `today`. See [`habit_stats`].
    pub fn habit_stats(
        &self,
        habit: &Habit,
        today: NaiveDate,
        first_day_of_week: Weekday,
    ) -> Result<HabitStats> {
        let done: BTreeSet<NaiveDate> = self.check_in_dates(habit.id)?.into_iter().collect();
        Ok(habit_stats(habit, &done, today, first_day_of_week))
    }

    /// The stats of every habit, archived ones included, as of `today`.
    /// Reads all check-ins in one query instead of one per habit.
    pub fn all_habit_stats(
        &self,
        today: NaiveDate,
        first_day_of_week: Weekday,
    ) -> Result<HashMap<HabitId, HabitStats>> {
        let mut done: HashMap<HabitId, BTreeSet<NaiveDate>> = HashMap::new();
        let mut statement = self
            .conn
            .prepare_cached("SELECT habit_id, date FROM check_ins")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            done.entry(HabitId(row.get(0)?))
                .or_default()
                .insert(row.get(1)?);
        }
        let none = BTreeSet::new();
        Ok(self
            .habits(true)?
            .iter()
            .map(|habit| {
                let done = done.get(&habit.id).unwrap_or(&none);
                (habit.id, habit_stats(habit, done, today, first_day_of_week))
            })
            .collect())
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

    fn habit(schedule: Schedule, start: NaiveDate) -> Habit {
        Habit {
            id: HabitId(1),
            name: "Test".into(),
            description: String::new(),
            schedule,
            start_date: start,
            reminder: None,
            list: None,
            created_at: chrono::Utc::now(),
            archived: false,
        }
    }

    fn dates(days: &[u32]) -> BTreeSet<NaiveDate> {
        days.iter().map(|day| d(*day)).collect()
    }

    fn stats(habit: &Habit, done: &[u32], today: u32) -> HabitStats {
        habit_stats(habit, &dates(done), d(today), Weekday::Mon)
    }

    #[test]
    fn runs_are_counted() {
        assert_eq!(trailing_run(&[true, false, true, true]), 2);
        assert_eq!(trailing_run(&[true, false]), 0);
        assert_eq!(longest_run(&[true, true, true, false, true]), 3);
        assert_eq!(longest_run(&[]), 0);
    }

    #[test]
    fn daily_streak_survives_an_unfinished_today() {
        let h = habit(Schedule::Daily, d(1));
        // Done the 8th to the 10th, not yet on the 11th.
        let s = stats(&h, &[8, 9, 10], 11);
        assert_eq!(s.unit, StreakUnit::Times);
        assert_eq!(s.current_streak, 3);
        // Done today as well.
        assert_eq!(stats(&h, &[8, 9, 10, 11], 11).current_streak, 4);
    }

    #[test]
    fn a_missed_day_breaks_the_streak() {
        let h = habit(Schedule::Daily, d(1));
        let s = stats(&h, &[1, 2, 3, 4, 6, 7], 8);
        assert_eq!(s.current_streak, 2);
        assert_eq!(s.best_streak, 4);
        assert_eq!(s.total_done, 6);
    }

    #[test]
    fn days_off_the_schedule_do_not_break_the_streak() {
        let h = habit(
            Schedule::Weekdays {
                days: WeekdaySet::WORKDAYS,
            },
            d(1),
        );
        // Thu 3, Fri 4, (weekend), Mon 7, Tue 8.
        let s = stats(&h, &[3, 4, 7, 8], 9);
        assert_eq!(s.current_streak, 4);
    }

    #[test]
    fn weekly_streak_counts_weeks_with_the_quota_met() {
        let h = habit(Schedule::TimesPerWeek { times: 2 }, d(1));
        // Week of the 30th Nov: 2 (met). Week of the 7th: 1 so far (still open).
        let s = stats(&h, &[1, 3, 8], 9);
        assert_eq!(s.unit, StreakUnit::Weeks);
        assert_eq!(s.current_streak, 1);

        // Meeting it this week extends the streak right away.
        assert_eq!(stats(&h, &[1, 3, 8, 9], 9).current_streak, 2);
    }

    #[test]
    fn completion_rate_covers_what_was_due() {
        let h = habit(Schedule::EveryNDays { n: 2 }, d(1));
        // Due on 1, 3, 5, 7, 9 (today, not done yet: left out). Done 3 of 4.
        let s = stats(&h, &[1, 3, 7], 9);
        assert_eq!(s.completion_rate, Some(0.75));
    }

    #[test]
    fn nothing_due_yet_means_no_rate() {
        let h = habit(Schedule::Daily, d(11));
        let s = stats(&h, &[], 11);
        assert_eq!(s.completion_rate, None);
        assert_eq!(s.current_streak, 0);
        assert_eq!(s.best_streak, 0);
    }

    #[test]
    fn store_reads_check_ins_for_stats() {
        let store = Store::open_in_memory().unwrap();
        let added = store
            .add_habit(&crate::habit::HabitDraft::new("Read", d(1)))
            .unwrap();
        for day in [9, 10] {
            store.set_done(added.id, d(day), true).unwrap();
        }
        let s = store.habit_stats(&added, d(11), Weekday::Mon).unwrap();
        assert_eq!(s.current_streak, 2);
        assert_eq!(s.total_done, 2);
    }

    #[test]
    fn all_habit_stats_matches_one_by_one() {
        let store = Store::open_in_memory().unwrap();
        let read = store.add_habit(&HabitDraft::new("Read", d(1))).unwrap();
        let mut draft = HabitDraft::new("Gym", d(1));
        draft.schedule = Schedule::TimesPerWeek { times: 2 };
        let gym = store.add_habit(&draft).unwrap();
        let idle = store.add_habit(&HabitDraft::new("Idle", d(1))).unwrap();
        store.set_habit_archived(idle.id, true).unwrap();
        for day in [8, 9, 10] {
            store.set_done(read.id, d(day), true).unwrap();
        }
        store.set_done(gym.id, d(8), true).unwrap();

        let all = store.all_habit_stats(d(10), Weekday::Mon).unwrap();
        assert_eq!(all.len(), 3);
        for habit in [&read, &gym, &idle] {
            let one = store.habit_stats(habit, d(10), Weekday::Mon).unwrap();
            assert_eq!(all[&habit.id], one, "{}", habit.name);
        }
        assert_eq!(all[&read.id].current_streak, 3);
    }
}
