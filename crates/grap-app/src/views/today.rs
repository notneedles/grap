//! The Today screen: check off the habits due on a day.

use chrono::{Days, NaiveDate};
use eframe::egui;
use grap_core::{DayItem, HabitList};

use super::Cx;
use crate::icons::{self, Icon};
use crate::widgets::{
    card, check_circle, matches_search, no_match, segment, segmented, streak_text,
};

/// Shows today by default; the arrows step back through past days so a
/// forgotten check-in can still be recorded.
#[derive(Default)]
pub struct TodayView {
    days_back: u64,
}

impl TodayView {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        let date = cx.today - Days::new(self.days_back);
        let list = cx.picked_list();

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.heading(day_title(date, cx.today));
                ui.label(egui::RichText::new(day_subtitle(date, list.as_ref())).weak());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.day_switcher(ui);
            });
        });
        ui.add_space(8.0);

        let first_day = cx.settings.first_day_of_week;
        let Some(mut items) = cx.load(|store| store.day(date, first_day)) else {
            return;
        };
        items.retain(|item| cx.in_list(&item.habit));

        if items.is_empty() {
            let has_habits = cx
                .load(|store| store.habits(false))
                .is_some_and(|habits| habits.iter().any(|habit| cx.in_list(habit)));
            let hint = match (has_habits, &list) {
                (true, _) => "Nothing is due on this day.",
                (false, None) => "No habits yet. Add some on the Habits screen.",
                (false, Some(_)) => "This list has no habits yet. Add some on the Habits screen.",
            };
            ui.label(egui::RichText::new(hint).weak());
            return;
        }

        let done = items.iter().filter(|item| item.done).count();
        ui.horizontal(|ui| {
            // A slim bar that fills up as the day's habits get done.
            let summary = egui::RichText::new(progress_summary(done, items.len())).weak();
            let summary_width = 150.0;
            ui.add(
                egui::ProgressBar::new(done as f32 / items.len() as f32)
                    .desired_height(6.0)
                    .desired_width(ui.available_width() - summary_width),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(summary);
            });
        });
        ui.add_space(8.0);

        // The summary above counts the whole day; the search only narrows the list.
        let shown: Vec<&DayItem> = items
            .iter()
            .filter(|item| matches_search(cx.search, &[&item.habit.name, &item.habit.description]))
            .collect();
        if shown.is_empty() {
            ui.label(egui::RichText::new(no_match(cx.search)).weak());
            return;
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
            for item in shown {
                item_row(ui, cx, item, date);
            }
        });
    }

    /// Previous day, back to today, next day, as one segmented control.
    fn day_switcher(&mut self, ui: &mut egui::Ui) {
        let at_today = self.days_back == 0;
        segmented(ui, |ui| {
            // Added right to left.
            ui.add_enabled_ui(!at_today, |ui| {
                if segment(ui, false, icons::icon(Icon::ChevronRight))
                    .on_hover_text("Next day")
                    .clicked()
                {
                    self.days_back -= 1;
                }
                if segment(ui, false, "Today").clicked() {
                    self.days_back = 0;
                }
            });
            if segment(ui, false, icons::icon(Icon::ChevronLeft))
                .on_hover_text("Previous day")
                .clicked()
            {
                self.days_back += 1;
            }
        });
    }
}

fn item_row(ui: &mut egui::Ui, cx: &mut Cx<'_>, item: &DayItem, date: NaiveDate) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            if check_circle(ui, item.done, &item.habit.name).clicked() {
                let (id, done) = (item.habit.id, !item.done);
                cx.run(|store| store.set_done(id, date, done));
            }

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut name = egui::RichText::new(&item.habit.name).size(15.5);
                if item.done {
                    name = name.strikethrough().weak();
                }
                ui.label(name);

                let mut details = item.habit.schedule.to_string();
                if let Some((done, wanted)) = item.week_progress {
                    details.push_str(&format!(" · {done} of {wanted} this week"));
                }
                ui.label(egui::RichText::new(details).small().weak());
            });

            let streak = cx
                .stats(item.habit.id)
                .and_then(|stats| streak_text(&stats));
            if let Some(streak) = streak {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(egui::RichText::new(streak).small().weak());
                    let flame = ui.visuals().warn_fg_color;
                    ui.label(icons::sized(Icon::Flame, 14.0).color(flame));
                });
            }
        });
    });
}

/// "Today", "Yesterday", or the date written out.
fn day_title(date: NaiveDate, today: NaiveDate) -> String {
    match (today - date).num_days() {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        2..=6 => date.format("%A").to_string(),
        _ => date.format("%-d %B").to_string(),
    }
}

/// The date under the title, and the picked list if there is one:
/// "Friday 11 December · Morning".
fn day_subtitle(date: NaiveDate, list: Option<&HabitList>) -> String {
    let date = date.format("%A %-d %B");
    match list {
        Some(list) => format!("{date} · {}", list.name),
        None => date.to_string(),
    }
}

fn progress_summary(done: usize, total: usize) -> String {
    match (done, total) {
        (_, 0) => String::new(),
        (done, total) if done == total => format!("All {total} done. Nice work!"),
        (done, total) => format!("{done} of {total} done"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_name_recent_days() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        assert_eq!(day_title(today, today), "Today");
        assert_eq!(day_title(today - Days::new(1), today), "Yesterday");
        assert_eq!(day_title(today - Days::new(3), today), "Tuesday");
        assert_eq!(day_title(today - Days::new(10), today), "1 December");
    }

    #[test]
    fn subtitles_show_the_date_and_the_list() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        assert_eq!(day_subtitle(date, None), "Friday 11 December");
        let list = HabitList {
            id: grap_core::ListId(1),
            name: "Morning".into(),
            created_at: chrono::Utc::now(),
        };
        assert_eq!(
            day_subtitle(date, Some(&list)),
            "Friday 11 December · Morning"
        );
    }

    #[test]
    fn summary_counts_what_is_done() {
        assert_eq!(progress_summary(0, 0), "");
        assert_eq!(progress_summary(1, 3), "1 of 3 done");
        assert_eq!(progress_summary(3, 3), "All 3 done. Nice work!");
    }
}
