//! Tile maps: a grid of cells over an entity, each cell empty or showing
//! a tile, a piece of the map's picture by name. Cells are numbered from
//! the entity's place, across to the right and up, and may go either way
//! from it. The names of the tiles used are kept once, in a palette, and
//! each cell holds its tile's place in it.
//!
//! A tile map file (`.cmap`, TOML) says what a map's tiles are: the
//! pictures they come from, the cells' size, and each tile, a cell of one
//! of those pictures named for game code (`Tile`). Each level paints its
//! own cells with them, naming the file by the Library's ID. A map without
//! a file, or whose file is older, names its tiles by its picture's pieces.
//!
//! The cells are kept in square chunks, each shared between copies of the
//! map until one of them paints in it. Undo keeps a copy of the map before
//! and after each change, so a stroke costs only the chunks it touched,
//! however big the map.

use crate::turns::Turn;
use crate::world::Transform;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A tile map file's extension.
pub const EXTENSION: &str = "cmap";
/// The file's format: a file newer than this is refused.
pub const FORMAT: u32 = 2;
/// The biggest tile map file read: a million cells, written plainly, fit.
pub const MAX_BYTES: usize = 48 << 20;

/// The most cells a map may have painted.
pub const MOST_CELLS: usize = 1_000_000;
/// The most tile names a collider of tiles may list as walked over.
pub const MOST_TILE_NAMES: usize = 10_000;
/// The farthest a cell may be from the map's place, each way.
pub const FARTHEST: i32 = 100_000;
/// The most cells one fill paints.
pub const MOST_FILLED: usize = 100_000;

/// A chunk's side, in cells.
pub const CHUNK: i32 = 16;

/// A cell's place in its chunk: across times the side, plus up, so cells
/// go across then up, as they always have (saved files keep that order).
fn in_chunk(at: (i32, i32)) -> u8 {
    (at.0.rem_euclid(CHUNK) * CHUNK + at.1.rem_euclid(CHUNK)) as u8
}

/// The cell at place `n` of the chunk at `place`.
fn cell_of(place: (i32, i32), n: u8) -> (i32, i32) {
    (
        place.0 * CHUNK + i32::from(n) / CHUNK,
        place.1 * CHUNK + i32::from(n) % CHUNK,
    )
}

/// A chunk of cells as it was, or nothing painted.
#[derive(Debug, Clone, Default)]
pub(crate) struct Square(Option<Arc<Chunk>>);

impl Square {
    /// Whether `other` is the same chunk, not painted on since.
    pub(crate) fn is(&self, other: &Square) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    /// Whether its cells within `deep` of the square it's the neighbour of,
    /// `side` of that one, are as `other`'s, both of one map.
    pub(crate) fn is_beside(&self, other: &Square, side: (i32, i32), deep: i32) -> bool {
        if self.is(other) {
            return true;
        }
        let near = |side: i32| match side {
            -1 => CHUNK - deep..CHUNK,
            1 => 0..deep,
            _ => 0..CHUNK,
        };
        let cell = |square: &Square, at| square.0.as_ref().and_then(|c| c.get(in_chunk(at)));
        near(side.0).all(|x| near(side.1).all(|y| cell(self, (x, y)) == cell(other, (x, y))))
    }
}

/// The most cells a chunk keeps as a short list; past it, it's a full
/// block of cells.
const FEW: usize = 32;

/// No tile: an empty cell in a full chunk.
const EMPTY: u32 = u32::MAX;

/// One chunk's painted cells, each its tile's place in the palette: a
/// short list (by place in the chunk) while it has few, so a map of
/// scattered cells stays small; a full block of cells, read straight by
/// place, once it has more.
#[derive(Debug, Clone)]
enum Chunk {
    Few(Vec<(u8, u32)>),
    Full {
        cells: Box<[u32; 256]>,
        painted: u16,
    },
}

/// Two chunks are the same when they hold the same tiles in the same
/// cells, whichever way each keeps them.
impl PartialEq for Chunk {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl Default for Chunk {
    fn default() -> Self {
        Chunk::Few(Vec::new())
    }
}

impl Chunk {
    fn get(&self, n: u8) -> Option<u32> {
        match self {
            Chunk::Few(few) => few.binary_search_by_key(&n, |c| c.0).ok().map(|i| few[i].1),
            Chunk::Full { cells, .. } => Some(cells[usize::from(n)]).filter(|t| *t != EMPTY),
        }
    }

    /// Puts tile `tile` at `n`: whether the cell was empty before.
    fn insert(&mut self, n: u8, tile: u32) -> bool {
        match self {
            Chunk::Few(few) => match few.binary_search_by_key(&n, |c| c.0) {
                Ok(i) => {
                    few[i].1 = tile;
                    false
                }
                Err(i) => {
                    few.insert(i, (n, tile));
                    if few.len() > FEW {
                        let mut cells = Box::new([EMPTY; 256]);
                        for (at, t) in few.iter() {
                            cells[usize::from(*at)] = *t;
                        }
                        let painted = few.len() as u16;
                        *self = Chunk::Full { cells, painted };
                    }
                    true
                }
            },
            Chunk::Full { cells, painted } => {
                let was = std::mem::replace(&mut cells[usize::from(n)], tile);
                if was == EMPTY {
                    *painted += 1;
                }
                was == EMPTY
            }
        }
    }

    /// Empties `n`: whether it was painted.
    fn remove(&mut self, n: u8) -> bool {
        match self {
            Chunk::Few(few) => match few.binary_search_by_key(&n, |c| c.0) {
                Ok(i) => {
                    few.remove(i);
                    true
                }
                Err(_) => false,
            },
            Chunk::Full { cells, painted } => {
                let was = std::mem::replace(&mut cells[usize::from(n)], EMPTY);
                if was != EMPTY {
                    *painted -= 1;
                }
                was != EMPTY
            }
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            Chunk::Few(few) => few.is_empty(),
            Chunk::Full { painted, .. } => *painted == 0,
        }
    }

    /// Its painted cells, by place in the chunk, and their tiles.
    fn iter(&self) -> ChunkCells<'_> {
        ChunkCells { chunk: self, at: 0 }
    }
}

/// A chunk's painted cells in order (see [`Chunk::iter`]).
struct ChunkCells<'a> {
    chunk: &'a Chunk,
    at: usize,
}

impl Iterator for ChunkCells<'_> {
    type Item = (u8, u32);

    fn next(&mut self) -> Option<(u8, u32)> {
        match self.chunk {
            Chunk::Few(few) => {
                let cell = few.get(self.at).copied();
                self.at += 1;
                cell
            }
            Chunk::Full { cells, .. } => {
                while self.at < cells.len() {
                    let n = self.at;
                    self.at += 1;
                    if cells[n] != EMPTY {
                        return Some((n as u8, cells[n]));
                    }
                }
                None
            }
        }
    }
}

/// The chunk cell `at` is in.
fn chunk_of(at: (i32, i32)) -> (i32, i32) {
    (at.0.div_euclid(CHUNK), at.1.div_euclid(CHUNK))
}

/// The box round `map`'s painted cells in the world, for the map's entity
/// standing at `placed`, its cells measured at `per_unit` pixels a unit;
/// nothing for a map with none painted.
pub fn painted_area(map: &TileMap, placed: &Transform, per_unit: f32) -> Option<crate::grid::Area> {
    let (least, most) = map.bounds()?;
    let per_unit = per_unit.max(f32::EPSILON);
    let [w, h] = [map.cell[0] as f32 / per_unit, map.cell[1] as f32 / per_unit];
    Some(crate::grid::around(
        placed,
        [
            [least.0 as f32 * w, least.1 as f32 * h],
            [(most.0 as f32 + 1.0) * w, (most.1 as f32 + 1.0) * h],
        ],
    ))
}

/// The cell of a map standing as `seen`, with cells `cell` units each,
/// that the world point `world` is in.
pub fn cell_at(seen: &Transform, cell: [f32; 2], world: [f32; 2]) -> (i32, i32) {
    let [x, y] = seen.into_local(world);
    let cx = (x / cell[0].max(f32::EPSILON)).floor();
    let cy = (y / cell[1].max(f32::EPSILON)).floor();
    let clamp = |v: f32| v.clamp(-(FARTHEST as f32) - 1.0, FARTHEST as f32 + 1.0) as i32;
    (clamp(cx), clamp(cy))
}

/// The middle of cell `at`, in the world, of a map standing as `seen`
/// with cells `cell` units each: where [`cell_at`] finds that cell.
pub fn cell_middle(seen: &Transform, cell: [f32; 2], at: (i32, i32)) -> [f32; 2] {
    let local = Transform::at([(at.0 as f32 + 0.5) * cell[0], (at.1 as f32 + 0.5) * cell[1]]);
    seen.then(&local).position
}

/// Where an Asset stands on a map: the lower left of the cells it covers, and
/// those of them that are its own.
pub type Standing = ((i32, i32), Vec<(i32, i32)>);

/// A tile: a cell of one of a tile map's pictures, by the name game code
/// paints it with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tile {
    /// Its name, one game code can use.
    pub name: String,
    /// The picture it's a cell of, by the Library's ID.
    pub picture: String,
    /// Which cell of the picture: across and down, from its top left.
    pub at: [u32; 2],
    /// Its part of the picture, when it isn't one of the map's cells (a
    /// sprite sheet's piece): left, top, width and height in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<[u32; 4]>,
    /// For a piece bigger than a cell (an Asset): which of the cells it
    /// covers this tile stands for. Its first cell, at its bottom left, is
    /// the piece itself and draws it whole; the others draw nothing and
    /// only hold their cell. Filled in by the editor, never written.
    #[serde(skip)]
    pub asset: Option<AssetPart>,
    /// The tags its sprite sheet sorts it under (the sheet's own, not the
    /// project's): only for finding it while painting. Filled in by the
    /// editor, never written.
    #[serde(skip)]
    pub labels: Vec<String>,
    /// Whether it blocks: a tile that isn't is walked over, a floor.
    #[serde(default = "solid", skip_serializing_if = "is_solid")]
    pub solid: bool,
    /// Whether it's solid only from above, as a platform is.
    #[serde(default, skip_serializing_if = "is_false")]
    pub one_way: bool,
    /// Its other outlines, for one that's solid in several places: each as
    /// its `outline`, which is the first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<Vec<[f32; 2]>>,
    /// Whether villagers sent somewhere keep off it, though it can be
    /// walked over: a flower bed.
    #[serde(default, skip_serializing_if = "is_false")]
    pub kept_off: bool,
    /// Whether it stops light, throwing a shadow, solid or not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub stops_light: bool,
    /// How hard a hit breaks it out of its map: 0 for never.
    #[serde(default, with = "crate::short", skip_serializing_if = "is_nothing")]
    pub strength: f32,
    /// The project's material it's made of, by name; empty for its map's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub material: String,
    /// One of the project's tags, which game code asks a cell about
    /// (`entity.tileHasTag`); empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag: String,
    /// The set of tiles it joins with, by name: painting one picks, for
    /// each cell of the set, the tile whose sides match its neighbours.
    /// Empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub joins: String,
    /// Which of its neighbours it joins: [`UP`], [`RIGHT`], [`DOWN`],
    /// [`LEFT`], and in a set where corners count, the corners too.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sides: u8,
    /// The tiles it shows after itself, one after another, over and over:
    /// none for a tile that doesn't move.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<String>,
    /// How many of its frames it shows a second, while it has some.
    #[serde(default = "frame_speed", skip_serializing_if = "is_frame_speed")]
    pub speed: f32,
    /// How its frames play: over and over, back and forth, or once.
    #[serde(default, skip_serializing_if = "Plays::is_loop")]
    pub plays: Plays,
    /// Whether each cell painted with it starts at a frame of its own, so
    /// a pond's water doesn't all ripple in step.
    #[serde(default, skip_serializing_if = "is_false")]
    pub random_start: bool,
    /// Other tiles of the map a cell painted with it may show instead,
    /// each as often as its weight says: grass with a flower now and then.
    /// The cell's place picks, so a map looks the same every time it's
    /// drawn. None for a tile that always shows itself.
    #[serde(default, rename = "random", skip_serializing_if = "Vec::is_empty")]
    pub random: Vec<RandomLook>,
    /// How often it shows itself among its random looks.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub weight: u32,
    /// Its shape for collisions, as points round it in its picture's
    /// pixels from the cell's top left, across and down: a slope, a half
    /// block. None (fewer than three) for a tile that, solid, blocks its
    /// whole cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<[f32; 2]>,
    /// A round shape its outline was made from (a circle or a capsule),
    /// kept so its size and place can be changed again; the outline is
    /// what collides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<RoundShape>,
    /// The point of its picture, in its pixels from the top left, that
    /// sits on its cell's bottom middle when painted: for art not drawn
    /// quite in the middle of its piece. None: its own bottom middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<[f32; 2]>,
    /// Whether it stands up on the ground (a tree, a house) rather than
    /// lying as part of it: 0 lying. Standing, it's drawn among the
    /// level's entities, by where its pivot is, and of an Asset only this
    /// many rows of cells from its foot block, so people walk behind the
    /// rest.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub stands: u8,
    /// The sprite sheet folder its piece is in (`Town/Paths`), "" for
    /// none: given from its sheet as a map takes its tiles, never written
    /// with the map.
    #[serde(skip)]
    pub folder: String,
}

impl Tile {
    /// Every outline it's solid in: none for one solid all over.
    pub fn outlines(&self) -> impl Iterator<Item = &Vec<[f32; 2]>> {
        let first = Some(&self.outline).filter(|o| o.len() >= 3);
        let others = self
            .others
            .iter()
            .filter(move |o| first.is_some() && o.len() >= 3);
        first.into_iter().chain(others)
    }
}

/// A round collision shape, in a cell's pixels from its top left: a
/// circle (`size` its width and height, the same) or a capsule (upright
/// when taller than wide, sideways when wider), round its `centre`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundShape {
    /// A capsule, rather than a circle.
    #[serde(default, skip_serializing_if = "is_false")]
    pub capsule: bool,
    /// Its middle, in the cell's pixels.
    pub centre: [f32; 2],
    /// Its width and height, in pixels.
    pub size: [f32; 2],
}

/// How many points each half of a round shape's outline has.
const ROUND_HALF: usize = 13;

impl RoundShape {
    /// A circle `diameter` pixels across round `centre`.
    pub fn circle(centre: [f32; 2], diameter: f32) -> Self {
        Self {
            capsule: false,
            centre,
            size: [diameter, diameter],
        }
    }

    /// Kept inside a cell `cell` pixels: no bigger than it, its middle
    /// moved so it fits, at least a pixel each way.
    pub fn fitted(mut self, cell: [f32; 2]) -> Self {
        for ((size, centre), most) in self.size.iter_mut().zip(&mut self.centre).zip(cell) {
            let most = most.max(1.0);
            *size = size.clamp(1.0, most);
            *centre = centre.clamp(*size / 2.0, most - *size / 2.0);
        }
        if !self.capsule {
            let d = self.size[0].min(self.size[1]);
            self.size = [d, d];
        }
        self
    }

    /// The points round it, clockwise as drawn (y down): what collides.
    pub fn outline(&self) -> Vec<[f32; 2]> {
        let [cx, cy] = self.centre;
        let [w, h] = self.size;
        let r = w.min(h) / 2.0;
        // The two ends' middles: apart along the long side, or together.
        let (a, b) = if w >= h {
            let reach = w / 2.0 - r;
            ([cx + reach, cy], [cx - reach, cy])
        } else {
            let reach = h / 2.0 - r;
            ([cx, cy + reach], [cx, cy - reach])
        };
        // Half a turn round each end, starting where the long side
        // leaves it.
        let start = if w >= h {
            -std::f32::consts::FRAC_PI_2
        } else {
            0.0
        };
        let mut points = Vec::with_capacity(ROUND_HALF * 2);
        for (end, from) in [(a, start), (b, start + std::f32::consts::PI)] {
            for k in 0..ROUND_HALF {
                let turn = from + std::f32::consts::PI * k as f32 / (ROUND_HALF - 1) as f32;
                points.push([end[0] + r * turn.cos(), end[1] + r * turn.sin()]);
            }
        }
        let same =
            |p: &[f32; 2], q: &[f32; 2]| (p[0] - q[0]).abs() < 1e-4 && (p[1] - q[1]).abs() < 1e-4;
        points.dedup_by(|p, q| same(p, q));
        if points.len() > 1 && same(&points[0], &points[points.len() - 1]) {
            points.pop();
        }
        points
    }
}

/// One cell of an Asset, a piece covering several cells: the Asset's
/// name, this cell's place among its cells (across and up from its bottom
/// left), and how many cells it covers each way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetPart {
    /// The Asset's name, as game code knows it.
    pub name: String,
    /// This cell's place among its cells, across and up from its bottom
    /// left.
    pub at: [u32; 2],
    /// How many cells it covers, across and up.
    pub span: [u32; 2],
}

/// The name of an Asset's cell other than its first: never one a piece
/// can have, as `#` isn't allowed in names.
pub fn asset_cell_name(asset: &str, at: [u32; 2]) -> String {
    format!("{asset}#{}_{}", at[0], at[1])
}

/// The most cells an Asset covers each way.
pub const MOST_ASSET_SPAN: u32 = 64;

/// One of a tile's random looks: another tile of the map, and how often
/// it's shown (against the tile's own weight and its other looks').
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RandomLook {
    /// The tile shown, by name.
    pub tile: String,
    /// How often, from 1 up.
    #[serde(default = "one")]
    pub weight: u32,
}

fn one() -> u32 {
    1
}

fn is_one(n: &u32) -> bool {
    *n == 1
}

/// The most a weight can be.
pub const MOST_WEIGHT: u32 = 100;

/// A number from 0 up to (not including) `total`, the same every time for
/// cell `at`: which of a tile's random looks the cell shows.
pub fn cell_pick(at: (i32, i32), total: u32) -> u32 {
    // A cell's two numbers mixed into one well-stirred number.
    let mut v = (u64::from(at.0 as u32) << 32) | u64::from(at.1 as u32);
    v = v.wrapping_add(0x9e37_79b9_7f4a_7c15);
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    v ^= v >> 31;
    (v % u64::from(total.max(1))) as u32
}

fn frame_speed() -> f32 {
    FRAME_SPEED
}

fn is_frame_speed(speed: &f32) -> bool {
    *speed == FRAME_SPEED
}

/// An animated tile's frames a second, as made.
pub const FRAME_SPEED: f32 = 4.0;

impl Tile {
    /// The tile a cell at `at` painted with it shows, by name: itself, or
    /// one of its random looks, as their weights say.
    pub fn chosen_for(&self, at: (i32, i32)) -> &str {
        if self.random.is_empty() {
            return &self.name;
        }
        let weight = |w: u32| w.clamp(1, MOST_WEIGHT);
        let total = weight(self.weight) + self.random.iter().map(|r| weight(r.weight)).sum::<u32>();
        let mut left = cell_pick(at, total);
        if left < weight(self.weight) {
            return &self.name;
        }
        left -= weight(self.weight);
        for look in &self.random {
            if left < weight(look.weight) {
                return &look.tile;
            }
            left -= weight(look.weight);
        }
        &self.name
    }

    /// The tile shown at game time `time`, by name: itself, or one of its
    /// frames.
    pub fn shown_at(&self, time: f64) -> &str {
        if self.frames.is_empty() || self.speed.is_nan() || self.speed <= 0.0 || !time.is_finite() {
            return &self.name;
        }
        let count = self.frames.len() + 1;
        let step = (time * f64::from(self.speed)).floor().max(0.0) as usize;
        match self.plays.frame(step, count) {
            0 => &self.name,
            n => &self.frames[n - 1],
        }
    }
}

impl Tile {
    /// The tile shown at game time `time` in the cell at `at`, by name: as
    /// [`Tile::shown_at`], each cell starting at a frame of its own when
    /// it starts at random.
    pub fn shown_in(&self, time: f64, at: (i32, i32)) -> &str {
        if !self.random_start || self.speed <= 0.0 || !self.speed.is_finite() {
            return self.shown_at(time);
        }
        let count = (self.frames.len() + 1) as f64;
        let offset = f64::from(cell_scatter(at)) * count / f64::from(self.speed);
        self.shown_at(time + offset)
    }
}

/// A number from 0 to 1 that looks random but is always the same for the
/// cell at `at`.
fn cell_scatter(at: (i32, i32)) -> f32 {
    let mut x = (at.0 as u32)
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add((at.1 as u32).wrapping_mul(0x85eb_ca6b));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

/// How an animated tile's frames play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Plays {
    /// First to last, over and over.
    #[default]
    Loop,
    /// First to last and back again, over and over.
    BackAndForth,
    /// First to last once, then staying on the last.
    Once,
}

impl Plays {
    /// Whether it plays over and over, as made.
    fn is_loop(&self) -> bool {
        *self == Self::Loop
    }

    /// Which of `count` frames step `step` shows (0 the first).
    pub fn frame(self, step: usize, count: usize) -> usize {
        let count = count.max(1);
        match self {
            Self::Loop => step % count,
            Self::Once => step.min(count - 1),
            Self::BackAndForth if count < 2 => 0,
            Self::BackAndForth => {
                let round = 2 * (count - 1);
                let at = step % round;
                if at < count { at } else { round - at }
            }
        }
    }
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

/// A tile's neighbour above, in [`Tile::sides`].
pub const UP: u8 = 1;
/// To the right.
pub const RIGHT: u8 = 2;
/// Below.
pub const DOWN: u8 = 4;
/// To the left.
pub const LEFT: u8 = 8;
/// Above and right, counted in a set where corners count.
pub const UP_RIGHT: u8 = 16;
/// Below and right.
pub const DOWN_RIGHT: u8 = 32;
/// Below and left.
pub const DOWN_LEFT: u8 = 64;
/// Above and left.
pub const UP_LEFT: u8 = 128;

/// A set of tiles that join their neighbours: by their 4 sides (16 tiles
/// make a whole set) or, with `corners`, their 8 neighbours (47 tiles).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinSet {
    /// Its name.
    pub name: String,
    /// Whether corners count too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub corners: bool,
    /// The other sets its tiles go on into, as those go on into it: wet soil
    /// beside dry. Said by either of the two.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
}

/// Whether tiles of `sets`' sets `a` and `b` go on into each other.
pub fn join_each_other(sets: &[JoinSet], a: &str, b: &str) -> bool {
    let says = |one: &str, other: &str| {
        let set = sets.iter().find(|s| s.name == one);
        set.is_some_and(|s| s.also.iter().any(|also| also == other))
    };
    a == b || says(a, b) || says(b, a)
}

/// Each neighbour of a cell: its bit in [`Tile::sides`] and how far it is.
const NEIGHBOURS: [(u8, (i32, i32)); 8] = [
    (UP, (0, 1)),
    (RIGHT, (1, 0)),
    (DOWN, (0, -1)),
    (LEFT, (-1, 0)),
    (UP_RIGHT, (1, 1)),
    (DOWN_RIGHT, (1, -1)),
    (DOWN_LEFT, (-1, -1)),
    (UP_LEFT, (-1, 1)),
];

/// A corner's bit and the two sides that must join for it to count.
const CORNERS: [(u8, u8, u8); 4] = [
    (UP_RIGHT, UP, RIGHT),
    (DOWN_RIGHT, DOWN, RIGHT),
    (DOWN_LEFT, DOWN, LEFT),
    (UP_LEFT, UP, LEFT),
];

fn solid() -> bool {
    true
}

fn is_nothing(v: &f32) -> bool {
    *v == 0.0
}

fn is_solid(solid: &bool) -> bool {
    *solid
}

/// What a cell value holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ValueKind {
    /// Yes or no (game code's `CellFlag`).
    #[default]
    YesNo,
    /// A number (`CellNumber`).
    Number,
    /// Words (`CellWord`): a crop's name.
    Words,
}

/// A value every cell of a tile map keeps for itself, as its file names
/// it: Tilled, Watered, Crop, Days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellValueKind {
    /// Its name, one game code can use.
    pub name: String,
    /// What it holds.
    pub kind: ValueKind,
}

/// A cell's value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CellValue {
    /// Yes or no.
    Yes(bool),
    /// A number.
    Number(f64),
    /// Words.
    Words(String),
}

impl CellValue {
    /// Whether it's what a cell holds before anything is set: no, 0 or no
    /// words, so it isn't kept.
    pub fn is_unset(&self) -> bool {
        match self {
            Self::Yes(on) => !on,
            Self::Number(n) => *n == 0.0,
            Self::Words(w) => w.is_empty(),
        }
    }

    /// Whether it's of `kind`.
    pub fn is(&self, kind: ValueKind) -> bool {
        matches!(
            (self, kind),
            (Self::Yes(_), ValueKind::YesNo)
                | (Self::Number(_), ValueKind::Number)
                | (Self::Words(_), ValueKind::Words)
        )
    }
}

/// The most cells keeping values of their own in one map.
pub const MOST_VALUED: usize = 1_000_000;

/// A tile as painted: by name, and how it's turned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Painted {
    /// The tile's name.
    pub tile: String,
    /// How it's turned.
    pub turn: Turn,
}

/// A map's painted cells as a file keeps them (see [`TileMap::packed`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Packed {
    /// The tiles painted, each once for each way it's turned.
    pub names: Vec<String>,
    /// How each of `names` is turned, by [`Turn::number`]: empty when all
    /// are as drawn.
    pub turns: Vec<u8>,
    /// Each painted cell: across, up, and its tile's place in `names`.
    pub cells: Vec<[i32; 3]>,
}

/// A tile map.
#[derive(Debug, Clone, Default)]
pub struct TileMap {
    /// Its tile map file, by the Library's ID: empty for a map kept in its
    /// level.
    pub file: String,
    /// The picture its tiles are pieces of, by the Library's ID.
    pub picture: String,
    /// Each cell's size, in the picture's pixels.
    pub cell: [u32; 2],
    /// The pictures its tiles come from, by the Library's ID, from its
    /// file.
    pub pictures: Vec<String>,
    /// Its tiles, from its file: none for a map naming its tiles by its
    /// picture's pieces.
    pub tiles: Arc<Vec<Tile>>,
    /// Whether its painted cells are still in its file, as an older level
    /// kept them: the editor moves them into the level as it opens.
    pub cells_in_file: bool,
    /// The values each cell keeps, from its file.
    pub values: Arc<Vec<CellValueKind>>,
    /// The game code's modules its file puts on every entity showing it,
    /// by name, as the game starts.
    pub code: Vec<String>,
    /// Its sets of tiles that join their neighbours, from its file.
    pub sets: Arc<Vec<JoinSet>>,
    /// The sprite sheets it paints with, by the Library's ID: for such a
    /// map, its tiles, values, code and sets are its sheets' pieces and
    /// settings, filled in by the editor, never written in its file.
    pub sheets: Vec<String>,
    /// Each cell's values set, by the value's name: none kept as unset.
    cell_values: BTreeMap<(i32, i32), BTreeMap<String, CellValue>>,
    palette: Vec<Painted>,
    /// The painted cells, chunk by chunk; no chunk is ever empty.
    chunks: BTreeMap<(i32, i32), Arc<Chunk>>,
    /// How many cells are painted.
    count: usize,
}

/// Two maps are the same when they're kept in the same file and show the
/// same tiles in the same cells, however their palettes are ordered.
impl PartialEq for TileMap {
    fn eq(&self, other: &Self) -> bool {
        if self.file != other.file
            || self.picture != other.picture
            || self.cell != other.cell
            || self.count != other.count
            || self.pictures != other.pictures
            || self.tiles != other.tiles
            || self.values != other.values
            || self.code != other.code
            || self.sets != other.sets
            || self.sheets != other.sheets
            || self.cell_values != other.cell_values
        {
            return false;
        }
        // Copies share their untouched chunks: those are the same without
        // looking inside.
        if self.palette == other.palette {
            return self.chunks.len() == other.chunks.len()
                && self
                    .chunks
                    .iter()
                    .zip(&other.chunks)
                    .all(|((a, x), (b, y))| a == b && (Arc::ptr_eq(x, y) || x == y));
        }
        self.painted().eq(other.painted())
    }
}

impl TileMap {
    /// Renames its tiles as `renames` says (old name to new): whether any
    /// changed.
    pub fn rename_tiles(&mut self, renames: &std::collections::BTreeMap<String, String>) -> bool {
        let mut changed = false;
        for Painted { tile: name, .. } in &mut self.palette {
            if let Some(now) = renames.get(name.as_str()) {
                name.clone_from(now);
                changed = true;
            } else if let Some((asset, cell)) = name.split_once('#')
                && let Some(now) = renames.get(asset)
            {
                // An Asset's other cells follow it.
                *name = format!("{now}#{cell}");
                changed = true;
            }
        }
        changed
    }

    /// An empty map of `picture`'s tiles, `cell` pixels each.
    pub fn new(picture: &str, cell: [u32; 2]) -> Self {
        Self {
            file: String::new(),
            picture: picture.to_string(),
            cell: [cell[0].max(1), cell[1].max(1)],
            pictures: Vec::new(),
            tiles: Arc::new(Vec::new()),
            cells_in_file: false,
            values: Arc::new(Vec::new()),
            code: Vec::new(),
            sets: Arc::new(Vec::new()),
            sheets: Vec::new(),
            cell_values: BTreeMap::new(),
            palette: Vec::new(),
            chunks: BTreeMap::new(),
            count: 0,
        }
    }

    /// The tile called `name`, if its file has one.
    pub fn tile(&self, name: &str) -> Option<&Tile> {
        self.tiles.iter().find(|t| t.name == name)
    }

    /// How far `tile`'s picture is moved from standing on its cell's
    /// bottom middle by its pivot, in pixels right and down: its collision
    /// outline moves with it.
    pub fn nudge(&self, tile: &Tile) -> [f32; 2] {
        let Some([px, py]) = tile.pivot else {
            return [0.0, 0.0];
        };
        let [_, _, w, h] = self.part_of(tile);
        [w as f32 / 2.0 - px, h as f32 - py]
    }

    /// The part of its picture tile `tile` shows, in the picture's pixels:
    /// left, top, width, height.
    pub fn part_of(&self, tile: &Tile) -> [u32; 4] {
        if let Some(part) = tile.part {
            return part;
        }
        let [w, h] = self.cell;
        [tile.at[0] * w, tile.at[1] * h, w, h]
    }

    /// Takes what its file says (pictures, cells' size and tiles) from
    /// `file`, keeping its painted cells.
    pub fn take_tiles_from(&mut self, file: &TileMap) {
        self.picture.clone_from(&file.picture);
        self.cell = file.cell;
        self.pictures.clone_from(&file.pictures);
        self.tiles = file.tiles.clone();
        self.values = file.values.clone();
        self.code.clone_from(&file.code);
        self.sets = file.sets.clone();
        self.sheets.clone_from(&file.sheets);
    }

    /// Paints `tile` at cell `at` (or empties it with none), as [`Self::set`]
    /// does, then has every cell of a joining set there and around it show
    /// the tile of its set whose sides match its neighbours. Whether
    /// anything changed.
    pub fn paint(&mut self, at: (i32, i32), tile: Option<&str>) -> bool {
        self.paint_turned(at, tile, Turn::default())
    }

    /// As [`Self::paint`], the tile turned: one that stands up on the
    /// ground is only mirrored, and one of a joining set (which has a tile
    /// for every way round) is as drawn. An Asset's bottom left cell, as it
    /// then looks, is at `at`.
    pub fn paint_turned(&mut self, at: (i32, i32), tile: Option<&str>, turn: Turn) -> bool {
        let turn = tile.map_or(turn, |name| self.turn_painted(name, turn));
        // An Asset takes every cell it covers; whatever stood in a cell
        // painted (an Asset there) goes whole.
        let span = tile
            .and_then(|n| self.tile(n))
            .and_then(|t| t.asset.as_ref())
            .filter(|a| a.at == [0, 0])
            .map(|a| a.span);
        let Some(span) = span.filter(|s| *s != [1, 1]) else {
            let mut changed = self.take_asset_at(at);
            changed |= self.paint_one(at, tile, turn);
            return changed;
        };
        let [across, up] = turn.span(span);
        let name = tile.unwrap_or_default().to_string();
        let mut changed = false;
        for j in 0..up as i32 {
            for i in 0..across as i32 {
                changed |= self.take_asset_at((at.0 + i, at.1 + j));
            }
        }
        for j in 0..span[1] {
            for i in 0..span[0] {
                let [x, y] = turn.cell([i, j], span);
                let cell = (at.0 + x as i32, at.1 + y as i32);
                let shown = if [i, j] == [0, 0] {
                    name.clone()
                } else {
                    asset_cell_name(&name, [i, j])
                };
                changed |= self.paint_one(cell, Some(&shown), turn);
            }
        }
        changed
    }

    /// Paints `tile` (or empties, with none) in every cell from corner `a`
    /// to corner `b`, as painting each does, an Asset side by side where
    /// it fits whole: whether anything changed. Nothing for an area of
    /// more than [`MOST_CELLS`].
    pub fn paint_area(&mut self, a: (i32, i32), b: (i32, i32), tile: Option<&str>) -> bool {
        let far = |v: i32| v.clamp(-FARTHEST, FARTHEST);
        let (x0, x1) = (far(a.0.min(b.0)), far(a.0.max(b.0)));
        let (y0, y1) = (far(a.1.min(b.1)), far(a.1.max(b.1)));
        let cells = i64::from(x1 - x0 + 1) * i64::from(y1 - y0 + 1);
        if cells > MOST_CELLS as i64 {
            return false;
        }
        let span = tile
            .and_then(|n| self.tile(n))
            .and_then(|t| t.asset.as_ref())
            .map_or([1, 1], |asset| asset.span)
            .map(|v| v as i32);
        let has_assets = self.tiles.iter().any(|t| t.asset.is_some());
        let has_joins = self.tiles.iter().any(|t| !t.joins.is_empty());
        let mut changed = false;
        for y in (y0..=y1 - span[1] + 1).step_by(span[1] as usize) {
            for x in (x0..=x1 - span[0] + 1).step_by(span[0] as usize) {
                if span != [1, 1] {
                    changed |= self.paint((x, y), tile);
                    continue;
                }
                if has_assets {
                    changed |= self.take_asset_at((x, y));
                }
                changed |= self.set((x, y), tile);
            }
        }
        // Joined once all are there, not over and over as each is.
        if changed && has_joins {
            for y in y0 - 1..=y1 + 1 {
                for x in x0 - 1..=x1 + 1 {
                    self.rejoin((x, y));
                }
            }
        }
        changed
    }

    /// How a tile painted with `turn` ends up turned (see
    /// [`Self::paint_turned`]).
    pub fn turn_painted(&self, tile: &str, turn: Turn) -> Turn {
        match self.tile(tile) {
            Some(t) if !t.joins.is_empty() => Turn::default(),
            Some(t) if t.stands > 0 => turn.upright(),
            _ => turn,
        }
    }

    /// Empties every cell of the Asset standing in cell `at`, if one does:
    /// whether any was emptied.
    pub fn take_asset_at(&mut self, at: (i32, i32)) -> bool {
        let cells = self.asset_at(at).map_or(Vec::new(), |(_, cells)| cells);
        let mut changed = false;
        for cell in cells {
            changed |= self.set(cell, None);
        }
        changed
    }

    /// The Asset standing in cell `at`, if one does: the lower left of the
    /// cells it covers, as it looks, and those of them still its own.
    pub fn asset_at(&self, at: (i32, i32)) -> Option<Standing> {
        let asset_of = |cell| self.get(cell).and_then(|n| self.tile(n)?.asset.as_ref());
        let part = asset_of(at)?;
        let turn = self.turn(at);
        let [x, y] = turn.cell(part.at, part.span);
        let first = (at.0 - x as i32, at.1 - y as i32);
        let mut cells = Vec::new();
        for j in 0..part.span[1] {
            for i in 0..part.span[0] {
                let [x, y] = turn.cell([i, j], part.span);
                let cell = (first.0 + x as i32, first.1 + y as i32);
                let ours = asset_of(cell)
                    .filter(|_| self.turn(cell) == turn)
                    .is_some_and(|a| a.name == part.name && a.at == [i, j]);
                if ours {
                    cells.push(cell);
                }
            }
        }
        Some((first, cells))
    }

    /// The name game code knows cell `at`'s tile by: an Asset's for any of
    /// its cells.
    pub fn shown_name(&self, at: (i32, i32)) -> Option<&str> {
        let name = self.get(at)?;
        Some(
            self.tile(name)
                .and_then(|t| t.asset.as_ref())
                .map_or(name, |a| a.name.as_str()),
        )
    }

    /// Paints one cell, its joined neighbours following.
    fn paint_one(&mut self, at: (i32, i32), tile: Option<&str>, turn: Turn) -> bool {
        let joins = |map: &Self, name: Option<&str>| {
            name.and_then(|n| map.tile(n))
                .is_some_and(|t| !t.joins.is_empty())
        };
        let was_joined = joins(self, self.get(at));
        let mut changed = self.set_turned(at, tile, turn);
        if changed && (was_joined || joins(self, tile)) {
            changed |= self.rejoin_around(at);
        }
        changed
    }

    /// Has cell `at` and its 8 neighbours each show the tile of their set
    /// that fits: whether any changed.
    pub fn rejoin_around(&mut self, at: (i32, i32)) -> bool {
        let mut changed = false;
        for dy in -1..=1 {
            for dx in -1..=1 {
                changed |= self.rejoin((at.0 + dx, at.1 + dy));
            }
        }
        changed
    }

    /// Which of cell `at`'s neighbours are of the set `set`, or one it also
    /// joins, as
    /// [`Tile::sides`] has them: a corner only when both its sides are too,
    /// and only in a set where corners count.
    pub fn sides_at(&self, at: (i32, i32), set: &JoinSet) -> u8 {
        let of_set = |cell: (i32, i32)| {
            self.get(cell).and_then(|n| self.tile(n)).is_some_and(|t| {
                !t.joins.is_empty() && join_each_other(&self.sets, &set.name, &t.joins)
            })
        };
        let mut sides = 0;
        for (bit, (dx, dy)) in NEIGHBOURS.iter().take(4) {
            if of_set((at.0 + dx, at.1 + dy)) {
                sides |= bit;
            }
        }
        if set.corners {
            for (corner, a, b) in CORNERS {
                let (_, (dx, dy)) = NEIGHBOURS
                    .iter()
                    .find(|(bit, _)| *bit == corner)
                    .copied()
                    .unwrap_or((0, (0, 0)));
                if sides & a != 0 && sides & b != 0 && of_set((at.0 + dx, at.1 + dy)) {
                    sides |= corner;
                }
            }
        }
        sides
    }

    /// Has cell `at`, if it shows a tile of a joining set, show the set's
    /// tile whose sides match its neighbours (the closest, without an exact
    /// one): whether it changed.
    fn rejoin(&mut self, at: (i32, i32)) -> bool {
        let Some(set_name) = self
            .get(at)
            .and_then(|n| self.tile(n))
            .map(|t| t.joins.clone())
            .filter(|j| !j.is_empty())
        else {
            return false;
        };
        let set = self
            .sets
            .iter()
            .find(|s| s.name == set_name)
            .cloned()
            .unwrap_or(JoinSet {
                name: set_name.clone(),
                corners: false,
                also: Vec::new(),
            });
        let wanted = self.sides_at(at, &set);
        let mask = if set.corners { 0xff } else { 0x0f };
        let best = self
            .tiles
            .iter()
            .filter(|t| t.joins == set_name)
            .max_by_key(|t| {
                let have = t.sides & mask;
                let right = (have & wanted).count_ones() as i32;
                let wrong = (have ^ wanted).count_ones() as i32;
                // An exact match first, then the most sides right and fewest
                // wrong.
                // A tile drawn for corners in a set where they don't count
                // comes last.
                let extra = (t.sides & !mask).count_ones() as i32;
                (i32::from(have == wanted), right - wrong, -extra)
            })
            .map(|t| t.name.clone());
        match best {
            Some(name) if self.get(at) != Some(name.as_str()) => self.set(at, Some(&name)),
            _ => false,
        }
    }

    /// The kind of value called `name`, if its file has one.
    pub fn value_kind(&self, name: &str) -> Option<ValueKind> {
        self.values.iter().find(|v| v.name == name).map(|v| v.kind)
    }

    /// Cell `at`'s value called `name`, if it's set.
    pub fn value(&self, at: (i32, i32), name: &str) -> Option<&CellValue> {
        self.cell_values.get(&at)?.get(name)
    }

    /// Every value set on cell `at`, by name.
    pub fn values_at(&self, at: (i32, i32)) -> impl Iterator<Item = (&str, &CellValue)> {
        self.cell_values
            .get(&at)
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.as_str(), v))
    }

    /// Every cell with a value set, with its values.
    pub fn valued_cells(&self) -> impl Iterator<Item = ((i32, i32), &BTreeMap<String, CellValue>)> {
        self.cell_values.iter().map(|(at, v)| (*at, v))
    }

    /// Sets cell `at`'s value called `name` (unset with none, or a value
    /// cells hold to begin with): whether it changed. Never past the
    /// farthest cell or the most valued cells.
    pub fn set_value(&mut self, at: (i32, i32), name: &str, value: Option<CellValue>) -> bool {
        if at.0.abs() > FARTHEST || at.1.abs() > FARTHEST {
            return false;
        }
        let value = value.filter(|v| !v.is_unset());
        match value {
            None => {
                let Some(values) = self.cell_values.get_mut(&at) else {
                    return false;
                };
                let gone = values.remove(name).is_some();
                if values.is_empty() {
                    self.cell_values.remove(&at);
                }
                gone
            }
            Some(value) => {
                if self.value(at, name) == Some(&value) {
                    return false;
                }
                if !self.cell_values.contains_key(&at) && self.cell_values.len() >= MOST_VALUED {
                    return false;
                }
                self.cell_values
                    .entry(at)
                    .or_default()
                    .insert(name.to_string(), value);
                true
            }
        }
    }

    /// Renames value `was` to `now` in every cell: whether any changed.
    pub fn rename_value(&mut self, was: &str, now: &str) -> bool {
        let mut changed = false;
        for values in self.cell_values.values_mut() {
            if let Some(v) = values.remove(was) {
                values.insert(now.to_string(), v);
                changed = true;
            }
        }
        changed
    }

    /// The tile at cell `at`, if it isn't empty.
    pub fn get(&self, at: (i32, i32)) -> Option<&str> {
        self.look(at).map(|p| p.tile.as_str())
    }

    /// The tile at cell `at` and how it's turned, if it isn't empty.
    pub fn look(&self, at: (i32, i32)) -> Option<&Painted> {
        let n = self.chunks.get(&chunk_of(at))?.get(in_chunk(at))?;
        self.palette.get(n as usize)
    }

    /// The chunk at `place`, to tell later whether it's been painted on
    /// since ([`Square::is`]).
    pub(crate) fn square(&self, place: (i32, i32)) -> Square {
        Square(self.chunks.get(&place).cloned())
    }

    /// How the tile at cell `at` is turned: as drawn for an empty one.
    pub fn turn(&self, at: (i32, i32)) -> Turn {
        self.look(at).map(|p| p.turn).unwrap_or_default()
    }

    /// Paints `tile` as drawn at cell `at`, or empties it with none.
    /// Whether it changed: never past the farthest cell or the most cells.
    pub fn set(&mut self, at: (i32, i32), tile: Option<&str>) -> bool {
        self.set_turned(at, tile, Turn::default())
    }

    /// As [`Self::set`], the tile turned.
    pub fn set_turned(&mut self, at: (i32, i32), tile: Option<&str>, turn: Turn) -> bool {
        if at.0.abs() > FARTHEST || at.1.abs() > FARTHEST {
            return false;
        }
        let place = chunk_of(at);
        match tile {
            None => {
                let Some(chunk) = self.chunks.get_mut(&place) else {
                    return false;
                };
                if chunk.get(in_chunk(at)).is_none() {
                    return false;
                }
                Arc::make_mut(chunk).remove(in_chunk(at));
                if chunk.is_empty() {
                    self.chunks.remove(&place);
                }
                self.count -= 1;
                true
            }
            Some(name) => {
                let same = |p: &Painted| p.tile == name && p.turn == turn;
                let was = self.look(at);
                if was.is_some_and(same) {
                    return false;
                }
                if was.is_none() && self.count >= MOST_CELLS {
                    return false;
                }
                let n = match self.palette.iter().position(same) {
                    Some(n) => n,
                    None => {
                        self.palette.push(Painted {
                            tile: name.to_string(),
                            turn,
                        });
                        self.palette.len() - 1
                    }
                };
                let chunk = self.chunks.entry(place).or_default();
                if Arc::make_mut(chunk).insert(in_chunk(at), n as u32) {
                    self.count += 1;
                }
                true
            }
        }
    }

    /// How many cells are painted.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether no cell is painted.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Every painted cell and its tile, chunk by chunk, always in the same
    /// order for the same cells.
    pub fn cells(&self) -> impl Iterator<Item = ((i32, i32), &str)> {
        self.cells_in_chunks(|_, _| true)
    }

    /// Every painted cell with its tile and how it's turned, in the same
    /// order as [`Self::cells`].
    fn painted(&self) -> impl Iterator<Item = ((i32, i32), &Painted)> {
        self.numbered_cells_in_chunks(|_, _| true)
            .filter_map(|(at, n)| Some((at, self.palette.get(n)?)))
    }

    /// The painted cells of the chunks `keep` keeps, given each chunk's
    /// least and most cells, so a chunk out of sight is passed over whole
    /// without looking at its cells. In the same order as [`Self::cells`].
    pub fn cells_in_chunks<'a>(
        &'a self,
        keep: impl Fn((i32, i32), (i32, i32)) -> bool + 'a,
    ) -> impl Iterator<Item = ((i32, i32), &'a str)> + 'a {
        self.chunks
            .iter()
            .filter(move |(place, _)| {
                let least = (place.0 * CHUNK, place.1 * CHUNK);
                keep(least, (least.0 + CHUNK - 1, least.1 + CHUNK - 1))
            })
            .flat_map(|(place, chunk)| chunk.iter().map(move |(n, t)| (cell_of(*place, n), t)))
            .filter_map(|(at, n)| Some((at, self.palette.get(n as usize)?.tile.as_str())))
    }

    /// As [`Self::cells_in_chunks`], each cell's tile given by its place in
    /// [`Self::palette`]: for drawing, which works out how each tile looks
    /// once rather than for every cell.
    pub fn numbered_cells_in_chunks<'a>(
        &'a self,
        keep: impl Fn((i32, i32), (i32, i32)) -> bool + 'a,
    ) -> impl Iterator<Item = ((i32, i32), usize)> + 'a {
        self.chunks
            .iter()
            .filter(move |(place, _)| {
                let least = (place.0 * CHUNK, place.1 * CHUNK);
                keep(least, (least.0 + CHUNK - 1, least.1 + CHUNK - 1))
            })
            .flat_map(|(place, chunk)| {
                chunk
                    .iter()
                    .map(move |(n, t)| (cell_of(*place, n), t as usize))
            })
    }

    /// As [`Self::numbered_cells_in_chunks`], for the chunks holding cells
    /// from `least` to `most` (across and up, both kept), found by where
    /// they are rather than by looking at every chunk: a view of a huge
    /// map costs what's in it.
    pub fn numbered_cells_between(
        &self,
        least: (i32, i32),
        most: (i32, i32),
    ) -> impl Iterator<Item = ((i32, i32), usize)> + '_ {
        let low = (least.0.div_euclid(CHUNK), least.1.div_euclid(CHUNK));
        let high = (most.0.div_euclid(CHUNK), most.1.div_euclid(CHUNK));
        // Chunks are kept in order across, then up: one run up each column.
        (low.0..=high.0.max(low.0 - 1))
            .flat_map(move |column| {
                self.chunks
                    .range((column, low.1)..=(column, high.1.max(low.1)))
            })
            .flat_map(|(place, chunk)| {
                chunk
                    .iter()
                    .map(move |(n, t)| (cell_of(*place, n), t as usize))
            })
    }

    /// The tiles painted, each once for each way it's turned: what
    /// [`Self::numbered_cells_in_chunks`] numbers its cells by.
    pub fn palette(&self) -> &[Painted] {
        &self.palette
    }

    /// The least and most cells painted, each way.
    pub fn bounds(&self) -> Option<((i32, i32), (i32, i32))> {
        let mut cells = self
            .chunks
            .iter()
            .flat_map(|(place, chunk)| chunk.iter().map(move |(n, _)| cell_of(*place, n)));
        let first = cells.next()?;
        Some(cells.fold((first, first), |(min, max), at| {
            (
                (min.0.min(at.0), min.1.min(at.1)),
                (max.0.max(at.0), max.1.max(at.1)),
            )
        }))
    }

    /// The cells painted differently in this map than in `before`, each
    /// with what it shows now (none for emptied), by row then across.
    /// Chunks the two still share are passed over without looking inside,
    /// so it costs what was painted since the copy, not the whole map.
    pub fn cells_changed_since(&self, before: &TileMap) -> Vec<((i32, i32), Option<Painted>)> {
        let mut places: Vec<(i32, i32)> = self.chunks.keys().copied().collect();
        places.extend(before.chunks.keys().copied());
        places.sort_unstable();
        places.dedup();
        let mut changed = Vec::new();
        for place in places {
            let (now, was) = (self.chunks.get(&place), before.chunks.get(&place));
            if let (Some(now), Some(was)) = (now, was)
                && Arc::ptr_eq(now, was)
            {
                continue;
            }
            let mut cells: Vec<(i32, i32)> = now
                .into_iter()
                .chain(was)
                .flat_map(|c| c.iter().map(|(n, _)| cell_of(place, n)))
                .collect();
            cells.sort_unstable();
            cells.dedup();
            for at in cells {
                let tile = self.look(at);
                if tile != before.look(at) {
                    changed.push((at, tile.cloned()));
                }
            }
        }
        changed.sort_unstable_by_key(|(at, _)| (at.1, at.0));
        changed
    }

    /// The least and most cells of the painted chunks, each way: the
    /// painted cells lie within, and it costs a look at each chunk, never
    /// at its cells.
    pub fn chunk_bounds(&self) -> Option<((i32, i32), (i32, i32))> {
        let least = self
            .chunks
            .keys()
            .copied()
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)))?;
        let most = self
            .chunks
            .keys()
            .copied()
            .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))?;
        Some((
            (least.0 * CHUNK, least.1 * CHUNK),
            (most.0 * CHUNK + CHUNK - 1, most.1 * CHUNK + CHUNK - 1),
        ))
    }

    /// Paints `tile` (or empties, with none) over every cell joined to
    /// `from` that shows what `from` shows, going across and up and down.
    /// An empty `from` fills only within the painted cells' bounds, so a
    /// fill never runs off forever. How many cells changed.
    pub fn fill(&mut self, from: (i32, i32), tile: Option<&str>) -> usize {
        self.fill_turned(from, tile, Turn::default())
    }

    /// As [`Self::fill`], the tile turned.
    pub fn fill_turned(&mut self, from: (i32, i32), tile: Option<&str>, turn: Turn) -> usize {
        if self.get(from) == tile && (tile.is_none() || self.turn(from) == turn) {
            return 0;
        }
        self.fill_mixed(from, turn, |_| tile.map(str::to_string))
    }

    /// Fills as [`TileMap::fill`] does, each cell filled with the tile
    /// `pick` gives for it (a random mix), turned: how many cells changed.
    pub fn fill_mixed(
        &mut self,
        from: (i32, i32),
        turn: Turn,
        mut pick: impl FnMut((i32, i32)) -> Option<String>,
    ) -> usize {
        let was = self.get(from).map(str::to_string);
        let Some((min, max)) = self.bounds().or_else(|| was.as_ref().map(|_| (from, from))) else {
            return 0;
        };
        let inside =
            |at: (i32, i32)| at.0 >= min.0 && at.0 <= max.0 && at.1 >= min.1 && at.1 <= max.1;
        if !inside(from) {
            return 0;
        }
        let mut seen = std::collections::HashSet::new();
        let mut going = vec![from];
        let mut changed = 0;
        while let Some(at) = going.pop() {
            if changed >= MOST_FILLED || !inside(at) || !seen.insert(at) {
                continue;
            }
            if self.get(at).map(str::to_string) != was {
                continue;
            }
            let tile = pick(at);
            if self.set_turned(at, tile.as_deref(), turn) {
                changed += 1;
            }
            for next in [
                (at.0 + 1, at.1),
                (at.0 - 1, at.1),
                (at.0, at.1 + 1),
                (at.0, at.1 - 1),
            ] {
                going.push(next);
            }
        }
        changed
    }

    /// The tiles used, each once, and every cell as its place and its
    /// tile's place among them: what a level file keeps.
    pub fn packed(&self) -> Packed {
        let mut packed = Packed::default();
        packed.cells.reserve(self.count);
        // Each tile's place among those used, by its place in the palette.
        let mut places: Vec<Option<i32>> = vec![None; self.palette.len()];
        let mut used: Vec<&Painted> = Vec::new();
        for (at, n) in self.numbered_cells_in_chunks(|_, _| true) {
            let Some(look) = self.palette.get(n) else {
                continue;
            };
            let place = *places[n].get_or_insert_with(|| {
                let known = used.iter().position(|u| *u == look);
                known.unwrap_or_else(|| {
                    used.push(look);
                    used.len() - 1
                }) as i32
            });
            packed.cells.push([at.0, at.1, place]);
        }
        packed.names = used.iter().map(|u| u.tile.clone()).collect();
        if used.iter().any(|u| !u.turn.is_none()) {
            packed.turns = used.iter().map(|u| u.turn.number()).collect();
        }
        packed
    }

    /// A map from what [`Self::packed`] gives, or why it can't be one.
    pub fn unpacked(picture: &str, cell: [u32; 2], packed: &Packed) -> Result<Self, String> {
        if packed.cells.len() > MOST_CELLS {
            return Err(format!("it has more than {MOST_CELLS} tiles"));
        }
        if cell[0] == 0 || cell[1] == 0 || cell[0] > 8192 || cell[1] > 8192 {
            return Err("its cells' size isn't from 1 to 8192 pixels".to_string());
        }
        let mut map = Self::new(picture, cell);
        for [x, y, n] in &packed.cells {
            let n = usize::try_from(*n).ok();
            let name = n
                .and_then(|n| packed.names.get(n))
                .ok_or("a tile names no tile in its list")?;
            let turn = n.and_then(|n| packed.turns.get(n)).copied();
            let turn =
                Turn::numbered(turn.unwrap_or(0)).ok_or("a tile is turned in a way there isn't")?;
            if x.abs() > FARTHEST || y.abs() > FARTHEST {
                return Err("a tile is too far from its map".to_string());
            }
            map.set_turned((*x, *y), Some(name), turn);
        }
        Ok(map)
    }
}

/// A tile map file as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    format: u32,
    /// Its first picture, as an older file named it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    picture: String,
    cell: [u32; 2],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pictures: Vec<String>,
    #[serde(default, rename = "tile", skip_serializing_if = "Vec::is_empty")]
    tiles: Vec<Tile>,
    #[serde(default, rename = "value", skip_serializing_if = "Vec::is_empty")]
    values: Vec<CellValueKind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    code: Vec<String>,
    #[serde(default, rename = "set", skip_serializing_if = "Vec::is_empty")]
    sets: Vec<JoinSet>,
    /// The sprite sheets it paints with, by ID.
    #[serde(default, rename = "sheet", skip_serializing_if = "Vec::is_empty")]
    sheets: Vec<String>,
    /// The cells an older file kept, kept until every level showing it
    /// has taken them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    names: Vec<String>,
    /// How each of `names` is turned, when any is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    turns: Vec<u8>,
    /// Each painted cell: across, up, and its tile's place in `names`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cells: Vec<[i32; 3]>,
}

/// A tile map file's text for `map` (its file's ID isn't written: the
/// Library knows it).
pub fn write(map: &TileMap) -> String {
    let Packed {
        names,
        turns,
        cells,
    } = map.packed();
    // A map painting with sprite sheets has its tiles from them.
    let own = map.sheets.is_empty();
    let saved = Saved {
        format: FORMAT,
        picture: map.picture.clone(),
        cell: map.cell,
        pictures: map.pictures.clone(),
        tiles: if own { map.tiles.to_vec() } else { Vec::new() },
        values: if own { map.values.to_vec() } else { Vec::new() },
        code: if own { map.code.clone() } else { Vec::new() },
        sets: if own { map.sets.to_vec() } else { Vec::new() },
        sheets: map.sheets.clone(),
        names,
        turns,
        cells,
    };
    // Plain strings and numbers always make TOML.
    toml::to_string(&saved).unwrap_or_default()
}

/// The map a tile map file's text holds, or why it can't be read. Its
/// `file` is left empty, for the caller to give.
pub fn read(text: &str) -> Result<TileMap, String> {
    if text.len() > MAX_BYTES {
        return Err("it's too big".to_string());
    }
    let saved: Saved = toml::from_str(text).map_err(|e| e.message().to_string())?;
    if saved.format > FORMAT {
        return Err("it was made by a newer Cascade Engine".to_string());
    }
    if saved.tiles.len() > MOST_TILE_NAMES || saved.pictures.len() > MOST_TILE_NAMES {
        return Err("it has too many tiles".to_string());
    }
    let packed = Packed {
        names: saved.names,
        turns: saved.turns,
        cells: saved.cells,
    };
    let mut map = TileMap::unpacked(&saved.picture, saved.cell, &packed)?;
    map.pictures = saved.pictures;
    if map.picture.is_empty() {
        map.picture = map.pictures.first().cloned().unwrap_or_default();
    }
    if saved.values.len() > MOST_TILE_NAMES {
        return Err("it has too many cell values".to_string());
    }
    map.tiles = Arc::new(saved.tiles);
    map.values = Arc::new(saved.values);
    if saved.code.len() > MOST_TILE_NAMES {
        return Err("it has too much code".to_string());
    }
    map.code = saved.code;
    if saved.sets.len() > MOST_TILE_NAMES {
        return Err("it has too many sets of tiles".to_string());
    }
    map.sets = Arc::new(saved.sets);
    if saved.sheets.len() > MOST_TILE_NAMES {
        return Err("it paints with too many sprite sheets".to_string());
    }
    map.sheets = saved.sheets;
    Ok(map)
}

#[cfg(test)]
#[path = "tiles_tests.rs"]
mod tests;

/// The most points a tile's collision outline may have.
pub const MOST_OUTLINE_POINTS: usize = 64;

/// The outline round the seen pixels of a cell `size` pixels across and
/// down, from `alpha` (one number a pixel, row by row from the top left;
/// above 0 is seen): its biggest patch's edge, its steps smoothed into
/// slopes, as points in pixels from the cell's top left, across and down.
/// None when no pixel is seen, or every one is (the whole cell blocks).
pub fn trace_outline(alpha: &[u8], size: [u32; 2]) -> Vec<[f32; 2]> {
    let [w, h] = [size[0] as i32, size[1] as i32];
    if w <= 0 || h <= 0 || alpha.len() < (w * h) as usize {
        return Vec::new();
    }
    let seen =
        |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && alpha[(y * w + x) as usize] > 0;
    if (0..h).all(|y| (0..w).all(|x| seen(x, y))) || !(0..h).any(|y| (0..w).any(|x| seen(x, y))) {
        return Vec::new();
    }
    // Every edge between a seen pixel and an unseen one, going round with
    // the seen side on the right (down being +y): a loop of pixel corners.
    let mut next: std::collections::HashMap<(i32, i32), Vec<(i32, i32)>> =
        std::collections::HashMap::new();
    for y in 0..h {
        for x in 0..w {
            if !seen(x, y) {
                continue;
            }
            if !seen(x, y - 1) {
                next.entry((x, y)).or_default().push((x + 1, y));
            }
            if !seen(x + 1, y) {
                next.entry((x + 1, y)).or_default().push((x + 1, y + 1));
            }
            if !seen(x, y + 1) {
                next.entry((x + 1, y + 1)).or_default().push((x, y + 1));
            }
            if !seen(x - 1, y) {
                next.entry((x, y + 1)).or_default().push((x, y));
            }
        }
    }
    // Each loop in turn; the longest is the patch's outside.
    let mut best: Vec<(i32, i32)> = Vec::new();
    let mut starts: Vec<(i32, i32)> = next.keys().copied().collect();
    starts.sort_unstable();
    for start in starts {
        let mut loop_points = Vec::new();
        let mut at = start;
        while let Some(to) = next.get_mut(&at).and_then(Vec::pop) {
            loop_points.push(at);
            at = to;
            if at == start {
                break;
            }
        }
        if loop_points.len() > best.len() {
            best = loop_points;
        }
    }
    let points: Vec<[f32; 2]> = best.iter().map(|&(x, y)| [x as f32, y as f32]).collect();
    let mut smoothed = simplify_loop(&points, 1.0);
    // Never more than an outline may have: smoothed more until it fits.
    let mut tolerance = 1.0;
    while smoothed.len() > MOST_OUTLINE_POINTS {
        tolerance *= 1.5;
        smoothed = simplify_loop(&points, tolerance);
    }
    smoothed
}

/// `points`, a closed loop, with every point taken away that lies within
/// `tolerance` of the line its neighbours left would make.
fn simplify_loop(points: &[[f32; 2]], tolerance: f32) -> Vec<[f32; 2]> {
    if points.len() < 4 {
        return points.to_vec();
    }
    // Split at the point furthest from the first, then each half.
    let far = (1..points.len())
        .max_by(|a, b| distance(points[0], points[*a]).total_cmp(&distance(points[0], points[*b])))
        .unwrap_or(1);
    let mut kept = vec![points[0]];
    simplify_run(&points[..=far], tolerance, &mut kept);
    let mut back: Vec<[f32; 2]> = points[far..].to_vec();
    back.push(points[0]);
    simplify_run(&back, tolerance, &mut kept);
    kept.pop();
    kept
}

/// The points of the run `run` kept, after its first, added to `kept`.
fn simplify_run(run: &[[f32; 2]], tolerance: f32, kept: &mut Vec<[f32; 2]>) {
    let (Some(&first), Some(&last)) = (run.first(), run.last()) else {
        return;
    };
    let mut furthest = (0, 0.0);
    for (n, p) in run.iter().enumerate().take(run.len() - 1).skip(1) {
        let d = off_line(*p, first, last);
        if d > furthest.1 {
            furthest = (n, d);
        }
    }
    if furthest.1 > tolerance {
        simplify_run(&run[..=furthest.0], tolerance, kept);
        simplify_run(&run[furthest.0..], tolerance, kept);
    } else {
        kept.push(last);
    }
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How far `p` is from the line through `a` and `b`.
fn off_line(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let long = dx.hypot(dy);
    if long <= f32::EPSILON {
        return distance(p, a);
    }
    ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / long
}

/// What a tile's outline collides as, in its cell from its bottom left,
/// a cell being 1 across and up: a solid box (its body, below where any
/// slope starts), and the pieces of its top that are walked on (slopes,
/// and flat tops above the body), as lines. Nothing for an outline of
/// fewer than three points.
pub fn outline_collision(outline: &[[f32; 2]], cell: [u32; 2]) -> OutlineParts {
    let mut parts = OutlineParts::default();
    if outline.len() < 3 {
        return parts;
    }
    let [w, h] = [cell[0].max(1) as f32, cell[1].max(1) as f32];
    // Up the cell from its bottom, as the world goes.
    let mut points: Vec<[f32; 2]> = outline
        .iter()
        .map(|p| [p[0].clamp(0.0, w) / w, 1.0 - p[1].clamp(0.0, h) / h])
        .collect();
    // Round the way the inside is on the left.
    let area: f32 = (0..points.len())
        .map(|n| {
            let [a, b] = [points[n], points[(n + 1) % points.len()]];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    if area < 0.0 {
        points.reverse();
    }
    let edges: Vec<[[f32; 2]; 2]> = (0..points.len())
        .map(|n| [points[n], points[(n + 1) % points.len()]])
        .collect();
    // A top: going right to left, the inside under it.
    const FLAT: f32 = 1e-4;
    let tops: Vec<[[f32; 2]; 2]> = edges
        .iter()
        .copied()
        .filter(|[a, b]| b[0] < a[0] - FLAT)
        .collect();
    let slopes: Vec<[[f32; 2]; 2]> = tops
        .iter()
        .copied()
        .filter(|[a, b]| (a[1] - b[1]).abs() > FLAT)
        .collect();
    let low = points.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
    let high = points
        .iter()
        .map(|p| p[1])
        .fold(f32::NEG_INFINITY, f32::max);
    let left = points.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
    let right = points
        .iter()
        .map(|p| p[0])
        .fold(f32::NEG_INFINITY, f32::max);
    let body_top = slopes
        .iter()
        .map(|[a, b]| a[1].min(b[1]))
        .fold(high, f32::min);
    if body_top > low + FLAT {
        parts.body = Some([[left, low], [right, body_top]]);
    }
    parts.lines = tops
        .into_iter()
        .filter(|[a, b]| (a[1] - b[1]).abs() > FLAT || a[1] > body_top + FLAT)
        .collect();
    parts
}

/// What a tile's outline collides as ([`outline_collision`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OutlineParts {
    /// The solid box, least and most corners.
    pub body: Option<[[f32; 2]; 2]>,
    /// The pieces of its top walked on, each from one end to the other.
    pub lines: Vec<[[f32; 2]; 2]>,
}

/// Whether `b` is false, so a capsule's flag is only written when set.
fn is_false(b: &bool) -> bool {
    !*b
}
