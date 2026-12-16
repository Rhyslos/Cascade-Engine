//! The code page: a saved entity's built-in code, game code kept inside its
//! `.entity` file rather than a `.cas` file of its own, shared by every copy
//! of it. It opens on a tab of its own (from + Code's New built-in code, a
//! card's Open code, or a problem in it), and every change is written into
//! the file at once, the rest of the file kept as it is; the game's code is
//! checked again as it changes, and the mistakes in it are listed under it.

use super::Editor;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use eframe::egui::{self, Rect};
use game::world::EntityId;

/// The built-in code open on the code page.
pub(super) struct CodePage {
    /// The saved entity file's place in the Library.
    pub(super) file: String,
    pub(super) text: String,
    /// Why the last change couldn't be written, if it couldn't.
    why: Option<String>,
}

impl CodePage {
    /// Its tab's name: the file's, with what it is.
    pub(super) fn name(&self) -> String {
        let file = self.file.rsplit('/').next().unwrap_or(&self.file);
        format!("{file} · code")
    }
}

impl Editor {
    /// Opens the built-in code of the saved entity file at `file` (its
    /// place in the Library) on the code page, in front.
    pub(super) fn open_built_in(&mut self, file: &str) {
        let Some(library) = &self.library else {
            return;
        };
        let full = library.root().join(file);
        let read = crate::files::read_text(&full, game::level::MAX_BYTES)
            .and_then(|text| game::level::built_in(&text).map_err(|e| e.0));
        match read {
            Ok(text) => {
                self.code_page = Some(CodePage {
                    file: file.to_string(),
                    text: text.unwrap_or_default(),
                    why: None,
                });
                self.bring_code_forward();
            }
            Err(why) => self.message = Some(format!("Couldn't open {file}'s code: {why}")),
        }
    }

    /// Puts the code page in front of every other page.
    pub(super) fn bring_code_forward(&mut self) {
        self.front_clips = false;
        self.front_game = false;
        self.front_skeleton = false;
        self.front_settings = false;
        self.front_screen = false;
        self.front_translations = false;
        self.front_conversation = false;
        self.front_table = None;
        self.front_code = true;
    }

    /// Gives the saved entity open in front built-in code, for + Code on
    /// its top entity `id`: a module named after the file, written into it,
    /// put on `id` and opened on the code page. A file with code already
    /// opens it.
    pub(super) fn make_built_in(&mut self, id: EntityId) {
        let Some(file) = self.open_entity_file() else {
            self.message =
                Some("Save the entity first: its built-in code is kept in its file.".to_string());
            return;
        };
        let Some(library) = &self.library else {
            return;
        };
        let full = library.root().join(&file);
        let on_disk = crate::files::read_text(&full, game::level::MAX_BYTES).and_then(|text| {
            let code = game::level::built_in(&text).map_err(|e| e.0)?;
            let world = game::level::read(&text).map_err(|e| e.0)?;
            Ok((world, code))
        });
        let (world, code) = match on_disk {
            Ok(read) => read,
            Err(why) => {
                self.message = Some(format!("Couldn't read {file}: {why}"));
                return;
            }
        };
        let stem = file
            .rsplit('/')
            .next()
            .unwrap_or(&file)
            .trim_end_matches(".entity");
        let module = crate::code::module_name(stem);
        if code.is_none() {
            let text = crate::code::starter(&module, false);
            if let Err(why) = crate::level_file::save_with_built_in(&full, &world, Some(&text)) {
                self.message = Some(format!("Couldn't write {file}'s code: {why}"));
                return;
            }
            if let Some(library) = &mut self.library {
                library.rescan();
            }
        }
        if !self
            .world
            .get(id)
            .is_some_and(|e| e.code.iter().any(|c| c.module == module))
        {
            self.add_component(id, &module);
        }
        self.open_built_in(&file);
    }

    /// The saved entity file open in front, by its place in the Library,
    /// if it's one there.
    pub(super) fn open_entity_file(&self) -> Option<String> {
        if !self.entity_file {
            return None;
        }
        let library = self.library.as_ref()?;
        let path = self.path.as_ref()?;
        let inside = path.strip_prefix(library.root()).ok()?;
        Some(inside.to_string_lossy().replace('\\', "/"))
    }

    /// Writes the code page's text into its file, keeping the rest of it.
    fn write_built_in(&mut self) {
        let Some(page) = &mut self.code_page else {
            return;
        };
        let Some(library) = &mut self.library else {
            return;
        };
        let full = library.root().join(&page.file);
        let written = crate::files::read_text(&full, game::level::MAX_BYTES)
            .and_then(|text| game::level::read(&text).map_err(|e| e.0))
            .and_then(|world| {
                let code = (!page.text.trim().is_empty()).then_some(page.text.as_str());
                crate::level_file::save_with_built_in(&full, &world, code)
            });
        page.why = written.err();
        library.rescan();
    }

    /// The code page: its file and what it is at the top, the code to type
    /// in filling the room, and its mistakes under it, each with its line.
    pub(super) fn code_page_view(&mut self, ui: &mut egui::Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let shown = self
            .code_page
            .as_ref()
            .and_then(|p| game::code::built_in_name(&p.file))
            .map(|n| format!("{n}.cas"));
        let mistakes: Vec<(usize, String)> = self
            .code
            .last
            .as_ref()
            .map(|c| {
                c.mistakes
                    .iter()
                    .filter(|m| Some(&m.file) == shown.as_ref())
                    .map(|m| (m.line, m.words.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let Some(page) = &mut self.code_page else {
            return;
        };
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::ROW_PAD)));
        let ui = &mut inside;
        widgets::page_head(
            ui,
            &page.file,
            "Built-in code: kept inside the saved entity's file, shared by every copy of it",
            |_| {},
        );
        ui.add_space(size::ROW_GAP);
        let under = if mistakes.is_empty() && page.why.is_none() {
            0.0
        } else {
            size::PROBLEM_ROW_H * (mistakes.len().min(4) as f32 + 1.0)
        };
        let height = (ui.available_height() - under - 2.0 * size::FIELD_PAD).max(80.0);
        let typed = fields::code_area(ui, "Built-in code", &mut page.text, height);
        if let Some(why) = &page.why {
            fields::tip_line_in(ui, &format!("Couldn't save it: {why}"), colour::ERROR);
        }
        let mut go_to_line = None;
        for (line, words) in &mistakes {
            let (_, row) = crate::ui::frame::message_row(
                ui,
                size::PROBLEM_ROW_H,
                Some((Icon::Error, colour::ERROR)),
                &format!("Line {line}: {words}"),
                "",
                false,
            );
            if row.clicked() {
                go_to_line = Some(*line);
            }
        }
        if let Some(line) = go_to_line {
            put_cursor_on_line(ui.ctx(), &typed, &page.text, line);
        }
        if typed.changed() {
            self.write_built_in();
        }
    }
}

/// Puts the code box's cursor at the start of line `line` (counted from 1).
fn put_cursor_on_line(ctx: &egui::Context, typed: &egui::Response, text: &str, line: usize) {
    let at: usize = text
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(|l| l.chars().count())
        .sum();
    if let Some(mut state) = egui::TextEdit::load_state(ctx, typed.id) {
        let cursor = egui::text::CCursor::new(at);
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
        state.store(ctx, typed.id);
        ctx.memory_mut(|m| m.request_focus(typed.id));
    }
}

#[cfg(test)]
#[path = "code_page_tests.rs"]
mod tests;
