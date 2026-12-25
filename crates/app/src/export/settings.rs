//! How one of a project's exports is made. Each keeps its own in the project
//! file.

use crate::shipped::Mistakes;
use pack::Squeeze;
use serde::{Deserialize, Serialize};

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
    /// The levels in it, by their places in the project: empty for all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) levels: Vec<String>,
    /// Whether files nothing uses are left out.
    pub(crate) leave_out_unused: bool,
    /// Files and folders in it whatever uses them, and never in it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) always: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) never: Vec<String>,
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
    pub(crate) pictures: Pictures,
    pub(crate) sound: Sound,
}

/// How pictures go in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Pictures {
    /// Whether those seen together share sheets.
    pub(crate) together: bool,
    /// The biggest sheet, in pixels a side.
    pub(crate) sheet: u32,
    pub(crate) kept_as: KeptAs,
    /// The folders whose pictures are kept smaller, for [`KeptAs::ByFolder`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) smaller_in: Vec<String>,
    /// Whether see-through edges are cut off.
    pub(crate) trim: bool,
}

/// What of a picture is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum KeptAs {
    /// Every pixel as it was drawn.
    #[default]
    Exact,
    /// A quarter of the memory, and it may blur a little.
    Smaller,
    /// Exact, but for some folders.
    ByFolder,
}

/// How sounds go in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Sound {
    pub(crate) quality: Quality,
    /// Kilobits a second for music and for sounds, for [`Quality::Own`].
    pub(crate) music: u32,
    pub(crate) sounds: u32,
    /// Sounds shorter than this, in seconds, go in as they are.
    pub(crate) whole_under: f32,
}

/// How well sounds are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Quality {
    Small,
    #[default]
    Good,
    Best,
    /// By the numbers beside it.
    Own,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: "Windows".to_string(),
            into: String::new(),
            file_name: String::new(),
            test: false,
            levels: Vec::new(),
            leave_out_unused: true,
            always: Vec::new(),
            never: Vec::new(),
            machine_code: true,
            lines: true,
            mistakes: Mistakes::PlaysOn,
            players_add_files: false,
            squeeze: Squeeze::Balanced,
            locked: false,
            pictures: Pictures::default(),
            sound: Sound::default(),
        }
    }
}

impl Default for Pictures {
    fn default() -> Self {
        Self {
            together: true,
            sheet: 8192,
            kept_as: KeptAs::Exact,
            smaller_in: Vec::new(),
            trim: true,
        }
    }
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            quality: Quality::Good,
            music: 192,
            sounds: 160,
            whole_under: 1.0,
        }
    }
}

impl Sound {
    /// Kilobits a second for music, and for other sounds.
    pub(crate) fn kbps(&self) -> (u32, u32) {
        match self.quality {
            Quality::Small => (112, 96),
            Quality::Good => (192, 160),
            Quality::Best => (320, 256),
            Quality::Own => {
                let within = |kbps: u32| kbps.clamp(sound::KBPS.0, sound::KBPS.1);
                (within(self.music), within(self.sounds))
            }
        }
    }
}

/// Whether the file at `path` is one of `places`, or in one that's a folder.
pub(crate) fn is_in(path: &str, places: &[String]) -> bool {
    places.iter().any(|place| {
        let place = place.trim_end_matches('/');
        path.strip_prefix(place)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}
