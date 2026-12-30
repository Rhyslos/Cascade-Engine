//! What goes through water pushes it aside: up in front of it and down behind,
//! and that goes on over the surface as ripples, which lift what else floats
//! there. Laid out in squares, kept only where the water's stirred.

use crate::forces::Who;
use crate::maths::{Bounds, M3, Place, V3, least, most, v3, within};
use std::cell::Cell;
use std::collections::BTreeMap;

/// How wide a cell is, in units.
const CELL: f32 = 0.25;
/// How many a square has each way.
const ACROSS: i32 = 32;
const ALL: usize = (ACROSS * ACROSS) as usize;
/// The most squares one water has.
const MOST: usize = 64;
/// How fast ripples go over deep water, in units a second.
const GOES: f32 = 3.5;
/// How much of their speed they lose a second.
const CALMS: f32 = 0.45;
/// How much of how high they are they lose a second, all of it running off.
const LEVELS: f32 = 0.2;
/// How much of what's pushed aside is seen as a rise at once.
const RISES: f32 = 0.5;
/// The highest one gets, in units.
pub const HIGHEST: f32 = 1.5;
/// Lower and slower than this, water's calm.
const CALM: f32 = 0.005;
/// Higher than this, they wake what sleeps on them.
const WAKES: f32 = 0.02;
/// The most cells each way that one thing's looked at in.
const WIDEST: i32 = 160;

/// Which square: how many across and forward.
type Which = (i32, i32);

/// A square of the surface.
#[derive(Debug, Clone)]
struct Square {
    /// How far each cell is over how high the water is without them, how fast
    /// that rises, and how much of a column of water is pushed aside there.
    high: [f32; ALL],
    rises: [f32; ALL],
    aside: [f32; ALL],
}

impl Square {
    const CALM: Self = Self {
        high: [0.0; ALL],
        rises: [0.0; ALL],
        aside: [0.0; ALL],
    };

    /// The most any of it moves.
    fn stirs(&self) -> f32 {
        let far = |all: &[f32; ALL]| all.iter().fold(0.0, |m: f32, v| most(m, v.abs()));
        most(far(&self.high), 0.2 * far(&self.rises))
    }
}

/// The ripples on one surface.
#[derive(Debug, Clone)]
pub struct Ripples {
    /// Its middle, the ways across and forward along it, and how far its sides
    /// are that way.
    middle: Place,
    ways: [V3; 2],
    half: [f32; 2],
    squares: BTreeMap<Which, Box<Square>>,
    /// How far a current has carried them along, across and forward, in cells.
    drifts: [f32; 2],
    /// How fast they go here, by how deep it is.
    goes: f32,
    /// Any of it's more than calm.
    is_stirred: bool,
    /// Nothing's been looked at in it yet: what's there lay there before.
    is_new: bool,
}

/// The first cell in it and the first past it, across and forward.
#[derive(Debug, Clone, Copy)]
struct Sides([[i32; 2]; 2]);

impl Sides {
    fn within(self, x: i32, z: i32) -> [i32; 2] {
        let side = |v: i32, [low, end]: [i32; 2]| v.clamp(low, end - 1);
        [side(x, self.0[0]), side(z, self.0[1])]
    }
}

/// Cells read one after another: those beside each other are mostly of one
/// square.
struct Reader<'a> {
    squares: &'a BTreeMap<Which, Box<Square>>,
    sides: Sides,
    last: Cell<Option<(Which, Option<&'a Square>)>>,
}

impl<'a> Reader<'a> {
    fn read(&self, of: impl Fn(&'a Square) -> &'a [f32; ALL], x: i32, z: i32) -> f32 {
        let [x, z] = self.sides.within(x, z);
        let (which, cell) = Ripples::square_of(x, z);
        let square = match self.last.get() {
            Some((last, square)) if last == which => square,
            _ => {
                let square = self.squares.get(&which).map(Box::as_ref);
                self.last.set(Some((which, square)));
                square
            }
        };
        square.map_or(0.0, |s| of(s)[cell])
    }

    /// Between four cells' middles: how high, or how fast it rises.
    fn smooth(&self, of: impl Fn(&'a Square) -> &'a [f32; ALL] + Copy, at: [f32; 2]) -> f32 {
        let at = at.map(|v| v - 0.5);
        let low = at.map(f32::floor);
        let [x, z] = low.map(|v| v as i32);
        let [a, b] = [at[0] - low[0], at[1] - low[1]];
        let read = |dx: i32, dz: i32| self.read(of, x + dx, z + dz);
        let near = read(0, 0) * (1.0 - a) + read(1, 0) * a;
        let far = read(0, 1) * (1.0 - a) + read(1, 1) * a;
        near * (1.0 - b) + far * b
    }
}

/// The cube root of `v`, over 0 and near enough 1.
fn cube_root(v: f32) -> f32 {
    (0..8).fold(1.0, |root, _| {
        (2.0 * root + v / (root * root)) * (1.0 / 3.0)
    })
}

/// Which cell of a square `x` across and `z` forward is.
fn cell_of(x: i32, z: i32) -> usize {
    (z * ACROSS + x) as usize
}

impl Ripples {
    /// Calm water in a box `half` as big turned by `table`, its middle there.
    pub fn new(middle: Place, table: &M3, half: V3) -> Self {
        let level = |way: V3, or: V3| v3(way.x, 0.0, way.z).unit_or(or);
        let across = level(table.ways[0], v3(1.0, 0.0, 0.0));
        Self {
            middle,
            ways: [across, across.cross(V3::UP)],
            half: [half.x, half.z],
            squares: BTreeMap::new(),
            drifts: [0.0; 2],
            goes: least(GOES, (20.0 * 2.0 * half.y).sqrt()),
            is_stirred: false,
            is_new: true,
        }
    }

    /// Whether nothing's been looked at in it yet.
    pub(crate) fn is_new(&self) -> bool {
        self.is_new
    }

    /// Whether there are none.
    pub fn is_calm(&self) -> bool {
        !self.is_stirred
    }

    /// Goes on from another's, if they're on the same water.
    pub fn go_on_from(&mut self, was: Self) {
        let same = |a: f32, b: f32| (a - b).abs() < 1.0e-3;
        let is_same = was.middle.seen_from(self.middle).length() < 1.0e-3
            && (0..2).all(|n| same(was.half[n], self.half[n]))
            && same(was.ways[0].dot(self.ways[0]), 1.0);
        if is_same {
            (self.squares, self.is_new) = (was.squares, was.is_new);
            (self.is_stirred, self.drifts) = (was.is_stirred, was.drifts);
        }
    }

    /// Where the place `at` is on it, in cells from its middle.
    fn cells(&self, at: Place) -> [f32; 2] {
        let from = at.seen_from(self.middle);
        [0, 1].map(|n| from.dot(self.ways[n]) / CELL - self.drifts[n])
    }

    /// The first cell in it, across or forward, and the first one past it.
    fn ends(&self, n: usize) -> [i32; 2] {
        let half = most(self.half[n] / CELL, 1.0);
        let low = (-half - self.drifts[n]).floor() as i32;
        [low, ((half - self.drifts[n]).ceil() as i32).max(low + 1)]
    }

    /// The cell `x` across and `z` forward of all of it, brought in from past
    /// its sides, which ripples come back from.
    fn within(&self, x: i32, z: i32) -> [i32; 2] {
        self.sides().within(x, z)
    }

    /// Its sides now: for whoever asks of many cells.
    fn sides(&self) -> Sides {
        Sides([self.ends(0), self.ends(1)])
    }

    fn square_of(x: i32, z: i32) -> (Which, usize) {
        let which = (x.div_euclid(ACROSS), z.div_euclid(ACROSS));
        (which, cell_of(x.rem_euclid(ACROSS), z.rem_euclid(ACROSS)))
    }

    fn read(&self, of: impl Fn(&Square) -> &[f32; ALL], x: i32, z: i32) -> f32 {
        let [x, z] = self.within(x, z);
        let (which, cell) = Self::square_of(x, z);
        self.squares.get(&which).map_or(0.0, |s| of(s)[cell])
    }

    /// For reading many cells near each other.
    fn reader(&self) -> Reader<'_> {
        Reader {
            squares: &self.squares,
            sides: self.sides(),
            last: Cell::new(None),
        }
    }

    /// How high they are at the place `at`, how that slopes, across and
    /// forward in the world, and how fast it rises, as something `across` big
    /// feels it.
    pub fn at(&self, at: Place, across: f32) -> (f32, V3, f32) {
        if !self.is_stirred {
            return (0.0, V3::ZERO, 0.0);
        }
        let at = self.cells(at);
        // Wide things feel what's round them, not one cell.
        let by = within(0.6 * across / CELL, 0.5, 24.0);
        let near = self.reader();
        let high = |dx: f32, dz: f32| near.smooth(|s| &s.high, [at[0] + dx, at[1] + dz]);
        let [right, left] = [high(by, 0.0), high(-by, 0.0)];
        let [ahead, back] = [high(0.0, by), high(0.0, -by)];
        let slope = |a: f32, b: f32| (a - b) / (2.0 * by * CELL);
        let slope = self.ways[0] * slope(right, left) + self.ways[1] * slope(ahead, back);
        let middle = 0.2 * (high(0.0, 0.0) + right + left + ahead + back);
        (middle, slope, near.smooth(|s| &s.rises, at))
    }

    /// Lifts the water `round` a place by so much, less towards its edge.
    pub fn lift(&mut self, at: Place, round: f32, by: f32) {
        self.is_stirred = true;
        let at = self.cells(at);
        let round = most(round / CELL, 0.7);
        let far = least(round.ceil(), WIDEST as f32) as i32;
        let [x, z] = at.map(|v| v.floor() as i32);
        for dz in -far..=far {
            for dx in -far..=far {
                let off = [x + dx, z + dz].map(|v| v as f32 + 0.5);
                let off = v3(off[0] - at[0], 0.0, off[1] - at[1]).length() / round;
                let share = 1.0 - off * off;
                if share > 0.0 && self.within(x + dx, z + dz) == [x + dx, z + dz] {
                    let (which, cell) = Self::square_of(x + dx, z + dz);
                    if let Some(square) = self.kept(which) {
                        square.high[cell] += by * share * share;
                    }
                }
            }
        }
    }

    /// The square `which`, made if there's still room for one more.
    fn kept(&mut self, which: Which) -> Option<&mut Square> {
        if !self.squares.contains_key(&which) && self.squares.len() >= MOST {
            return None;
        }
        let calm = || Box::new(Square::CALM);
        Some(self.squares.entry(which).or_insert_with(calm).as_mut())
    }

    /// What of `who` is in the water: for each cell it's over, how much of a
    /// column of it that is. `high` is how high the water is by its middle.
    fn aside(&self, who: &Who<'_>, high: f64, hear: &mut dyn FnMut(i32, i32, f32)) {
        for (part, from, table) in who.parts().chain(who.hollows()) {
            let solid = part.shape.solid();
            let own = solid.bounds(V3::ZERO, &M3::NONE);
            let half = (own.high - own.low) * 0.5;
            let round = half.x * half.y * half.z * (4.0 / 3.0) * std::f32::consts::PI;
            let room = solid.bulk().size;
            if !(room > 0.0 && round > 0.0) {
                continue;
            }
            // An egg as big as it, that a straight line's easily put through.
            let half = half * cube_root(room / round);
            let middle = who.at.moved(from + table.turn((own.high + own.low) * 0.5));
            let [cx, cz] = self.cells(middle);
            // Its ways as the surface's lie, each as short as it's long there.
            let ways = [0, 1, 2].map(|n| {
                let way = table.ways[n] * (1.0 / [half.x, half.y, half.z][n]);
                [way.dot(self.ways[0]), way.y, way.dot(self.ways[1])]
            });
            let square = |a: usize, b: usize| ways.iter().map(|w| w[a] * w[b]).sum::<f32>();
            let (yy, xy, yz) = (square(1, 1), square(0, 1), square(1, 2));
            let (xx, zz, xz) = (square(0, 0), square(2, 2), square(0, 2));
            // How far it is each way.
            let far = |n: usize| {
                let way = |m: usize| table.ways[m].dot(self.ways[n]) * [half.x, half.y, half.z][m];
                (way(0) * way(0) + way(1) * way(1) + way(2) * way(2)).sqrt() / CELL
            };
            let top = (high - middle.y) as f32;
            // Deep down it hardly shows.
            let up = |n: usize| table.ways[n].y * [half.x, half.y, half.z][n];
            let tall = (up(0) * up(0) + up(1) * up(1) + up(2) * up(2)).sqrt();
            let under = most(top - tall, 0.0) / (tall + CELL);
            let shows = 1.0 / (1.0 + under * under);
            let reach = [far(0), far(1)];
            // Past something thin, water goes round it more than up.
            let thin = least(reach[0], reach[1]) * CELL;
            let half_wide = WIDEST / 2;
            let ends = |at: f32, reach: f32| {
                let on = at.floor() as i32;
                let low = ((at - reach).floor() as i32).max(on - half_wide);
                (low, ((at + reach).ceil() as i32).min(on + half_wide))
            };
            let ((x0, x1), (z0, z1)) = (ends(cx, reach[0]), ends(cz, reach[1]));
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let [dx, dz] = [(x as f32 + 0.5 - cx) * CELL, (z as f32 + 0.5 - cz) * CELL];
                    let b = xy * dx + yz * dz;
                    let c = xx * dx * dx + 2.0 * xz * dx * dz + zz * dz * dz - 1.0;
                    let inside = b * b - yy * c;
                    if inside <= 0.0 {
                        continue;
                    }
                    let root = inside.sqrt();
                    let (low, up) = ((-b - root) / yy, least((-b + root) / yy, top));
                    if up > low {
                        hear(x, z, least(up - low, thin) * shows);
                    }
                }
            }
        }
    }

    /// Goes on by `seconds`, carried along by a `current`, with `bodies` in it or
    /// by it, each with how high the water is by its middle: whether each is in
    /// it at all.
    pub(crate) fn step(
        &mut self,
        seconds: f32,
        current: V3,
        bodies: &[(Who<'_>, f64)],
    ) -> Vec<bool> {
        if self.squares.is_empty() {
            self.drifts = [0.0; 2];
        } else {
            for (drifts, way) in self.drifts.iter_mut().zip(self.ways) {
                *drifts += current.dot(way) * seconds / CELL;
            }
        }
        // What's pushed aside now, and by that the water round it.
        let mut now: BTreeMap<Which, Box<[f32; ALL]>> = BTreeMap::new();
        let mut wet = vec![false; bodies.len()];
        let sides = self.sides();
        for ((who, high), wet) in bodies.iter().zip(&mut wet) {
            self.aside(who, *high, &mut |x, z, deep| {
                if sides.within(x, z) == [x, z] {
                    *wet = true;
                    let (which, cell) = Self::square_of(x, z);
                    now.entry(which).or_insert_with(|| Box::new([0.0; ALL]))[cell] += deep;
                }
            });
        }
        for which in now.keys() {
            self.kept(*which);
        }
        let rises = if std::mem::take(&mut self.is_new) {
            0.0
        } else {
            RISES
        };
        for (which, square) in &mut self.squares {
            let now = now.get(which);
            for cell in 0..ALL {
                let deep = now.map_or(0.0, |now| now[cell]);
                let more = deep - square.aside[cell];
                if more != 0.0 {
                    square.high[cell] += rises * more;
                    square.aside[cell] = deep;
                }
            }
        }
        self.spread(seconds);
        self.is_stirred = self.squares.values().any(|s| s.stirs() > CALM);
        // Only where it's stirred, and room for it to go on.
        self.squares
            .retain(|_, square| square.stirs() > CALM || square.aside.iter().any(|v| *v > 0.0));
        let edges: Vec<Which> = self
            .squares
            .iter()
            .flat_map(|(w, s)| goes_on(*w, s))
            .collect();
        for (x, z) in edges {
            let is_in = |v: i32, [low, end]: [i32; 2]| v * ACROSS < end && (v + 1) * ACROSS > low;
            if is_in(x, self.ends(0)) && is_in(z, self.ends(1)) {
                self.kept((x, z));
            }
        }
        wet
    }

    /// Past its sides, the cells of squares that lie half in it are as high as
    /// the last ones in it: there's nowhere for the water to run to.
    fn stop_at_sides(&mut self) {
        let ends = [self.ends(0), self.ends(1)];
        let is_past = |v: i32, [low, end]: [i32; 2]| v * ACROSS < low || (v + 1) * ACROSS > end;
        let past: Vec<Which> = (self.squares.keys())
            .filter(|(x, z)| is_past(*x, ends[0]) || is_past(*z, ends[1]))
            .copied()
            .collect();
        let sides = self.sides();
        for which in past {
            let mut changed = Vec::new();
            for z in 0..ACROSS {
                for x in 0..ACROSS {
                    let at = [which.0 * ACROSS + x, which.1 * ACROSS + z];
                    if sides.within(at[0], at[1]) != at {
                        changed.push((cell_of(x, z), self.read(|s| &s.high, at[0], at[1])));
                    }
                }
            }
            if let Some(square) = self.squares.get_mut(&which) {
                for (cell, high) in changed {
                    (square.high[cell], square.rises[cell]) = (high, 0.0);
                }
            }
        }
    }

    /// Each cell drawn towards those round it.
    fn spread(&mut self, seconds: f32) {
        if self.squares.is_empty() {
            return;
        }
        self.stop_at_sides();
        let share = self.goes * seconds / CELL;
        let (share, keeps) = (share * share, 1.0 / (1.0 + CALMS * seconds));
        let levels = 1.0 / (1.0 + LEVELS * seconds);
        let mut pulls: Vec<Box<[f32; ALL]>> = Vec::with_capacity(self.squares.len());
        for ((sx, sz), square) in &self.squares {
            let mut pull = Box::new([0.0; ALL]);
            let wide = ACROSS as usize;
            let high = &square.high;
            // All but its rim, a row at a time.
            for z in 1..wide - 1 {
                let row = |z: usize| &high[z * wide..(z + 1) * wide];
                let (below, own, above) = (row(z - 1), row(z), row(z + 1));
                let out = &mut pull[z * wide..(z + 1) * wide];
                for x in 1..wide - 1 {
                    let round = own[x - 1] + own[x + 1] + below[x] + above[x];
                    out[x] = round - 4.0 * own[x];
                }
            }
            // The rim, with the squares beside it: none is calm water, but past a
            // side there's only what it has itself.
            let ends = [self.ends(0), self.ends(1)];
            let is_past =
                |v: i32, [low, end]: [i32; 2]| v * ACROSS >= end || (v + 1) * ACROSS <= low;
            let beside = |dx: i32, dz: i32| {
                let (x, z) = (sx + dx, sz + dz);
                let past = is_past(x, ends[0]) || is_past(z, ends[1]);
                (self.squares.get(&(x, z)), past)
            };
            let sides = [beside(-1, 0), beside(1, 0), beside(0, -1), beside(0, 1)];
            let mut rim = |x: usize, z: usize| {
                let own = high[z * wide + x];
                let read = |side: usize, is_in: bool, near: usize, far: usize| match sides[side] {
                    _ if is_in => high[near],
                    (Some(square), _) => square.high[far],
                    (None, true) => own,
                    (None, false) => 0.0,
                };
                let (cell, end) = (z * wide + x, wide - 1);
                let round = read(0, x > 0, cell.wrapping_sub(1), z * wide + end)
                    + read(1, x < end, cell + 1, z * wide)
                    + read(2, z > 0, cell.wrapping_sub(wide), end * wide + x)
                    + read(3, z < end, cell + wide, x);
                pull[cell] = round - 4.0 * own;
            };
            for n in 0..wide {
                rim(n, 0);
                rim(n, wide - 1);
            }
            for n in 1..wide - 1 {
                rim(0, n);
                rim(wide - 1, n);
            }
            pulls.push(pull);
        }
        let by = share / seconds;
        for (square, pull) in self.squares.values_mut().zip(pulls) {
            for cell in 0..ALL {
                let rises = (square.rises[cell] + pull[cell] * by) * keeps;
                square.rises[cell] = rises;
                square.high[cell] = within(
                    (square.high[cell] + rises * seconds) * levels,
                    -HIGHEST,
                    HIGHEST,
                );
            }
        }
    }

    /// The boxes of where they're high enough to wake what sleeps there, the
    /// water being `level` high.
    pub(crate) fn wakes(&self, level: f64) -> impl Iterator<Item = Bounds> + '_ {
        let side = ACROSS as f32 * CELL;
        let stirred = self.squares.iter().filter(|(_, s)| s.stirs() > WAKES);
        stirred.map(move |((x, z), _)| {
            let middle = self.ways[0] * ((*x as f32 + 0.5) * side + self.drifts[0] * CELL)
                + self.ways[1] * ((*z as f32 + 0.5) * side + self.drifts[1] * CELL);
            let mut at = self.middle.moved(middle);
            at.y = level;
            // As wide as it is from corner to corner, however it's turned.
            let far = v3(0.71 * side, HIGHEST, 0.71 * side);
            Bounds::new(at.near() - far, at.near() + far)
        })
    }
}

/// The squares beside `which` that its ripples are about to go into.
fn goes_on((x, z): Which, square: &Square) -> Vec<Which> {
    let last = ACROSS - 1;
    let mut beside = Vec::new();
    for (by, along) in [
        ((-1, 0), &(|n| cell_of(0, n)) as &dyn Fn(i32) -> usize),
        ((1, 0), &|n| cell_of(last, n)),
        ((0, -1), &|n| cell_of(n, 0)),
        ((0, 1), &|n| cell_of(n, last)),
    ] {
        if (0..ACROSS).any(|n| square.high[along(n)].abs() > CALM) {
            beside.push((x + by.0, z + by.1));
        }
    }
    beside
}

#[cfg(test)]
#[path = "ripples_tests.rs"]
mod tests;
