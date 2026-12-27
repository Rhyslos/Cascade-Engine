//! Trigger zones: a place that blocks nothing and only notices. A zone is
//! a box, a circle or a freeform outline on its entity, on one or more of
//! the 16 layers colliders use. A box stays upright however its entity is
//! turned, as a box collider does; a circle grows with its entity; a
//! freeform outline moves, turns, grows and mirrors with it, as a line
//! collider does. A freeform outline may bend inward but never cross
//! itself ([`outline_problem`]).
//!
//! What it notices is any other entity's box collider sharing one of its
//! layers and overlapping it by more than touching, never its own family's
//! (its parents and children, all the way up and down). Once a tick, before
//! game code, the world says what's inside each zone ([`World::inside`]);
//! the bridge compares that with the last tick's and tells game code who
//! came in and who went out, as events.

use crate::colliders::{BIGGEST, box_area};
use crate::grid::Area;
use crate::world::{EntityId, Transform, World};
use std::collections::BTreeSet;

/// An entity's trigger zone.
#[derive(Debug, Clone, PartialEq)]
pub struct Zone {
    /// Its shape.
    pub shape: ZoneShape,
    /// The layers it notices, one bit each (layer 1 is the lowest bit), as
    /// a collider's.
    pub layers: u16,
    /// Whether it notices other zones too.
    pub zones: bool,
    /// What it does to what's in it, for one that's an area.
    pub area: Option<Box<crate::areas::ZoneArea>>,
}

/// A zone's shape.
#[derive(Debug, Clone, PartialEq)]
pub enum ZoneShape {
    /// A box, `size` units across and up (at the entity's size 1), its
    /// middle `offset` from the entity's place, upright however the entity
    /// is turned.
    Box {
        /// Across and up, in units.
        size: [f32; 2],
        /// Its middle, from the entity's place.
        offset: [f32; 2],
    },
    /// A circle `radius` units across from its middle (at the entity's size
    /// 1), its middle `offset` from the entity's place.
    Circle {
        /// In units.
        radius: f32,
        /// Its middle, from the entity's place.
        offset: [f32; 2],
    },
    /// An outline of points going round, each from the entity's place (at
    /// its size 1), moving, turning, growing and mirroring with it. None
    /// while it has no shape yet (its shape deleted, to draw a new one): it
    /// notices nothing then.
    Freeform {
        /// Three or more that don't cross ([`outline_problem`]), or none.
        points: Vec<[f32; 2]>,
    },
}

impl Default for Zone {
    /// A box two units square, standing on the entity's feet, on layer 1.
    fn default() -> Self {
        Self {
            shape: ZoneShape::Box {
                size: [2.0, 2.0],
                offset: [0.0, 1.0],
            },
            layers: crate::colliders::FIRST_LAYER,
            zones: false,
            area: None,
        }
    }
}

/// The biggest a zone may be, each way, in units: a collider's biggest.
/// A circle's radius is at most half of it, and a freeform point at most
/// this far from its entity.
pub const BIGGEST_ZONE: f32 = BIGGEST;

/// The most points a freeform outline may have.
pub const MOST_ZONE_POINTS: usize = 256;

/// A circle a new circle zone is: one unit across from its middle, which
/// stands a unit above the entity's feet.
pub const NEW_CIRCLE: ZoneShape = ZoneShape::Circle {
    radius: 1.0,
    offset: [0.0, 1.0],
};

/// Where a zone is in the world, for its entity standing at `placed`.
#[derive(Debug, Clone, PartialEq)]
pub enum Placed {
    /// An upright box.
    Box(Area),
    /// A circle's middle and radius.
    Circle([f32; 2], f32),
    /// An outline's points going round; none for no shape.
    Outline(Vec<[f32; 2]>),
}

impl Zone {
    /// Where it is in the world, for its entity standing at `placed`.
    pub fn placed(&self, placed: &Transform) -> Placed {
        match &self.shape {
            ZoneShape::Box { size, offset } => Placed::Box(box_area(placed, *size, *offset)),
            ZoneShape::Circle { radius, offset } => Placed::Circle(
                placed.then(&Transform::at(*offset)).position,
                radius.clamp(0.0, BIGGEST_ZONE / 2.0) * placed.scale.abs(),
            ),
            ZoneShape::Freeform { points } => Placed::Outline(
                points
                    .iter()
                    .map(|p| placed.then(&Transform::at(*p)).position)
                    .collect(),
            ),
        }
    }

    /// The upright box round it in the world, for its entity standing at
    /// `placed`; nothing for a freeform zone with no shape.
    pub fn area(&self, placed: &Transform) -> Option<Area> {
        match self.placed(placed) {
            Placed::Box(area) => Some(area),
            Placed::Circle([x, y], r) => Some([[x - r, y - r], [x + r, y + r]]),
            Placed::Outline(points) => bounds(&points),
        }
    }

    /// Whether it has a shape: a freeform zone whose shape was deleted
    /// hasn't, until one is drawn.
    pub fn has_shape(&self) -> bool {
        !matches!(&self.shape, ZoneShape::Freeform { points } if points.is_empty())
    }
}

/// The upright box round `points`; nothing for none.
pub fn bounds(points: &[[f32; 2]]) -> Option<Area> {
    let first = *points.first()?;
    Some(points.iter().fold([first, first], |[lo, hi], p| {
        [
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        ]
    }))
}

impl Placed {
    /// Whether the upright box `b` overlaps it by more than touching.
    pub fn overlaps(&self, b: &Area) -> bool {
        match self {
            Placed::Box(a) => overlap(a, b),
            Placed::Circle(middle, r) => {
                let nearest = [
                    middle[0].clamp(b[0][0], b[1][0]),
                    middle[1].clamp(b[0][1], b[1][1]),
                ];
                let d = [nearest[0] - middle[0], nearest[1] - middle[1]];
                d[0] * d[0] + d[1] * d[1] < r * r
            }
            Placed::Outline(points) => outline_overlaps(points, b),
        }
    }

    /// It as a shape to compare with others.
    fn real(&self) -> crate::shaped::Real {
        use crate::shaped::Real;
        match self {
            Placed::Box(area) => Real::of_area(area),
            Placed::Circle(middle, radius) => Real::new(&[*middle], *radius),
            Placed::Outline(points) => Real::new(points, 0.0),
        }
    }

    /// Whether the point `p` is inside it.
    pub fn contains(&self, p: [f32; 2]) -> bool {
        match self {
            Placed::Box(a) => {
                a[0][0] <= p[0] && p[0] <= a[1][0] && a[0][1] <= p[1] && p[1] <= a[1][1]
            }
            Placed::Circle(m, r) => {
                let d = [p[0] - m[0], p[1] - m[1]];
                d[0] * d[0] + d[1] * d[1] <= r * r
            }
            Placed::Outline(points) => inside_outline(points, p),
        }
    }
}

/// Whether two boxes overlap by more than touching, both ways.
fn overlap(a: &Area, b: &Area) -> bool {
    a[0][0] < b[1][0] && b[0][0] < a[1][0] && a[0][1] < b[1][1] && b[0][1] < a[1][1]
}

/// Whether `p` is inside the outline `points` (going round, either way),
/// counted by how many edges a line from it to the right crosses.
pub fn inside_outline(points: &[[f32; 2]], p: [f32; 2]) -> bool {
    let n = points.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether the outline `points` overlaps the box `b` by more than touching:
/// an edge passes through the box's inside, or one holds the other
/// (the box's middle inside the outline, or a point of it inside the box).
fn outline_overlaps(points: &[[f32; 2]], b: &Area) -> bool {
    let n = points.len();
    if n < 3 || !bounds(points).is_some_and(|o| overlap(&o, b)) {
        return false;
    }
    let middle = [(b[0][0] + b[1][0]) / 2.0, (b[0][1] + b[1][1]) / 2.0];
    if inside_outline(points, middle) {
        return true;
    }
    (0..n).any(|i| through_inside(points[i], points[(i + 1) % n], b))
}

/// Whether the piece of line from `a` to `b` passes through the inside of
/// the box `area`, not only along its edges (cut to the box, as the
/// Liang–Barsky method does, what's left must have length and a middle
/// strictly inside).
fn through_inside(a: [f32; 2], b: [f32; 2], area: &Area) -> bool {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for axis in 0..2 {
        let (lo, hi) = (area[0][axis], area[1][axis]);
        if d[axis] == 0.0 {
            if a[axis] <= lo || a[axis] >= hi {
                return false;
            }
            continue;
        }
        let (mut near, mut far) = ((lo - a[axis]) / d[axis], (hi - a[axis]) / d[axis]);
        if near > far {
            std::mem::swap(&mut near, &mut far);
        }
        t0 = t0.max(near);
        t1 = t1.min(far);
        if t0 >= t1 {
            return false;
        }
    }
    let t = (t0 + t1) / 2.0;
    let m = [a[0] + d[0] * t, a[1] + d[1] * t];
    area[0][0] < m[0] && m[0] < area[1][0] && area[0][1] < m[1] && m[1] < area[1][1]
}

/// What's wrong with a freeform outline, in words, or nothing when it can
/// be one: at least three points and at most [`MOST_ZONE_POINTS`], each a
/// number no further than [`BIGGEST_ZONE`], none in the same place as the
/// next, no two edges crossing or touching (but neighbours, at their
/// shared point), and not all on one line. None at all is fine: no shape.
pub fn outline_problem(points: &[[f32; 2]]) -> Option<String> {
    let n = points.len();
    if n == 0 {
        return None;
    }
    if n < 3 {
        return Some("a shape needs at least 3 points".to_string());
    }
    if n > MOST_ZONE_POINTS {
        return Some(format!("a shape has at most {MOST_ZONE_POINTS} points"));
    }
    if points
        .iter()
        .flatten()
        .any(|v| !v.is_finite() || v.abs() > BIGGEST_ZONE)
    {
        return Some(format!(
            "a shape's points are at most {BIGGEST_ZONE} units from its entity"
        ));
    }
    for i in 0..n {
        if points[i] == points[(i + 1) % n] {
            return Some(format!(
                "points {} and {} are in the same place",
                i + 1,
                (i + 1) % n + 1
            ));
        }
    }
    let (a, b) = (points[0], points[1]);
    if points.iter().all(|c| side(a, b, *c) == 0.0) {
        return Some("a shape's points can't all be on one line".to_string());
    }
    for i in 0..n {
        for j in i + 1..n {
            let next = j == i + 1 || (i == 0 && j == n - 1);
            let (a, b) = (points[i], points[(i + 1) % n]);
            let (c, d) = (points[j], points[(j + 1) % n]);
            if if next {
                folds_back(a, b, c, d)
            } else {
                meet(a, b, c, d)
            } {
                return Some(format!(
                    "the edge from point {} crosses the edge from point {}",
                    i + 1,
                    j + 1
                ));
            }
        }
    }
    None
}

/// What's wrong with adding `next` to an outline still being drawn, its
/// points `so_far` in order, in words, or nothing when it can be added: at
/// most [`MOST_ZONE_POINTS`] points, not in the same place as the last,
/// and its edge from the last point not crossing or touching an edge
/// before it (but the last, at their shared point).
pub fn next_point_problem(so_far: &[[f32; 2]], next: [f32; 2]) -> Option<String> {
    if so_far.len() >= MOST_ZONE_POINTS {
        return Some(format!(
            "a shape has at most {MOST_ZONE_POINTS} points: click the first point to close it"
        ));
    }
    let &last = so_far.last()?;
    if last == next {
        return Some("that's where the last point is".to_string());
    }
    let n = so_far.len();
    for i in 0..n.saturating_sub(1) {
        let (a, b) = (so_far[i], so_far[i + 1]);
        let hit = if i + 2 == n {
            folds_back(a, b, last, next)
        } else {
            meet(a, b, last, next)
        };
        if hit {
            return Some(format!(
                "that edge would cross the edge from point {}: a shape never crosses itself",
                i + 1
            ));
        }
    }
    None
}

/// Which side of the line from `a` to `b` the point `c` is: above 0 on the
/// left, below on the right, 0 on it.
fn side(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Whether `c`, on the line through `a` and `b`, is on the piece between.
fn between(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    c[0] >= a[0].min(b[0])
        && c[0] <= a[0].max(b[0])
        && c[1] >= a[1].min(b[1])
        && c[1] <= a[1].max(b[1])
}

/// Whether the pieces of line `a`–`b` and `c`–`d` cross or touch.
fn meet(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    let (d1, d2) = (side(c, d, a), side(c, d, b));
    let (d3, d4) = (side(a, b, c), side(a, b, d));
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    (d1 == 0.0 && between(c, d, a))
        || (d2 == 0.0 && between(c, d, b))
        || (d3 == 0.0 && between(a, b, c))
        || (d4 == 0.0 && between(a, b, d))
}

/// Whether two neighbouring edges, `a`–`b` and `c`–`d`, sharing a point,
/// fold back over each other: lying along one line, overlapping.
fn folds_back(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    // The point they don't share, on the other's line and piece.
    let (shared, own_ab, own_cd) = if b == c {
        (b, a, d)
    } else if a == d {
        (a, b, c)
    } else {
        return meet(a, b, c, d);
    };
    (side(shared, own_ab, own_cd) == 0.0 && between(shared, own_ab, own_cd))
        || (side(shared, own_cd, own_ab) == 0.0 && between(shared, own_cd, own_ab))
}

impl World {
    /// What's inside each zone now, as (zone, what's inside) pairs, in the
    /// order of the zones' numbers, then of what's inside. Something
    /// inside is another entity's collider (not tiles or a line) sharing one of the zone's
    /// layers and overlapping its shape by more than touching, never the
    /// zone's own family; or another zone, for one that notices zones. Found through the grid of colliders, so each
    /// zone costs what's around it. A tile map's cells are measured at
    /// `per_unit` pixels a unit (they never count, but the grid is shared).
    ///
    /// In a 3D level, what may move and is partly in an area's room is inside
    /// that area.
    pub fn inside(&mut self, per_unit: f32) -> BTreeSet<(EntityId, EntityId)> {
        let zones: Vec<(EntityId, Placed, Area, u16, bool)> = self
            .having(crate::kinds::Kind::Zone)
            .into_iter()
            .filter_map(|id| {
                let zone = self.get(id)?.zone.as_ref()?;
                let placed = self.world_transform(id)?;
                let area = zone.area(&placed)?;
                Some((id, zone.placed(&placed), area, zone.layers, zone.zones))
            })
            .collect();
        let areas: Vec<Area> = zones.iter().map(|(_, _, area, ..)| *area).collect();
        let mut found = Vec::new();
        self.boxes_in_each(&areas, per_unit, &mut found);
        // Gathered as they come, then put in order once.
        let mut inside: Vec<(EntityId, EntityId)> = found
            .into_iter()
            .filter_map(|(n, who, area, real, theirs)| {
                let (zone, shape, _, layers, _) = &zones[n];
                if theirs & layers == 0 || self.is_family(*zone, who) {
                    return None;
                }
                let within = match real {
                    Some(real) => shape.real().overlaps(&real),
                    None => shape.overlaps(&area),
                };
                within.then_some((*zone, who))
            })
            .collect();
        for (id, shape, area, layers, notices) in &zones {
            let others = zones.iter().filter(|(other, _, at, theirs, _)| {
                *notices && other != id && theirs & layers != 0 && overlap(area, at)
            });
            for (other, theirs, ..) in others {
                if !self.is_family(*id, *other) && shape.real().overlaps(&theirs.real()) {
                    inside.push((*id, *other));
                }
            }
        }
        inside.extend(self.inside3());
        inside.sort_unstable();
        inside.dedup();
        let inside: BTreeSet<(EntityId, EntityId)> = inside.into_iter().collect();
        inside
    }
}
