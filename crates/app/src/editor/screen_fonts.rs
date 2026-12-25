//! The project's fonts, for screens' words: each `.ttf` or `.otf` in the
//! project, by its name, given to the window as a family of its own, and
//! given again whenever one is added, removed or changed. A font the
//! window can't read is left out, said once in the Console. A font's bold
//! is the font beside it called `<Name>-Bold` (or `<Name> Bold`), if
//! there is one.

use super::Editor;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

/// The fonts given to the window, as the project had them then.
#[derive(Default)]
pub(crate) struct ScreenFonts {
    /// Each font's name, file and when it was last changed.
    seen: Vec<(String, PathBuf, Option<SystemTime>)>,
    /// The names of those the window has.
    names: Vec<String>,
    /// The names of those just given to it: it has them from its next frame,
    /// and words drawn in one before would stop the program.
    coming: Option<Vec<String>>,
    /// The Library's revision when `seen` was looked up.
    looked: Option<u64>,
}

impl ScreenFonts {
    /// The project's fonts the window has, by name, in order.
    pub(crate) fn names(&self) -> &[String] {
        &self.names
    }

    /// The family `name`'s words are drawn in, and its bold's: the editor's
    /// own for none, or one the window doesn't have.
    pub(crate) fn families(&self, name: &str) -> (egui::FontFamily, egui::FontFamily) {
        use crate::ui::theme::{project_family, text};
        if name.is_empty() || !self.names.iter().any(|n| n == name) {
            return (
                egui::FontFamily::Proportional,
                egui::FontFamily::Name(text::BOLD.into()),
            );
        }
        let bold = [format!("{name}-Bold"), format!("{name} Bold")]
            .into_iter()
            .find(|b| self.names.contains(b))
            .unwrap_or_else(|| name.to_string());
        (project_family(name), project_family(&bold))
    }
}

use eframe::egui;

/// The largest font's file read.
const MOST_FONT: usize = 64 << 20;

impl Editor {
    /// Gives the window the project's fonts again if they've changed since.
    pub(super) fn keep_screen_fonts(&mut self, ctx: &egui::Context) {
        if let Some(names) = self.screen_fonts.coming.take() {
            self.screen_fonts.names = names;
        }
        let Some(library) = &self.library else {
            return;
        };
        if self.screen_fonts.looked == Some(library.revision()) {
            return;
        }
        self.screen_fonts.looked = Some(library.revision());
        let seen: Vec<(String, PathBuf, Option<SystemTime>)> = library
            .entries()
            .iter()
            .filter(|e| e.kind == crate::library::Kind::Font)
            .map(|e| {
                let path = library.full_path(e);
                (e.stem().to_string(), path, e.modified)
            })
            .collect();
        if seen == self.screen_fonts.seen {
            return;
        }
        let mut fonts: Vec<(String, Arc<Vec<u8>>)> = Vec::new();
        let mut trouble = Vec::new();
        for (name, path, _) in &seen {
            if fonts.iter().any(|(n, _)| n == name) {
                continue;
            }
            match crate::files::read_bytes(path, MOST_FONT) {
                Ok(data) if crate::ui::theme::readable_font(&data) => {
                    fonts.push((name.clone(), Arc::new(data)));
                }
                Ok(_) => trouble.push(format!(
                    "The font {name} can't be read: it may be damaged, or not a font. Screens use the editor's own font in its place."
                )),
                Err(why) => trouble.push(format!("The font {name} can't be opened: {why}.")),
            }
        }
        crate::ui::theme::apply_fonts(ctx, &fonts);
        for words in trouble {
            self.console.add(super::console::Level::Warning, &words);
        }
        self.screen_fonts.seen = seen;
        self.screen_fonts.coming = Some(fonts.into_iter().map(|(n, _)| n).collect());
        ctx.request_repaint();
    }
}

#[cfg(test)]
#[path = "screen_fonts_tests.rs"]
mod tests;
