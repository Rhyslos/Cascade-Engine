//! Making a finished game of a project: what goes in it (`contents.rs`), and
//! writing it all.

mod contents;
mod guess;
mod making;
mod pictures;
mod program;
mod report;
mod settings;
mod trying;
mod uses;

pub(crate) use contents::has_notices;
pub(crate) use guess::{Guess, Sizes};
pub(crate) use making::{Done, Watch, With, make};
pub(crate) use report::{Good, Line, count};
pub(crate) use settings::{KeptAs, MOST_SPLIT, MadeAs, OwnAbout, Quality, Settings, Then};

use crate::library::{Entry, Kind};
use pack::Stored;
use std::path::Path;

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

/// What goes in a finished game, chosen.
struct Chosen<'a> {
    /// The project's files in it.
    files: Vec<&'a Entry>,
    /// Its pictures, each with a number the same for those seen in the same
    /// levels.
    pictures: Vec<(&'a Entry, u64)>,
    /// Its pictures that go in as they are: a model's.
    whole: Vec<&'a Entry>,
    /// The files left out as nothing uses them.
    unused: Vec<String>,
}

/// What came of writing a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Written {
    pub(crate) pack: pack::Made,
    pub(crate) pictures: pictures::Made,
    /// The kinds of the files that went in.
    pub(crate) kinds: Vec<Kind>,
    /// The files left out as nothing uses them, by their places.
    pub(crate) unused: Vec<String>,
}

impl Ready {
    /// The files that go in as `settings` say: or why none can.
    fn chosen(&self, settings: &Settings) -> Result<Chosen<'_>, String> {
        let entries = self.library.entries();
        let made_before = settings.folder(&self.project);
        let is_all = settings.levels.is_empty();
        let levels: Vec<usize> = (0..entries.len())
            .filter(|n| entries[*n].kind == Kind::Level)
            .filter(|n| is_all || settings::is_in(&entries[*n].path, &settings.levels))
            .collect();
        let first = &self.project.file.main;
        if !levels.iter().any(|n| entries[*n].path == *first) {
            return Err(format!(
                "its first level, {first}, isn't among the levels in it"
            ));
        }
        let main = self.project.file.languages().first().cloned();
        let uses = uses::Uses::of(&self.project, &self.library);
        let needed = uses.needed(&levels, entries);
        let seen_with = uses.seen_with(&levels, entries);
        let by_models = uses.by_models(entries);
        let mut chosen = Chosen {
            files: Vec::new(),
            pictures: Vec::new(),
            whole: Vec::new(),
            unused: Vec::new(),
        };
        for (n, entry) in entries.iter().enumerate() {
            let is_level = entry.kind == Kind::Level;
            let is_out = !contents::is_shipped(entry.kind)
                || (entry.kind == Kind::ModelPart && !needed[n])
                || (is_level && !levels.contains(&n))
                || self.library.full_path(entry).starts_with(&made_before)
                || settings::is_in(&entry.path, &settings.never)
                || (entry.kind == Kind::Lines
                    && !settings.has_language(entry.stem(), main.as_deref()));
            if is_out {
                continue;
            }
            let is_kept = needed[n] || settings::is_in(&entry.path, &settings.always);
            if !is_kept && settings.leave_out_unused {
                chosen.unused.push(entry.path.clone());
                continue;
            }
            chosen.files.push(entry);
            if entry.kind == Kind::Picture {
                if by_models[n] {
                    chosen.whole.push(entry);
                } else {
                    chosen.pictures.push((entry, seen_with[n]));
                }
            }
        }
        Ok(chosen)
    }
}

impl Ready {
    /// The first mistake in its code, if there's one.
    fn mistake(&self) -> Option<String> {
        let mistake = self.checked.mistakes.first()?;
        Some(format!(
            "its code has a mistake, in {}: {}",
            crate::code::mistake_place(mistake),
            mistake.words
        ))
    }

    /// What's in its pack beside the project's files `chosen`.
    fn beside(&self, chosen: &Chosen<'_>, settings: &Settings) -> Result<Vec<Stored>, String> {
        let (input, checked) = (&self.input, &self.checked);
        let source = game::bridge::Source {
            first: (&checked.main.0, &checked.main.1),
            others: &checked.others,
            actions: &input.actions,
            tiles: &input.tiles,
            clips: &input.clips,
            names: &checked.names,
            tables: &checked.tables,
        };
        contents::beside(
            &self.project,
            &self.library,
            &chosen.files,
            checked,
            &source,
            settings,
        )
    }
}

/// Writes the finished game's pack at `to`: its files that are as they were in
/// the pack `before` stay where they were in it. `goes_on` is told how many of
/// the files are in, of how many, and whether to go on is its answer.
pub(crate) fn write_pack(
    ready: &Ready,
    settings: &Settings,
    to: &Path,
    before: Option<&pack::Pack>,
    goes_on: &dyn Fn(usize, usize) -> bool,
) -> Result<Written, String> {
    if let Some(mistake) = ready.mistake() {
        return Err(mistake);
    }
    let library = &ready.library;
    let chosen = ready.chosen(settings)?;
    let how = pack::How {
        // The same every time for a game, so what's the same stays the same.
        key: settings.locked.then(|| key_of(&ready.project.file.name)),
        part: u64::from(settings.split) << 20,
    };
    let mut writer = pack::Writer::new(to, how)?;
    let (all, mut in_it) = (chosen.files.len(), 0);
    let mut go_on = || {
        in_it += 1;
        match goes_on(in_it.min(all), all) {
            true => Ok(()),
            false => Err("it was stopped".to_string()),
        }
    };
    for stored in ready.beside(&chosen, settings)? {
        writer.add(stored)?;
    }
    let others: Vec<&Entry> = chosen
        .files
        .iter()
        .copied()
        .filter(|entry| entry.kind != Kind::Picture)
        .chain(chosen.whole.iter().copied())
        .collect();
    let file = |entry: &&Entry| contents::file(library, entry, settings);
    for stored in in_order(&others, file) {
        go_on()?;
        writer.add(stored?)?;
    }
    let mut add = |stored: Stored| {
        go_on()?;
        writer.add(stored)
    };
    let pictures = pictures::make(
        library,
        &chosen.pictures,
        &settings.pictures,
        &ready.project.file.palettes,
        settings.squeeze,
        &mut add,
    )?;
    Ok(Written {
        pack: writer.finish(before.filter(|_| settings.small_updates))?,
        pictures,
        kinds: chosen.files.iter().map(|entry| entry.kind).collect(),
        unused: chosen.unused,
    })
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
