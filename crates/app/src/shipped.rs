//! A finished game as the player has it: its files in a pack, its code
//! compiled, and what it needs to know of itself beside them. An export
//! writes it (`export/`), and the player opens it and plays it as it would
//! the project's folder.

use crate::library::Library;
use crate::project::ProjectFile;
use pack::Pack;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What a pack keeps beside the project's files: names no file has.
pub(crate) const GAME: &str = ":game";
pub(crate) const PROJECT: &str = ":project";
pub(crate) const LIBRARY: &str = ":library";
pub(crate) const CODE: &str = ":code";
pub(crate) const MODULES: &str = ":modules";

/// The folder beside a game whose files are read over its own, where it lets
/// its players add them.
pub(crate) const MODS: &str = "mods";

/// What the player sees when the game's code makes a mistake. It's always
/// written in the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Mistakes {
    /// Nothing: the game plays on.
    #[default]
    PlaysOn,
    /// A line saying something went wrong, for a while.
    SaysSo,
    /// The game closes, and says so kindly.
    Closes,
}

/// What a finished game knows of itself.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Game {
    /// The version of Cascade that made it.
    pub(crate) made_with: String,
    /// The folder its player's saves are in.
    pub(crate) save_folder: String,
    /// Whether it's for people helping to test it: mistakes are shown in
    /// full, and the Console can be opened.
    pub(crate) test: bool,
    /// Whether code that runs often is made machine code as it loads.
    pub(crate) machine_code: bool,
    pub(crate) mistakes: Mistakes,
    /// Whether files in [`MODS`] beside it are read over its own.
    pub(crate) players_add_files: bool,
}

/// A game's code compiled, and what its modules offer the entities they're
/// put on.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Code {
    pub(crate) program: Vec<u8>,
    pub(crate) modules: Vec<game::code::Module>,
    pub(crate) machine_code: bool,
}

/// A finished game, its pack open.
#[derive(Debug, Clone)]
pub(crate) struct Shipped {
    /// Where its files are as if in: the pack's own path.
    pub(crate) root: PathBuf,
    pub(crate) game: Game,
    pub(crate) file: ProjectFile,
    pack: Arc<Pack>,
}

impl Shipped {
    /// Opens the finished game at `path`: its pack, or its program with the
    /// pack in it. Its files are read from there from now on.
    pub(crate) fn open(path: &Path) -> Result<Self, String> {
        let pack = Arc::new(Pack::open(path)?);
        let text = |name: &str| {
            let bytes = pack.read(name)?;
            String::from_utf8(bytes).map_err(|_| "its files are damaged".to_string())
        };
        let game: Game = serde_json::from_str(&text(GAME)?)
            .map_err(|e| format!("its files are damaged ({e})"))?;
        let file = crate::project::read(&text(PROJECT)?)?;
        let over = game
            .players_add_files
            .then(|| path.with_file_name(MODS))
            .filter(|folder| folder.is_dir());
        pack::mount(path.to_path_buf(), Arc::clone(&pack), over);
        Ok(Self {
            root: path.to_path_buf(),
            game,
            file,
            pack,
        })
    }

    /// Its Library, as it was when the game was exported.
    pub(crate) fn library(&self) -> Result<Library, String> {
        Library::shipped(&self.root, &self.pack.read(LIBRARY)?)
    }

    /// Its code.
    pub(crate) fn code(&self) -> Result<Code, String> {
        let modules = serde_json::from_slice(&self.pack.read(MODULES)?)
            .map_err(|e| format!("its files are damaged ({e})"))?;
        Ok(Code {
            program: self.pack.read(CODE)?,
            modules,
            machine_code: self.game.machine_code,
        })
    }

    /// The folder its player's saves and settings are in.
    pub(crate) fn saves(&self) -> PathBuf {
        let home = crate::about::saves_home();
        // With nowhere of the player's own, beside the game.
        let home = home.unwrap_or_else(|| self.root.with_file_name("saves"));
        home.join(&self.game.save_folder)
    }
}

/// The finished game beside this program, or in it: none when it's the
/// player alone.
pub(crate) fn beside_this_program() -> Option<PathBuf> {
    let here = std::env::current_exe().ok()?;
    let beside = here.with_extension(pack::EXTENSION);
    if beside.is_file() {
        return Some(beside);
    }
    pack::in_program(&here).map(|_| here)
}
