//! The sample games that come inside the program, and making a copy of one to
//! play with and change.

use std::path::{Path, PathBuf};

/// Where each file of a sample goes in it, and what's in it.
type Files = &'static [(&'static str, &'static [u8])];

include!(concat!(env!("OUT_DIR"), "/samples.rs"));

/// A sample game, as the launcher tells of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sample {
    /// Its folder in the repository's `samples/`.
    folder: &'static str,
    /// What a copy's called.
    pub(crate) name: &'static str,
    /// What it is, in a sentence.
    pub(crate) about: &'static str,
    pub(crate) in_3d: bool,
}

const fn sample(
    folder: &'static str,
    name: &'static str,
    in_3d: bool,
    about: &'static str,
) -> Sample {
    Sample {
        folder,
        name,
        about,
        in_3d,
    }
}

/// Every one, those to play first before those to look at.
pub(crate) const SAMPLES: [Sample; 12] = [
    sample(
        "playground",
        "Playground",
        true,
        "Throw balls and bombs, knock down a house, slice what's loose.",
    ),
    sample(
        "course",
        "Course",
        true,
        "Stairs, slopes, ice and a pool, to walk, jump and swim round.",
    ),
    sample(
        "harbour",
        "Harbour",
        true,
        "A ship to go aboard and sink: E opens a leak, P pumps it out.",
    ),
    sample(
        "workshop",
        "Workshop",
        true,
        "Doors, a lift, a cart, a hanging bridge, and crates to throw.",
    ),
    sample(
        "pool",
        "Pool",
        true,
        "Cork, wood, ice and stone dropped in water, to float or sink.",
    ),
    sample(
        "wall",
        "Wall",
        true,
        "A heavy ball flies into a wall of bricks.",
    ),
    sample(
        "farm",
        "Farm",
        false,
        "A farm, a town, a mine and a year of seasons.",
    ),
    sample(
        "platformer",
        "Platformer",
        false,
        "Two rooms to run and jump through with a sword.",
    ),
    sample(
        "town",
        "Town",
        false,
        "A village green, and two people to talk to.",
    ),
    sample(
        "yard",
        "Yard",
        false,
        "All the 2D physics to play with: a cart, bombs, wind, water.",
    ),
    sample(
        "first-level",
        "FirstLevel",
        false,
        "The level the manual's first chapter makes.",
    ),
    sample(
        "flow-level",
        "FlowLevel",
        false,
        "The same level, its code made with flows.",
    ),
];

/// How many copies of one may lie in a folder.
const MOST_COPIES: u32 = 999;

impl Sample {
    /// Its files: where each goes, and what's in it.
    fn files(&self) -> Files {
        let found = FILES.iter().find(|(folder, _)| *folder == self.folder);
        found.map_or(&[], |(_, files)| files)
    }

    /// The first copy of it in the folder `inside`, if there's one that opens.
    pub(crate) fn copy_in(&self, inside: &Path) -> Option<PathBuf> {
        let root = inside.join(self.name);
        crate::project::open(&root).is_ok().then_some(root)
    }

    /// Makes a copy of it, a project of its own, in the folder `inside`: named
    /// after it, with a number if that's taken.
    pub(crate) fn copy_to(&self, inside: &Path) -> Result<PathBuf, String> {
        std::fs::create_dir_all(inside)
            .map_err(|why| format!("{} couldn't be made: {why}", inside.display()))?;
        let names = std::iter::once(self.name.to_string())
            .chain((2..=MOST_COPIES).map(|n| format!("{}{n}", self.name)));
        let name = names
            .into_iter()
            .find(|name| !inside.join(name).exists())
            .ok_or("there are too many copies of it already")?;
        let root = inside.join(&name);
        let whole = self.write(&root).and_then(|()| {
            let mut project = crate::project::open(&root)?;
            project.file.name = name;
            project.save()
        });
        // Half a copy is worse than none.
        whole.inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&root);
        })?;
        Ok(root)
    }

    fn write(&self, root: &Path) -> Result<(), String> {
        for (place, bytes) in self.files() {
            let to = place
                .split('/')
                .fold(root.to_path_buf(), |to, p| to.join(p));
            let said = |why: std::io::Error| format!("{place} couldn't be written: {why}");
            if let Some(folder) = to.parent() {
                std::fs::create_dir_all(folder).map_err(said)?;
            }
            std::fs::write(&to, bytes).map_err(said)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sample_is_told_of_and_its_copies_open_as_projects_of_their_own() {
        let folder = std::env::temp_dir().join(format!("cascade samples {}", std::process::id()));
        let mut known: Vec<&str> = SAMPLES.iter().map(|s| s.folder).collect();
        known.sort_unstable();
        let all: Vec<&str> = FILES.iter().map(|(folder, _)| *folder).collect();
        assert_eq!(known, all);
        for sample in SAMPLES {
            assert!(sample.copy_in(&folder).is_none());
            let one = sample.copy_to(&folder).unwrap();
            assert_eq!(sample.copy_in(&folder), Some(one.clone()));
            let project = crate::project::open(&one).unwrap();
            assert_eq!(project.file.name, sample.name);
            assert_eq!(project.file.in_3d, sample.in_3d, "{}", sample.name);
            assert!(one.join(&project.file.main).is_file(), "{}", sample.name);
            assert!(!one.join("tools").exists() && !one.join("description.md").exists());
            let other = sample.copy_to(&folder).unwrap();
            let name = format!("{}2", sample.name);
            assert_eq!(other.file_name().unwrap().to_str(), Some(name.as_str()));
            assert_eq!(crate::project::open(&other).unwrap().file.name, name);
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
