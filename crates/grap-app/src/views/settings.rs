//! The Settings screen.

use chrono::NaiveDate;
use eframe::egui;
use grap_core::schedule::{WEEK, full_name};
use grap_core::{Store, Theme};

use super::Cx;
use crate::icons::{self, Icon};
use crate::widgets::{card, dialog_buttons, labeled_button, section_title, segment, segmented};

#[derive(Default)]
pub struct SettingsView {
    /// A backup the user picked, waiting for them to confirm the import.
    pending_import: Option<Store>,
}

impl SettingsView {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        ui.heading("Settings");
        ui.add_space(8.0);

        let before = cx.settings.clone();

        section_title(ui, "Appearance");
        card(ui, |ui| {
            setting_row(ui, "Theme", "", |ui| {
                segmented(ui, |ui| {
                    // Added right to left.
                    for theme in Theme::ALL.into_iter().rev() {
                        let selected = cx.settings.theme == theme;
                        let label = (icons::sized(theme_icon(theme), 14.0), theme.label());
                        if segment(ui, selected, label).clicked() {
                            cx.settings.theme = theme;
                        }
                    }
                });
            });
        });

        ui.add_space(8.0);
        section_title(ui, "Calendar");
        card(ui, |ui| {
            let caption = "Used for \"times a week\" habits and the history calendar.";
            setting_row(ui, "First day of the week", caption, |ui| {
                egui::ComboBox::from_id_salt("first_day_of_week")
                    .icon(crate::widgets::combo_chevron)
                    .selected_text(full_name(cx.settings.first_day_of_week))
                    .show_ui(ui, |ui| {
                        for day in WEEK {
                            ui.selectable_value(
                                &mut cx.settings.first_day_of_week,
                                day,
                                full_name(day),
                            );
                        }
                    });
            });
        });

        if *cx.settings != before {
            if cx.settings.theme != before.theme {
                ui.ctx().set_theme(egui_theme(cx.settings.theme));
            }
            let settings = cx.settings.clone();
            cx.run(|store| store.save_settings(&settings));
        }

        ui.add_space(8.0);
        self.backup_section(ui, cx);
        self.import_modal(ui, cx);
    }

    fn backup_section(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        section_title(ui, "Backup");
        card(ui, |ui| {
            let caption = "Save all your habits, goals and settings to a file.";
            setting_row(ui, "Export a backup", caption, |ui| {
                if labeled_button(ui, Icon::FileUp, "Export…").clicked() {
                    export(cx);
                }
            });
            ui.separator();
            let caption = "Replace everything with the contents of a backup file.";
            setting_row(ui, "Import a backup", caption, |ui| {
                if labeled_button(ui, Icon::FileDown, "Import…").clicked() {
                    self.pending_import = pick_backup(cx);
                }
            });
        });
    }

    fn import_modal(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        let Some(backup) = &self.pending_import else {
            return;
        };

        let modal = crate::widgets::modal(ui, "confirm_import").show(ui.ctx(), |ui| {
            ui.set_width(380.0);
            crate::widgets::dialog_title(ui, "Replace all your data?");
            ui.add_space(6.0);
            if let Some(description) = cx.load(|_| backup_description(backup)) {
                ui.label(description);
            }
            ui.label(
                "Your current habits, goals, history and settings will be replaced. \
                 This can't be undone, so export a backup first if you might want them back.",
            );
            ui.add_space(12.0);
            dialog_buttons(ui, |ui| {
                let replace = egui::Button::new(
                    egui::RichText::new("Replace my data").color(egui::Color32::WHITE),
                )
                .fill(ui.visuals().error_fg_color);
                if ui.add(replace).clicked() {
                    Some(true)
                } else if ui.button("Cancel").clicked() {
                    Some(false)
                } else {
                    None
                }
            })
        });

        let decision = if modal.should_close() {
            Some(false)
        } else {
            modal.inner
        };
        let Some(replace) = decision else {
            return;
        };
        if replace {
            match cx.store.replace_with(backup) {
                Ok(()) => {
                    // The backup brought its own settings: show and apply them.
                    if let Some(settings) = cx.load(|store| store.settings()) {
                        ui.ctx().set_theme(egui_theme(settings.theme));
                        *cx.settings = settings;
                    }
                    *cx.notice = Some("Backup imported.".to_owned());
                }
                Err(error) => *cx.notice = Some(format!("Nothing was imported: {error}")),
            }
        }
        self.pending_import = None;
    }
}

/// One line of a settings card: what it is on the left, with an optional
/// caption under it, and its control on the right.
fn setting_row(
    ui: &mut egui::Ui,
    title: &str,
    caption: &str,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        // Tall enough for any control, so the text centers against it.
        ui.set_min_height(36.0);
        if caption.is_empty() {
            ui.label(title);
        } else {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(title);
                ui.label(egui::RichText::new(caption).small().weak());
            });
        }
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            add_control,
        );
    });
}

fn theme_icon(theme: Theme) -> Icon {
    match theme {
        Theme::System => Icon::Monitor,
        Theme::Light => Icon::Sun,
        Theme::Dark => Icon::Moon,
    }
}

/// Asks where to save, then writes the backup there.
fn export(cx: &mut Cx<'_>) {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Export a backup")
        .set_file_name(default_file_name(cx.today))
        .add_filter("G.R.A.P. backup", &[BACKUP_EXTENSION])
        .save_file()
    else {
        return; // cancelled
    };
    let saved = cx
        .store
        .to_bytes()
        .map_err(|error| error.to_string())
        .and_then(|bytes| std::fs::write(&path, bytes).map_err(|error| error.to_string()));
    *cx.notice = Some(match saved {
        Ok(()) => format!("Backup saved to {}", path.display()),
        Err(error) => format!("Could not save the backup: {error}"),
    });
}

/// Asks for a backup file and opens it. Problems are reported and give `None`.
fn pick_backup(cx: &mut Cx<'_>) -> Option<Store> {
    let path = rfd::FileDialog::new()
        .set_title("Import a backup")
        .add_filter("G.R.A.P. backup", &[BACKUP_EXTENSION])
        .pick_file()?;
    let opened = std::fs::read(&path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))
        .and_then(|bytes| Store::from_bytes(&bytes).map_err(|error| error.to_string()));
    match opened {
        Ok(backup) => Some(backup),
        Err(message) => {
            *cx.notice = Some(message);
            None
        }
    }
}

/// A backup is a copy of the database, so it has the database's extension.
const BACKUP_EXTENSION: &str = "sqlite3";

/// "grap-backup-2026-12-11.sqlite3".
fn default_file_name(today: NaiveDate) -> String {
    format!(
        "grap-backup-{}.{BACKUP_EXTENSION}",
        today.format("%Y-%m-%d")
    )
}

/// What the picked backup holds, so the user knows what they're importing.
fn backup_description(backup: &Store) -> grap_core::Result<String> {
    let lists = backup.lists()?.len();
    let mut parts = vec![
        count(backup.habits(true)?.len(), "habit"),
        count(backup.goals(true)?.len(), "goal"),
    ];
    if lists > 0 {
        parts.insert(0, count(lists, "list"));
    }
    Ok(format!("This backup has {}.", and_list(&parts)))
}

/// "a", "a and b", "a, b and c".
fn and_list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "1 habit", "3 habits", "2 progress entries".
fn count(n: usize, singular: &str) -> String {
    if n == 1 {
        format!("1 {singular}")
    } else if let Some(stem) = singular.strip_suffix('y') {
        format!("{n} {stem}ies")
    } else {
        format!("{n} {singular}s")
    }
}

/// egui's name for a theme.
pub fn egui_theme(theme: Theme) -> egui::ThemePreference {
    match theme {
        Theme::System => egui::ThemePreference::System,
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_naturally() {
        assert_eq!(count(1, "habit"), "1 habit");
        assert_eq!(count(0, "goal"), "0 goals");
        assert_eq!(count(3, "progress entry"), "3 progress entries");
        assert_eq!(count(2, "check-in"), "2 check-ins");
    }

    #[test]
    fn file_name_carries_the_date() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
        assert_eq!(default_file_name(today), "grap-backup-2026-12-11.sqlite3");
    }

    #[test]
    fn and_list_joins_naturally() {
        let parts = ["a", "b", "c"].map(String::from);
        assert_eq!(and_list(&parts[..0]), "");
        assert_eq!(and_list(&parts[..1]), "a");
        assert_eq!(and_list(&parts[..2]), "a and b");
        assert_eq!(and_list(&parts), "a, b and c");
    }

    #[test]
    fn description_summarizes_the_file() {
        let backup = Store::open_in_memory().unwrap();
        let start = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        backup
            .add_habit(&grap_core::HabitDraft::new("Read", start))
            .unwrap();
        assert_eq!(
            backup_description(&backup).unwrap(),
            "This backup has 1 habit and 0 goals."
        );
        backup.add_list("Morning").unwrap();
        assert_eq!(
            backup_description(&backup).unwrap(),
            "This backup has 1 list, 1 habit and 0 goals."
        );
    }
}
