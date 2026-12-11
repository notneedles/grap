//! The Backup section of the Settings screen: save a copy of the database
//! to a file, or replace everything with such a copy.

use std::cell::RefCell;
use std::rc::Rc;

use chrono::NaiveDate;
use eframe::egui;
use grap_core::Store;

use super::Cx;
use super::settings::{egui_theme, setting_row};
use crate::icons::Icon;
use crate::widgets::{card, dialog_buttons, labeled_button, section_title};

/// Where a picked file's bytes land. In a browser they arrive a while after
/// the click, so the screen looks here on every frame.
type Inbox = Rc<RefCell<Option<Result<Vec<u8>, String>>>>;

#[derive(Default)]
pub struct BackupSection {
    picked: Inbox,
    /// A backup the user picked, waiting for them to confirm the import.
    pending_import: Option<Store>,
}

impl BackupSection {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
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
                    files::pick(Rc::clone(&self.picked), ui.ctx().clone());
                }
            });
        });
        if let Some(picked) = self.picked.take() {
            let opened = picked
                .and_then(|bytes| Store::from_bytes(&bytes).map_err(|error| error.to_string()));
            match opened {
                Ok(backup) => self.pending_import = Some(backup),
                Err(message) => *cx.notice = Some(message),
            }
        }
        self.import_modal(ui, cx);
    }

    fn import_modal(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        let Some(backup) = &self.pending_import else {
            return;
        };

        let modal = crate::widgets::modal(ui, "confirm_import").show(ui.ctx(), |ui| {
            ui.set_width(crate::widgets::dialog_width(ui));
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

/// Saves a copy of the database to a file the user chooses.
fn export(cx: &mut Cx<'_>) {
    match cx.store.to_bytes() {
        Ok(bytes) => {
            if let Some(message) = files::save(default_file_name(cx.today), bytes) {
                *cx.notice = Some(message);
            }
        }
        Err(error) => *cx.notice = Some(format!("Could not save the backup: {error}")),
    }
}

/// The file dialogs. On a computer they block until the user answers.
#[cfg(not(target_arch = "wasm32"))]
mod files {
    use super::{BACKUP_EXTENSION, Inbox};

    /// Asks where to save and writes `bytes` there. Returns what to tell
    /// the user, or `None` if they cancelled.
    pub fn save(file_name: String, bytes: Vec<u8>) -> Option<String> {
        let path = rfd::FileDialog::new()
            .set_title("Export a backup")
            .set_file_name(file_name)
            .add_filter("G.R.A.P. backup", &[BACKUP_EXTENSION])
            .save_file()?;
        Some(match std::fs::write(&path, bytes) {
            Ok(()) => format!("Backup saved to {}", path.display()),
            Err(error) => format!("Could not save the backup: {error}"),
        })
    }

    /// Asks for a backup file and puts what it holds in `inbox`.
    pub fn pick(inbox: Inbox, _ctx: eframe::egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import a backup")
            .add_filter("G.R.A.P. backup", &[BACKUP_EXTENSION])
            .pick_file()
        else {
            return; // cancelled
        };
        let read = std::fs::read(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()));
        *inbox.borrow_mut() = Some(read);
    }
}

/// The file dialogs. In a browser the page can't wait for the user, so the
/// answers come later: a download for saving, the inbox for picking.
#[cfg(target_arch = "wasm32")]
mod files {
    use super::{BACKUP_EXTENSION, Inbox};

    /// Offers `bytes` as a download.
    pub fn save(file_name: String, bytes: Vec<u8>) -> Option<String> {
        wasm_bindgen_futures::spawn_local(async move {
            let dialog = rfd::AsyncFileDialog::new().set_file_name(file_name);
            if let Some(file) = dialog.save_file().await {
                // The browser shows its own message if the download fails.
                let _ = file.write(&bytes).await;
            }
        });
        None
    }

    /// Asks for a backup file and puts what it holds in `inbox`.
    pub fn pick(inbox: Inbox, ctx: eframe::egui::Context) {
        wasm_bindgen_futures::spawn_local(async move {
            let dialog =
                rfd::AsyncFileDialog::new().add_filter("G.R.A.P. backup", &[BACKUP_EXTENSION]);
            if let Some(file) = dialog.pick_file().await {
                *inbox.borrow_mut() = Some(Ok(file.read().await));
                ctx.request_repaint();
            }
        });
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
