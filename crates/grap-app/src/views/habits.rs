//! The Habits screen: create, edit, archive and delete habits.

use chrono::NaiveTime;
use eframe::egui;
use grap_core::{Habit, HabitDraft, HabitId, HabitList};

use super::Cx;
use crate::icons::Icon;
use crate::widgets::{
    card, confirm_delete, date_picker, dialog_buttons, icon_button, matches_search, no_match,
    primary_button, schedule_editor, stats_summary, time_picker,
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
        let picked = cx.picked_list();
        ui.horizontal(|ui| {
            ui.heading("Habits");
            if let Some(list) = &picked {
                ui.label(egui::RichText::new(format!("· {}", list.name)).weak());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, Some(Icon::Plus), "New habit").clicked() {
                    // A habit created while a list is picked goes in that list.
                    let mut draft = HabitDraft::new("", cx.today);
                    draft.list = cx.list;
                    self.editor = Some(Editor::new(None, draft));
                }
            });
        });
        ui.add_space(8.0);

        let Some(lists) = cx.load(|store| store.lists()) else {
            return;
        };
        let Some(mut habits) = cx.load(|store| store.habits(true)) else {
            return;
        };
        habits.retain(|habit| {
            cx.in_list(habit) && matches_search(cx.search, &[&habit.name, &habit.description])
        });
        let (archived, active): (Vec<&Habit>, Vec<&Habit>) =
            habits.iter().partition(|habit| habit.archived);

        egui::ScrollArea::vertical().show(ui, |ui| {
            if active.is_empty() {
                let hint = if !cx.search.is_empty() {
                    no_match(cx.search)
                } else if picked.is_some() && archived.is_empty() {
                    "This list has no habits yet. Add one with \"New habit\".".to_owned()
                } else if archived.is_empty() {
                    "No habits yet. Add one with \"New habit\".".to_owned()
                } else {
                    "No active habits. Add one, or restore an archived one.".to_owned()
                };
                ui.label(egui::RichText::new(hint).weak());
            }
            for habit in &active {
                self.habit_row(ui, cx, habit, &lists);
            }

            if !archived.is_empty() {
                ui.add_space(12.0);
                egui::CollapsingHeader::new(format!("Archived ({})", archived.len()))
                    .id_salt("archived_habits")
                    .icon(crate::widgets::header_chevron)
                    .show(ui, |ui| {
                        for habit in &archived {
                            self.habit_row(ui, cx, habit, &lists);
                        }
                    });
            }
        });

        self.editor_modal(ui, cx, &lists);
        self.delete_modal(ui, cx);
    }

    fn habit_row(
        &mut self,
        ui: &mut egui::Ui,
        cx: &mut Cx<'_>,
        habit: &Habit,
        lists: &[HabitList],
    ) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(egui::RichText::new(&habit.name).size(15.5));
                    let mut details = habit.schedule.to_string();
                    if habit.start_date > cx.today {
                        details.push_str(&format!(", from {}", habit.start_date.format("%-d %b")));
                    }
                    if let Some(time) = habit.reminder {
                        details.push_str(&format!(" · reminder at {}", time.format("%H:%M")));
                    }
                    // With a list picked, every habit shown is in it.
                    if cx.list.is_none()
                        && let Some(name) = list_name(lists, habit)
                    {
                        details.push_str(&format!(" · in {name}"));
                    }
                    ui.label(egui::RichText::new(details).small().weak());
                    if let Some(stats) = cx.stats(habit.id) {
                        ui.label(egui::RichText::new(stats_summary(&stats)).small().weak());
                    }
                    if !habit.description.is_empty() {
                        ui.label(egui::RichText::new(&habit.description).small());
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if habit.archived {
                        if icon_button(ui, Icon::Trash2, "Delete").clicked() {
                            self.confirm_delete = Some(habit.clone());
                        }
                        if icon_button(ui, Icon::ArchiveRestore, "Restore").clicked() {
                            cx.run(|store| store.set_habit_archived(habit.id, false));
                        }
                    } else {
                        let archive = "Archive: hide it from Today and keep its history";
                        if icon_button(ui, Icon::Archive, archive).clicked() {
                            cx.run(|store| store.set_habit_archived(habit.id, true));
                        }
                        if icon_button(ui, Icon::Pencil, "Edit").clicked() {
                            self.editor = Some(Editor::new(Some(habit.id), habit.into()));
                        }
                    }
                });
            });
        });
    }

    fn editor_modal(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>, lists: &[HabitList]) {
        let Some(editor) = &mut self.editor else {
            return;
        };

        let modal = crate::widgets::modal(ui, "habit_editor").show(ui.ctx(), |ui| {
            ui.set_width(380.0);
            crate::widgets::dialog_title(
                ui,
                if editor.id.is_some() {
                    "Edit habit"
                } else {
                    "New habit"
                },
            );
            ui.add_space(8.0);

            crate::widgets::field_label(ui, "Name");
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
            crate::widgets::field_label(ui, "Notes");
            ui.add(
                egui::TextEdit::multiline(&mut editor.draft.description)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(6.0);
            crate::widgets::field_label(ui, "Schedule");
            schedule_editor(ui, &mut editor.draft.schedule);

            if !lists.is_empty() {
                ui.add_space(6.0);
                crate::widgets::field_label(ui, "List");
                let selected = editor
                    .draft
                    .list
                    .and_then(|id| lists.iter().find(|list| list.id == id))
                    .map_or("No list", |list| list.name.as_str());
                egui::ComboBox::from_id_salt("habit_list")
                    .icon(crate::widgets::combo_chevron)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut editor.draft.list, None, "No list");
                        for list in lists {
                            ui.selectable_value(&mut editor.draft.list, Some(list.id), &list.name);
                        }
                    });
            }

            ui.add_space(6.0);
            crate::widgets::field_label(ui, "Starts on");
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
            dialog_buttons(ui, |ui| {
                if primary_button(ui, None, "Save").clicked() || submitted {
                    EditorAction::Save
                } else if ui.button("Cancel").clicked() {
                    EditorAction::Cancel
                } else {
                    EditorAction::None
                }
            })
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

/// The name of the list a habit is in, if any.
fn list_name<'a>(lists: &'a [HabitList], habit: &Habit) -> Option<&'a str> {
    let id = habit.list?;
    lists
        .iter()
        .find(|list| list.id == id)
        .map(|list| list.name.as_str())
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, Utc};
    use grap_core::{ListId, Schedule};

    use super::*;

    #[test]
    fn list_name_finds_the_habits_list() {
        let lists = [HabitList {
            id: ListId(7),
            name: "Morning".into(),
            created_at: Utc::now(),
        }];
        let mut habit = Habit {
            id: HabitId(1),
            name: "Stretch".into(),
            description: String::new(),
            schedule: Schedule::Daily,
            start_date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            reminder: None,
            list: Some(ListId(7)),
            created_at: Utc::now(),
            archived: false,
        };
        assert_eq!(list_name(&lists, &habit), Some("Morning"));
        habit.list = Some(ListId(8));
        assert_eq!(list_name(&lists, &habit), None);
        habit.list = None;
        assert_eq!(list_name(&lists, &habit), None);
    }
}
