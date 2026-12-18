//! The code page: game code, typed in the editor. It shows a project's
//! `.cas` file (from the Library, + Code's New code file, a card's Open
//! code, or a problem in it), or a saved entity's built-in code, kept inside
//! its `.centity` file and shared by every copy of it. It opens on a tab of
//! its own, and every change is written into the file at once (for built-in
//! code, the rest of the entity's file kept as it is); the game's code is
//! checked again as it changes, and the mistakes in it are listed under it.
//! Open elsewhere hands a `.cas` file to the computer's own program for it,
//! for anyone who'd rather write code there.

use super::Editor;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use eframe::egui::{self, Rect};
use game::world::EntityId;

/// The code open on the code page.
pub(super) struct CodePage {
    /// Whether it has changes not saved yet (Ctrl + S saves them).
    pub(super) unsaved: bool,
    /// The file's place in the Library: a `.cas` file, or the saved entity
    /// file whose built-in code it is.
    pub(super) file: String,
    pub(super) text: String,
    /// Why the last change couldn't be written, if it couldn't.
    why: Option<String>,
}

impl CodePage {
    /// Its tab's name: the file's, with what it is for built-in code.
    pub(super) fn name(&self) -> String {
        let file = self.file.rsplit('/').next().unwrap_or(&self.file);
        if self.built_in() {
            format!("{file} · code")
        } else {
            file.to_string()
        }
    }

    /// Whether it's a saved entity's built-in code, not a `.cas` file.
    pub(super) fn built_in(&self) -> bool {
        self.file.ends_with(".centity")
    }

    /// The file its mistakes name: the `.cas` file, or the name Cas gives
    /// built-in code.
    fn shown(&self) -> Option<String> {
        if self.built_in() {
            game::code::built_in_name(&self.file).map(|n| format!("{n}.cas"))
        } else {
            Some(self.file.clone())
        }
    }
}

impl Editor {
    /// Opens the built-in code of the saved entity file at `file` (its
    /// place in the Library) on the code page, in front.
    pub(super) fn open_built_in(&mut self, file: &str) {
        if self.code_page.as_ref().is_some_and(|p| p.unsaved) {
            self.keep_unsaved_page(super::doc_tabs::DocTab::Code, file);
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let full = library.root().join(file);
        let read = crate::files::read_text(&full, game::level::MAX_BYTES)
            .and_then(|text| game::level::built_in(&text).map_err(|e| e.0));
        match read {
            Ok(text) => {
                self.code_page = Some(CodePage {
                    unsaved: false,
                    file: file.to_string(),
                    text: text.unwrap_or_default(),
                    why: None,
                });
                self.bring_code_forward();
            }
            Err(why) => self.message = Some(format!("Couldn't open {file}'s code: {why}")),
        }
    }

    /// Opens the project's `.cas` file at `file` (its place in the Library)
    /// on the code page, in front.
    pub(super) fn open_code_file(&mut self, file: &str) {
        if self.code_page.as_ref().is_some_and(|p| p.unsaved) {
            self.keep_unsaved_page(super::doc_tabs::DocTab::Code, file);
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let full = library.root().join(file);
        match crate::files::read_text(&full, MOST_CODE) {
            Ok(text) => {
                self.code_page = Some(CodePage {
                    unsaved: false,
                    file: file.to_string(),
                    text,
                    why: None,
                });
                self.bring_code_forward();
            }
            Err(why) => self.message = Some(format!("Couldn't open {file}: {why}")),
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
            .trim_end_matches(".centity");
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

    /// Saves the code page's text; whether it's saved.
    pub(super) fn save_code(&mut self) -> bool {
        self.write_built_in();
        let Some(page) = &mut self.code_page else {
            return false;
        };
        if page.why.is_none() {
            page.unsaved = false;
        }
        page.why.is_none()
    }

    /// Writes the code page's text into its file: a `.cas` file whole, or
    /// built-in code into its entity's file, keeping the rest of it.
    fn write_built_in(&mut self) {
        let Some(page) = &mut self.code_page else {
            return;
        };
        let Some(library) = &mut self.library else {
            return;
        };
        let full = library.root().join(&page.file);
        if !page.built_in() {
            page.why = write_whole(&full, &page.text).err();
            library.rescan();
            return;
        }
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
        let shown = self.code_page.as_ref().and_then(CodePage::shown);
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
        let built_in = page.built_in();
        let mut elsewhere = false;
        widgets::page_head(
            ui,
            &page.file,
            if built_in {
                "Built-in code: kept inside the saved entity's file, shared by every copy of it"
            } else {
                "Game code: kept as you type, and checked as it changes"
            },
            |ui| {
                if !built_in
                    && widgets::plain(ui, "Open elsewhere")
                        .on_hover_text("Open the file in the computer's own program for .cas files")
                        .clicked()
                {
                    elsewhere = true;
                }
            },
        );
        ui.add_space(size::ROW_GAP);
        let under = if mistakes.is_empty() && page.why.is_none() {
            0.0
        } else {
            size::PROBLEM_ROW_H * (mistakes.len().min(4) as f32 + 1.0)
        };
        let height = (ui.available_height() - under - 2.0 * size::FIELD_PAD).max(80.0);
        let typed = fields::code_area(
            ui,
            if built_in { "Built-in code" } else { "Code" },
            &mut page.text,
            height,
        );
        if let Some(why) = &page.why {
            fields::tip_line_in(ui, &format!("Couldn't save it: {why}"), colour::ERROR);
        }
        let mut go_to_line = None;
        for (line, words) in &mistakes {
            let (_, row) = crate::ui::frame::wrapped_message_row(
                ui,
                size::PROBLEM_ROW_H,
                Some((Icon::Error, colour::ERROR)),
                &format!("Line {line}: {words}"),
                "",
            );
            if row.clicked() {
                go_to_line = Some(*line);
            }
        }
        if let Some(line) = go_to_line {
            put_cursor_on_line(ui.ctx(), &typed, &page.text, line);
        }
        let file = page.file.clone();
        if typed.changed() {
            page.unsaved = true;
        }
        if elsewhere {
            self.open_code_elsewhere(&file);
        }
    }
}

/// The biggest `.cas` file the code page opens.
const MOST_CODE: usize = 4 << 20;

/// Writes `text` as the whole of the file at `path`, by way of a file
/// beside it, so a file half written is never left.
fn write_whole(path: &std::path::Path, text: &str) -> Result<(), String> {
    let beside = path.with_extension("cas.saving");
    std::fs::write(&beside, text)
        .and_then(|()| std::fs::rename(&beside, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&beside);
            e.to_string()
        })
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
