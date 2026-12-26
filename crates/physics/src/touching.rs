//! Where two bits touch, or are about to: which way, and at up to two
//! points, each with a name that stays the same from tick to tick.

use crate::maths::{V2, least, most};
use crate::reaching::apart;
use crate::shapes::{Bit, SLOP};

/// How far apart two things may be and still be told of, so what's about
/// to touch is met before it does.
pub(crate) const MARGIN: f32 = 4.0 * SLOP;

/// One point where two bits touch.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Point {
    /// Where on the first's corners and sides, its round edge left out.
    pub(crate) on_a: V2,
    /// Where on the second's.
    pub(crate) on_b: V2,
    /// How far apart they are there, round edges and all: under 0 when
    /// they overlap.
    pub(crate) gap: f32,
    /// Its name.
    pub(crate) name: u32,
}

/// Where two bits touch.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Touch {
    /// The way from the first to the second.
    pub(crate) way: V2,
    points: [Point; 2],
    count: u8,
}

impl Touch {
    pub(crate) const NONE: Touch = Touch {
        way: V2::ZERO,
        points: [Point {
            on_a: V2::ZERO,
            on_b: V2::ZERO,
            gap: 0.0,
            name: 0,
        }; 2],
        count: 0,
    };

    pub(crate) fn points(&self) -> &[Point] {
        &self.points[..usize::from(self.count)]
    }

    pub(crate) fn is_none(&self) -> bool {
        self.count == 0
    }

    fn add(&mut self, point: Point) {
        if let Some(room) = self.points.get_mut(usize::from(self.count)) {
            *room = point;
            self.count += 1;
        }
    }

    fn one(way: V2, point: Point) -> Self {
        let mut touch = Touch { way, ..Touch::NONE };
        touch.add(point);
        touch
    }

    /// The same touch before the second went `by`, which brought it there.
    pub(crate) fn seen_before(mut self, by: V2) -> Self {
        for p in &mut self.points[..usize::from(self.count)] {
            p.on_b -= by;
            p.gap -= by.dot(self.way);
        }
        self
    }

    /// The same touch from the second's side.
    fn other_way(mut self) -> Self {
        self.way = -self.way;
        for p in &mut self.points {
            std::mem::swap(&mut p.on_a, &mut p.on_b);
        }
        self
    }

    /// The deepest of its points' gaps.
    #[cfg(test)]
    pub(crate) fn deepest(&self) -> f32 {
        self.points()
            .iter()
            .fold(f32::INFINITY, |d, p| least(d, p.gap))
    }
}

/// Where `a` and `b`, both seen from the same place, touch.
pub(crate) fn touch(a: &Bit, b: &Bit, margin: f32) -> Touch {
    match (a.line.is_some(), b.line.is_some()) {
        (true, true) => Touch::NONE,
        (true, false) => touch_line(a, b, margin),
        (false, true) => touch_line(b, a, margin).other_way(),
        (false, false) => touch_solid(a, b, margin),
    }
}

fn touch_solid(a: &Bit, b: &Bit, margin: f32) -> Touch {
    match (a.count, b.count) {
        (1, 1) => touch_rounds(a, b, margin),
        (_, 1) => touch_round(a, b, margin),
        (1, _) => touch_round(b, a, margin).other_way(),
        _ => touch_sides(a, b, margin),
    }
}

fn touch_rounds(a: &Bit, b: &Bit, margin: f32) -> Touch {
    let (p, q) = (a.points[0], b.points[0]);
    corners_meet(p, q, a.radius + b.radius, V2 { x: 0.0, y: 1.0 }, margin)
}

/// Two corners `reach` round each, `p` the first's and `q` the second's.
fn corners_meet(p: V2, q: V2, reach: f32, otherwise: V2, margin: f32) -> Touch {
    let (way, far) = (q - p).direction();
    if far - reach > margin {
        return Touch::NONE;
    }
    let way = if far > 1.0e-6 { way } else { otherwise };
    Touch::one(
        way,
        Point {
            on_a: p,
            on_b: q,
            gap: far - reach,
            name: 0,
        },
    )
}

/// The side of `a` that `b` is farthest out from, and how far: any side,
/// and one that isn't a cut inside a bigger shape.
fn best_sides(a: &Bit, b: &Bit) -> (f32, Option<(usize, f32)>) {
    let mut any = f32::NEG_INFINITY;
    let mut outer: Option<(usize, f32)> = None;
    for (n, (corner, out)) in a.corners().iter().zip(&a.outs).enumerate() {
        let far = b
            .corners()
            .iter()
            .fold(f32::INFINITY, |far, p| least(far, out.dot(*p - *corner)));
        any = most(any, far);
        if a.inside & (1 << n) == 0 && outer.is_none_or(|(_, best)| far > best) {
            outer = Some((n, far));
        }
    }
    (any, outer)
}

/// Where the circle `b` touches the side or a corner of `a`.
fn touch_round(a: &Bit, b: &Bit, margin: f32) -> Touch {
    let reach = a.radius + b.radius;
    let (any, outer) = best_sides(a, b);
    let Some((side, far)) = outer else {
        return Touch::NONE;
    };
    // Past a cut: the piece on its other side meets it.
    if any > 0.0 && any > far + SLOP {
        return Touch::NONE;
    }
    if far - reach > margin {
        return Touch::NONE;
    }
    let count = usize::from(a.count);
    let (p, q, out) = (a.points[side], a.points[(side + 1) % count], a.outs[side]);
    let c = b.points[0];
    let along = q - p;
    // The same name wherever on it, so a rolling ball keeps its grip.
    if far > 1.0e-6 || count == 2 {
        if (c - p).dot(along) < 0.0 {
            return corners_meet(p, c, reach, out, margin);
        }
        if (c - q).dot(along) > 0.0 {
            return corners_meet(q, c, reach, out, margin);
        }
    }
    Touch::one(
        out,
        Point {
            on_a: c - out * far,
            on_b: c,
            gap: far - reach,
            name: 0,
        },
    )
}

/// Where two bits with sides touch.
fn touch_sides(a: &Bit, b: &Bit, margin: f32) -> Touch {
    let reach = a.radius + b.radius;
    let ((any_a, outer_a), (any_b, outer_b)) = (best_sides(a, b), best_sides(b, a));
    let (Some((side_a, far_a)), Some((side_b, far_b))) = (outer_a, outer_b) else {
        return Touch::NONE;
    };
    let far = most(far_a, far_b);
    let any = most(any_a, any_b);
    if any - reach > margin || far - reach > margin || (any > 0.0 && any > far + SLOP) {
        return Touch::NONE;
    }
    // The first's side unless the second's is clearly better, so it
    // doesn't change from tick to tick.
    if far_b > far_a + 0.1 * SLOP {
        clip_to_side(b, side_b, a, 1, margin).map(Touch::other_way)
    } else {
        clip_to_side(a, side_a, b, 0, margin)
    }
    // Nothing, or one point much shallower than they overlap: past the
    // side's end.
    .filter(|t| t.count == 2 || t.count == 1 && t.points[0].gap < far - reach + SLOP)
    .unwrap_or_else(|| touch_nearest(a, b, margin))
}

/// Corner to corner, or a corner to a side: one point.
fn touch_nearest(a: &Bit, b: &Bit, margin: f32) -> Touch {
    let found = apart(a, b);
    if found.far > margin {
        return Touch::NONE;
    }
    Touch::one(
        found.way,
        Point {
            on_a: found.on_a - found.way * a.radius,
            on_b: found.on_b + found.way * b.radius,
            gap: found.far,
            name: 1 << 31,
        },
    )
}

/// The part of `other` over `flat`'s side: nothing if none is.
fn clip_to_side(flat: &Bit, side: usize, other: &Bit, turned: u32, margin: f32) -> Option<Touch> {
    let reach = flat.radius + other.radius;
    let (count, others) = (usize::from(flat.count), usize::from(other.count));
    let (p, q) = (flat.points[side], flat.points[(side + 1) % count]);
    let out = flat.outs[side];
    // Of the two sides at the other's deepest corner, the one that faces it
    // most.
    let deepest = other.farthest(-out);
    let before = (deepest + others - 1) % others;
    let facing = if other.outs[before].dot(out) < other.outs[deepest].dot(out) {
        before
    } else {
        deepest
    };
    let ends = [other.points[facing], other.points[(facing + 1) % others]];
    let (along, long) = (q - p).direction();
    let mut at = ends.map(|e| ((e - p).dot(along), e));
    if at[0].0 > at[1].0 {
        at.swap(0, 1);
    }
    let [(low, low_end), (high, high_end)] = at;
    let (from, to) = (most(low, 0.0), least(high, long));
    if to < from {
        return None;
    }
    let mut touch = Touch {
        way: out,
        ..Touch::NONE
    };
    let point = |s: f32, end: u32| {
        let on_b = if high - low > 1.0e-6 {
            low_end + (high_end - low_end) * ((s - low) / (high - low))
        } else if low_end.dot(out) < high_end.dot(out) {
            low_end
        } else {
            high_end
        };
        let far = (on_b - p).dot(out);
        Point {
            on_a: on_b - out * far,
            on_b,
            gap: far - reach,
            name: turned << 24 | (side as u32) << 16 | (facing as u32) << 8 | end,
        }
    };
    let points = [point(from, 1), point(to, 2)];
    if to - from < SLOP {
        let deeper = if points[0].gap <= points[1].gap { 0 } else { 1 };
        if points[deeper].gap <= margin {
            touch.add(points[deeper]);
        }
        return Some(touch);
    }
    for p in points {
        if p.gap <= margin {
            touch.add(p);
        }
    }
    Some(touch)
}

/// Where `b` touches the piece of line `line`: nothing from behind it, and
/// where it joins the next piece only what that one doesn't meet.
fn touch_line(line: &Bit, b: &Bit, margin: f32) -> Touch {
    let Some(joins) = line.line else {
        return Touch::NONE;
    };
    let mut line = *line;
    line.line = None;
    let (mut before, mut after) = (joins.before, joins.after);
    if (b.middle() - line.points[0]).dot(line.outs[0]) < 0.0 {
        if !joins.both_sides {
            return Touch::NONE;
        }
        line.points.swap(0, 1);
        line.outs.swap(0, 1);
        std::mem::swap(&mut before, &mut after);
    }
    let (p, q, out) = (line.points[0], line.points[1], line.outs[0]);
    let found = touch_solid(&line, b, margin);
    if found.is_none() || found.way.dot(out) > 0.999_999 {
        return found;
    }
    let along = (q - p).direction().0;
    let own_way = || {
        if b.count == 1 {
            return Touch::NONE;
        }
        clip_to_side(&line, 0, b, 0, margin).unwrap_or(Touch::NONE)
    };
    let to_start = found.way.dot(along) < 0.0;
    let neighbour = if to_start {
        before.map(|c| (p - c).direction().0)
    } else {
        after.map(|c| (c - q).direction().0)
    };
    let Some(next) = neighbour else {
        // An end with nothing after it.
        return if found.way.dot(out) > 0.01 {
            found
        } else {
            own_way()
        };
    };
    let (first, second) = if to_start {
        (next, along)
    } else {
        (along, next)
    };
    if first.cross(second) < 0.01 {
        // Straight on, or a corner that bends in: only its own way.
        return if b.count == 1 {
            round_own_way(&found, out)
        } else {
            own_way()
        };
    }
    // A corner that sticks out: ways between the two sides' own.
    let (low, high) = (first.right(), second.right());
    if low.cross(found.way) >= -0.001 && found.way.cross(high) >= -0.001 {
        found
    } else {
        Touch::NONE
    }
}

/// A circle past the end of a side that goes on: the next piece meets it,
/// but for a hair's breadth, so it's never let go by both.
fn round_own_way(found: &Touch, out: V2) -> Touch {
    if found.way.dot(out) > 0.999_99 {
        Touch { way: out, ..*found }
    } else {
        Touch::NONE
    }
}
