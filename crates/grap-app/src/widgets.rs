//! Small reusable widgets.

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};
use eframe::egui;
use grap_core::schedule::{WEEK, short_name};
use grap_core::{HabitStats, Schedule, StreakUnit, WeekdaySet};

/// Whether every word of `query` appears in at least one of `fields`,
/// ignoring case. An empty query matches everything.
pub fn matches_search(query: &str, fields: &[&str]) -> bool {
    let fields: Vec<String> = fields.iter().map(|field| field.to_lowercase()).collect();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| fields.iter().any(|field| field.contains(word)))
}

/// "Nothing matches “run”."
pub fn no_match(query: &str) -> String {
    format!("Nothing matches \u{201c}{}\u{201d}.", query.trim())
}

/// A short streak label such as "5 in a row" or "3 weeks in a row", or
/// `None` when there is no streak going.
pub fn streak_text(stats: &HabitStats) -> Option<String> {
    match (stats.current_streak, stats.unit) {
        (0, _) => None,
        (n, StreakUnit::Times) => Some(format!("{n} in a row")),
        (1, StreakUnit::Weeks) => Some("1 week in a row".to_owned()),
        (n, StreakUnit::Weeks) => Some(format!("{n} weeks in a row")),
    }
}

/// A one-line summary of a habit's stats for lists.
pub fn stats_summary(stats: &HabitStats) -> String {
    let mut parts = Vec::new();
    if let Some(streak) = streak_text(stats) {
        parts.push(streak);
    }
    if stats.best_streak > stats.current_streak {
        parts.push(format!("best {}", stats.best_streak));
    }
    if let Some(rate) = stats.completion_rate {
        parts.push(format!("{:.0}% in the last 30 days", rate * 100.0));
    }
    match stats.total_done {
        0 => parts.push("not done yet".to_owned()),
        1 => parts.push("done once".to_owned()),
        n => parts.push(format!("done {n} times")),
    }
    parts.join(" · ")
}

const SCHEDULE_KINDS: [&str; 4] = [
    "Every day",
    "On certain days",
    "Every few days",
    "A few times a week",
];

/// Edits a [`Schedule`]: a drop-down for the kind of schedule, then the
/// controls that kind needs. Returns whether anything changed.
pub fn schedule_editor(ui: &mut egui::Ui, schedule: &mut Schedule) -> bool {
    let before = *schedule;

    let mut kind = match schedule {
        Schedule::Daily => 0,
        Schedule::Weekdays { .. } => 1,
        Schedule::EveryNDays { .. } => 2,
        Schedule::TimesPerWeek { .. } => 3,
    };
    let picked = egui::ComboBox::from_id_salt("schedule_kind")
        .width(200.0)
        .show_index(ui, &mut kind, SCHEDULE_KINDS.len(), |i| SCHEDULE_KINDS[i]);
    if picked.changed() {
        *schedule = match kind {
            1 => Schedule::Weekdays {
                days: WeekdaySet::WORKDAYS,
            },
            2 => Schedule::EveryNDays { n: 2 },
            3 => Schedule::TimesPerWeek { times: 3 },
            _ => Schedule::Daily,
        };
    }

    match schedule {
        Schedule::Daily => {}
        Schedule::Weekdays { days } => {
            ui.horizontal(|ui| {
                for day in WEEK {
                    let on = days.contains(day);
                    if ui.selectable_label(on, short_name(day)).clicked() {
                        days.set(day, !on);
                    }
                }
            });
        }
        Schedule::EveryNDays { n } => {
            ui.horizontal(|ui| {
                ui.label("Every");
                ui.add(egui::DragValue::new(n).range(1..=365));
                ui.label("days");
            });
        }
        Schedule::TimesPerWeek { times } => {
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(times).range(1..=7));
                ui.label("times a week");
            });
        }
    }

    *schedule != before
}

/// A rounded box that groups one item of a list. It stands out from the
/// background by its fill alone.
pub fn card<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(crate::theme::CARD_RADIUS)
        .inner_margin(egui::Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
}

/// The main action of a screen or dialog: white text on the accent color.
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let accent = ui.visuals().selection.bg_fill;
    ui.add(egui::Button::new(egui::RichText::new(text).color(egui::Color32::WHITE)).fill(accent))
}

/// A dialog asking whether to delete something. Returns `Some(true)` to
/// delete, `Some(false)` when cancelled (including Escape or a click
/// outside), and `None` while it is still open.
pub fn confirm_delete(
    ui: &mut egui::Ui,
    id_salt: &str,
    title: &str,
    message: &str,
) -> Option<bool> {
    let modal = egui::Modal::new(egui::Id::unique(id_salt)).show(ui.ctx(), |ui| {
        ui.set_width(340.0);
        ui.heading(title);
        ui.add_space(6.0);
        ui.label(message);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            // White on the error color reads well in both light and dark themes.
            let delete =
                egui::Button::new(egui::RichText::new("Delete").color(egui::Color32::WHITE))
                    .fill(ui.visuals().error_fg_color);
            if ui.add(delete).clicked() {
                Some(true)
            } else if ui.button("Cancel").clicked() {
                Some(false)
            } else {
                None
            }
        })
        .inner
    });
    if modal.should_close() {
        Some(false)
    } else {
        modal.inner
    }
}

/// Hours and minutes as two drag-or-type fields, e.g. "20 : 05".
pub fn time_picker(ui: &mut egui::Ui, time: &mut NaiveTime) -> egui::Response {
    let mut hour = time.hour();
    let mut minute = time.minute();
    let two_digits = |value: f64, _| format!("{:02}", value as u32);
    let hours = ui.add(
        egui::DragValue::new(&mut hour)
            .range(0..=23)
            .speed(0.1)
            .custom_formatter(two_digits),
    );
    ui.label(":");
    let minutes = ui.add(
        egui::DragValue::new(&mut minute)
            .range(0..=59)
            .speed(0.2)
            .custom_formatter(two_digits),
    );
    if let Some(new_time) = NaiveTime::from_hms_opt(hour, minute, 0) {
        *time = new_time;
    }
    hours | minutes
}

/// A button that opens a calendar to pick a date.
pub fn date_picker(ui: &mut egui::Ui, id_salt: &str, date: &mut NaiveDate) -> egui::Response {
    let mut picked = to_jiff(*date);
    let mut response = ui.add(
        egui_extras::DatePickerButton::new(&mut picked)
            .id_salt(id_salt)
            .calendar_week(false)
            .format("%a %-d %b %Y"),
    );
    if let Some(new_date) = from_jiff(picked).filter(|new_date| new_date != date) {
        *date = new_date;
        response.mark_changed();
    }
    response
}

fn to_jiff(date: NaiveDate) -> jiff::civil::Date {
    // NaiveDate's months and days always fit; years outside jiff's range are clamped.
    let year = date.year().clamp(-9999, 9999) as i16;
    jiff::civil::date(year, date.month() as i8, date.day() as i8)
}

fn from_jiff(date: jiff::civil::Date) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(
        i32::from(date.year()),
        date.month() as u32,
        date.day() as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(current: u32, best: u32, rate: Option<f32>, total: u32) -> HabitStats {
        HabitStats {
            unit: StreakUnit::Times,
            current_streak: current,
            best_streak: best,
            total_done: total,
            completion_rate: rate,
        }
    }

    #[test]
    fn search_matches_every_word_anywhere() {
        let fields = ["Read 20 pages", "Before bed"];
        assert!(matches_search("", &fields));
        assert!(matches_search("read", &fields));
        assert!(matches_search("PAGES bed", &fields));
        assert!(!matches_search("read gym", &fields));
        assert!(matches_search("  read   ", &fields));
    }

    #[test]
    fn no_match_quotes_the_query() {
        assert_eq!(no_match(" gym "), "Nothing matches \u{201c}gym\u{201d}.");
    }

    #[test]
    fn streaks_read_naturally() {
        assert_eq!(streak_text(&stats(0, 4, None, 4)), None);
        assert_eq!(streak_text(&stats(5, 5, None, 5)).unwrap(), "5 in a row");
        let weekly = HabitStats {
            unit: StreakUnit::Weeks,
            ..stats(1, 1, None, 3)
        };
        assert_eq!(streak_text(&weekly).unwrap(), "1 week in a row");
    }

    #[test]
    fn summary_skips_what_does_not_apply() {
        assert_eq!(stats_summary(&stats(0, 0, None, 0)), "not done yet");
        assert_eq!(
            stats_summary(&stats(3, 7, Some(0.8), 20)),
            "3 in a row · best 7 · 80% in the last 30 days · done 20 times"
        );
        assert_eq!(
            stats_summary(&stats(2, 2, Some(1.0), 1)),
            "2 in a row · 100% in the last 30 days · done once"
        );
    }

    #[test]
    fn dates_convert_both_ways() {
        let date = NaiveDate::from_ymd_opt(2028, 2, 29).unwrap();
        assert_eq!(from_jiff(to_jiff(date)), Some(date));
    }
}
