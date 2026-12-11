#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in release builds on Windows

mod app;
mod cache;
mod fonts;
mod icons;
mod reminders;
mod theme;
mod views;
mod widgets;

use std::path::PathBuf;

use grap_core::Store;

fn main() -> eframe::Result {
    let store = database_path().and_then(|path| {
        let store = Store::open(&path).map_err(|e| format!("{e} ({})", path.display()))?;
        // Only once the database opened fine, so its schema is up to date.
        reminders::spawn(path);
        Ok(store)
    });

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(grap_core::APP_NAME)
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };

    eframe::run_native(
        grap_core::APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(app::GrapApp::new(cc, store)))),
    )
}

/// Where the database lives: `GRAP_DB` if set, otherwise the OS data folder
/// (for example `%APPDATA%\grap\data` on Windows).
fn database_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("GRAP_DB") {
        return Ok(PathBuf::from(path));
    }
    directories::ProjectDirs::from("", "", "grap")
        .map(|dirs| dirs.data_dir().join(grap_core::DB_FILE_NAME))
        .ok_or_else(|| "could not find a home folder to store your data in".to_owned())
}
