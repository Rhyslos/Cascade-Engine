//! How far apart two bits are, and what one meets as it moves: straight,
//! worked out exactly, or turning too, by steps never too long.

use crate::maths::{Bounds, Turn, V2, least, most, v2};
use crate::shapes::{Bit, MOST_CORNERS, SLOP};

/// How far apart two bits are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Apart {
    /// How far, round edges and all: under 0 when they overlap.
    pub far: f32,
    /// The way from the first to the second.
    pub way: V2,
    /// The nearest place on the first.
    pub on_a: V2,
    /// The nearest place on the second.
    pub on_b: V2,
}

/// The nearest `p` comes to the line from `a` to `b`.
pub fn nearest_on(a: V2, b: V2, p: V2) -> V2 {
    let along = b - a;
    let long = along.length_squared();
    if long <= 0.0 {
        return a;
    }
    a + along * crate::maths::within((p - a).dot(along) / long, 0.0, 1.0)
}

/// The side of `a` that `b` is farthest out from: how far, and its way out.
fn farthest_side(a: &Bit, b: &Bit) -> Option<(f32, V2)> {
    if a.count < 2 {
        return None;
    }
    let mut best: Option<(f32, V2)> = None;
    for (corner, out) in a.corners().iter().zip(&a.outs) {
        let far = b
            .corners()
            .iter()
            .fold(f32::INFINITY, |far, p| least(far, out.dot(*p - *corner)));
        if best.is_none_or(|(most, _)| far > most) {
            best = Some((far, *out));
        }
    }
    best
}

/// How far apart `a` and `b` are, both seen from the same place.
pub fn apart(a: &Bit, b: &Bit) -> Apart {
    let (from_a, from_b) = (farthest_side(a, b), farthest_side(b, a));
    let reach = a.radius + b.radius;
    let deepest = |s: Option<(f32, V2)>| s.map_or(f32::NEG_INFINITY, |(far, _)| far);
    let made = |far: f32, way: V2, p: V2, q: V2| Apart {
        far: far - reach,
        way,
        on_a: p + way * a.radius,
        on_b: q - way * b.radius,
    };
    if a.count > 2 || b.count > 2 {
        // Two solid things overlapping: out by the shortest way.
        let (far_a, far_b) = (deepest(from_a), deepest(from_b));
        if far_a <= 0.0 && far_b <= 0.0 {
            return match (from_a, from_b) {
                (Some((far, way)), _) if far_a >= far_b => {
                    let q = b.points[b.farthest(-way)];
                    made(far, way, q - way * far, q)
                }
                (_, Some((far, out))) => {
                    let p = a.points[a.farthest(-out)];
                    made(far, -out, p, p - out * far)
                }
                _ => made(0.0, v2(0.0, 1.0), a.points[0], b.points[0]),
            };
        }
    } else if let Some(found) = crossed(a, b) {
        return found;
    }
    // Apart: a corner of one and a side of the other, or two corners.
    let mut best = (f32::INFINITY, a.points[0], b.points[0]);
    let mut nearer = |p: V2, q: V2| {
        let far = (q - p).length_squared();
        if far < best.0 {
            best = (far, p, q);
        }
    };
    let sides = |bit: &Bit| -> ([(V2, V2); MOST_CORNERS], usize) {
        let count = usize::from(bit.count);
        let mut all = [(bit.points[0], bit.points[0]); MOST_CORNERS];
        for (n, side) in all[..count].iter_mut().enumerate() {
            *side = (bit.points[n], bit.points[(n + 1) % count]);
        }
        (all, if count == 2 { 1 } else { count })
    };
    let ((sides_a, count_a), (sides_b, count_b)) = (sides(a), sides(b));
    for q in b.corners() {
        for (c, d) in &sides_a[..count_a] {
            nearer(nearest_on(*c, *d, *q), *q);
        }
    }
    for p in a.corners() {
        for (c, d) in &sides_b[..count_b] {
            nearer(*p, nearest_on(*c, *d, *p));
        }
    }
    let (_, p, q) = best;
    let (way, far) = (q - p).direction();
    let way = if far > 1.0e-6 {
        way
    } else {
        match (from_a, from_b) {
            (Some((_, out)), _) => out,
            (_, Some((_, out))) => -out,
            _ => v2(0.0, 1.0),
        }
    };
    made(far, way, p, q)
}

/// Two pills whose middles' lines cross: out by the shortest way.
fn crossed(a: &Bit, b: &Bit) -> Option<Apart> {
    if a.count != 2 || b.count != 2 {
        return None;
    }
    let (p, q, c, d) = (a.points[0], a.points[1], b.points[0], b.points[1]);
    let side = |a: V2, b: V2, p: V2| (b - a).cross(p - a);
    let over = side(p, q, c) * side(p, q, d) < 0.0 && side(c, d, p) * side(c, d, q) < 0.0;
    if !over {
        return None;
    }
    let ((far_a, out_a), (far_b, out_b)) = (farthest_side(a, b)?, farthest_side(b, a)?);
    let reach = a.radius + b.radius;
    let (far, way, on, off) = if far_a >= far_b {
        let end = b.points[b.farthest(-out_a)];
        (far_a, out_a, end - out_a * far_a, end)
    } else {
        let end = a.points[a.farthest(-out_b)];
        (far_b, -out_b, end, end - out_b * far_b)
    };
    Some(Apart {
        far: far - reach,
        way,
        on_a: on + way * a.radius,
        on_b: off - way * b.radius,
    })
}

/// What something moving meets first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Met {
    /// How much of the way it went, from 0 to 1.
    pub part: f32,
    /// Where they touch.
    pub at: V2,
    /// The way out of what was met.
    pub out: V2,
}

/// Up to sixteen corners: two bits' corners put together.
struct Sum {
    points: [V2; 2 * MOST_CORNERS],
    count: usize,
}

/// `a` grown by `b` turned about: what `b`'s place can't be in without the
/// two overlapping.
fn sum(a: &Bit, b: &Bit) -> Sum {
    let mut sum = Sum {
        points: [V2::ZERO; 2 * MOST_CORNERS],
        count: 0,
    };
    let (n, m) = (usize::from(a.count), usize::from(b.count));
    let lowest = |points: &mut dyn Iterator<Item = V2>| {
        let mut best = (0, v2(f32::INFINITY, f32::INFINITY));
        for (n, p) in points.enumerate() {
            if p.y < best.1.y || (p.y == best.1.y && p.x < best.1.x) {
                best = (n, p);
            }
        }
        best.0
    };
    let (i0, j0) = (
        lowest(&mut a.corners().iter().copied()),
        lowest(&mut b.corners().iter().map(|p| -*p)),
    );
    let (mut i, mut j) = (0, 0);
    let side = |bit: &Bit, at: usize, count: usize, sign: f32| {
        (bit.points[(at + 1) % count] - bit.points[at % count]) * sign
    };
    while (i < n || j < m) && sum.count < sum.points.len() {
        sum.points[sum.count] = a.points[(i0 + i) % n] - b.points[(j0 + j) % m];
        sum.count += 1;
        if n == 1 && m == 1 {
            break;
        }
        if i >= n || n == 1 {
            j += 1;
            if m == 1 || j >= m && (n == 1 || i >= n) {
                break;
            }
            continue;
        }
        if j >= m || m == 1 {
            i += 1;
            if i >= n && (m == 1 || j >= m) {
                break;
            }
            continue;
        }
        let turn = side(a, i0 + i, n, 1.0).cross(side(b, j0 + j, m, -1.0));
        if turn >= 0.0 {
            i += 1;
        }
        if turn <= 0.0 {
            j += 1;
        }
    }
    sum
}

/// How far along `by` (0 to 1) a point starting at `from` meets a circle
/// round `at`.
fn meet_round(from: V2, by: V2, at: V2, radius: f32) -> Option<f32> {
    let to = from - at;
    let (a, b, c) = (by.dot(by), to.dot(by), to.dot(to) - radius * radius);
    if c <= 0.0 || b >= 0.0 || a <= 0.0 {
        return None;
    }
    let inside = b * b - a * c;
    if inside < 0.0 {
        return None;
    }
    let part = c / (inside.sqrt() - b);
    (part <= 1.0).then_some(part)
}

/// What `b` meets of `a` as it moves by `by` without turning: nothing if
/// they overlap already, or never meet.
pub fn cast(a: &Bit, b: &Bit, by: V2) -> Option<Met> {
    if a.line.is_none() && b.line.is_some() {
        // As if the first moved the other way.
        let met = cast(b, a, -by)?;
        return Some(Met {
            part: met.part,
            at: met.at + by * met.part,
            out: -met.out,
        });
    }
    let radius = a.radius + b.radius;
    let sum = sum(a, b);
    let corners = &sum.points[..sum.count];
    let mut first: Option<(f32, V2)> = None;
    let mut sooner = |part: f32, out: V2| {
        if first.is_none_or(|(f, _)| part < f) {
            first = Some((part, out));
        }
    };
    let count = corners.len();
    let from = V2::ZERO;
    let mut inside = count > 2;
    let mut over = false;
    if count > 1 {
        for n in 0..count {
            let (p, q) = (corners[n], corners[(n + 1) % count]);
            let (along, long) = (q - p).direction();
            if long <= 0.0 {
                continue;
            }
            let out = along.right();
            let far = (from - p).dot(out) - radius;
            if far > -radius {
                inside = false;
            }
            if (from - nearest_on(p, q, from)).length() < radius {
                over = true;
            }
            let closing = -by.dot(out);
            if far < 0.0 || closing <= 0.0 || far > closing {
                continue;
            }
            let part = far / closing;
            let at = (from + by * part - p).dot(along);
            if (0.0..=long).contains(&at) {
                sooner(part, out);
            }
        }
    }
    if radius > 0.0 {
        for p in corners {
            over |= (from - *p).length_squared() < radius * radius;
            if let Some(part) = meet_round(from, by, *p, radius) {
                sooner(part, (from + by * part - *p).direction().0);
            }
        }
    }
    if inside || over {
        return None;
    }
    let (part, out) = first?;
    let moved = b.placed(by * part, Turn::NONE);
    let gone = apart(a, &moved);
    Some(Met {
        part,
        at: (gone.on_a + gone.on_b) * 0.5,
        out,
    })
}

/// How something moves through a tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Path {
    /// Its middle at the start.
    pub(crate) from: V2,
    /// How far its middle goes.
    pub(crate) by: V2,
    /// How it's turned at the start.
    pub(crate) turn: Turn,
    /// How far it turns, in radians.
    pub(crate) spin: f32,
    /// Its middle, from its own place.
    pub(crate) middle: V2,
}

impl Path {
    /// `bit` as it is `part` of the way along.
    pub(crate) fn at(&self, bit: &Bit, part: f32) -> Bit {
        let turn = self.turn.turned(self.spin * part);
        bit.placed(self.from + self.by * part - turn.turn(self.middle), turn)
    }
}

/// How much of its way `b` goes along `path` before it comes within half
/// a [`SLOP`] of `a`, which stands still: nothing if it never does, or
/// starts there.
pub(crate) fn first_touch(a: &Bit, b: &Bit, path: &Path) -> Option<f32> {
    let reach = b
        .corners()
        .iter()
        .fold(0.0, |far, p| most(far, (*p - path.middle).length()));
    let turning = path.spin.abs() * reach;
    let mut part = 0.0;
    for step in 0..32 {
        let gap = apart(a, &path.at(b, part));
        if gap.far < SLOP {
            return (step > 0).then_some(part);
        }
        let closing = turning - path.by.dot(gap.way);
        if closing <= 0.0 {
            return None;
        }
        part += (gap.far - 0.5 * SLOP) / closing;
        if part >= 1.0 {
            return None;
        }
    }
    Some(part)
}

/// Whether `p` is in `bit`, its edge counted.
pub fn holds(bit: &Bit, p: V2) -> bool {
    apart(bit, &Bit::round(p, 0.0)).far <= 0.0
}

/// The box round everything `bit` passes through along `by`.
pub fn swept_bounds(bit: &Bit, by: V2) -> Bounds {
    bit.bounds(V2::ZERO, Turn::NONE).swept(by)
}
