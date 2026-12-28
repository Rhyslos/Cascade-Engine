//! Pieces' names: the names a sprite sheet gives a picture's pieces, in
//! a form game code can use (`Knight1`, not `knight 1`), and renaming a
//! picture's pieces everywhere they're shown, so renaming one in a sprite sheet
//! window never leaves a look, a tile, a clip's frame or a bone showing a
//! piece that's gone: the open level and the tabs behind it (one undo step
//! each), the open clips and skeleton pages, and every other level, saved
//! entity, clips file, tile map file and skeleton in the project.

use super::Editor;
use crate::library::Kind;
use game::world::World;
use std::collections::BTreeMap;

/// Old names to new.
pub(super) type Renames = BTreeMap<String, String>;

/// The longest start a piece's name is given from its picture's name.
const LONGEST_START: usize = 40;

/// `words` (a picture's name) made into a start for its pieces' names that
/// game code can use: each word with a capital, joined, only letters and
/// digits (`old knight-2` is `OldKnight2`), starting with a letter
/// (`Piece` when it has none to start with).
pub(super) fn code_name(words: &str) -> String {
    let mut name = String::new();
    for word in words.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut letters = word.chars();
        if let Some(first) = letters.next() {
            name.push(first.to_ascii_uppercase());
            name.extend(letters);
        }
    }
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        name.insert_str(0, "Piece");
    }
    name.chars().take(LONGEST_START).collect()
}

/// Whether game code can use `name` as a piece's (and a tile's) name.
pub(super) fn usable(name: &str) -> bool {
    game::bridge::usable_action(name)
}

/// Why a piece can't be called `name` among `others` (the picture's other
/// pieces' names), if it can't.
pub(super) fn name_trouble<'a>(
    name: &str,
    mut others: impl Iterator<Item = &'a str>,
) -> Option<String> {
    if name.is_empty() {
        Some("A piece needs a name".to_string())
    } else if !usable(name) {
        Some(format!(
            "Game code can't use {name}: use letters and digits, starting with a letter, like Knight1"
        ))
    } else if others.any(|o| o == name) {
        Some(format!("Another piece is called {name} already"))
    } else {
        None
    }
}

impl Editor {
    /// Renames the pieces of the picture at `path` (its place in the
    /// Library) as `renames` says, everywhere they're shown. Says how many
    /// files changed.
    pub(super) fn rename_pieces_everywhere(&mut self, path: &str, renames: &Renames) {
        if renames.is_empty() {
            return;
        }
        let Some(picture) = self
            .library
            .as_ref()
            .and_then(|l| l.at(path))
            .and_then(|e| e.id.as_ref())
            .map(|id| id.as_str().to_string())
        else {
            return;
        };
        let step = format!(
            "Rename {}'s pieces",
            path.rsplit('/').next().unwrap_or(path)
        );
        let (mut changed, mut trouble) =
            self.change_levels(&step, &|world| world.rename_pieces(&picture, renames));
        let open_clips = self.rename_pieces_in_clips_page(&picture, renames);
        let open_skeleton = self.rename_pieces_in_skeleton_page(&picture, renames);
        let Some(library) = &mut self.library else {
            return;
        };
        let entries: Vec<(Kind, String, std::path::PathBuf)> = library
            .entries()
            .iter()
            .map(|e| (e.kind, e.path.clone(), library.full_path(e)))
            .collect();
        for (kind, at, full) in entries {
            let done = match kind {
                Kind::Clips if open_clips.as_deref() != Some(at.as_str()) => {
                    rewrite(&full, game::clips::read, game::clips::write, |c| {
                        c.rename_pieces(&picture, renames)
                    })
                }
                Kind::TileMap => rewrite(&full, game::tiles::read, game::tiles::write, |m| {
                    m.picture == picture && m.rename_tiles(renames)
                }),
                Kind::Skeleton if open_skeleton.as_deref() != Some(at.as_str()) => {
                    rewrite(&full, game::skeletons::read, game::skeletons::write, |s| {
                        s.rename_pieces(&picture, renames)
                    })
                }
                _ => Ok(false),
            };
            match done {
                Ok(true) => changed += 1,
                Ok(false) => {}
                Err(why) => trouble.push(format!("{at}: {why}")),
            }
        }
        library.rescan();
        self.message = Some(if trouble.is_empty() {
            match changed {
                0 => format!("{step}: nothing else showed them"),
                1 => format!("{step}, and the 1 file that shows them"),
                n => format!("{step}, and the {n} files that show them"),
            }
        } else {
            format!("{step}, but couldn't change {}", trouble.join("; "))
        });
    }
}

impl Editor {
    /// Has `change` done to every level and saved entity of the project: those
    /// open changed where they are, one step to undo each, called `step`, and
    /// the others in their files. How many files changed, and those that
    /// couldn't, each with why.
    fn change_levels(
        &mut self,
        step: &str,
        change: &dyn Fn(&mut World) -> bool,
    ) -> (usize, Vec<String>) {
        let mut open: Vec<std::path::PathBuf> = Vec::new();
        if change(&mut self.world) {
            self.commit(step);
        }
        open.extend(self.path.clone());
        for (world, file, history) in self.tabs.waiting_mut() {
            if change(world) {
                history.commit(world, step);
            }
            open.extend(file.map(std::path::Path::to_path_buf));
        }
        let (mut changed, mut trouble) = (0, Vec::new());
        let entries = self.library.iter().flat_map(|library| {
            let kinds = [Kind::Level, Kind::Entity, Kind::Sprite];
            let entries = library.entries().iter();
            let entries = entries.filter(move |entry| kinds.contains(&entry.kind));
            entries.map(|entry| (&entry.path, library.full_path(entry)))
        });
        for (at, full) in entries.filter(|(_, full)| !open.contains(full)) {
            let done = crate::level_file::read(&full).and_then(|mut world| {
                if change(&mut world) {
                    crate::level_file::save(&full, &world).map(|()| true)
                } else {
                    Ok(false)
                }
            });
            match done {
                Ok(true) => changed += 1,
                Ok(false) => {}
                Err(why) => trouble.push(format!("{at}: {why}")),
            }
        }
        (changed, trouble)
    }

    /// The same, saying on the status bar what couldn't be changed.
    pub(super) fn change_every_level(&mut self, step: &str, change: &dyn Fn(&mut World) -> bool) {
        let (changed, trouble) = self.change_levels(step, change);
        if changed > 0
            && let Some(library) = &mut self.library
        {
            library.rescan();
        }
        if !trouble.is_empty() {
            let trouble = trouble.join("; ");
            self.message = Some(format!("{step}, but couldn't change {trouble}"));
        }
    }
}

/// Reads the file at `full` with `read`, changes it with `change`, and
/// writes it back with `write` (by way of a file beside it) when it
/// changed: whether it did.
pub(super) fn rewrite<T, E: std::fmt::Display>(
    full: &std::path::Path,
    read: impl Fn(&str) -> Result<T, E>,
    write: impl Fn(&T) -> String,
    change: impl FnOnce(&mut T) -> bool,
) -> Result<bool, String> {
    let text = crate::files::read_text(full, game::level::MAX_BYTES)?;
    let mut thing = read(&text).map_err(|e| e.to_string())?;
    if !change(&mut thing) {
        return Ok(false);
    }
    crate::files::write_whole(full, write(&thing)).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
#[path = "piece_names_tests.rs"]
mod tests;
