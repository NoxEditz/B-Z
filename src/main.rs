#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod device;
mod layout;
mod preview;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("KEYS · SIGNAL")
            .with_inner_size([1360.0, 900.0])
            .with_min_inner_size([1120.0, 760.0]),
        ..Default::default()
    };

    eframe::run_native(
        "KEYS · SIGNAL",
        options,
        Box::new(|cc| Ok(Box::new(app::SignalApp::new(cc)))),
    )
}
