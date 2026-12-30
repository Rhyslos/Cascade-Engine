//! An outline made into plain pieces: tidied, its holes joined to its
//! edge, cut into triangles, and those put back together while they still
//! bend outwards everywhere.

use crate::maths::{V2, v2};
use crate::shapes::{Bit, MOST_CORNERS, MOST_POINTS, SLOP, Unfit};

/// The area `points` go round: over 0 if they run anticlockwise.
pub fn area(points: &[V2]) -> f32 {
    let Some(from) = points.first().copied() else {
        return 0.0;
    };
    let twice: f32 = (0..points.len())
        .map(|n| (points[n] - from).cross(points[(n + 1) % points.len()] - from))
        .sum();
    twice * 0.5
}

/// How far `p` is from the line through `a` and `b`, over 0 on its left.
fn off_line(a: V2, b: V2, p: V2) -> f64 {
    let (dx, dy) = (
        f64::from(b.x) - f64::from(a.x),
        f64::from(b.y) - f64::from(a.y),
    );
    let (px, py) = (
        f64::from(p.x) - f64::from(a.x),
        f64::from(p.y) - f64::from(a.y),
    );
    dx * py - dy * px
}

/// `points` without those too close to the one before, or in the middle
/// of a straight side.
pub fn tidied(points: &[V2]) -> Vec<V2> {
    let mut kept: Vec<V2> = Vec::with_capacity(points.len());
    for p in points {
        if kept.last().is_none_or(|last| (*p - *last).length() >= SLOP) {
            kept.push(*p);
        }
    }
    while kept.len() > 1 && (kept[0] - kept[kept.len() - 1]).length() < SLOP {
        kept.pop();
    }
    let mut n = 0;
    while kept.len() > 3 && n < kept.len() {
        let count = kept.len();
        let (a, p, b) = (
            kept[(n + count - 1) % count],
            kept[n],
            kept[(n + 1) % count],
        );
        let (way, long) = (b - a).direction();
        let straight = long > 0.0 && way.cross(p - a).abs() < SLOP * 0.2;
        if straight && (p - a).dot(b - p) > 0.0 {
            kept.remove(n);
            n = n.saturating_sub(1);
        } else {
            n += 1;
        }
    }
    kept
}

/// Whether the lines `a` to `b` and `c` to `d` cross or touch.
fn cross(a: V2, b: V2, c: V2, d: V2) -> bool {
    let (abc, abd) = (off_line(a, b, c), off_line(a, b, d));
    let (cda, cdb) = (off_line(c, d, a), off_line(c, d, b));
    if ((abc > 0.0) != (abd > 0.0)) && ((cda > 0.0) != (cdb > 0.0)) {
        return true;
    }
    let on = |a: V2, b: V2, p: V2, off: f64| {
        off == 0.0
            && p.x >= a.x.min_of(b.x)
            && p.x <= a.x.max_of(b.x)
            && p.y >= a.y.min_of(b.y)
            && p.y <= a.y.max_of(b.y)
    };
    on(a, b, c, abc) || on(a, b, d, abd) || on(c, d, a, cda) || on(c, d, b, cdb)
}

trait Of {
    fn min_of(self, other: Self) -> Self;
    fn max_of(self, other: Self) -> Self;
}

impl Of for f32 {
    fn min_of(self, other: f32) -> f32 {
        crate::maths::least(self, other)
    }
    fn max_of(self, other: f32) -> f32 {
        crate::maths::most(self, other)
    }
}

/// Where `rings` first cross themselves or each other, if they do.
pub fn crossing(rings: &[&[V2]]) -> Option<V2> {
    let sides: Vec<(usize, usize, usize, V2, V2)> = rings
        .iter()
        .enumerate()
        .flat_map(|(r, ring)| {
            let count = ring.len();
            (0..count).map(move |n| (r, n, count, ring[n], ring[(n + 1) % count]))
        })
        .collect();
    for (i, (ring, n, count, a, b)) in sides.iter().enumerate() {
        for (other, m, _, c, d) in &sides[i + 1..] {
            let neighbours = ring == other && (n + 1 == *m || (*n == 0 && *m + 1 == *count));
            if !neighbours && cross(*a, *b, *c, *d) {
                return Some(*c);
            }
            // Neighbours cross only by folding straight back.
            if neighbours {
                let (p, q, joint) = if n + 1 == *m {
                    (*a, *d, *b)
                } else {
                    (*b, *c, *a)
                };
                let (u, v) = (p - joint, q - joint);
                if u.cross(v) == 0.0 && u.dot(v) > 0.0 {
                    return Some(joint);
                }
            }
        }
    }
    None
}

/// Whether `p` is inside `ring`.
pub fn is_inside(ring: &[V2], p: V2) -> bool {
    let mut inside = false;
    for n in 0..ring.len() {
        let (a, b) = (ring[n], ring[(n + 1) % ring.len()]);
        if (a.y > p.y) != (b.y > p.y) && (off_line(a, b, p) > 0.0) == (b.y > a.y) {
            inside = !inside;
        }
    }
    inside
}

/// `points`, an outline drawn any way that doesn't cross itself, as pieces that
/// don't bend inwards, each going round the way x goes to y: or why it can't be.
pub fn pieces(points: &[[f32; 2]]) -> Result<Vec<Vec<[f32; 2]>>, Unfit> {
    let points: Vec<V2> = points.iter().map(|p| V2::from(*p)).collect();
    let bits = cut(&points, &[])?;
    let corners = |bit: &Bit| {
        let all = &bit.points[..usize::from(bit.count)];
        all.iter().map(|p| [p.x, p.y]).collect()
    };
    Ok(bits.iter().map(corners).collect())
}

/// The bits filling `points` less its `holes`.
pub(crate) fn cut(points: &[V2], holes: &[Vec<V2>]) -> Result<Vec<Bit>, Unfit> {
    if points.len() + holes.iter().map(Vec::len).sum::<usize>() > MOST_POINTS {
        return Err(Unfit(format!(
            "The outline has more than {MOST_POINTS} points: draw it with fewer."
        )));
    }
    let ring = tidied(points);
    if holes.is_empty()
        && let Some(bit) = four_sided(&ring)
    {
        return Ok(vec![bit]);
    }
    cut_tidied(ring, holes)
}

/// The one bit `ring` is, for one of four corners that all bend outwards well
/// enough: the very bit [`cut_tidied`] makes of it, found at once.
fn four_sided(ring: &[V2]) -> Option<Bit> {
    let mut ring: [V2; 4] = ring.try_into().ok()?;
    if area(&ring).abs() < SLOP * SLOP {
        return None;
    }
    if area(&ring) < 0.0 {
        ring.reverse();
    }
    let mut best: Option<(usize, f64)> = None;
    for n in 0..4 {
        let (twice, longest) = ear(ring[(n + 3) % 4], ring[n], ring[(n + 1) % 4]);
        let good = twice / longest;
        // Not nearly straight, nor nearly folded back.
        if good.is_nan() || good < 1.0e-3 {
            return None;
        }
        if best.is_none_or(|(_, g)| good > g) {
            best = Some((n, good));
        }
    }
    let (n, _) = best?;
    let piece = [0, 1, 2, 3].map(|k| (n + 3 + k) % 4);
    bends_out(&ring, &piece).then(|| Bit::from_points(&piece.map(|n| ring[n]), 0.0))
}

/// Twice how big the corner `a` to `b` to `c` is, less than nothing for one
/// that bends in, and its longest side by itself.
fn ear(a: V2, b: V2, c: V2) -> (f64, f64) {
    let longest = [b - a, c - b, a - c]
        .map(|side| f64::from(side.length_squared()))
        .into_iter()
        .fold(0.0, |a: f64, b| if b > a { b } else { a });
    (off_line(a, b, c), longest)
}

/// Whether the piece of `ring` with these corners bends outwards at each.
fn bends_out(ring: &[V2], piece: &[usize]) -> bool {
    let count = piece.len();
    (0..count).all(|n| {
        let (a, b, c) = (
            ring[piece[n]],
            ring[piece[(n + 1) % count]],
            ring[piece[(n + 2) % count]],
        );
        let (way, _) = (b - a).direction();
        way.cross(c - b) > -1.0e-5 && way.dot(c - b) > -(c - b).length() * 0.9999
    })
}

/// As [`cut`], of points already tidied.
fn cut_tidied(mut ring: Vec<V2>, holes: &[Vec<V2>]) -> Result<Vec<Bit>, Unfit> {
    let crossed = |rings: &[&[V2]]| match crossing(rings) {
        Some(at) => Err(Unfit(format!(
            "The outline crosses itself near {:.2}, {:.2}: move a point there.",
            at.x, at.y
        ))),
        None => Ok(()),
    };
    crossed(&[&ring])?;
    if ring.len() < 3 || area(&ring).abs() < SLOP * SLOP {
        return Err(Unfit::new(
            "The outline has no inside: give it more points.",
        ));
    }
    if area(&ring) < 0.0 {
        ring.reverse();
    }
    let mut inner: Vec<Vec<V2>> = holes
        .iter()
        .map(|h| tidied(h))
        .filter(|h| h.len() >= 3 && area(h).abs() > SLOP * SLOP)
        .collect();
    for hole in &mut inner {
        if area(hole) > 0.0 {
            hole.reverse();
        }
    }
    let mut rings: Vec<&[V2]> = vec![&ring];
    rings.extend(inner.iter().map(Vec::as_slice));
    crossed(&rings)?;
    if inner.iter().any(|h| !is_inside(&ring, h[0])) {
        return Err(Unfit::new("A hole is outside the outline: move it in."));
    }
    let whole: f32 = area(&ring) + inner.iter().map(|h| area(h)).sum::<f32>();
    let (joined, bridges) = with_holes(ring, inner);
    let pieces = joined_up(&joined, triangles(&joined));
    let count = joined.len();
    let bits: Vec<Bit> = pieces
        .iter()
        .map(|piece| {
            let corners: Vec<V2> = piece.iter().map(|n| joined[*n]).collect();
            let mut bit = Bit::from_points(&corners, 0.0);
            for (n, from) in piece.iter().enumerate() {
                let to = piece[(n + 1) % piece.len()];
                let is_edge = to == (from + 1) % count && !bridges.contains(from);
                if !is_edge {
                    bit.inside |= 1 << n;
                }
            }
            bit
        })
        .collect();
    let filled: f32 = pieces
        .iter()
        .map(|p| area(&p.iter().map(|n| joined[*n]).collect::<Vec<_>>()))
        .sum();
    if (filled - whole).abs() > whole * 0.01 {
        return Err(Unfit::new(
            "The outline is too tangled to fill: draw it with fewer, clearer points.",
        ));
    }
    Ok(bits)
}

/// One outline going round `points` and in round each of `holes`, joined by
/// bridges there and back: for whatever asks a shape's edge and inside point
/// to point. `points` as they are without holes.
pub fn one_ring(points: &[V2], holes: &[Vec<V2>]) -> Vec<V2> {
    if holes.is_empty() {
        return points.to_vec();
    }
    let mut ring = tidied(points);
    if area(&ring) < 0.0 {
        ring.reverse();
    }
    let mut inner: Vec<Vec<V2>> = holes.iter().map(|h| tidied(h)).collect();
    inner.retain(|h| h.len() >= 3);
    for hole in &mut inner {
        if area(hole) > 0.0 {
            hole.reverse();
        }
    }
    with_holes(ring, inner).0
}

/// One ring round everything, each hole joined to it by a bridge there and
/// back; and the ring's sides that are bridges, by their first point.
fn with_holes(mut ring: Vec<V2>, mut holes: Vec<Vec<V2>>) -> (Vec<V2>, Vec<usize>) {
    // The rightmost first, so each bridge meets only what's joined already.
    let rightmost = |hole: &[V2]| {
        let mut best = 0;
        for (n, p) in hole.iter().enumerate() {
            if p.x > hole[best].x {
                best = n;
            }
        }
        best
    };
    holes.sort_by(|a, b| b[rightmost(b)].x.total_cmp(&a[rightmost(a)].x));
    let mut bridges: Vec<usize> = Vec::new();
    for hole in holes {
        let from = rightmost(&hole);
        let start = hole[from];
        // The nearest corner of the ring that nothing stands between.
        let mut order: Vec<usize> = (0..ring.len()).collect();
        order.sort_by(|a, b| {
            let far = |n: usize| (ring[n] - start).length_squared();
            far(*a).total_cmp(&far(*b)).then(a.cmp(b))
        });
        let clear = |to: usize| {
            let end = ring[to];
            let crosses = |r: &[V2]| {
                (0..r.len()).any(|n| {
                    let (a, b) = (r[n], r[(n + 1) % r.len()]);
                    a != end && b != end && a != start && b != start && cross(start, end, a, b)
                })
            };
            // Into the ring's inside at that corner.
            let count = ring.len();
            let (before, after) = (ring[(to + count - 1) % count], ring[(to + 1) % count]);
            let into = if off_line(before, end, after) >= 0.0 {
                off_line(before, end, start) > 0.0 && off_line(end, after, start) > 0.0
            } else {
                off_line(before, end, start) > 0.0 || off_line(end, after, start) > 0.0
            };
            into && !crosses(&ring) && !crosses(&hole)
        };
        let Some(to) = order.into_iter().find(|n| clear(*n)) else {
            continue;
        };
        let mut joined: Vec<V2> = Vec::with_capacity(ring.len() + hole.len() + 2);
        joined.extend_from_slice(&ring[..=to]);
        joined.extend((0..=hole.len()).map(|n| hole[(from + n) % hole.len()]));
        joined.extend_from_slice(&ring[to..]);
        let added = hole.len() + 2;
        for b in &mut bridges {
            if *b >= to {
                *b += added;
            }
        }
        bridges.push(to);
        bridges.push(to + hole.len() + 1);
        ring = joined;
    }
    (ring, bridges)
}

/// How a corner of a ring would do as the next triangle cut off it.
#[derive(Clone, Copy)]
enum Ear {
    /// It bends in, or is flat.
    BendsIn,
    /// This other corner is in the way.
    Holds(usize),
    /// Nothing is, and how wide its thinnest corner is.
    Good(f64),
}

/// How the corner `n` of what's `left` of `ring` would do.
fn ear_at(ring: &[V2], left: &[usize], n: usize) -> Ear {
    let count = left.len();
    let [pa, pb, pc] = [n + count - 1, n, n + 1].map(|k| ring[left[k % count]]);
    let (twice, longest) = ear(pa, pb, pc);
    if twice <= 0.0 {
        return Ear::BendsIn;
    }
    let is_in = |o: &&usize| {
        let p = ring[**o];
        if p == pa || p == pb || p == pc {
            return false;
        }
        off_line(pa, pb, p) >= 0.0 && off_line(pb, pc, p) >= 0.0 && off_line(pc, pa, p) >= 0.0
    };
    match left.iter().find(is_in) {
        Some(o) => Ear::Holds(*o),
        None => Ear::Good(twice / longest),
    }
}

/// The ring cut into triangles, each by its corners' numbers.
fn triangles(ring: &[V2]) -> Vec<Vec<usize>> {
    let mut left: Vec<usize> = (0..ring.len()).collect();
    let mut found = Vec::with_capacity(ring.len());
    // Looked at again only where the last cut made a difference.
    let mut ears: Vec<Ear> = Vec::new();
    if left.len() > 3 {
        ears.extend((0..left.len()).map(|n| ear_at(ring, &left, n)));
    }
    while left.len() > 3 {
        let count = left.len();
        // The ear with the widest thinnest corner, so there are few slivers.
        let mut best: Option<(usize, f64)> = None;
        for (n, ear) in ears.iter().enumerate() {
            if let Ear::Good(good) = *ear
                && best.is_none_or(|(_, g)| good > g)
            {
                best = Some((n, good));
            }
        }
        // None that's an ear: a flat corner goes, or the first.
        let n = best.map_or_else(
            || {
                (0..count)
                    .find(|n| {
                        let at = |k: usize| ring[left[k % count]];
                        off_line(at(n + count - 1), at(*n), at(n + 1)) == 0.0
                    })
                    .unwrap_or(0)
            },
            |(n, _)| n,
        );
        if best.is_some() {
            found.push(vec![
                left[(n + count - 1) % count],
                left[n],
                left[(n + 1) % count],
            ]);
        }
        let gone = left.remove(n);
        ears.remove(n);
        let count = left.len();
        let beside = [(n + count - 1) % count, n % count];
        for (k, ear) in ears.iter_mut().enumerate() {
            let was_held = matches!(*ear, Ear::Holds(o) if o == gone);
            if was_held || beside.contains(&k) {
                *ear = ear_at(ring, &left, k);
            }
        }
    }
    if let [a, b, c] = left[..]
        && off_line(ring[a], ring[b], ring[c]) > 0.0
    {
        found.push(left);
    }
    found
}

/// `pieces` put together two by two while what's made bends outwards at
/// every corner and has few enough of them.
fn joined_up(ring: &[V2], mut pieces: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    let mut i = 0;
    while i < pieces.len() {
        let mut grew = false;
        'other: for j in i + 1..pieces.len() {
            let (p, q) = (&pieces[i], &pieces[j]);
            if p.len() + q.len() - 2 > MOST_CORNERS {
                continue;
            }
            for n in 0..p.len() {
                let (a, b) = (p[n], p[(n + 1) % p.len()]);
                let Some(m) = (0..q.len()).find(|m| q[*m] == b && q[(m + 1) % q.len()] == a) else {
                    continue;
                };
                let mut both: Vec<usize> = (1..=p.len()).map(|k| p[(n + k) % p.len()]).collect();
                both.extend((2..q.len()).map(|k| q[(m + k) % q.len()]));
                if bends_out(ring, &both) {
                    pieces[i] = both;
                    pieces.remove(j);
                    grew = true;
                    break 'other;
                }
                break;
            }
        }
        if !grew {
            i += 1;
        }
    }
    pieces
}

/// The corners round all of `points`, anticlockwise: what a string pulled
/// tight round them touches.
pub fn wrapped(points: &[V2]) -> Vec<V2> {
    let mut sorted: Vec<V2> = points.iter().copied().filter(|p| p.is_finite()).collect();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let half = |points: &mut dyn Iterator<Item = V2>| {
        let mut kept: Vec<V2> = Vec::new();
        for p in points {
            while kept.len() > 1 && off_line(kept[kept.len() - 2], kept[kept.len() - 1], p) <= 0.0 {
                kept.pop();
            }
            kept.push(p);
        }
        kept.pop();
        kept
    };
    let mut all = half(&mut sorted.iter().copied());
    all.extend(half(&mut sorted.iter().rev().copied()));
    all
}

/// A circle's outline with `corners` corners.
pub fn ring_of(at: V2, radius: f32, corners: usize) -> Vec<V2> {
    (0..corners)
        .map(|n| {
            let angle = 2.0 * crate::maths::HALF_TURN * n as f64 / corners as f64;
            let (s, c) = crate::maths::sine_and_cosine(angle);
            at + v2(c as f32, s as f32) * radius
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The same with every corner looked at anew after each cut.
    fn triangles_plainly(ring: &[V2]) -> Vec<Vec<usize>> {
        let mut left: Vec<usize> = (0..ring.len()).collect();
        let mut found = Vec::with_capacity(ring.len());
        while left.len() > 3 {
            let count = left.len();
            // The ear with the widest thinnest corner, so there are few slivers.
            let mut best: Option<(usize, f64)> = None;
            for n in 0..count {
                let (a, b, c) = (
                    left[(n + count - 1) % count],
                    left[n],
                    left[(n + 1) % count],
                );
                let (pa, pb, pc) = (ring[a], ring[b], ring[c]);
                let (twice, longest) = ear(pa, pb, pc);
                if twice <= 0.0 {
                    continue;
                }
                let holds_one = left.iter().any(|o| {
                    let p = ring[*o];
                    if p == pa || p == pb || p == pc {
                        return false;
                    }
                    off_line(pa, pb, p) >= 0.0
                        && off_line(pb, pc, p) >= 0.0
                        && off_line(pc, pa, p) >= 0.0
                });
                if holds_one {
                    continue;
                }
                let good = twice / longest;
                if best.is_none_or(|(_, g)| good > g) {
                    best = Some((n, good));
                }
            }
            // None that's an ear: a flat corner goes, or the first.
            let n = best.map_or_else(
                || {
                    (0..count)
                        .find(|n| {
                            let at = |k: usize| ring[left[k % count]];
                            off_line(at(n + count - 1), at(*n), at(n + 1)) == 0.0
                        })
                        .unwrap_or(0)
                },
                |(n, _)| n,
            );
            if best.is_some() {
                found.push(vec![
                    left[(n + count - 1) % count],
                    left[n],
                    left[(n + 1) % count],
                ]);
            }
            left.remove(n);
        }
        if let [a, b, c] = left[..]
            && off_line(ring[a], ring[b], ring[c]) > 0.0
        {
            found.push(left);
        }
        found
    }

    proptest! {
        /// Corners looked at again only where a cut made a difference, the same
        /// triangles come of it: of any ring, tangled ones and grids too.
        #[test]
        fn a_ring_is_cut_as_if_every_corner_was_looked_at_each_time(
            points in prop::collection::vec((-9.0_f32..9.0, -9.0_f32..9.0), 3..60),
            how in 0..3,
        ) {
            let points: Vec<V2> = points.iter().enumerate().map(|(n, (x, y))| match how {
                0 => v2(*x, *y),
                1 => v2(x.round(), y.round()),
                _ => {
                    let angle = n as f64 * 0.1;
                    let (s, c) = crate::maths::sine_and_cosine(angle);
                    v2(c as f32, s as f32) * (10.0 + x)
                }
            }).collect();
            prop_assert_eq!(triangles(&points), triangles_plainly(&points));
        }

        /// Four corners are cut at once into just what the long way makes.
        #[test]
        fn four_corners_are_cut_as_any_are(
            points in prop::collection::vec((-9.0_f32..9.0, -9.0_f32..9.0), 4),
            boxed in any::<bool>(),
            turn in -4.0_f32..4.0,
        ) {
            let points: Vec<V2> = if boxed {
                let turn = crate::maths::Turn::by(turn);
                let (at, size) = (points[0], (points[1].0.abs() + 0.1, points[2].1.abs() + 0.1));
                let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                let corner = |(x, y)| turn.turn(crate::maths::v2(x * size.0, y * size.1));
                corners.map(|c| corner(c) + crate::maths::v2(at.0, at.1)).to_vec()
            } else {
                points.iter().map(|p| crate::maths::v2(p.0, p.1)).collect()
            };
            let ring = tidied(&points);
            if let Some(bit) = four_sided(&ring) {
                let long = cut_tidied(ring, &[]).map_err(|why| why.0);
                prop_assert_eq!(long, Ok(vec![bit]));
            } else {
                prop_assert!(!boxed);
            }
        }
    }
}
