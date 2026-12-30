//! Which of a project's files its finished game needs: each found by the IDs,
//! places and names in the files that use it. When in doubt a file goes in:
//! one that's named by a word anywhere in the code counts as used.

use crate::library::{Entry, Kind, Library};
use crate::project::Project;
use std::collections::{HashMap, HashSet};

/// What each of a project's files uses of the others.
pub(crate) struct Uses {
    /// By each file's number among the Library's entries: the numbers of
    /// those it uses.
    of: Vec<Vec<usize>>,
    /// Those the game has whatever its levels have: named by its project
    /// file, its code, its flows and its tables.
    always: Vec<usize>,
}

/// How a file says what it uses.
#[derive(Clone, Copy, PartialEq)]
enum Says {
    /// By IDs, places and names, each in quotes: but for what the things in
    /// it are called.
    Data,
    /// By names too, of any kind: code, and what has lines of it.
    Code,
}

/// The places in the Library of the files the model `entry` needs beside it.
fn of_model(library: &Library, entry: &Entry) -> Vec<String> {
    let folder = entry.path.rsplit_once('/').map(|(folder, _)| folder);
    let at = |name: &str| match folder {
        Some(folder) => format!("{folder}/{name}"),
        None => name.to_string(),
    };
    let needs = crate::model_needs::of(&library.full_path(entry));
    needs.iter().map(|name| at(name)).collect()
}

fn says(kind: Kind) -> Option<Says> {
    match kind {
        Kind::Level
        | Kind::Entity
        | Kind::Sprite
        | Kind::Clips
        | Kind::TileMap
        | Kind::Skeleton
        | Kind::Effect
        | Kind::Moment
        | Kind::Material
        | Kind::Look
        | Kind::States
        | Kind::MadeSound
        | Kind::Sheet => Some(Says::Data),
        Kind::Code | Kind::Flow | Kind::Table | Kind::Screen | Kind::Conversation | Kind::Lines => {
            Some(Says::Code)
        }
        // A model's own are found apart.
        Kind::Model | Kind::ModelPart => None,
        Kind::Picture | Kind::Sound | Kind::Font | Kind::Folder | Kind::Project | Kind::Other => {
            None
        }
    }
}

/// The files of `library`, by how they're named.
struct Named<'a> {
    ids: HashMap<&'a str, usize>,
    places: HashMap<&'a str, usize>,
    /// By their places in small letters, for what's found so on a disk.
    small: HashMap<String, usize>,
    /// As code names them (`IronSword`), and as they're called.
    names: HashMap<String, Vec<usize>>,
    /// Names that aren't one word, to be looked for whole.
    long: Vec<(&'a str, usize)>,
}

impl<'a> Named<'a> {
    fn of(entries: &'a [Entry]) -> Self {
        let mut named = Self {
            ids: HashMap::new(),
            places: HashMap::new(),
            small: HashMap::new(),
            names: HashMap::new(),
            long: Vec::new(),
        };
        for (n, entry) in entries.iter().enumerate() {
            if entry.kind == Kind::Folder {
                continue;
            }
            if let Some(id) = &entry.id {
                named.ids.insert(id.as_str(), n);
            }
            named.places.insert(&entry.path, n);
            named.small.insert(entry.path.to_lowercase(), n);
            let stem = entry.stem();
            let mut names = vec![stem.to_string()];
            names.extend(crate::editor::game_name(stem));
            names.dedup();
            for name in names {
                named.names.entry(name).or_default().push(n);
            }
            if stem.contains(|c: char| !is_word(c)) {
                named.long.push((stem, n));
            }
        }
        named
    }

    /// The file at `place`, or the one that differs in its capitals alone.
    fn beside(&self, place: &str) -> Option<&usize> {
        let exact = self.places.get(place);
        exact.or_else(|| self.small.get(&place.to_lowercase()))
    }

    /// The files `text` names, `says` being how.
    fn found_in(&self, text: &str, says: Says) -> Vec<usize> {
        let mut found = HashSet::new();
        for word in text.split(|c| !is_word(c)).filter(|w| !w.is_empty()) {
            found.extend(self.ids.get(word));
            if says == Says::Code {
                found.extend(self.names.get(word).into_iter().flatten());
            }
        }
        for (before, part) in quoted(text, says != Says::Code) {
            found.extend(self.places.get(part));
            if !before.trim_end().ends_with("name =") {
                found.extend(self.names.get(part).into_iter().flatten());
            }
        }
        if says == Says::Code {
            let long = self.long.iter().filter(|(name, _)| text.contains(name));
            found.extend(long.map(|(_, n)| *n));
        }
        let mut found: Vec<usize> = found.into_iter().collect();
        found.sort_unstable();
        found
    }
}

/// What's in quotes in `text`, each with what's before it: in `"`, and in `'`
/// where `single` ones quote too. One in the other's quotes is only a sign.
pub(super) fn quoted(text: &str, single: bool) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut left = text;
    let opens = |c: char| c == '"' || (single && c == '\'');
    while let Some(at) = left.find(opens) {
        let (before, rest) = left.split_at(at);
        let quote = if rest.starts_with('"') { '"' } else { '\'' };
        let inside = &rest[1..];
        let mut escaped = false;
        let end = inside.find(|c: char| {
            let ends = c == quote && !escaped;
            escaped = quote == '"' && c == '\\' && !escaped;
            ends
        });
        let Some(end) = end else {
            // An apostrophe alone: what's after it still counts.
            left = inside;
            continue;
        };
        found.push((before, &inside[..end]));
        left = &inside[end + 1..];
    }
    found
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Uses {
    /// Reads what each file of `project` uses.
    pub(crate) fn of(project: &Project, library: &Library) -> Self {
        let entries = library.entries();
        let named = Named::of(entries);
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let numbers: Vec<usize> = (0..entries.len()).collect();
        let mut of: Vec<Vec<usize>> = Vec::with_capacity(entries.len());
        std::thread::scope(|scope| {
            let share = entries.len().div_ceil(threads).max(1);
            let parts: Vec<_> = numbers
                .chunks(share)
                .map(|some| {
                    let named = &named;
                    scope.spawn(move || {
                        let one = |n: &usize| {
                            let entry = &entries[*n];
                            if entry.kind == Kind::Model {
                                let needs = of_model(library, entry);
                                let own = entry.model.iter().flat_map(|is| is.files());
                                let own = own.filter_map(|key| named.ids.get(key));
                                return needs
                                    .iter()
                                    .filter_map(|at| named.beside(at))
                                    .chain(own)
                                    .copied()
                                    .collect();
                            }
                            let Some(says) = says(entry.kind) else {
                                return Vec::new();
                            };
                            let text = crate::files::read_text(&library.full_path(entry), MOST);
                            // One that can't be read is said by the check.
                            text.map(|t| named.found_in(&t, says)).unwrap_or_default()
                        };
                        some.iter().map(one).collect::<Vec<_>>()
                    })
                })
                .collect();
            for part in parts {
                of.extend(part.join().unwrap_or_default());
            }
        });
        // A picture's sprite sheet has its pieces and its looks, a season's
        // say, and only the sheet says whose it is.
        for (n, entry) in entries.iter().enumerate() {
            let picture = entry
                .sheet_of
                .as_ref()
                .and_then(|id| named.ids.get(id.as_str()));
            if let Some(picture) = picture {
                of[*picture].push(n);
            }
        }
        // What one export names isn't used by another.
        let file = crate::project::ProjectFile {
            exports: Vec::new(),
            ..project.file.clone()
        };
        let mut always = named.found_in(&crate::project::write(&file), Says::Code);
        always.extend(
            (0..entries.len())
                .filter(|n| matches!(entries[*n].kind, Kind::Code | Kind::Flow | Kind::Table)),
        );
        // The level it starts in is there only if it's one of those chosen.
        always.retain(|n| entries[*n].kind != Kind::Level);
        Self { of, always }
    }

    /// For each file, whether a model needs it.
    pub(crate) fn by_models(&self, entries: &[Entry]) -> Vec<bool> {
        let mut by = vec![false; self.of.len()];
        for (uses, entry) in self.of.iter().zip(entries) {
            if entry.kind == Kind::Model {
                uses.iter().for_each(|used| by[*used] = true);
            }
        }
        by
    }

    /// The files reached from those numbered `from`, whether each is: but no
    /// level by way of another, or of code.
    fn reached(&self, from: impl IntoIterator<Item = usize>, entries: &[Entry]) -> Vec<bool> {
        let mut reached = vec![false; self.of.len()];
        let mut next: Vec<usize> = from.into_iter().collect();
        while let Some(n) = next.pop() {
            if std::mem::replace(&mut reached[n], true) {
                continue;
            }
            let to = self.of[n].iter().copied();
            next.extend(to.filter(|to| !reached[*to] && entries[*to].kind != Kind::Level));
        }
        reached
    }

    /// Whether each file is needed by a game with the `levels` numbered.
    pub(crate) fn needed(&self, levels: &[usize], entries: &[Entry]) -> Vec<bool> {
        let from = levels.iter().chain(&self.always).copied();
        self.reached(from, entries)
    }

    /// For each file, the `levels` it's shown in, as a number that's the same
    /// for those shown in the same ones: pictures seen together go together.
    pub(crate) fn seen_with(&self, levels: &[usize], entries: &[Entry]) -> Vec<u64> {
        let mut sums = vec![0u64; self.of.len()];
        for (n, level) in levels.iter().enumerate() {
            let by_level = self.reached([*level], entries);
            for (sum, is_there) in sums.iter_mut().zip(by_level) {
                *sum = sum.wrapping_mul(0x0100_0000_01b3) ^ u64::from(is_there) << (n % 7);
            }
        }
        sums
    }
}

/// The largest file looked through.
const MOST: usize = 64 << 20;

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, id: Option<&str>) -> Entry {
        let mut entry = crate::library::Entry::named(path);
        entry.id = id.and_then(crate::library::AssetId::parse);
        entry
    }

    #[test]
    fn files_are_found_by_id_place_and_name() {
        let entries = [
            entry("art/hero.png", Some("00000000000000aa")),
            entry("sounds/jump.wav", Some("00000000000000bb")),
            entry("screens/Hud.cscreen", None),
            entry("fonts/Old Style.ttf", None),
            entry("iron_sword.centity", Some("00000000000000cc")),
        ];
        let named = Named::of(&entries);
        let data = |text: &str| named.found_in(text, Says::Data);
        let code = |text: &str| named.found_in(text, Says::Code);
        assert_eq!(data("picture = \"00000000000000aa\""), [0]);
        assert_eq!(data("file = \"sounds/jump.wav\""), [1]);
        assert_eq!(data("name = \"hero\"\nscreens = [\"Hud\"]"), [2]);
        assert_eq!(data("music = { sound = \"Jump\", volume = 0.6 }"), [1]);
        assert_eq!(data("font = \"Old Style\""), [3]);
        assert_eq!(code("Sound.play(SoundFile.Jump);"), [1]);
        assert_eq!(code("World.make(EntityFile.Iron_sword, [0, 0]);"), [4]);
        assert!(code("jumping = true; hudson();").is_empty());
    }
}
