//! The Progress screen: a history calendar and stats per habit.

use chrono::{Datelike, Days, NaiveDate, Weekday};
use eframe::egui;
use grap_core::DaySummary;
use grap_core::schedule::{short_name, week_start};

use super::Cx;
use crate::widgets::{card, streak_text};

/// The most weeks the calendar shows, the current one included. A narrow
/// window shows as many as fit, but always enough for the 30-day chart.
const CALENDAR_WEEKS: std::ops::RangeInclusive<u64> = 6..=20;
const CELL: f32 = 16.0;
const GAP: f32 = 4.0;
const LABEL_WIDTH: f32 = 32.0;
const MONTH_ROW: f32 = 16.0;

#[derive(Default)]
pub struct ProgressView;

impl ProgressView {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        ui.heading("Progress");
        ui.add_space(8.0);

        let (today, first_day) = (cx.today, cx.settings.first_day_of_week);
        let weeks = weeks_that_fit(ui.available_width() - 2.0 * crate::widgets::CARD_MARGIN_X);
        let first = calendar_start(today, weeks, first_day);
        let Some(days) = cx.summaries(first) else {
            return;
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            card(ui, |ui| {
                card_title(ui, "History");
                ui.label(
                    egui::RichText::new(overall_summary(&days, 30))
                        .small()
                        .weak(),
                );
                ui.add_space(6.0);
                calendar(ui, &days, first);
            });
            card(ui, |ui| {
                card_title(ui, "Last 30 days");
                let caption = "Bars show the share done each day, the line its 7-day average.";
                ui.label(egui::RichText::new(caption).small().weak());
                ui.add_space(6.0);
                completion_chart(ui, &days[days.len().saturating_sub(30)..], today);
            });
            card(ui, |ui| habit_table(ui, cx));
        });
    }
}

fn card_title(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(crate::fonts::semibold(16.0)));
}

/// A bar per day for the share done, with a line for the 7-day average.
/// The x axis counts days back from today (0 is today).
fn completion_chart(ui: &mut egui::Ui, days: &[DaySummary], today: NaiveDate) {
    let x_of = |date: NaiveDate| (date - today).num_days() as f64;

    let accent = ui.visuals().selection.bg_fill;
    let bars: Vec<egui_plot::Bar> = days
        .iter()
        .filter_map(|day| {
            let rate = day.rate()?;
            Some(
                egui_plot::Bar::new(x_of(day.date), f64::from(rate) * 100.0)
                    .name(day_tooltip(day))
                    .width(0.62)
                    .fill(accent)
                    .stroke(egui::Stroke::NONE),
            )
        })
        .collect();
    let average: Vec<[f64; 2]> = days
        .iter()
        .zip(rolling_rate(days, 7))
        .filter_map(|(day, rate)| Some([x_of(day.date), rate? * 100.0]))
        .collect();

    let line_color = ui.visuals().strong_text_color();
    egui_plot::Plot::new("completion_chart")
        .height(180.0)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .include_y(0.0)
        .include_y(100.0)
        .y_axis_formatter(|mark, _| format!("{:.0}%", mark.value))
        .x_axis_formatter(move |mark, _| {
            let date = today + chrono::Duration::days(mark.value.round() as i64);
            date.format("%-d %b").to_string()
        })
        .show_background(false)
        .show_grid([false, true])
        .show(ui, |plot| {
            plot.bar_chart(
                egui_plot::BarChart::new("Done that day", bars)
                    .color(accent)
                    .element_formatter(Box::new(|bar, _| bar.name.clone())),
            );
            plot.line(
                egui_plot::Line::new("7-day average", average)
                    .color(line_color)
                    .width(2.0),
            );
        });
}

/// For each day, the share done over that day and the `window - 1` days
/// before it (only days inside the slice count). `None` while nothing was due.
fn rolling_rate(days: &[DaySummary], window: usize) -> Vec<Option<f64>> {
    (0..days.len())
        .map(|end| {
            let start = (end + 1).saturating_sub(window);
            let slice = &days[start..=end];
            let due: u32 = slice.iter().map(|day| day.due).sum();
            let done: u32 = slice.iter().map(|day| day.done).sum();
            (due > 0).then(|| f64::from(done) / f64::from(due))
        })
        .collect()
}

/// How many week columns fit in `width`, within the calendar's limits.
fn weeks_that_fit(width: f32) -> u64 {
    let fit = ((width - LABEL_WIDTH) / (CELL + GAP)).floor().max(0.0) as u64;
    fit.clamp(*CALENDAR_WEEKS.start(), *CALENDAR_WEEKS.end())
}

/// The first day shown: the start of the week `weeks - 1` weeks before today's.
fn calendar_start(today: NaiveDate, weeks: u64, first_day_of_week: Weekday) -> NaiveDate {
    week_start(today, first_day_of_week) - Days::new((weeks - 1) * 7)
}

/// "Last 30 days: 41 of 50 done (82%)", over the last `window` days.
fn overall_summary(days: &[DaySummary], window: usize) -> String {
    let recent = &days[days.len().saturating_sub(window)..];
    let due: u32 = recent.iter().map(|day| day.due).sum();
    let done: u32 = recent.iter().map(|day| day.done).sum();
    if due == 0 {
        return format!("Last {window} days: nothing was due yet.");
    }
    let percent = done as f32 / due as f32 * 100.0;
    format!("Last {window} days: {done} of {due} done ({percent:.0}%)")
}

/// One square per day, a column per week, colored by how much was done.
fn calendar(ui: &mut egui::Ui, days: &[DaySummary], first: NaiveDate) {
    let weeks = days.len().div_ceil(7);
    let size = egui::vec2(
        LABEL_WIDTH + weeks as f32 * (CELL + GAP),
        MONTH_ROW + 7.0 * (CELL + GAP),
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    let visuals = ui.visuals();
    let text_color = visuals.weak_text_color();
    let font = egui::FontId::proportional(10.0);
    let empty = visuals
        .faint_bg_color
        .lerp_to_gamma(visuals.weak_text_color(), 0.15);
    let full = visuals.selection.bg_fill;

    let origin = rect.min + egui::vec2(LABEL_WIDTH, MONTH_ROW);
    let cell_rect = |index: usize| {
        let (week, weekday) = (index / 7, index % 7);
        egui::Rect::from_min_size(
            origin + egui::vec2(week as f32 * (CELL + GAP), weekday as f32 * (CELL + GAP)),
            egui::vec2(CELL, CELL),
        )
    };

    // Weekday labels on every other row, so they don't crowd.
    for row in (0..7).step_by(2) {
        let day = first + Days::new(row as u64);
        let y = origin.y + row as f32 * (CELL + GAP) + CELL / 2.0;
        painter.text(
            egui::pos2(rect.min.x, y),
            egui::Align2::LEFT_CENTER,
            short_name(day.weekday()),
            font.clone(),
            text_color,
        );
    }

    let mut hovered = None;
    for (index, day) in days.iter().enumerate() {
        let cell = cell_rect(index);
        // A month label above the first week that starts in it.
        if index % 7 == 0 && day.date.day() <= 7 {
            painter.text(
                egui::pos2(cell.min.x, rect.min.y),
                egui::Align2::LEFT_TOP,
                day.date.format("%b"),
                font.clone(),
                text_color,
            );
        }
        let color = match day.rate() {
            None => empty,
            Some(rate) => empty.lerp_to_gamma(full, 0.25 + 0.75 * rate),
        };
        painter.rect_filled(cell, 5.0, color);
        if response.hover_pos().is_some_and(|pos| cell.contains(pos)) {
            hovered = Some(day);
        }
    }

    if let Some(day) = hovered {
        response.on_hover_text_at_pointer(day_tooltip(day));
    }
}

/// "Fri 11 Dec: 3 of 4 done".
fn day_tooltip(day: &DaySummary) -> String {
    let date = day.date.format("%a %-d %b");
    if day.due == 0 {
        format!("{date}: nothing due")
    } else {
        format!("{date}: {} of {} done", day.done, day.due)
    }
}

fn habit_table(ui: &mut egui::Ui, cx: &mut Cx<'_>) {
    let Some(habits) = cx.load(|store| store.habits(false)) else {
        return;
    };
    if habits.is_empty() {
        ui.label(egui::RichText::new("Add habits to see their progress here.").weak());
        return;
    }

    card_title(ui, "Habits");
    ui.add_space(4.0);
    // A narrow window keeps the two columns that matter most.
    let wide = ui.available_width() >= 440.0;
    let headings: &[&str] = if wide {
        &["Habit", "Streak", "Best", "Last 30 days", "Total"]
    } else {
        &["Habit", "Streak", "Last 30 days"]
    };
    egui::Grid::new("habit_stats")
        .num_columns(headings.len())
        .striped(true)
        .spacing([16.0, 6.0])
        .show(ui, |ui| {
            for heading in headings {
                ui.label(egui::RichText::new(*heading).weak());
            }
            ui.end_row();

            for habit in &habits {
                let Some(stats) = cx.stats(habit.id) else {
                    return;
                };
                ui.label(&habit.name);
                ui.label(streak_text(&stats).unwrap_or_else(|| "–".to_owned()));
                if wide {
                    ui.label(stats.best_streak.to_string());
                }
                ui.label(
                    stats
                        .completion_rate
                        .map_or_else(|| "–".to_owned(), |rate| format!("{:.0}%", rate * 100.0)),
                );
                if wide {
                    ui.label(stats.total_done.to_string());
                }
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, month, day).unwrap()
    }

    fn summary(date: NaiveDate, due: u32, done: u32) -> DaySummary {
        DaySummary { date, due, done }
    }

    #[test]
    fn the_calendar_fits_the_window() {
        assert_eq!(weeks_that_fit(10_000.0), 20);
        assert_eq!(weeks_that_fit(0.0), 6);
        let ten = LABEL_WIDTH + 10.0 * (CELL + GAP);
        assert_eq!(weeks_that_fit(ten), 10);
        assert_eq!(weeks_that_fit(ten - 1.0), 9);
    }

    #[test]
    fn calendar_starts_on_a_week_boundary() {
        // Fri 11 Dec 2026; its week starts Mon 7 Dec.
        assert_eq!(calendar_start(d(12, 11), 1, Weekday::Mon), d(12, 7));
        assert_eq!(calendar_start(d(12, 11), 3, Weekday::Mon), d(11, 23));
        assert_eq!(calendar_start(d(12, 11), 1, Weekday::Sun), d(12, 6));
    }

    #[test]
    fn summary_uses_only_the_window() {
        let days = [
            summary(d(12, 9), 4, 0),
            summary(d(12, 10), 2, 1),
            summary(d(12, 11), 2, 2),
        ];
        assert_eq!(overall_summary(&days, 2), "Last 2 days: 3 of 4 done (75%)");
        assert_eq!(
            overall_summary(&[summary(d(12, 11), 0, 0)], 30),
            "Last 30 days: nothing was due yet."
        );
    }

    #[test]
    fn rolling_rate_pools_the_window() {
        let days = [
            summary(d(12, 8), 0, 0),
            summary(d(12, 9), 2, 2),
            summary(d(12, 10), 2, 0),
            summary(d(12, 11), 4, 3),
        ];
        assert_eq!(
            rolling_rate(&days, 2),
            [None, Some(1.0), Some(0.5), Some(0.5)]
        );
        // A window wider than the data uses what there is.
        assert_eq!(rolling_rate(&days, 7)[3], Some(5.0 / 8.0));
    }

    #[test]
    fn tooltips_describe_the_day() {
        assert_eq!(
            day_tooltip(&summary(d(12, 11), 4, 3)),
            "Fri 11 Dec: 3 of 4 done"
        );
        assert_eq!(
            day_tooltip(&summary(d(12, 11), 0, 0)),
            "Fri 11 Dec: nothing due"
        );
    }
}
