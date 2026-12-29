#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod device;
mod layout;
mod preview;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("KEYS · SIGNAL")
            .with_inner_size([1500.0, 440.0])
            .with_min_inner_size([1100.0, 340.0]),
        ..Default::default()
    };

    eframe::run_native(
        "KEYS · SIGNAL",
        options,
        Box::new(|cc| Ok(Box::new(app::SignalApp::new(cc)))),
    )
}
