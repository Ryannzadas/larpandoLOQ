#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod hardware;
mod profiles;
mod runner;
mod updater;

fn main() {
    app::run();
}
