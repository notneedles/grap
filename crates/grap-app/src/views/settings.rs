//! The Settings screen.

use eframe::egui;
use grap_core::Theme;
use grap_core::schedule::{WEEK, full_name};

use super::Cx;
use crate::icons::{self, Icon};
use crate::widgets::{card, section_title, segment, segmented};

#[derive(Default)]
pub struct SettingsView {
    #[cfg(not(target_arch = "wasm32"))]
    backup: super::backup::BackupSection,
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

        #[cfg(not(target_arch = "wasm32"))]
        {
            ui.add_space(8.0);
            self.backup.ui(ui, cx);
        }
    }
}

/// One line of a settings card: what it is on the left, with an optional
/// caption under it, and its control on the right.
pub(super) fn setting_row(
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

/// egui's name for a theme.
pub fn egui_theme(theme: Theme) -> egui::ThemePreference {
    match theme {
        Theme::System => egui::ThemePreference::System,
        Theme::Light => egui::ThemePreference::Light,
        Theme::Dark => egui::ThemePreference::Dark,
    }
}
