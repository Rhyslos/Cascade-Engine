//! Cascade Engine: the launcher and the editor (`start_engine`).

// Windows shows no console behind the window in a finished build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    app::start_engine()
}
