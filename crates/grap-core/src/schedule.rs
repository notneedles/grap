//! When a habit is due.

use std::fmt;

use chrono::{Datelike, Days, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

/// How often a habit should be done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Schedule {
    /// Every day.
    #[default]
    Daily,
    /// On the chosen days of the week.
    Weekdays { days: WeekdaySet },
    /// Every `n` days, counted from the habit's start date.
    EveryNDays { n: u16 },
    /// A number of times per week, on any days.
    TimesPerWeek { times: u8 },
}

impl Schedule {
    /// Whether the habit can be done on `date`, for a habit that starts on `start`.
    ///
    /// For [`Schedule::TimesPerWeek`] every day qualifies: whether the week's
    /// quota is already met is decided by [`Schedule::is_due`].
    pub fn occurs_on(&self, start: NaiveDate, date: NaiveDate) -> bool {
        if date < start {
            return false;
        }
        match *self {
            Schedule::Daily | Schedule::TimesPerWeek { .. } => true,
            Schedule::Weekdays { days } => days.contains(date.weekday()),
            Schedule::EveryNDays { n } => {
                let n = i64::from(n.max(1));
                (date - start).num_days() % n == 0
            }
        }
    }

    /// Whether the habit still needs doing on `date`.
    ///
    /// `done_on_date` says whether it was already checked off that day, and
    /// `done_in_week` how many times it was done in the week containing `date`
    /// (including that day).
    pub fn is_due(
        &self,
        start: NaiveDate,
        date: NaiveDate,
        done_on_date: bool,
        done_in_week: u32,
    ) -> bool {
        if done_on_date || !self.occurs_on(start, date) {
            return false;
        }
        match *self {
            Schedule::TimesPerWeek { times } => done_in_week < u32::from(times),
            _ => true,
        }
    }
}

impl fmt::Display for Schedule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Schedule::Daily => f.write_str("Every day"),
            Schedule::Weekdays { days } if days == WeekdaySet::WORKDAYS => f.write_str("Weekdays"),
            Schedule::Weekdays { days } if days == WeekdaySet::WEEKEND => f.write_str("Weekends"),
            Schedule::Weekdays { days } => write!(f, "On {days}"),
            Schedule::EveryNDays { n: 0 | 1 } => f.write_str("Every day"),
            Schedule::EveryNDays { n: 2 } => f.write_str("Every other day"),
            Schedule::EveryNDays { n } => write!(f, "Every {n} days"),
            Schedule::TimesPerWeek { times: 1 } => f.write_str("Once a week"),
            Schedule::TimesPerWeek { times: 2 } => f.write_str("Twice a week"),
            Schedule::TimesPerWeek { times } => write!(f, "{times} times a week"),
        }
    }
}

/// A set of days of the week, stored as a bitmask (Monday is bit 0).
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WeekdaySet(u8);

impl WeekdaySet {
    pub const EMPTY: Self = Self(0);
    pub const WORKDAYS: Self = Self(0b0001_1111);
    pub const WEEKEND: Self = Self(0b0110_0000);
    pub const ALL: Self = Self(0b0111_1111);

    pub fn contains(self, day: Weekday) -> bool {
        self.0 & Self::bit(day) != 0
    }

    pub fn insert(&mut self, day: Weekday) {
        self.0 |= Self::bit(day);
    }

    pub fn remove(&mut self, day: Weekday) {
        self.0 &= !Self::bit(day);
    }

    pub fn set(&mut self, day: Weekday, on: bool) {
        if on {
            self.insert(day);
        } else {
            self.remove(day);
        }
    }

    pub fn is_empty(self) -> bool {
        self.0 & Self::ALL.0 == 0
    }

    /// The days in the set, Monday first.
    pub fn iter(self) -> impl Iterator<Item = Weekday> {
        WEEK.into_iter().filter(move |day| self.contains(*day))
    }

    fn bit(day: Weekday) -> u8 {
        1 << day.num_days_from_monday()
    }
}

impl FromIterator<Weekday> for WeekdaySet {
    fn from_iter<I: IntoIterator<Item = Weekday>>(days: I) -> Self {
        let mut set = Self::EMPTY;
        for day in days {
            set.insert(day);
        }
        set
    }
}

impl fmt::Debug for WeekdaySet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

impl fmt::Display for WeekdaySet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.iter().map(short_name).collect();
        f.write_str(&names.join(", "))
    }
}

/// The days of the week, Monday first.
pub const WEEK: [Weekday; 7] = [
    Weekday::Mon,
    Weekday::Tue,
    Weekday::Wed,
    Weekday::Thu,
    Weekday::Fri,
    Weekday::Sat,
    Weekday::Sun,
];

/// The English name of `day`, such as "Monday".
pub fn full_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
        Weekday::Sun => "Sunday",
    }
}

/// A three-letter English name for `day`, such as "Mon".
pub fn short_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

/// The first day of the week containing `date`, for weeks starting on `week_start`.
pub fn week_start(date: NaiveDate, week_start: Weekday) -> NaiveDate {
    let back = date.weekday().days_since(week_start);
    date - Days::new(u64::from(back))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    // 2026-12-07 is a Monday.
    const MON: (i32, u32, u32) = (2026, 12, 7);

    fn mon() -> NaiveDate {
        d(MON.0, MON.1, MON.2)
    }

    #[test]
    fn nothing_is_due_before_the_start_date() {
        let start = mon();
        assert!(!Schedule::Daily.occurs_on(start, start.pred_opt().unwrap()));
        assert!(Schedule::Daily.occurs_on(start, start));
    }

    #[test]
    fn weekdays_only_on_chosen_days() {
        let days: WeekdaySet = [Weekday::Mon, Weekday::Thu].into_iter().collect();
        let schedule = Schedule::Weekdays { days };
        let start = d(2026, 1, 1);
        assert!(schedule.occurs_on(start, mon()));
        assert!(!schedule.occurs_on(start, d(2026, 12, 8)));
        assert!(schedule.occurs_on(start, d(2026, 12, 10)));
    }

    #[test]
    fn every_n_days_counts_from_the_start() {
        let schedule = Schedule::EveryNDays { n: 3 };
        let start = mon();
        let due: Vec<bool> = (0..7)
            .map(|i| schedule.occurs_on(start, start + Days::new(i)))
            .collect();
        assert_eq!(due, [true, false, false, true, false, false, true]);
    }

    #[test]
    fn every_zero_days_behaves_like_daily() {
        let schedule = Schedule::EveryNDays { n: 0 };
        assert!(schedule.occurs_on(mon(), mon() + Days::new(5)));
    }

    #[test]
    fn times_per_week_stops_once_the_quota_is_met() {
        let schedule = Schedule::TimesPerWeek { times: 3 };
        let start = d(2026, 1, 1);
        assert!(schedule.is_due(start, mon(), false, 2));
        assert!(!schedule.is_due(start, mon(), false, 3));
    }

    #[test]
    fn nothing_is_due_twice_on_the_same_day() {
        assert!(!Schedule::Daily.is_due(mon(), mon(), true, 1));
    }

    #[test]
    fn week_start_goes_back_to_the_chosen_day() {
        let thu = d(2026, 12, 10);
        assert_eq!(week_start(thu, Weekday::Mon), mon());
        assert_eq!(week_start(thu, Weekday::Sun), d(2026, 12, 6));
        assert_eq!(week_start(mon(), Weekday::Mon), mon());
    }

    #[test]
    fn weekday_set_round_trips() {
        let mut set = WeekdaySet::EMPTY;
        assert!(set.is_empty());
        set.set(Weekday::Sat, true);
        set.set(Weekday::Sun, true);
        assert_eq!(set, WeekdaySet::WEEKEND);
        set.remove(Weekday::Sat);
        assert_eq!(set.iter().collect::<Vec<_>>(), [Weekday::Sun]);
    }

    #[test]
    fn descriptions_read_naturally() {
        let days: WeekdaySet = [Weekday::Tue, Weekday::Fri].into_iter().collect();
        assert_eq!(Schedule::Daily.to_string(), "Every day");
        assert_eq!(
            Schedule::Weekdays {
                days: WeekdaySet::WORKDAYS
            }
            .to_string(),
            "Weekdays"
        );
        assert_eq!(Schedule::Weekdays { days }.to_string(), "On Tue, Fri");
        assert_eq!(Schedule::EveryNDays { n: 2 }.to_string(), "Every other day");
        assert_eq!(
            Schedule::TimesPerWeek { times: 4 }.to_string(),
            "4 times a week"
        );
    }

    #[test]
    fn serializes_to_stable_json() {
        let days: WeekdaySet = [Weekday::Mon, Weekday::Wed].into_iter().collect();
        let json = serde_json::to_string(&Schedule::Weekdays { days }).unwrap();
        assert_eq!(json, r#"{"kind":"weekdays","days":5}"#);
        let back: Schedule = serde_json::from_str(&json).unwrap();
        assert_eq!(back, Schedule::Weekdays { days });
    }
}
