//! The player's window: a game and nothing else, as `cascade-player`
//! starts it. It opens as the project's window settings say, plays from
//! the first level and closes when the game quits. It draws with the first
//! graphics that work on the computer (`graphics.rs`); if the card stops
//! half way, the game goes on in a new window where it was.

use crate::branding;
use crate::editor::{Editor, Going};
use crate::graphics;
use crate::ui::theme;
use eframe::egui;
use std::cell::RefCell;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What the player was started with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Asked {
    /// The project's folder or file.
    pub(crate) project: PathBuf,
    /// The level to start in, by its place in the project: none is the
    /// project's first.
    pub(crate) level: Option<String>,
    /// The graphics to draw with, and no other: none finds what works.
    pub(crate) graphics: Option<graphics::Mode>,
    /// The frame to lose the graphics card at, to see the game take up
    /// another: only for trying that out.
    lose_card_at: Option<u32>,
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
            Some("--graphics") => {
                let word = args.next().unwrap_or_default();
                let mode = word.to_str().and_then(graphics::Mode::named);
                asked.graphics = Some(mode.ok_or_else(|| {
                    let all = graphics::Mode::ALL.map(graphics::Mode::word).join(", ");
                    format!("--graphics needs one of these after it: {all}")
                })?);
            }
            Some("--lose-card-at") => {
                let frame = args.next().and_then(|a| a.to_str()?.parse().ok());
                asked.lose_card_at = Some(frame.ok_or("--lose-card-at needs a frame's number")?);
            }
            Some(other) if other.starts_with("--") => {
                return Err(format!("{other} isn't something the player knows"));
            }
            _ if asked.project.as_os_str().is_empty() => asked.project = PathBuf::from(arg),
            _ => return Err("it plays one project at a time".to_string()),
        }
    }
    if asked.project.as_os_str().is_empty() {
        return Err(format!(
            "it needs a game to play: {} <project folder or file> [--level <level file>] [--graphics <mode>]",
            branding::PLAYER_ID
        ));
    }
    Ok(asked)
}

/// The most times a lost card is taken up again within [`SOON`]: past it,
/// something's wrong that starting again doesn't put right.
const MOST_LOST: usize = 4;
/// How close together lost cards count as the same trouble.
const SOON: Duration = Duration::from_secs(60);
/// How many frames shown make a mode one that works.
const WORKS_AFTER: u32 = 30;

/// Plays the game `args` name, until it closes.
pub(crate) fn start(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    match read(args).and_then(play) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("The game can't be played: {why}.");
            ExitCode::from(2)
        }
    }
}

fn play(asked: Asked) -> Result<(), String> {
    let project = crate::project::open(&asked.project)?;
    let settings = project.file.graphics.clone();
    // A mode asked for by name is the only one tried, whatever failed.
    let modes = asked.graphics.map_or_else(|| settings.modes(), |m| vec![m]);
    let kept = (asked.graphics.is_none() && settings.remember)
        .then(|| project.root.join(crate::editor::SAVES));
    let state = Rc::new(RefCell::new(State {
        memory: graphics::Memory::open(kept.as_deref()),
        asked,
        game: None,
        ended: None,
        frames: 0,
    }));
    let mut lost: Vec<Instant> = Vec::new();
    // Modes whose window couldn't be opened with their card.
    let mut left = modes;
    loop {
        let ready = graphics::find(&left, settings.card, &mut state.borrow_mut().memory)?;
        println!("drawing with {} on {}", ready.mode.name(), ready.card);
        let options = window(&project.file, &ready);
        let trouble = ready.trouble();
        let shared = Rc::clone(&state);
        let opened = eframe::run_native(
            branding::PLAYER_ID,
            options,
            Box::new(move |cc| {
                theme::apply(&cc.egui_ctx);
                // Ctrl and + is the game's to use.
                cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
                Ok(Box::new(Window {
                    state: shared,
                    trouble,
                    fresh: true,
                }))
            }),
        );
        let mut now = state.borrow_mut();
        match now.ended.take() {
            Some(Ended::Closed) => return Ok(()),
            Some(Ended::Wrong(why)) => return Err(why),
            Some(Ended::Lost) => {
                lost.retain(|at| at.elapsed() < SOON);
                lost.push(Instant::now());
                if !settings.recover || lost.len() > MOST_LOST {
                    return Err("the graphics card stopped".to_string());
                }
                println!("the graphics card stopped: drawing again");
            }
            // The window never drew: another mode may.
            None => {
                now.memory.failed(ready.mode);
                left.retain(|m| *m != ready.mode);
                if left.is_empty() {
                    let why = opened.err().map_or_else(String::new, |e| format!(": {e}"));
                    return Err(format!("its window couldn't be opened{why}"));
                }
            }
        }
    }
}

/// The game's window, as its project's settings say, drawn by `ready`.
fn window(file: &crate::project::ProjectFile, ready: &graphics::Ready) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: viewport(file),
        centered: true,
        renderer: eframe::Renderer::Wgpu,
        persist_window: false,
        wgpu_options: ready.window(graphics::Vsync::On, 1),
        ..Default::default()
    }
}

fn viewport(file: &crate::project::ProjectFile) -> egui::ViewportBuilder {
    let game = &file.game;
    let size = game
        .resolution
        .map(|side| (side * game.window_times.max(1)) as f32);
    egui::ViewportBuilder::default()
        .with_title(file.name.as_str())
        .with_inner_size(size)
        .with_resizable(game.resizable)
        .with_fullscreen(game.full_screen)
        .with_icon(crate::window_icon())
}

/// What outlives a window: a lost card's is closed, and the game goes on in
/// the next.
struct State {
    asked: Asked,
    memory: graphics::Memory,
    game: Option<Editor>,
    ended: Option<Ended>,
    /// How many frames were shown since the card was found.
    frames: u32,
}

/// How a window ended.
enum Ended {
    /// The player closed it, or the game quit.
    Closed,
    /// The card stopped.
    Lost,
    /// The game can't be played: why.
    Wrong(String),
}

/// A window, and what's in it.
struct Window {
    state: Rc<RefCell<State>>,
    trouble: graphics::Trouble,
    /// Whether nothing's been drawn in it yet.
    fresh: bool,
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let Some(gpu) = frame.wgpu_render_state() else {
            return;
        };
        let state = &mut *self.state.borrow_mut();
        if let Some(why) = self.trouble.take() {
            eprintln!("graphics: {why}");
        }
        let end = |ended| {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            Some(ended)
        };
        if self.trouble.is_lost() {
            state.ended = end(Ended::Lost);
            return;
        }
        if std::mem::take(&mut self.fresh) {
            state.frames = 0;
            let taken_up = match &mut state.game {
                Some(game) => game.draw_with(gpu),
                None => {
                    let asked = &state.asked;
                    Editor::alone(gpu, &asked.project, asked.level.as_deref(), None)
                        .map(|game| state.game = Some(game))
                }
            };
            if let Err(why) = taken_up {
                state.ended = end(Ended::Wrong(why));
                return;
            }
        }
        let Some(game) = &mut state.game else {
            return;
        };
        let going = game.alone_frame(ui, gpu);
        for (kind, words) in game.heard() {
            println!("{kind}  {words}");
        }
        state.frames = state.frames.saturating_add(1);
        if state.frames == WORKS_AFTER {
            state.memory.worked();
        }
        if state.asked.lose_card_at == Some(state.frames) {
            state.asked.lose_card_at = None;
            gpu.device.destroy();
        }
        if going == Going::Quit || ui.input(|i| i.viewport().close_requested()) {
            state.ended = end(Ended::Closed);
        }
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
