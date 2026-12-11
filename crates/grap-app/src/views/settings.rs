//! The Settings screen.

use eframe::egui;
use grap_core::Theme;
use grap_core::schedule::{WEEK, full_name};

use super::Cx;

#[derive(Default)]
pub struct SettingsView;

impl SettingsView {
    pub fn ui(&mut self, ui: &mut egui::Ui, cx: &mut Cx<'_>) {
        ui.heading("Settings");
        ui.add_space(12.0);

        let before = cx.settings.clone();

        ui.label(egui::RichText::new("Appearance").strong());
        for theme in Theme::ALL {
            ui.radio_value(&mut cx.settings.theme, theme, theme.label());
        }

        ui.add_space(12.0);
        ui.label(egui::RichText::new("First day of the week").strong());
        ui.label(
            egui::RichText::new("Used for \"times a week\" habits and the history calendar.")
                .weak(),
        );
        egui::ComboBox::from_id_salt("first_day_of_week")
            .selected_text(full_name(cx.settings.first_day_of_week))
            .show_ui(ui, |ui| {
                for day in WEEK {
                    ui.selectable_value(&mut cx.settings.first_day_of_week, day, full_name(day));
                }
            });

        if *cx.settings != before {
            if cx.settings.theme != before.theme {
                ui.ctx().set_theme(egui_theme(cx.settings.theme));
            }
            let settings = cx.settings.clone();
            cx.run(|store| store.save_settings(&settings));
        }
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
