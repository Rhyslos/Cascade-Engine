//! The lines that show what shape something is: its edges, and for what has
//! none, rings round it.

use crate::maths::{M3, V3, v3};
use crate::shapes::{Convex, Shape};
use std::collections::BTreeMap;

/// Two sides that turn less than this from each other have no edge between
/// them: how much of one's way out is the other's.
const SMOOTH: f32 = 0.88;
/// Ground of more triangles than this isn't outlined.
const MOST: usize = 6_000;
/// How many lines a ring has.
const RING: usize = 24;

/// The lines that show `shape`, from its middle.
pub fn outline(shape: &Shape) -> Vec<[V3; 2]> {
    if matches!(shape, Shape::Ground(ground) if ground.count() > MOST) {
        return Vec::new();
    }
    let is_round = matches!(shape, Shape::Ball { .. } | Shape::Pill { .. });
    let lines = if is_round {
        Vec::new()
    } else {
        edges(shape.solid())
    };
    if lines.len() >= 3 {
        lines
    } else {
        rings(shape.solid())
    }
}

/// Where two sides of `solid` meet at an angle, or one ends.
fn edges(solid: &dyn Convex) -> Vec<[V3; 2]> {
    let bounds = solid.bounds(V3::ZERO, &M3::NONE);
    let fine = 1.0e4 / crate::maths::most((bounds.high - bounds.low).length(), 1.0e-6);
    let key = |p: V3| [p.x, p.y, p.z].map(|v| (v * fine).round() as i64);
    type Edge = ([i64; 3], [i64; 3]);
    let mut known: BTreeMap<Edge, ([V3; 2], V3, bool)> = BTreeMap::new();
    solid.skin(&mut |three| {
        let (out, size) = (three[1] - three[0]).cross(three[2] - three[0]).direction();
        if size <= 0.0 {
            return;
        }
        for n in 0..3 {
            let (a, b) = (three[n], three[(n + 1) % 3]);
            let ends = if key(a) < key(b) {
                (key(a), key(b))
            } else {
                (key(b), key(a))
            };
            known
                .entry(ends)
                .and_modify(|(_, way, is_edge)| *is_edge = way.dot(out) < SMOOTH)
                .or_insert(([a, b], out, true));
        }
    });
    let kept = known.into_values().filter(|(.., is_edge)| *is_edge);
    kept.map(|(ends, ..)| ends).collect()
}

/// Three rings round `solid`, each as far out as it goes that way.
fn rings(solid: &dyn Convex) -> Vec<[V3; 2]> {
    let mut lines = Vec::with_capacity(3 * RING);
    for plane in 0..3 {
        let at = |n: usize| {
            let turn = std::f64::consts::TAU * (n % RING) as f64 / RING as f64;
            let (s, c) = physics::maths::sine_and_cosine(turn);
            let (s, c) = (s as f32, c as f32);
            solid.farthest(match plane {
                0 => v3(s, c, 0.0),
                1 => v3(0.0, s, c),
                _ => v3(s, 0.0, c),
            })
        };
        lines.extend((0..RING).map(|n| [at(n), at(n + 1)]));
    }
    lines
}

#[cfg(test)]
#[path = "outlines_tests.rs"]
mod tests;
