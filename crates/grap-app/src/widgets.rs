//! Small reusable widgets.

use chrono::{Datelike, NaiveDate, NaiveTime, Timelike};
use eframe::egui;
use grap_core::schedule::{WEEK, short_name};
use grap_core::{HabitStats, Schedule, StreakUnit, WeekdaySet};

use crate::icons::{self, Icon};
use crate::theme;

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
        .icon(combo_chevron)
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

/// The main action of a screen or dialog: white on the accent color, with
/// an optional icon before the text.
pub fn primary_button(ui: &mut egui::Ui, icon: Option<Icon>, text: &str) -> egui::Response {
    let white = egui::Color32::WHITE;
    let accent = ui.visuals().selection.bg_fill;
    let label = egui::RichText::new(text).color(white);
    let button = match icon {
        Some(icon) => egui::Button::new((icons::icon(icon).color(white), label)),
        None => egui::Button::new(label),
    };
    ui.add(button.fill(accent))
}

/// A button with an icon before its text.
pub fn labeled_button(ui: &mut egui::Ui, icon: Icon, text: &str) -> egui::Response {
    ui.add(egui::Button::new((icons::icon(icon), text)))
}

/// A button that is just an icon. It has no background until hovered, so
/// rows of them stay quiet. The tooltip says what it does.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, tooltip: &str) -> egui::Response {
    ui.add(
        egui::Button::new(icons::icon(icon).weak())
            .frame_when_inactive(false)
            .min_size(egui::Vec2::splat(30.0)),
    )
    .on_hover_text(tooltip)
}

/// A full-width row of the sidebar: an accent-colored icon, a name, and an
/// optional count on the right. The picked row gets a quiet gray fill.
pub fn sidebar_item(
    ui: &mut egui::Ui,
    selected: bool,
    icon: Icon,
    name: &str,
    count: Option<usize>,
) -> egui::Response {
    let accent = ui.visuals().selection.bg_fill;
    let mut button = egui::Button::new((icons::icon(icon).color(accent), name))
        .truncate()
        .min_size(egui::vec2(ui.available_width(), 32.0));
    if let Some(count) = count {
        button = button.right_text(egui::RichText::new(count.to_string()).weak());
    }
    let button = if selected {
        button.fill(theme::sidebar_selected_fill(ui.visuals()))
    } else {
        button.frame_when_inactive(false)
    };
    ui.add(button)
}

/// The arrow of a drop-down, as a chevron. Pass to `ComboBox::icon`.
pub fn combo_chevron(
    ui: &egui::Ui,
    rect: egui::Rect,
    visuals: &egui::style::WidgetVisuals,
    _is_open: bool,
) {
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        Icon::ChevronDown.unicode(),
        icons::font(14.0),
        visuals.fg_stroke.color,
    );
}

/// The arrow of a collapsible section: a chevron that points right when
/// closed and down when open. Pass to `CollapsingHeader::icon`.
pub fn header_chevron(ui: &mut egui::Ui, openness: f32, response: &egui::Response) {
    let icon = if openness > 0.5 {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    ui.painter().text(
        response.rect.center(),
        egui::Align2::CENTER_CENTER,
        icon.unicode(),
        icons::font(14.0),
        ui.visuals().weak_text_color(),
    );
}

/// A round check mark: an empty ring, or filled with the accent color and
/// a tick once done. Click it to toggle.
pub fn check_circle(ui: &mut egui::Ui, done: bool, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(26.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, done, label));
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let accent = visuals.selection.bg_fill;
        let center = rect.center();
        if done {
            ui.painter().circle_filled(center, 11.0, accent);
            ui.painter().text(
                center,
                egui::Align2::CENTER_CENTER,
                Icon::Check.unicode(),
                icons::font(14.0),
                egui::Color32::WHITE,
            );
        } else {
            let color = if response.hovered() {
                accent
            } else {
                visuals.weak_text_color()
            };
            ui.painter()
                .circle_stroke(center, 10.25, egui::Stroke::new(1.5, color));
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The track of a segmented control: a rounded strip holding [`segment`]s.
pub fn segmented<R>(ui: &mut egui::Ui, add_segments: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .corner_radius(theme::CONTROL_RADIUS)
        .inner_margin(2.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(add_segments).inner
        })
        .inner
}

/// One choice inside a [`segmented`] control. The picked one is raised.
pub fn segment<'a>(
    ui: &mut egui::Ui,
    selected: bool,
    atoms: impl egui::IntoAtoms<'a>,
) -> egui::Response {
    let button = egui::Button::new(atoms)
        .corner_radius(theme::CONTROL_RADIUS - 2)
        .min_size(egui::vec2(30.0, 26.0));
    let button = if selected {
        button.fill(theme::segment_fill(ui.visuals()))
    } else {
        button.frame_when_inactive(false)
    };
    ui.add(button)
}

/// A small heading above a group of cards, like in a settings list.
pub fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text.to_uppercase()).small().weak());
}

/// A dialog over the app: a rounded panel with room around its contents.
pub fn modal(ui: &egui::Ui, id_salt: &str) -> egui::Modal {
    egui::Modal::new(egui::Id::unique(id_salt)).frame(egui::Frame::window(ui.style()))
}

/// The title at the top of a dialog.
pub fn dialog_title(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(crate::fonts::semibold(20.0)));
}

/// The small caption above a field in a form.
pub fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().weak());
}

/// The row of buttons at the bottom of a dialog, lined up on the right.
/// Add the main button first: it ends up rightmost.
pub fn dialog_buttons<R>(ui: &mut egui::Ui, add_buttons: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            add_buttons,
        )
        .inner
    })
    .inner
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
    let modal = modal(ui, id_salt).show(ui.ctx(), |ui| {
        ui.set_width(340.0);
        dialog_title(ui, title);
        ui.add_space(6.0);
        ui.label(message);
        ui.add_space(12.0);
        dialog_buttons(ui, |ui| {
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
            .show_icon(false)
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
