//! Ground of hills in a 3D level: heights at the crossings of an even grid,
//! what it's made of at each, and holes in it. It's kept in pieces, so digging
//! changes only the pieces it's in, and a copy of it costs next to nothing.

use crate::in3d::{Triangles, V3, along, cross, dot, length};
use physics3d::body::Surface;
use physics3d::ground::Ground;
use physics3d::maths::V3 as Way;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use std::sync::Arc;

/// How many crossings a piece has each way, and so how many cells.
pub const ACROSS: usize = 16;
/// The most pieces ground has each way.
pub const MOST_PIECES: u32 = 32;
/// The most earths ground is made of.
pub const MOST_EARTHS: usize = 8;
/// How far up and down from its place it goes, in units at size 1.
pub const HIGHEST: f32 = 127.0;
/// The least and the most a cell measures.
pub const CELLS: [f32; 2] = [0.1, 16.0];
/// Heights are kept in whole steps of this, so what's saved is what there was.
const STEP: f32 = 1.0 / 256.0;

/// How many rows of the piece beside it a piece is made with.
const RIM: usize = 3;

/// What one crossing of the grid is like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Spot {
    /// How high it is, in steps.
    high: i16,
    /// Which of the ground's earths it's made of.
    pub earth: u8,
    /// The cell to its right and ahead of it is a hole.
    pub hole: bool,
}

impl Spot {
    /// How high it is, in units.
    pub fn high(&self) -> f32 {
        f32::from(self.high) * STEP
    }

    /// Has it be `high`, as near as heights are kept.
    pub fn set_high(&mut self, high: f32) {
        self.high = (high.clamp(-HIGHEST, HIGHEST) / STEP).round() as i16;
    }
}

/// One piece of ground.
type Piece = [Spot; ACROSS * ACROSS];

/// What ground is made of in places: grass, rock, sand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Earth {
    /// Its colour.
    #[serde(with = "crate::short")]
    pub colour: [f32; 3],
    /// The project's material it's made of, by name: empty for its collider's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub material: String,
}

impl Default for Earth {
    fn default() -> Self {
        Self {
            colour: [0.33, 0.42, 0.27],
            material: String::new(),
        }
    }
}

/// Ground of hills, its middle on its entity's place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Ground3 {
    /// How far apart its crossings are, in units.
    #[serde(with = "crate::short")]
    pub cell: f32,
    /// How many pieces it has, to the right and ahead.
    size: [u32; 2],
    /// What it's made of, by number.
    #[serde(rename = "earth")]
    pub earths: Vec<Earth>,
    /// Its pieces, a row to the right after another.
    #[serde(serialize_with = "written", deserialize_with = "read")]
    pieces: Vec<Arc<Piece>>,
}

impl Default for Ground3 {
    fn default() -> Self {
        Self::flat([4, 4], 1.0)
    }
}

fn written<S: Serializer>(pieces: &[Arc<Piece>], to: S) -> Result<S::Ok, S::Error> {
    to.collect_seq(pieces.iter().map(|piece| piece_words(piece)))
}

fn read<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<Arc<Piece>>, D::Error> {
    let words: Vec<String> = Vec::deserialize(from)?;
    let made = words.iter().map(|w| piece_from(w).map(Arc::new));
    made.collect::<Option<_>>()
        .ok_or_else(|| D::Error::custom("a piece of its ground can't be read"))
}

/// The letters six bits are written as.
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// A spot in four letters: its height in 16 bits, a hole in one, its earth in
/// seven.
fn spot_letters(spot: &Spot) -> [u8; 4] {
    let bits =
        u32::from(spot.high as u16) << 8 | u32::from(spot.hole) << 7 | u32::from(spot.earth & 0x7F);
    [18, 12, 6, 0].map(|by| LETTERS[(bits >> by & 63) as usize])
}

fn spot_from(letters: &[u8]) -> Option<Spot> {
    let mut bits = 0u32;
    for letter in letters {
        let six = LETTERS.iter().position(|l| l == letter)?;
        bits = bits << 6 | six as u32;
    }
    Some(Spot {
        high: (bits >> 8 & 0xFFFF) as u16 as i16,
        hole: bits >> 7 & 1 == 1,
        earth: (bits & 0x7F) as u8,
    })
}

/// A piece in letters: one spot's for a piece that's the same all over.
fn piece_words(piece: &Piece) -> String {
    let is_even = piece.iter().all(|spot| *spot == piece[0]);
    let count = if is_even { 1 } else { piece.len() };
    let letters = piece[..count].iter().flat_map(spot_letters);
    letters.map(char::from).collect()
}

fn piece_from(words: &str) -> Option<Piece> {
    let words = words.as_bytes();
    let mut piece = [Spot::default(); ACROSS * ACROSS];
    if words.len() == 4 {
        piece.fill(spot_from(words)?);
        return Some(piece);
    }
    if words.len() != 4 * piece.len() {
        return None;
    }
    for (spot, letters) in piece.iter_mut().zip(words.chunks(4)) {
        *spot = spot_from(letters)?;
    }
    Some(piece)
}

/// Where a line met ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetGround {
    /// How far along the line.
    pub far: f32,
    /// The way the ground faces there.
    pub out: V3,
}

/// What a brush does to ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Brush {
    /// Up by so much in the middle, less towards its edge; under 0, down.
    Raise(f32),
    /// A share of the way to how high it is round there.
    Smooth(f32),
    /// To a height, a share of the way.
    Level(f32, f32),
    /// Made of the earth with this number.
    Paint(u8),
    /// A hole, or filled again.
    Hole(bool),
}

/// A number from -1 to 1 for a crossing of a grid, always the same.
fn chance(x: i32, z: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (z as u32).wrapping_mul(0x85EB_CA77)
        ^ seed.wrapping_mul(0xC2B2_AE3D);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 12;
    n = n.wrapping_mul(0x297A_2D39);
    n ^= n >> 15;
    n as f32 / u32::MAX as f32 * 2.0 - 1.0
}

/// Smooth chance at any place: hills one unit across, from -1 to 1.
fn rolling(x: f32, z: f32, seed: u32) -> f32 {
    let (cx, cz) = (x.floor(), z.floor());
    let smooth = |v: f32| v * v * v * (v * (v * 6.0 - 15.0) + 10.0);
    let (sx, sz) = (smooth(x - cx), smooth(z - cz));
    let at = |dx: i32, dz: i32| chance(cx as i32 + dx, cz as i32 + dz, seed);
    let near = at(0, 0) + (at(1, 0) - at(0, 0)) * sx;
    let far = at(0, 1) + (at(1, 1) - at(0, 1)) * sx;
    near + (far - near) * sz
}

impl Ground3 {
    /// Level ground of `size` pieces with crossings `cell` apart.
    pub fn flat(size: [u32; 2], cell: f32) -> Self {
        let size = size.map(|n| n.clamp(1, MOST_PIECES));
        let one = Arc::new([Spot::default(); ACROSS * ACROSS]);
        Self {
            cell,
            size,
            earths: vec![Earth::default()],
            pieces: vec![one; (size[0] * size[1]) as usize],
        }
    }

    /// How many pieces it has, to the right and ahead.
    pub fn pieces(&self) -> [u32; 2] {
        self.size
    }

    /// Has it be `size` pieces, what's in both staying where it was round its
    /// middle.
    pub fn resize(&mut self, size: [u32; 2]) {
        let mut made = Self::flat(size, self.cell);
        let by = [0, 1].map(|n| (made.size[n] as i32 - self.size[n] as i32).div_euclid(2));
        for z in 0..made.size[1] as i32 {
            for x in 0..made.size[0] as i32 {
                if let Some(was) = self.number(x - by[0], z - by[1]) {
                    let at = (z * made.size[0] as i32 + x) as usize;
                    made.pieces[at] = self.pieces[was].clone();
                }
            }
        }
        (self.size, self.pieces) = (made.size, made.pieces);
    }

    /// How wide and deep it is, in units.
    pub fn wide(&self) -> [f32; 2] {
        self.size.map(|n| (n * ACROSS as u32) as f32 * self.cell)
    }

    /// The number of the piece `x` to the right and `z` ahead of the first.
    fn number(&self, x: i32, z: i32) -> Option<usize> {
        let [w, d] = self.size.map(|n| n as i32);
        ((0..w).contains(&x) && (0..d).contains(&z)).then(|| (z * w + x) as usize)
    }

    /// The crossing `x` to the right and `z` ahead of its first corner: past
    /// its side it's as at the side.
    pub fn spot(&self, x: i32, z: i32) -> Spot {
        let most = self.size.map(|n| (n as usize * ACROSS) as i32 - 1);
        let (x, z) = (x.clamp(0, most[0]) as usize, z.clamp(0, most[1]) as usize);
        let piece = z / ACROSS * self.size[0] as usize + x / ACROSS;
        self.pieces[piece][z % ACROSS * ACROSS + x % ACROSS]
    }

    /// Where a crossing is, from its entity's place.
    fn place(&self, x: i32, z: i32) -> V3 {
        let [w, d] = self.wide();
        let at = |n: i32, wide: f32| n as f32 * self.cell - 0.5 * wide;
        [at(x, w), self.spot(x, z).high(), at(z, d)]
    }

    /// How far to the right and ahead of its first corner a place is, in cells.
    fn cells(&self, x: f32, z: f32) -> [f32; 2] {
        let [w, d] = self.wide();
        [(x + 0.5 * w) / self.cell, (z + 0.5 * d) / self.cell]
    }

    /// Whether the cell at a crossing is there and no hole.
    fn is_cell(&self, x: i32, z: i32) -> bool {
        let most = self.size.map(|n| (n as usize * ACROSS) as i32);
        (0..most[0]).contains(&x) && (0..most[1]).contains(&z) && !self.spot(x, z).hole
    }

    /// Whether the cell at a crossing is cut from there to the crossing across,
    /// or the other way: whichever bends less, so ridges stay ridges.
    fn is_cut_across(&self, x: i32, z: i32) -> bool {
        let high = |dx: i32, dz: i32| i32::from(self.spot(x + dx, z + dz).high);
        (high(0, 0) - high(1, 1)).abs() <= (high(1, 0) - high(0, 1)).abs()
    }

    /// The two triangles of the cell at a crossing, facing up.
    fn cell_of(&self, x: i32, z: i32) -> [[V3; 3]; 2] {
        let at = |dx: i32, dz: i32| self.place(x + dx, z + dz);
        let (a, b, c, d) = (at(0, 0), at(1, 0), at(1, 1), at(0, 1));
        if self.is_cut_across(x, z) {
            [[a, d, c], [a, c, b]]
        } else {
            [[a, d, b], [d, c, b]]
        }
    }

    /// How high it is at a place across from its entity's, and the way it faces
    /// there: none past its sides or in a hole.
    pub fn at(&self, x: f32, z: f32) -> Option<(f32, V3)> {
        let [cx, cz] = self.cells(x, z).map(|v| v.floor() as i32);
        if !self.is_cell(cx, cz) {
            return None;
        }
        let two = self.cell_of(cx, cz);
        let of = |[a, b, c]: [V3; 3]| {
            let out = cross(along(b, a, -1.0), along(c, a, -1.0));
            let out = out.map(|v| v / length(out).max(1.0e-12));
            let high = a[1] - (out[0] * (x - a[0]) + out[2] * (z - a[2])) / out[1].max(1.0e-6);
            (high, out)
        };
        // Which side of the line between the two it's on.
        let is_first = {
            let [a, b, c] = two[0];
            let side = |p: V3, q: V3| (q[0] - p[0]) * (z - p[2]) - (q[2] - p[2]) * (x - p[0]);
            let all = [side(a, b), side(b, c), side(c, a)];
            all.iter().all(|s| *s <= 1.0e-5) || all.iter().all(|s| *s >= -1.0e-5)
        };
        Some(of(two[usize::from(!is_first)]))
    }

    /// Which earth it's made of at a place.
    pub fn earth_at(&self, x: f32, z: f32) -> Option<&Earth> {
        let [cx, cz] = self.cells(x, z).map(|v| v.round() as i32);
        self.earths.get(usize::from(self.spot(cx, cz).earth))
    }

    /// The first place the line from `from` along `way`, `far` at most, comes
    /// down through it.
    pub fn meets(&self, from: V3, way: V3, far: f32) -> Option<MetGround> {
        let [w, d] = self.wide();
        // Only while it's over it.
        let (mut start, mut end) = (0.0f32, far);
        for (n, half) in [(0, 0.5 * w), (2, 0.5 * d)] {
            if way[n].abs() < 1.0e-9 {
                if from[n].abs() > half {
                    return None;
                }
                continue;
            }
            let ends = [(-half - from[n]) / way[n], (half - from[n]) / way[n]];
            start = start.max(ends[0].min(ends[1]));
            end = end.min(ends[0].max(ends[1]));
        }
        let level = (way[0] * way[0] + way[2] * way[2]).sqrt();
        // Half a cell at a time, or straight down in one.
        let step = 0.5 * self.cell / level.max(1.0e-6);
        let over = |t: f32| {
            let at = along(from, way, t);
            Some(at[1] - self.at(at[0], at[2])?.0)
        };
        if start >= end {
            return None;
        }
        let mut was = (start, over(start));
        while was.0 < end {
            let now = (was.0 + step).min(end);
            let now = (now, over(now));
            if let ((_, Some(a)), (_, Some(b))) = (was, now)
                && a >= 0.0
                && b < 0.0
            {
                let (mut low, mut high) = (was.0, now.0);
                for _ in 0..24 {
                    let mid = 0.5 * (low + high);
                    if over(mid).is_some_and(|v| v >= 0.0) {
                        low = mid;
                    } else {
                        high = mid;
                    }
                }
                let at = along(from, way, low);
                let out = self.at(at[0], at[2])?.1;
                return Some(MetGround { far: low, out });
            }
            was = now;
        }
        None
    }

    /// Goes over it with a brush `wide` from its middle at a place to its edge,
    /// in units. Whether anything changed.
    pub fn brush(&mut self, [x, z]: [f32; 2], wide: f32, does: Brush) -> bool {
        let [mx, mz] = self.cells(x, z);
        let far = wide / self.cell;
        let most = self.size.map(|n| (n as usize * ACROSS) as i32 - 1);
        let from = |v: f32| ((v - far).ceil() as i32).max(0);
        let to = |v: f32, most: i32| ((v + far).floor() as i32).min(most);
        let was = self.clone();
        let mut is_other = false;
        for cz in from(mz)..=to(mz, most[1]) {
            for cx in from(mx)..=to(mx, most[0]) {
                // A cell is in it by its middle, a crossing by itself.
                let half = if matches!(does, Brush::Hole(_)) {
                    0.5
                } else {
                    0.0
                };
                let (dx, dz) = (cx as f32 + half - mx, cz as f32 + half - mz);
                let share = (dx * dx + dz * dz).sqrt() / far.max(1.0e-6);
                if share > 1.0 {
                    continue;
                }
                // Full in the middle, nothing at the edge, smooth at both.
                let fades = 1.0 - share * share;
                let fades = fades * fades;
                let own = was.spot(cx, cz);
                let mut spot = own;
                match does {
                    Brush::Raise(by) => spot.set_high(own.high() + by * fades),
                    Brush::Smooth(by) => {
                        let round = [(-1, 0), (1, 0), (0, -1), (0, 1)];
                        let sum: f32 = round
                            .iter()
                            .map(|(dx, dz)| was.spot(cx + dx, cz + dz).high())
                            .sum();
                        let to = 0.25 * sum;
                        spot.set_high(own.high() + (to - own.high()) * (by * fades).min(1.0));
                    }
                    Brush::Level(high, by) => {
                        let by = (by * fades.max(0.05)).min(1.0);
                        spot.set_high(own.high() + (high - own.high()) * by);
                    }
                    Brush::Paint(earth) => spot.earth = earth,
                    Brush::Hole(hole) => spot.hole = hole,
                }
                if spot != own {
                    is_other = true;
                    let (x, z) = (cx as usize, cz as usize);
                    let piece = z / ACROSS * self.size[0] as usize + x / ACROSS;
                    let piece = Arc::make_mut(&mut self.pieces[piece]);
                    piece[z % ACROSS * ACROSS + x % ACROSS] = spot;
                }
            }
        }
        is_other
    }

    /// Has it all be hills, `high` from the lowest to the highest and about
    /// `wide` from one to the next, in units: always the same for a `seed`.
    pub fn roll(&mut self, high: f32, wide: f32, seed: u32) {
        let wide = wide.max(self.cell);
        let across = self.size[0] as usize;
        for (n, piece) in self.pieces.iter_mut().enumerate() {
            let piece = Arc::make_mut(piece);
            for (m, spot) in piece.iter_mut().enumerate() {
                let x = (n % across * ACROSS + m % ACROSS) as f32 * self.cell / wide;
                let z = (n / across * ACROSS + m / ACROSS) as f32 * self.cell / wide;
                let whole = rolling(x, z, seed)
                    + 0.35 * rolling(2.7 * x, 2.7 * z, seed ^ 0x51)
                    + 0.12 * rolling(6.1 * x, 6.1 * z, seed ^ 0xA7);
                spot.set_high(0.5 * high * whole);
            }
        }
    }

    /// The lowest and the highest it is.
    pub fn heights(&self) -> [f32; 2] {
        let all = self.pieces.iter().flat_map(|p| p.iter());
        let [low, high] = all.fold([i16::MAX, i16::MIN], |[low, high], spot| {
            [low.min(spot.high), high.max(spot.high)]
        });
        [low, high].map(|v| f32::from(v) * STEP)
    }

    /// Whether the piece `which` is as `other` has it, and so is what's right
    /// beside it: the same to look at and to stand on.
    pub fn is_same_piece(&self, other: &Self, which: usize) -> bool {
        if !self.is_as_big(other) || which >= self.pieces.len() {
            return false;
        }
        let across = self.size[0] as usize;
        let (x, z) = ((which % across) as i32, (which / across) as i32);
        // The rows of a piece on that side that this one leans on.
        let rows = |by: i32| match by {
            -1 => ACROSS - RIM..ACROSS,
            0 => 0..ACROSS,
            _ => 0..RIM,
        };
        for dz in -1..=1 {
            for dx in -1..=1 {
                let Some(n) = self.number(x + dx, z + dz) else {
                    continue;
                };
                let (a, b) = (&self.pieces[n], &other.pieces[n]);
                if Arc::ptr_eq(a, b) {
                    continue;
                }
                let is_same = rows(dz).all(|z| {
                    let row = rows(dx);
                    let row = z * ACROSS + row.start..z * ACROSS + row.end;
                    a[row.clone()] == b[row]
                });
                if !is_same {
                    return false;
                }
            }
        }
        true
    }

    /// Whether `other` is cut into the same pieces of the same earths.
    pub(crate) fn is_as_big(&self, other: &Self) -> bool {
        self.size == other.size && self.cell == other.cell && self.earths == other.earths
    }

    /// Whether the two are the very same, told at once.
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        let mut both = self.pieces.iter().zip(&other.pieces);
        self.is_as_big(other) && both.all(|(a, b)| Arc::ptr_eq(a, b))
    }

    /// How many pieces it has in all.
    pub fn count(&self) -> usize {
        self.pieces.len()
    }

    /// The piece `which` to stand on, `by` times its size, `surfaces` being what
    /// each of its earths is like to touch.
    pub(crate) fn solid(&self, which: usize, by: f32, surfaces: Vec<Surface>) -> Ground {
        let (x, z) = self.first_of(which);
        let corner = |cx: i32, cz: i32| Way::of(self.place(x + cx, z + cz)) * by;
        let cell = |cx: i32, cz: i32| {
            let earth = u16::from(self.spot(x + cx, z + cz).earth);
            let earth = earth.min(surfaces.len().saturating_sub(1) as u16);
            let is_first = self.is_cut_across(x + cx, z + cz);
            self.is_cell(x + cx, z + cz).then_some((is_first, earth))
        };
        Ground::of_cells(ACROSS as i32, &corner, &cell, surfaces.clone())
    }

    /// The first crossing of the piece `which`.
    fn first_of(&self, which: usize) -> (i32, i32) {
        let across = self.size[0] as usize;
        let at = |n: usize| (n * ACROSS) as i32;
        (at(which % across), at(which / across))
    }

    /// The piece `which` to be drawn: its triangles, smooth from one to the
    /// next, and the colour of each corner.
    pub fn drawn(&self, which: usize) -> (Triangles, Vec<[f32; 3]>) {
        let (x, z) = self.first_of(which);
        let across = ACROSS as i32;
        let mut made = Triangles::default();
        let mut colours = Vec::new();
        for cz in z..=z + across {
            for cx in x..=x + across {
                // How much it goes up to the right and ahead.
                let up = |dx: i32, dz: i32| self.spot(cx + dx, cz + dz).high();
                let out = [
                    (up(-1, 0) - up(1, 0)) / (2.0 * self.cell),
                    1.0,
                    (up(0, -1) - up(0, 1)) / (2.0 * self.cell),
                ];
                let long = dot(out, out).sqrt();
                let earth = usize::from(self.spot(cx, cz).earth);
                let colour = self.earths.get(earth).map_or([0.5; 3], |e| e.colour);
                made.corners
                    .push((self.place(cx, cz), out.map(|v| v / long)));
                colours.push(colour);
            }
        }
        let row = ACROSS as u32 + 1;
        for cz in 0..across {
            for cx in 0..across {
                if !self.is_cell(x + cx, z + cz) {
                    continue;
                }
                let a = cz as u32 * row + cx as u32;
                let [b, c, d] = [a + 1, a + row + 1, a + row];
                made.each.extend(if self.is_cut_across(x + cx, z + cz) {
                    [[a, d, c], [a, c, b]]
                } else {
                    [[a, d, b], [d, c, b]]
                });
            }
        }
        (made, colours)
    }
}

/// Why `ground` can't be used as it is, if it can't.
pub fn ground3_problem(ground: &Ground3) -> Option<String> {
    let [w, d] = ground.size;
    let sizes = 1..=MOST_PIECES;
    if !sizes.contains(&w) || !sizes.contains(&d) || ground.pieces.len() != (w * d) as usize {
        return Some(format!(
            "its ground is from 1 to {MOST_PIECES} pieces each way"
        ));
    }
    if !(CELLS[0]..=CELLS[1]).contains(&ground.cell) {
        let [low, high] = CELLS;
        return Some(format!("its ground's cells are from {low} to {high} units"));
    }
    if ground.earths.is_empty() || ground.earths.len() > MOST_EARTHS {
        return Some(format!(
            "its ground is made of 1 to {MOST_EARTHS} kinds of earth"
        ));
    }
    let fine = |earth: &Earth| earth.colour.iter().all(|v| (0.0..=1.0).contains(v));
    if !ground.earths.iter().all(fine) {
        return Some("its ground's colours are three numbers from 0 to 1".into());
    }
    None
}

#[cfg(test)]
#[path = "hills_tests.rs"]
mod tests;
