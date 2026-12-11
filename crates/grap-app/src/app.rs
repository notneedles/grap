use eframe::egui;
use grap_core::{ListId, Settings, Store};

use crate::cache::Cache;
use crate::views::{
    Cx, goals::GoalsView, habits::HabitsView, lists::ListsSidebar, progress::ProgressView,
    settings::SettingsView, today::TodayView,
};

/// The screens reachable from the sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Today,
    Habits,
    Goals,
    Progress,
    Settings,
}

impl View {
    /// The screens listed at the top of the sidebar. Settings sits at the bottom.
    pub const MAIN: [View; 4] = [View::Today, View::Habits, View::Goals, View::Progress];

    pub fn label(self) -> &'static str {
        match self {
            View::Today => "Today",
            View::Habits => "Habits",
            View::Goals => "Goals",
            View::Progress => "Progress",
            View::Settings => "Settings",
        }
    }
}

pub struct GrapApp {
    view: View,
    store: Result<Store, String>,
    settings: Settings,
    /// The text in the sidebar's search box.
    search: String,
    /// The list picked in the sidebar; `None` shows all habits.
    list: Option<ListId>,
    notice: Option<String>,
    cache: Cache,
    lists: ListsSidebar,
    habits: HabitsView,
    today: TodayView,
    goals: GoalsView,
    progress: ProgressView,
    settings_view: SettingsView,
}

impl GrapApp {
    pub fn new(cc: &eframe::CreationContext<'_>, store: Result<Store, String>) -> Self {
        let mut notice = None;
        let settings = match &store {
            Ok(store) => store.settings().unwrap_or_else(|error| {
                notice = Some(format!("Could not load your settings: {error}"));
                Settings::default()
            }),
            Err(_) => Settings::default(),
        };
        crate::theme::install(&cc.egui_ctx);
        cc.egui_ctx
            .set_theme(crate::views::settings::egui_theme(settings.theme));

        Self {
            view: View::default(),
            store,
            settings,
            search: String::new(),
            list: None,
            notice,
            cache: Cache::default(),
            lists: ListsSidebar::default(),
            habits: HabitsView::default(),
            today: TodayView::default(),
            goals: GoalsView::default(),
            progress: ProgressView,
            settings_view: SettingsView::default(),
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
        self.search_box(ui);
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        for view in View::MAIN {
            self.nav_button(ui, view);
        }

        if let Ok(store) = &self.store {
            ui.add_space(12.0);
            // Leave room for Settings below, however many lists there are.
            egui::ScrollArea::vertical()
                .max_height((ui.available_height() - 48.0).max(0.0))
                .show(ui, |ui| {
                    let picked = self.lists.ui(ui, store, &mut self.list, &mut self.notice);
                    // Lists group habits, so picking one shows habits.
                    if picked && !matches!(self.view, View::Today | View::Habits) {
                        self.view = View::Habits;
                    }
                });
        }

        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(12.0);
            self.nav_button(ui, View::Settings);
        });
    }

    fn search_box(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let clear_width = if self.search.is_empty() { 0.0 } else { 24.0 };
            let typed = ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search habits and goals")
                    .desired_width(ui.available_width() - clear_width),
            );
            if !self.search.is_empty()
                && ui
                    .small_button("✖")
                    .on_hover_text("Clear the search")
                    .clicked()
            {
                self.search.clear();
            }
            // Searching from a screen without a list goes to the habits.
            if typed.changed()
                && !self.search.is_empty()
                && matches!(self.view, View::Progress | View::Settings)
            {
                self.view = View::Habits;
            }
        });
    }

    fn nav_button(&mut self, ui: &mut egui::Ui, view: View) {
        let button = egui::Button::selectable(self.view == view, view.label())
            .min_size(egui::vec2(ui.available_width(), 28.0));
        if ui.add(button).clicked() {
            self.view = view;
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
        let sidebar_frame = egui::Frame::new()
            .fill(crate::theme::sidebar_fill(ui.visuals()))
            .inner_margin(egui::Margin::symmetric(12, 4));
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(220.0)
            .show_separator_line(false)
            .frame(sidebar_frame)
            .show(ui, |ui| self.sidebar(ui));

        self.notice_bar(ui);

        let content_frame = egui::Frame::new()
            .fill(ui.visuals().panel_fill)
            .inner_margin(egui::Margin::symmetric(28, 20));
        egui::CentralPanel::default()
            .frame(content_frame)
            .show(ui, |ui| {
                let store = match &self.store {
                    Ok(store) => store,
                    Err(error) => return startup_error(ui, error),
                };
                let mut cx = Cx {
                    store,
                    today: chrono::Local::now().date_naive(),
                    settings: &mut self.settings,
                    search: &self.search,
                    list: self.list,
                    cache: &mut self.cache,
                    notice: &mut self.notice,
                };
                match self.view {
                    View::Today => self.today.ui(ui, &mut cx),
                    View::Habits => self.habits.ui(ui, &mut cx),
                    View::Goals => self.goals.ui(ui, &mut cx),
                    View::Progress => self.progress.ui(ui, &mut cx),
                    View::Settings => self.settings_view.ui(ui, &mut cx),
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
