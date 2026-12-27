//! The two programs' shared code: the engine's own (`main.rs`), with the
//! launcher and the editor, and the player's (`player_main.rs`), which
//! plays a game with neither. The player is small because it only reaches
//! the parts a playing game needs: the rest is left out as it's built.

mod about;
mod branding;
mod code;
mod command_line;
#[cfg(test)]
mod descriptions_tests;
mod editor;
mod editor_window;
mod export;
mod files;
mod gamepad;
mod graphics;
mod guide;
mod input_settings;
mod launcher;
mod level_file;
mod level_sprites;
mod library;
mod loading_picture;
mod log;
mod model_needs;
mod old_endings;
mod one_copy;
mod outside;
#[cfg(test)]
mod outside_tests;
mod pictures;
mod player;
mod player_window;
mod project;
mod rip;
mod samples;
#[cfg(test)]
mod scale_tests;
mod scene;
mod sheet;
mod shipped;
mod ui;
mod updates;
mod window_settings;

use eframe::egui;

/// Starts the engine: the launcher, a small window of its own; or, started
/// with a level's file, a project or `--test-scene` (as the launcher
/// starts a copy of it), the editor on it. A downloaded update installs
/// once the window has closed.
pub fn start_engine() -> eframe::Result {
    let started = match command_line::read(std::env::args_os().skip(1)) {
        command_line::Asked::Window(started) => started,
        command_line::Asked::CheckProject(path, smoke) => {
            std::process::exit(command_line::check_project(&path, smoke))
        }
        command_line::Asked::Play(asked) => std::process::exit(command_line::play_project(&asked)),
        command_line::Asked::Export(path, name) => {
            std::process::exit(command_line::export(&path, name.as_deref()))
        }
        command_line::Asked::Help => {
            print!("{}", command_line::usage());
            return Ok(());
        }
        command_line::Asked::Wrong(why) => {
            eprintln!("{why} Try --help.");
            std::process::exit(2)
        }
    };
    carry_settings_over();
    let pending = match started.update {
        Some(installer) => updates::handed_on(installer),
        None => updates::PendingSlot::default(),
    };
    let result = match started.opening {
        Some(opening) => editor(opening),
        None => launcher(pending.clone()),
    };
    // The window is gone: a downloaded update installs now.
    updates::install_pending(&pending);
    result
}

/// Starts the player on the game it's given, and says how it ended.
pub fn start_player() -> std::process::ExitCode {
    player::start(std::env::args_os().skip(1))
}

/// The launcher's small window, in the middle of the screen.
fn launcher(pending: updates::PendingSlot) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(branding::NAME)
            .with_inner_size(ui::theme::size::launcher::WINDOW)
            .with_min_inner_size(ui::theme::size::launcher::MIN_WINDOW)
            .with_icon(window_icon()),
        centered: true,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        branding::APP_ID,
        options,
        Box::new(move |cc| Ok(Box::new(launcher::Launcher::new(cc, pending)))),
    )
}

/// The editor's window on `opening`, its size and place kept apart from
/// the launcher's.
fn editor(opening: editor_window::Opening) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(branding::NAME)
            .with_inner_size(ui::theme::size::EDITOR_WINDOW)
            .with_min_inner_size(ui::theme::size::launcher::MIN_WINDOW)
            .with_maximized(true)
            .with_icon(window_icon()),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        branding::EDITOR_APP_ID,
        options,
        Box::new(move |cc| Ok(Box::new(editor_window::EditorWindow::new(cc, opening)))),
    )
}

/// Brings the settings kept under the program's old names across to its
/// own name, once: only while it has none of its own yet.
fn carry_settings_over() {
    for (old, new) in [
        (branding::APP_ID, branding::APP_ID),
        (branding::EDITOR_APP_ID, branding::EDITOR_APP_ID),
    ]
    .into_iter()
    .flat_map(|(own, new)| {
        branding::OLD_APP_IDS
            .iter()
            .map(move |old| (own.replacen(branding::APP_ID, old, 1), new))
    }) {
        let (Some(from), Some(to)) = (eframe::storage_dir(&old), eframe::storage_dir(new)) else {
            continue;
        };
        if from.is_dir() && !to.exists() {
            let _ = files::copy_folder(&from, &to);
        }
    }
}

/// The logo, for the window's corner and the taskbar (the system's own
/// icon if it somehow can't be read).
fn window_icon() -> std::sync::Arc<egui::IconData> {
    std::sync::Arc::new(eframe::icon_data::from_png_bytes(branding::LOGO_PNG).unwrap_or_default())
}
