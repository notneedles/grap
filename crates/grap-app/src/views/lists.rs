//! The sidebar's lists: pick one to see only its habits, or create, rename
//! and delete lists.

use std::collections::HashMap;

use eframe::egui;
use grap_core::{HabitList, ListId, Store};

use crate::icons::{self, Icon};
use crate::widgets::{confirm_delete, dialog_buttons, primary_button, sidebar_item};

#[derive(Default)]
pub struct ListsSidebar {
    editor: Option<Editor>,
    confirm_delete: Option<HabitList>,
}

/// The list being created (`id` is `None`) or renamed.
struct Editor {
    id: Option<ListId>,
    name: String,
    error: Option<String>,
    focus_name: bool,
}

impl Editor {
    fn new(id: Option<ListId>, name: String) -> Self {
        Self {
            id,
            name,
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

impl ListsSidebar {
    /// Draws the lists. `selected` is the list being shown, `None` for all
    /// habits. Returns true when the user picked a list (or all habits).
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        store: &Store,
        selected: &mut Option<ListId>,
        notice: &mut Option<String>,
    ) -> bool {
        let loaded = store.lists().and_then(|lists| {
            let habits = store.habits(false)?;
            Ok((lists, habits))
        });
        let (lists, habits) = match loaded {
            Ok(loaded) => loaded,
            Err(error) => {
                *notice = Some(format!("Could not load your lists: {error}"));
                return false;
            }
        };
        // A list deleted here or replaced by an import is no longer shown.
        if selected.is_some_and(|id| !lists.iter().any(|list| list.id == id)) {
            *selected = None;
        }
        let mut counts: HashMap<ListId, usize> = HashMap::new();
        for list in habits.iter().filter_map(|habit| habit.list) {
            *counts.entry(list).or_default() += 1;
        }

        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(egui::RichText::new("LISTS").small().weak());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let add = egui::Button::new(icons::sized(Icon::Plus, 14.0).weak())
                    .frame_when_inactive(false);
                if ui.add(add).on_hover_text("New list").clicked() {
                    self.editor = Some(Editor::new(None, String::new()));
                }
            });
        });

        let mut picked = false;
        let all = list_button(
            ui,
            selected.is_none(),
            Icon::Layers,
            "All habits",
            habits.len(),
        );
        if all.clicked() {
            *selected = None;
            picked = true;
        }
        for list in &lists {
            let count = counts.get(&list.id).copied().unwrap_or(0);
            let picked_now = *selected == Some(list.id);
            let button = list_button(ui, picked_now, Icon::Folder, &list.name, count)
                .on_hover_text("Right-click to rename or delete");
            if button.clicked() {
                *selected = Some(list.id);
                picked = true;
            }
            button.context_menu(|ui| {
                if ui.button((icons::icon(Icon::Pencil), "Rename…")).clicked() {
                    self.editor = Some(Editor::new(Some(list.id), list.name.clone()));
                }
                if ui.button((icons::icon(Icon::Trash2), "Delete…")).clicked() {
                    self.confirm_delete = Some(list.clone());
                }
            });
        }
        if lists.is_empty() {
            ui.label(
                egui::RichText::new("Group habits, such as \"Morning\" or \"Health\".")
                    .small()
                    .weak(),
            );
        }

        if let Some(id) = self.editor_modal(ui, store) {
            // A new list is shown right away, ready for its first habit.
            *selected = Some(id);
            picked = true;
        }
        self.delete_modal(ui, store, selected, notice);
        picked
    }

    /// Returns the id of a list that was just created.
    fn editor_modal(&mut self, ui: &mut egui::Ui, store: &Store) -> Option<ListId> {
        let editor = self.editor.as_mut()?;

        let modal = crate::widgets::modal(ui, "list_editor").show(ui.ctx(), |ui| {
            ui.set_width(300.0);
            crate::widgets::dialog_title(
                ui,
                if editor.id.is_some() {
                    "Rename list"
                } else {
                    "New list"
                },
            );
            ui.add_space(8.0);
            let name = ui.add(
                egui::TextEdit::singleline(&mut editor.name)
                    .hint_text("Morning")
                    .desired_width(f32::INFINITY),
            );
            if editor.focus_name {
                name.request_focus();
                editor.focus_name = false;
            }
            let submitted = name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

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
            EditorAction::None => None,
            EditorAction::Cancel => {
                self.editor = None;
                None
            }
            EditorAction::Save => {
                let saved = match editor.id {
                    Some(id) => store.rename_list(id, &editor.name),
                    None => store.add_list(&editor.name),
                };
                match saved {
                    Ok(list) => {
                        let created = editor.id.is_none().then_some(list.id);
                        self.editor = None;
                        created
                    }
                    Err(grap_core::Error::Invalid(message)) => {
                        editor.error = Some(message.to_owned());
                        None
                    }
                    Err(error) => {
                        editor.error = Some(format!("Could not save: {error}"));
                        None
                    }
                }
            }
        }
    }

    fn delete_modal(
        &mut self,
        ui: &mut egui::Ui,
        store: &Store,
        selected: &mut Option<ListId>,
        notice: &mut Option<String>,
    ) {
        let Some(list) = &self.confirm_delete else {
            return;
        };
        let title = format!("Delete the list \"{}\"?", list.name);
        let message = "Its habits are kept, with their history. They just leave the list.";
        if let Some(delete) = confirm_delete(ui, "delete_list", &title, message) {
            if delete {
                match store.delete_list(list.id) {
                    Ok(()) if *selected == Some(list.id) => *selected = None,
                    Ok(()) => {}
                    Err(error) => *notice = Some(format!("Could not save the change: {error}")),
                }
            }
            self.confirm_delete = None;
        }
    }
}

/// A full-width button with an icon, the list's name and its number of habits.
fn list_button(
    ui: &mut egui::Ui,
    selected: bool,
    icon: Icon,
    name: &str,
    count: usize,
) -> egui::Response {
    sidebar_item(ui, selected, icon, name, Some(count))
}
