use eframe::egui;
use grap_core::Store;

/// The screens reachable from the sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Today,
    Habits,
    Goals,
    Progress,
}

impl View {
    pub const ALL: [View; 4] = [View::Today, View::Habits, View::Goals, View::Progress];

    pub fn label(self) -> &'static str {
        match self {
            View::Today => "Today",
            View::Habits => "Habits",
            View::Goals => "Goals",
            View::Progress => "Progress",
        }
    }
}

pub struct GrapApp {
    view: View,
    store: Result<Store, String>,
}

impl GrapApp {
    pub fn new(_cc: &eframe::CreationContext<'_>, store: Result<Store, String>) -> Self {
        Self {
            view: View::default(),
            store,
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.heading(grap_core::APP_NAME);
        ui.label(
            egui::RichText::new("Goal Routine And Progress")
                .small()
                .weak(),
        );
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(6.0);

        for view in View::ALL {
            let button = egui::Button::selectable(self.view == view, view.label())
                .min_size(egui::vec2(ui.available_width(), 28.0));
            if ui.add(button).clicked() {
                self.view = view;
            }
        }
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        ui.heading(self.view.label());
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Nothing here yet.").weak());
    }
}

impl eframe::App for GrapApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(200.0)
            .show(ui, |ui| self.sidebar(ui));

        egui::CentralPanel::default().show(ui, |ui| {
            if let Err(error) = &self.store {
                startup_error(ui, error);
            } else {
                self.content(ui);
            }
        });
    }
}

/// Shown instead of the app when the database could not be opened.
fn startup_error(ui: &mut egui::Ui, error: &str) {
    ui.add_space(24.0);
    ui.heading("Could not open your data");
    ui.add_space(8.0);
    ui.label(error);
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Your data has not been changed.").weak());
}
