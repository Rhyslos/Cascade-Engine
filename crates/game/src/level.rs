//! Levels as text: a world's entities written to a file and read back.
//! The file is TOML, an entity a block, so it reads plainly and two
//! people's changes to a level merge in Git.
//!
//! ```toml
//! format = 1
//!
//! [[entity]]
//! name = "Knight"
//! position = [2.0, -0.5]
//! look = { picture = "knight" }
//!
//! [[entity]]
//! name = "Sword"
//! parent = 0
//! position = [0.4, 0.3]
//! rotation = 0.5
//! ```
//!
//! A look playing clips names them: `clips = { file = "<its ID>", clip =
//! "Walk", look = "Red", facing = "Down" }`, the last two left out as
//! made (its own picture, facing right).
//!
//! A collider is a box (`size` and `offset`, each `[across, up]`) or its
//! tile map's cells (`tiles = true`), or a line of points for ground
//! (`line = [[-1, 0], [1, 0.5]]`, each from the entity), with
//! `one_way = true` for one solid only from above, `layers = [1, 3]` for the layers it's on (left out
//! for layer 1 alone), and `carries = true` for one that carries what
//! stands on it: `[entity.collider]` under its entity. A circle has a `radius`
//! and an `offset`; a pill is a box with `pill = true`; an outline is
//! `outline = [[…], …]`. `turns = true` for a box that turns with its
//! entity, `rounded = 0.2` for round corners, `off = true` for one switched
//! off, and `surface = { grip = 0.6, bounce = 0.5 }` for what it's like to
//! touch, each part left out as made.
//!
//! A body is `[entity.body]`, each of its settings left out as made: how it
//! `moves` ("by hand" or "still"), its `weight`, share of `gravity`, and the
//! rest of its card; in a saved game, how it's `moving` and `spinning`,
//! whether it's `asleep`, and the number it was `born` with.
//!
//! A copy of a saved entity is `[entity.link]`: its file's ID, and the
//! parts it has as its own (`own = ["look"]`); only those parts are written
//! with it, and its children from the file aren't written at all.
//!
//! A parallax layer is `[entity.parallax]`: its `scroll` across and up,
//! and `repeat_across`, `repeat_up` and `in_front` when they're on.
//!
//! How an entity is drawn among the rest is `[entity.draw]`: its draw
//! `layer` by name (left out for its parent's, or the default layer), its
//! `order` in the layer and its `sort_point` above its feet (each left out
//! at 0).
//!
//! Text in the world is `[entity.text]`: its `words`, `size` (10 unless
//! written) and `colour` (white unless written).
//!
//! A projectile is `[entity.projectile]`: its `speed` and `range` (0 for none),
//! `stops_on_walls` and `stops_on_things` (true unless written), the `hits_layers` it
//! meets (left out for every layer), and `one_way`, how it meets one-way platforms:
//! `"from_above"` or `"never"` (left out for as if solid).
//!
//! A skeleton is `[entity.skeleton]`: its file's key, `file`, and the
//! skeleton's clip it plays, `clip` (left out for none). An effect is
//! `[entity.effect]`: its file's key, `file`, and `off` for one that waits.
//! A trail is `[entity.trail]`: either `copies` (how many) and `plain` (left
//! out for in its own colours) or a ribbon's `ends`, two points from the
//! entity; how long it `lasts`, its `colour`, `adds` for one that adds its
//! light, and `on` for one on from the start.
//! A sound is `[entity.sound]`: its file's key, `file`, how near it's heard
//! in `full` and how far off it fades out, `reach`, the seconds it waits
//! `between` plays (left out for one always playing), and `off`.
//!
//! A trigger zone is `[entity.zone]`: a box's `size` and `offset`, each
//! `[across, up]`, a circle's `radius` and `offset`, or a freeform
//! outline's `points` (`points = [[-1, 0], [1, 0], [0, 2]]`, each from the
//! entity, none for a zone whose shape is still to be drawn), and the
//! `layers` it notices (left out for layer 1 alone), as a collider's.
//!
//! A component written in code is `[[entity.code]]` under its entity, in
//! the order added: its `module`, and the `values` chosen for its fields
//! (`values = { speed = 6.5, start = [0, 2], idle = "Idle" }`), each as
//! plainly as TOML writes it, read by the field's type when the game
//! starts: whole numbers, numbers, true or false, words (an option's path
//! for a state), and lists of numbers (a vector's two, a colour's four).
//!
//! A link made in the editor is `[[entity.sends]]` under the entity that
//! sends the event, in the order made: the `event`, whose it is (`of`, a
//! component's module, left out for the entity's own), and where it goes:
//! the entity's number (`to`), its component (`module`) and `method`
//! (`{ event = "Entered", to = 3, module = "Door", method = "open" }`). A
//! link to an entity not saved with the level (one of a copy's children)
//! isn't written.
//!
//! A camera is `[entity.camera]` under its entity: `active = true` for the
//! one the game looks through, `dead_zone` and `smoothing`, and the
//! entities it `follows` and `stay_inside`s by their numbers, as a parent.
//!
//! The level's categories, names grouping entities in the editor's Level
//! list, are `categories = ["Enemies", "Props"]` at the top, in order, and
//! the screens shown as it starts `screens = ["Hud"]`, its music a
//! `[music]` section with `sound = "Battle"` (a sound's name in `SoundFile`)
//! and `volume = 0.6` (1 unless given); and
//! an entity with no parent in one has `category = "Enemies"`. They play no
//! part in the game. Its tags are `tags = ["Enemy", "Flying"]`, each once.
//!
//! An entity's parent is its number in the file, counting from 0. What's
//! as made (no turn, size 1, unmirrored, untinted, no flash, shown) is left
//! out. `hidden = true` is set by the Look card's Visible tickbox (hidden as
//! the game starts) or by game code; a look's `flash` only by game code,
//! and kept so a saved game comes back as it was.

use crate::clips::{Facing, Playing};
use crate::colliders::{BIGGEST, Collider, FIRST_LAYER, LAYERS, MOST_POINTS, Shape, Surface};
use crate::world::{EntityId, Look, Transform, World};
use crate::zones::ZoneShape;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The most categories a level has.
pub const MOST_CATEGORIES: usize = 1_000;

/// The format this version writes, and the newest it reads. Format 2
/// keeps a tile map's painted cells in the level, though it has a file.
pub const FORMAT: u32 = 2;

/// The largest level file read, in bytes.
pub const MAX_BYTES: usize = 32 << 20;

/// What levels from before the placeholder called the test slime.
const OLD_SLIME: &str = "slime";

/// The most entities a level holds.
pub const MAX_ENTITIES: usize = 200_000;

/// Why a level couldn't be read. Its words say what's wrong for the
/// person who opened it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelError(pub String);

impl std::fmt::Display for LevelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LevelError {}

/// A level's music as saved: a `[music]` section with its sound and volume.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedMusic {
    sound: String,
    #[serde(default = "full_volume")]
    volume: f32,
}

fn full_volume() -> f32 {
    1.0
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    categories: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    screens: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    music: Option<SavedMusic>,
    /// Its look's file, by its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    look: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    level_code: Vec<SavedComponent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    built_in: Option<String>,
    /// In a saved game: the pairs that never meet, by their numbers here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    never: Vec<[usize; 2]>,
    /// In a saved game: the bits lying about, and how long each has left.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lying: Vec<(usize, f64)>,
    /// In a saved game: what's carried, by its number and its carrier's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    carried: Vec<(usize, usize, crate::carrying::Hold)>,
    /// In a saved game: what was let go of, and who by, still in each other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    leaving: Vec<[usize; 2]>,
    /// In a saved game: who holds on to what.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    holding_on: Vec<[usize; 2]>,
    /// In a saved game: the gravity game code set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gravity: Option<[f32; 2]>,
    /// The same in a 3D game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pull: Option<crate::in3d::V3>,
    /// In a saved game: the look game code gave the picture, empty for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    look_now: Option<String>,
    /// How long wind and waves have gone on, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    blown: Option<f64>,
    #[serde(default, rename = "entity")]
    entities: Vec<Saved>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    category: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<usize>,
    /// Left out for one in a 3D level, whose place is in `in3d`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    position: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "is_zero")]
    rotation: f64,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    scale: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    flip_x: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    hidden: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    keeps_running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    look: Option<SavedLook>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tiles: Option<SavedTiles>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    collider: Option<SavedCollider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    camera: Option<SavedCamera>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parallax: Option<SavedParallax>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    zone: Option<SavedZone>,
    // A projectile was called a shot when it was made.
    #[serde(default, alias = "shot", skip_serializing_if = "Option::is_none")]
    projectile: Option<SavedProjectile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    skeleton: Option<SavedSkeleton>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    effect: Option<SavedEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    light: Option<SavedLight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trail: Option<SavedTrail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trace: Option<Box<crate::traces::Trace>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joint: Option<Box<crate::joints::Joint>>,
    /// How it breaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    breaks: Option<Box<crate::breaking::Breaks>>,
    /// Its strands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    strand: Option<Box<crate::strands::Strand>>,
    /// What it is in a 3D level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    in3d: Option<Box<crate::in3d::In3d>>,
    /// In a saved game: what its model is in the middle of striking with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    struck: Vec<SavedSwing>,
    /// Whose body its joint is joined to, by its number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    joined_to: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sound: Option<SavedSound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<SavedPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follows: Option<SavedFollows>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    walk: Option<SavedWalk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    camera_area: Option<SavedCameraArea>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    character: Option<SavedCharacter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body: Option<SavedBody>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<SavedText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    draw: Option<SavedDraw>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    code: Vec<SavedComponent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sends: Vec<SavedSend>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    link: Option<SavedLink>,
}

/// A strike of a 3D model's animation that's on: its name, where it was, and
/// whom it has struck, by their numbers.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedSwing {
    with: String,
    ends: [crate::in3d::V3; 2],
    who: Vec<usize>,
}

/// A link made in the editor, as written under the entity sending it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedSend {
    event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    of: Option<String>,
    to: usize,
    module: String,
    method: String,
}

/// A component written in code, as written: its module and the values
/// chosen for its fields.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedComponent {
    module: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    values: BTreeMap<String, toml::Value>,
}

/// A copy's link to its saved entity file, as written: the file's ID and
/// the parts it has as its own.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedLink {
    file: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    own: Vec<String>,
}

/// A parallax layer as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedParallax {
    scroll: [f64; 2],
    #[serde(default, skip_serializing_if = "is_false")]
    repeat_across: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    repeat_up: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    in_front: bool,
}

/// A trigger zone as written: its box and the layers it notices.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedZone {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    points: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    offset: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layers: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "is_false")]
    zones: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    area: Option<Box<crate::areas::ZoneArea>>,
}

/// A path as written: its points, and whether it's closed.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedPath {
    points: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "is_false")]
    closed: bool,
}

/// A path follower as written: the path's entity by its number in the
/// file, as a parent is, and its settings.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedFollows {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<usize>,
    speed: f64,
    goes: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    start: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    wait: f64,
    // Where it is while the game plays, kept in a saved game: written only
    // once the game has moved it, so a level saved in the editor has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    along: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    paused: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    backwards: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    waiting: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    ended: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_point: Option<usize>,
}

/// The way someone's walking, in a saved game: the points still ahead, the
/// next one last.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedWalk {
    ahead: Vec<[f64; 2]>,
    speed: f64,
}

/// A placed sound as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedSound {
    file: String,
    full: f64,
    reach: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    between: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "is_false")]
    off: bool,
}

/// A light as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedLight {
    reach: f64,
    colour: [f64; 3],
    #[serde(default, skip_serializing_if = "is_false")]
    flickers: bool,
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    on: bool,
}

/// A trail as written: copies, or a ribbon's ends.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedTrail {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    copies: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    plain: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ends: Option<[[f64; 2]; 2]>,
    lasts: f64,
    colour: [f64; 4],
    #[serde(default, skip_serializing_if = "is_false")]
    adds: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    on: bool,
}

/// `trail` as a level writes it.
fn trail_written(trail: &crate::trails::Trail) -> SavedTrail {
    use crate::trails::Kind;
    let (copies, plain, ends) = match trail.kind {
        Kind::Copies { count, plain } => (Some(count), plain, None),
        Kind::Ribbon { ends } => (None, false, Some(ends.map(|e| e.map(written)))),
    };
    SavedTrail {
        copies,
        plain,
        ends,
        lasts: written(trail.lasts),
        colour: trail.colour.map(written),
        adds: trail.adds,
        on: trail.on,
    }
}

/// A trail as a level wrote it, or what's wrong with it.
fn trail_read(saved: &SavedTrail) -> Result<crate::trails::Trail, String> {
    use crate::trails::Kind;
    let kind = match (saved.copies, saved.ends) {
        (Some(count), None) => Kind::Copies {
            count,
            plain: saved.plain,
        },
        (None, Some(ends)) => Kind::Ribbon {
            ends: ends.map(|e| e.map(|v| v as f32)),
        },
        _ => return Err("it needs either how many copies, or a ribbon's two ends".to_string()),
    };
    let trail = crate::trails::Trail {
        kind,
        lasts: saved.lasts as f32,
        colour: saved.colour.map(|c| c as f32),
        adds: saved.adds,
        on: saved.on,
    };
    crate::trails::trail_problem(&trail).map_or(Ok(trail), Err)
}

/// An effect as written: its file's key, and whether it waits.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedEffect {
    file: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    off: bool,
}

/// A skeleton as written: its file's key.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedSkeleton {
    file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clip: Option<String>,
    // In a saved game: how long its clip has played, in seconds, and the
    // turns and pieces game code gave its bones ("" for a whole picture).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    played: Option<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    turns: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pieces: BTreeMap<String, String>,
    // In a saved game: its limp bones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    limp: Option<SavedLimp>,
}

/// Limp bones, in a saved game.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedLimp {
    /// Each one's limb, by its number.
    limbs: BTreeMap<String, usize>,
    turns: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    whole: bool,
    stiff: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lasts: Option<f64>,
    /// Those loosened for good, while the rest only stagger.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    loose: BTreeSet<String>,
    /// Getting up: seconds left and in all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rising: Option<[f64; 2]>,
    /// Where it comes from and where it'll stand, getting up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    way: Option<[[f64; 2]; 2]>,
    was_on: [bool; 2],
}

/// Text in the world as written: its words, its size (10 left out) and
/// its colour (white left out).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedText {
    words: String,
    #[serde(default = "ten", skip_serializing_if = "is_ten")]
    size: f64,
    #[serde(default = "white", skip_serializing_if = "is_white")]
    colour: [f64; 4],
    #[serde(default, skip_serializing_if = "is_origin")]
    offset: [f64; 2],
}

/// How an entity is drawn, as written: its layer by name, its order and
/// its sort point, each left out when it's not said.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedDraw {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layer: Option<String>,
    #[serde(default, skip_serializing_if = "is_zero_whole")]
    order: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    sort_point: f64,
}

fn is_zero_whole(v: &i32) -> bool {
    *v == 0
}

fn ten() -> f64 {
    10.0
}
fn is_ten(v: &f64) -> bool {
    *v == 10.0
}

/// A projectile as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedProjectile {
    speed: f64,
    range: f64,
    #[serde(default = "yes")]
    stops_on_walls: bool,
    #[serde(default = "yes")]
    stops_on_things: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hits_layers: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    one_way: Option<String>,
    // Its flight so far, in a saved game: how far, and what it has met.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gone: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    met: Vec<usize>,
}

/// How a projectile meets one-way platforms, as written: left out for as
/// if solid.
fn saved_one_way(one_way: crate::rays::OneWay) -> Option<String> {
    match one_way {
        crate::rays::OneWay::Always => None,
        crate::rays::OneWay::FromAbove => Some("from_above".to_string()),
        crate::rays::OneWay::Never => Some("never".to_string()),
    }
}

fn is_yes(on: &bool) -> bool {
    *on
}

fn yes() -> bool {
    true
}

/// A camera as written: what it follows and stays inside by their numbers
/// in the file, as a parent is.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedCamera {
    #[serde(default, skip_serializing_if = "is_false")]
    active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follows: Option<usize>,
    dead_zone: [f64; 2],
    smoothing: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stay_inside: Option<usize>,
    #[serde(default, skip_serializing_if = "is_false")]
    areas: bool,
    #[serde(default, skip_serializing_if = "is_origin")]
    offset: [f64; 2],
}

/// Whether an offset is none.
fn is_origin(offset: &[f64; 2]) -> bool {
    *offset == [0.0, 0.0]
}

/// The farthest a text may sit from its entity, each way, in units.
const BIGGEST_OFFSET: f32 = 10_000.0;

/// A ready-made character as written: its card's settings.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedCharacter {
    run_speed: f64,
    speed_up: f64,
    slow_down: f64,
    jump_height: f64,
    time_up: f64,
    lower_jump: bool,
    grace: f64,
    early_press: f64,
    fastest_fall: f64,
    moves: String,
    jump: String,
    #[serde(default = "yes")]
    on: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    top_down: bool,
    // Seen from above: its look turned and its clips played.
    #[serde(default, skip_serializing_if = "is_false")]
    turns: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    walk_clip: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    stand_clip: String,
    // Full movement: each left out as made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    climbs: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    steepest: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    even: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    leans: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pushes: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    weight: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    firm: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keeps: Option<String>,
    // How it's moving, in a saved game.
    #[serde(default, skip_serializing_if = "is_origin")]
    moving: [f64; 2],
    #[serde(default, skip_serializing_if = "is_origin")]
    pushed: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drift: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    rising: bool,
}

/// A body as written: what's not as made, and how it's going in a saved
/// game.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SavedBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    moves: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    off: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    weight: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gravity: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    slows: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    spin_slows: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    drag: Option<f64>,
    #[serde(skip_serializing_if = "is_origin")]
    push: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    twist: Option<f64>,
    #[serde(skip_serializing_if = "is_false")]
    lock_across: bool,
    #[serde(skip_serializing_if = "is_false")]
    lock_up: bool,
    #[serde(skip_serializing_if = "is_false")]
    upright: bool,
    #[serde(skip_serializing_if = "is_false")]
    fast: bool,
    #[serde(skip_serializing_if = "is_false")]
    never_sleeps: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    middle: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    turning: Option<f64>,
    // How it's going, in a saved game.
    #[serde(skip_serializing_if = "is_origin")]
    moving: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    spinning: Option<f64>,
    #[serde(skip_serializing_if = "is_false")]
    asleep: bool,
    #[serde(skip_serializing_if = "is_false")]
    frozen: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    born: Option<u64>,
}

/// `body` as written, `played` for a saved game.
fn saved_body(body: &crate::body::Body, played: bool) -> SavedBody {
    let made = crate::body::Body::default();
    let other = |v: f32, made: f32| (v != made).then(|| written(v));
    SavedBody {
        moves: (body.moves != made.moves).then(|| body.moves.word().to_string()),
        off: !body.on,
        weight: body.weight.map(written),
        gravity: other(body.gravity, made.gravity),
        slows: other(body.slows, made.slows),
        spin_slows: other(body.spin_slows, made.spin_slows),
        drag: other(body.drag, made.drag),
        push: body.push.map(written),
        twist: other(body.twist, made.twist),
        lock_across: body.lock[0],
        lock_up: body.lock[1],
        upright: body.upright,
        fast: body.fast,
        never_sleeps: !body.sleeps,
        middle: body.middle.map(|m| m.map(written)),
        turning: body.turning.map(written),
        moving: if played {
            body.moving.map(written)
        } else {
            [0.0; 2]
        },
        spinning: if played {
            other(body.spinning, 0.0)
        } else {
            None
        },
        asleep: played && body.asleep,
        frozen: played && body.frozen,
        born: (played && body.born != 0).then_some(body.born),
    }
}

/// The body `saved` of entity `n`.
fn read_body(saved: &SavedBody, n: usize) -> Result<crate::body::Body, LevelError> {
    use crate::body::{Body, Moves};
    let made = Body::default();
    let or = |v: Option<f64>, made: f32| v.map_or(made, |v| v as f32);
    let moves = match &saved.moves {
        None => Moves::Falls,
        Some(word) => Moves::named(word).ok_or_else(|| {
            LevelError(format!(
                "entity {n}'s body moves \"{word}\", which is none of falls, by hand and still"
            ))
        })?,
    };
    let body = Body {
        moves,
        on: !saved.off,
        weight: saved.weight.map(|v| v as f32),
        gravity: or(saved.gravity, made.gravity),
        slows: or(saved.slows, made.slows),
        spin_slows: or(saved.spin_slows, made.spin_slows),
        drag: or(saved.drag, made.drag),
        push: saved.push.map(|v| v as f32),
        twist: or(saved.twist, made.twist),
        lock: [saved.lock_across, saved.lock_up],
        upright: saved.upright,
        fast: saved.fast,
        sleeps: !saved.never_sleeps,
        middle: saved.middle.map(|m| m.map(|v| v as f32)),
        turning: saved.turning.map(|v| v as f32),
        moving: saved.moving.map(|v| v as f32),
        spinning: or(saved.spinning, 0.0),
        asleep: saved.asleep,
        frozen: saved.frozen,
        born: saved.born.unwrap_or(0),
    };
    match crate::body::body_problem(&body) {
        Some(why) => Err(LevelError(format!("entity {n}'s body: {why}"))),
        None => Ok(body),
    }
}

/// What a collider is like to touch, as written: what's not as made.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SavedSurface {
    #[serde(skip_serializing_if = "String::is_empty")]
    material: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    grip: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bounce: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rolls: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    along: Option<f64>,
    #[serde(skip_serializing_if = "is_false")]
    wins: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    heavy: Option<f64>,
}

fn saved_surface(surface: &Surface) -> SavedSurface {
    let made = Surface::default();
    let other = |v: f32, made: f32| (v != made).then(|| written(v));
    SavedSurface {
        material: surface.material.clone(),
        grip: other(surface.grip, made.grip),
        bounce: other(surface.bounce, made.bounce),
        rolls: other(surface.rolls, made.rolls),
        along: other(surface.along, made.along),
        wins: surface.wins,
        heavy: other(surface.heavy, made.heavy),
    }
}

fn read_surface(saved: &SavedSurface, n: usize) -> Result<Surface, LevelError> {
    let made = Surface::default();
    let or = |v: Option<f64>, made: f32| v.map_or(made, |v| v as f32);
    let surface = Surface {
        material: saved.material.clone(),
        grip: or(saved.grip, made.grip),
        bounce: or(saved.bounce, made.bounce),
        rolls: or(saved.rolls, made.rolls),
        along: or(saved.along, made.along),
        wins: saved.wins,
        heavy: or(saved.heavy, made.heavy),
    };
    match surface.problem() {
        Some(why) => Err(LevelError(format!("entity {n}'s collider: {why}"))),
        None => Ok(surface),
    }
}

/// A camera area as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedCameraArea {
    size: [f64; 2],
    #[serde(default)]
    offset: [f64; 2],
    #[serde(default)]
    slide: f64,
}

/// A collider as written: a box's size and offset, or its tile map's
/// cells.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedCollider {
    #[serde(default, skip_serializing_if = "is_false")]
    tiles: bool,
    /// A circle's, from its middle to its edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    radius: Option<f64>,
    /// The box is a pill, its shorter ends round.
    #[serde(default, skip_serializing_if = "is_false")]
    pill: bool,
    /// An outline's points, each from the entity's place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outline: Option<Vec<[f64; 2]>>,
    /// The outlines of its holes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    holes: Vec<Vec<[f64; 2]>>,
    /// A box that turns with its entity.
    #[serde(default, skip_serializing_if = "is_false")]
    turns: bool,
    /// How round a box's corners are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rounded: Option<f64>,
    /// It's switched off, blocking nothing.
    #[serde(default, skip_serializing_if = "is_false")]
    off: bool,
    /// The tags of what it never meets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    never: Vec<String>,
    /// What it's like to touch, when it isn't as made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    surface: Option<SavedSurface>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    offset: Option<[f64; 2]>,
    /// A line's points, each from the entity's place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    line: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "is_false")]
    one_way: bool,
    /// The layers it's on, by number (1 to 16); left out for layer 1
    /// alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    layers: Option<Vec<i64>>,
    /// Carries what stands on it; left out when it doesn't.
    #[serde(default, skip_serializing_if = "is_false")]
    carries: bool,
    /// A collider of tiles' tiles walked over (a floor), by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    walked_over: Vec<String>,
}

/// A cell's value as written: its cell, the value's name and what it is.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedCellValue {
    at: [i32; 2],
    name: String,
    value: crate::tiles::CellValue,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedTiles {
    /// Its tile map file, by the Library's ID; its picture and cells' size
    /// are kept here only for a map without a file. Its painted cells are
    /// the level's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    file: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    picture: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cell: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    names: Vec<String>,
    /// How each of `names` is turned, when any is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    turns: Vec<u8>,
    /// Each painted cell: across, up, and its tile's place in `names`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cells: Vec<[i32; 3]>,
    /// The values its cells keep, each set one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    values: Vec<SavedCellValue>,
}

/// The widest and tallest part of a picture a look is cut to, in pixels:
/// no picture is bigger.
const MOST_CUT: u32 = 8192;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedLook {
    picture: String,
    #[serde(default = "white", skip_serializing_if = "is_white")]
    tint: [f64; 4],
    #[serde(default, skip_serializing_if = "is_clear")]
    flash: [f64; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    piece: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cut: Option<[u32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clips: Option<SavedPlaying>,
    #[serde(default = "unstretched", skip_serializing_if = "is_unstretched")]
    stretch: [f64; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    palette: Option<Box<str>>,
    /// In a saved game: the only pieces of it that show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shard: Option<Vec<Vec<[f64; 2]>>>,
}

fn unstretched() -> [f64; 2] {
    [1.0, 1.0]
}
fn is_unstretched(stretch: &[f64; 2]) -> bool {
    *stretch == [1.0, 1.0]
}

/// The clips a look plays, as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedPlaying {
    file: String,
    clip: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    look: Option<String>,
    #[serde(default = "right", skip_serializing_if = "is_right")]
    facing: Facing,
    // How long it has played, in seconds, in a saved game: a level starts
    // its clips itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    played: Option<f64>,
}

fn right() -> Facing {
    Facing::Right
}
fn is_right(facing: &Facing) -> bool {
    *facing == Facing::Right
}

fn one() -> f64 {
    1.0
}
fn white() -> [f64; 4] {
    [1.0; 4]
}
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}
fn is_one(v: &f64) -> bool {
    *v == 1.0
}
fn is_false(v: &bool) -> bool {
    !v
}
fn is_white(v: &[f64; 4]) -> bool {
    *v == [1.0; 4]
}
fn is_clear(v: &[f64; 4]) -> bool {
    v[3] == 0.0
}

/// A number as written: the shortest decimal that reads back as the same
/// `f32`, so a file shows `0.1`, not `0.10000000149011612`.
fn written(v: f32) -> f64 {
    format!("{v}").parse().unwrap_or(0.0)
}

/// A collider's points as read, at least `least` of them: `what` they are.
fn read_points(
    points: &[[f64; 2]],
    what: &str,
    least: usize,
    n: usize,
) -> Result<Vec<[f32; 2]>, LevelError> {
    if !(least..=MOST_POINTS).contains(&points.len()) {
        return Err(LevelError(format!(
            "entity {n}'s collider {what} has {} points, and it has from {least} to {MOST_POINTS}",
            points.len()
        )));
    }
    points
        .iter()
        .map(|p| {
            let point = [
                read_number(p[0], "collider", n)?,
                read_number(p[1], "collider", n)?,
            ];
            if point.iter().any(|v| v.abs() > BIGGEST) {
                return Err(LevelError(format!(
                    "entity {n}'s collider {what} goes farther than {BIGGEST} units from it"
                )));
            }
            Ok(point)
        })
        .collect()
}

/// A number as read, refusing ones that aren't numbers or don't fit.
fn read_number(v: f64, what: &str, n: usize) -> Result<f32, LevelError> {
    let v = v as f32;
    if v.is_finite() {
        Ok(v)
    } else {
        Err(LevelError(format!(
            "entity {n}'s {what} isn't a number that fits"
        )))
    }
}

/// When a clip that had `played` for so many seconds started, from the
/// moment it's read.
fn read_played(played: Option<f64>) -> f64 {
    0.0 - played.filter(|p| p.is_finite()).unwrap_or(0.0).max(0.0)
}

/// `world` as a level file's text. Parents come before their children.
pub fn write(world: &World) -> String {
    write_numbered(world).0
}

/// The most bytes a saved entity's built-in code may have.
pub const MOST_BUILT_IN: usize = 1 << 20;

/// As [`write`], for keeping in a file, with a saved entity file's built-in
/// code: game code kept inside the file (`built_in = "…"`), run as one of
/// the game's files and shared by every copy. Refused, saying which entity
/// and why, when the text couldn't be read again.
pub fn write_with_built_in(world: &World, built_in: Option<&str>) -> Result<String, LevelError> {
    let (file, order) = file_of(world, built_in.map(str::to_string), None);
    text_to_keep(world, &file, &order)
}

/// A world as a saved game keeps it, at the game's time `now`, with its
/// entities in the order written: copies whole, as the game's own entities,
/// and what moves and plays where it has got to. Refused as
/// [`write_with_built_in`] is.
pub fn write_played(world: &World, now: f64) -> Result<(String, Vec<EntityId>), LevelError> {
    let (file, order) = file_of(world, None, Some(now));
    Ok((text_to_keep(world, &file, &order)?, order))
}

/// `file`'s text, once it's sure to read back; `order` is `world`'s
/// entities by their numbers in it, for naming one that wouldn't.
fn text_to_keep(world: &World, file: &File, order: &[EntityId]) -> Result<String, LevelError> {
    made(file).map_err(|why| LevelError(by_name(&why.0, world, order)))?;
    let text = toml::to_string(file).map_err(|why| LevelError(why.to_string()))?;
    if text.len() > MAX_BYTES {
        return Err(LevelError(format!(
            "it would be bigger than {} MB, the most a level may be",
            MAX_BYTES >> 20
        )));
    }
    Ok(text)
}

/// `words` with each `entity 3` as that entity's name.
fn by_name(words: &str, world: &World, order: &[EntityId]) -> String {
    let mut parts = words.split("entity ");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let digits = part.len() - part.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let name = part[..digits]
            .parse::<usize>()
            .ok()
            .and_then(|n| world.get(*order.get(n)?))
            .map(|e| e.name.as_str());
        match name {
            Some(name) => {
                out.push_str(name);
                out.push_str(&part[digits..]);
            }
            None => {
                out.push_str("entity ");
                out.push_str(part);
            }
        }
    }
    out
}

/// The built-in code a saved entity file's text keeps, if any, or why the
/// file can't be read.
pub fn built_in(text: &str) -> Result<Option<String>, LevelError> {
    if text.len() > MAX_BYTES {
        return Err(LevelError(format!(
            "it's bigger than {} MB",
            MAX_BYTES >> 20
        )));
    }
    let file: File = toml::from_str(text).map_err(|e| LevelError(e.message().to_string()))?;
    match file.built_in {
        Some(code) if code.len() > MOST_BUILT_IN => Err(LevelError(format!(
            "its built-in code is bigger than {} MB",
            MOST_BUILT_IN >> 20
        ))),
        code => Ok(code),
    }
}

/// As [`write`], with the entities in the order written: the `n`th is the
/// one [`read_numbered`] gives back `n`th.
pub fn write_numbered(world: &World) -> (String, Vec<EntityId>) {
    let (file, order) = file_of(world, None, None);
    (toml::to_string(&file).unwrap_or_default(), order)
}

/// `world` as a level file holds it, with its entities in the order
/// written; `played` is the game's time when it's for a saved game.
fn file_of(world: &World, built_in: Option<String>, played: Option<f64>) -> (File, Vec<EntityId>) {
    let since = |started: f64| played.map(|now| (now - started).max(0.0));
    let mut order: Vec<EntityId> = Vec::with_capacity(world.len());
    let mut stack: Vec<EntityId> = world
        .iter()
        .filter(|(_, e)| e.parent().is_none())
        // Limbs in 3D are made again from who's limp.
        .filter(|(_, e)| e.in3d.as_ref().is_none_or(|is| is.limb.is_none()))
        .map(|(id, _)| id)
        .collect();
    stack.reverse();
    while let Some(id) = stack.pop() {
        order.push(id);
        if let Some(entity) = world.get(id) {
            // A copy's children from its file are the file's, not saved.
            stack.extend(
                entity
                    .children()
                    .iter()
                    .rev()
                    .filter(|c| played.is_some() || !world.get(**c).is_some_and(|e| e.in_copy)),
            );
        }
    }
    let number: HashMap<EntityId, usize> =
        order.iter().enumerate().map(|(n, id)| (*id, n)).collect();
    let entities = order
        .iter()
        .filter_map(|id| {
            let entity = world.get(*id)?;
            let entity = if played.is_some() {
                std::borrow::Cow::Borrowed(entity)
            } else {
                as_saved(entity)
            };
            Some((*id, entity, world.local(*id)?))
        })
        .map(|(id, entity, local)| Saved {
            link: entity
                .link
                .as_ref()
                .filter(|_| played.is_none())
                .map(|link| SavedLink {
                    file: link.file.clone(),
                    own: link.own.iter().map(|p| p.word().to_string()).collect(),
                }),
            name: entity.name.clone(),
            category: entity
                .category
                .clone()
                .filter(|c| entity.parent().is_none() && world.categories.contains(c)),
            tags: entity.tags.clone(),
            parent: entity.parent().and_then(|p| number.get(&p).copied()),
            position: (entity.in3d.is_none()).then(|| local.position.map(written)),
            rotation: written(local.rotation),
            scale: written(local.scale),
            flip_x: local.flip_x,
            hidden: entity.hidden,
            keeps_running: entity.keeps_running,
            look: entity.look.as_ref().map(|look| SavedLook {
                picture: look.picture.clone(),
                tint: look.tint.map(written),
                flash: look.flash.map(written),
                piece: look.piece.clone(),
                cut: look.cut_part(),
                clips: look.clips.as_ref().map(|playing| SavedPlaying {
                    file: playing.file.clone(),
                    clip: playing.clip.clone(),
                    look: playing.look.clone(),
                    facing: playing.facing,
                    played: since(playing.started),
                }),
                stretch: look.stretch.map(written),
                palette: look.palette.clone(),
                shard: look.shard.as_ref().map(|shard| {
                    let pieces = shard.iter();
                    pieces
                        .map(|p| p.iter().map(|c| c.map(written)).collect())
                        .collect()
                }),
            }),
            collider: entity.collider.as_ref().map(|collider| {
                let points =
                    |points: &[[f32; 2]]| Some(points.iter().map(|p| p.map(written)).collect());
                let mut saved = SavedCollider {
                    tiles: false,
                    radius: None,
                    pill: false,
                    outline: None,
                    holes: Vec::new(),
                    turns: collider.turns,
                    rounded: (collider.rounded != 0.0).then(|| written(collider.rounded)),
                    off: !collider.on,
                    never: collider.never.clone(),
                    surface: collider.surface.as_deref().map(saved_surface),
                    size: None,
                    offset: None,
                    line: None,
                    one_way: collider.one_way,
                    layers: saved_layers(collider.layers),
                    carries: collider.carries,
                    walked_over: Vec::new(),
                };
                match &collider.shape {
                    Shape::Box { size, offset } => {
                        saved.size = Some(size.map(written));
                        saved.offset = Some(offset.map(written));
                    }
                    Shape::Circle { radius, offset } => {
                        saved.radius = Some(written(*radius));
                        saved.offset = Some(offset.map(written));
                    }
                    Shape::Pill { size, offset } => {
                        saved.pill = true;
                        saved.size = Some(size.map(written));
                        saved.offset = Some(offset.map(written));
                    }
                    Shape::Outline { points: all, holes } => {
                        saved.outline = points(all);
                        saved.holes = holes.iter().filter_map(|h| points(h)).collect();
                    }
                    Shape::Tiles => {
                        saved.tiles = true;
                        saved.walked_over.clone_from(&collider.walked_over);
                    }
                    Shape::Line { points: all } => {
                        saved.one_way = false;
                        saved.line = points(all);
                    }
                }
                saved
            }),
            code: entity.code.iter().map(saved_component).collect(),
            sends: entity
                .links
                .iter()
                .filter_map(|link| {
                    Some(SavedSend {
                        event: link.event.clone(),
                        of: (link.from != crate::links::ENTITY).then(|| link.from.clone()),
                        to: *number.get(&link.to)?,
                        module: link.module.clone(),
                        method: link.method.clone(),
                    })
                })
                .collect(),
            parallax: entity.parallax.map(|layer| SavedParallax {
                scroll: layer.scroll.map(written),
                repeat_across: layer.repeat[0],
                repeat_up: layer.repeat[1],
                in_front: layer.in_front,
            }),
            zone: entity.zone.as_ref().map(|zone| {
                let mut saved = SavedZone {
                    size: None,
                    radius: None,
                    points: None,
                    offset: None,
                    layers: saved_layers(zone.layers),
                    zones: zone.zones,
                    area: zone.area.clone(),
                };
                match &zone.shape {
                    ZoneShape::Box { size, offset } => {
                        saved.size = Some(size.map(written));
                        saved.offset = Some(offset.map(written));
                    }
                    ZoneShape::Circle { radius, offset } => {
                        saved.radius = Some(written(*radius));
                        saved.offset = Some(offset.map(written));
                    }
                    ZoneShape::Freeform { points } => {
                        saved.points = Some(points.iter().map(|p| p.map(written)).collect());
                    }
                }
                saved
            }),
            projectile: entity
                .projectile
                .as_ref()
                .map(|projectile| SavedProjectile {
                    speed: written(projectile.speed),
                    range: written(projectile.range),
                    stops_on_walls: projectile.stops_on_walls,
                    stops_on_things: projectile.stops_on_things,
                    hits_layers: (projectile.layers != u16::MAX)
                        .then(|| saved_layers(projectile.layers).unwrap_or_else(|| vec![1])),
                    one_way: saved_one_way(projectile.one_way),
                    gone: (played.is_some() && projectile.started)
                        .then(|| written(projectile.gone)),
                    met: played.map_or_else(Vec::new, |_| {
                        let met = projectile.met.iter();
                        met.filter_map(|id| number.get(id).copied()).collect()
                    }),
                }),
            skeleton: entity.skeleton.as_deref().map(|skeleton| {
                let mut saved = SavedSkeleton {
                    file: skeleton.file.clone(),
                    clip: skeleton.clip.clone(),
                    played: since(skeleton.started),
                    turns: BTreeMap::new(),
                    pieces: BTreeMap::new(),
                    limp: None,
                };
                if played.is_some() {
                    saved.limp = skeleton.limp.as_deref().map(|limp| {
                        let limbs = limp.limbs.iter();
                        let turns = limp.turns.iter();
                        let way = limp.rising.and_then(|r| Some([r.from?, r.to?]));
                        SavedLimp {
                            limbs: limbs
                                .filter_map(|(b, id)| Some((b.clone(), *number.get(id)?)))
                                .collect(),
                            turns: turns.map(|(b, t)| (b.clone(), written(*t))).collect(),
                            whole: limp.whole,
                            stiff: written(limp.stiff),
                            lasts: limp.lasts.map(written),
                            loose: limp.loose.clone(),
                            rising: limp.rising.map(|r| [r.left, r.over].map(written)),
                            way: way.map(|w| w.map(|p| p.map(written))),
                            was_on: limp.was_on,
                        }
                    });
                    let turns = skeleton.turns.iter();
                    saved.turns = turns.map(|(bone, t)| (bone.clone(), written(*t))).collect();
                    let pieces = skeleton.pieces.iter();
                    saved.pieces = pieces
                        .map(|(bone, piece)| (bone.clone(), piece.clone().unwrap_or_default()))
                        .collect();
                }
                saved
            }),
            effect: entity.effect.as_ref().map(|file| SavedEffect {
                file: file.clone(),
                off: entity.effect_off,
            }),
            sound: entity.sound.as_deref().map(|sound| SavedSound {
                file: sound.sound.clone(),
                full: written(sound.full),
                reach: written(sound.reach),
                between: match sound.plays {
                    crate::placed_sounds::Plays::Always => None,
                    crate::placed_sounds::Plays::NowAndThen(waits) => Some(waits.map(written)),
                },
                off: !sound.on,
            }),
            trail: entity.trail.as_deref().map(trail_written),
            trace: entity.trace.clone(),
            joint: entity.joint.as_deref().map(|joint| {
                // Joined to what's gone, it holds nothing: not the world.
                let gone = joint.to.is_some_and(|to| world.get(to).is_none());
                let inside = joint.to.filter(|to| !number.contains_key(to));
                let inside = inside.and_then(|to| world.way_into_copy(to));
                Box::new(crate::joints::Joint {
                    down: inside.map_or_else(|| joint.down.clone(), |(_, down)| down),
                    held: joint.held.filter(|_| played.is_some() && !gone),
                    solid: joint.solid.clone().map(|mut solid| {
                        solid.held = solid.held.filter(|_| played.is_some() && !gone);
                        solid.there = solid.there.filter(|_| !gone);
                        solid
                    }),
                    there: joint.there.filter(|_| !gone),
                    off: joint.off || gone,
                    ..joint.clone()
                })
            }),
            strand: entity.strand.clone(),
            in3d: entity.in3d.clone(),
            struck: (world.swinging3(id).iter())
                .filter(|_| played.is_some())
                .map(|swing| SavedSwing {
                    with: swing.name.clone(),
                    ends: swing.ends,
                    who: (swing.struck.iter())
                        .filter_map(|who| number.get(who).copied())
                        .collect(),
                })
                .collect(),
            breaks: entity.breaks.clone(),
            joined_to: entity.joint.as_deref().and_then(|joint| {
                let to = joint.to?;
                let of_copy = || number.get(&world.way_into_copy(to)?.0);
                number.get(&to).or_else(of_copy).copied()
            }),
            light: entity.light.as_deref().map(|light| SavedLight {
                reach: written(light.reach),
                colour: light.colour.map(written),
                flickers: light.flickers,
                on: light.on,
            }),
            path: entity.path.as_ref().map(|path| SavedPath {
                points: path.points.iter().map(|p| p.map(written)).collect(),
                closed: path.closed,
            }),
            follows: entity.follows.as_deref().map(|f| SavedFollows {
                path: f.path.and_then(|p| number.get(&p).copied()),
                speed: written(f.speed),
                goes: f.goes.word().to_string(),
                start: written(f.start),
                wait: written(f.wait),
                along: f.along,
                paused: f.paused,
                backwards: f.backwards,
                waiting: written(f.waiting),
                ended: f.ended,
                last_point: f.last_point,
            }),
            walk: played.and(entity.walk.as_deref()).map(|walk| SavedWalk {
                ahead: walk.ahead.iter().map(|p| p.map(written)).collect(),
                speed: written(walk.speed),
            }),
            draw: entity.draw.as_deref().map(|draw| SavedDraw {
                layer: draw.layer.clone(),
                order: draw.order,
                sort_point: written(draw.sort_point),
            }),
            text: entity.text.as_deref().map(|text| SavedText {
                words: text.words.clone(),
                size: written(text.size),
                colour: text.colour.map(written),
                offset: text.offset.map(written),
            }),
            camera: entity.camera.as_deref().map(|camera| SavedCamera {
                active: camera.active,
                follows: camera.follows.and_then(|f| number.get(&f).copied()),
                dead_zone: camera.dead_zone.map(written),
                smoothing: written(camera.smoothing),
                stay_inside: camera.stay_inside.and_then(|m| number.get(&m).copied()),
                areas: camera.areas,
                offset: camera.offset.map(written),
            }),
            character: entity.character.as_deref().map(|c| SavedCharacter {
                run_speed: written(c.run_speed),
                speed_up: written(c.speed_up),
                slow_down: written(c.slow_down),
                jump_height: written(c.jump_height),
                time_up: written(c.time_up),
                lower_jump: c.lower_jump,
                grace: written(c.grace),
                early_press: written(c.early_press),
                fastest_fall: written(c.fastest_fall),
                moves: c.moves.clone(),
                jump: c.jump.clone(),
                on: c.on,
                top_down: c.top_down,
                // From the side it means nothing, so it isn't written.
                turns: c.top_down && c.turns,
                walk_clip: c.walk_clip.clone(),
                stand_clip: c.stand_clip.clone(),
                climbs: (c.climbs != 0.0).then(|| written(c.climbs)),
                steepest: c.steepest.map(written),
                even: c.even,
                leans: c.leans,
                pushes: (c.pushes != crate::walkers::PUSHES).then(|| written(c.pushes)),
                weight: c.weight.map(written),
                firm: c.firm,
                keeps: (c.keeps != crate::character::Keeps::All)
                    .then(|| c.keeps.word().to_string()),
                drift: played.and((c.drift != 0.0).then(|| written(c.drift))),
                moving: played.map_or([0.0; 2], |_| c.moving.map(written)),
                pushed: played.map_or([0.0; 2], |_| c.pushed.map(written)),
                rising: played.is_some() && c.rising,
            }),
            body: entity
                .body
                .as_deref()
                .map(|b| saved_body(b, played.is_some())),
            camera_area: entity.camera_area.map(|area| SavedCameraArea {
                size: area.size.map(written),
                offset: area.offset.map(written),
                slide: written(area.slide),
            }),
            tiles: entity.tiles.as_deref().map(|map| {
                let crate::tiles::Packed {
                    names,
                    turns,
                    cells,
                } = map.packed();
                let values: Vec<SavedCellValue> = map
                    .valued_cells()
                    .flat_map(|((x, y), set)| {
                        set.iter().map(move |(name, value)| SavedCellValue {
                            at: [x, y],
                            name: name.clone(),
                            value: value.clone(),
                        })
                    })
                    .collect();
                if !map.file.is_empty() {
                    return SavedTiles {
                        file: map.file.clone(),
                        picture: String::new(),
                        cell: None,
                        names,
                        turns,
                        cells,
                        values,
                    };
                }
                SavedTiles {
                    file: String::new(),
                    picture: map.picture.clone(),
                    cell: Some(map.cell),
                    names,
                    turns,
                    cells,
                    values,
                }
            }),
        })
        .collect();
    // Pairs of entities by their numbers, kept only by a saved game.
    let pairs = |all: &mut dyn Iterator<Item = (EntityId, EntityId)>| {
        let both = |(a, b)| Some([*number.get(&a)?, *number.get(&b)?]);
        let mut pairs: Vec<[usize; 2]> =
            all.filter(|_| played.is_some()).filter_map(both).collect();
        pairs.sort_unstable();
        pairs
    };
    let file = File {
        format: FORMAT,
        categories: world.categories.clone(),
        screens: world.screens.clone(),
        look: world.look.as_ref().map(|look| look.key.clone()),
        look_now: played.and(world.look_by_code()),
        music: world.music.as_ref().map(|m| SavedMusic {
            sound: m.sound.clone(),
            volume: m.volume,
        }),
        level_code: world.level_code.iter().map(saved_component).collect(),
        built_in,
        never: pairs(&mut world.never.iter().copied()),
        leaving: pairs(&mut world.holds.leaving.iter().copied()),
        holding_on: pairs(&mut world.feet.iter().filter_map(|(id, feet)| {
            let on = feet.holds.as_ref()?;
            Some((*id, on.entity))
        })),
        carried: if played.is_some() {
            let held = world.holds.held.iter();
            held.filter_map(|(what, h)| Some((*number.get(what)?, *number.get(&h.by?)?, *h)))
                .collect()
        } else {
            Vec::new()
        },
        lying: if played.is_some() {
            let lying = world.lying.iter();
            lying
                .filter_map(|(id, left)| Some((*number.get(id)?, written(*left))))
                .collect()
        } else {
            Vec::new()
        },
        gravity: played.and(world.gravity_by_code()),
        pull: played.and(world.pull3),
        blown: played.map(|_| world.area_time),
        entities,
    };
    (file, order)
}

/// `saved` limp bones of the entity `n`, the level's entities being `ids`.
fn read_limp(
    saved: &SavedLimp,
    ids: &[EntityId],
    n: usize,
) -> Result<crate::limp::Limp, LevelError> {
    let number = |v: f64| read_number(v, "limp bones", n);
    let place = |p: [f64; 2]| Ok::<_, LevelError>([number(p[0])?, number(p[1])?]);
    let mut limp = crate::limp::Limp {
        whole: saved.whole,
        stiff: number(saved.stiff)?.clamp(0.0, 1.0),
        lasts: saved.lasts.map(number).transpose()?,
        loose: saved.loose.clone(),
        was_on: saved.was_on,
        ..Default::default()
    };
    for (bone, limb) in &saved.limbs {
        let Some(id) = ids.get(*limb).filter(|_| *limb != n) else {
            return Err(LevelError(format!(
                "entity {n}'s limb {bone} is entity {limb}, which isn't in the level"
            )));
        };
        limp.limbs.insert(bone.clone(), *id);
    }
    for (bone, turn) in &saved.turns {
        limp.turns.insert(bone.clone(), number(*turn)?);
    }
    if let Some([left, over]) = saved.rising {
        let way = match saved.way {
            Some([from, to]) => Some((place(from)?, place(to)?)),
            None => None,
        };
        limp.rising = Some(crate::limp::Rising {
            left: number(left)?,
            over: number(over)?.max(0.01),
            from: way.map(|w| w.0),
            to: way.map(|w| w.1),
        });
    }
    Ok(limp)
}

/// The world a level file's text holds, or why it can't be read.
pub fn read(text: &str) -> Result<World, LevelError> {
    read_numbered(text).map(|(world, _)| world)
}

/// As [`read`], with the entities in the order the file has them.
pub fn read_numbered(text: &str) -> Result<(World, Vec<EntityId>), LevelError> {
    if text.len() > MAX_BYTES {
        return Err(LevelError(format!(
            "it's bigger than {} MB",
            MAX_BYTES >> 20
        )));
    }
    let file: File = toml::from_str(text).map_err(|e| LevelError(e.message().to_string()))?;
    made(&file)
}

/// The world `file` holds, with its entities in the file's order.
fn made(file: &File) -> Result<(World, Vec<EntityId>), LevelError> {
    if file.format > FORMAT {
        return Err(LevelError(format!(
            "it was saved by a newer Cascade Engine (format {}; this one reads up to {FORMAT})",
            file.format
        )));
    }
    if file.entities.len() > MAX_ENTITIES {
        return Err(LevelError(format!(
            "it has more than {MAX_ENTITIES} entities"
        )));
    }
    if file.categories.len() > MOST_CATEGORIES {
        return Err(LevelError(format!(
            "it has more than {MOST_CATEGORIES} categories"
        )));
    }
    let mut world = World::default();
    for category in &file.categories {
        if category.trim().is_empty() || world.categories.contains(category) {
            return Err(LevelError(format!(
                "its categories have an empty name or one twice (\"{category}\")"
            )));
        }
        world.categories.push(category.clone());
    }
    for screen in file.screens.iter().take(crate::screens::MOST_ELEMENTS) {
        if crate::bridge::usable_action(screen) && !world.screens.contains(screen) {
            world.screens.push(screen.clone());
        }
    }
    if let Some(music) = &file.music {
        if !crate::bridge::usable_action(&music.sound) {
            return Err(LevelError(format!(
                "its music \"{}\" isn't a sound's name",
                music.sound
            )));
        }
        if !music.volume.is_finite() {
            return Err(LevelError("its music's volume isn't a number".into()));
        }
        world.music = Some(crate::world::LevelMusic {
            sound: music.sound.clone(),
            volume: music.volume.clamp(0.0, crate::world::LevelMusic::LOUDEST),
        });
    }
    if let Some(key) = file.look.clone() {
        if !crate::material_files::is_key(&key) {
            return Err(LevelError("its look isn't a file's key".into()));
        }
        world.look = Some(crate::look_files::LevelLook { key, changed: None });
    }
    if file.level_code.len() > MOST_COMPONENTS {
        return Err(LevelError(format!(
            "the level has more than {MOST_COMPONENTS} components of its own written in code"
        )));
    }
    for component in &file.level_code {
        let component = read_component(component, "the level")?;
        if world
            .level_code
            .iter()
            .any(|c| c.module == component.module)
        {
            return Err(LevelError(format!(
                "the level has {} twice in its own code",
                component.module
            )));
        }
        world.level_code.push(component);
    }
    let mut ids = Vec::with_capacity(file.entities.len());
    for (n, saved) in file.entities.iter().enumerate() {
        let position = match (saved.position, &saved.in3d) {
            (Some(position), _) => position,
            (None, Some(_)) => [0.0, 0.0],
            (None, None) => {
                return Err(LevelError(format!("entity {n} has no position")));
            }
        };
        let local = Transform {
            position: [
                read_number(position[0], "position", n)?,
                read_number(position[1], "position", n)?,
            ],
            rotation: read_number(saved.rotation, "rotation", n)?,
            scale: read_number(saved.scale, "scale", n)?,
            flip_x: saved.flip_x,
        };
        let id = world.spawn(&saved.name, local);
        if let Some(entity) = world.get_mut(id) {
            entity.hidden = saved.hidden;
            entity.keeps_running = saved.keeps_running;
        }
        if let (Some(category), Some(entity)) = (&saved.category, world.get_mut(id)) {
            entity.category = Some(category.clone());
        }
        if let Some(entity) = world.get_mut(id) {
            for tag in &saved.tags {
                let usable = !tag.trim().is_empty() && tag.chars().count() <= 100;
                if usable
                    && !entity.tags.contains(tag)
                    && entity.tags.len() < crate::world::MOST_TAGS
                {
                    entity.tags.push(tag.clone());
                }
            }
        }
        if let (Some(look), Some(entity)) = (&saved.look, world.get_mut(id)) {
            let mut tint = [0.0; 4];
            for (into, v) in tint.iter_mut().zip(look.tint) {
                *into = read_number(v, "tint", n)?;
            }
            let mut flash = [0.0; 4];
            for (into, v) in flash.iter_mut().zip(look.flash) {
                *into = read_number(v, "flash", n)?.clamp(0.0, 1.0);
            }
            // Levels from before the placeholder named the test slime
            // "slime": it's the placeholder now, shown for no picture.
            let picture = if look.picture == OLD_SLIME {
                crate::world::NO_PICTURE.to_string()
            } else {
                look.picture.clone()
            };
            let mut stretch = [1.0; 2];
            for (into, v) in stretch.iter_mut().zip(look.stretch) {
                *into = read_number(v, "stretch", n)?;
                if !(0.0..=crate::world::MOST_STRETCH).contains(into) {
                    return Err(LevelError(format!(
                        "entity {n}'s look is stretched {into} times: from 0 to {}",
                        crate::world::MOST_STRETCH
                    )));
                }
            }
            let cut = match look.cut {
                None => None,
                Some([x, y, w, h]) => {
                    if w == 0 || h == 0 || w > MOST_CUT || h > MOST_CUT {
                        return Err(LevelError(format!(
                            "entity {n}'s look is cut {w} by {h} pixels: from 1 to {MOST_CUT} each way"
                        )));
                    }
                    if x > MOST_CUT || y > MOST_CUT {
                        return Err(LevelError(format!(
                            "entity {n}'s look is cut from {x}, {y}: inside {MOST_CUT} pixels each way"
                        )));
                    }
                    // Within MOST_CUT, so each fits.
                    Some([x, y, w, h].map(|v| u16::try_from(v).unwrap_or(u16::MAX)))
                }
            };
            entity.look = Some(Look {
                picture,
                tint,
                flash,
                piece: look.piece.clone(),
                cut,
                clips: look.clips.as_ref().map(|saved| Playing {
                    look: saved.look.clone(),
                    facing: saved.facing,
                    // Before the game's start: starting the saved game
                    // counts it from there.
                    started: read_played(saved.played),
                    ..Playing::new(&saved.file, &saved.clip)
                }),
                stretch,
                palette: look.palette.clone(),
                shard: match &look.shard {
                    None => None,
                    Some(pieces) => {
                        let mut shard = Vec::new();
                        for piece in pieces {
                            let corner = |c: &[f64; 2]| {
                                Ok([read_number(c[0], "look", n)?, read_number(c[1], "look", n)?])
                            };
                            let corners: Result<Vec<_>, LevelError> =
                                piece.iter().map(corner).collect();
                            shard.push(corners?);
                        }
                        Some(std::sync::Arc::new(shard))
                    }
                },
            });
        }
        if let (Some(tiles), Some(entity)) = (&saved.tiles, world.get_mut(id)) {
            let packed = crate::tiles::Packed {
                names: tiles.names.clone(),
                turns: tiles.turns.clone(),
                cells: tiles.cells.clone(),
            };
            let map = if tiles.file.is_empty() {
                let cell = tiles.cell.ok_or_else(|| {
                    LevelError(format!(
                        "entity {n}'s tile map has neither a file nor cells"
                    ))
                })?;
                crate::tiles::TileMap::unpacked(&tiles.picture, cell, &packed)
                    .map_err(|why| LevelError(format!("entity {n}'s tile map: {why}")))?
            } else {
                // Its tiles are in its file, which the editor reads; an
                // older level kept its cells there too.
                let mut map = crate::tiles::TileMap::unpacked("", [16, 16], &packed)
                    .map_err(|why| LevelError(format!("entity {n}'s tile map: {why}")))?;
                map.file = tiles.file.clone();
                map.cells_in_file = file.format < 2;
                map
            };
            if tiles.values.len() > crate::tiles::MOST_VALUED {
                return Err(LevelError(format!(
                    "entity {n}'s tile map keeps values on more than {} cells",
                    crate::tiles::MOST_VALUED
                )));
            }
            let mut map = map;
            for saved in &tiles.values {
                map.set_value(
                    (saved.at[0], saved.at[1]),
                    &saved.name,
                    Some(saved.value.clone()),
                );
            }
            entity.tiles = Some(Box::new(map));
        }
        if let (Some(saved), Some(entity)) = (&saved.collider, world.get_mut(id)) {
            let shape = if saved.tiles {
                if saved.size.is_some() || saved.offset.is_some() {
                    return Err(LevelError(format!(
                        "entity {n}'s collider is its tiles and a box at once"
                    )));
                }
                Shape::Tiles
            } else if let Some(line) = &saved.line {
                if saved.size.is_some() || saved.offset.is_some() {
                    return Err(LevelError(format!(
                        "entity {n}'s collider is a line and a box at once"
                    )));
                }
                Shape::Line {
                    points: read_points(line, "line", 2, n)?,
                }
            } else if let Some(outline) = &saved.outline {
                let holes = saved.holes.iter();
                Shape::Outline {
                    points: read_points(outline, "outline", 3, n)?,
                    holes: holes
                        .map(|hole| read_points(hole, "hole", 3, n))
                        .collect::<Result<_, _>>()?,
                }
            } else {
                let pair = |v: Option<[f64; 2]>, what: &str| -> Result<[f32; 2], LevelError> {
                    let v = v.ok_or_else(|| {
                        LevelError(format!("entity {n}'s collider box has no {what}"))
                    })?;
                    Ok([
                        read_number(v[0], "collider", n)?,
                        read_number(v[1], "collider", n)?,
                    ])
                };
                let offset = pair(saved.offset, "offset")?;
                if let Some(radius) = saved.radius {
                    let radius = read_number(radius, "collider", n)?;
                    if !(0.0..=BIGGEST / 2.0).contains(&radius) {
                        return Err(LevelError(format!(
                            "entity {n}'s collider circle is smaller than nothing or bigger than {BIGGEST} units"
                        )));
                    }
                    Shape::Circle { radius, offset }
                } else {
                    let size = pair(saved.size, "size")?;
                    if size.iter().any(|v| !(0.0..=BIGGEST).contains(v)) {
                        return Err(LevelError(format!(
                            "entity {n}'s collider box is smaller than nothing or bigger than {BIGGEST} units"
                        )));
                    }
                    if saved.pill {
                        Shape::Pill { size, offset }
                    } else {
                        Shape::Box { size, offset }
                    }
                }
            };
            let layers = read_layers(saved.layers.as_deref(), "collider", n)?;
            if saved.walked_over.len() > crate::tiles::MOST_TILE_NAMES {
                return Err(LevelError(format!(
                    "entity {n}'s collider has more tiles walked over than a picture has pieces"
                )));
            }
            entity.collider = Some(Collider {
                shape,
                one_way: saved.one_way,
                layers,
                carries: saved.carries,
                turns: saved.turns,
                rounded: match saved.rounded {
                    Some(rounded) => read_number(rounded, "collider", n)?.clamp(0.0, BIGGEST),
                    None => 0.0,
                },
                on: !saved.off,
                never: saved.never.clone(),
                surface: match &saved.surface {
                    Some(surface) => Some(Box::new(read_surface(surface, n)?)),
                    None => None,
                },
                walked_over: saved.walked_over.clone(),
            });
        }
        ids.push(id);
    }
    // Copies' links.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(link) = &saved.link else {
            continue;
        };
        let mut own = Vec::new();
        for word in &link.own {
            let part = crate::copies::Part::named(word).ok_or_else(|| {
                LevelError(format!(
                    "entity {n}'s link says it has its own {word}, which isn't a part a copy can have"
                ))
            })?;
            if !own.contains(&part) {
                own.push(part);
            }
        }
        own.sort();
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.link = Some(crate::copies::Link {
                file: link.file.clone(),
                own,
            });
        }
    }
    // Parallax layers.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(layer) = &saved.parallax else {
            continue;
        };
        let mut scroll = [0.0; 2];
        for (axis, v) in layer.scroll.iter().enumerate() {
            let v = read_number(*v, "parallax", n)?;
            if !(0.0..=crate::parallax::MOST_SCROLL).contains(&v) {
                return Err(LevelError(format!(
                    "entity {n}'s parallax scroll is below 0 or over {}",
                    crate::parallax::MOST_SCROLL
                )));
            }
            scroll[axis] = v;
        }
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.parallax = Some(crate::parallax::Parallax {
                scroll,
                repeat: [layer.repeat_across, layer.repeat_up],
                in_front: layer.in_front,
            });
        }
    }
    // Trigger zones.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(zone) = &saved.zone else {
            continue;
        };
        let shape = read_zone_shape(zone, n)?;
        let layers = read_layers(zone.layers.as_deref(), "zone", n)?;
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.zone = Some(crate::zones::Zone {
                shape,
                layers,
                zones: zone.zones,
                area: match &zone.area {
                    Some(area) => match crate::areas::area_problem(area) {
                        Some(why) => return Err(LevelError(format!("entity {n}'s area: {why}"))),
                        None => Some(area.clone()),
                    },
                    None => None,
                },
            });
        }
    }
    // Projectiles.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(projectile) = &saved.projectile else {
            continue;
        };
        let speed = read_number(projectile.speed, "projectile speed", n)?;
        let range = read_number(projectile.range, "projectile range", n)?;
        if !(0.0..=crate::projectiles::FASTEST).contains(&speed)
            || !(0.0..=crate::projectiles::FURTHEST).contains(&range)
        {
            return Err(LevelError(format!(
                "entity {n}'s projectile goes too fast or too far"
            )));
        }
        let layers = match &projectile.hits_layers {
            None => u16::MAX,
            Some(numbers) => read_layers(Some(numbers), "projectile", n)?,
        };
        let one_way = match projectile.one_way.as_deref() {
            None | Some("always") => crate::rays::OneWay::Always,
            Some("from_above") => crate::rays::OneWay::FromAbove,
            Some("never") => crate::rays::OneWay::Never,
            Some(other) => {
                return Err(LevelError(format!(
                    "entity {n}'s projectile meets one-way platforms `{other}`: write \"from_above\" or \"never\", or leave it out"
                )));
            }
        };
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.projectile = Some(Box::new(crate::projectiles::Projectile {
                speed,
                range,
                stops_on_walls: projectile.stops_on_walls,
                stops_on_things: projectile.stops_on_things,
                layers,
                one_way,
                gone: read_number(projectile.gone.unwrap_or(0.0), "projectile's flight", n)?,
                started: projectile.gone.is_some(),
                met: projectile
                    .met
                    .iter()
                    .filter_map(|m| ids.get(*m).copied())
                    .collect(),
            }));
        }
    }
    // Texts.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(text) = &saved.text else {
            continue;
        };
        let size = read_number(text.size, "text size", n)?;
        if !(1.0..=crate::texts::BIGGEST).contains(&size) {
            return Err(LevelError(format!(
                "entity {n}'s text is {size} pixels high: a text is 1 to {} pixels",
                crate::texts::BIGGEST
            )));
        }
        let mut colour = [0.0; 4];
        for (into, v) in colour.iter_mut().zip(text.colour) {
            *into = read_number(v, "text colour", n)?.clamp(0.0, 1.0);
        }
        if let Some(entity) = world.get_mut(ids[n]) {
            let mut offset = [0.0; 2];
            for (into, v) in offset.iter_mut().zip(text.offset) {
                *into = read_number(v, "text offset", n)?.clamp(-BIGGEST_OFFSET, BIGGEST_OFFSET);
            }
            let mut kept = crate::texts::Text {
                size,
                colour,
                offset,
                ..crate::texts::Text::default()
            };
            kept.set_words(&text.words);
            entity.text = Some(Box::new(kept));
        }
    }
    // How each is drawn.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(draw) = &saved.draw else {
            continue;
        };
        if !crate::drawing::ORDERS.contains(&draw.order) {
            return Err(LevelError(format!(
                "entity {n}'s draw order is {}: it's {} to {}",
                draw.order,
                crate::drawing::ORDERS.start(),
                crate::drawing::ORDERS.end()
            )));
        }
        let sort_point = read_number(draw.sort_point, "sort point", n)?;
        if sort_point.abs() > crate::drawing::MOST_SORT_POINT {
            return Err(LevelError(format!(
                "entity {n}'s sort point is {sort_point} units from its feet: at most {}",
                crate::drawing::MOST_SORT_POINT
            )));
        }
        let kept = crate::drawing::Draw {
            layer: draw.layer.clone().filter(|l| !l.is_empty()),
            order: draw.order,
            sort_point,
        };
        if !kept.is_plain()
            && let Some(entity) = world.get_mut(ids[n])
        {
            entity.draw = Some(Box::new(kept));
        }
    }
    // Skeletons.
    for (n, saved) in file.entities.iter().enumerate() {
        if let Some(skeleton) = &saved.skeleton
            && world.get(ids[n]).is_some()
        {
            let limp = match &skeleton.limp {
                None => None,
                Some(limp) => Some(Box::new(read_limp(limp, &ids, n)?)),
            };
            for limb in limp.iter().flat_map(|l| l.limbs.values()) {
                world.kin.insert(*limb, ids[n]);
            }
            let Some(entity) = world.get_mut(ids[n]) else {
                continue;
            };
            let mut turns = HashMap::new();
            for (bone, turn) in &skeleton.turns {
                turns.insert(bone.clone(), read_number(*turn, "bones' turn", n)?);
            }
            entity.skeleton = Some(Box::new(crate::skeletons::OnEntity {
                file: skeleton.file.clone(),
                clip: skeleton.clip.clone(),
                started: read_played(skeleton.played),
                turns,
                pieces: skeleton
                    .pieces
                    .iter()
                    .map(|(bone, piece)| (bone.clone(), (!piece.is_empty()).then(|| piece.clone())))
                    .collect(),
                limp,
                swings: BTreeMap::new(),
            }));
        }
    }
    // Effects.
    for (n, saved) in file.entities.iter().enumerate() {
        if let Some(effect) = &saved.effect
            && let Some(entity) = world.get_mut(ids[n])
        {
            entity.effect = Some(effect.file.clone());
            entity.effect_off = effect.off;
        }
        if let Some(sound) = &saved.sound {
            use crate::placed_sounds::{PlacedSound, Plays, sound_problem};
            let read = PlacedSound {
                sound: sound.file.clone(),
                plays: sound.between.map_or(Plays::Always, |waits| {
                    Plays::NowAndThen(waits.map(|w| w as f32))
                }),
                full: sound.full as f32,
                reach: sound.reach as f32,
                on: !sound.off,
            };
            if let Some(why) = sound_problem(&read) {
                return Err(LevelError(format!("entity {n}'s sound: {why}")));
            }
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.sound = Some(Box::new(read));
            }
        }
        if let Some(trail) = &saved.trail {
            let read = trail_read(trail)
                .map_err(|why| LevelError(format!("entity {n}'s trail: {why}")))?;
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.trail = Some(Box::new(read));
            }
        }
        if let Some(is) = &saved.in3d {
            if let Some(why) = crate::in3d::problem(is) {
                return Err(LevelError(format!("entity {n} in 3D: {why}")));
            }
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.in3d = Some(is.clone());
            }
            let swinging = saved.struck.iter().map(|swing| crate::strikes3::Swinging {
                name: swing.with.clone(),
                ends: swing.ends,
                struck: (swing.who.iter())
                    .filter_map(|who| ids.get(*who).copied())
                    .collect(),
            });
            world.swing3(ids[n], swinging.collect());
        }
        if let Some(strand) = &saved.strand {
            if let Some(why) = crate::strands::strand_problem(strand) {
                return Err(LevelError(format!("entity {n}'s strand: {why}")));
            }
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.strand = Some(strand.clone());
            }
        }
        if let Some(breaks) = &saved.breaks {
            if let Some(why) = crate::breaking::breaks_problem(breaks) {
                return Err(LevelError(format!("entity {n} breaks: {why}")));
            }
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.breaks = Some(breaks.clone());
            }
        }
        if let Some(joint) = &saved.joint {
            if let Some(why) = crate::joints::joint_problem(joint) {
                return Err(LevelError(format!("entity {n}'s joint: {why}")));
            }
            let to = match saved.joined_to {
                None => None,
                Some(m) => Some(
                    *ids.get(m)
                        .filter(|_| m != n || !joint.down.is_empty())
                        .ok_or_else(|| {
                            LevelError(format!(
                                "entity {n} is joined to entity {m}, which isn't in the level"
                            ))
                        })?,
                ),
            };
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.joint = Some(Box::new(crate::joints::Joint {
                    to,
                    ..(**joint).clone()
                }));
            }
        }
        if let Some(trace) = &saved.trace {
            if let Some(why) = crate::traces::trace_problem(trace) {
                return Err(LevelError(format!("entity {n}'s Trace: {why}")));
            }
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.trace = Some(trace.clone());
            }
        }
        if let Some(light) = &saved.light {
            let read = crate::lights::Light {
                reach: light.reach as f32,
                colour: light.colour.map(|c| c as f32),
                flickers: light.flickers,
                on: light.on,
            };
            if let Some(why) = crate::lights::light_problem(&read) {
                return Err(LevelError(format!("entity {n}'s light: {why}")));
            }
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.light = Some(Box::new(read));
            }
        }
    }
    // Ready-made characters.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(c) = &saved.character else {
            continue;
        };
        let read = crate::character::Character {
            run_speed: c.run_speed as f32,
            speed_up: c.speed_up as f32,
            slow_down: c.slow_down as f32,
            jump_height: c.jump_height as f32,
            time_up: c.time_up as f32,
            lower_jump: c.lower_jump,
            grace: c.grace as f32,
            early_press: c.early_press as f32,
            fastest_fall: c.fastest_fall as f32,
            moves: c.moves.clone(),
            jump: c.jump.clone(),
            on: c.on,
            top_down: c.top_down,
            turns: c.turns || !c.top_down,
            walk_clip: c.walk_clip.clone(),
            stand_clip: c.stand_clip.clone(),
            climbs: c.climbs.map_or(0.0, |v| v as f32),
            steepest: c.steepest.map(|v| v as f32),
            even: c.even,
            leans: c.leans,
            pushes: c.pushes.map_or(crate::walkers::PUSHES, |v| v as f32),
            weight: c.weight.map(|v| v as f32),
            firm: c.firm,
            keeps: match c.keeps.as_deref() {
                None => crate::character::Keeps::All,
                Some(word) => crate::character::Keeps::named(word).ok_or_else(|| {
                    LevelError(format!(
                        "entity {n}'s character keeps \"{word}\", which is none of all, up and nothing"
                    ))
                })?,
            },
            drift: match c.drift {
                Some(drift) => read_number(drift, "character's speed", n)?,
                None => 0.0,
            },
            moving: [
                read_number(c.moving[0], "character's speed", n)?,
                read_number(c.moving[1], "character's speed", n)?,
            ],
            pushed: [
                read_number(c.pushed[0], "character's push", n)?,
                read_number(c.pushed[1], "character's push", n)?,
            ],
            rising: c.rising,
            ..crate::character::Character::default()
        };
        if let Some(why) = crate::character::character_problem(&read) {
            return Err(LevelError(format!("entity {n}'s character: {why}")));
        }
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.character = Some(Box::new(read));
        }
    }
    // Bodies.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(body) = &saved.body else {
            continue;
        };
        let read = read_body(body, n)?;
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.body = Some(Box::new(read));
        }
    }
    // Camera areas.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(area) = &saved.camera_area else {
            continue;
        };
        let fine = |v: f64, low: f32, high: f32| {
            v.is_finite() && (f64::from(low)..=f64::from(high)).contains(&v)
        };
        let biggest = crate::colliders::BIGGEST;
        if !area.size.iter().all(|v| fine(*v, 0.0, biggest))
            || !area.offset.iter().all(|v| fine(*v, -biggest, biggest))
        {
            return Err(LevelError(format!(
                "entity {n}'s camera area is too big or not a number: up to {biggest} units"
            )));
        }
        if !fine(area.slide, 0.0, crate::cameras::LONGEST_SLIDE) {
            return Err(LevelError(format!(
                "entity {n}'s camera area slides in for 0 to {} seconds",
                crate::cameras::LONGEST_SLIDE
            )));
        }
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.camera_area = Some(crate::cameras::CameraArea {
                size: area.size.map(|v| v as f32),
                offset: area.offset.map(|v| v as f32),
                slide: area.slide as f32,
            });
        }
    }
    // Paths, and what follows them.
    for (n, saved) in file.entities.iter().enumerate() {
        if let Some(path) = &saved.path {
            let read = crate::paths::Path {
                points: path.points.iter().map(|p| p.map(|v| v as f32)).collect(),
                closed: path.closed,
            };
            if let Some(why) = crate::paths::path_problem(&read) {
                return Err(LevelError(format!("entity {n}'s path: {why}")));
            }
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.path = Some(read);
            }
        }
        if let Some(walk) = &saved.walk {
            let read = crate::routes::Walk {
                stuck: 0.0,
                ahead: walk.ahead.iter().map(|p| p.map(|v| v as f32)).collect(),
                speed: walk.speed as f32,
            };
            if let Some(why) = crate::routes::walk_problem(&read) {
                return Err(LevelError(format!("entity {n}: {why}")));
            }
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.walk = Some(Box::new(read));
            }
        }
        if let Some(follows) = &saved.follows {
            let path = match follows.path {
                None => None,
                Some(m) => Some(ids.get(m).copied().ok_or_else(|| {
                    LevelError(format!(
                        "entity {n} follows the path of entity {m}, which isn't in the level"
                    ))
                })?),
            };
            let goes = crate::paths::Goes::from_word(&follows.goes).ok_or_else(|| {
                LevelError(format!(
                    "entity {n} goes along its path \"{}\": it can be \"back and forth\", \"round\" or \"once\"",
                    follows.goes
                ))
            })?;
            let read = crate::paths::Follows {
                path,
                speed: follows.speed as f32,
                goes,
                start: follows.start as f32,
                wait: follows.wait as f32,
                along: follows.along,
                paused: follows.paused,
                backwards: follows.backwards,
                waiting: follows.waiting as f32,
                ended: follows.ended,
                last_point: follows.last_point,
            };
            if let Some(why) = crate::paths::follows_problem(&read) {
                return Err(LevelError(format!("entity {n}'s path following: {why}")));
            }
            // A path that moves with its follower would carry it away for
            // ever.
            // (Parents are set later, so the file's own numbers are walked,
            // no further than there are entities, in case they go round.)
            let mut up = follows.path;
            for _ in 0..=file.entities.len() {
                let Some(m) = up else {
                    break;
                };
                if m == n {
                    return Err(LevelError(format!(
                        "entity {n} follows its own path, or one of its children's: a path that moves with its follower would carry it away; put the path on another entity"
                    )));
                }
                up = file.entities.get(m).and_then(|e| e.parent);
            }
            if let Some(entity) = world.get_mut(ids[n]) {
                entity.follows = Some(Box::new(read));
            }
        }
    }
    // Components written in code.
    for (n, saved) in file.entities.iter().enumerate() {
        if saved.code.is_empty() {
            continue;
        }
        if saved.code.len() > MOST_COMPONENTS {
            return Err(LevelError(format!(
                "entity {n} has more than {MOST_COMPONENTS} components written in code"
            )));
        }
        let mut code = Vec::with_capacity(saved.code.len());
        for component in &saved.code {
            code.push(read_component(component, &format!("entity {n}"))?);
        }
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.code = code;
        }
    }
    // Links made in the editor, once every entity they may name is in.
    for (n, saved) in file.entities.iter().enumerate() {
        if saved.sends.is_empty() {
            continue;
        }
        if saved.sends.len() > crate::links::MOST_LINKS {
            return Err(LevelError(format!(
                "entity {n} sends more than {} links",
                crate::links::MOST_LINKS
            )));
        }
        let mut links = Vec::with_capacity(saved.sends.len());
        for send in &saved.sends {
            let Some(&to) = ids.get(send.to) else {
                return Err(LevelError(format!(
                    "entity {n}'s link from {} goes to entity {}, which isn't in the level",
                    send.event, send.to
                )));
            };
            let named = |words: &str| !words.trim().is_empty();
            if !named(&send.event) || !named(&send.module) || !named(&send.method) {
                return Err(LevelError(format!(
                    "entity {n} has a link with no event, module or method named"
                )));
            }
            let from = send
                .of
                .clone()
                .unwrap_or_else(|| crate::links::ENTITY.to_string());
            let event = match from == crate::links::ENTITY {
                true => crate::links::event_now(&send.event).to_string(),
                false => send.event.clone(),
            };
            links.push(crate::links::Link {
                from,
                event,
                to,
                module: send.module.clone(),
                method: send.method.clone(),
            });
        }
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.links = links;
        }
    }
    // Cameras, once every entity they may name is in.
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(camera) = &saved.camera else {
            continue;
        };
        let named = |number: Option<usize>, what: &str| -> Result<Option<EntityId>, LevelError> {
            match number {
                None => Ok(None),
                Some(m) => ids.get(m).copied().map(Some).ok_or_else(|| {
                    LevelError(format!(
                        "entity {n}'s camera {what} entity {m}, which isn't in the level"
                    ))
                }),
            }
        };
        let number = |v: f64, most: f32, what: &str| -> Result<f32, LevelError> {
            let v = read_number(v, "camera", n)?;
            if (0.0..=most).contains(&v) {
                Ok(v)
            } else {
                Err(LevelError(format!(
                    "entity {n}'s camera {what} is below 0 or over {most}"
                )))
            }
        };
        let read = crate::cameras::Camera {
            active: camera.active,
            follows: named(camera.follows, "follows")?,
            dead_zone: [
                number(
                    camera.dead_zone[0],
                    crate::cameras::MOST_DEAD_ZONE,
                    "dead zone",
                )?,
                number(
                    camera.dead_zone[1],
                    crate::cameras::MOST_DEAD_ZONE,
                    "dead zone",
                )?,
            ],
            smoothing: number(
                camera.smoothing,
                crate::cameras::MOST_SMOOTHING,
                "smoothing",
            )?,
            stay_inside: named(camera.stay_inside, "stays inside")?,
            areas: camera.areas,
            offset: [
                read_number(camera.offset[0], "camera offset", n)?.clamp(
                    -crate::cameras::MOST_DEAD_ZONE,
                    crate::cameras::MOST_DEAD_ZONE,
                ),
                read_number(camera.offset[1], "camera offset", n)?.clamp(
                    -crate::cameras::MOST_DEAD_ZONE,
                    crate::cameras::MOST_DEAD_ZONE,
                ),
            ],
        };
        if let Some(entity) = world.get_mut(ids[n]) {
            entity.camera = Some(Box::new(read));
        }
    }
    for (n, saved) in file.entities.iter().enumerate() {
        let Some(parent) = saved.parent else {
            continue;
        };
        let Some(&parent_id) = ids.get(parent) else {
            return Err(LevelError(format!(
                "entity {n}'s parent, {parent}, isn't in the level"
            )));
        };
        world.set_parent(ids[n], Some(parent_id)).map_err(|_| {
            LevelError(format!(
                "entity {n}'s parent, {parent}, would make it its own grandparent"
            ))
        })?;
    }
    for [a, b] in &file.never {
        let (Some(&a), Some(&b)) = (ids.get(*a), ids.get(*b)) else {
            return Err(LevelError(format!(
                "entities {a} and {b} pass through each other, and one isn't in the level"
            )));
        };
        world.set_never_meet(a, b, true);
    }
    for [a, b] in &file.leaving {
        if let (Some(&a), Some(&b)) = (ids.get(*a), ids.get(*b))
            && a != b
        {
            world.holds.leaving.insert((a.min(b), a.max(b)));
        }
    }
    for [who, on] in &file.holding_on {
        if let (Some(&who), Some(&on)) = (ids.get(*who), ids.get(*on)) {
            world.hold_on(who, on);
        }
    }
    for (n, left) in &file.lying {
        let left = (*left as f32).clamp(0.0, crate::breaking::LONGEST * 2.0);
        if let Some(id) = ids.get(*n).filter(|_| left.is_finite()) {
            world.lying.insert(*id, left);
        }
    }
    for (what, by, hold) in &file.carried {
        let numbers = hold.at.iter().chain(&hold.on).chain([&hold.angle]);
        let fine = numbers.into_iter().all(|v| v.is_finite())
            && hold.solid.is_none_or(|solid| solid.is_fine());
        let (Some(&what), Some(&by)) = (ids.get(*what), ids.get(*by)) else {
            return Err(LevelError(format!(
                "entity {by} carries entity {what}, and one isn't in the level"
            )));
        };
        if fine && what != by {
            let by = Some(by);
            world
                .holds
                .held
                .insert(what, crate::carrying::Hold { by, ..*hold });
        }
    }
    if let Some(gravity) = file.gravity {
        if !gravity
            .iter()
            .all(|v| v.is_finite() && v.abs() <= crate::bodies::MOST_PULL)
        {
            return Err(LevelError(
                "its gravity isn't a pull a level can have".to_string(),
            ));
        }
        world.pull_by_code(gravity);
    }
    if let Some(pull) = file.pull {
        world.set_gravity3(pull);
    }
    if let Some(blown) = file.blown.filter(|t| (0.0..1.0e9).contains(t)) {
        world.area_time = blown;
    }
    if let Some(name) = &file.look_now {
        let name = Some(name.clone()).filter(|name| !name.is_empty());
        world.set_look(name, 0.0);
    }
    Ok((world, ids))
}

/// `entity` as a level writes it: a copy without the parts that are its
/// file's, which come from the file when the level opens.
fn as_saved(entity: &crate::world::Entity) -> std::borrow::Cow<'_, crate::world::Entity> {
    use crate::copies::Part;
    let Some(link) = &entity.link else {
        return std::borrow::Cow::Borrowed(entity);
    };
    let mut kept = entity.clone();
    let own = |part| link.own.contains(&part);
    if !own(Part::Look) {
        kept.look = None;
    }
    if !own(Part::Tiles) {
        kept.tiles = None;
    }
    if !own(Part::Collider) {
        kept.collider = None;
    }
    if !own(Part::Camera) {
        kept.camera = None;
    }
    if !own(Part::Parallax) {
        kept.parallax = None;
    }
    if !own(Part::Zone) {
        kept.zone = None;
    }
    if !own(Part::Projectile) {
        kept.projectile = None;
    }
    if !own(Part::Skeleton) {
        kept.skeleton = None;
    }
    if !own(Part::Effect) {
        kept.effect = None;
        kept.effect_off = false;
    }
    if !own(Part::Sound) {
        kept.sound = None;
    }
    if !own(Part::Trail) {
        kept.trail = None;
    }
    if !own(Part::Light) {
        kept.light = None;
    }
    if !own(Part::Character) {
        kept.character = None;
    }
    if !own(Part::Body) {
        kept.body = None;
    }
    if !own(Part::Draw) {
        kept.draw = None;
    }
    if !own(Part::CameraArea) {
        kept.camera_area = None;
    }
    if !own(Part::Path) {
        kept.path = None;
    }
    if !own(Part::Follows) {
        kept.follows = None;
    }
    if !own(Part::Trace) {
        kept.trace = None;
    }
    if !own(Part::Joint) {
        kept.joint = None;
    }
    if !own(Part::Strand) {
        kept.strand = None;
    }
    if !own(Part::Breaks) {
        kept.breaks = None;
    }
    if let Some(is) = kept.in3d.as_deref_mut() {
        let nothing = crate::in3d::In3d::default();
        for part in Part::ALL.into_iter().filter(|part| !own(*part)) {
            is.take_part(&nothing, part);
        }
    }
    if !own(Part::Text) {
        kept.text = None;
    }
    if !own(Part::Code) {
        kept.code.clear();
    }
    if !own(Part::Tags) {
        kept.tags.clear();
    }
    std::borrow::Cow::Owned(kept)
}

/// The most components written in code one entity has.
const MOST_COMPONENTS: usize = 64;

/// A component written in code as a level file writes it.
fn saved_component(component: &crate::code::Component) -> SavedComponent {
    SavedComponent {
        module: component.module.clone(),
        values: component
            .values
            .iter()
            .map(|(name, value)| (name.clone(), saved_value(value)))
            .collect(),
    }
}

/// A component written in code read back from a level file, or why it
/// can't be: `whose` names what it's on ("entity 3", "the level").
fn read_component(
    component: &SavedComponent,
    whose: &str,
) -> Result<crate::code::Component, LevelError> {
    if component.module.is_empty() {
        return Err(LevelError(format!(
            "{whose} has a component written in code with no module named"
        )));
    }
    let mut values = BTreeMap::new();
    for (name, value) in &component.values {
        let value = read_value(value).ok_or_else(|| {
            LevelError(format!(
                "{whose}'s {} has a value for {name} that isn't a number, true or false, words \
                 or a list of numbers",
                component.module
            ))
        })?;
        values.insert(name.clone(), value);
    }
    Ok(crate::code::Component {
        module: component.module.clone(),
        values,
    })
}

/// A value saved for a component's field, as written.
fn saved_value(value: &crate::code::Saved) -> toml::Value {
    use crate::code::Saved;
    match value {
        Saved::Int(n) => toml::Value::Integer(*n),
        Saved::Float(x) => toml::Value::Float(*x),
        Saved::Bool(b) => toml::Value::Boolean(*b),
        Saved::Text(t) => toml::Value::String(t.clone()),
        Saved::Numbers(list) => {
            toml::Value::Array(list.iter().map(|x| toml::Value::Float(*x)).collect())
        }
    }
}

/// A value saved for a component's field, read back; `None` for one that
/// isn't a number, true or false, words, or a list of numbers.
fn read_value(value: &toml::Value) -> Option<crate::code::Saved> {
    use crate::code::Saved;
    Some(match value {
        toml::Value::Integer(n) => Saved::Int(*n),
        toml::Value::Float(x) if x.is_finite() => Saved::Float(*x),
        toml::Value::Boolean(b) => Saved::Bool(*b),
        toml::Value::String(t) => Saved::Text(t.clone()),
        toml::Value::Array(list) if list.len() <= 4 => Saved::Numbers(
            list.iter()
                .map(|v| match v {
                    toml::Value::Integer(n) => Some(*n as f64),
                    toml::Value::Float(x) if x.is_finite() => Some(*x),
                    _ => None,
                })
                .collect::<Option<Vec<f64>>>()?,
        ),
        _ => return None,
    })
}

/// A collider's `layers` as written: their numbers, or nothing for layer 1
/// alone.
/// A zone's shape as written for entity `n`: a box's `size` and `offset`, a
/// circle's `radius` and `offset`, or a freeform outline's `points`, one
/// of them; or why it can't be.
fn read_zone_shape(zone: &SavedZone, n: usize) -> Result<ZoneShape, LevelError> {
    use crate::zones::{BIGGEST_ZONE, outline_problem};
    let pair = |v: [f64; 2]| -> Result<[f32; 2], LevelError> {
        Ok([read_number(v[0], "zone", n)?, read_number(v[1], "zone", n)?])
    };
    let offset = zone.offset.map(pair).transpose()?;
    match (zone.size, zone.radius, &zone.points) {
        (Some(size), None, None) => {
            let size = pair(size)?;
            if size.iter().any(|v| !(0.0..=BIGGEST_ZONE).contains(v)) {
                return Err(LevelError(format!(
                    "entity {n}'s zone is smaller than nothing or bigger than {BIGGEST_ZONE} units"
                )));
            }
            let offset =
                offset.ok_or_else(|| LevelError(format!("entity {n}'s zone box has no offset")))?;
            Ok(ZoneShape::Box { size, offset })
        }
        (None, Some(radius), None) => {
            let radius = read_number(radius, "zone", n)?;
            if !(0.0..=BIGGEST_ZONE / 2.0).contains(&radius) {
                return Err(LevelError(format!(
                    "entity {n}'s zone circle is smaller than nothing or bigger than {BIGGEST_ZONE} units across"
                )));
            }
            let offset = offset
                .ok_or_else(|| LevelError(format!("entity {n}'s zone circle has no offset")))?;
            Ok(ZoneShape::Circle { radius, offset })
        }
        (None, None, Some(points)) => {
            if offset.is_some() {
                return Err(LevelError(format!(
                    "entity {n}'s zone is freeform, so its points are from the entity and it has no offset"
                )));
            }
            let points = points
                .iter()
                .map(|p| pair(*p))
                .collect::<Result<Vec<_>, _>>()?;
            if let Some(problem) = outline_problem(&points) {
                return Err(LevelError(format!("entity {n}'s zone can't be: {problem}")));
            }
            Ok(ZoneShape::Freeform { points })
        }
        _ => Err(LevelError(format!(
            "entity {n}'s zone needs one shape: a size, a radius or points"
        ))),
    }
}

/// The layers `numbers` names, one bit each (layer 1 alone for none
/// written), or why they can't be: a number that isn't 1 to 16, for
/// entity `n`'s `what`.
fn read_layers(numbers: Option<&[i64]>, what: &str, n: usize) -> Result<u16, LevelError> {
    let Some(numbers) = numbers else {
        return Ok(FIRST_LAYER);
    };
    let mut layers = 0u16;
    for &number in numbers {
        if !(1..=i64::from(LAYERS)).contains(&number) {
            return Err(LevelError(format!(
                "entity {n}'s {what} is on layer {number}, and layers go from 1 to {LAYERS}"
            )));
        }
        layers |= 1 << (number - 1);
    }
    Ok(layers)
}

fn saved_layers(layers: u16) -> Option<Vec<i64>> {
    (layers != FIRST_LAYER).then(|| {
        (0..LAYERS)
            .filter(|bit| layers & (1 << bit) != 0)
            .map(|bit| i64::from(bit) + 1)
            .collect()
    })
}
