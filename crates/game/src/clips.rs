//! Clips: a sprite's animations, kept in a clips file (`.canim`, TOML).
//! A clips file names its picture (by the Library's ID) and holds clips,
//! each a run of frames shown at a speed, once or over and over. A clip
//! can face several ways (one, four or eight directions), each with its
//! own frames; frames are pieces of the picture, by name. A clip's frame
//! can carry events ("step" on the frame a foot lands), which the game
//! will hear when the clip plays. Looks are other pictures cut the same
//! way (a red knight, a blue one), any of which a clip can be shown in.
//!
//! A clip can have hitboxes: boxes switched on for chosen frames, telling
//! game code what they strike (a sword's swing landing on the right
//! frame).
//!
//! A look plays clips ([`Playing`]): which clip, in which look, facing
//! which way, and since when, and [`Clips::shown`] says which piece of
//! which picture it shows at a time.

use serde::{Deserialize, Serialize};

/// A clips file's extension.
pub const EXTENSION: &str = "canim";
/// The file's format: a file newer than this is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a clips file may have.
pub const MAX_BYTES: usize = 4 << 20;
/// The most clips in a file.
pub const MOST_CLIPS: usize = 1000;
/// The most frames facing one way.
pub const MOST_FRAMES: usize = 1000;
/// The most events in a clip.
pub const MOST_EVENTS: usize = 1000;
/// The most moments on a clip's frames.
pub const MOST_MOMENTS: usize = 64;
/// The most sounds on a clip's frames.
pub const MOST_SOUNDS: usize = 200;
/// The most hitboxes in a clip.
pub const MOST_HITBOXES: usize = 16;
/// The most looks in a file.
pub const MOST_LOOKS: usize = 100;
/// A name's most letters.
pub const NAME_MAX: usize = 100;
/// The fastest and slowest a clip may play, in frames a second.
pub const FPS_RANGE: (f32, f32) = (0.1, 120.0);
/// The most steps (a frame's time at the clip's speed) one frame is held.
pub const LONGEST_HOLD: u32 = 16;

/// Why a clips file can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipsError(pub String);

impl std::fmt::Display for ClipsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ClipsError {}

/// Which way something faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Facing {
    /// To the right.
    Right,
    /// Down and to the right.
    DownRight,
    /// Down, towards the viewer.
    Down,
    /// Down and to the left.
    DownLeft,
    /// To the left.
    Left,
    /// Up and to the left.
    UpLeft,
    /// Up, away from the viewer.
    Up,
    /// Up and to the right.
    UpRight,
}

impl Facing {
    /// The facings a clip of `ways` directions has, in the pad's order.
    pub fn of(ways: Ways) -> &'static [Facing] {
        use Facing::*;
        match ways {
            Ways::One => &[Right],
            Ways::Four => &[Right, Down, Left, Up],
            Ways::Eight => &[Right, DownRight, Down, DownLeft, Left, UpLeft, Up, UpRight],
        }
    }

    /// The way `way` (across and up) points, the nearest of the eight;
    /// none when it points nowhere.
    pub fn toward(way: [f32; 2]) -> Option<Facing> {
        use Facing::*;
        if way == [0.0, 0.0] || way.iter().any(|v| !v.is_finite()) {
            return None;
        }
        // Eighths of a turn from the right, anticlockwise.
        let eighths = (way[1].atan2(way[0]) / std::f32::consts::FRAC_PI_4).round() as i32;
        Some(
            [Right, UpRight, Up, UpLeft, Left, DownLeft, Down, DownRight]
                [eighths.rem_euclid(8) as usize],
        )
    }

    /// Whether it's to the left, straight or slanting.
    pub fn is_left(self) -> bool {
        matches!(self, Self::Left | Self::DownLeft | Self::UpLeft)
    }

    /// The same way to the other side: right for left, and back.
    pub fn across(self) -> Self {
        match self {
            Self::Right => Self::Left,
            Self::DownRight => Self::DownLeft,
            Self::UpRight => Self::UpLeft,
            Self::Left => Self::Right,
            Self::DownLeft => Self::DownRight,
            Self::UpLeft => Self::UpRight,
            straight => straight,
        }
    }

    /// Its name, as people see it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Right => "Right",
            Self::DownRight => "Down right",
            Self::Down => "Down",
            Self::DownLeft => "Down left",
            Self::Left => "Left",
            Self::UpLeft => "Up left",
            Self::Up => "Up",
            Self::UpRight => "Up right",
        }
    }
}

/// How many ways a clip faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Ways {
    /// The same frames whichever way it faces.
    #[default]
    One,
    /// Right, down, left and up.
    Four,
    /// The four and the four between them.
    Eight,
}

/// One direction of a clip: which way it faces, and its frames, each a
/// piece of the picture by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Direction {
    /// Which way it faces.
    pub facing: Facing,
    /// Its frames, in order: pieces of the picture, by name.
    #[serde(default)]
    pub frames: Vec<String>,
}

/// Something that happens on a frame of a clip: its name, heard by the
/// game when that frame shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    /// The frame it's on, counted from 1.
    pub frame: u32,
    /// Its name, as the game hears it.
    pub name: String,
}

/// A sound played as a frame of a clip shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameSound {
    /// The frame it's on, counted from 1.
    pub frame: u32,
    /// The sound, by its file's key.
    pub sound: String,
    /// How loud: 1 as the sound is.
    #[serde(default = "one")]
    pub volume: f32,
}

/// A moment played on the entity as a frame of a clip shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameMoment {
    /// The frame it's on, counted from 1.
    pub frame: u32,
    /// The moment, by its file's key.
    pub moment: String,
    /// How strong: 1 as the moment is.
    #[serde(default = "one")]
    pub strength: f32,
}

fn one() -> f32 {
    1.0
}

/// One clip: an animation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    /// Its name: one of a kind in its file.
    pub name: String,
    /// Frames a second.
    #[serde(default = "eight")]
    pub fps: f32,
    /// Shown over and over, or once and then held on its last frame.
    #[serde(default = "yes", rename = "loop")]
    pub looping: bool,
    /// How many ways it faces.
    #[serde(default)]
    pub ways: Ways,
    /// Facing left it shows its frames for right, mirrored: for a character
    /// drawn the same on both sides. Its own frames for left are kept.
    #[serde(default, rename = "mirror", skip_serializing_if = "is_off")]
    pub mirrors: bool,
    /// Its frames for each way it faces.
    #[serde(default, rename = "direction")]
    pub directions: Vec<Direction>,
    /// What happens on its frames.
    #[serde(default, rename = "event", skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Event>,
    /// The sounds its frames play.
    #[serde(default, rename = "sound", skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<FrameSound>,
    /// The moments its frames play, on the entity.
    #[serde(default, rename = "moment", skip_serializing_if = "Vec::is_empty")]
    pub moments: Vec<FrameMoment>,
    /// The frames its trail is on for, counted from 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trail: Vec<u32>,
    /// Its hitboxes, each on for some of its frames.
    #[serde(default, rename = "hitbox", skip_serializing_if = "Vec::is_empty")]
    pub hitboxes: Vec<Hitbox>,
    /// How long each frame shows, by its place, in steps of the clip's
    /// speed (1 to [`LONGEST_HOLD`]): a frame held for 3 shows three times
    /// as long as one. A frame past the list shows for 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holds: Vec<u32>,
}

/// A hitbox: a box on a clip's chosen frames that strikes what it
/// overlaps (a sword's swing). Upright, `size` across and up at the
/// entity's size 1, its middle `offset` from the entity's place, mirroring
/// with the entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hitbox {
    /// Its name, as game code's `Hitbox` names it.
    pub name: String,
    /// Across and up, in units.
    pub size: [f32; 2],
    /// Its middle, from the entity's place.
    #[serde(default)]
    pub offset: [f32; 2],
    /// The frames it's on, counted from 1.
    pub frames: Vec<u32>,
    /// The layers whose colliders it strikes, one bit each (layer 1 is the
    /// lowest bit).
    #[serde(default = "first_layer")]
    pub layers: u16,
}

fn first_layer() -> u16 {
    crate::colliders::FIRST_LAYER
}

fn eight() -> f32 {
    8.0
}

fn yes() -> bool {
    true
}

fn is_off(on: &bool) -> bool {
    !*on
}

impl Clip {
    /// A clip named `name` facing one way with `frames`, at eight frames a
    /// second, looping.
    pub fn new(name: &str, frames: Vec<String>) -> Self {
        Self {
            name: name.to_string(),
            fps: eight(),
            looping: true,
            ways: Ways::One,
            mirrors: false,
            directions: vec![Direction {
                facing: Facing::Right,
                frames,
            }],
            events: Vec::new(),
            sounds: Vec::new(),
            moments: Vec::new(),
            trail: Vec::new(),
            hitboxes: Vec::new(),
            holds: Vec::new(),
        }
    }

    /// Faces `ways`: a direction for each of its facings, keeping the
    /// frames of those it had, a new one starting with none: until it has
    /// some, the nearest way's are shown.
    pub fn set_ways(&mut self, ways: Ways) {
        let old = std::mem::take(&mut self.directions);
        self.directions = Facing::of(ways)
            .iter()
            .map(|facing| {
                old.iter()
                    .find(|d| d.facing == *facing)
                    .cloned()
                    .unwrap_or_else(|| Direction {
                        facing: *facing,
                        frames: Vec::new(),
                    })
            })
            .collect();
        self.ways = ways;
    }

    /// The way whose frames are shown facing `facing`: right's for left in
    /// a clip that mirrors, else its own.
    pub fn drawn_way(&self, facing: Facing) -> Facing {
        if self.flips(facing) {
            facing.across()
        } else {
            facing
        }
    }

    /// Whether facing `facing` it's drawn mirrored.
    pub fn flips(&self, facing: Facing) -> bool {
        self.mirrors && self.ways != Ways::One && facing.is_left()
    }

    /// The frames kept for `facing` itself, none if it has none.
    pub fn own_frames(&self, facing: Facing) -> &[String] {
        let way = self.drawn_way(facing);
        self.directions
            .iter()
            .find(|d| d.facing == way)
            .map_or(&[], |d| d.frames.as_slice())
    }

    /// Adds `parts` (each a way and frames for it) after the frames each
    /// of those ways has, or in place of them with `replace`, facing `ways`
    /// or more.
    pub fn add_frames(&mut self, ways: Ways, parts: Vec<(Facing, Vec<String>)>, replace: bool) {
        if replace {
            self.holds.clear();
        }
        let most = if (self.ways as u8) < ways as u8 {
            ways
        } else {
            self.ways
        };
        self.set_ways(most);
        for (facing, frames) in parts {
            if let Some(way) = self.directions.iter_mut().find(|d| d.facing == facing) {
                if replace {
                    way.frames.clear();
                }
                way.frames.extend(frames);
                way.frames.truncate(MOST_FRAMES);
            }
        }
    }

    /// The frames shown facing `facing`: its own direction's, or the
    /// nearest one's that has any (a slant, in a clip of four ways, shows
    /// its side: right or left).
    pub fn frames(&self, facing: Facing) -> &[String] {
        let facing = self.drawn_way(facing);
        let order = Facing::of(Ways::Eight);
        let at = order.iter().position(|f| *f == facing).unwrap_or(0) as i32;
        let mirrors = self.mirrors && self.ways != Ways::One;
        self.directions
            .iter()
            .filter(|d| !d.frames.is_empty() && !(mirrors && d.facing.is_left()))
            .min_by_key(|d| {
                let there = order.iter().position(|f| *f == d.facing).unwrap_or(0) as i32;
                let apart = (there - at).rem_euclid(8);
                (
                    apart.min(8 - apart),
                    !matches!(d.facing, Facing::Right | Facing::Left),
                )
            })
            .map_or(&[], |d| d.frames.as_slice())
    }

    /// How many steps frame `at` shows for: 1 unless it's held longer.
    pub fn hold(&self, at: usize) -> u64 {
        u64::from(
            self.holds
                .get(at)
                .copied()
                .unwrap_or(1)
                .clamp(1, LONGEST_HOLD),
        )
    }

    /// Steps in a round of its first `count` frames.
    pub fn steps(&self, count: usize) -> u64 {
        (0..count).map(|at| self.hold(at)).sum()
    }

    /// The frame showing at step `step` of a round (less than [`steps`](Self::steps)),
    /// and whether that step is the frame's first.
    fn frame_of_step(&self, step: u64, count: usize) -> (usize, bool) {
        let mut start = 0;
        for at in 0..count {
            let hold = self.hold(at);
            if step < start + hold {
                return (at, step == start);
            }
            start += hold;
        }
        (count.saturating_sub(1), false)
    }

    /// Sets how long frame `at` shows, in steps, keeping the list no
    /// longer than it needs.
    pub fn set_hold(&mut self, at: usize, steps: u32) {
        let steps = steps.clamp(1, LONGEST_HOLD);
        if self.holds.len() <= at {
            if steps == 1 {
                return;
            }
            self.holds.resize(at + 1, 1);
        }
        self.holds[at] = steps;
        while self.holds.last() == Some(&1) {
            self.holds.pop();
        }
    }

    /// The frames (counted from 0, of `count`) that come to show after
    /// `after` seconds since the clip started, up to `upto` seconds: from
    /// its start, its first frame too, when `after` is none. A frame of a
    /// clip played once comes once; a looping clip's frames come at most
    /// once each.
    pub fn frames_between(&self, after: Option<f64>, upto: f64, count: usize) -> Vec<usize> {
        if count == 0 {
            return Vec::new();
        }
        let fps = f64::from(self.fps.clamp(FPS_RANGE.0, FPS_RANGE.1));
        // How many frames have gone by at `seconds`.
        let gone = |seconds: f64| -> u64 {
            let seconds = if seconds.is_finite() {
                seconds.max(0.0)
            } else {
                0.0
            };
            (seconds * fps).floor().min(u64::MAX as f64 / 2.0) as u64
        };
        let last = gone(upto);
        let first = after.map_or(0, |a| gone(a) + 1);
        if last < first {
            return Vec::new();
        }
        // In steps: a frame comes at its first step.
        let total = self.steps(count).max(1);
        let steps: Vec<u64> = if self.looping {
            let first = first.max((last + 1).saturating_sub(total));
            (first..=last).map(|k| k % total).collect()
        } else {
            (first..=last.min(total - 1)).collect()
        };
        steps
            .into_iter()
            .filter_map(|step| match self.frame_of_step(step, count) {
                (at, true) => Some(at),
                _ => None,
            })
            .collect()
    }

    /// Whether a clip played once, of `count` frames, comes to its end
    /// (its last frame's time is up) after `after` seconds (from its start
    /// if `None`), up to `upto` seconds: never for one that loops.
    pub fn ends_between(&self, after: Option<f64>, upto: f64, count: usize) -> bool {
        if self.looping || count == 0 {
            return false;
        }
        // Counted in frames gone by, as `frames_between` counts them, so it
        // ends exactly as its last frame's time is up there.
        let fps = f64::from(self.fps.clamp(FPS_RANGE.0, FPS_RANGE.1));
        let total = self.steps(count) as f64;
        let done = |seconds: f64| seconds.is_finite() && (seconds * fps).floor() >= total;
        done(upto) && !after.is_some_and(done)
    }

    /// Which frame (counted from 0) shows `seconds` after the clip started,
    /// of `count` frames: going round while it loops, held on the last
    /// once it's done.
    pub fn frame_at(&self, seconds: f64, count: usize) -> usize {
        if count == 0 {
            return 0;
        }
        let fps = f64::from(self.fps.clamp(FPS_RANGE.0, FPS_RANGE.1));
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        let shown = (seconds * fps).floor();
        let shown = if shown >= usize::MAX as f64 {
            usize::MAX
        } else {
            shown as usize
        };
        let total = self.steps(count).max(1);
        let step = shown as u64;
        if self.looping {
            self.frame_of_step(step % total, count).0
        } else if step >= total {
            count - 1
        } else {
            self.frame_of_step(step, count).0
        }
    }
}

/// A look: another picture cut the same way, by its ID, and its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipLook {
    /// Its name, as people see it.
    pub name: String,
    /// Its picture, by the Library's ID.
    pub picture: String,
}

/// What a look plays: a clips file, the clip playing, the file's look
/// it's shown in, the way it faces, and when the clip started.
#[derive(Debug, Clone, PartialEq)]
pub struct Playing {
    /// The clips file, by the Library's ID.
    pub file: String,
    /// The clip playing, by name.
    pub clip: String,
    /// The file's look it's shown in, by name; its own picture if none.
    pub look: Option<String>,
    /// Which way it faces: a clip of four or eight ways shows that
    /// direction's frames, or the nearest it has.
    pub facing: Facing,
    /// The game's time the clip started at, in seconds: 0 as placed.
    pub started: f64,
}

/// Starts the clips of the entities `ids` in `world` (their looks' and
/// their skeletons') at the game's time `now`: they arrive mid-game (made by game code, or in a level gone
/// to), so a clip played once plays from its first frame
/// and its end is heard, instead of counting from the game's start.
pub fn start_clips_now(
    world: &mut crate::world::World,
    ids: impl IntoIterator<Item = crate::world::EntityId>,
    now: f64,
) {
    set_started(world, ids, |_| now);
}

/// Carries on the clips of the entities `ids`, read from a saved game, at
/// the game's time `now`: each had played for as long as it started before
/// the game's start.
pub fn carry_clips_on(
    world: &mut crate::world::World,
    ids: impl IntoIterator<Item = crate::world::EntityId>,
    now: f64,
) {
    set_started(world, ids, |started| now + started.min(0.0));
}

/// Sets when each clip of the entities `ids` started, from when it did.
fn set_started(
    world: &mut crate::world::World,
    ids: impl IntoIterator<Item = crate::world::EntityId>,
    started: impl Fn(f64) -> f64,
) {
    for id in ids {
        let Some(entity) = world.get_mut(id) else {
            continue;
        };
        if let Some(playing) = entity.look.as_mut().and_then(|l| l.clips.as_mut()) {
            playing.started = started(playing.started);
        }
        if let Some(on) = &mut entity.skeleton {
            on.started = started(on.started);
        }
    }
}

impl Playing {
    /// Clip `clip` of the clips file `file`, in its own picture, facing
    /// right, from the game's start.
    pub fn new(file: &str, clip: &str) -> Self {
        Self {
            file: file.to_string(),
            clip: clip.to_string(),
            look: None,
            facing: Facing::Right,
            started: 0.0,
        }
    }
}

/// A clips file: its picture, its looks and its clips.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Clips {
    /// The format it was written in.
    #[serde(default = "format")]
    pub format: u32,
    /// The picture its frames are pieces of, by the Library's ID.
    #[serde(default)]
    pub picture: String,
    /// Other pictures cut the same way, any of which a clip can show.
    #[serde(default, rename = "look", skip_serializing_if = "Vec::is_empty")]
    pub looks: Vec<ClipLook>,
    /// The clips, in the order they were made.
    #[serde(default, rename = "clip")]
    pub clips: Vec<Clip>,
}

fn format() -> u32 {
    FORMAT
}

impl Clips {
    /// Renames the frames of its picture's pieces as `renames` says (old
    /// name to new), when its picture is `picture` (by ID): whether any
    /// changed.
    pub fn rename_pieces(
        &mut self,
        picture: &str,
        renames: &std::collections::BTreeMap<String, String>,
    ) -> bool {
        if self.picture != picture {
            return false;
        }
        let mut changed = false;
        for direction in self.clips.iter_mut().flat_map(|c| c.directions.iter_mut()) {
            for frame in &mut direction.frames {
                if let Some(now) = renames.get(frame.as_str()) {
                    frame.clone_from(now);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Clips of `picture` (its ID), with no clips yet.
    pub fn new(picture: &str) -> Self {
        Self {
            format: FORMAT,
            picture: picture.to_string(),
            looks: Vec::new(),
            clips: Vec::new(),
        }
    }

    /// The clip named `name`.
    pub fn clip(&self, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.name == name)
    }

    /// The picture (by its ID) and the piece of it (by name) `playing`
    /// shows at the game's time `time`: its clip's frame facing its way,
    /// in its look. None when its clip or look isn't in the file, or the
    /// clip has no frames.
    pub fn shown(&self, playing: &Playing, time: f64) -> Option<(&str, &str)> {
        let clip = self.clip(&playing.clip)?;
        let frames = clip.frames(playing.facing);
        let piece = frames.get(clip.frame_at(time - playing.started, frames.len()))?;
        let picture = match &playing.look {
            None => &self.picture,
            Some(name) => &self.looks.iter().find(|l| l.name == *name)?.picture,
        };
        Some((picture, piece))
    }

    /// Whether `playing` is drawn mirrored, facing the way it does.
    pub fn flips(&self, playing: &Playing) -> bool {
        self.clip(&playing.clip)
            .is_some_and(|clip| clip.flips(playing.facing))
    }

    /// The first name made from `stem` that no clip has: `stem`, then
    /// `stem2`, `stem3`…
    pub fn free_name(&self, stem: &str) -> String {
        if self.clip(stem).is_none() {
            return stem.to_string();
        }
        (2..)
            .map(|n| format!("{stem}{n}"))
            .find(|name| self.clip(name).is_none())
            .unwrap_or_else(|| stem.to_string())
    }
}

/// `clips` as a clips file's text.
pub fn write(clips: &Clips) -> String {
    toml::to_string(&Clips {
        format: FORMAT,
        ..clips.clone()
    })
    .unwrap_or_default()
}

/// The clips in a clips file's text, or why it can't be read: too big,
/// newer, damaged, too many of something, two clips of one name, a name
/// empty or too long, or a speed that isn't a number.
pub fn read(text: &str) -> Result<Clips, ClipsError> {
    if text.len() > MAX_BYTES {
        return Err(ClipsError(format!(
            "it's bigger than {} MB",
            MAX_BYTES >> 20
        )));
    }
    let clips: Clips =
        toml::from_str(text).map_err(|e| ClipsError(format!("it's damaged: {}", e.message())))?;
    if clips.format > FORMAT {
        return Err(ClipsError(
            "it was made by a newer Cascade Engine".to_string(),
        ));
    }
    if clips.clips.len() > MOST_CLIPS || clips.looks.len() > MOST_LOOKS {
        return Err(ClipsError(
            "it has too many animations or looks".to_string(),
        ));
    }
    let mut names = std::collections::HashSet::new();
    for clip in &clips.clips {
        named(&clip.name, "an animation")?;
        if !names.insert(clip.name.as_str()) {
            return Err(ClipsError(format!(
                "two animations are called {}",
                clip.name
            )));
        }
        if !clip.fps.is_finite() || clip.fps < FPS_RANGE.0 || clip.fps > FPS_RANGE.1 {
            return Err(ClipsError(format!(
                "{}'s speed isn't from 0.1 to 120 frames a second",
                clip.name
            )));
        }
        if clip.holds.len() > MOST_FRAMES
            || clip.holds.iter().any(|h| !(1..=LONGEST_HOLD).contains(h))
        {
            return Err(ClipsError(format!(
                "{}'s frames are held for 1 to {LONGEST_HOLD} steps each",
                clip.name
            )));
        }
        if clip.events.len() > MOST_EVENTS {
            return Err(ClipsError(format!("{} has too many events", clip.name)));
        }
        for event in &clip.events {
            named(&event.name, "an event")?;
        }
        if clip.sounds.len() > MOST_SOUNDS {
            return Err(ClipsError(format!("{} has too many sounds", clip.name)));
        }
        if clip
            .sounds
            .iter()
            .any(|s| !s.volume.is_finite() || !(0.0..=2.0).contains(&s.volume))
        {
            return Err(ClipsError(format!(
                "{}'s sounds are each 0 to 2 times as loud as made",
                clip.name
            )));
        }
        if clip.moments.len() > MOST_MOMENTS {
            return Err(ClipsError(format!("{} has too many moments", clip.name)));
        }
        let strongest = crate::moments::STRONGEST;
        if clip
            .moments
            .iter()
            .any(|m| !m.strength.is_finite() || !(0.0..=strongest).contains(&m.strength))
        {
            return Err(ClipsError(format!(
                "{}'s moments are each 0 to {strongest} times as strong as made",
                clip.name
            )));
        }
        if clip.hitboxes.len() > MOST_HITBOXES {
            return Err(ClipsError(format!(
                "{} has more than {MOST_HITBOXES} hitboxes",
                clip.name
            )));
        }
        for hitbox in &clip.hitboxes {
            named(&hitbox.name, "a hitbox")?;
            let biggest = crate::colliders::BIGGEST;
            let fine = |v: &f32, low: f32| v.is_finite() && (low..=biggest).contains(v);
            if !hitbox.size.iter().all(|v| fine(v, 0.0))
                || !hitbox.offset.iter().all(|v| fine(v, -biggest))
            {
                return Err(ClipsError(format!(
                    "{}'s hitbox {} is too big or not a number: up to {biggest} units",
                    clip.name, hitbox.name
                )));
            }
            if hitbox.frames.len() > MOST_FRAMES
                || hitbox
                    .frames
                    .iter()
                    .any(|f| *f == 0 || *f as usize > MOST_FRAMES)
            {
                return Err(ClipsError(format!(
                    "{}'s hitbox {} is on frames that can't be: frames count from 1",
                    clip.name, hitbox.name
                )));
            }
        }
        if clip.directions.len() > 8 || clip.directions.iter().any(|d| d.frames.len() > MOST_FRAMES)
        {
            return Err(ClipsError(format!(
                "{} has too many directions or frames",
                clip.name
            )));
        }
        for frame in clip.directions.iter().flat_map(|d| &d.frames) {
            named(frame, "a frame")?;
        }
    }
    for look in &clips.looks {
        named(&look.name, "a look")?;
    }
    Ok(clips)
}

/// Refuses a name that's empty or too long.
fn named(name: &str, what: &str) -> Result<(), ClipsError> {
    if name.trim().is_empty() || name.chars().count() > NAME_MAX {
        Err(ClipsError(format!(
            "{what}'s name must be 1 to {NAME_MAX} letters long"
        )))
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[path = "clips_tests.rs"]
mod tests;
