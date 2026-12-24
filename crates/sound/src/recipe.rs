//! A sound as people make one, in a file of its own (`Footstep.csound`,
//! TOML): the recordings it plays, one picked each time, or the few numbers
//! it's made from; how loud it is, how each play differs, how often it may
//! play, and where music goes over and over. Recordings are never changed:
//! trims and volumes are numbers kept here.

pub use crate::making::{Made, MadeKind};
use serde::{Deserialize, Serialize};

/// A sound's file's extension.
pub const EXTENSION: &str = "csound";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a sound's file may have.
pub const MAX_BYTES: usize = 1 << 20;
/// The most recordings one sound may have.
pub const MOST_RECORDINGS: usize = 64;
/// The most of one sound at once.
pub const MOST_AT_ONCE: u32 = 32;
/// The longest a sound waits before it may play again, in seconds.
pub const LONGEST_GAP: f32 = 10.0;
/// The most a play's pitch may differ, up or down, as a share.
pub const MOST_PITCH_OFF: f32 = 0.5;

/// Which of the player's volumes a sound follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CountsAs {
    /// The Sounds volume.
    #[default]
    Sounds,
    /// The Music volume.
    Music,
}

/// Which recording plays next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Picks {
    /// Any, each once before one comes again, never the same twice running.
    #[default]
    Shuffled,
    /// One after another.
    Order,
}

/// A sound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Recipe {
    /// The format its file has.
    pub format: u32,
    /// Which of the player's volumes it follows.
    pub counts_as: CountsAs,
    /// How loud it is: 1 as recorded.
    pub volume: f32,
    /// Which recording plays next.
    pub picks: Picks,
    /// How far each play's pitch may be off, up or down, as a share.
    pub pitch_off: f32,
    /// How much quieter each play may be, as a share.
    pub volume_off: f32,
    /// Whether plays close together climb a scale, a note each.
    pub climbs: bool,
    /// How long after a play the climb starts over, in seconds.
    pub starts_over: f32,
    /// Whether it goes over and over until it's stopped.
    pub over: bool,
    /// The most of it at once.
    pub at_once: u32,
    /// The least time between two starts, in seconds.
    pub gap: f32,
    /// The part of music that goes over and over, in seconds: before it
    /// plays once, after it isn't heard. None for all of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marks: Option<[f64; 2]>,
    /// The numbers it's made from, instead of recordings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made: Option<Made>,
    /// Its recordings.
    #[serde(rename = "recording", skip_serializing_if = "Vec::is_empty")]
    pub recordings: Vec<Recording>,
}

/// One recording of a sound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recording {
    /// Its sound file, by its key.
    pub file: String,
    /// Whether it's picked.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub on: bool,
    /// How loud it is beside the others: 1 as recorded.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub volume: f32,
    /// Where it's trimmed to, in seconds: none for all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<[f64; 2]>,
}

fn yes() -> bool {
    true
}
fn is_yes(on: &bool) -> bool {
    *on
}
fn one() -> f32 {
    1.0
}
fn is_one(volume: &f32) -> bool {
    *volume == 1.0
}

impl Recording {
    /// The whole of the sound file `file`, as recorded.
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            on: true,
            volume: 1.0,
            part: None,
        }
    }
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            format: FORMAT,
            counts_as: CountsAs::Sounds,
            volume: 1.0,
            picks: Picks::Shuffled,
            pitch_off: 0.05,
            volume_off: 0.1,
            climbs: false,
            starts_over: 1.0,
            over: false,
            at_once: 4,
            gap: 0.05,
            marks: None,
            made: None,
            recordings: Vec::new(),
        }
    }
}

/// `value` within `from` to `to`, or `otherwise` when it isn't a number.
pub(crate) fn within(value: f32, from: f32, to: f32, otherwise: f32) -> f32 {
    if value.is_finite() {
        value.clamp(from, to)
    } else {
        otherwise
    }
}

/// A stretch in seconds, if it's one: from before to.
fn stretch([from, to]: [f64; 2]) -> Option<[f64; 2]> {
    (from.is_finite() && to.is_finite() && from >= 0.0 && to > from).then_some([from, to])
}

impl Recipe {
    /// A sound file played as it is, every time the same: what one with no
    /// file of its own settings plays as.
    pub fn plain(file: impl Into<String>) -> Self {
        Self {
            pitch_off: 0.0,
            volume_off: 0.0,
            at_once: crate::game::MAX_PLAYING as u32,
            gap: 0.0,
            recordings: vec![Recording::new(file)],
            ..Self::default()
        }
    }

    /// The recordings that are picked, by their places.
    pub fn picked(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.recordings.len()).filter(|&n| self.recordings[n].on)
    }

    /// How a play of it goes, as `choice` has it: `music` over and over, by
    /// its marks.
    pub fn how(&self, choice: &crate::Choice, music: bool) -> crate::game::How {
        let part = self
            .recordings
            .get(choice.recording)
            .and_then(|r| r.part)
            .filter(|_| self.made.is_none());
        let mut part = part.map(|[from, to]| (from, to));
        let mut over = None;
        if music || self.over {
            over = Some(part.unwrap_or((0.0, f64::INFINITY)));
            if let (true, Some([from, to])) = (music, self.marks) {
                over = Some((from, to));
                part = Some((part.map_or(0.0, |p| p.0), to));
            }
        }
        crate::game::How {
            volume: choice.volume,
            rate: choice.rate,
            part,
            over,
            music: music || self.counts_as == CountsAs::Music,
            ..crate::game::How::default()
        }
    }

    /// Brings every number within what's allowed.
    pub fn tidy(&mut self) {
        let made = Self::default();
        self.format = FORMAT;
        self.volume = within(self.volume, 0.0, crate::game::LOUDEST, made.volume);
        self.pitch_off = within(self.pitch_off, 0.0, MOST_PITCH_OFF, 0.0);
        self.volume_off = within(self.volume_off, 0.0, 1.0, 0.0);
        self.starts_over = within(self.starts_over, 0.05, 60.0, made.starts_over);
        self.gap = within(self.gap, 0.0, LONGEST_GAP, 0.0);
        self.marks = self.marks.and_then(stretch);
        if let Some(made) = &mut self.made {
            made.tidy();
        }
        self.recordings.truncate(MOST_RECORDINGS);
        for one in &mut self.recordings {
            one.volume = within(one.volume, 0.0, crate::game::LOUDEST, 1.0);
            one.part = one.part.and_then(stretch);
        }
        self.at_once = self.at_once.max(1);
    }
}

/// Reads a sound's file, its numbers brought within what's allowed, or says
/// why it can't be read.
pub fn read(text: &str) -> Result<Recipe, String> {
    if text.len() > MAX_BYTES {
        return Err("it's too big to be a sound's file".into());
    }
    let mut recipe: Recipe =
        toml::from_str(text).map_err(|why| format!("it can't be read: {}", why.message()))?;
    if recipe.format > FORMAT {
        return Err("it was made by a newer Cascade: update to open it".into());
    }
    recipe.tidy();
    recipe.at_once = recipe.at_once.min(MOST_AT_ONCE);
    Ok(recipe)
}

/// A sound as its file has it.
pub fn write(recipe: &Recipe) -> String {
    // Numbers and words always become text.
    toml::to_string(recipe).unwrap_or_default()
}
