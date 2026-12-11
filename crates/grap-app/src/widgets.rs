//! Small reusable widgets.

use chrono::{Datelike, NaiveDate};
use eframe::egui;
use grap_core::schedule::{WEEK, short_name};
use grap_core::{Schedule, WeekdaySet};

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

/// A rounded box that groups one item of a list.
pub fn card<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(6.0)
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui)
        })
        .inner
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

    #[test]
    fn dates_convert_both_ways() {
        let date = NaiveDate::from_ymd_opt(2028, 2, 29).unwrap();
        assert_eq!(from_jiff(to_jiff(date)), Some(date));
    }
}
