#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in release builds on Windows

mod app;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("G.R.A.P.")
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };

    eframe::run_native(
        "G.R.A.P.",
        options,
        Box::new(|cc| Ok(Box::new(app::GrapApp::new(cc)))),
    )
}
