//! The Goals screen: set targets and log progress toward them.

use std::collections::HashMap;

use chrono::NaiveDate;
use eframe::egui;
use grap_core::{Goal, GoalDraft, GoalId};

use super::Cx;
use crate::icons::Icon;
use crate::widgets::{
    card, confirm_delete, date_picker, dialog_buttons, icon_button, labeled_button, matches_search,
    no_match, primary_button,
};

#[derive(Default)]
pub struct GoalsView {
    editor: Option<Editor>,
    confirm_delete: Option<Goal>,
    /// The amount typed next to each goal's "Log" button.
    amounts: HashMap<GoalId, f64>,
}

/// The goal being created (`id` is `None`) or edited.
struct Editor {
    id: Option<GoalId>,
    draft: GoalDraft,
    has_deadline: bool,
    error: Option<String>,
    focus_name: bool,
}

impl Editor {
    fn new(id: Option<GoalId>, draft: GoalDraft) -> Self {
        Self {
            id,
            has_deadline: draft.deadline.is_some(),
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

impl GoalsView {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        ui.horizontal(|ui| {
            ui.heading("Goals");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, Some(Icon::Plus), "New goal").clicked() {
                    self.editor = Some(Editor::new(None, GoalDraft::new("", 10.0)));
                }
            });
        });
        ui.add_space(8.0);

        let Some(mut goals) = cx.load(|store| store.goals(true)) else {
            return;
        };
        goals.retain(|goal| matches_search(cx.search, &[&goal.name, &goal.unit]));
        let (archived, active): (Vec<&Goal>, Vec<&Goal>) =
            goals.iter().partition(|goal| goal.archived);

        egui::ScrollArea::vertical().show(ui, |ui| {
            if active.is_empty() {
                let hint = if !cx.search.is_empty() {
                    no_match(cx.search)
                } else if archived.is_empty() {
                    "No goals yet. Add one with \"New goal\".".to_owned()
                } else {
                    "No active goals. Add one, or restore an archived one.".to_owned()
                };
                ui.label(egui::RichText::new(hint).weak());
            }
            for goal in &active {
                self.goal_row(ui, cx, goal);
            }

            if !archived.is_empty() {
                ui.add_space(12.0);
                egui::CollapsingHeader::new(format!("Archived ({})", archived.len()))
                    .id_salt("archived_goals")
                    .icon(crate::widgets::header_chevron)
                    .show(ui, |ui| {
                        for goal in &archived {
                            self.goal_row(ui, cx, goal);
                        }
                    });
            }
        });

        self.editor_modal(ui, cx);
        self.delete_modal(ui, cx);
    }

    fn goal_row(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>, goal: &Goal) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&goal.name).size(15.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if goal.archived {
                        if icon_button(ui, Icon::Trash2, "Delete").clicked() {
                            self.confirm_delete = Some(goal.clone());
                        }
                        if icon_button(ui, Icon::ArchiveRestore, "Restore").clicked() {
                            cx.run(|store| store.set_goal_archived(goal.id, false));
                        }
                    } else {
                        if icon_button(ui, Icon::Archive, "Archive").clicked() {
                            cx.run(|store| store.set_goal_archived(goal.id, true));
                        }
                        if icon_button(ui, Icon::Pencil, "Edit").clicked() {
                            self.editor = Some(Editor::new(Some(goal.id), goal.into()));
                        }
                    }
                });
            });

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(amount_text(goal)).weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("{:.0}%", goal.fraction() * 100.0));
                });
            });
            ui.add(egui::ProgressBar::new(goal.fraction() as f32).desired_height(8.0));
            ui.label(
                egui::RichText::new(deadline_text(goal, cx.today))
                    .small()
                    .weak(),
            );
            ui.add_space(2.0);

            if !goal.archived {
                ui.horizontal(|ui| {
                    let amount = self.amounts.entry(goal.id).or_insert(1.0);
                    ui.add(
                        egui::DragValue::new(amount)
                            .speed(0.1)
                            .suffix(unit_suffix(goal)),
                    );
                    if labeled_button(ui, Icon::Plus, "Log")
                        .on_hover_text("Add this amount to today's progress")
                        .clicked()
                    {
                        let (id, today, amount) = (goal.id, cx.today, *amount);
                        cx.run(|store| store.log_progress(id, today, amount).map(drop));
                    }
                });
            }

            egui::CollapsingHeader::new("History")
                .id_salt(("goal_history", goal.id.0))
                .icon(crate::widgets::header_chevron)
                .show(ui, |ui| self.history(ui, cx, goal));
        });
    }

    fn history(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>, goal: &Goal) {
        let Some(entries) = cx.load(|store| store.goal_entries(goal.id)) else {
            return;
        };
        if entries.is_empty() {
            ui.label(egui::RichText::new("Nothing logged yet.").weak());
            return;
        }
        for entry in entries {
            ui.horizontal(|ui| {
                ui.label(entry.date.format("%a %-d %b %Y").to_string());
                let sign = if entry.amount > 0.0 { "+" } else { "" };
                ui.label(format!(
                    "{sign}{}{}",
                    format_amount(entry.amount),
                    unit_suffix(goal)
                ));
                if icon_button(ui, Icon::X, "Remove this entry").clicked() {
                    cx.run(|store| store.delete_entry(entry.id));
                }
            });
        }
    }

    fn editor_modal(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        let Some(editor) = &mut self.editor else {
            return;
        };

        let modal = crate::widgets::modal(ui, "goal_editor").show(ui.ctx(), |ui| {
            ui.set_width(crate::widgets::dialog_width(ui));
            crate::widgets::dialog_title(
                ui,
                if editor.id.is_some() {
                    "Edit goal"
                } else {
                    "New goal"
                },
            );
            ui.add_space(8.0);

            crate::widgets::field_label(ui, "Name");
            let name = ui.add(
                egui::TextEdit::singleline(&mut editor.draft.name)
                    .hint_text("Read 12 books")
                    .desired_width(f32::INFINITY),
            );
            if editor.focus_name {
                name.request_focus();
                editor.focus_name = false;
            }
            let submitted = name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    crate::widgets::field_label(ui, "Target");
                    ui.add(
                        egui::DragValue::new(&mut editor.draft.target)
                            .speed(0.5)
                            .range(0.01..=1_000_000_000.0),
                    );
                });
                ui.vertical(|ui| {
                    crate::widgets::field_label(ui, "Unit");
                    ui.add(
                        egui::TextEdit::singleline(&mut editor.draft.unit)
                            .hint_text("books")
                            .desired_width(140.0),
                    );
                });
            });

            ui.add_space(6.0);
            ui.checkbox(&mut editor.has_deadline, "Has a deadline");
            if editor.has_deadline {
                let today = cx.today;
                let deadline = editor.draft.deadline.get_or_insert(today);
                date_picker(ui, "goal_deadline", deadline);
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
                let mut draft = editor.draft.clone();
                if !editor.has_deadline {
                    draft.deadline = None;
                }
                let saved = match editor.id {
                    Some(id) => cx.store.update_goal(id, &draft),
                    None => cx.store.add_goal(&draft),
                };
                match saved {
                    Ok(_) => self.editor = None,
                    Err(grap_core::Error::Invalid(message)) => {
                        editor.error = Some(message.to_owned());
                    }
                    Err(error) => editor.error = Some(format!("Could not save: {error}")),
                }
            }
        }
    }

    fn delete_modal(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        let Some(goal) = &self.confirm_delete else {
            return;
        };
        let title = format!("Delete \"{}\"?", goal.name);
        let message = "Its logged progress is deleted too. This can't be undone.";
        if let Some(delete) = confirm_delete(ui, "delete_goal", &title, message) {
            if delete {
                let id = goal.id;
                cx.run(|store| store.delete_goal(id));
            }
            self.confirm_delete = None;
        }
    }
}

/// A number without needless decimals: "12", "2.5", "0.33".
fn format_amount(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// " books" for a goal counted in books, nothing without a unit.
fn unit_suffix(goal: &Goal) -> String {
    if goal.unit.is_empty() {
        String::new()
    } else {
        format!(" {}", goal.unit)
    }
}

/// "7 of 12 books".
fn amount_text(goal: &Goal) -> String {
    format!(
        "{} of {}{}",
        format_amount(goal.progress),
        format_amount(goal.target),
        unit_suffix(goal),
    )
}

/// Where the goal stands against its deadline, in a few words.
fn deadline_text(goal: &Goal, today: NaiveDate) -> String {
    if goal.is_reached() {
        return "Reached. Well done!".to_owned();
    }
    let remaining = format!(
        "{}{} to go",
        format_amount(goal.remaining()),
        unit_suffix(goal)
    );
    let (Some(deadline), Some(days)) = (goal.deadline, goal.days_left(today)) else {
        return remaining;
    };
    let due = deadline.format("%-d %b %Y");
    match (days, goal.needed_per_day(today)) {
        (..=0, _) => format!("{remaining} · deadline was {due}"),
        (1, _) => format!("{remaining} · due today"),
        (days, Some(pace)) => format!(
            "{remaining} · due {due}, {days} days left · about {}{} a day",
            format_amount(pace),
            unit_suffix(goal)
        ),
        (days, None) => format!("{remaining} · due {due}, {days} days left"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    fn goal(progress: f64, deadline: Option<NaiveDate>) -> Goal {
        Goal {
            id: GoalId(1),
            name: "Read".into(),
            unit: "books".into(),
            target: 12.0,
            deadline,
            created_at: chrono::Utc::now(),
            archived: false,
            progress,
        }
    }

    #[test]
    fn amounts_drop_needless_decimals() {
        assert_eq!(format_amount(12.0), "12");
        assert_eq!(format_amount(2.5), "2.5");
        assert_eq!(format_amount(1.0 / 3.0), "0.33");
        assert_eq!(format_amount(-2.0), "-2");
    }

    #[test]
    fn progress_reads_as_a_fraction() {
        assert_eq!(amount_text(&goal(7.0, None)), "7 of 12 books");
    }

    #[test]
    fn deadline_text_covers_each_case() {
        assert_eq!(
            deadline_text(&goal(12.0, Some(d(1))), d(11)),
            "Reached. Well done!"
        );
        assert_eq!(deadline_text(&goal(7.0, None), d(11)), "5 books to go");
        assert_eq!(
            deadline_text(&goal(7.0, Some(d(15))), d(11)),
            "5 books to go · due 15 Dec 2026, 5 days left · about 1 books a day"
        );
        assert_eq!(
            deadline_text(&goal(7.0, Some(d(11))), d(11)),
            "5 books to go · due today"
        );
        assert_eq!(
            deadline_text(&goal(7.0, Some(d(10))), d(11)),
            "5 books to go · deadline was 10 Dec 2026"
        );
    }
}
