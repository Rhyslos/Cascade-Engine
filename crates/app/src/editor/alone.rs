//! A game with nothing of the editor round it: what the player
//! (`player.rs`) opens and draws. It's played by the same code as Play in
//! the editor, so it plays the same.

use super::Editor;
use super::console::Level;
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
    /// Whether its code asked to quit.
    quit: bool,
}

/// How a game played on its own is getting on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Going {
    /// It plays on.
    On,
    /// It quit.
    Quit,
}

impl Editor {
    /// Opens the project at `path` to be played on its own, from `level`
    /// (its place in the project) or its first, its saves in `saves`.
    pub(crate) fn alone(
        gpu: &egui_wgpu::RenderState,
        path: &Path,
        level: Option<&str>,
        saves: Option<PathBuf>,
    ) -> Result<Self, String> {
        let mut game = Self::new(gpu)?;
        game.open_alone_with(path, level, saves)?;
        Ok(game)
    }

    /// As [`Editor::alone`], on an editor just made.
    pub(super) fn open_alone_with(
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
        if !first.is_file() {
            return Err(format!(
                "its level {} isn't there",
                first.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
        if level.is_some() {
            self.open(first, false);
        }
        self.console.echo();
        self.alone = Some(Alone { saves, quit: false });
        self.play();
        Ok(())
    }

    /// A frame of a game played on its own, filling `ui`.
    pub(crate) fn alone_frame(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) -> Going {
        self.keep_screen_fonts(ui.ctx());
        self.keep_drawing();
        self.keep_sounds();
        if self.game.is_some() {
            self.game_view(ui, gpu);
        } else {
            self.why_it_stopped(ui);
        }
        match &self.alone {
            Some(alone) if alone.quit => Going::Quit,
            _ => Going::On,
        }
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
            full_screen: self.project.as_ref().map(|p| p.file.game.full_screen),
            vertical_sync: Some(graphics.vsync != crate::graphics::Vsync::Off),
            most_frames: Some(graphics.most_frames),
            graphics: String::new(),
        }
    }

    /// How the player wants the game's window, where they've chosen and the
    /// project lets them.
    pub(crate) fn window_chosen(&self) -> Window {
        match &self.game {
            Some(game) if self.graphics().players_choose => game.window_chosen(),
            _ => Window::default(),
        }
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
        widgets::sentence(
            &mut inside,
            self.console.last_said.as_deref().unwrap_or_default(),
        );
    }
}

#[cfg(test)]
#[path = "alone_tests.rs"]
mod tests;
