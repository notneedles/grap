use eframe::egui;
use grap_core::Store;

use crate::views::{Cx, goals::GoalsView, habits::HabitsView, today::TodayView};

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
    notice: Option<String>,
    habits: HabitsView,
    today: TodayView,
    goals: GoalsView,
}

impl GrapApp {
    pub fn new(_cc: &eframe::CreationContext<'_>, store: Result<Store, String>) -> Self {
        Self {
            view: View::default(),
            store,
            notice: None,
            habits: HabitsView::default(),
            today: TodayView::default(),
            goals: GoalsView::default(),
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

    fn notice_bar(&mut self, ui: &mut egui::Ui) {
        let Some(notice) = &self.notice else {
            return;
        };
        let mut dismissed = false;
        egui::Panel::bottom("notice").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(ui.visuals().warn_fg_color, notice);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    dismissed = ui.button("Dismiss").clicked();
                });
            });
        });
        if dismissed {
            self.notice = None;
        }
    }
}

impl eframe::App for GrapApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(200.0)
            .show(ui, |ui| self.sidebar(ui));

        self.notice_bar(ui);

        egui::CentralPanel::default().show(ui, |ui| {
            let store = match &self.store {
                Ok(store) => store,
                Err(error) => return startup_error(ui, error),
            };
            let mut cx = Cx {
                store,
                today: chrono::Local::now().date_naive(),
                notice: &mut self.notice,
            };
            match self.view {
                View::Today => self.today.ui(ui, &mut cx),
                View::Habits => self.habits.ui(ui, &mut cx),
                View::Goals => self.goals.ui(ui, &mut cx),
                view => placeholder(ui, view),
            }
        });
    }
}

fn placeholder(ui: &mut egui::Ui, view: View) {
    ui.heading(view.label());
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Nothing here yet.").weak());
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
