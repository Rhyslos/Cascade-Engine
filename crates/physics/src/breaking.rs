//! Shapes broken: an outline, holes and all, sliced along a line or
//! shattered round some places. The parts fill the whole exactly, and each is
//! an outline itself, holes and all.

use crate::cutting::{cut, is_inside, tidied};
use crate::maths::{V2, v2};
use crate::shapes::Unfit;
use std::collections::BTreeMap;

/// Smaller than this, in square units, a part is dust: it's left out.
const DUST: f32 = 1.0e-4;

/// One part: its outline, anticlockwise, and its holes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Broken {
    /// Its outline.
    pub points: Vec<V2>,
    /// Its holes.
    pub holes: Vec<Vec<V2>>,
    /// The plain pieces it's made of.
    pub pieces: Vec<Vec<V2>>,
}

impl Broken {
    /// How big it is, in square units.
    pub fn area(&self) -> f32 {
        self.pieces.iter().map(|p| area(p)).sum()
    }

    /// Its middle, by weight.
    pub fn middle(&self) -> V2 {
        let bulks = self.pieces.iter().map(|p| crate::shapes::bulk_inside(p));
        let (whole, sum) = bulks.fold((0.0, V2::ZERO), |(whole, sum), b| {
            (whole + b.area, sum + b.middle * b.area)
        });
        sum * (1.0 / crate::maths::most(whole, 1.0e-9))
    }
}

fn area(points: &[V2]) -> f32 {
    let Some(first) = points.first() else {
        return 0.0;
    };
    let corners = points.windows(2);
    corners
        .map(|p| (p[0] - *first).cross(p[1] - *first) * 0.5)
        .sum()
}

/// A place as its bits, the same for two that are just the same.
type Same = (u32, u32);

fn same(p: V2) -> Same {
    // Nought and its opposite are one place.
    ((p.x + 0.0).to_bits(), (p.y + 0.0).to_bits())
}

/// The half of the plain piece `points` on the left of the line through `at`
/// going `way`. Where the line crosses a side comes out just the same from
/// either end of it, so what neighbours share they go on sharing.
fn half(points: &[V2], at: V2, way: V2) -> Vec<V2> {
    let within = |p: V2| way.cross(p - at);
    let mut left = Vec::with_capacity(points.len() + 1);
    for n in 0..points.len() {
        let (p, q) = (points[n], points[(n + 1) % points.len()]);
        let (at_p, at_q) = (within(p), within(q));
        if at_p >= 0.0 {
            left.push(p);
        }
        if (at_p > 0.0 && at_q < 0.0) || (at_p < 0.0 && at_q > 0.0) {
            let ((a, at_a), (b, at_b)) = if (p.x, p.y) < (q.x, q.y) {
                ((p, at_p), (q, at_q))
            } else {
                ((q, at_q), (p, at_p))
            };
            left.push(a + (b - a) * (at_a / (at_a - at_b)));
        }
    }
    left.dedup_by(|a, b| same(*a) == same(*b));
    while left.len() > 1 && same(left[0]) == same(left[left.len() - 1]) {
        left.pop();
    }
    if left.len() < 3 { Vec::new() } else { left }
}

/// The outlines round `pieces`, plain pieces that share whole sides: what two
/// share isn't an edge.
fn joined(pieces: &[Vec<V2>]) -> Vec<Broken> {
    let mut sides: BTreeMap<(Same, Same), (V2, V2)> = BTreeMap::new();
    for piece in pieces {
        for n in 0..piece.len() {
            let (a, b) = (piece[n], piece[(n + 1) % piece.len()]);
            if sides.remove(&(same(b), same(a))).is_none() {
                sides.insert((same(a), same(b)), (a, b));
            }
        }
    }
    let mut rings: Vec<Vec<V2>> = Vec::new();
    while let Some((key, (from, to))) = sides.pop_first() {
        let mut ring = vec![from];
        let (start, mut at, mut way) = (key.0, to, to - from);
        while same(at) != start {
            ring.push(at);
            // Of the sides that go on from here, the one farthest to the
            // right: rings that touch at a corner stay two.
            let next = sides
                .range((same(at), (0, 0))..=(same(at), (u32::MAX, u32::MAX)))
                .map(|(key, (_, to))| (*key, *to))
                .min_by(|a, b| {
                    let turn = |to: V2| {
                        let by = to - at;
                        crate::maths::angle_of(way.cross(by), way.dot(by))
                    };
                    turn(a.1).total_cmp(&turn(b.1))
                });
            let Some((key, to)) = next else {
                break;
            };
            sides.remove(&key);
            (way, at) = (to - at, to);
        }
        if ring.len() > 2 {
            rings.push(ring);
        }
    }
    let (outer, inner): (Vec<_>, Vec<_>) = rings.into_iter().partition(|r| area(r) > 0.0);
    let mut made: Vec<Broken> = outer
        .into_iter()
        .map(|points| Broken {
            points,
            ..Broken::default()
        })
        .collect();
    for hole in inner {
        // A place just inside it, off its first side.
        let (a, b) = (hole[0], hole[1]);
        let near = (a + b) * 0.5 + (b - a).left() * 1.0e-3;
        let holds = |b: &&mut Broken| is_inside(&b.points, near);
        let whose = made
            .iter_mut()
            .filter(|b| holds(b))
            .min_by(|a, b| area(&a.points).total_cmp(&area(&b.points)));
        if let Some(whose) = whose {
            whose.holes.push(hole);
        }
    }
    for piece in pieces {
        let middle = piece.iter().fold(V2::ZERO, |sum, p| sum + *p) * (1.0 / piece.len() as f32);
        let holds = |b: &&mut Broken| is_inside(&b.points, middle);
        let whose = made
            .iter_mut()
            .filter(|b| holds(b))
            .min_by(|a, b| area(&a.points).total_cmp(&area(&b.points)));
        if let Some(whose) = whose {
            whose.pieces.push(piece.clone());
        }
    }
    for one in &mut made {
        one.points = tidied(&one.points);
        for hole in &mut one.holes {
            *hole = tidied(hole);
        }
        one.holes.retain(|h| h.len() > 2);
    }
    made.retain(|one| one.points.len() > 2 && one.area() > DUST);
    made
}

/// `points` less its `holes`, in pieces that don't bend inwards.
pub fn plain_pieces(points: &[V2], holes: &[Vec<V2>]) -> Result<Vec<Vec<V2>>, Unfit> {
    let bits = cut(points, holes)?;
    Ok(bits.iter().map(|b| b.corners().to_vec()).collect())
}

/// `points` less its `holes`, cut along the line through `at` going `way`:
/// what's on its left first.
pub fn sliced(points: &[V2], holes: &[Vec<V2>], at: V2, way: V2) -> Result<Vec<Broken>, Unfit> {
    let pieces = plain_pieces(points, holes)?;
    let side = |way: V2| {
        let halves = pieces.iter().map(|p| half(p, at, way));
        joined(&halves.filter(|p| p.len() > 2).collect::<Vec<_>>())
    };
    let mut made = side(way);
    made.extend(side(-way));
    Ok(made)
}

/// `points` less its `holes`, shattered: each part is what's nearest one of
/// `round`.
pub fn shattered(points: &[V2], holes: &[Vec<V2>], round: &[V2]) -> Result<Vec<Broken>, Unfit> {
    let pieces = plain_pieces(points, holes)?;
    let mut made = Vec::new();
    for (n, own) in round.iter().enumerate() {
        let mut cell = pieces.clone();
        for (m, other) in round.iter().enumerate() {
            if m == n || own == other {
                continue;
            }
            // Between two places the line is the same from either side.
            let (a, b) = if n < m { (own, other) } else { (other, own) };
            let (middle, by) = ((*a + *b) * 0.5, *b - *a);
            let way = if n < m { by.left() } else { by.right() };
            cell = cell
                .iter()
                .map(|p| half(p, middle, way))
                .filter(|p| p.len() > 2)
                .collect();
        }
        made.extend(joined(&cell));
    }
    Ok(made)
}

/// The box of a shape, low and high.
pub fn box_of(points: &[V2]) -> (V2, V2) {
    let first = points.first().copied().unwrap_or(v2(0.0, 0.0));
    let low = points.iter().fold(first, |low, p| low.least(*p));
    let high = points.iter().fold(first, |high, p| high.most(*p));
    (low, high)
}

#[cfg(test)]
#[path = "breaking_tests.rs"]
mod tests;
