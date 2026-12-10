#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod hardware;
mod profiles;
mod runner;
mod ui;
mod updater;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("larpandoLOQ Launcher")
            .with_inner_size([960.0, 680.0])
            .with_min_inner_size([840.0, 580.0]),
        ..Default::default()
    };

    eframe::run_native(
        "larpandoLOQ Launcher",
        options,
        Box::new(|cc| Ok(Box::new(ui::LauncherApp::new(cc)))),
    )
}
