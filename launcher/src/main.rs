#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod hardware;
mod profiles;
mod runner;
mod theme;
mod ui;
mod updater;

use eframe::egui;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("larpandoLOQ Launcher")
            .with_icon(Arc::new(theme::build_app_icon()))
            .with_inner_size([1030.0, 736.0])
            .with_min_inner_size([880.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "larpandoLOQ Launcher",
        options,
        Box::new(|cc| Ok(Box::new(ui::LauncherApp::new(cc)))),
    )
}
