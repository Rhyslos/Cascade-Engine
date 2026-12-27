//! Solids that need more than a ball, a pill or a box does: a barrel, an egg,
//! and one with flat sides all round. Each only answers [`Convex`], as one from
//! outside would.

use crate::lanes::Many;
use crate::maths::{Bounds, HALF_TURN, M3, V3, least, most, v3, within};
use crate::shapes::{Bulk, Convex, Inside, MOST_CORNERS, SIZES, Side, Unfit};

/// Whether a measure fits between the least and the most there are.
fn fits(v: f32) -> bool {
    (SIZES[0] * 0.5..=SIZES[1] * 0.5).contains(&v)
}

/// How many corners a barrel's end has, where a flat one is asked for.
const RING: usize = 16;

/// A barrel standing up: flat at both ends, round between.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Barrel {
    half: f32,
    wide: f32,
    /// How round the edges of its two ends are, all round the rest of it.
    edge: f32,
}

impl Barrel {
    /// `half` from its middle to either end, `round` from there to its side.
    pub fn new(half: f32, round: f32) -> Result<Self, Unfit> {
        if fits(half) && fits(round) {
            Ok(Self {
                half,
                wide: round,
                edge: 0.0,
            })
        } else {
            Err(Unfit::new(format!(
                "A barrel is from {} to {} units each way.",
                SIZES[0], SIZES[1]
            )))
        }
    }

    /// The same as big, the edges of its ends rounded by `edge`: as much as it
    /// has room for, at most.
    pub fn rounded(self, edge: f32) -> Self {
        let least_core = 0.5 * SIZES[0];
        let room = most(least(self.half, self.wide) + self.edge - least_core, 0.0);
        let edge = within(edge, 0.0, room);
        let by = edge - self.edge;
        Self {
            half: self.half - by,
            wide: self.wide - by,
            edge,
        }
    }

    /// The point of its rim `n` of `RING` round, at `high`.
    fn rim(&self, n: usize, high: f32, round: f32) -> V3 {
        let turn = 2.0 * HALF_TURN * (n % RING) as f64 / RING as f64;
        let (s, c) = physics::maths::sine_and_cosine(turn);
        v3(c as f32 * round, high, s as f32 * round)
    }

    /// Its end at `high`, going round the way it faces.
    fn end(&self, high: f32, round: f32) -> [V3; RING] {
        let mut ring = [V3::ZERO; RING];
        for (n, p) in ring.iter_mut().enumerate() {
            *p = self.rim(if high > 0.0 { RING - n } else { n }, high, round);
        }
        ring
    }

    /// The point farthest along `way` of one `half` high and `round` thick.
    fn far(way: V3, half: f32, round: f32) -> V3 {
        let across = v3(way.x, 0.0, way.z);
        let (out, long) = across.direction();
        let up = if way.y < 0.0 { -half } else { half };
        let rim = if long > 0.0 { out * round } else { V3::ZERO };
        rim + v3(0.0, up, 0.0)
    }
}

impl Convex for Barrel {
    fn round(&self) -> f32 {
        self.edge
    }

    fn farthest(&self, way: V3) -> V3 {
        Self::far(way, self.half, self.wide)
    }

    fn drawn_in(&self, way: V3, by: f32) -> V3 {
        Self::far(way, self.half - by, self.wide - by)
    }

    fn side(&self, way: V3, side: &mut Side) {
        let long = way.length();
        let up = if way.y < 0.0 { -1.0 } else { 1.0 };
        if way.y.abs() > 0.7 * long {
            let ring = self.end(up * self.half, self.wide);
            side.set(if up > 0.0 { 1 } else { 2 }, &ring, v3(0.0, up, 0.0));
        } else if way.y.abs() < 0.1 * long {
            let far = self.farthest(way);
            let foot = v3(far.x, -self.half, far.z);
            side.set(3, &[foot, v3(far.x, self.half, far.z)], V3::ZERO);
            side.bends = self.wide;
        } else {
            side.set(0, &[self.farthest(way)], V3::ZERO);
        }
    }

    fn bulk(&self) -> Bulk {
        let (r, h) = (self.wide + self.edge, self.half + self.edge);
        let r2 = r * r;
        let size = 2.0 * HALF_TURN as f32 * r2 * h;
        if self.edge <= 0.0 {
            let across = size * (0.25 * r2 + h * h / 3.0);
            return Bulk::even(size, v3(across, 0.5 * size * r2, across));
        }
        // Its rounded ends in thin slices, the two alike.
        const SLICES: u32 = 32;
        let thick = self.edge / SLICES as f32;
        let straight = 2.0 * HALF_TURN as f32 * r2 * self.half;
        let mut all = straight;
        let mut about = 0.5 * straight * r2;
        let mut across = straight * (0.25 * r2 + self.half * self.half / 3.0);
        for n in 0..SLICES {
            let up = (n as f32 + 0.5) * thick;
            let out = self.wide + most(self.edge * self.edge - up * up, 0.0).sqrt();
            let (out2, at) = (out * out, self.half + up);
            let slice = 2.0 * HALF_TURN as f32 * out2 * thick;
            all += slice;
            about += 0.5 * slice * out2;
            across += slice * (0.25 * out2 + at * at);
        }
        Bulk::even(all, v3(across, about, across))
    }

    fn flats(&self, hear: &mut dyn FnMut(V3, f32)) {
        hear(V3::UP, self.half + self.edge);
        hear(-V3::UP, self.half + self.edge);
    }

    fn skin(&self, hear: &mut dyn FnMut([V3; 3])) {
        // Out a little, so it takes up as much room as the round one.
        let round = (self.wide + self.edge) * 1.013;
        let half = self.half + self.edge;
        let (top, foot) = (self.end(half, round), self.end(-half, round));
        for ring in [&top, &foot] {
            for n in 1..RING - 1 {
                hear([ring[0], ring[n], ring[n + 1]]);
            }
        }
        for n in 0..RING {
            let at = |n: usize, up: f32| self.rim(n, up * half, round);
            let (a, b) = (at(n, -1.0), at(n + 1, -1.0));
            let (c, d) = (at(n + 1, 1.0), at(n, 1.0));
            hear([b, a, d]);
            hear([b, d, c]);
        }
    }

    fn thin(&self) -> f32 {
        least(self.half, self.wide) + self.edge
    }

    fn rolls(&self) -> f32 {
        self.wide + self.edge
    }
}

/// An egg with both ends alike: a ball pulled out along its axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Egg {
    half: V3,
}

impl Egg {
    /// `half` from its middle to its skin along each axis.
    pub fn new(half: V3) -> Result<Self, Unfit> {
        if half.three().into_iter().all(fits) {
            Ok(Self { half })
        } else {
            Err(Unfit::new(format!(
                "An egg is from {} to {} units each way.",
                SIZES[0], SIZES[1]
            )))
        }
    }

    fn far(way: V3, half: V3) -> V3 {
        let pulled = way.each_by(half);
        half.each_by(pulled.unit_or(V3::UP))
    }
}

impl Convex for Egg {
    fn farthest(&self, way: V3) -> V3 {
        Self::far(way, self.half)
    }

    fn drawn_in(&self, way: V3, by: f32) -> V3 {
        Self::far(way, self.half - v3(by, by, by))
    }

    fn side(&self, way: V3, side: &mut Side) {
        let far = self.farthest(way);
        side.set(0, &[far], V3::ZERO);
        // As round as it is there both ways at once.
        let V3 { x, y, z } = self.half;
        let squares = self.half.each_by(self.half);
        let share = v3(far.x / squares.x, far.y / squares.y, far.z / squares.z);
        side.bends = x * y * z * share.length_squared();
    }

    fn bulk(&self) -> Bulk {
        let V3 { x, y, z } = self.half;
        let size = 4.0 / 3.0 * HALF_TURN as f32 * x * y * z;
        let by = 0.2 * size;
        let hard = v3(
            by * (y * y + z * z),
            by * (x * x + z * z),
            by * (x * x + y * y),
        );
        Bulk::even(size, hard)
    }

    fn skin(&self, hear: &mut dyn FnMut([V3; 3])) {
        crate::shapes::Shape::ball(1.0)
            .skin(&mut |three| hear(three.map(|p| p.each_by(self.half))));
    }

    fn thin(&self) -> f32 {
        least(self.half.x, least(self.half.y, self.half.z))
    }

    fn rolls(&self) -> f32 {
        self.thin()
    }
}

/// A solid with flat sides all round that never bends inwards, from corners and
/// the sides between them.
#[derive(Debug, Clone, PartialEq)]
pub struct Sided {
    corners: Vec<V3>,
    /// Each side: the way it faces, and its corners in order.
    sides: Vec<(V3, Vec<u16>)>,
    /// Its corners, and the ways its sides face, to look through quickly.
    looked: [Many; 2],
    bulk: Bulk,
    thin: f32,
}

impl Sided {
    /// `sides` name their corners in order, going round the way they face as x
    /// goes to y round z.
    pub fn new(corners: Vec<V3>, sides: Vec<Vec<u16>>) -> Result<Self, Unfit> {
        Self::with_hair(corners, sides, 0.0)
    }

    /// The same, a corner `hair` out of a side being as good as in it.
    pub(crate) fn with_hair(
        corners: Vec<V3>,
        sides: Vec<Vec<u16>>,
        hair: f32,
    ) -> Result<Self, Unfit> {
        let is_known = |n: &u16| usize::from(*n) < corners.len();
        if corners.len() < 4 || sides.len() < 4 || !corners.iter().all(|c| c.is_finite()) {
            return Err(Unfit::new("A solid needs four corners and four sides."));
        }
        if !sides.iter().all(|s| s.len() >= 3 && s.iter().all(is_known)) {
            return Err(Unfit::new(
                "Each side of a solid needs three corners of it.",
            ));
        }
        if sides.iter().any(|s| s.len() > MOST_CORNERS) {
            return Err(Unfit::new(format!(
                "A side of a solid has up to {MOST_CORNERS} corners."
            )));
        }
        let at = |n: u16| corners[usize::from(n)];
        let mut inside = Inside::default();
        let mut made = Vec::with_capacity(sides.len());
        let mut thin = f32::INFINITY;
        for side in sides {
            // The way it faces from all its corners, as some may lie in a row.
            let mut out = V3::ZERO;
            for two in side.windows(2).skip(1) {
                out += (at(two[0]) - at(side[0])).cross(at(two[1]) - at(side[0]));
                inside.add([at(side[0]), at(two[0]), at(two[1])]);
            }
            let (out, long) = out.direction();
            if long <= 0.0 {
                return Err(Unfit::new("A side of a solid has no size."));
            }
            let level = at(side[0]).dot(out);
            let deep = corners.iter().fold(0.0, |d, c| most(d, level - c.dot(out)));
            let off = corners.iter().fold(0.0, |d, c| most(d, c.dot(out) - level));
            if off > 0.001 * deep + 1.0e-5 + hair {
                return Err(Unfit::new("A solid may not bend inwards."));
            }
            thin = least(thin, 0.5 * deep);
            made.push((out, side));
        }
        let bulk = inside.bulk();
        if bulk.size <= 0.0 || !fits(thin) {
            return Err(Unfit::new("A solid needs some thickness."));
        }
        let faces: Vec<V3> = made.iter().map(|(out, _)| *out).collect();
        Ok(Self {
            looked: [Many::of(&corners), Many::of(&faces)],
            corners,
            sides: made,
            bulk,
            thin,
        })
    }
}

impl Sided {
    /// The same, `by` times its size.
    pub fn sized(&self, by: f32) -> Result<Self, Unfit> {
        let corners = self.corners.iter().map(|c| *c * by).collect();
        let sides = self.sides.iter().map(|(_, side)| side.clone()).collect();
        Self::with_hair(corners, sides, 0.02 * self.thin * by)
    }

    /// Its corners.
    pub fn corners(&self) -> &[V3] {
        &self.corners
    }

    /// The two ends of each of its edges, each edge once.
    pub fn edges(&self) -> Vec<[V3; 2]> {
        let mut found = Vec::new();
        for (_, side) in &self.sides {
            let next = side.iter().cycle().skip(1);
            // Each edge goes one way round one side and the other round another.
            let once = side.iter().zip(next).filter(|(a, b)| a < b);
            found.extend(once.map(|(a, b)| [*a, *b].map(|n| self.corners[usize::from(n)])));
        }
        found
    }
}

/// The lesser of two counts.
fn least_of(a: usize, b: usize) -> usize {
    if a < b { a } else { b }
}

impl Convex for Sided {
    fn has_corners(&self) -> bool {
        true
    }

    fn farthest(&self, way: V3) -> V3 {
        let which = self.looked[0].farthest(way);
        self.corners[least_of(which, self.corners.len() - 1)]
    }

    fn bounds(&self, at: V3, turn: &M3) -> Bounds {
        // How far each axis of the world goes along its own ways.
        let [r, u, f] = turn.ways;
        let own = [v3(r.x, u.x, f.x), v3(r.y, u.y, f.y), v3(r.z, u.z, f.z)];
        let [x, y, z] = own.map(|way| self.looked[0].spread(way));
        Bounds::new(at + v3(x.0, y.0, z.0), at + v3(x.1, y.1, z.1))
    }

    fn drawn_in(&self, way: V3, by: f32) -> V3 {
        let far = self.farthest(way);
        // Towards its own middle: its corners may be anywhere round it.
        far + (self.bulk.middle - far) * least(by / self.thin, 0.05)
    }

    fn side(&self, way: V3, side: &mut Side) {
        let which = least_of(self.looked[1].farthest(way), self.sides.len() - 1);
        let (out, of) = &self.sides[which];
        let mut corners = [V3::ZERO; MOST_CORNERS];
        for (at, n) in corners.iter_mut().zip(of) {
            *at = self.corners[usize::from(*n)];
        }
        side.set(which as u32, &corners[..of.len()], *out);
    }

    fn bulk(&self) -> Bulk {
        self.bulk
    }

    fn skin(&self, hear: &mut dyn FnMut([V3; 3])) {
        let at = |n: u16| self.corners[usize::from(n)];
        for (_, side) in &self.sides {
            for two in side.windows(2).skip(1) {
                hear([at(side[0]), at(two[0]), at(two[1])]);
            }
        }
    }

    fn flats(&self, hear: &mut dyn FnMut(V3, f32)) {
        for (out, side) in &self.sides {
            hear(*out, out.dot(self.corners[usize::from(side[0])]));
        }
    }

    fn thin(&self) -> f32 {
        self.thin
    }
}
