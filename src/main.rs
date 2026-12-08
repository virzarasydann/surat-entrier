#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod state;
mod theme;
mod ui;

use std::path::PathBuf;

use app::App;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let capture_args = if args.len() == 5 && args[1] == "--capture-ui" {
        Some((
            PathBuf::from(&args[2]),
            PathBuf::from(&args[3]),
            PathBuf::from(&args[4]),
        ))
    } else {
        None
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0_f32, 820.0_f32])
            .with_min_inner_size([820.0_f32, 540.0_f32]),
        ..Default::default()
    };

    eframe::run_native(
        "SuratEntrier",
        options,
        Box::new(move |cc| {
            theme::configure_fonts(&cc.egui_ctx);
            let app = match capture_args {
                Some((out_dir, pdf, xlsx)) => App::with_capture(out_dir, pdf, xlsx),
                None => App::default(),
            };
            Ok(Box::new(app))
        }),
    )
}
