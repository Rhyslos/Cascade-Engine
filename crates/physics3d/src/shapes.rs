//! Solid shapes: what any of them must answer ([`Convex`]), those that are
//! here, and how heavy each is and how hard to turn.
//!
//! A new shape answers [`Convex`] and lands on every other at once: nothing
//! else needs to know of it. [`Shape::Other`] takes one from outside.

use crate::maths::{Bounds, HALF_TURN, M3, S3, Turn, V3, least, v3};
use std::sync::Arc;

/// The most corners a side of a shape has.
pub const MOST_CORNERS: usize = 32;
/// The least and the most a shape measures, in units.
pub const SIZES: [f32; 2] = [0.001, 100_000.0];

/// Why something can't be made as it's asked for, and how to mend it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfit(pub String);

impl Unfit {
    /// With these words.
    pub fn new(words: impl Into<String>) -> Self {
        Self(words.into())
    }
}

impl std::fmt::Display for Unfit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unfit {}

/// The side of a shape that faces some way: a flat one's corners, an edge's
/// two ends, or a point.
#[derive(Debug, Clone, Copy)]
pub struct Side {
    corners: [V3; MOST_CORNERS],
    count: usize,
    /// Which of the shape's sides it is: the same number for the same side.
    pub which: u32,
    /// The way a flat side faces; none for an edge or a point.
    pub out: V3,
    /// For an edge or a point of something round: how far behind it the middle
    /// of that roundness is, so what rolls on it rolls truly.
    pub bends: f32,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            corners: [V3::ZERO; MOST_CORNERS],
            count: 0,
            which: 0,
            out: V3::ZERO,
            bends: 0.0,
        }
    }
}

impl Side {
    /// Made anew from its corners in order, going round the way it faces as x
    /// goes to y round z.
    pub fn set(&mut self, which: u32, corners: &[V3], out: V3) {
        self.which = which;
        self.count = corners.len().min(MOST_CORNERS);
        self.corners[..self.count].copy_from_slice(&corners[..self.count]);
        self.out = out;
        self.bends = 0.0;
    }

    /// Its corners.
    pub fn corners(&self) -> &[V3] {
        &self.corners[..self.count]
    }

    /// Whether it's flat, not an edge or a point.
    pub fn is_flat(&self) -> bool {
        self.count > 2
    }

    /// The same as something turned and moved sees it.
    pub fn stood(&self, at: V3, turn: &M3) -> Side {
        let mut side = *self;
        for corner in &mut side.corners[..side.count] {
            *corner = at + turn.turn(*corner);
        }
        side.out = turn.turn(self.out);
        side
    }
}

/// What every solid shape answers, about itself, from its own middle. None
/// may bend inwards.
///
/// A shape is its core with [`Convex::round`] all round it: a ball's core is a
/// point, a pill's a line.
pub trait Convex: std::fmt::Debug + Send + Sync {
    /// The point of its core farthest along `way`: always the same one for
    /// the same way.
    fn farthest(&self, way: V3) -> V3;

    /// The same with its core drawn in `by`, a hair for its size: near enough
    /// is good enough.
    fn drawn_in(&self, way: V3, by: f32) -> V3 {
        let far = self.farthest(way);
        if by <= 0.0 {
            return far;
        }
        far * (1.0 - least(by / self.thin(), 0.05))
    }

    /// How far its surface is from its core.
    fn round(&self) -> f32 {
        0.0
    }

    /// Whether its core is all corners with nothing round between: what's
    /// nearest on it's then told to the last bit, wherever it's looked for from.
    fn has_corners(&self) -> bool {
        false
    }

    /// How big it is as it rolls: none for what doesn't. Rolling slows down by
    /// itself by this and its surface.
    fn rolls(&self) -> f32 {
        self.round()
    }

    /// The side of its core that faces `way` most: flat if that's within a
    /// hair of the way it faces, else the edge or point there.
    fn side(&self, way: V3, side: &mut Side);

    /// Its size, middle and how hard it is to turn, as if a unit of it weighed
    /// one.
    fn bulk(&self) -> Bulk;

    /// Its skin in triangles, each going round the way it faces as x goes to y
    /// round z: how water pushes on it.
    fn skin(&self, hear: &mut dyn FnMut([V3; 3]));

    /// Its flat sides: the way each faces, and how far along that it is.
    fn flats(&self, hear: &mut dyn FnMut(V3, f32)) {
        let _ = hear;
    }

    /// How much it measures where it's thinnest, from its middle out.
    fn thin(&self) -> f32 {
        let [x, y, z] = AXES.map(|way| {
            let across = (self.farthest(way) - self.farthest(-way)).dot(way);
            0.5 * across + self.round()
        });
        least(x, least(y, z))
    }

    /// The box round it where it stands.
    fn bounds(&self, at: V3, turn: &M3) -> Bounds {
        let mut high = V3::ZERO;
        let mut low = V3::ZERO;
        let round = self.round();
        for (n, way) in AXES.into_iter().enumerate() {
            let own = turn.back(way);
            let more = turn.turn(self.farthest(own)).three()[n] + round;
            let less = turn.turn(self.farthest(-own)).three()[n] - round;
            high += way * more;
            low += way * less;
        }
        Bounds::new(at + low, at + high)
    }
}

/// One unit along each axis.
const AXES: [V3; 3] = [v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)];

/// A shape, round its own middle.
#[derive(Debug, Clone)]
pub enum Shape {
    /// A ball.
    Ball {
        /// From its middle to its surface.
        round: f32,
    },
    /// A pill standing up: everything within `round` of a line.
    Pill {
        /// From its middle to either end of the line.
        half: f32,
        /// How thick, from the line out.
        round: f32,
    },
    /// A box.
    Box {
        /// From its middle to its sides.
        half: V3,
        /// How round its edges are, taken from its size.
        rounded: f32,
    },
    /// One from outside the crate.
    Other(Arc<dyn Convex>),
    /// Ground of triangles, that never falls.
    Ground(Arc<crate::ground::Ground>),
}

impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Ball { round: a }, Self::Ball { round: b }) => a == b,
            (Self::Pill { half: a, round: r }, Self::Pill { half: b, round: s }) => {
                (a, r) == (b, s)
            }
            (
                Self::Box {
                    half: a,
                    rounded: r,
                },
                Self::Box {
                    half: b,
                    rounded: s,
                },
            ) => (a, r) == (b, s),
            (Self::Other(a), Self::Other(b)) => Arc::ptr_eq(a, b),
            (Self::Ground(a), Self::Ground(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Shape {
    /// A ball `round` from its middle to its surface.
    pub fn ball(round: f32) -> Self {
        Self::Ball { round }
    }

    /// A box measuring `x`, `y` and `z`, its edges sharp.
    pub fn a_box(x: f32, y: f32, z: f32) -> Self {
        Self::Box {
            half: v3(x, y, z) * 0.5,
            rounded: 0.0,
        }
    }

    /// Why it can't be used as it is, if it can't.
    pub fn check(&self) -> Result<(), Unfit> {
        let fits = |v: f32| (SIZES[0] * 0.5..=SIZES[1] * 0.5).contains(&v);
        let sizes = format!("from {} to {} units", SIZES[0], SIZES[1]);
        match self {
            Self::Ball { round } if !fits(*round) => {
                Err(Unfit::new(format!("A ball is {sizes} across.")))
            }
            Self::Pill { half, round } if !fits(*round) || !(0.0..=SIZES[1]).contains(half) => {
                Err(Unfit::new(format!("A pill is {sizes} thick and long.")))
            }
            Self::Box { half, .. } if !half.three().into_iter().all(fits) => {
                Err(Unfit::new(format!("A box is {sizes} each way.")))
            }
            Self::Box { half, rounded }
                if !(0.0..=least(half.x, least(half.y, half.z))).contains(rounded) =>
            {
                Err(Unfit::new(
                    "A box's edges are at most as round as half its thinnest side.",
                ))
            }
            _ => Ok(()),
        }
    }

    /// What answers for it.
    pub fn solid(&self) -> &dyn Convex {
        match self {
            Self::Other(other) => other.as_ref(),
            Self::Ground(ground) => ground.as_ref(),
            own => own,
        }
    }
}

/// A box's core: its half sizes less its rounding.
fn core_of(half: V3, rounded: f32) -> V3 {
    half - v3(rounded, rounded, rounded)
}

/// `size` with the sign of `way`.
#[inline(always)]
fn towards(size: f32, way: f32) -> f32 {
    if way < 0.0 { -size } else { size }
}

impl Convex for Shape {
    fn has_corners(&self) -> bool {
        match self {
            Self::Other(other) => other.has_corners(),
            _ => true,
        }
    }

    #[inline]
    fn farthest(&self, way: V3) -> V3 {
        match self {
            Self::Ball { .. } => V3::ZERO,
            Self::Pill { half, .. } => v3(0.0, towards(*half, way.y), 0.0),
            Self::Box { half, rounded } => {
                let core = core_of(*half, *rounded);
                v3(
                    towards(core.x, way.x),
                    towards(core.y, way.y),
                    towards(core.z, way.z),
                )
            }
            Self::Other(other) => other.farthest(way),
            Self::Ground(ground) => ground.farthest(way),
        }
    }

    #[inline]
    fn drawn_in(&self, way: V3, by: f32) -> V3 {
        let far = self.farthest(way);
        match self {
            Self::Ball { .. } | Self::Pill { .. } => far,
            Self::Box { .. } => {
                far - v3(towards(by, way.x), towards(by, way.y), towards(by, way.z))
            }
            Self::Other(other) => other.drawn_in(way, by),
            Self::Ground(ground) => ground.drawn_in(way, by),
        }
    }

    #[inline]
    fn round(&self) -> f32 {
        match self {
            Self::Ball { round } | Self::Pill { round, .. } => *round,
            Self::Box { rounded, .. } => *rounded,
            Self::Other(other) => other.round(),
            Self::Ground(ground) => ground.round(),
        }
    }

    fn rolls(&self) -> f32 {
        match self {
            Self::Other(other) => other.rolls(),
            Self::Ground(ground) => ground.rolls(),
            own => own.round(),
        }
    }

    fn side(&self, way: V3, side: &mut Side) {
        match self {
            Self::Ball { .. } => side.set(0, &[V3::ZERO], V3::ZERO),
            Self::Pill { half, .. } => {
                let end = v3(0.0, *half, 0.0);
                if way.y.abs() < 0.1 * way.length() {
                    side.set(1, &[-end, end], V3::ZERO);
                } else {
                    side.set(0, &[self.farthest(way)], V3::ZERO);
                }
            }
            Self::Box { half, rounded } => {
                let core = core_of(*half, *rounded);
                let [x, y, z] = way.sizes().three();
                let axis = if x >= y && x >= z {
                    0
                } else if y >= z {
                    1
                } else {
                    2
                };
                box_side(core, axis, way.three()[axis] < 0.0, side);
            }
            Self::Other(other) => other.side(way, side),
            Self::Ground(ground) => ground.side(way, side),
        }
    }

    fn bulk(&self) -> Bulk {
        let pi = HALF_TURN as f32;
        match self {
            Self::Ball { round } => {
                let r = *round;
                let size = 4.0 / 3.0 * pi * r * r * r;
                let hard = 0.4 * size * r * r;
                Bulk::even(size, v3(hard, hard, hard))
            }
            Self::Pill { half, round } => {
                let (r, long) = (*round, 2.0 * half);
                let middle = pi * r * r * long;
                let ends = 4.0 / 3.0 * pi * r * r * r;
                let about = 0.5 * middle * r * r + 0.4 * ends * r * r;
                let across = middle * (long * long / 12.0 + 0.25 * r * r)
                    + ends * (0.4 * r * r + 0.25 * long * long + 0.375 * long * r);
                Bulk::even(middle + ends, v3(across, about, across))
            }
            // Its rounding takes next to nothing away.
            Self::Box { half, .. } => {
                let V3 { x, y, z } = *half;
                let size = 8.0 * x * y * z;
                let by = size / 3.0;
                let hard = v3(
                    by * (y * y + z * z),
                    by * (x * x + z * z),
                    by * (x * x + y * y),
                );
                Bulk::even(size, hard)
            }
            Self::Other(other) => other.bulk(),
            Self::Ground(ground) => ground.bulk(),
        }
    }

    fn skin(&self, hear: &mut dyn FnMut([V3; 3])) {
        match self {
            Self::Ball { round } => round_skin(0.0, *round, hear),
            Self::Pill { half, round } => round_skin(*half, *round, hear),
            Self::Box { half, .. } => {
                let mut side = Side::default();
                for axis in 0..3 {
                    for less in [false, true] {
                        box_side(*half, axis, less, &mut side);
                        let c = side.corners();
                        hear([c[0], c[1], c[2]]);
                        hear([c[0], c[2], c[3]]);
                    }
                }
            }
            Self::Other(other) => other.skin(hear),
            Self::Ground(ground) => ground.skin(hear),
        }
    }

    fn flats(&self, hear: &mut dyn FnMut(V3, f32)) {
        match self {
            Self::Box { half, .. } => {
                for (axis, far) in AXES.into_iter().zip(half.three()) {
                    hear(axis, far);
                    hear(-axis, far);
                }
            }
            Self::Other(other) => other.flats(hear),
            _ => {}
        }
    }
}

/// The side of a box along `axis`, the lesser one if `less`.
fn box_side(half: V3, axis: usize, less: bool, side: &mut Side) {
    let sizes = half.three();
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    let sign = if less { -1.0 } else { 1.0 };
    // Round the other way for the lesser side, so both go round their own.
    let round = [[1.0, sign], [-1.0, sign], [-1.0, -sign], [1.0, -sign]];
    let corners = round.map(|[u, v]| {
        let mut corner = [0.0; 3];
        corner[axis] = sizes[axis] * sign;
        corner[a] = sizes[a] * u;
        corner[b] = sizes[b] * v;
        V3::of(corner)
    });
    let mut out = [0.0; 3];
    out[axis] = sign;
    side.set((2 * axis) as u32 + u32::from(less), &corners, V3::of(out));
}

/// How many sides a round thing's skin has round it.
const ROUND: usize = 12;

/// The skin of a ball `round` big pulled apart by `half` either way, up and
/// down, taking up as much room as the round one.
fn round_skin(half: f32, round: f32, hear: &mut dyn FnMut([V3; 3])) {
    let rows = ROUND / 2;
    // Corners on the round one itself would take up a little less.
    let round = round * 1.034;
    let corner = |row: usize, n: usize| {
        let (s, c) = physics::maths::sine_and_cosine(HALF_TURN * (row as f64 / rows as f64 - 0.5));
        let turn = 2.0 * HALF_TURN * ((n % ROUND) as f64) / ROUND as f64;
        let (across, forward) = physics::maths::sine_and_cosine(turn);
        let wide = if row == 0 || row == rows {
            0.0
        } else {
            c as f32 * round
        };
        let up = s as f32 * round;
        v3(across as f32 * wide, up, forward as f32 * wide)
    };
    let mut both = |mut a: V3, mut b: V3, mut c: V3, up: f32| {
        for p in [&mut a, &mut b, &mut c] {
            p.y += up;
        }
        if (b - a).cross(c - a).length_squared() > 0.0 {
            hear([a, b, c]);
        }
    };
    for row in 0..rows {
        let up = if row < rows / 2 { -half } else { half };
        for n in 0..ROUND {
            let [a, b] = [corner(row, n), corner(row, n + 1)];
            let [d, c] = [corner(row + 1, n), corner(row + 1, n + 1)];
            both(a, b, c, up);
            both(a, c, d, up);
            if half > 0.0 && row + 1 == rows / 2 {
                let lift = v3(0.0, 2.0 * half, 0.0);
                both(d, c, c + lift, -half);
                both(d, c + lift, d + lift, -half);
            }
        }
    }
}

/// How much of something there is, where its middle is, and how hard it is to
/// turn about that.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bulk {
    /// How much room it takes, or how heavy it is.
    pub size: f32,
    /// Its middle.
    pub middle: V3,
    /// How hard it is to turn about its middle.
    pub hard: S3,
}

impl Bulk {
    /// Even all round its middle: `hard` to turn about each axis.
    pub fn even(size: f32, hard: V3) -> Self {
        Self {
            size,
            middle: V3::ZERO,
            hard: S3([hard.x, hard.y, hard.z, 0.0, 0.0, 0.0]),
        }
    }

    /// `by` times as heavy.
    pub fn times(&self, by: f32) -> Self {
        Self {
            size: self.size * by,
            middle: self.middle,
            hard: S3(self.hard.0.map(|v| v * by)),
        }
    }

    /// Standing at `at`, turned.
    pub fn stood(&self, at: V3, turn: &M3) -> Self {
        let whole = turn.then(&self.hard.whole()).flipped();
        let [a, b, c] = turn.then(&whole).ways;
        Self {
            size: self.size,
            middle: at + turn.turn(self.middle),
            hard: S3([a.x, b.y, c.z, b.x, c.x, c.y]),
        }
    }

    /// How hard it is to turn about a place `by` from its middle.
    pub fn hard_about(&self, by: V3) -> S3 {
        let V3 { x, y, z } = by;
        let m = self.size;
        self.hard.with(&S3([
            m * (y * y + z * z),
            m * (x * x + z * z),
            m * (x * x + y * y),
            -m * x * y,
            -m * x * z,
            -m * y * z,
        ]))
    }

    /// The two as one.
    pub fn with(&self, other: &Self) -> Self {
        let size = self.size + other.size;
        if size <= 0.0 {
            return *self;
        }
        let share = other.size / size;
        let middle = self.middle + (other.middle - self.middle) * share;
        Self {
            size,
            middle,
            hard: self
                .hard_about(middle - self.middle)
                .with(&other.hard_about(middle - other.middle)),
        }
    }

    /// Its own three ways, that it's as hard to turn about as each says and
    /// not pulled aside: how they're turned, and how hard.
    pub fn main_ways(&self) -> (Turn, V3) {
        let mut m = self.hard.whole().ways.map(|w| w.three().map(f64::from));
        let mut ways = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0f64]];
        // Always as many rounds, so it's the same everywhere.
        for _ in 0..8 {
            for (p, q) in [(0, 1), (0, 2), (1, 2)] {
                let off = m[p][q];
                if off.abs() < 1.0e-15 * (m[p][p].abs() + m[q][q].abs()) {
                    continue;
                }
                let theta = (m[q][q] - m[p][p]) / (2.0 * off);
                let sign = if theta < 0.0 { -1.0 } else { 1.0 };
                let t = sign / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in &mut m {
                    let (a, b) = (row[p], row[q]);
                    (row[p], row[q]) = (c * a - s * b, s * a + c * b);
                }
                let (a, b) = (m[p], m[q]);
                m[p] = [0, 1, 2].map(|n| c * a[n] - s * b[n]);
                m[q] = [0, 1, 2].map(|n| s * a[n] + c * b[n]);
                let (a, b) = (ways[p], ways[q]);
                ways[p] = [0, 1, 2].map(|n| c * a[n] - s * b[n]);
                ways[q] = [0, 1, 2].map(|n| s * a[n] + c * b[n]);
            }
        }
        let hard = v3(m[0][0] as f32, m[1][1] as f32, m[2][2] as f32);
        let [x, y, _] = ways.map(|w| V3::of(w.map(|v| v as f32)));
        // The third from the other two, never a mirror image.
        (Turn::to_ways([x, y, x.cross(y)]), hard.most(V3::ZERO))
    }
}

/// The room inside a skin, its middle and how hard it is to turn, its triangles
/// going round the way they face.
#[derive(Debug, Clone, Copy, Default)]
pub struct Inside {
    size: f64,
    middle: [f64; 3],
    /// The squares and products summed: xx, yy, zz, xy, xz, yz.
    spread: [f64; 6],
}

impl Inside {
    /// One triangle more.
    pub fn add(&mut self, [a, b, c]: [V3; 3]) {
        let [a, b, c] = [a, b, c].map(|p| p.three().map(f64::from));
        let cross = [
            b[1] * c[2] - b[2] * c[1],
            b[2] * c[0] - b[0] * c[2],
            b[0] * c[1] - b[1] * c[0],
        ];
        let size = (a[0] * cross[0] + a[1] * cross[1] + a[2] * cross[2]) / 6.0;
        self.size += size;
        for n in 0..3 {
            self.middle[n] += size * (a[n] + b[n] + c[n]) / 4.0;
        }
        let sum = |i: usize, j: usize| {
            let all = (a[i] + b[i] + c[i]) * (a[j] + b[j] + c[j]);
            size / 20.0 * (all + a[i] * a[j] + b[i] * b[j] + c[i] * c[j])
        };
        for (n, (i, j)) in [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)]
            .into_iter()
            .enumerate()
        {
            self.spread[n] += sum(i, j);
        }
    }

    /// All of it: nothing for a skin with no inside.
    pub fn bulk(&self) -> Bulk {
        if self.size <= 1.0e-18 {
            return Bulk::default();
        }
        let m = self.middle.map(|v| v / self.size);
        let [xx, yy, zz, xy, xz, yz] = self.spread;
        let own = |sum: f64, i: usize, j: usize| sum - self.size * m[i] * m[j];
        let (xx, yy, zz) = (own(xx, 0, 0), own(yy, 1, 1), own(zz, 2, 2));
        let hard = [
            yy + zz,
            xx + zz,
            xx + yy,
            -own(xy, 0, 1),
            -own(xz, 0, 2),
            -own(yz, 1, 2),
        ];
        Bulk {
            size: self.size as f32,
            middle: V3::of(m.map(|v| v as f32)),
            hard: S3(hard.map(|v| v as f32)),
        }
    }
}

/// How far `shape`'s farthest point is from its middle.
pub fn reach(shape: &dyn Convex) -> f32 {
    let bounds = shape.bounds(V3::ZERO, &Turn::NONE.table());
    bounds.high.most(-bounds.low).length()
}

#[cfg(test)]
#[path = "shapes_tests.rs"]
pub(crate) mod tests;
