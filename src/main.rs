#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;

use app::App;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "SuratEntrier",
        options,
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )
}
