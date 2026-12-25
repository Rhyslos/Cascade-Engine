//! The code page: game code, typed in the editor. It shows a project's
//! `.cas` file (from the Library, + Code's New code file, a card's Open
//! code, or a problem in it), or a saved entity's built-in code, kept inside
//! its `.centity` file and shared by every copy of it. It opens on a tab of
//! its own, and Ctrl + S writes it into the file (for built-in code, the
//! rest of the entity's file kept as it is); the game's code is checked
//! again then, and the mistakes in it are listed under it.
//! Open elsewhere hands a `.cas` file to the computer's own program for it,
//! for anyone who'd rather write code there.

use super::Editor;
use super::doc_tabs::Front;
use crate::ui::code_lines::code_lines;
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
            shown_name(&self.file)
        } else {
            Some(self.file.clone())
        }
    }
}

/// What mistakes call the code in the file at `path`: a `.cas` file, or the
/// name Cas gives a saved entity's built-in code.
pub(super) fn shown_name(path: &str) -> Option<String> {
    match path.ends_with(".cas") {
        true => Some(path.to_string()),
        false => game::code::built_in_name(path).map(|n| format!("{n}.cas")),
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
        self.in_front = Front::Code;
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
            page.why = crate::files::write_whole(&full, &page.text)
                .err()
                .map(|e| e.to_string());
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
        let marks = match (&self.code_page, &shown) {
            (Some(page), Some(shown)) => {
                let text = page.text.clone();
                self.line_marks(shown, &text)
            }
            _ => crate::ui::code_lines::Marks::default(),
        };
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area.shrink(size::ROW_PAD)));
        let ui = &mut inside;
        let go = self.stopped_bar(ui);
        if self.stops.now.is_some() {
            ui.add_space(size::ROW_GAP);
        }
        let Some(page) = &mut self.code_page else {
            return;
        };
        let before = page.text.clone();
        let built_in = page.built_in();
        let mut elsewhere = false;
        widgets::page_head(
            ui,
            &page.file,
            if built_in {
                "Built-in code: kept in the saved entity's file, for every copy of it. Ctrl + S saves it"
            } else {
                "Game code: Ctrl + S saves it, then its mistakes are listed under it"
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
        let lined = code_lines(
            ui,
            if built_in { "Built-in code" } else { "Code" },
            &mut page.text,
            height,
            &marks,
        );
        let typed = lined.typed;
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
            if let Some(shown) = &shown {
                self.stops.follow(shown, &before, &page.text);
            }
        }
        if let (Some(line), Some(shown)) = (lined.clicked, &shown) {
            let code = before.lines().nth(line - 1).unwrap_or_default();
            self.toggle_stop(shown, line, code);
        }
        if let Some(go) = go {
            self.go_on(go);
        }
        if elsewhere {
            self.open_code_elsewhere(&file);
        }
    }
}

/// The biggest `.cas` file the code page opens.
const MOST_CODE: usize = 4 << 20;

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
