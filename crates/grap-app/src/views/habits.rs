//! The Habits screen: create, edit, archive and delete habits.

use chrono::NaiveTime;
use eframe::egui;
use grap_core::{Habit, HabitDraft, HabitId};

use super::Cx;
use crate::widgets::{
    card, confirm_delete, date_picker, matches_search, no_match, schedule_editor, stats_summary,
    time_picker,
};

/// The time a new reminder starts at.
const DEFAULT_REMINDER: NaiveTime = NaiveTime::from_hms_opt(20, 0, 0).expect("a valid time");

#[derive(Default)]
pub struct HabitsView {
    editor: Option<Editor>,
    confirm_delete: Option<Habit>,
}

/// The habit being created (`id` is `None`) or edited.
struct Editor {
    id: Option<HabitId>,
    draft: HabitDraft,
    error: Option<String>,
    focus_name: bool,
}

impl Editor {
    fn new(id: Option<HabitId>, draft: HabitDraft) -> Self {
        Self {
            id,
            draft,
            error: None,
            focus_name: true,
        }
    }
}

enum EditorAction {
    None,
    Save,
    Cancel,
}

impl HabitsView {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        ui.horizontal(|ui| {
            ui.heading("Habits");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("➕ New habit").clicked() {
                    self.editor = Some(Editor::new(None, HabitDraft::new("", cx.today)));
                }
            });
        });
        ui.add_space(8.0);

        let Some(mut habits) = cx.load(|store| store.habits(true)) else {
            return;
        };
        habits.retain(|habit| matches_search(cx.search, &[&habit.name, &habit.description]));
        let (archived, active): (Vec<&Habit>, Vec<&Habit>) =
            habits.iter().partition(|habit| habit.archived);

        egui::ScrollArea::vertical().show(ui, |ui| {
            if active.is_empty() {
                let hint = if !cx.search.is_empty() {
                    no_match(cx.search)
                } else if archived.is_empty() {
                    "No habits yet. Add one with \"New habit\".".to_owned()
                } else {
                    "No active habits. Add one, or restore an archived one.".to_owned()
                };
                ui.label(egui::RichText::new(hint).weak());
            }
            for habit in &active {
                self.habit_row(ui, cx, habit);
            }

            if !archived.is_empty() {
                ui.add_space(12.0);
                egui::CollapsingHeader::new(format!("Archived ({})", archived.len()))
                    .id_salt("archived_habits")
                    .show(ui, |ui| {
                        for habit in &archived {
                            self.habit_row(ui, cx, habit);
                        }
                    });
            }
        });

        self.editor_modal(ui, cx);
        self.delete_modal(ui, cx);
    }

    fn habit_row(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>, habit: &Habit) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(&habit.name).strong());
                    let mut details = habit.schedule.to_string();
                    if habit.start_date > cx.today {
                        details.push_str(&format!(", from {}", habit.start_date.format("%-d %b")));
                    }
                    if let Some(time) = habit.reminder {
                        details.push_str(&format!(" · reminder at {}", time.format("%H:%M")));
                    }
                    ui.label(egui::RichText::new(details).weak());
                    let (today, first_day) = (cx.today, cx.settings.first_day_of_week);
                    if let Some(stats) = cx.load(|store| store.habit_stats(habit, today, first_day))
                    {
                        ui.label(egui::RichText::new(stats_summary(&stats)).small().weak());
                    }
                    if !habit.description.is_empty() {
                        ui.label(egui::RichText::new(&habit.description).small());
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if habit.archived {
                        if ui.button("Delete").clicked() {
                            self.confirm_delete = Some(habit.clone());
                        }
                        if ui.button("Restore").clicked() {
                            cx.run(|store| store.set_habit_archived(habit.id, false));
                        }
                    } else {
                        if ui
                            .button("Archive")
                            .on_hover_text("Hide it from Today and keep its history")
                            .clicked()
                        {
                            cx.run(|store| store.set_habit_archived(habit.id, true));
                        }
                        if ui.button("Edit").clicked() {
                            self.editor = Some(Editor::new(Some(habit.id), habit.into()));
                        }
                    }
                });
            });
        });
        ui.add_space(6.0);
    }

    fn editor_modal(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        let Some(editor) = &mut self.editor else {
            return;
        };

        let modal = egui::Modal::new(egui::Id::unique("habit_editor")).show(ui.ctx(), |ui| {
            ui.set_width(380.0);
            ui.heading(if editor.id.is_some() {
                "Edit habit"
            } else {
                "New habit"
            });
            ui.add_space(8.0);

            ui.label("Name");
            let name = ui.add(
                egui::TextEdit::singleline(&mut editor.draft.name)
                    .hint_text("Read 20 pages")
                    .desired_width(f32::INFINITY),
            );
            if editor.focus_name {
                name.request_focus();
                editor.focus_name = false;
            }
            let submitted = name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            ui.add_space(6.0);
            ui.label("Notes");
            ui.add(
                egui::TextEdit::multiline(&mut editor.draft.description)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(6.0);
            ui.label("Schedule");
            schedule_editor(ui, &mut editor.draft.schedule);

            ui.add_space(6.0);
            ui.label("Starts on");
            date_picker(ui, "habit_start", &mut editor.draft.start_date);

            ui.add_space(6.0);
            let mut remind = editor.draft.reminder.is_some();
            if ui
                .checkbox(&mut remind, "Remind me")
                .on_hover_text("A desktop notification on days it's due, while G.R.A.P. is open")
                .changed()
            {
                editor.draft.reminder = remind.then_some(DEFAULT_REMINDER);
            }
            if let Some(time) = &mut editor.draft.reminder {
                ui.horizontal(|ui| {
                    ui.label("at");
                    time_picker(ui, time);
                });
            }

            if let Some(error) = &editor.error {
                ui.add_space(6.0);
                ui.colored_label(ui.visuals().error_fg_color, error);
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() || submitted {
                    EditorAction::Save
                } else if ui.button("Cancel").clicked() {
                    EditorAction::Cancel
                } else {
                    EditorAction::None
                }
            })
            .inner
        });

        let action = if modal.should_close() {
            EditorAction::Cancel
        } else {
            modal.inner
        };
        match action {
            EditorAction::None => {}
            EditorAction::Cancel => self.editor = None,
            EditorAction::Save => {
                let saved = match editor.id {
                    Some(id) => cx.store.update_habit(id, &editor.draft),
                    None => cx.store.add_habit(&editor.draft),
                };
                match saved {
                    Ok(_) => self.editor = None,
                    Err(grap_core::Error::Invalid(message)) => {
                        editor.error = Some(message.to_owned());
                    }
                    Err(error) => {
                        editor.error = Some(format!("Could not save: {error}"));
                    }
                }
            }
        }
    }

    fn delete_modal(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        let Some(habit) = &self.confirm_delete else {
            return;
        };
        let title = format!("Delete \"{}\"?", habit.name);
        let message = "Its whole history is deleted too. This can't be undone.";
        if let Some(delete) = confirm_delete(ui, "delete_habit", &title, message) {
            if delete {
                let id = habit.id;
                cx.run(|store| store.delete_habit(id));
            }
            self.confirm_delete = None;
        }
    }
}
