//! Where two shapes touch: which way they push each other, and at up to four
//! points. Any two shapes are told by one general way; common pairs have a
//! quicker one.

use crate::maths::{M3, V3, least, most};
use crate::shapes::{Convex, Shape, Side};
use crate::{boxes, general};

/// Closer than this counts as touching, in units.
pub const SLOP: f32 = 0.005;
/// Farther apart than this isn't told, in units.
pub const MARGIN: f32 = 0.02;
/// The most points two shapes touch at.
pub const MOST_POINTS: usize = 4;

/// One of the points two shapes touch at.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    /// Where, halfway between the two surfaces, from the first's middle.
    pub at: V3,
    /// How far apart the surfaces are there: under 0 they're into each other.
    pub gap: f32,
    /// What made it, a side's corner or a crossing: the same from tick to tick.
    pub name: u32,
}

/// Where two shapes touch.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Touch {
    /// The way out of the first and into the second, one unit long.
    pub way: V3,
    points: [Point; MOST_POINTS],
    count: u32,
    /// How round each one's skin is there, besides its shape's own rounding.
    pub(crate) bends: [f32; 2],
}

impl Touch {
    /// Not at all.
    pub const NONE: Touch = Touch {
        way: V3::ZERO,
        points: [Point {
            at: V3::ZERO,
            gap: 0.0,
            name: 0,
        }; MOST_POINTS],
        count: 0,
        bends: [0.0; 2],
    };

    /// At one point.
    pub fn at_one(way: V3, point: Point) -> Self {
        let mut touch = Self::NONE;
        touch.way = way;
        touch.put(point);
        touch
    }

    /// Pushing `way`, at no point yet.
    pub(crate) fn along(way: V3) -> Self {
        Self { way, ..Self::NONE }
    }

    /// With how round each one's skin is there.
    pub(crate) fn bent(mut self, bends: [f32; 2]) -> Self {
        self.bends = bends;
        self
    }

    /// One point more, if there's room.
    pub(crate) fn put(&mut self, point: Point) {
        if let Some(room) = self.points.get_mut(self.count as usize) {
            *room = point;
            self.count += 1;
        }
    }

    /// Its points.
    pub fn points(&self) -> &[Point] {
        &self.points[..self.count as usize]
    }

    /// Whether they don't touch.
    pub fn is_none(&self) -> bool {
        self.count == 0
    }

    /// The least gap of its points.
    pub fn nearest(&self) -> f32 {
        self.points()
            .iter()
            .fold(f32::INFINITY, |n, p| least(n, p.gap))
    }

    /// The same as the world's ways lie, for a first turned by `table`.
    pub(crate) fn stood(mut self, table: &M3) -> Self {
        self.way = table.turn(self.way);
        for p in &mut self.points[..self.count as usize] {
            p.at = table.turn(p.at);
        }
        self
    }

    /// The same told from the second's side, `apart` from the first.
    pub(crate) fn turned_round(self, apart: V3) -> Self {
        self.flipped().seen_from(apart)
    }

    /// The same with the second told first, its points from where they were.
    pub(crate) fn flipped(mut self) -> Self {
        self.way = -self.way;
        self.bends.reverse();
        self
    }

    /// The same, its points told from the place `at`.
    pub(crate) fn seen_from(mut self, at: V3) -> Self {
        for p in &mut self.points[..self.count as usize] {
            p.at -= at;
        }
        self
    }

    /// The same once the second has moved `by`, where [`Touch::before`] told it
    /// as it was.
    pub(crate) fn after(mut self, by: V3) -> Self {
        let on = by.dot(self.way);
        for p in &mut self.points[..self.count as usize] {
            p.gap += on;
            p.at += by * 0.5;
        }
        self
    }

    /// The same as it is before the second moved `by` to get there.
    pub(crate) fn before(mut self, by: V3) -> Self {
        let back = by.dot(self.way);
        for p in &mut self.points[..self.count as usize] {
            p.gap -= back;
            p.at -= by * 0.5;
        }
        self
    }
}

/// Where `a` and `b` touch, or nearly do: each turned as told, `b`'s middle
/// `apart` from `a`'s.
pub fn touch(a: &Shape, turn_a: &M3, b: &Shape, turn_b: &M3, apart: V3) -> Touch {
    touch_from(a, turn_a, b, turn_b, apart, apart)
}

/// The same, `first` being about the way between them: the last that was found.
pub(crate) fn touch_from(
    a: &Shape,
    turn_a: &M3,
    b: &Shape,
    turn_b: &M3,
    apart: V3,
    first: V3,
) -> Touch {
    match (a, b) {
        (Shape::Ball { round: r }, Shape::Ball { round: s }) => balls(*r, *s, apart),
        (Shape::Box { half, rounded: 0.0 }, Shape::Ball { round }) => {
            box_and_ball(*half, turn_a, *round, apart)
        }
        (Shape::Ball { round }, Shape::Box { half, rounded: 0.0 }) => {
            box_and_ball(*half, turn_b, *round, -apart).turned_round(-apart)
        }
        (
            Shape::Box {
                half: a,
                rounded: 0.0,
            },
            Shape::Box {
                half: b,
                rounded: 0.0,
            },
        ) => boxes::touch(*a, turn_a, *b, turn_b, apart),
        _ => general::touch_from(a.solid(), turn_a, b.solid(), turn_b, apart, first),
    }
}

fn balls(a: f32, b: f32, apart: V3) -> Touch {
    let (way, far) = apart.direction();
    let gap = far - a - b;
    if gap > MARGIN {
        return Touch::NONE;
    }
    let way = if far > 0.0 { way } else { V3::UP };
    Touch::at_one(
        way,
        Point {
            at: way * (a + 0.5 * gap),
            gap,
            name: 1,
        },
    )
}

/// A box, and a ball `apart` from it.
fn box_and_ball(half: V3, turn: &M3, round: f32, apart: V3) -> Touch {
    let own = turn.back(apart);
    let near = own.most(-half).least(half);
    let off = own - near;
    let far = off.length_squared();
    if far > (round + MARGIN) * (round + MARGIN) {
        return Touch::NONE;
    }
    let (way, gap, on) = if far > 1.0e-12 {
        let far = far.sqrt();
        (off * (1.0 / far), far - round, near)
    } else {
        // Its middle is inside: out of the nearest side.
        let [x, y, z] = (half - own.sizes()).three();
        let axis = if x <= y && x <= z {
            0
        } else if y <= z {
            1
        } else {
            2
        };
        let deep = [x, y, z][axis];
        let mut way = [0.0; 3];
        way[axis] = if own.three()[axis] < 0.0 { -1.0 } else { 1.0 };
        let way = V3::of(way);
        (way, -deep - round, own + way * deep)
    };
    let way = turn.turn(way);
    Touch::at_one(
        way,
        Point {
            at: turn.turn(on) + way * (0.5 * gap),
            gap,
            name: 1,
        },
    )
}

/// How far apart the two are along `way`, from `a` to `b`: the greatest of
/// these for any way is how far apart they are.
pub fn apart_along(
    a: &dyn Convex,
    turn_a: &M3,
    b: &dyn Convex,
    turn_b: &M3,
    by: V3,
    way: V3,
) -> f32 {
    let from = turn_a.turn(a.farthest(turn_a.back(way)));
    let to = by + turn_b.turn(b.farthest(-turn_b.back(way)));
    (to - from).dot(way) - a.round() - b.round()
}

/// The most corners a side cut by another has.
const MOST_CUT: usize = 40;

/// A corner of a side being cut: across the flat one it's cut by, how high over
/// it, and what made it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Cut {
    pub(crate) at: V3,
    pub(crate) high: f32,
    pub(crate) name: u32,
}

/// Where the side `other` lies on the flat side `flat`, both from the same
/// place: up to four points no more than `MARGIN` over it, `round` being how
/// far the two surfaces are outside the sides together, and `under` how far the
/// flat one's is. The points' places are on the way out of the flat one.
pub(crate) fn lie(flat: &Side, other: &Side, round: f32, under: f32) -> Touch {
    lie_within(flat, other, round, under, 0.0)
}

/// The same, where what's no more than a `hair` past the flat side's edges is on
/// it too.
pub(crate) fn lie_within(flat: &Side, other: &Side, round: f32, under: f32, hair: f32) -> Touch {
    let out = flat.out;
    let corners = flat.corners();
    let level = corners[0].dot(out);
    let mut both = [[Cut::default(); MOST_CUT]; 2];
    let mut count = 0;
    for (n, at) in other.corners().iter().enumerate() {
        both[0][n] = Cut {
            at: *at,
            high: at.dot(out) - level,
            name: n as u32,
        };
        count += 1;
    }
    let [cut, next] = &mut both;
    let (mut cut, mut next) = (cut, next);
    for (side, from) in corners.iter().enumerate() {
        let to = corners[(side + 1) % corners.len()];
        // Out over this edge of the flat side.
        let over = (to - *from).cross(out).direction().0;
        let mut pasts = [0.0; MOST_CUT];
        let mut farthest = f32::NEG_INFINITY;
        for (past, c) in pasts.iter_mut().zip(&cut[..count]) {
            *past = (c.at - *from).dot(over) - hair;
            farthest = most(farthest, *past);
        }
        // All on this side of it, nothing's cut.
        if farthest <= 0.0 {
            continue;
        }
        let mut kept = 0;
        // An edge is cut as it is; a flat side goes round to its first corner.
        let closes = count > 2;
        for n in 0..count {
            let (here, is_past) = (cut[n], pasts[n]);
            if n > 0 || closes {
                let last = if n > 0 { n - 1 } else { count - 1 };
                let was_past = pasts[last];
                if (was_past <= 0.0) != (is_past <= 0.0) && kept < MOST_CUT {
                    let before = cut[last];
                    let share = was_past / (was_past - is_past);
                    next[kept] = Cut {
                        at: before.at + (here.at - before.at) * share,
                        high: before.high + (here.high - before.high) * share,
                        name: 0x100
                            | (before.name & 0xff)
                                .wrapping_mul(7)
                                .wrapping_add((here.name & 0xff).wrapping_mul(13))
                                .wrapping_add(17 * (side as u32 + 1))
                                & 0xff,
                    };
                    kept += 1;
                }
            }
            if is_past <= 0.0 && kept < MOST_CUT {
                next[kept] = here;
                kept += 1;
            }
        }
        std::mem::swap(&mut cut, &mut next);
        count = kept;
        if count == 0 {
            return Touch::NONE;
        }
    }
    let mut near = 0;
    for n in 0..count {
        if cut[n].high - round <= MARGIN {
            cut[near] = cut[n];
            near += 1;
        }
    }
    let cut = &cut[..near];
    let mut touch = Touch::along(out);
    let base = (flat.which & 0x3f) << 16 | (other.which & 0x3f) << 10;
    let mut put = |c: &Cut| {
        let gap = c.high - round;
        // On the way out from the flat side, halfway between the surfaces.
        let at = c.at + out * (under + 0.5 * gap - c.high);
        touch.put(Point {
            at,
            gap,
            name: base | c.name,
        });
    };
    if near <= MOST_POINTS {
        cut.iter().for_each(&mut put);
    } else {
        four_of(cut, out).iter().for_each(|n| put(&cut[*n]));
    }
    touch
}

/// The four of many that hold best: the deepest, the farthest from that, and
/// those that take in most ground on either side.
pub(crate) fn four_of(cut: &[Cut], out: V3) -> [usize; 4] {
    let first_way = out.beside();
    let other_way = out.cross(first_way);
    let across = |c: &Cut| (c.at.dot(first_way), c.at.dot(other_way));
    // A tiny lean one way, so of two as deep it's always the same one.
    let (mut first, mut best) = (0, f32::INFINITY);
    for (n, c) in cut.iter().enumerate() {
        let (x, y) = across(c);
        let deep = most(c.high, -4.0 * SLOP) + 1.0e-3 * x + 7.0e-4 * y;
        if deep < best {
            (first, best) = (n, deep);
        }
    }
    let from = cut[first].at;
    let (mut far, mut best) = (first, -1.0);
    for (n, c) in cut.iter().enumerate() {
        let long = (c.at - from).length_squared();
        if long > best {
            (far, best) = (n, long);
        }
    }
    let along = cut[far].at - from;
    let (mut left, mut right, mut most_left, mut most_right) = (first, far, 0.0, 0.0);
    for (n, c) in cut.iter().enumerate() {
        let ground = along.cross(c.at - from).dot(out);
        if ground > most_left {
            (left, most_left) = (n, ground);
        }
        if ground < most_right {
            (right, most_right) = (n, ground);
        }
    }
    [first, left, far, right]
}

#[cfg(test)]
#[path = "touching_tests.rs"]
pub(crate) mod tests;
