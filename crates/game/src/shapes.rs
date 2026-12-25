//! Drawn shapes: an outline of points, straight or bent between them, for a
//! screen's ellipses, lines and freehand shapes. Points are shares of the
//! box the shape is in, so it grows with it.

use serde::{Deserialize, Serialize};

/// The most points a shape has.
pub const MOST_POINTS: usize = 200;
/// The furthest a point or a bend may be, in shares of the box.
pub const FURTHEST: f32 = 100.0;
/// How many straight pieces a bend is drawn with.
const STEPS: usize = 20;
/// How far a bend's ends are for a quarter of a circle, of its radius.
const ROUND: f32 = 0.552_285;

/// A point of a shape, with where the line bends towards on each side of it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Point {
    /// Where it is: a share of the box across and down, from its top left.
    pub at: [f32; 2],
    /// Where the line coming to it bends from, from the point itself: none
    /// for a straight one.
    #[serde(default, skip_serializing_if = "is_straight")]
    pub before: [f32; 2],
    /// Where the line leaving it bends to, likewise.
    #[serde(default, skip_serializing_if = "is_straight")]
    pub after: [f32; 2],
}

fn is_straight(bend: &[f32; 2]) -> bool {
    *bend == [0.0, 0.0]
}

impl Point {
    /// A sharp point at `at`.
    pub fn sharp(at: [f32; 2]) -> Self {
        Self {
            at,
            ..Self::default()
        }
    }

    /// Whether the line bends at it.
    pub fn bends(&self) -> bool {
        !(is_straight(&self.before) && is_straight(&self.after))
    }

    /// Whether its numbers are real and within reach.
    pub fn usable(&self) -> bool {
        [self.at, self.before, self.after]
            .iter()
            .flatten()
            .all(|v| v.is_finite() && v.abs() <= FURTHEST)
    }
}

/// An ellipse filling its box: four points, bent round.
pub fn ellipse() -> Vec<Point> {
    let half = ROUND / 2.0;
    [
        ([0.5, 0.0], [half, 0.0]),
        ([1.0, 0.5], [0.0, half]),
        ([0.5, 1.0], [-half, 0.0]),
        ([0.0, 0.5], [0.0, -half]),
    ]
    .map(|(at, after)| Point {
        at,
        before: after.map(|v| -v),
        after,
    })
    .to_vec()
}

/// The outline of `points` in `rect` (left, top, width, height): its bends
/// as short straight pieces, back to the first point if it's `closed`.
pub fn outline(points: &[Point], closed: bool, rect: [f32; 4]) -> Vec<[f32; 2]> {
    let to = |p: [f32; 2]| [0, 1].map(|n| rect[n] + p[n] * rect[n + 2]);
    let add = |a: [f32; 2], b: [f32; 2]| [a[0] + b[0], a[1] + b[1]];
    let mut found: Vec<[f32; 2]> = points.first().map(|p| to(p.at)).into_iter().collect();
    let last = if closed {
        points.len()
    } else {
        points.len().saturating_sub(1)
    };
    for n in 0..last {
        let (from, next) = (points[n], points[(n + 1) % points.len()]);
        if is_straight(&from.after) && is_straight(&next.before) {
            found.push(to(next.at));
            continue;
        }
        let bend = [
            from.at,
            add(from.at, from.after),
            add(next.at, next.before),
            next.at,
        ];
        for step in 1..=STEPS {
            let t = step as f32 / STEPS as f32;
            let u = 1.0 - t;
            let share = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let at = [0, 1].map(|k| (0..4).map(|i| bend[i][k] * share[i]).sum());
            found.push(to(at));
        }
    }
    if closed && found.len() > 1 {
        // The way back ends where it began.
        found.pop();
    }
    found
}

/// The box round `outline`: left, top, width, height.
pub fn bounds(outline: &[[f32; 2]]) -> [f32; 4] {
    let mut low = [f32::INFINITY; 2];
    let mut high = [f32::NEG_INFINITY; 2];
    for p in outline {
        for n in 0..2 {
            low[n] = low[n].min(p[n]);
            high[n] = high[n].max(p[n]);
        }
    }
    if outline.is_empty() {
        return [0.0; 4];
    }
    [low[0], low[1], high[0] - low[0], high[1] - low[1]]
}

/// The inside of a closed `outline` as triangles, each three of its points
/// by their places: ears cut off one at a time. One that crosses itself is
/// filled as far as that goes.
pub fn triangles(outline: &[[f32; 2]]) -> Vec<[u32; 3]> {
    let turn = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let mut left: Vec<usize> = (0..outline.len()).collect();
    left.dedup_by(|a, b| outline[*a] == outline[*b]);
    let area: f32 = (0..outline.len())
        .map(|n| {
            let (a, b) = (outline[n], outline[(n + 1) % outline.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    if area < 0.0 {
        left.reverse();
    }
    let mut found = Vec::with_capacity(outline.len());
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|&n| {
            let [a, b, c] = [
                left[(n + count - 1) % count],
                left[n],
                left[(n + 1) % count],
            ];
            let [pa, pb, pc] = [a, b, c].map(|k| outline[k]);
            let inside = |p: [f32; 2]| {
                turn(pa, pb, p) >= 0.0 && turn(pb, pc, p) >= 0.0 && turn(pc, pa, p) >= 0.0
            };
            turn(pa, pb, pc) >= 0.0
                && !left
                    .iter()
                    .filter(|k| ![a, b, c].contains(k))
                    .map(|k| outline[*k])
                    .any(|p| ![pa, pb, pc].contains(&p) && inside(p))
        });
        // None left to cut: it crosses itself.
        let Some(n) = ear else {
            return found;
        };
        found.push([(n + count - 1) % count, n, (n + 1) % count].map(|k| left[k] as u32));
        left.remove(n);
    }
    if let [a, b, c] = left[..] {
        found.push([a, b, c].map(|k| k as u32));
    }
    found
}

/// Whether `at` is on a shape drawn as `outline`: inside it if it's
/// `closed`, or within `reach` of its line.
pub fn is_on(outline: &[[f32; 2]], closed: bool, at: [f32; 2], reach: f32) -> bool {
    if closed && crate::zones::inside_outline(outline, at) {
        return true;
    }
    let count = if closed {
        outline.len()
    } else {
        outline.len().saturating_sub(1)
    };
    (0..count).any(|n| {
        let (a, b) = (outline[n], outline[(n + 1) % outline.len()]);
        away(at, a, b) <= reach
    })
}

/// How far `p` is from the line between `a` and `b`.
fn away(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let line = [b[0] - a[0], b[1] - a[1]];
    let long = line[0] * line[0] + line[1] * line[1];
    let along = (p[0] - a[0]) * line[0] + (p[1] - a[1]) * line[1];
    let share = if long > 0.0 {
        (along / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let near = [a[0] + line[0] * share, a[1] + line[1] * share];
    (p[0] - near[0]).hypot(p[1] - near[1])
}

#[cfg(test)]
#[path = "shapes_tests.rs"]
mod tests;
