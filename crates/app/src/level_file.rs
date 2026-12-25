//! Level files on disk: reading and saving them, and the system's Open and
//! Save windows, shown on a thread of their own so the editor keeps
//! drawing while one is open.

use game::World;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// The extension of level files.
pub(crate) const EXTENSION: &str = "clevel";

/// The extension of saved entity files: a level holding one entity at the
/// top, its children under it.
pub(crate) const ENTITY_EXTENSION: &str = "centity";
/// A sprite's file ending: a saved entity made to show one picture, written
/// as any saved entity is.
pub(crate) const SPRITE_EXTENSION: &str = "csprite";

/// Whether `path` is a saved entity's file: an entity's or a sprite's.
pub(crate) fn is_entity_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        e.eq_ignore_ascii_case(ENTITY_EXTENSION) || e.eq_ignore_ascii_case(SPRITE_EXTENSION)
    })
}

/// What a file window was opened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Opening a level.
    Open,
    /// Saving the level under a name.
    Save,
    /// Choosing a folder for the Library.
    Folder,
    /// Choosing the folder a finished game goes in.
    ExportFolder,
    /// Choosing the certificate a finished game is signed with.
    Certificate,
}

/// The Open, Save or folder window, while one is open.
#[derive(Debug, Default)]
pub(crate) struct FileWindow {
    open: Option<(Purpose, Receiver<Answer>)>,
    /// Whether the last window answered at once with nothing: the
    /// computer showed no window at all (none to show, here).
    never_shown: bool,
}

/// A window's answer: the place chosen, if one was, and whether the
/// window was never shown.
type Answer = (Option<PathBuf>, bool);

/// An answer this quick, with nothing chosen, means no window was shown:
/// nobody closes a window that fast.
const TOO_QUICK: std::time::Duration = std::time::Duration::from_millis(400);

impl FileWindow {
    /// Shows the system's Open or Save window, suggesting `name` to save
    /// as. The choice comes back from [`Self::chosen`]. Nothing happens if
    /// one is open already.
    pub(crate) fn ask(&mut self, purpose: Purpose, name: &str, extension: &'static str) {
        if self.open.is_some() {
            return;
        }
        let (sender, receiver) = channel();
        let name = format!("{name}.{extension}");
        std::thread::spawn(move || {
            let asked = std::time::Instant::now();
            let saving_entity = extension == ENTITY_EXTENSION || extension == SPRITE_EXTENSION;
            let window = if purpose == Purpose::Open {
                rfd::FileDialog::new().add_filter(
                    "Level or entity",
                    &[EXTENSION, ENTITY_EXTENSION, SPRITE_EXTENSION],
                )
            } else if saving_entity {
                rfd::FileDialog::new().add_filter("Entity", &[extension])
            } else {
                rfd::FileDialog::new().add_filter("Level", &[EXTENSION])
            };
            let choice = match purpose {
                Purpose::Open => window.set_title("Open a level or entity").pick_file(),
                Purpose::Save => window
                    .set_title(if saving_entity {
                        "Save entity"
                    } else {
                        "Save level"
                    })
                    .set_file_name(name)
                    .save_file(),
                Purpose::Folder => rfd::FileDialog::new()
                    .set_title("Choose a folder for the Library")
                    .pick_folder(),
                Purpose::ExportFolder => rfd::FileDialog::new()
                    .set_title("Choose the folder the game goes in")
                    .pick_folder(),
                Purpose::Certificate => rfd::FileDialog::new()
                    .add_filter("Certificate", &["pfx", "p12"])
                    .set_title("Choose a certificate")
                    .pick_file(),
            };
            let unseen = choice.is_none() && asked.elapsed() < TOO_QUICK;
            let _ = sender.send((choice, unseen));
        });
        self.open = Some((purpose, receiver));
    }

    /// Whether the last window never showed (the computer has none to
    /// show), rather than being closed: worth saying, and another way.
    pub(crate) fn never_shown(&self) -> bool {
        self.never_shown
    }

    /// The file chosen, and what for, once the window closes: `None` as the
    /// file if it was cancelled.
    pub(crate) fn chosen(&mut self) -> Option<(Purpose, Option<PathBuf>)> {
        let (purpose, receiver) = self.open.as_ref()?;
        let purpose = *purpose;
        let (choice, unseen) = match receiver.try_recv() {
            Ok(answer) => answer,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            // The window's thread ended without an answer.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => (None, true),
        };
        self.never_shown = unseen;
        self.open = None;
        let choice = choice.map(|path| match purpose {
            Purpose::Save => with_extension(&path),
            _ => path,
        });
        Some((purpose, choice))
    }
}

/// `path` ending in `.clevel`, unless it's a saved entity's file already.
pub(crate) fn with_extension(path: &Path) -> PathBuf {
    let has = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
        || is_entity_file(path);
    if has {
        path.to_path_buf()
    } else {
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".{EXTENSION}"));
        PathBuf::from(name)
    }
}

/// The level in the file at `path`, or why it can't be opened.
pub(crate) fn read(path: &Path) -> Result<World, String> {
    let text = crate::files::read_text(path, game::level::MAX_BYTES)?;
    game::level::read(&text).map_err(|e| e.to_string())
}

/// Saves `world` to `path`: written beside it first, then swapped in, so a
/// save cut short never leaves half a level.
pub(crate) fn save(path: &Path, world: &World) -> Result<(), String> {
    // A saved entity's built-in code is the code page's: kept as it is.
    let built_in = is_entity_file(path)
        .then(|| std::fs::read_to_string(path).ok())
        .flatten()
        .and_then(|text| game::level::built_in(&text).ok().flatten());
    save_with_built_in(path, world, built_in.as_deref())
}

/// Saves `world` at `path` with the built-in code `built_in` (a saved
/// entity's), written to a file beside it first and moved into place, so a
/// crash never leaves half a file.
pub(crate) fn save_with_built_in(
    path: &Path,
    world: &World,
    built_in: Option<&str>,
) -> Result<(), String> {
    let text = game::level::write_with_built_in(world, built_in).map_err(|e| e.0)?;
    crate::files::write_whole(path, text).map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "level_file_tests.rs"]
mod tests;
