//! The real shape of what blocks, for whatever asks about it: rays, zones,
//! hitboxes, projectiles, the mouse and villagers finding a way. The grid of
//! colliders finds the box round each; when a collider isn't an upright box,
//! a tile or a line, its real shape decides.

use crate::colliders::{BIGGEST, Block, Collider, Shape, pill_ends};
use crate::grid::Area;
use crate::world::{EntityId, Transform, World};
use physics::maths::{V2, v2};
use physics::reaching::nearest_on;

/// Overlapping by no more than this is only touching.
const HAIR: f32 = 1.0e-4;

/// Points going round, and everything within `round` of them: one point is a
/// circle, two a pill. Measured from its own middle, so it's as exact far
/// from the world's.
#[derive(Debug, Clone, PartialEq)]
pub struct Real {
    middle: [f32; 2],
    points: Vec<V2>,
    round: f32,
    /// For one with holes: its outline and theirs, which `points` goes round
    /// in one.
    rings: Vec<Vec<V2>>,
}

/// What a zone may hold: which zone, the collider's entity, the box round it,
/// its real shape if that isn't it, and its layers.
pub(crate) type Held = (usize, EntityId, Area, Option<Real>, u16);

impl Real {
    /// The shape of `points` in the world and everything within `round` of
    /// them.
    pub fn new(points: &[[f32; 2]], round: f32) -> Self {
        let middle = points.first().copied().unwrap_or_default();
        Self {
            middle,
            points: points
                .iter()
                .map(|p| v2(p[0] - middle[0], p[1] - middle[1]))
                .collect(),
            round,
            rings: Vec::new(),
        }
    }

    /// The upright box `area`.
    pub fn of_area([low, high]: &Area) -> Self {
        Self::new(&[*low, [high[0], low[1]], *high, [low[0], high[1]]], 0.0)
    }

    /// The shape of `collider`, its entity standing at `placed`: none for a
    /// plain upright box, tiles or a line, which are what the grid says.
    pub fn of(placed: &Transform, collider: &Collider) -> Option<Self> {
        let place = |p: [f32; 2]| placed.then(&Transform::at(p)).position;
        let scale = placed.scale.abs();
        match &collider.shape {
            Shape::Box { size, offset } => {
                let turned = collider.turns && placed.rotation != 0.0;
                if !turned && collider.rounded == 0.0 {
                    return None;
                }
                let [w, h] = size.map(|v| v.clamp(0.0, BIGGEST) / 2.0);
                let round = collider.rounded.clamp(0.0, w.min(h));
                let (x, y) = (w - round, h - round);
                let corners = [[-x, -y], [x, -y], [x, y], [-x, y]];
                let points = if collider.turns {
                    corners.map(|c| place([offset[0] + c[0], offset[1] + c[1]]))
                } else {
                    let middle = place(*offset);
                    corners.map(|c| [middle[0] + c[0] * scale, middle[1] + c[1] * scale])
                };
                Some(Self::new(&points, round * scale))
            }
            Shape::Circle { radius, offset } => {
                let round = radius.clamp(0.0, BIGGEST) * scale;
                Some(Self::new(&[place(*offset)], round))
            }
            Shape::Pill { size, offset } => {
                let (ends, radius) = pill_ends(*size, *offset);
                Some(Self::new(&ends.map(place), radius * scale))
            }
            Shape::Outline { points, holes } => {
                let points: Vec<[f32; 2]> = points.iter().map(|p| place(*p)).collect();
                let mut real = Self::new(&points, 0.0);
                if !holes.is_empty() {
                    let seen = |ring: &Vec<[f32; 2]>| -> Vec<V2> {
                        ring.iter().map(|p| real.seen(place(*p))).collect()
                    };
                    let holes: Vec<Vec<V2>> = holes.iter().map(seen).collect();
                    let outer = std::mem::take(&mut real.points);
                    real.points = physics::cutting::one_ring(&outer, &holes);
                    real.rings = std::iter::once(outer).chain(holes).collect();
                }
                Some(real)
            }
            Shape::Tiles | Shape::Line { .. } => None,
        }
    }

    /// Its points in the world.
    pub fn in_world(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        let at = self.middle;
        self.points.iter().map(move |p| [at[0] + p.x, at[1] + p.y])
    }

    /// Its outline and those of its holes in the world, `place`d: none for one
    /// without holes.
    pub(crate) fn rings(&self, place: impl Fn([f32; 2]) -> V2) -> Vec<Vec<V2>> {
        let [x, y] = self.middle;
        let placed = |ring: &Vec<V2>| ring.iter().map(|p| place([x + p.x, y + p.y])).collect();
        self.rings.iter().map(placed).collect()
    }

    /// How far round its points it reaches.
    pub fn round(&self) -> f32 {
        self.round
    }

    fn seen(&self, p: [f32; 2]) -> V2 {
        v2(p[0] - self.middle[0], p[1] - self.middle[1])
    }

    /// Its sides, each from a point to the next; the one point of a circle.
    fn sides(&self) -> impl Iterator<Item = (V2, V2)> {
        let n = self.points.len();
        let count = if n == 2 { 1 } else { n };
        (0..count).map(move |i| (self.points[i], self.points[(i + 1) % n]))
    }

    /// Whether `p` is inside its points.
    fn is_inside(&self, p: V2) -> bool {
        self.points.len() > 2 && physics::cutting::is_inside(&self.points, p)
    }

    /// How far `p` is from its points' sides.
    fn far(&self, p: V2) -> f32 {
        let far = self
            .sides()
            .map(|(a, b)| (p - nearest_on(a, b, p)).length());
        far.fold(f32::INFINITY, f32::min)
    }

    /// Whether the point `p` of the world is inside it, its edge too.
    pub fn holds(&self, p: [f32; 2]) -> bool {
        let p = self.seen(p);
        self.is_inside(p) || self.far(p) <= self.round
    }

    /// Whether it overlaps `other` by more than touching.
    pub fn overlaps(&self, other: &Real) -> bool {
        if self.points.is_empty() || other.points.is_empty() {
            return false;
        }
        let by = self.seen(other.middle);
        let theirs = Real {
            middle: self.middle,
            points: other.points.iter().map(|p| *p + by).collect(),
            round: other.round,
            rings: Vec::new(),
        };
        let reach = self.round + theirs.round;
        if reach > 0.0 {
            // Something round: nearer each other than their edges are thick,
            // or one inside the other.
            let near = self.sides().any(|(a, b)| {
                let mut theirs = theirs.sides();
                theirs.any(|(c, d)| between(a, b, c, d) < reach - HAIR)
            });
            return near || self.is_inside(theirs.points[0]) || theirs.is_inside(self.points[0]);
        }
        self.goes_through(&theirs)
            || theirs.goes_through(self)
            || self.some_inside().is_some_and(|p| theirs.is_deep(p))
    }

    /// Whether it overlaps the upright box `area` by more than touching.
    pub fn overlaps_area(&self, area: &Area) -> bool {
        self.overlaps(&Self::of_area(area))
    }

    /// Whether `p` is inside it by more than a hair.
    fn is_deep(&self, p: V2) -> bool {
        self.is_inside(p) && self.far(p) > HAIR
    }

    /// Whether one of its sides goes through the inside of `other`.
    fn goes_through(&self, other: &Real) -> bool {
        self.sides().any(|(a, b)| {
            // Cut where it meets the other's sides: each piece is all in or
            // all out.
            let mut cuts = vec![0.0, 1.0];
            for (c, d) in other.sides() {
                let (along, side) = (b - a, d - c);
                let cross = along.cross(side);
                if cross != 0.0 {
                    cuts.push((c - a).cross(side) / cross);
                }
                // Along the same line: at its ends.
                let long = along.length_squared();
                if long > 0.0 {
                    cuts.extend([c, d].map(|p| (p - a).dot(along) / long));
                }
            }
            cuts.retain(|t| (0.0..=1.0).contains(t));
            cuts.sort_unstable_by(f32::total_cmp);
            cuts.windows(2)
                .any(|w| other.is_deep(a + (b - a) * ((w[0] + w[1]) * 0.5)))
        })
    }

    /// A place inside its points, away from its sides.
    fn some_inside(&self) -> Option<V2> {
        // Half way between two of its heights, the widest stretch inside.
        let mut heights: Vec<f32> = self.points.iter().map(|p| p.y).collect();
        heights.sort_unstable_by(f32::total_cmp);
        let gap = heights
            .windows(2)
            .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))?;
        let y = (gap[0] + gap[1]) * 0.5;
        let mut across: Vec<f32> = self
            .sides()
            .filter(|(a, b)| (a.y > y) != (b.y > y))
            .map(|(a, b)| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x))
            .collect();
        across.sort_unstable_by(f32::total_cmp);
        let widest = across
            .chunks_exact(2)
            .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))?;
        Some(v2((widest[0] + widest[1]) * 0.5, y))
    }

    /// How much of `way` (0 to 1) a point at `from` goes before it meets it,
    /// and which way the side it meets faces: nothing if it misses, or
    /// starts inside.
    pub fn met(&self, from: [f32; 2], way: [f32; 2]) -> Option<(f32, [f32; 2])> {
        if self.holds(from) {
            return None;
        }
        let (from, way) = (self.seen(from), V2::from(way));
        let mut first: Option<(f32, V2)> = None;
        let mut sooner = |part: f32, out: V2| {
            if (0.0..=1.0).contains(&part) && first.is_none_or(|(f, _)| part < f) {
                first = Some((part, out));
            }
        };
        for (a, b) in self.sides() {
            let (along, long) = (b - a).direction();
            if long > 0.0 {
                // From either side: which way round it's drawn doesn't count.
                let out = if along.cross(from - a) > 0.0 {
                    along.left()
                } else {
                    along.right()
                };
                let closing = -way.dot(out);
                if closing > 0.0 {
                    let part = ((from - a).dot(out) - self.round) / closing;
                    let at = (from + way * part - a).dot(along);
                    if (0.0..=long).contains(&at) {
                        sooner(part, out);
                    }
                }
            }
            if self.round > 0.0 {
                for corner in [a, b] {
                    let to = from - corner;
                    let (a, b) = (way.dot(way), to.dot(way));
                    let c = to.dot(to) - self.round * self.round;
                    let under = b * b - a * c;
                    if b < 0.0 && c > 0.0 && under >= 0.0 {
                        let part = c / (under.sqrt() - b);
                        sooner(part, (to + way * part).direction().0);
                    }
                }
            }
        }
        first.map(|(part, out)| (part, out.into()))
    }
}

/// How far the piece of line from `a` to `b` is from that from `c` to `d`.
fn between(a: V2, b: V2, c: V2, d: V2) -> f32 {
    let (along, side) = (b - a, d - c);
    let cross = along.cross(side);
    if cross != 0.0 {
        let t = (c - a).cross(side) / cross;
        let u = (c - a).cross(along) / cross;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            return 0.0;
        }
    }
    let to = |p: V2, a: V2, b: V2| (p - nearest_on(a, b, p)).length();
    to(a, c, d)
        .min(to(b, c, d))
        .min(to(c, a, b))
        .min(to(d, a, b))
}

impl World {
    /// The real shape of `block`: none when it's just its area, or a piece of
    /// a line.
    pub fn real(&self, block: &Block) -> Option<Real> {
        if block.cell.is_some() || block.line.is_some() || block.plain {
            return None;
        }
        let collider = self.get(block.entity)?.collider.as_ref()?;
        Real::of(&self.world_transform(block.entity)?, collider)
    }

    /// Whether `block`, which isn't a line, holds the point `at`, its edge
    /// too.
    pub fn block_holds(&self, block: &Block, at: [f32; 2]) -> bool {
        crate::grid::meet(&block.area, &[at, at])
            && self.real(block).is_none_or(|real| real.holds(at))
    }
}

#[cfg(test)]
#[path = "shaped_tests.rs"]
mod tests;
