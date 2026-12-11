//! The Today screen: check off the habits due on a day.

use chrono::{Days, NaiveDate};
use eframe::egui;
use grap_core::DayItem;

use super::Cx;
use crate::widgets::{card, matches_search, no_match, streak_text};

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
            ui.heading(day_title(date, cx.today));
            if let Some(list) = &list {
                ui.label(egui::RichText::new(format!("· {}", list.name)).weak());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let at_today = self.days_back == 0;
                if ui
                    .add_enabled(!at_today, egui::Button::new("▶"))
                    .on_hover_text("Next day")
                    .clicked()
                {
                    self.days_back -= 1;
                }
                if ui.button("◀").on_hover_text("Previous day").clicked() {
                    self.days_back += 1;
                }
                if !at_today && ui.button("Today").clicked() {
                    self.days_back = 0;
                }
            });
        });

        let first_day = cx.settings.first_day_of_week;
        let Some(mut items) = cx.load(|store| store.day(date, first_day)) else {
            return;
        };
        items.retain(|item| cx.in_list(&item.habit));

        let done = items.iter().filter(|item| item.done).count();
        ui.label(egui::RichText::new(progress_summary(done, items.len())).weak());
        if !items.is_empty() {
            // A slim bar that fills up as the day's habits get done.
            ui.add(
                egui::ProgressBar::new(done as f32 / items.len() as f32)
                    .desired_height(6.0)
                    .desired_width(ui.available_width().min(360.0)),
            );
        }
        ui.add_space(8.0);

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
                ui.add_space(6.0);
            }
        });
    }
}

fn item_row(ui: &mut egui::Ui, cx: &mut Cx<'_>, item: &DayItem, date: NaiveDate) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let mut done = item.done;
            if ui.checkbox(&mut done, "").changed() {
                let id = item.habit.id;
                cx.run(|store| store.set_done(id, date, done));
            }

            ui.vertical(|ui| {
                let mut name = egui::RichText::new(&item.habit.name).strong();
                if item.done {
                    name = name.strikethrough().weak();
                }
                ui.label(name);

                let mut details = item.habit.schedule.to_string();
                if let Some((done, wanted)) = item.week_progress {
                    details.push_str(&format!(" · {done} of {wanted} this week"));
                }
                let streak = cx
                    .stats(item.habit.id)
                    .and_then(|stats| streak_text(&stats));
                if let Some(streak) = streak {
                    details.push_str(&format!(" · {streak}"));
                }
                ui.label(egui::RichText::new(details).weak());
            });
        });
    });
}

/// "Today", "Yesterday", or the date written out.
fn day_title(date: NaiveDate, today: NaiveDate) -> String {
    match (today - date).num_days() {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        _ => date.format("%A %-d %B").to_string(),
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
        assert_eq!(day_title(today - Days::new(3), today), "Tuesday 8 December");
    }

    #[test]
    fn summary_counts_what_is_done() {
        assert_eq!(progress_summary(0, 0), "");
        assert_eq!(progress_summary(1, 3), "1 of 3 done");
        assert_eq!(progress_summary(3, 3), "All 3 done. Nice work!");
    }
}
