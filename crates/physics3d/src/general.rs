//! How near any two shapes are, and where they touch, told from nothing but
//! what every shape answers ([`Convex`]).
//!
//! The way between them is looked for with both drawn in a little, as what
//! rests is a hair into what it rests on, and how far apart they are is then
//! measured on them as they are.

use crate::maths::{M3, Turn, V3, least, most};
use crate::shapes::{Convex, Side};
use crate::touching::{MARGIN, Point, SLOP, Touch, apart_along, lie};

/// How far a sharp shape is drawn in while the way is looked for, in units, and
/// at most what share of its size where it's thinnest.
const DRAWN_IN: f32 = 0.01;
const DRAWN_IN_SHARE: f32 = 0.2;
/// As near as this, something moving has got there.
const NEAR_ENOUGH: f32 = 0.001;
/// Looks after which the best so far does.
const MOST_LOOKS: usize = 24;
/// A side is pushed along rather than a way so near it that this much of one
/// lies along the other.
const ALONG: f32 = 0.995;
/// How much less apart a side's way may tell them and still be chosen.
const SIDE_BY: f32 = 0.002;
/// What reaches farther than this from its middle is too big for the way to be
/// looked for finely.
const WIDE: f32 = 30.0;

/// Two shapes, each turned, the second `apart` from the first.
struct Two<'a> {
    a: &'a dyn Convex,
    turn_a: &'a M3,
    /// How far it's drawn in.
    in_a: f32,
    b: &'a dyn Convex,
    turn_b: &'a M3,
    in_b: f32,
    apart: V3,
}

/// A point of the second less one of the first, and those.
#[derive(Clone, Copy, Default)]
struct Corner {
    at: V3,
    on_a: V3,
    on_b: V3,
}

impl Two<'_> {
    /// The corner of all differences farthest against `way`.
    #[inline]
    fn nearest_along(&self, way: V3) -> Corner {
        let own_a = self.a.drawn_in(self.turn_a.back(way), self.in_a);
        let own_b = self.b.drawn_in(-self.turn_b.back(way), self.in_b);
        let on_a = self.turn_a.turn(own_a);
        let on_b = self.apart + self.turn_b.turn(own_b);
        Corner {
            at: on_b - on_a,
            on_a,
            on_b,
        }
    }
}

/// How two shapes' cores lie.
#[derive(Debug, Clone, Copy)]
pub struct Between {
    /// The way from the first to the second, one unit long.
    pub way: V3,
    /// How far apart the cores are: 0 if they're into each other.
    pub far: f32,
    /// The nearest places on each, from the first's middle.
    pub on_a: V3,
    /// The second's.
    pub on_b: V3,
}

/// The nearest place to nought on what `corners` go round, how much of each is
/// in it, and the fewest that hold it: `count` after.
fn nearest_on(corners: &mut [Corner; 4], count: &mut usize) -> (V3, [f32; 4]) {
    let c = *corners;
    let had = *count;
    let mut keep = |which: &[usize], shares: &[f32]| -> (V3, [f32; 4]) {
        let mut out = [0.0; 4];
        let mut at = V3::ZERO;
        for (n, (i, share)) in which.iter().zip(shares).enumerate() {
            corners[n] = c[*i];
            out[n] = *share;
            at += c[*i].at * *share;
        }
        *count = which.len();
        (at, out)
    };
    let on_edge = |i: usize, j: usize| -> ([usize; 2], usize, [f32; 2]) {
        let along = c[j].at - c[i].at;
        let long = along.length_squared();
        let t = if long > 0.0 {
            -c[i].at.dot(along) / long
        } else {
            0.0
        };
        if t <= 0.0 {
            ([i, i], 1, [1.0, 0.0])
        } else if t >= 1.0 {
            ([j, j], 1, [1.0, 0.0])
        } else {
            ([i, j], 2, [1.0 - t, t])
        }
    };
    // On a flat of three: inside, or on its nearest edge.
    let on_three = |i: usize, j: usize, k: usize| -> ([usize; 3], usize, [f32; 3]) {
        let (p, q, r) = (c[i].at, c[j].at, c[k].at);
        let out = (q - p).cross(r - p);
        let whole = out.length_squared();
        let (u, v, w) = (
            q.cross(r).dot(out),
            r.cross(p).dot(out),
            p.cross(q).dot(out),
        );
        if whole > 1.0e-20 && u > 0.0 && v > 0.0 && w > 0.0 {
            let sum = u + v + w;
            return ([i, j, k], 3, [u / sum, v / sum, w / sum]);
        }
        let mut best = f32::INFINITY;
        let mut found = ([i, i, i], 1, [1.0, 0.0, 0.0]);
        for (e, f) in [(i, j), (j, k), (i, k)] {
            let (which, count, shares) = on_edge(e, f);
            let at = c[which[0]].at * shares[0] + c[which[1]].at * shares[1];
            if at.length_squared() < best {
                best = at.length_squared();
                found = (
                    [which[0], which[1], which[1]],
                    count,
                    [shares[0], shares[1], 0.0],
                );
            }
        }
        found
    };
    match had {
        1 => keep(&[0], &[1.0]),
        2 => {
            let (which, n, shares) = on_edge(0, 1);
            keep(&which[..n], &shares[..n])
        }
        3 => {
            let (which, n, shares) = on_three(0, 1, 2);
            keep(&which[..n], &shares[..n])
        }
        _ => {
            let mut best = f32::INFINITY;
            let mut found = ([0; 3], 0, [0.0; 3]);
            for (i, j, k, l) in [(0, 1, 2, 3), (0, 1, 3, 2), (0, 2, 3, 1), (1, 2, 3, 0)] {
                let out = (c[j].at - c[i].at).cross(c[k].at - c[i].at);
                let (own, other) = (-c[i].at.dot(out), (c[l].at - c[i].at).dot(out));
                // Nought on the other corner's side of this flat is no nearer,
                // unless all four lie in a flat, when neither side is told.
                let size = c[i].at.length_squared() + (c[l].at - c[i].at).length_squared();
                let is_flat = other * other <= 1.0e-10 * out.length_squared() * size;
                if own * other > 0.0 && !is_flat {
                    continue;
                }
                let (which, n, shares) = on_three(i, j, k);
                let at = (0..n).fold(V3::ZERO, |at, m| at + c[which[m]].at * shares[m]);
                if at.length_squared() < best {
                    best = at.length_squared();
                    found = (which, n, shares);
                }
            }
            if found.1 == 0 {
                // Inside all four.
                return (V3::ZERO, [0.25; 4]);
            }
            keep(&found.0[..found.1], &found.2[..found.1])
        }
    }
}

/// The nearest places of the two, or the corners round nought if they're into
/// each other.
// Kept small for the one that calls it, a few hundred thousand times a second:
// a box for the corners would cost more than the room.
#[allow(clippy::result_large_err)]
fn nearest(two: &Two<'_>, first: V3) -> Result<Between, [Corner; 4]> {
    let mut corners = [Corner::default(); 4];
    corners[0] = two.nearest_along(first.unit_or(V3::UP));
    let mut count = 1;
    let mut shares = [1.0, 0.0, 0.0, 0.0];
    let mut at = corners[0].at;
    // Whether nothing's nearer than what was found: round things may still be
    // getting nearer when the looks run out.
    let mut is_sure = false;
    for _ in 0..MOST_LOOKS {
        let far = at.length_squared();
        if far < 1.0e-12 {
            break;
        }
        let next = two.nearest_along(at);
        let gains = far - at.dot(next.at);
        let had = corners[..count].iter().any(|c| c.at == next.at);
        if had || gains <= 1.0e-6 * far {
            is_sure = true;
            break;
        }
        let (mut more, mut held) = (corners, count + 1);
        more[count] = next;
        let (nearer, parts) = nearest_on(&mut more, &mut held);
        if held == 4 {
            return Err(more);
        }
        // No nearer: as near as these numbers tell.
        if nearer.length_squared() >= far {
            break;
        }
        (corners, count, at, shares) = (more, held, nearer, parts);
    }
    let (way, far) = at.direction();
    let is_past = || two.nearest_along(way).at.dot(way) <= 0.0;
    if far < 1.0e-6 || (!is_sure && is_past()) {
        return Err(filled(two, corners, count));
    }
    let sum = |on: fn(&Corner) -> V3| {
        let all = corners[..count].iter().zip(shares);
        all.fold(V3::ZERO, |sum, (c, share)| sum + on(c) * share)
    };
    Ok(Between {
        way,
        far,
        on_a: sum(|c| c.on_a),
        on_b: sum(|c| c.on_b),
    })
}

/// Four corners that take up some room, from fewer.
fn filled(two: &Two<'_>, mut corners: [Corner; 4], mut count: usize) -> [Corner; 4] {
    let axes = [V3::UP, V3 { x: 1.0, ..V3::ZERO }, V3 { z: 1.0, ..V3::ZERO }];
    while count < 4 {
        let from = corners[0].at;
        let ways = match count {
            1 => [axes[0], axes[1], axes[2]],
            2 => {
                let along = corners[1].at - from;
                axes.map(|a| along.cross(a))
            }
            _ => [(corners[1].at - from).cross(corners[2].at - from); 3],
        };
        // How much more room a corner brings.
        let room = |c: &Corner| {
            let by = c.at - from;
            match count {
                1 => by.length_squared(),
                2 => (corners[1].at - from).cross(by).length_squared(),
                _ => {
                    let out = (corners[1].at - from).cross(corners[2].at - from);
                    let deep = out.dot(by);
                    deep * deep
                }
            }
        };
        let mut best = (0.0, corners[0]);
        for way in ways {
            for way in [way, -way] {
                let found = two.nearest_along(way.unit_or(V3::UP));
                let more = room(&found);
                if more > best.0 {
                    best = (more, found);
                }
            }
        }
        corners[count] = best.1;
        count += 1;
    }
    corners
}

/// The way out of two shapes well into each other: from inside, the nearest
/// side of all their differences, found by growing the four corners outwards.
fn way_out(two: &Two<'_>, corners: [Corner; 4]) -> Option<Between> {
    const MOST_FLATS: usize = 128;
    // Two round things go on giving a little more for long.
    const MOST_GROWN: usize = 48;
    let mut points: Vec<Corner> = corners.to_vec();
    let middle = points.iter().fold(V3::ZERO, |s, p| s + p.at) * 0.25;
    // Each flat's corners, the way out of it and how far out it is.
    let mut flats: Vec<([usize; 3], V3, f32)> = Vec::with_capacity(MOST_FLATS);
    let flat = |points: &[Corner], [i, j, k]: [usize; 3]| {
        let (p, q, r) = (points[i].at, points[j].at, points[k].at);
        let (out, area) = (q - p).cross(r - p).direction();
        if area <= 0.0 {
            return None;
        }
        if out.dot(p - middle) < 0.0 {
            Some(([i, k, j], -out, -out.dot(p)))
        } else {
            Some(([i, j, k], out, out.dot(p)))
        }
    };
    for three in [[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]] {
        flats.extend(flat(&points, three));
    }
    // The shortest way out there really is, of those looked along.
    let mut best = None;
    let mut shortest = f32::INFINITY;
    for _ in 0..MOST_GROWN {
        let near = flats
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.2.total_cmp(&b.1.2))
            .map(|(n, f)| (n, *f))?;
        let (_, (three, out, far)) = near;
        // The farthest that way: the corner nearest along the other.
        let next = two.nearest_along(-out);
        let long = next.at.dot(out);
        if long <= shortest {
            (best, shortest) = (Some((three, out, far)), long);
        }
        if next.at.dot(out) - far < 1.0e-4 || flats.len() > MOST_FLATS {
            break;
        }
        let next_at = next.at;
        let new = points.len();
        points.push(next);
        // The flats it sees go, and it's joined to the rim they leave.
        let mut rim: Vec<(usize, usize)> = Vec::new();
        flats.retain(|([i, j, k], out, far)| {
            // Level with a flat, it takes that in, or slivers would be left.
            if next_at.dot(*out) - far <= -1.0e-6 {
                return true;
            }
            for edge in [(*i, *j), (*j, *k), (*k, *i)] {
                if let Some(n) = rim.iter().position(|(p, q)| (*q, *p) == edge) {
                    rim.swap_remove(n);
                } else {
                    rim.push(edge);
                }
            }
            false
        });
        if rim.is_empty() {
            break;
        }
        for (i, j) in rim {
            flats.extend(flat(&points, [i, j, new]));
        }
    }
    let ([i, j, k], out, far) = best?;
    let on = [points[i], points[j], points[k]];
    // Where on the flat the nearest place out is.
    let at = out * far;
    let [p, q, r] = on.map(|c| c.at - at);
    let (u, v, w) = (
        most(q.cross(r).dot(out), 0.0),
        most(r.cross(p).dot(out), 0.0),
        most(p.cross(q).dot(out), 0.0),
    );
    let sum = u + v + w;
    let shares = if sum > 1.0e-20 {
        [u / sum, v / sum, w / sum]
    } else {
        [1.0 / 3.0; 3]
    };
    let whole = |of: fn(&Corner) -> V3| {
        let all = on.iter().zip(shares);
        all.fold(V3::ZERO, |sum, (c, share)| sum + of(c) * share)
    };
    // The differences are the second's less the first's: out of them is back.
    Some(Between {
        way: -out,
        far: 0.0,
        on_a: whole(|c| c.on_a),
        on_b: whole(|c| c.on_b),
    })
}

/// How far a shape is drawn in, for how round it is.
fn in_of(shape: &dyn Convex) -> f32 {
    let left = DRAWN_IN - shape.round();
    if left <= 0.0 {
        0.0
    } else {
        least(left, DRAWN_IN_SHARE * shape.thin())
    }
}

/// The way between two shapes and how far apart they are along it, however far
/// or deep that is.
pub fn between(a: &dyn Convex, turn_a: &M3, b: &dyn Convex, turn_b: &M3, apart: V3) -> Between {
    between_from(a, turn_a, b, turn_b, apart, apart)
}

/// What one of them has right over a wide flat side of the other, `way` being
/// about the way between them: that side's own way, told as finely for a side
/// kilometres wide as for a small one. None where there's no such side, or
/// they're into each other.
fn over_wide_side(
    a: &dyn Convex,
    turn_a: &M3,
    b: &dyn Convex,
    turn_b: &M3,
    apart: V3,
    way: V3,
) -> Option<Between> {
    let over = |one: (&dyn Convex, &M3), other: (&dyn Convex, &M3), apart: V3, way: V3| {
        let own = one.1.back(way);
        if one.0.farthest(own).length_squared() < WIDE * WIDE {
            return None;
        }
        let mut side = Side::default();
        one.0.side(own, &mut side);
        let corners = side.corners();
        if !side.is_flat() {
            return None;
        }
        let out = one.1.turn(side.out);
        let nearest = apart + other.1.turn(other.0.farthest(-other.1.back(out)));
        let on = one.1.back(nearest);
        let is_past = |(n, from): (usize, &V3)| {
            let to = corners[(n + 1) % corners.len()];
            (to - *from).cross(side.out).dot(on - *from) > 0.0
        };
        let high = (on - corners[0]).dot(side.out);
        let is_over = high > 0.0 && !corners.iter().enumerate().any(is_past);
        is_over.then(|| (out, high, nearest - out * high, nearest))
    };
    if let Some((way, far, on_a, on_b)) = over((a, turn_a), (b, turn_b), apart, way) {
        return Some(Between {
            way,
            far,
            on_a,
            on_b,
        });
    }
    let (out, far, on_b, on_a) = over((b, turn_b), (a, turn_a), -apart, -way)?;
    Some(Between {
        way: -out,
        far,
        on_a: on_a + apart,
        on_b: on_b + apart,
    })
}

/// The same, looked for from `first`: the nearer that is to the way, the sooner
/// it's found.
fn between_from(
    a: &dyn Convex,
    turn_a: &M3,
    b: &dyn Convex,
    turn_b: &M3,
    apart: V3,
    first: V3,
) -> Between {
    let two = Two {
        a,
        turn_a,
        in_a: in_of(a),
        b,
        turn_b,
        in_b: in_of(b),
        apart,
    };
    match nearest(&two, first) {
        Ok(found) => over_wide_side(a, turn_a, b, turn_b, apart, found.way).unwrap_or(found),
        Err(corners) => {
            let along = |way: V3| apart_along(a, turn_a, b, turn_b, apart, way);
            let told = way_out(&two, corners);
            let had = told.map_or(f32::NEG_INFINITY, |t| along(t.way) + 0.001);
            // Straight out of either is never missed.
            let (mut best, mut far) = (None, had);
            for (from_a, ways) in [(true, turn_a.ways), (false, turn_b.ways)] {
                for way in ways.into_iter().flat_map(|w| [w, -w]) {
                    let is = along(way);
                    if is > far {
                        (best, far) = (Some((way, from_a)), is);
                    }
                }
            }
            // Where the other one's deepest corner is, under that side.
            let straight = |(way, from_a): (V3, bool)| {
                let Corner { at, on_a, on_b } = two.nearest_along(way);
                let off = way * at.dot(way);
                let (on_a, on_b) = if from_a {
                    (on_b - off, on_b)
                } else {
                    (on_a, on_a + off)
                };
                Between {
                    way,
                    far: 0.0,
                    on_a,
                    on_b,
                }
            };
            match (best, told) {
                (Some(best), _) => straight(best),
                (None, Some(told)) => told,
                (None, None) => straight((apart.unit_or(V3::UP), true)),
            }
        }
    }
}

/// How far apart two shapes are, under 0 if they're into each other, and the
/// way between them.
pub fn far_apart(a: &dyn Convex, turn_a: &M3, b: &dyn Convex, turn_b: &M3, apart: V3) -> (f32, V3) {
    far_apart_from(a, turn_a, b, turn_b, apart, apart)
}

/// How far apart two shapes are along `way`, or a side of either that faces
/// nearly that way: never more than there is.
fn along_sides(
    a: &dyn Convex,
    turn_a: &M3,
    b: &dyn Convex,
    turn_b: &M3,
    apart: V3,
    way: V3,
) -> (f32, V3) {
    let along = |way: V3| (apart_along(a, turn_a, b, turn_b, apart, way), way);
    // Along a way a hair off a wide side's it's far from what there is.
    let (mut side_a, mut side_b) = (Side::default(), Side::default());
    a.side(turn_a.back(way), &mut side_a);
    b.side(-turn_b.back(way), &mut side_b);
    let mut best = along(way);
    for (side, out) in [
        (&side_a, turn_a.turn(side_a.out)),
        (&side_b, -turn_b.turn(side_b.out)),
    ] {
        if side.is_flat() && out.dot(way) > ALONG {
            let told = along(out);
            if told.0 > best.0 {
                best = told;
            }
        }
    }
    best
}

/// The same, looked for from `first`.
fn far_apart_from(
    a: &dyn Convex,
    turn_a: &M3,
    b: &dyn Convex,
    turn_b: &M3,
    apart: V3,
    first: V3,
) -> (f32, V3) {
    let whole = Two {
        a,
        turn_a,
        in_a: 0.0,
        b,
        turn_b,
        in_b: 0.0,
        apart,
    };
    let round = a.round() + b.round();
    let found = nearest(&whole, first);
    let is_apart = found.is_ok();
    let found = found.unwrap_or_else(|_| between_from(a, turn_a, b, turn_b, apart, first));
    match over_wide_side(a, turn_a, b, turn_b, apart, found.way) {
        Some(over) => (over.far - round, over.way),
        None if is_apart => (found.far - round, found.way),
        None => along_sides(a, turn_a, b, turn_b, apart, found.way),
    }
}

/// How much of its way `by` the second goes before it touches the first, both
/// kept turned as they are: none if it never does, 0 if it does already.
pub fn cast(
    a: &dyn Convex,
    turn_a: &M3,
    b: &dyn Convex,
    turn_b: &M3,
    apart: V3,
    by: V3,
) -> Option<f32> {
    cast_from(a, turn_a, b, turn_b, apart, by, &mut apart.clone())
}

/// The same, looked for from `way`, which is the last way between them after.
pub(crate) fn cast_from(
    a: &dyn Convex,
    turn_a: &M3,
    b: &dyn Convex,
    turn_b: &M3,
    apart: V3,
    by: V3,
    way: &mut V3,
) -> Option<f32> {
    let mut part = 0.0;
    for _ in 0..MOST_LOOKS {
        let there = apart + by * part;
        let gap;
        (gap, *way) = far_apart_from(a, turn_a, b, turn_b, there, *way);
        if gap <= NEAR_ENOUGH {
            return Some(part);
        }
        // Never past it: as far as it'd go if the side it faces went on for
        // ever.
        let closing = -by.dot(*way);
        if closing <= 0.0 {
            return None;
        }
        part += (gap - 0.5 * NEAR_ENOUGH) / closing;
        if part > 1.0 {
            return None;
        }
    }
    Some(part)
}

/// Something going from where it stands: how far its middle goes, how far it
/// turns about that, and where its shape is from there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Going {
    /// How far its middle goes.
    pub(crate) by: V3,
    /// How far it turns, as a way.
    pub(crate) turns: V3,
    /// Where the shape is from the middle, and how it's turned, to begin with.
    pub(crate) from: V3,
    pub(crate) table: M3,
    /// How far the shape's farthest point is from the middle.
    pub(crate) reach: f32,
}

impl Going {
    /// Where the shape is from where the middle was, and how it's turned, once
    /// it's gone `share` of its way.
    pub(crate) fn at(&self, share: f32) -> (V3, M3) {
        let turn = Turn::NONE.turned_by(self.turns * share).table();
        (
            self.by * share + turn.turn(self.from),
            turn.then(&self.table),
        )
    }

    /// The most any point of it comes nearer along `way` over all its way.
    pub(crate) fn comes(&self, way: V3) -> f32 {
        // Turning, a point goes across its arm, so none along the line it turns
        // about.
        self.by.dot(way) + self.turns.cross(way).length() * self.reach
    }
}

/// How much of its way `a` goes, turning as it does, before it meets `b`, which
/// is turned and `apart` from where `a`'s middle was: none if it never does. If
/// it touches it already, how much till it's `into` it by more than a hair.
pub(crate) fn cast_turning(
    a: &dyn Convex,
    going: &Going,
    b: &dyn Convex,
    turn_b: &M3,
    apart: V3,
    into: f32,
) -> Option<f32> {
    let mut share = 0.0;
    let mut goal = None;
    let mut first = None;
    // The nearest places on something round are found only nearly, and tell of
    // more room than there is: along the way between them there's never more.
    let is_round = !(a.has_corners() && b.has_corners());
    let look = |share: f32| {
        let (at, table) = going.at(share);
        let apart = apart - at;
        let (gap, way) = far_apart(a, &table, b, turn_b, apart);
        if is_round {
            let told = along_sides(a, &table, b, turn_b, apart, way);
            // Far less is only a way a little off a wide side's, unless it's
            // told straight out of one.
            let is_straight = told.1 != way;
            if told.0 < gap && (is_straight || gap - told.0 < 4.0 * SLOP) {
                return told;
            }
        }
        (gap, way)
    };
    for _ in 0..2 * MOST_LOOKS {
        let (gap, way) = look(share);
        first.get_or_insert(way);
        let goal = *goal.get_or_insert(if gap > SLOP {
            0.0
        } else {
            least(gap, 0.0) - into
        });
        if gap - goal <= NEAR_ENOUGH {
            return Some(share);
        }
        let comes = going.comes(way);
        if comes <= 0.0 {
            return None;
        }
        share += (gap - goal - 0.5 * NEAR_ENOUGH) / comes;
        if share > 1.0 {
            return None;
        }
    }
    // Looked for long enough: what rolls along what it touches comes no nearer,
    // and ends its way on the same side of it.
    if let (Some(goal), Some(first)) = (goal.filter(|goal| *goal < 0.0), first) {
        let (gap, way) = look(1.0);
        if is_round && gap > goal && way.dot(first) > 0.9 {
            return None;
        }
    }
    Some(share)
}

/// Where any two shapes touch.
pub fn touch(a: &dyn Convex, turn_a: &M3, b: &dyn Convex, turn_b: &M3, apart: V3) -> Touch {
    touch_from(a, turn_a, b, turn_b, apart, apart)
}

/// The same, the way between them looked for from `first`.
pub(crate) fn touch_from(
    a: &dyn Convex,
    turn_a: &M3,
    b: &dyn Convex,
    turn_b: &M3,
    apart: V3,
    first: V3,
) -> Touch {
    let found = between_from(a, turn_a, b, turn_b, apart, first);
    told(a, turn_a, b, turn_b, apart, &found)
}

/// Where two shapes touch, `found` being the way between them.
pub(crate) fn told(
    a: &dyn Convex,
    turn_a: &M3,
    b: &dyn Convex,
    turn_b: &M3,
    apart: V3,
    found: &Between,
) -> Touch {
    let along = |way: V3| apart_along(a, turn_a, b, turn_b, apart, way);
    let gap = along(found.way);
    if gap > MARGIN {
        return Touch::NONE;
    }
    let (mut side_a, mut side_b) = (Side::default(), Side::default());
    a.side(turn_a.back(found.way), &mut side_a);
    b.side(-turn_b.back(found.way), &mut side_b);
    let side_a = side_a.stood(V3::ZERO, turn_a);
    let side_b = side_b.stood(apart, turn_b);
    let (round_a, round_b) = (a.round(), b.round());
    let round = round_a + round_b;
    let bends = [side_a.bends, side_b.bends];
    // A flat side is pushed along rather than a way a hair off it.
    let near = |side: &Side, sign: f32| {
        let out = side.out * sign;
        let is = side.is_flat() && out.dot(found.way) > ALONG;
        is.then(|| along(out)).filter(|told| *told >= gap - SIDE_BY)
    };
    let (from_a, from_b) = (near(&side_a, 1.0), near(&side_b, -1.0));
    // A way a hair off a wide side's tells of far less room than there is.
    let told_most = |told: Option<f32>| told.unwrap_or(f32::NEG_INFINITY);
    if most(told_most(from_a), told_most(from_b)) > MARGIN {
        return Touch::NONE;
    }
    let first = match (from_a, from_b) {
        (Some(p), Some(q)) => Some(q <= p + 0.0005),
        (Some(_), None) => Some(true),
        (None, Some(_)) => Some(false),
        (None, None) => None,
    };
    let lies = match first {
        Some(true) => lie(&side_a, &side_b, round, round_a),
        Some(false) => {
            let mut seen = lie(&side_b, &side_a, round, round_b);
            seen.way = -seen.way;
            seen
        }
        None => edges_along(&side_a, &side_b, found.way, round_a, round),
    };
    if !lies.is_none() {
        return lies.bent(bends);
    }
    // One point: between the nearest places, measured on them as they are.
    let from = turn_a.turn(a.farthest(turn_a.back(found.way)));
    let level = from.dot(found.way) + round_a;
    let middle = (found.on_a + found.on_b) * 0.5;
    let at = middle + found.way * (level + 0.5 * gap - middle.dot(found.way));
    // The way out may be told by a corner that's nowhere near the other shape:
    // where they touch is where both are.
    let (low, high) = {
        let (a, b) = (a.bounds(V3::ZERO, turn_a), b.bounds(apart, turn_b));
        let room = V3::of([MARGIN + gap.abs(); 3]);
        (a.low.most(b.low) - room, a.high.least(b.high) + room)
    };
    let at = at.most(low).least(high);
    Touch::at_one(found.way, Point { at, gap, name: 1 }).bent(bends)
}

/// Two edges lying nearly along each other, as a pill's on a pill or a sharp
/// edge: at both ends of what they share.
fn edges_along(a: &Side, b: &Side, way: V3, round_a: f32, round: f32) -> Touch {
    let ([p, q], [r, s]) = (a.corners(), b.corners()) else {
        return Touch::NONE;
    };
    let (along, long) = (*q - *p).direction();
    let (other, far) = (*s - *r).direction();
    if long <= 0.0 || far <= 0.0 || along.dot(other).abs() < 0.98 {
        return Touch::NONE;
    }
    let (t, u) = ((*r - *p).dot(along), (*s - *p).dot(along));
    let (low, high) = (most(least(t, u), 0.0), least(most(t, u), long));
    if high - low < 0.02 * long {
        return Touch::NONE;
    }
    let mut touch = Touch::along(way);
    for (name, at) in [(1, low), (2, high)] {
        let on_a = *p + along * at;
        let share = (at - t) / (u - t);
        let on_b = *r + (*s - *r) * share;
        let high = (on_b - on_a).dot(way);
        let gap = high - round;
        if gap <= MARGIN {
            let level = on_a.dot(way) + round_a + 0.5 * gap;
            let middle = (on_a + on_b) * 0.5;
            touch.put(Point {
                at: middle + way * (level - middle.dot(way)),
                gap,
                name,
            });
        }
    }
    touch
}
