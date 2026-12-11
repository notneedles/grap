#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in release builds on Windows

mod app;
mod cache;
mod fonts;
mod icons;
mod storage;
mod theme;
mod views;
mod widgets;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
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
        Box::new(|cc| Ok(Box::new(app::GrapApp::new(cc, storage::open())))),
    )
}

/// In a browser: draws the app on the page's canvas.
#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    wasm_bindgen_futures::spawn_local(async {
        let canvas = eframe::web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("app"))
            .and_then(|element| {
                element
                    .dyn_into::<eframe::web_sys::HtmlCanvasElement>()
                    .ok()
            })
            .expect("the page has a canvas with the id \"app\"");

        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| Ok(Box::new(app::GrapApp::new(cc, storage::open())))),
            )
            .await
            .expect("the app starts");
    });
}
