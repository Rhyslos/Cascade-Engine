//! The player's window: a game and nothing else, as `cascade-player`
//! starts it. It opens as the project's window settings say, plays from
//! the first level and closes when the game quits.

use crate::branding;
use crate::editor::{Editor, Going};
use crate::ui::theme;
use eframe::egui;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

/// What the player was started with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Asked {
    /// The project's folder or file.
    pub(crate) project: PathBuf,
    /// The level to start in, by its place in the project: none is the
    /// project's first.
    pub(crate) level: Option<String>,
}

/// Reads the player's arguments (after its own name).
pub(crate) fn read(args: impl IntoIterator<Item = OsString>) -> Result<Asked, String> {
    let mut asked = Asked::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--level") => match args.next().and_then(|a| a.into_string().ok()) {
                Some(level) => asked.level = Some(level.replace('\\', "/")),
                None => return Err("--level needs a level after it".to_string()),
            },
            Some(other) if other.starts_with("--") => {
                return Err(format!("{other} isn't something the player knows"));
            }
            _ if asked.project.as_os_str().is_empty() => asked.project = PathBuf::from(arg),
            _ => return Err("it plays one project at a time".to_string()),
        }
    }
    if asked.project.as_os_str().is_empty() {
        return Err(format!(
            "it needs a game to play: {} <project folder or file> [--level <level file>]",
            branding::PLAYER_ID
        ));
    }
    Ok(asked)
}

/// Plays the game `args` name, until it closes.
pub(crate) fn start(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let played = read(args).and_then(|asked| {
        let project = crate::project::open(&asked.project)?;
        let options = window(&project.file);
        eframe::run_native(
            branding::PLAYER_ID,
            options,
            Box::new(move |cc| {
                theme::apply(&cc.egui_ctx);
                // Ctrl and + is the game's to use.
                cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
                Ok(Box::new(Player { asked, game: None }))
            }),
        )
        .map_err(|e| e.to_string())
    });
    match played {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("The game can't be played: {why}.");
            ExitCode::from(2)
        }
    }
}

/// The game's window, as its project's settings say.
fn window(file: &crate::project::ProjectFile) -> eframe::NativeOptions {
    let game = &file.game;
    let size = game
        .resolution
        .map(|side| (side * game.window_times.max(1)) as f32);
    let viewport = egui::ViewportBuilder::default()
        .with_title(file.name.as_str())
        .with_inner_size(size)
        .with_resizable(game.resizable)
        .with_fullscreen(game.full_screen)
        .with_icon(crate::window_icon());
    eframe::NativeOptions {
        viewport,
        centered: true,
        renderer: eframe::Renderer::Wgpu,
        persist_window: false,
        ..Default::default()
    }
}

/// The window, and the game in it once it's open.
struct Player {
    asked: Asked,
    game: Option<Result<Editor, String>>,
}

impl eframe::App for Player {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let Some(gpu) = frame.wgpu_render_state() else {
            return;
        };
        let asked = &self.asked;
        let game = self.game.get_or_insert_with(|| {
            Editor::alone(gpu, &asked.project, asked.level.as_deref(), None)
        });
        let game = match game {
            Ok(game) => game,
            Err(why) => {
                eprintln!("The game can't be played: {why}.");
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        };
        let going = game.alone_frame(ui, gpu);
        for (kind, words) in game.heard() {
            println!("{kind}  {words}");
        }
        if going == Going::Quit {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
