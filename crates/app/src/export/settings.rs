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
    pub(crate) made_as: MadeAs,
    /// The folder it goes in, from the project's: empty for its name's in
    /// `exports`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) into: String,
    /// What the player starts, without `.exe`: empty for the game's name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) file_name: String,
    /// The project's picture its icon is made from, by its ID: empty for the
    /// game's own.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) icon: String,
    /// What Windows shows of it, where that isn't as the project's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) own_about: Option<OwnAbout>,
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
    /// The languages in it, by their codes: empty for all. The game's main
    /// one always is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) languages: Vec<String>,
    /// The words it has, for code to ask about.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) features: Vec<String>,
    /// Whether the code that runs often is made machine code as it loads.
    pub(crate) machine_code: bool,
    /// Whether a mistake in the log says its file and line.
    pub(crate) lines: bool,
    pub(crate) mistakes: Mistakes,
    /// Whether files beside the game are read over its own.
    pub(crate) players_add_files: bool,
    pub(crate) squeeze: Squeeze,
    /// Whether files that didn't change stay where they were in the pack.
    pub(crate) small_updates: bool,
    /// The most megabytes in one file: 0 for one file, however big.
    #[serde(skip_serializing_if = "is_none")]
    pub(crate) split: u32,
    /// Whether its files can't be opened with ordinary tools.
    pub(crate) locked: bool,
    /// Whether it looks, as it starts, for files that aren't as they were
    /// packed.
    pub(crate) check_whole: bool,
    /// The certificate's file that signs it, wherever it is: empty for none.
    /// Its password is never kept.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) certificate: String,
    /// What it draws with, where that isn't as the project says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) graphics: Option<crate::graphics::Settings>,
    /// Whether it's tried in every way of drawing it may use, once made.
    pub(crate) try_it: bool,
    pub(crate) then: Then,
    pub(crate) pictures: Pictures,
    pub(crate) sound: Sound,
}

/// What a finished game is made as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MadeAs {
    /// A folder: the program, and its files in one beside it.
    #[default]
    Folder,
    /// The program alone, its files in it.
    OneFile,
    /// The folder, in a zip.
    Zip,
}

/// What happens once it's made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Then {
    Nothing,
    #[default]
    OpenFolder,
    PlayIt,
}

/// What Windows shows of an export, where that isn't as the project's.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct OwnAbout {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) studio: String,
    pub(crate) copyright: String,
    pub(crate) description: String,
}

fn is_none(number: &u32) -> bool {
    *number == 0
}

/// The most megabytes a file can be told to be.
pub(crate) const MOST_SPLIT: u32 = 100_000;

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
            made_as: MadeAs::default(),
            into: String::new(),
            file_name: String::new(),
            icon: String::new(),
            own_about: None,
            test: false,
            levels: Vec::new(),
            leave_out_unused: true,
            always: Vec::new(),
            never: Vec::new(),
            languages: Vec::new(),
            features: Vec::new(),
            machine_code: true,
            lines: true,
            mistakes: Mistakes::PlaysOn,
            players_add_files: false,
            squeeze: Squeeze::Balanced,
            small_updates: true,
            split: 0,
            locked: false,
            check_whole: true,
            certificate: String::new(),
            graphics: None,
            try_it: true,
            then: Then::default(),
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

impl Settings {
    /// Its numbers within reason, whatever its file says.
    pub(crate) fn tidy(&mut self) {
        self.split = self.split.min(MOST_SPLIT);
        self.pictures.sheet = self.pictures.sheet.clamp(1024, 16_384);
        let sound = &mut self.sound;
        for kbps in [&mut sound.music, &mut sound.sounds] {
            *kbps = (*kbps).clamp(sound::KBPS.0, sound::KBPS.1);
        }
        sound.whole_under = if sound.whole_under.is_finite() {
            sound.whole_under.clamp(0.0, 10.0)
        } else {
            1.0
        };
        self.features
            .retain(|word| game::bridge::usable_action(word));
        self.features.dedup();
    }

    /// Whether the language `code` is in it, the project's `main` always.
    pub(crate) fn has_language(&self, code: &str, main: Option<&str>) -> bool {
        self.languages.is_empty()
            || main == Some(code)
            || self.languages.iter().any(|language| language == code)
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
