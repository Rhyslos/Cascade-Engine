//! Ground made of triangles: what stands still and bends any way it likes, as
//! hills, caves and models do. Solid from outside only.
//!
//! Each triangle knows which way the next one faces over each of its sides, so
//! nothing trips where they meet: a push sideways out of a side that isn't
//! really there is turned to the triangle's own way, or left to the next.

use crate::body::Surface;
use crate::general::{self, Going};
use crate::maths::{Bounds, M3, V3, least, most, within};
use crate::shapes::{Bulk, Convex, SIZES, Shape, Side, Unfit};
use crate::touching::{Cut, MARGIN, MOST_POINTS, SLOP, Touch, apart_along, four_of, lie_within};
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

/// As near outside a triangle as this is on it: nothing falls between two that
/// meet there.
const HAIR: f32 = 1.0e-4;
/// Corners nearer each other than this are one, in units.
const SAME: f32 = 2.0e-4;
/// The most triangles a piece of ground has.
pub const MOST_TRIANGLES: usize = 4_000_000;
/// The most ways one thing touches one piece of ground at once.
pub(crate) const MOST_TOUCHES: usize = 8;
/// Where something on ground is pushed one way: the touch, which of the ground's
/// surfaces it's on, and how far it has to go, if it isn't there yet.
pub(crate) type OnGround = (Touch, u16, V3);

/// How many triangles a room has at most.
const FEW: usize = 4;
/// Two ways as near as this are one, and wider if there are too many.
const ONE_WAY: [f32; 4] = [0.999_5, 0.995, 0.97, 0.85];

/// One triangle.
#[derive(Debug, Clone, Copy)]
struct Three {
    /// Its middle.
    middle: V3,
    /// Its corners from there, going round the way it faces as x goes to y
    /// round z.
    at: [V3; 3],
    out: V3,
    /// The way the next one faces over the side from each corner to the next.
    next: [Option<V3>; 3],
    /// All of those face as it does.
    is_level: bool,
    /// Which of the ground's surfaces it has.
    surface: u16,
}

/// A box round some of the triangles.
#[derive(Debug, Clone, Copy)]
struct Room {
    bounds: Bounds,
    /// The triangles in it, or if it's parted, the first of its two rooms.
    first: u32,
    /// How many, 0 if it's parted.
    count: u32,
}

/// Ground of triangles, ready to be stood on.
#[derive(Debug, Clone)]
pub struct Ground {
    threes: Vec<Three>,
    rooms: Vec<Room>,
    bounds: Bounds,
    surfaces: Vec<Surface>,
}

/// One triangle as a solid with no thickness, round its middle.
#[derive(Debug, Clone, Copy)]
struct Flat<'a>(&'a Three);

impl Convex for Flat<'_> {
    fn has_corners(&self) -> bool {
        true
    }

    fn farthest(&self, way: V3) -> V3 {
        let [a, b, c] = self.0.at;
        let (p, q, r) = (a.dot(way), b.dot(way), c.dot(way));
        if p >= q && p >= r {
            a
        } else if q >= r {
            b
        } else {
            c
        }
    }

    fn side(&self, way: V3, side: &mut Side) {
        let Three { at, out, .. } = self.0;
        // Nearly the way it faces, or an edge of it if that's level with the
        // way, or a corner.
        if way.dot(*out) > 0.98 * way.length() {
            side.set(0, at, *out);
            return;
        }
        let far = self.farthest(way).dot(way);
        let near = |p: &V3| far - p.dot(way) < 0.05 * most((*p - at[0]).length(), SLOP);
        let which: Vec<usize> = (0..3).filter(|n| near(&at[*n])).collect();
        match which[..] {
            [i, j] => side.set((1 + i + j) as u32, &[at[i], at[j]], V3::ZERO),
            _ => side.set(8, &[self.farthest(way)], V3::ZERO),
        }
    }

    fn bulk(&self) -> Bulk {
        Bulk::default()
    }

    fn skin(&self, hear: &mut dyn FnMut([V3; 3])) {
        hear(self.0.at);
    }
}

/// What's to be done with a push.
#[derive(PartialEq)]
enum Goes {
    Keep,
    /// The triangle's own way.
    Turn,
    /// Its own way too, as the next one goes on flat.
    Level,
    /// The next one's.
    Leave,
}

impl Three {
    /// Works out whether all of those next to it face as it does.
    fn tell_level(&mut self) {
        let is_flat = |n: &Option<V3>| n.is_some_and(|n| n.dot(self.out) > 0.999_9);
        self.is_level = self.next.iter().all(is_flat);
    }

    fn new([a, b, c]: [V3; 3], surface: u16) -> Option<Self> {
        let (out, twice) = (b - a).cross(c - a).direction();
        let longest = most(
            (b - a).length_squared(),
            most((c - b).length_squared(), (a - c).length_squared()),
        );
        // A sliver has no side to stand on: what's next to it closes over it.
        if twice <= 1.0e-4 * longest || twice <= SAME * SAME {
            return None;
        }
        let middle = (a + b + c) * (1.0 / 3.0);
        Some(Self {
            middle,
            at: [a - middle, b - middle, c - middle],
            out,
            next: [None; 3],
            is_level: false,
            surface,
        })
    }

    fn corners(&self) -> [V3; 3] {
        self.at.map(|p| self.middle + p)
    }

    /// Whether a push out along `way` is one of its own.
    fn judge(&self, way: V3) -> Goes {
        let far = Flat(self).farthest(way).dot(way);
        let leads = self.at.map(|p| far - p.dot(way) < 0.002);
        if leads == [true; 3] {
            return Goes::Turn;
        }
        let is_edge = leads.iter().filter(|l| **l).count() == 2;
        let mut goes = Goes::Keep;
        for n in 0..3 {
            let m = (n + 1) % 3;
            let is_its = if is_edge {
                leads[n] && leads[m]
            } else {
                leads[n] || leads[m]
            };
            let Some(next) = self.next[n].filter(|_| is_its) else {
                continue;
            };
            let edge = self.at[m] - self.at[n];
            // Out over the edge, along this one and back along the next.
            let over = edge.cross(self.out).unit_or(V3::ZERO);
            let back = -edge.cross(next).unit_or(V3::ZERO);
            if next.dot(self.out) > 0.999 {
                return Goes::Level;
            }
            if next.dot(over) < 0.01 || way.dot(over) < -0.02 {
                return Goes::Turn;
            }
            if way.dot(back) < -0.02 {
                goes = Goes::Leave;
            }
        }
        goes
    }

    /// Where `other`, turned by `turn` and with its middle `apart` from this
    /// one's, touches it, all as the ground's ways lie.
    ///
    /// Where it leaves that to the next ones, the way it would have been pushed
    /// and how far off it is, should none of them take it.
    fn touch(&self, shape: &Shape, turn: &M3, apart: V3) -> (Touch, Option<(V3, f32)>) {
        let (flat, level) = (Flat(self), M3::NONE);
        let mut left = None;
        // Solid from outside only.
        if apart.dot(self.out) < 0.0 {
            return (Touch::NONE, None);
        }
        let other = shape.solid();
        let along = |way: V3| apart_along(&flat, &level, other, turn, apart, way);
        let high = along(self.out);
        if high > MARGIN {
            return (Touch::NONE, None);
        }
        if !self.is_level {
            // The common ones have a quicker way to where they'd be pushed.
            let (way, gap) = match shape {
                Shape::Ball { round } => {
                    let (way, far) = (apart - self.nearest(apart)).direction();
                    let way = if far > 0.0 { way } else { self.out };
                    (way, far - round)
                }
                Shape::Box { half, rounded: 0.0 } => self.way_to_box(*half, turn, apart),
                _ => {
                    let way = general::between(&flat, &level, other, turn, apart).way;
                    (way, along(way))
                }
            };
            if gap > MARGIN {
                return (Touch::NONE, None);
            }
            // Never nearer some way than it is over the flat: that way was only
            // nearly found.
            left = Some(if gap < high {
                (self.out, high)
            } else {
                (way, gap)
            });
            if way.dot(self.out) < 0.999_5 && gap > high + SLOP {
                match self.judge(way) {
                    Goes::Keep => return (self.pushed(other, turn, apart, way, gap), None),
                    Goes::Leave => return (Touch::NONE, Some((way, gap))),
                    // Pushed sideways where the flat goes on, it's held by what it
                    // lies on there, not flung out of this one's far side.
                    Goes::Level if way.dot(self.out) < 0.7 && gap - high > 2.0 * SLOP => {
                        return (Touch::NONE, Some((way, gap)));
                    }
                    Goes::Turn | Goes::Level => {}
                }
            }
        }
        let (mut own, mut side) = (Side::default(), Side::default());
        own.set(0, &self.at, self.out);
        other.side(-turn.back(self.out), &mut side);
        let lies = lie_within(&own, &side.stood(apart, turn), other.round(), 0.0, HAIR);
        let left = left.filter(|_| lies.is_none());
        (lies.bent([0.0, side.bends]), left)
    }

    /// Where `other` touches it, pushed `way`, along which they're `gap` apart.
    fn pushed(&self, other: &dyn Convex, turn: &M3, apart: V3, way: V3, gap: f32) -> Touch {
        let (flat, level) = (Flat(self), M3::NONE);
        let mut found = general::between(&flat, &level, other, turn, apart);
        // Barely in, the shortest way out may be told as another: where they'd
        // part this way is where they touch.
        if found.way.dot(way) < 0.99 {
            let by = way * (MARGIN - gap);
            found = general::between(&flat, &level, other, turn, apart + by);
            found.on_b -= by;
            found.way = way;
        }
        general::told(&flat, &level, other, turn, apart, &found)
    }

    /// The nearest place on it to `p`, both from its middle.
    fn nearest(&self, p: V3) -> V3 {
        let mut best = (f32::INFINITY, V3::ZERO);
        let mut is_inside = true;
        for n in 0..3 {
            let (a, edge) = (self.at[n], self.at[(n + 1) % 3] - self.at[n]);
            let off = p - a;
            is_inside &= off.dot(edge.cross(self.out)) <= 0.0;
            let share = within(off.dot(edge) / edge.length_squared(), 0.0, 1.0);
            let near = a + edge * share;
            let far = (p - near).length_squared();
            if far < best.0 {
                best = (far, near);
            }
        }
        if is_inside {
            p - self.out * (p - self.at[0]).dot(self.out)
        } else {
            best.1
        }
    }

    /// The way to a box measuring `half` from its middle, `apart` and turned by
    /// `turn`, along which they're farthest apart, and how far: but for the
    /// triangle's own.
    fn way_to_box(&self, half: V3, turn: &M3, apart: V3) -> (V3, f32) {
        // As the box sees it, from its middle.
        let corners = self.at.map(|p| turn.back(p - apart));
        let out = turn.back(self.out);
        let mut best = (V3::ZERO, f32::NEG_INFINITY);
        let mut look = |way: V3, low: f32, high: f32, reach: f32, long: f32| {
            for (gap, way) in [(low - reach, -way), (-reach - high, way)] {
                // Clear of it any way, it's not touched; pushed, only out of its front.
                let is_out = way.dot(out) > -0.02 * long;
                if gap > best.1 * long && (is_out || gap > MARGIN * long) {
                    best = (way * (1.0 / long), gap / long);
                }
            }
        };
        let [p, q, r] = corners.map(V3::three);
        for n in 0..3 {
            let mut way = [0.0; 3];
            way[n] = 1.0;
            let low = least(p[n], least(q[n], r[n]));
            let high = most(p[n], most(q[n], r[n]));
            look(V3::of(way), low, high, half.three()[n], 1.0);
        }
        for n in 0..3 {
            let [a, b, c] = [corners[n], corners[(n + 1) % 3], corners[(n + 2) % 3]];
            let edge = b - a;
            let ways = [
                V3 {
                    x: 0.0,
                    y: edge.z,
                    z: -edge.y,
                },
                V3 {
                    x: -edge.z,
                    y: 0.0,
                    z: edge.x,
                },
                V3 {
                    x: edge.y,
                    y: -edge.x,
                    z: 0.0,
                },
            ];
            for way in ways {
                let long = way.length_squared();
                if long < 0.002_5 * edge.length_squared() {
                    continue;
                }
                let (on, other) = (a.dot(way), c.dot(way));
                let reach = way.sizes().dot(half);
                let long = long.sqrt();
                look(way, least(on, other), most(on, other), reach, long);
            }
        }
        (turn.turn(best.0), best.1)
    }

    /// Whether `at`, near its flat, is on it or within a hair.
    fn holds(&self, at: V3) -> bool {
        let p = at - self.middle;
        (0..3).all(|n| {
            let edge = self.at[(n + 1) % 3] - self.at[n];
            let over = edge.cross(self.out).unit_or(V3::ZERO);
            (p - self.at[n]).dot(over) < 5.0 * SAME
        }) && (p - self.at[0]).dot(self.out).abs() < 5.0 * SAME
    }
}

/// Corners as they come, each a number: the same for those in one place.
#[derive(Default)]
struct Corners {
    /// By their places in whole steps.
    known: BTreeMap<[i64; 3], u32>,
    count: u32,
}

impl Corners {
    fn number(&mut self, at: V3) -> u32 {
        let steps = at.three().map(|v| f64::from(v) / f64::from(SAME));
        let own = steps.map(|v| v.floor() as i64);
        // One near a step's side may have been counted in the next.
        let sides = steps.map(|v| match v - v.floor() {
            share if share < 0.25 => [0, -1],
            share if share > 0.75 => [0, 1],
            _ => [0, 0],
        });
        for n in 0..8 {
            let by = |axis: usize| sides[axis][n >> axis & 1];
            if (0..3).any(|axis| n >> axis & 1 == 1 && by(axis) == 0) {
                continue;
            }
            let near = [own[0] + by(0), own[1] + by(1), own[2] + by(2)];
            if let Some(known) = self.known.get(&near) {
                return *known;
            }
        }
        self.known.insert(own, self.count);
        self.count += 1;
        self.count - 1
    }
}

impl Ground {
    /// Ground of `triangles`, each going round the way it faces as x goes to y
    /// round z, and which of the `surfaces` it has: with none of those, it's as
    /// the part it's the shape of. Triangles with no size are left out.
    pub fn new(
        triangles: impl IntoIterator<Item = ([V3; 3], u16)>,
        surfaces: Vec<Surface>,
    ) -> Result<Self, Unfit> {
        Self::beside(triangles, surfaces, [])
    }

    /// Ground there's nothing of: a piece of bigger ground that's all hole.
    pub fn none() -> Self {
        Self {
            threes: Vec::new(),
            rooms: Vec::new(),
            bounds: Bounds::new(V3::ZERO, V3::ZERO),
            surfaces: Vec::new(),
        }
    }

    /// A piece of ground of even cells, `across` of them each way, much quicker
    /// than from triangles that don't know each other. `corner` tells where a
    /// cell's first corner is, the next being one to the right and one ahead;
    /// `cell` whether it's cut from that corner to the one across, or the other
    /// way, and which of the `surfaces` it has: none for a hole. Both are asked
    /// of those right beside the piece as well.
    pub fn of_cells(
        across: i32,
        corner: &dyn Fn(i32, i32) -> V3,
        cell: &dyn Fn(i32, i32) -> Option<(bool, u16)>,
        surfaces: Vec<Surface>,
    ) -> Self {
        let wide = (across + 2) as usize;
        let at = |x: i32, z: i32| (z + 1) as usize * wide + (x + 1) as usize;
        let corners: Vec<V3> = (-1..across + 2)
            .flat_map(|z| (-1..across + 2).map(move |x| corner(x, z)))
            .collect();
        let corner = |x: i32, z: i32| corners[(z + 1) as usize * (wide + 1) + (x + 1) as usize];
        let mut two: Vec<Option<(bool, [Three; 2])>> = Vec::with_capacity(wide * wide);
        for z in -1..=across {
            for x in -1..=across {
                two.push(cell(x, z).and_then(|(is_first, surface)| {
                    let (a, b) = (corner(x, z), corner(x + 1, z));
                    let (c, d) = (corner(x + 1, z + 1), corner(x, z + 1));
                    let [one, other] = if is_first {
                        [[a, d, c], [a, c, b]]
                    } else {
                        [[a, d, b], [d, c, b]]
                    };
                    let both = [Three::new(one, surface)?, Three::new(other, surface)?];
                    Some((is_first, both))
                }));
            }
        }
        let mut threes = Vec::with_capacity(2 * (across * across) as usize);
        for z in 0..across {
            for x in 0..across {
                let Some((is_first, both)) = two[at(x, z)] else {
                    continue;
                };
                // The triangle of a cell beside this one that lies along it.
                let of = |x: i32, z: i32, which: [usize; 2]| {
                    let (is_first, both) = two[at(x, z)].as_ref()?;
                    Some(both[which[usize::from(!is_first)]].out)
                };
                let left = of(x - 1, z, [1, 1]);
                let right = of(x + 1, z, [0, 0]);
                let near = of(x, z - 1, [0, 1]);
                let ahead = of(x, z + 1, [1, 0]);
                let [mut one, mut other] = both;
                let (to_other, to_one) = (Some(other.out), Some(one.out));
                (one.next, other.next) = if is_first {
                    ([left, ahead, to_other], [to_one, right, near])
                } else {
                    ([left, to_other, near], [ahead, right, to_one])
                };
                for mut three in [one, other] {
                    three.tell_level();
                    threes.push(three);
                }
            }
        }
        if threes.is_empty() {
            return Self::none();
        }
        let rooms = rooms_of(&mut threes);
        Self {
            bounds: rooms[0].bounds,
            rooms,
            threes,
            surfaces,
        }
    }

    /// The same as [`Ground::new`] for a piece of bigger ground: the triangles
    /// `beside` it are other pieces', here only so nothing trips where they
    /// meet.
    pub fn beside(
        triangles: impl IntoIterator<Item = ([V3; 3], u16)>,
        surfaces: Vec<Surface>,
        beside: impl IntoIterator<Item = [V3; 3]>,
    ) -> Result<Self, Unfit> {
        let mut corners = Corners::default();
        let mut threes: Vec<Three> = Vec::new();
        let mut edges: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        let mut names: Vec<[u32; 3]> = Vec::new();
        for (three, surface) in triangles {
            let fits = |p: &V3| p.is_finite() && p.sizes().three().iter().all(|v| *v <= SIZES[1]);
            if !three.iter().all(fits) {
                return Err(Unfit::new(format!(
                    "Ground is within {} units of its middle.",
                    SIZES[1]
                )));
            }
            if !surfaces.is_empty() && usize::from(surface) >= surfaces.len() {
                return Err(Unfit::new("A triangle has a surface the ground hasn't."));
            }
            let Some(made) = Three::new(three, surface) else {
                continue;
            };
            let name = three.map(|p| corners.number(p));
            if threes.len() >= MOST_TRIANGLES {
                return Err(Unfit::new(format!(
                    "Ground has {} million triangles at most.",
                    MOST_TRIANGLES / 1_000_000
                )));
            }
            for n in 0..3 {
                let edge = (name[n], name[(n + 1) % 3]);
                edges.entry(edge).or_default().push(threes.len() as u32);
            }
            threes.push(made);
            names.push(name);
        }
        if threes.is_empty() {
            return Err(Unfit::new("There's no triangle in it to stand on."));
        }
        let count = threes.len();
        for three in beside {
            let Some(made) = Three::new(three, 0) else {
                continue;
            };
            let name = three.map(|p| corners.number(p));
            for n in 0..3 {
                let edge = (name[n], name[(n + 1) % 3]);
                edges.entry(edge).or_default().push(threes.len() as u32);
            }
            threes.push(made);
        }
        for (three, name) in names.iter().enumerate() {
            let own = threes[three].out;
            for n in 0..3 {
                // The other way along the same edge. Of several, the one that
                // goes on most as it does.
                let other = edges.get(&(name[(n + 1) % 3], name[n]));
                let faces = other.into_iter().flatten().map(|m| threes[*m as usize].out);
                threes[three].next[n] = faces.max_by(|a, b| a.dot(own).total_cmp(&b.dot(own)));
            }
        }
        threes.truncate(count);
        let mut ground = Self {
            rooms: rooms_of(&mut threes),
            threes,
            bounds: Bounds::NONE,
            surfaces,
        };
        ground.bounds = ground.rooms[0].bounds;
        ground.close_edges();
        ground.threes.iter_mut().for_each(Three::tell_level);
        Ok(ground)
    }

    /// The same, `by` times its size.
    pub fn sized(&self, by: f32) -> Self {
        let mut sized = self.clone();
        for three in &mut sized.threes {
            three.middle = three.middle * by;
            three.at = three.at.map(|p| p * by);
        }
        let grown = |b: Bounds| Bounds::new(b.low * by, b.high * by);
        for room in &mut sized.rooms {
            room.bounds = grown(room.bounds);
        }
        sized.bounds = grown(self.bounds);
        sized
    }

    /// An edge no other goes along may still lie on others' flats: there they
    /// are what's next to it.
    fn close_edges(&mut self) {
        let mut closed: Vec<(usize, usize, V3)> = Vec::new();
        for (which, three) in self.threes.iter().enumerate() {
            let corners = three.corners();
            for n in (0..3).filter(|n| three.next[*n].is_none()) {
                let (from, to) = (corners[n], corners[(n + 1) % 3]);
                // The one that goes on most as it does, at every place tried.
                let mut least_like: Option<V3> = None;
                let is_met = [0.05, 0.35, 0.65, 0.95].into_iter().all(|share| {
                    let at = from + (to - from) * share;
                    let mut best: Option<V3> = None;
                    let room = Bounds::new(at, at).grown(5.0 * SAME);
                    self.near(&room, &mut |m| {
                        let other = &self.threes[m];
                        let like = |v: &V3| v.dot(three.out);
                        if m != which
                            && other.holds(at)
                            && like(&other.out) > -0.99
                            && best.is_none_or(|b| like(&other.out) > like(&b))
                        {
                            best = Some(other.out);
                        }
                    });
                    if let Some(found) = best
                        && least_like.is_none_or(|l| found.dot(three.out) < l.dot(three.out))
                    {
                        least_like = Some(found);
                    }
                    best.is_some()
                });
                if let Some(next) = least_like.filter(|_| is_met) {
                    closed.push((which, n, next));
                }
            }
        }
        for (which, n, next) in closed {
            self.threes[which].next[n] = Some(next);
        }
    }

    /// Tells `hear` the number of every triangle whose box meets `area`.
    fn near(&self, area: &Bounds, hear: &mut dyn FnMut(usize)) {
        if self.rooms.is_empty() {
            return;
        }
        let mut next = [0u32; 64];
        let mut count = 1;
        while count > 0 {
            count -= 1;
            let room = &self.rooms[next[count] as usize];
            if !room.bounds.meets(area) {
                continue;
            }
            if room.count == 0 {
                if count + 2 <= next.len() {
                    next[count] = room.first;
                    next[count + 1] = room.first + 1;
                    count += 2;
                }
                continue;
            }
            (room.first..room.first + room.count).for_each(|n| hear(n as usize));
        }
    }

    /// The nearest place on it to `at` within `far`.
    pub(crate) fn nearest(&self, at: V3, far: f32) -> Option<V3> {
        let mut best: Option<(f32, V3)> = None;
        self.near(&Bounds::new(at, at).grown(far), &mut |n| {
            let three = &self.threes[n];
            let on = three.middle + three.nearest(at - three.middle);
            let long = (on - at).length();
            if long <= far && best.is_none_or(|(b, _)| long < b) {
                best = Some((long, on));
            }
        });
        best.map(|(_, on)| on)
    }

    /// The first triangle `other` meets from outside, going `by`: how much of
    /// its way there is to it, the way out of the ground there, and its
    /// surface. One it touches already is met at once if it goes into it.
    pub(crate) fn met(
        &self,
        other: &dyn Convex,
        turn: &M3,
        apart: V3,
        by: V3,
    ) -> Option<(f32, V3, u16)> {
        let area = other.bounds(apart, turn).grown(SLOP).swept(by);
        let level = M3::NONE;
        let mut first: Option<(f32, V3, u16)> = None;
        self.near(&area, &mut |n| {
            let three = &self.threes[n];
            let off = apart - three.middle;
            if off.dot(three.out) < 0.0 || by.dot(three.out) >= 0.0 {
                return;
            }
            let flat = Flat(three);
            let Some(share) = general::cast(&flat, &level, other, turn, off, by) else {
                return;
            };
            if first.is_some_and(|(f, ..)| share >= f) {
                return;
            }
            let there = off + by * share;
            let (gap, way) = general::far_apart(&flat, &level, other, turn, there);
            if share <= 0.0 && gap < -MARGIN {
                return;
            }
            let is_own = three.is_level || three.judge(way) != Goes::Keep;
            let out = if is_own { three.out } else { way };
            if by.dot(out) < -crate::asking::GRAZES * by.length() {
                first = Some((share, out, three.surface));
            }
        });
        first
    }

    /// The same for something that turns as it goes, `apart` being where its
    /// middle is: and what touches a triangle already goes on till it's `into`
    /// it.
    pub(crate) fn meets_turning(
        &self,
        other: &dyn Convex,
        going: &Going,
        apart: V3,
        into: f32,
    ) -> Option<f32> {
        let far = V3::of([going.reach + 2.0 * SLOP; 3]);
        let area = Bounds::new(apart - far, apart + far).swept(going.by);
        let mut first: Option<f32> = None;
        self.near(&area, &mut |n| {
            let three = &self.threes[n];
            let off = apart - three.middle;
            let (at, table) = going.at(0.0);
            if (off + at).dot(three.out) < 0.0 {
                return;
            }
            let (flat, level) = (Flat(three), M3::NONE);
            let deep = |share: f32| {
                let (at, table) = going.at(share);
                apart_along(&flat, &level, other, &table, off + at, three.out)
            };
            let is_on = deep(0.0) <= SLOP
                && general::far_apart(&flat, &level, other, &table, off + at).0 <= SLOP;
            let met = if is_on {
                // Until it's well through the flat, if it's still over it then.
                let goal = least(deep(0.0), 0.0) - into;
                let comes = going.comes(-three.out);
                let mut share = 0.0;
                let mut met = None;
                while comes > 0.0 && share <= 1.0 && met.is_none() {
                    let left = deep(share) - goal;
                    if left <= 0.001 {
                        met = Some(share);
                    }
                    share += most(left, 0.001) / comes;
                }
                met.filter(|share| {
                    let (at, table) = going.at(*share);
                    general::far_apart(&flat, &level, other, &table, off + at).0 <= SLOP
                })
            } else {
                general::cast_turning(other, going, &flat, &level, -off, into).filter(|share| {
                    // Out of its front: its back is no side.
                    let (at, _) = going.at(*share);
                    (off + at).dot(three.out) >= 0.0
                })
            };
            if let Some(met) = met
                && first.is_none_or(|f| met < f)
            {
                first = Some(met);
            }
        });
        first
    }

    /// The triangles within `near` of `at`: the way each faces, how far along
    /// that it is, and its number.
    pub(crate) fn flats_near(&self, at: V3, near: f32, hear: &mut dyn FnMut(V3, f32, usize)) {
        self.near(&Bounds::new(at, at).grown(near), &mut |n| {
            let three = &self.threes[n];
            let off = at - three.middle;
            if (off - three.nearest(off)).length_squared() <= near * near {
                hear(three.out, three.corners()[0].dot(three.out), n);
            }
        });
    }

    /// The triangle numbered `which` as a flat side.
    pub(crate) fn flat(&self, which: usize, side: &mut Side) {
        let three = &self.threes[which];
        side.set(which as u32, &three.corners(), three.out);
    }

    /// Whether `at` is behind a triangle, no more than `deep`.
    pub(crate) fn is_under(&self, at: V3, deep: f32) -> bool {
        let mut is_under = false;
        self.near(&Bounds::new(at, at).grown(deep), &mut |n| {
            let three = &self.threes[n];
            let high = (at - three.middle).dot(three.out);
            is_under |= high <= 0.0 && high >= -deep && three.holds(at - three.out * high);
        });
        is_under
    }

    /// How many triangles it has.
    pub fn count(&self) -> usize {
        self.threes.len()
    }

    /// What its triangles are like to touch.
    pub(crate) fn surface(&self, which: u16) -> Option<&Surface> {
        self.surfaces.get(usize::from(which))
    }

    /// Where `other`, turned by `turn` and with its middle `apart` from the
    /// ground's own, touches it as it goes `by`: a touch for each way it's
    /// pushed, and the surface there. All as the ground's own ways lie.
    pub(crate) fn touches(
        &self,
        other: &Shape,
        turn: &M3,
        apart: V3,
        by: V3,
        found: &mut Vec<OnGround>,
    ) {
        found.clear();
        let solid = other.solid();
        // The box round it as it sees itself: most triangles near a turned thing
        // are past a side of that.
        let own = solid.bounds(V3::ZERO, &M3::NONE).grown(MARGIN);
        let is_fast = by.length_squared() > 0.25 * MARGIN * MARGIN;
        let bounds = solid.bounds(apart, turn).grown(MARGIN);
        let area = if is_fast { bounds.swept(by) } else { bounds };
        let mut parts: Vec<Pushed> = Vec::new();
        // The deepest of what every triangle left to the next: what it would push
        // nearly its own way, and sideways.
        let mut left: [Option<(usize, V3, f32)>; 2] = [None; 2];
        let (flat, level) = (|n: usize| Flat(&self.threes[n]), M3::NONE);
        self.near(&area, &mut |n| {
            let three = &self.threes[n];
            let off = apart - three.middle;
            if off.dot(three.out) < 0.0 {
                return;
            }
            let is_past = own.is_past(&three.at.map(|p| turn.back(p - off)));
            if is_past && !is_fast {
                return;
            }
            let (mut touch, doubt) = if is_past {
                (Touch::NONE, None)
            } else {
                three.touch(other, turn, off)
            };
            if let Some((way, gap)) = doubt {
                // Nearly its own way, only a ridge's breadth beside it; or
                // sideways, the next one's to take.
                let slot = &mut left[usize::from(way.dot(three.out) < 0.9)];
                if slot.is_none_or(|(_, _, least)| gap < least) {
                    *slot = Some((n, way, gap));
                }
            }
            let mut ahead = V3::ZERO;
            if touch.is_none() && is_fast && by.dot(three.out) < 0.0 {
                // Level with it already, it's held by those it lies on.
                let high = apart_along(&flat(n), &level, solid, turn, off, three.out);
                if high <= MARGIN && three.is_level {
                    return;
                }
                if let Some(part) = general::cast(&flat(n), &level, solid, turn, off, by) {
                    let to_go = by * part;
                    ahead = to_go;
                    touch = three.touch(other, turn, off + to_go).0.before(to_go);
                }
            }
            if !touch.is_none() {
                Pushed::put(&mut parts, &touch, three, n, ahead);
            }
        });
        // On a corner where hollows and ridges meet, each may leave it to the
        // others: something has to hold it, that way or, sideways, any.
        for (n, (which, way, gap)) in left
            .into_iter()
            .enumerate()
            .filter_map(|(n, l)| Some((n, l?)))
        {
            // One that's only near doesn't hold what's well in here.
            let is_as_near = |p: &Pushed| p.nearest() < most(gap, 0.0) + SLOP;
            let is_its = |p: &Pushed| n == 1 || p.way.dot(way) > 0.7;
            let holds = |p: &Pushed| p.ahead == V3::ZERO && is_its(p) && is_as_near(p);
            if parts.iter().any(holds) {
                continue;
            }
            let (n, three) = (which, &self.threes[which]);
            let touch = three.pushed(solid, turn, apart - three.middle, way, gap);
            if !touch.is_none() {
                Pushed::put(&mut parts, &touch, three, n, V3::ZERO);
            }
        }
        let mut wide = ONE_WAY[1..].iter();
        while parts.len() > MOST_TOUCHES {
            let Some(near) = wide.next() else {
                parts.sort_by(|a, b| a.nearest().total_cmp(&b.nearest()));
                parts.truncate(MOST_TOUCHES);
                break;
            };
            Pushed::join(&mut parts, *near);
        }
        found.extend(parts.iter().map(|p| (p.made(), p.surface, p.ahead)));
    }

    /// How much of its way `by` `other` goes before it meets a triangle from
    /// outside that it doesn't touch already: none if it never does.
    pub(crate) fn meets(&self, other: &dyn Convex, turn: &M3, apart: V3, by: V3) -> Option<f32> {
        let area = other.bounds(apart, turn).swept(by);
        let level = M3::NONE;
        let mut first: Option<f32> = None;
        self.near(&area, &mut |n| {
            let three = &self.threes[n];
            let off = apart - three.middle;
            if off.dot(three.out) < 0.0 || by.dot(three.out) >= 0.0 {
                return;
            }
            let flat = Flat(three);
            // Under its flat already, it's beside it or on it.
            if apart_along(&flat, &level, other, turn, off, three.out) <= SLOP {
                return;
            }
            if let Some(met) = general::cast(&flat, &level, other, turn, off, by)
                && first.is_none_or(|f| met < f)
            {
                first = Some(met);
            }
        });
        first
    }
}

/// Everything pushed one way, by any of the triangles.
struct Pushed {
    way: V3,
    surface: u16,
    bends: [f32; 2],
    /// How far there is to go until it's pushed so.
    ahead: V3,
    points: Vec<Cut>,
}

impl Pushed {
    fn put(parts: &mut Vec<Self>, touch: &Touch, three: &Three, which: usize, ahead: V3) {
        let points = touch.points().iter().map(|p| Cut {
            at: three.middle + p.at,
            high: p.gap,
            name: (which as u32).wrapping_mul(0x9e37_79b1) ^ p.name,
        });
        let is_one = |p: &&mut Self| {
            p.surface == three.surface
                && p.way.dot(touch.way) > ONE_WAY[0]
                && (p.ahead - ahead).length_squared() < SAME
        };
        match parts.iter_mut().find(is_one) {
            Some(part) => part.points.extend(points),
            None => parts.push(Self {
                way: touch.way,
                surface: three.surface,
                bends: touch.bends,
                ahead,
                points: points.collect(),
            }),
        }
    }

    /// Those that push within `near` of the same way made one.
    fn join(parts: &mut Vec<Self>, near: f32) {
        let mut joined: Vec<Self> = Vec::new();
        for part in parts.drain(..) {
            let is_one = |p: &&mut Self| p.surface == part.surface && p.way.dot(part.way) > near;
            match joined.iter_mut().find(is_one) {
                Some(one) => {
                    let (a, b) = (one.points.len() as f32, part.points.len() as f32);
                    one.way = (one.way * a + part.way * b).unit_or(one.way);
                    one.points.extend(part.points);
                }
                None => joined.push(part),
            }
        }
        *parts = joined;
    }

    fn nearest(&self) -> f32 {
        self.points
            .iter()
            .fold(f32::INFINITY, |n, p| least(n, p.high))
    }

    fn made(&self) -> Touch {
        let mut touch = Touch::along(self.way).bent(self.bends);
        let mut put = |c: &Cut| {
            touch.put(crate::touching::Point {
                at: c.at,
                gap: c.high,
                name: c.name,
            });
        };
        if self.points.len() <= MOST_POINTS {
            self.points.iter().for_each(put);
        } else {
            // Of those that touch, or all if there are few: picked by where they
            // lie, not by which is a hair deeper, or they'd be others each tick.
            let mut level: Vec<Cut> = self.points.clone();
            for point in &mut level {
                point.high = most(point.high, SLOP);
            }
            let mut four = four_of(&level, self.way);
            four.sort_unstable();
            let mut last = usize::MAX;
            for n in four {
                if n != last {
                    put(&self.points[n]);
                }
                last = n;
            }
        }
        touch
    }
}

fn bounds_of(threes: &[Three]) -> Bounds {
    let corners = threes.iter().flat_map(Three::corners);
    corners.fold(Bounds::NONE, |all, p| all.with(&Bounds::new(p, p)))
}

/// The rooms `threes` are in, the first round them all; they're put in order.
fn rooms_of(threes: &mut [Three]) -> Vec<Room> {
    let whole = Room {
        bounds: bounds_of(threes),
        first: 0,
        count: threes.len() as u32,
    };
    let mut rooms = vec![whole];
    let mut next = 0;
    while let Some(room) = rooms.get(next).copied() {
        let few: Range<usize> = room.first as usize..(room.first + room.count) as usize;
        if few.len() > FEW {
            let middles = threes[few.clone()].iter();
            let spread = middles.fold(Bounds::NONE, |all, t| {
                all.with(&Bounds::new(t.middle, t.middle))
            });
            let [x, y, z] = (spread.high - spread.low).three();
            let axis = if x >= y && x >= z {
                0
            } else if y >= z {
                1
            } else {
                2
            };
            let half = few.len() / 2;
            threes[few.clone()].select_nth_unstable_by(half, |a, b| {
                a.middle.three()[axis].total_cmp(&b.middle.three()[axis])
            });
            let middle = few.start + half;
            rooms[next].first = rooms.len() as u32;
            rooms[next].count = 0;
            for few in [few.start..middle, middle..few.end] {
                rooms.push(Room {
                    bounds: bounds_of(&threes[few.clone()]),
                    first: few.start as u32,
                    count: few.len() as u32,
                });
            }
        }
        next += 1;
    }
    rooms
}

/// As far as the space keeps its box: nothing else of a solid is asked of it.
impl Convex for Ground {
    fn farthest(&self, way: V3) -> V3 {
        let (low, high) = (self.bounds.low, self.bounds.high);
        let one = |v: f32, low: f32, high: f32| if v < 0.0 { low } else { high };
        V3 {
            x: one(way.x, low.x, high.x),
            y: one(way.y, low.y, high.y),
            z: one(way.z, low.z, high.z),
        }
    }

    fn side(&self, way: V3, side: &mut Side) {
        side.set(0, &[self.farthest(way)], V3::ZERO);
    }

    fn bulk(&self) -> Bulk {
        Bulk::even(0.0, V3::ZERO)
    }

    fn skin(&self, hear: &mut dyn FnMut([V3; 3])) {
        self.threes.iter().for_each(|t| hear(t.corners()));
    }
}

impl From<Ground> for Shape {
    fn from(ground: Ground) -> Self {
        Self::Ground(Arc::new(ground))
    }
}

#[cfg(test)]
#[path = "ground_tests.rs"]
mod tests;
