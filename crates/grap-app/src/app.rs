use eframe::egui;
use grap_core::{ListId, Settings, Store};

use crate::cache::Cache;
use crate::icons::{self, Icon};
use crate::views::{
    Cx, goals::GoalsView, habits::HabitsView, lists::ListsSidebar, progress::ProgressView,
    settings::SettingsView, today::TodayView,
};
use crate::widgets::sidebar_item;

/// The widest the content gets, however wide the window is.
const CONTENT_WIDTH: f32 = 760.0;

/// Below this width the sidebar gives way to a tab bar.
const NARROW_WIDTH: f32 = 640.0;

/// The height of a tab: an icon over a small label.
const TAB_HEIGHT: f32 = 50.0;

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
    /// Every screen, in the order of the tab bar.
    pub const ALL: [View; 5] = [
        View::Today,
        View::Habits,
        View::Goals,
        View::Progress,
        View::Settings,
    ];

    pub fn icon(self) -> Icon {
        match self {
            View::Today => Icon::CalendarCheck,
            View::Habits => Icon::Repeat,
            View::Goals => Icon::Target,
            View::Progress => Icon::ChartColumn,
            View::Settings => Icon::Settings,
        }
    }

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
    /// The store's revision when it was last saved.
    saved: u64,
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
            saved: store.as_ref().map_or(0, Store::revision),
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
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    egui::RichText::new(grap_core::APP_NAME).font(crate::fonts::semibold(19.0)),
                );
                ui.label(
                    egui::RichText::new("Goal Routine And Progress")
                        .small()
                        .weak(),
                );
            });
        });
        ui.add_space(10.0);
        self.search_box(ui);
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.y = 2.0;

        for view in View::MAIN {
            self.nav_button(ui, view);
        }

        if let Ok(store) = &self.store {
            ui.add_space(16.0);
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

    /// A rounded field with a magnifier, and a cross to clear it.
    fn search_box(&mut self, ui: &mut egui::Ui) {
        let field = egui::Frame::new()
            .fill(ui.visuals().faint_bg_color)
            .corner_radius(crate::theme::CONTROL_RADIUS)
            .inner_margin(egui::Margin::symmetric(9, 1));
        field.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(icons::sized(Icon::Search, 14.0).weak());
                let clear_width = if self.search.is_empty() { 0.0 } else { 24.0 };
                let typed = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Search")
                        .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, 6)))
                        .desired_width(ui.available_width() - clear_width),
                );
                if !self.search.is_empty() {
                    let clear = egui::Button::new(icons::sized(Icon::X, 13.0).weak()).frame(false);
                    if ui.add(clear).on_hover_text("Clear the search").clicked() {
                        self.search.clear();
                    }
                }
                // Searching from a screen without a list goes to the habits.
                if typed.changed()
                    && !self.search.is_empty()
                    && matches!(self.view, View::Progress | View::Settings)
                {
                    self.view = View::Habits;
                }
            });
        });
    }

    fn nav_button(&mut self, ui: &mut egui::Ui, view: View) {
        let selected = self.view == view;
        if sidebar_item(ui, selected, view.icon(), view.label(), None).clicked() {
            self.view = view;
        }
    }

    /// The screens as a row of tabs, for windows too narrow for the sidebar.
    fn tab_bar(&mut self, ui: &mut egui::Ui) {
        let accent = ui.visuals().selection.bg_fill;
        let idle = ui.visuals().weak_text_color();
        ui.columns(View::ALL.len(), |columns| {
            for (ui, view) in columns.iter_mut().zip(View::ALL) {
                let size = egui::vec2(ui.available_width(), TAB_HEIGHT);
                let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::Button,
                        true,
                        self.view == view,
                        view.label(),
                    )
                });
                let color = if self.view == view { accent } else { idle };
                let center = rect.center();
                ui.painter().text(
                    center - egui::vec2(0.0, 8.0),
                    egui::Align2::CENTER_CENTER,
                    view.icon().unicode(),
                    icons::font(21.0),
                    color,
                );
                ui.painter().text(
                    center + egui::vec2(0.0, 13.0),
                    egui::Align2::CENTER_CENTER,
                    view.label(),
                    egui::FontId::proportional(10.5),
                    color,
                );
                if response.clicked() {
                    self.view = view;
                }
            }
        });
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
        // A phone-sized window gets tabs at the bottom instead of the sidebar.
        let narrow = ui.available_width() < NARROW_WIDTH;
        let bar_frame = egui::Frame::new().fill(crate::theme::sidebar_fill(ui.visuals()));
        if narrow {
            // Without the sidebar there is no way to see or change these.
            self.search.clear();
            self.list = None;
            egui::Panel::bottom("tabs")
                .resizable(false)
                .show_separator_line(false)
                .frame(bar_frame.inner_margin(egui::Margin::symmetric(4, 4)))
                .show(ui, |ui| self.tab_bar(ui));
        } else {
            egui::Panel::left("sidebar")
                .resizable(false)
                .exact_size(220.0)
                .show_separator_line(false)
                .frame(bar_frame.inner_margin(egui::Margin::symmetric(12, 4)))
                .show(ui, |ui| self.sidebar(ui));
        }

        self.notice_bar(ui);

        let margin = if narrow { 16 } else { 28 };
        let content_frame = egui::Frame::new()
            .fill(ui.visuals().panel_fill)
            .inner_margin(egui::Margin::symmetric(margin, 20));
        egui::CentralPanel::default()
            .frame(content_frame)
            .show(ui, |ui| {
                // A centered column: lines stay a comfortable length on wide windows.
                let space = ui.max_rect();
                let width = space.width().min(CONTENT_WIDTH);
                let column = egui::Rect::from_min_size(
                    egui::pos2(space.center().x - width / 2.0, space.top()),
                    egui::vec2(width, space.height()),
                );
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(column));
                let ui = &mut ui;
                let store = match &mut self.store {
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

        if let Ok(store) = &mut self.store
            && store.revision() != self.saved
        {
            self.saved = store.revision();
            if let Err(error) = crate::storage::save(store) {
                self.notice = Some(error);
            }
        }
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
