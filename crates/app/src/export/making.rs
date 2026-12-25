//! Making the finished game's folder: written whole beside where it goes, and
//! only then put in place of the last one.

use super::{Ready, Settings, Written, write_pack};
use crate::project::Project;
use pack::Pack;
use std::path::{Path, PathBuf};

/// A finished game, made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Done {
    /// The folder it's in.
    pub(crate) folder: PathBuf,
    /// The program that starts it.
    pub(crate) program: PathBuf,
    /// What came of writing its pack.
    pub(crate) written: Written,
}

/// Has the Library leave out the folder `to`'s games are in, inside the
/// project at `root`.
fn hide_from_library(root: &Path, to: &Path) {
    if let Some(games) = to.parent()
        && games.starts_with(root)
        && games != root
    {
        let _ = std::fs::write(games.join(crate::library::LEFT_OUT), "");
    }
}

/// Where a folder being made is, beside the folder `to`.
fn beside(to: &Path) -> PathBuf {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    to.with_file_name(format!(".{name}-being-made"))
}

/// The folder being made: gone however making it ends.
struct Making(PathBuf);

impl Drop for Making {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Settings {
    /// The folder `project`'s game goes in.
    pub(crate) fn folder(&self, project: &Project) -> PathBuf {
        let inside = if self.into.trim().is_empty() {
            format!("{EXPORTS}/{}", self.name)
        } else {
            self.into.trim().replace('\\', "/")
        };
        project.root.join(inside)
    }

    /// The game's program's and pack's name, without an ending.
    pub(crate) fn stem(&self, project: &Project) -> String {
        let own = self.file_name.trim();
        let own = own.strip_suffix(".exe").unwrap_or(own);
        if own.is_empty() {
            project.file.name.trim().to_string()
        } else {
            own.to_string()
        }
    }
}

/// The folder in a project its finished games are in, unless it says.
const EXPORTS: &str = "exports";

/// Makes the finished game `settings` say, with the player's program at
/// `player`. The last one is there until this one is whole.
pub(crate) fn make(ready: &Ready, settings: &Settings, player: &Path) -> Result<Done, String> {
    let to = settings.folder(&ready.project);
    let stem = settings.stem(&ready.project);
    if !crate::library::valid_name(&stem) {
        return Err(format!("\"{stem}\" can't be a file's name"));
    }
    let cant = |e: std::io::Error| format!("its folder can't be written ({e})");
    let making = Making(beside(&to));
    let _ = std::fs::remove_dir_all(&making.0);
    std::fs::create_dir_all(&making.0).map_err(cant)?;

    let pack_name = format!("{stem}.{}", pack::EXTENSION);
    let before = Pack::open(&to.join(&pack_name)).ok();
    let made = write_pack(ready, settings, &making.0.join(&pack_name), before.as_ref())?;
    let program = format!("{stem}{}", std::env::consts::EXE_SUFFIX);
    std::fs::copy(player, making.0.join(&program))
        .map_err(|e| format!("the player's program can't be copied ({e})"))?;

    let parts = before.map_or(0, |pack| pack.parts());
    // The last one's is let go of here: Windows replaces no file in use.
    std::fs::create_dir_all(&to).map_err(cant)?;
    hide_from_library(&ready.project.root, &to);
    for entry in std::fs::read_dir(&making.0).map_err(cant)?.flatten() {
        let place = to.join(entry.file_name());
        std::fs::rename(entry.path(), &place).map_err(|e| {
            format!(
                "{} can't be replaced ({e}): close the game if it's running, and export again",
                place.display()
            )
        })?;
    }
    for old in made.pack.parts + 1..=parts {
        let _ = std::fs::remove_file(pack::part_path(&to.join(&pack_name), old));
    }
    Ok(Done {
        program: to.join(program),
        folder: to,
        written: made,
    })
}
