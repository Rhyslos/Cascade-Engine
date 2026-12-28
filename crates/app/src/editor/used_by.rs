//! The "Used by" card on a file's page: what in the project uses it, looked
//! for on a worker, and again only once the Library changed.

use crate::library::{Kind, Library};
use crate::ui::theme::colour;
use crate::ui::{fields, widgets};
use eframe::egui::Ui;
use std::sync::mpsc::{Receiver, channel};

/// What's known of what uses a file.
#[derive(Default)]
pub(super) struct UsedBy {
    /// Each file's name and place, once looked for.
    found: Option<Vec<(String, String)>>,
    looking: Option<Receiver<Vec<(String, String)>>>,
    /// The Library's revision it was looked for at.
    looked_at: Option<u64>,
}

impl UsedBy {
    /// Looks for what uses the file at `path`, called `name` in game code as
    /// one of `state` (`SoundFile`).
    pub(super) fn look(&mut self, library: &Library, path: &str, name: &str, state: &'static str) {
        if let Some(looking) = &self.looking
            && let Ok(found) = looking.try_recv()
        {
            self.found = Some(found);
            self.looking = None;
        }
        if self.looked_at == Some(library.revision()) || self.looking.is_some() {
            return;
        }
        self.looked_at = Some(library.revision());
        let name = super::code_cards::game_name(name).unwrap_or_default();
        let key = library
            .at(path)
            .and_then(|e| e.id)
            .map(|id| id.as_str().to_string())
            .unwrap_or_default();
        let files = text_files(library, path);
        let (send, looking) = channel();
        std::thread::spawn(move || {
            let _ = send.send(users(&files, state, &name, &key));
        });
        self.looking = Some(looking);
    }

    /// The card: a click on a file gives its place, to open it.
    pub(super) fn card(&self, ui: &mut Ui) -> Option<String> {
        let mut opened = None;
        fields::card(ui, "Used by", |ui| match &self.found {
            None => widgets::sentence(ui, "Looking…"),
            Some(used) if used.is_empty() => {
                widgets::sentence(ui, "Nothing yet.");
            }
            Some(used) => {
                for (name, path) in used {
                    if widgets::clickable_words(ui, name, colour::ACCENT)
                        .on_hover_text(path)
                        .clicked()
                    {
                        opened = Some(path.clone());
                    }
                }
            }
        });
        opened
    }
}

/// The files of `files` using what's called `name` in game code, as one of
/// `state`, whose key is `key`: each one's name and place.
pub(super) fn users(
    files: &[(String, std::path::PathBuf)],
    state: &str,
    name: &str,
    key: &str,
) -> Vec<(String, String)> {
    let code = format!("{state}.{name}");
    let quoted = format!("\"{name}\"");
    let word = state.trim_end_matches("File").to_lowercase();
    let named = |text: &str| {
        text.match_indices(&code).any(|(at, _)| {
            !text[at + code.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        }) || text
            .lines()
            .any(|l| l.contains(&quoted) && l.to_lowercase().contains(&word))
            || (!key.is_empty() && text.contains(key))
    };
    files
        .iter()
        .filter(|(_, full)| {
            crate::files::read_text(full, game::level::MAX_BYTES).is_ok_and(|t| named(&t))
        })
        .map(|(path, _)| {
            let file = path.rsplit('/').next().unwrap_or(path);
            let stem = file.split('.').next().unwrap_or(file);
            (stem.to_string(), path.clone())
        })
        .collect()
}

/// The project's files that can use another, but for the one at `path`:
/// each its place and where it is.
fn text_files(library: &Library, path: &str) -> Vec<(String, std::path::PathBuf)> {
    library
        .entries()
        .iter()
        .filter(|e| {
            e.path != path
                && (e.kind.is_code()
                    || e.model.is_some()
                    || e.kind.is_entity()
                    || matches!(
                        e.kind,
                        Kind::Level
                            | Kind::Screen
                            | Kind::Clips
                            | Kind::Conversation
                            | Kind::Moment
                            | Kind::Material
                            | Kind::States
                    ))
        })
        .map(|e| {
            let full = library.full_path(e);
            // How a model is, is beside its file.
            let own = e.model.is_some().then(|| library.beside(e));
            (e.path.clone(), own.unwrap_or(full))
        })
        .collect()
}
