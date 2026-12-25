//! Making a finished game of a project: what goes in it (`contents.rs`), and
//! writing it all.

mod contents;
mod making;

pub(crate) use making::make;

use crate::shipped::Mistakes;
use pack::{Made, Squeeze};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// How one of a project's exports is made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    /// What it's called among the project's exports.
    pub(crate) name: String,
    /// The folder it goes in, from the project's: empty for its name's in
    /// `exports`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) into: String,
    /// What the player starts, without `.exe`: empty for the game's name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) file_name: String,
    /// Whether it's for people helping to test the game.
    pub(crate) test: bool,
    /// Whether the code that runs often is made machine code as it loads.
    pub(crate) machine_code: bool,
    /// Whether a mistake in the log says its file and line.
    pub(crate) lines: bool,
    pub(crate) mistakes: Mistakes,
    /// Whether files beside the game are read over its own.
    pub(crate) players_add_files: bool,
    pub(crate) squeeze: Squeeze,
    /// Whether its files can't be opened with ordinary tools.
    pub(crate) locked: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: "Windows".to_string(),
            into: String::new(),
            file_name: String::new(),
            test: false,
            machine_code: true,
            lines: true,
            mistakes: Mistakes::PlaysOn,
            players_add_files: false,
            squeeze: Squeeze::Balanced,
            locked: false,
        }
    }
}

/// A project ready to be exported: checked, with nothing wrong in it.
pub(crate) struct Ready {
    pub(crate) project: crate::project::Project,
    pub(crate) library: crate::library::Library,
    pub(crate) input: crate::code::Input,
    pub(crate) checked: crate::code::Checked,
}

impl Ready {
    /// The project at `path`, read and checked with no window.
    pub(crate) fn open(path: &Path) -> Result<Self, String> {
        let (project, input) = crate::editor::Editor::project_and_code(path)?;
        Ok(Self::new(project, input))
    }

    /// `project`, its files read again and its code, as `input` has it,
    /// checked: the slow part, for a thread of its own.
    pub(crate) fn new(project: crate::project::Project, input: crate::code::Input) -> Self {
        // Nothing in a finished game is watched, or stopped at.
        let mut input = input;
        input.watch = false;
        input.names.stops = false;
        let checked = crate::code::check(&input);
        Self {
            library: crate::library::Library::open(&project.root),
            project,
            input,
            checked,
        }
    }
}

/// Writes the finished game's pack at `to`: its files that are as they were in
/// the pack `before` stay where they were in it.
pub(crate) fn write_pack(
    ready: &Ready,
    settings: &Settings,
    to: &Path,
    before: Option<&pack::Pack>,
) -> Result<Made, String> {
    let Ready {
        project,
        library,
        input,
        checked,
    } = ready;
    if let Some(mistake) = checked.mistakes.first() {
        return Err(format!(
            "its code has a mistake, in {}: {}",
            crate::code::mistake_place(mistake),
            mistake.words
        ));
    }
    let source = game::bridge::Source {
        first: (&checked.main.0, &checked.main.1),
        others: &checked.others,
        actions: &input.actions,
        tiles: &input.tiles,
        clips: &input.clips,
        names: &checked.names,
        tables: &checked.tables,
    };
    let made_before = settings.folder(project);
    let shipped: Vec<_> = library
        .entries()
        .iter()
        .filter(|entry| contents::is_shipped(entry.kind))
        // Nothing of a game made before.
        .filter(|entry| !library.full_path(entry).starts_with(&made_before))
        .collect();
    let beside = contents::beside(project, library, &shipped, checked, &source, settings)?;
    let files = in_order(&shipped, |entry| contents::file(library, entry, settings));
    let how = pack::How {
        // The same every time for a game, so what's the same stays the same.
        key: settings.locked.then(|| key_of(&project.file.name)),
        part: 0,
    };
    pack::write(to, beside.into_iter().map(Ok).chain(files), how, before)
}

/// A number that follows from the game's name.
fn key_of(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What `make` gives for each of `all`, in their order, made on as many
/// threads as the computer has: never more than a few ahead of what's taken.
fn in_order<'a, T: Sync, M: Send + 'a>(
    all: &'a [T],
    make: impl Fn(&T) -> M + Sync + 'a,
) -> impl Iterator<Item = M> + 'a {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    all.chunks(threads * 4).flat_map(move |some| {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let made: Vec<_> = some.iter().map(|_| std::sync::Mutex::new(None)).collect();
        std::thread::scope(|scope| {
            for _ in 0..threads.min(some.len()) {
                scope.spawn(|| {
                    loop {
                        let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let (Some(one), Some(place)) = (some.get(n), made.get(n)) else {
                            break;
                        };
                        let result = make(one);
                        if let Ok(mut place) = place.lock() {
                            *place = Some(result);
                        }
                    }
                });
            }
        });
        made.into_iter()
            .filter_map(|place| place.into_inner().ok().flatten())
            .collect::<Vec<_>>()
    })
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
