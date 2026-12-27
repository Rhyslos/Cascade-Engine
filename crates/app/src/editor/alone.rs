//! A game with nothing of the editor round it: what the player
//! (`player.rs`) opens and draws. It's played by the same code as Play in
//! the editor, so it plays the same.

use super::Editor;
use super::console::Level;
use super::pointer::PointerPicture;
use crate::shipped::{Code, Mistakes, Shipped};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::{egui, egui_wgpu};
use game::bridge::Window;
use std::path::{Path, PathBuf};

/// A game played on its own.
#[derive(Debug, Default)]
pub(super) struct Alone {
    /// Where its saved games and the player's settings are kept: the
    /// project's own saves folder when it doesn't say.
    pub(super) saves: Option<PathBuf>,
    /// A finished game's code.
    pub(super) code: Option<std::sync::Arc<Code>>,
    /// What that build of it has, for its code to ask about.
    pub(super) features: Vec<String>,
    /// What a finished game does with its code's mistakes: none for a
    /// project, which shows them.
    mistakes: Option<Mistakes>,
    /// Until when it says something went wrong.
    says_until: Option<std::time::Instant>,
    /// Whether the Console is open over a game being tested, and whether it
    /// can be.
    console: Option<bool>,
    /// How many mistakes it had when it last said so.
    seen: usize,
    /// Whether its code asked to quit.
    quit: bool,
    /// Whether it's only being tried: behind other windows, unheard.
    is_tried: bool,
    /// The picture the window points with, if one of the project's.
    pub(super) pointer: Option<PointerPicture>,
    /// Whether it holds the mouse, its camera turned with it.
    pub(super) holds_mouse: bool,
}

/// How a game played on its own is getting on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Going {
    /// It plays on.
    On,
    /// It quit.
    Quit,
    /// Its code made a mistake, and it closes on one.
    Closes,
}

impl Editor {
    /// Opens the project at `path` to be played on its own, from `level`
    /// (its place in the project) or its first, its saves in `saves`. It
    /// starts by [`Editor::alone_starts`].
    pub(crate) fn alone(
        gpu: &egui_wgpu::RenderState,
        path: &Path,
        level: Option<&str>,
        saves: Option<PathBuf>,
    ) -> Result<Self, String> {
        let mut game = Self::new(gpu)?;
        game.open_to_play(path, level, saves)?;
        Ok(game)
    }

    /// Opens the finished game `shipped` to be played, as [`Editor::alone`]
    /// does a project, its saves in `saves`.
    pub(crate) fn alone_shipped(
        gpu: &egui_wgpu::RenderState,
        shipped: &Shipped,
        level: Option<&str>,
        saves: PathBuf,
    ) -> Result<Self, String> {
        let mut game = Self::new(gpu)?;
        game.open_shipped(shipped, level, saves)?;
        Ok(game)
    }

    /// As [`Editor::alone_shipped`], on an editor just made.
    pub(crate) fn open_shipped(
        &mut self,
        shipped: &Shipped,
        level: Option<&str>,
        saves: PathBuf,
    ) -> Result<(), String> {
        let main = level.unwrap_or(&shipped.file.main);
        let first = main
            .split('/')
            .fold(shipped.root.clone(), |at, part| at.join(part));
        if !crate::files::is_file(&first) {
            return Err(format!("its level {main} isn't there"));
        }
        self.show_library(shipped.library()?);
        self.take_up_project(crate::project::Project::shipped(shipped));
        self.open(first, false);
        self.console.echo();
        self.alone = Some(Alone {
            saves: Some(saves),
            code: Some(std::sync::Arc::new(shipped.code()?)),
            features: shipped.game.features.clone(),
            mistakes: (!shipped.game.test).then_some(shipped.game.mistakes),
            console: shipped.game.test.then_some(false),
            ..Alone::default()
        });
        Ok(())
    }

    /// As [`Editor::alone`], on an editor just made.
    fn open_to_play(
        &mut self,
        path: &Path,
        level: Option<&str>,
        saves: Option<PathBuf>,
    ) -> Result<(), String> {
        self.open_project(path)?;
        let first = match (&self.project, level) {
            (Some(project), Some(level)) => project.root.join(level),
            (Some(project), None) => project.main_level(),
            (None, _) => return Err("it has no project".to_string()),
        };
        if !crate::files::is_file(&first) {
            return Err(format!(
                "its level {} isn't there",
                first.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
        if level.is_some() {
            self.open(first, false);
        }
        self.console.echo();
        self.alone = Some(Alone {
            saves,
            ..Alone::default()
        });
        Ok(())
    }

    /// Loads the game's code and its first level, and starts it, without a
    /// sound until [`Editor::alone_is_seen`].
    pub(crate) fn alone_starts(&mut self) {
        self.play();
        self.pause_game_sounds(true);
    }

    /// The game is in front of its player: it's heard from now on.
    pub(crate) fn alone_is_seen(&mut self) {
        self.pause_game_sounds(false);
    }

    /// Gives the window the game's fonts as it loads, so its first frame has
    /// them.
    pub(crate) fn alone_loads(&mut self, ctx: &egui::Context) {
        self.keep_screen_fonts(ctx);
    }

    /// The project's picture `id`: none when it's gone.
    pub(crate) fn picture_file(&self, id: &str) -> Option<image::RgbaImage> {
        let library = self.library.as_ref()?;
        let entry = library.get(&crate::library::AssetId::parse(id)?)?;
        let mut sheets = self.open_sheets.borrow_mut();
        super::library_panel::read_picture_with(&library.pixels_path(entry), &mut sheets).ok()
    }

    /// The player asked for full screen, or a window again: whether the
    /// project lets them choose, and it's kept.
    pub(crate) fn choose_full_screen(&mut self, on: bool) -> bool {
        match &mut self.game {
            Some(game)
                if self
                    .project
                    .as_ref()
                    .is_some_and(|p| p.file.graphics.players_choose) =>
            {
                game.choose_full_screen(on);
                true
            }
            _ => false,
        }
    }

    /// The project's picture the window points with now: none for the
    /// computer's own, or while it's hidden.
    pub(crate) fn pointer_picture(&self) -> Option<&PointerPicture> {
        self.alone.as_ref()?.pointer.as_ref()
    }

    /// Whether the game waits because its window isn't in front.
    pub(crate) fn waits_for_its_window(&self) -> bool {
        self.is_away && self.when_away() == crate::window_settings::Away::Pauses
    }

    /// A frame of a game played on its own, filling `ui`.
    pub(crate) fn alone_frame(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) -> Going {
        self.keep_screen_fonts(ui.ctx());
        self.keep_drawing();
        self.keep_materials(ui.ctx(), gpu);
        self.keep_sounds();
        self.keep_rumbling(ui.input(|i| i.focused));
        let room = self.console_over(ui);
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
        if self.game.is_some() {
            self.game_view(&mut inside, gpu);
        } else {
            self.why_it_stopped(&mut inside);
        }
        self.mistakes_said(ui, room);
        // What this frame needed of them is made.
        self.open_sheets.borrow_mut().let_go();
        match &self.alone {
            Some(alone) if alone.quit => Going::Quit,
            Some(alone) if alone.mistakes == Some(Mistakes::Closes) && self.went_wrong() => {
                Going::Closes
            }
            _ => Going::On,
        }
    }

    /// Has the game play on behind other windows, unheard: it's only being
    /// tried.
    pub(crate) fn alone_is_tried(&mut self) {
        if let Some(alone) = &mut self.alone {
            alone.is_tried = true;
        }
    }

    pub(super) fn is_only_tried(&self) -> bool {
        self.alone.as_ref().is_some_and(|alone| alone.is_tried)
    }

    /// Whether the game's code has made a mistake.
    fn went_wrong(&self) -> bool {
        self.console.count(Level::Error) > 0
    }

    /// Says something went wrong, for a while after it did, where the game
    /// has it said.
    fn mistakes_said(&mut self, ui: &egui::Ui, room: egui::Rect) {
        const FOR: std::time::Duration = std::time::Duration::from_secs(5);
        let many = self.console.count(Level::Error);
        let Some(alone) = &mut self.alone else {
            return;
        };
        if alone.mistakes != Some(Mistakes::SaysSo) {
            return;
        }
        if many > alone.seen {
            alone.seen = many;
            alone.says_until = Some(std::time::Instant::now() + FOR);
        }
        if alone
            .says_until
            .is_none_or(|until| until < std::time::Instant::now())
        {
            return;
        }
        let words = "Something went wrong. It's written in the game's log.";
        let galley =
            ui.painter()
                .layout_no_wrap(words.to_string(), text::row(), colour::TEXT_PRIMARY);
        let size = galley.size() + egui::vec2(size::GAP, size::GAP) * 2.0;
        let corner = egui::pos2(room.center().x - size.x / 2.0, room.bottom() - size.y * 1.5);
        let place = egui::Rect::from_min_size(corner, size);
        ui.painter()
            .rect_filled(place, 4.0, egui::Color32::from_black_alpha(200));
        ui.painter().galley(
            corner + egui::vec2(size::GAP, size::GAP),
            galley,
            colour::TEXT_PRIMARY,
        );
    }

    /// The Console under a game being tested, once it's opened by the button
    /// in the corner; the room left for the game.
    fn console_over(&mut self, ui: &mut egui::Ui) -> egui::Rect {
        let whole = ui.max_rect();
        let Some(is_open) = self.alone.as_ref().and_then(|a| a.console) else {
            return whole;
        };
        let button = egui::Rect::from_min_size(
            whole.left_bottom() + egui::vec2(size::GAP, -size::ICON_BUTTON - size::GAP),
            egui::vec2(90.0, size::ICON_BUTTON),
        );
        let mut game = whole;
        if is_open {
            let (above, under) = whole.split_top_bottom_at_fraction(0.65);
            game = above;
            ui.painter().rect_filled(under, 0.0, colour::APP);
            let (_, list) = under.split_top_bottom_at_y(under.top() + size::GAP);
            self.console_panel(ui, list);
        }
        let place = if is_open {
            button.translate(egui::vec2(0.0, game.bottom() - whole.bottom()))
        } else {
            button
        };
        // Over the game, wherever it draws.
        let words = if is_open { "Hide console" } else { "Console" };
        let pressed = egui::Area::new(egui::Id::new("the console's button"))
            .fixed_pos(place.min)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| widgets::plain(ui, words).clicked())
            .inner;
        if pressed && let Some(alone) = &mut self.alone {
            alone.console = Some(!is_open);
        }
        game
    }

    /// What the game said since last asked: what kind of thing, and its
    /// words.
    pub(crate) fn heard(&mut self) -> Vec<(&'static str, String)> {
        let heard = self.console.take_heard();
        heard.into_iter().map(|(l, w)| (l.word(), w)).collect()
    }

    /// How the project has the game's window.
    pub(super) fn window_own(&self) -> Window {
        let graphics = self.graphics();
        Window {
            full_screen: self.project.as_ref().map(|p| p.file.window.starts.fills()),
            vertical_sync: Some(graphics.vsync != crate::graphics::Vsync::Off),
            most_frames: Some(graphics.most_frames),
            graphics: String::new(),
        }
    }

    /// How the player wants the game's window, where they've chosen and the
    /// project lets them: nothing is known while no game runs.
    pub(crate) fn window_chosen(&self) -> Option<Window> {
        let game = self.game.as_ref()?;
        Some(if self.graphics().players_choose {
            game.window_chosen()
        } else {
            Window::default()
        })
    }

    /// Whether the game holds the mouse in place and out of sight.
    pub(crate) fn holds_mouse(&self) -> bool {
        self.alone.as_ref().is_some_and(|a| a.holds_mouse)
    }

    /// Whether there's no editor round the game.
    pub(super) fn is_alone(&self) -> bool {
        self.alone.is_some()
    }

    /// Game code said `quit;`: a game on its own closes; in the editor
    /// it's as Stop.
    pub(super) fn game_quit(&mut self) {
        if let Some(alone) = &mut self.alone {
            alone.quit = true;
        } else {
            self.stop();
            let words = "The game quit, as its code asked: the level is back as it was";
            self.console.add(Level::Info, words);
            self.console.last_said = Some(words.to_string());
            self.message = Some(words.to_string());
        }
    }

    /// In the game's place once its code has stopped for good: why.
    fn why_it_stopped(&self, ui: &mut egui::Ui) {
        let room = ui.max_rect();
        ui.painter().rect_filled(room, 0.0, egui::Color32::BLACK);
        let wide = (room.width() - size::GAP * 8.0).clamp(1.0, 560.0);
        let place = egui::Rect::from_center_size(room.center(), egui::vec2(wide, room.height()));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(place));
        inside.add_space(room.height() * 0.35);
        let name = self.project.as_ref().map(|p| p.file.name.as_str());
        let title = format!("{} can't go on", name.unwrap_or("The game"));
        widgets::label(&mut inside, &title, text::page_title(), colour::TEXT_BODY);
        inside.add_space(size::GAP);
        // A finished game's player can do nothing with its code's mistake.
        let is_players = self.alone.as_ref().is_some_and(|a| a.mistakes.is_some());
        let why = if is_players {
            "Something went wrong. It's written in the game's log, which helps whoever made it."
        } else {
            self.console.last_said.as_deref().unwrap_or_default()
        };
        widgets::sentence(&mut inside, why);
    }
}

#[cfg(test)]
#[path = "alone_tests.rs"]
mod tests;
