//! What bodies are made of: round things, pills, boxes and outlines drawn
//! point to point, and ground made of lines. Each is turned into one or
//! more bits, a bit being up to eight corners with a round edge round them,
//! which is all the rest of physics knows.

use crate::cutting;
use crate::maths::{Bounds, Turn, V2, angle_of, least, most, v2};

/// The most corners a bit has.
pub const MOST_CORNERS: usize = 8;

/// The most points an outline or a line may have.
pub const MOST_POINTS: usize = 1_000;

/// Closer than this counts as touching, in units.
pub const SLOP: f32 = 0.005;

/// A shape, its points measured from its body's place.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A circle.
    Round {
        /// Its middle.
        at: V2,
        /// How far it reaches.
        radius: f32,
    },
    /// Everything within `radius` of the line from `from` to `to`.
    Pill {
        /// One end's middle.
        from: V2,
        /// The other's.
        to: V2,
        /// How thick, from the line out.
        radius: f32,
    },
    /// A box.
    Box {
        /// Its middle.
        at: V2,
        /// Across and up.
        size: V2,
        /// How far it's turned, in radians.
        angle: f32,
        /// How round its corners are, taken from its size.
        rounded: f32,
    },
    /// Everything inside an outline, whichever way round it's drawn and
    /// however it bends, but never crossing itself, with any holes cut out.
    Outline {
        /// Its corners in order.
        points: Vec<V2>,
        /// The outlines of its holes.
        holes: Vec<Vec<V2>>,
    },
    /// Ground drawn from point to point: thin, with no inside.
    Line {
        /// Its points in order.
        points: Vec<V2>,
        /// The last point joins the first.
        closed: bool,
        /// Solid from both sides. If not, only from its right as it's walked
        /// along from the first point: the outside of an outline drawn
        /// anticlockwise.
        both_sides: bool,
    },
    /// Ground traced from something bigger: each piece solid from its right,
    /// as it goes from its first point to its second.
    Ground(Vec<GroundPiece>),
}

/// A piece of ground, and what it joins, which may be another shape's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundPiece {
    /// Its first point.
    pub from: V2,
    /// Its second.
    pub to: V2,
    /// The point before its first, if the ground goes on there.
    pub before: Option<V2>,
    /// The point after its second.
    pub after: Option<V2>,
}

/// Why a shape can't be made, in words that say how to mend it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfit(pub String);

impl Unfit {
    pub(crate) fn new(words: &str) -> Self {
        Self(words.to_string())
    }
}

impl std::fmt::Display for Unfit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Up to eight corners, anticlockwise, and everything within `radius` of
/// what they go round: one corner is a circle, two a pill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bit {
    pub(crate) points: [V2; MOST_CORNERS],
    /// The way out of the side from each corner to the next.
    pub(crate) outs: [V2; MOST_CORNERS],
    pub(crate) count: u8,
    /// One for each side that's only a cut inside a bigger shape.
    pub(crate) inside: u8,
    pub(crate) radius: f32,
    /// For a piece of a line: what it joins.
    pub(crate) line: Option<Joins>,
}

/// What a piece of a line joins at each end, so nothing trips where two
/// pieces meet.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Joins {
    /// The point before its first.
    pub(crate) before: Option<V2>,
    /// The point after its last.
    pub(crate) after: Option<V2>,
    /// Solid from both sides.
    pub(crate) both_sides: bool,
}

impl Bit {
    /// A circle.
    pub fn round(at: V2, radius: f32) -> Self {
        Self::from_points(&[at], radius)
    }

    /// The bit with these corners (up to eight), anticlockwise, each bending
    /// outwards.
    pub fn plain(points: &[V2]) -> Self {
        Self::from_points(points, 0.0)
    }

    /// The bit with these corners, anticlockwise, each bending outwards.
    pub(crate) fn from_points(points: &[V2], radius: f32) -> Self {
        let mut bit = Self {
            points: [V2::ZERO; MOST_CORNERS],
            outs: [V2::ZERO; MOST_CORNERS],
            count: points.len().clamp(1, MOST_CORNERS) as u8,
            inside: 0,
            radius,
            line: None,
        };
        for (to, from) in bit.points.iter_mut().zip(points) {
            *to = *from;
        }
        let count = usize::from(bit.count);
        if count > 1 {
            for n in 0..count {
                let side = bit.points[(n + 1) % count] - bit.points[n];
                bit.outs[n] = side.right().direction().0;
            }
        }
        bit
    }

    /// The piece of a line from `a` to `b`.
    pub(crate) fn piece(a: V2, b: V2, joins: Joins) -> Self {
        Self {
            line: Some(joins),
            ..Self::from_points(&[a, b], 0.0)
        }
    }

    /// Its corners.
    pub fn corners(&self) -> &[V2] {
        &self.points[..usize::from(self.count)]
    }

    /// How round its edge is.
    pub fn radius(&self) -> f32 {
        self.radius
    }

    /// Whether it's a piece of a line.
    pub fn is_line(&self) -> bool {
        self.line.is_some()
    }

    /// It with everything within `more` of it too.
    pub fn rounder(mut self, more: f32) -> Self {
        self.radius += more;
        self
    }

    /// It moved by `by` after turning by `turn`.
    pub(crate) fn placed(&self, by: V2, turn: Turn) -> Bit {
        let mut bit = *self;
        for p in &mut bit.points[..usize::from(self.count)] {
            *p = turn.turn(*p) + by;
        }
        for out in &mut bit.outs[..usize::from(self.count)] {
            *out = turn.turn(*out);
        }
        if let Some(joins) = &mut bit.line {
            joins.before = joins.before.map(|p| turn.turn(p) + by);
            joins.after = joins.after.map(|p| turn.turn(p) + by);
        }
        bit
    }

    /// The upright box round it, moved by `by` after turning by `turn`.
    pub(crate) fn bounds(&self, by: V2, turn: Turn) -> Bounds {
        let mut corners = self.corners().iter().map(|p| turn.turn(*p) + by);
        let first = corners.next().unwrap_or(by);
        corners
            .fold(Bounds::new(first, first), |b, p| {
                Bounds::new(b.low.least(p), b.high.most(p))
            })
            .grown(self.radius)
    }

    /// The middle of its corners.
    pub(crate) fn middle(&self) -> V2 {
        let sum = self.corners().iter().fold(V2::ZERO, |sum, p| sum + *p);
        sum * (1.0 / f32::from(self.count))
    }

    /// The corner farthest along `way`.
    pub(crate) fn farthest(&self, way: V2) -> usize {
        let mut best = 0;
        let mut most = f32::NEG_INFINITY;
        for (n, p) in self.corners().iter().enumerate() {
            let along = p.dot(way);
            if along > most {
                (best, most) = (n, along);
            }
        }
        best
    }

    /// How thin it is, from its middle to its nearest side: what a fast
    /// thing could skip past.
    pub(crate) fn thinness(&self) -> f32 {
        let middle = self.middle();
        let mut thin = f32::INFINITY;
        for (p, out) in self.corners().iter().zip(&self.outs) {
            thin = least(thin, (*p - middle).dot(*out));
        }
        if self.count == 1 {
            self.radius
        } else {
            most(thin, 0.0) + self.radius
        }
    }
}

/// How heavy something is, where its middle is, and how hard it is to
/// turn about that, for a weight of 1 a square unit.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bulk {
    /// Its area.
    pub area: f32,
    /// Its centre of weight.
    pub middle: V2,
    /// How hard it is to turn about its middle.
    pub turning: f32,
}

impl Bulk {
    /// Both together.
    pub(crate) fn with(self, other: Bulk) -> Bulk {
        let area = self.area + other.area;
        if area <= 0.0 {
            return Bulk::default();
        }
        let middle = (self.middle * self.area + other.middle * other.area) * (1.0 / area);
        let moved = |b: Bulk| b.turning + b.area * (b.middle - middle).length_squared();
        Bulk {
            area,
            middle,
            turning: moved(self) + moved(other),
        }
    }
}

/// The bulk inside corners running anticlockwise.
pub(crate) fn bulk_inside(points: &[V2]) -> Bulk {
    let Some(from) = points.first().copied() else {
        return Bulk::default();
    };
    let (mut area, mut middle, mut turning) = (0.0, V2::ZERO, 0.0);
    for n in 0..points.len() {
        let a = points[n] - from;
        let b = points[(n + 1) % points.len()] - from;
        let d = a.cross(b);
        area += d * 0.5;
        middle += (a + b) * (d / 6.0);
        turning += d / 12.0 * (a.dot(a) + a.dot(b) + b.dot(b));
    }
    if area <= 1.0e-12 {
        return Bulk::default();
    }
    let middle = middle * (1.0 / area);
    Bulk {
        area,
        middle: from + middle,
        turning: most(turning - area * middle.length_squared(), 0.0),
    }
}

const PI: f32 = std::f32::consts::PI;

fn bulk_round(at: V2, radius: f32) -> Bulk {
    let area = PI * radius * radius;
    Bulk {
        area,
        middle: at,
        turning: area * radius * radius * 0.5,
    }
}

/// How big a bit is, in square units: nothing for a line's.
pub fn area_of(bit: &Bit) -> f32 {
    if bit.is_line() {
        0.0
    } else {
        bulk_of(bit).area
    }
}

/// The bulk of a bit: its corners' inside, its round edge along each side,
/// and a slice of a circle at each corner, which make one circle between
/// them.
pub(crate) fn bulk_of(bit: &Bit) -> Bulk {
    let (points, r) = (bit.corners(), bit.radius);
    if points.len() == 1 {
        return bulk_round(points[0], r);
    }
    let mut bulk = bulk_inside(points);
    if r <= 0.0 {
        return bulk;
    }
    for n in 0..points.len() {
        let (a, b) = (points[n], points[(n + 1) % points.len()]);
        let out = bit.outs[n];
        bulk = bulk.with(bulk_inside(&[a, a + out * r, b + out * r, b]));
        // The slice between the side before and this one.
        let before = bit.outs[(n + points.len() - 1) % points.len()];
        let half = angle_of(before.cross(out), before.dot(out)) * 0.5;
        let half = if points.len() == 2 { PI * 0.5 } else { half };
        if half > 1.0e-4 {
            let way = Turn::by(half).turn(before);
            let (sine, _) = crate::maths::sine_and_cosine(f64::from(half));
            let area = half * r * r;
            let reach = 2.0 * r * sine as f32 / (3.0 * half);
            bulk = bulk.with(Bulk {
                area,
                middle: a + way * reach,
                turning: area * (r * r * 0.5 - reach * reach),
            });
        }
    }
    bulk
}

/// How far from its body's place a shape's point may be, in units.
pub const FARTHEST_POINT: f32 = 100_000.0;

impl Shape {
    /// An upright box round its body's place.
    pub fn boxed(size: V2) -> Self {
        Shape::Box {
            at: V2::ZERO,
            size,
            angle: 0.0,
            rounded: 0.0,
        }
    }

    /// An outline with no holes.
    pub fn outline(points: &[V2]) -> Self {
        Shape::Outline {
            points: points.to_vec(),
            holes: Vec::new(),
        }
    }

    /// The bits it's made of.
    pub fn bits(&self) -> Result<Vec<Bit>, Unfit> {
        let fits =
            |p: V2| p.is_finite() && p.x.abs() <= FARTHEST_POINT && p.y.abs() <= FARTHEST_POINT;
        let far = || Err(Unfit::new("A point is too far from the shape's own place."));
        match self {
            Shape::Round { at, radius } => {
                if !fits(*at) || !fits(v2(*radius, 0.0)) {
                    return far();
                }
                if *radius < SLOP {
                    return Err(Unfit::new("The circle is too small: make it bigger."));
                }
                Ok(vec![Bit::round(*at, *radius)])
            }
            Shape::Pill { from, to, radius } => {
                if !fits(*from) || !fits(*to) || !fits(v2(*radius, 0.0)) {
                    return far();
                }
                if *radius < SLOP {
                    return Err(Unfit::new("The pill is too thin: make it thicker."));
                }
                if (*to - *from).length() < SLOP {
                    return Ok(vec![Bit::round((*from + *to) * 0.5, *radius)]);
                }
                Ok(vec![Bit::from_points(&[*from, *to], *radius)])
            }
            Shape::Box {
                at,
                size,
                angle,
                rounded,
            } => {
                if !fits(*at) || !fits(*size) || !angle.is_finite() || !rounded.is_finite() {
                    return far();
                }
                if size.x < 2.0 * SLOP || size.y < 2.0 * SLOP {
                    return Err(Unfit::new("The box is too thin: make it bigger."));
                }
                let short = least(size.x, size.y) * 0.5;
                let round = crate::maths::within(*rounded, 0.0, short);
                let half = *size * 0.5 - v2(round, round);
                let turn = Turn::by(*angle);
                let corner = |x: f32, y: f32| *at + turn.turn(v2(x * half.x, y * half.y));
                // Rounded all the way, it's a pill or a circle.
                let (flat, thin) = (half.y < SLOP, half.x < SLOP);
                if round > 0.0 && flat && thin {
                    return Ok(vec![Bit::round(*at, short)]);
                }
                if round > 0.0 && flat {
                    let ends = [corner(-1.0, 0.0), corner(1.0, 0.0)];
                    return Ok(vec![Bit::from_points(&ends, short)]);
                }
                if round > 0.0 && thin {
                    let ends = [corner(0.0, -1.0), corner(0.0, 1.0)];
                    return Ok(vec![Bit::from_points(&ends, short)]);
                }
                let corners = [
                    corner(-1.0, -1.0),
                    corner(1.0, -1.0),
                    corner(1.0, 1.0),
                    corner(-1.0, 1.0),
                ];
                Ok(vec![Bit::from_points(&corners, round)])
            }
            Shape::Outline { points, holes } => {
                if !points
                    .iter()
                    .chain(holes.iter().flatten())
                    .all(|p| fits(*p))
                {
                    return far();
                }
                cutting::cut(points, holes)
            }
            Shape::Line {
                points,
                closed,
                both_sides,
            } => {
                if !points.iter().all(|p| fits(*p)) {
                    return far();
                }
                line_bits(points, *closed, *both_sides)
            }
            Shape::Ground(pieces) => Ok(pieces
                .iter()
                .filter(|p| fits(p.from) && fits(p.to))
                .map(|p| {
                    let joins = Joins {
                        before: p.before,
                        after: p.after,
                        both_sides: false,
                    };
                    Bit::piece(p.from, p.to, joins)
                })
                .collect()),
        }
    }

    /// How heavy it is a square unit, and where: nothing for a line.
    pub fn bulk(&self) -> Bulk {
        self.bits()
            .map(|bits| {
                bits.iter()
                    .fold(Bulk::default(), |all, b| all.with(bulk_of(b)))
            })
            .unwrap_or_default()
    }
}

/// A line's pieces, each knowing the points beyond its ends.
fn line_bits(points: &[V2], closed: bool, both_sides: bool) -> Result<Vec<Bit>, Unfit> {
    if points.len() > MOST_POINTS {
        return Err(Unfit(format!(
            "The line has more than {MOST_POINTS} points: draw it with fewer, or as two."
        )));
    }
    let mut kept: Vec<V2> = Vec::with_capacity(points.len());
    for p in points {
        if kept.last().is_none_or(|last| (*p - *last).length() >= SLOP) {
            kept.push(*p);
        }
    }
    if closed && kept.len() > 1 && (kept[0] - kept[kept.len() - 1]).length() < SLOP {
        kept.pop();
    }
    if kept.len() < if closed { 3 } else { 2 } {
        return Err(Unfit::new("The line needs more points."));
    }
    let count = kept.len();
    let pieces = if closed { count } else { count - 1 };
    Ok((0..pieces)
        .map(|n| {
            let before = (closed || n > 0).then(|| kept[(n + count - 1) % count]);
            let after = (closed || n + 2 < count).then(|| kept[(n + 2) % count]);
            let joins = Joins {
                before,
                after,
                both_sides,
            };
            Bit::piece(kept[n], kept[(n + 1) % count], joins)
        })
        .collect())
}
