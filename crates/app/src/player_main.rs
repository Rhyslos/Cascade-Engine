//! The player: a game made with Cascade, played on its own
//! (`start_player`).

// Windows shows no console behind the window in a finished build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    app::start_player()
}
