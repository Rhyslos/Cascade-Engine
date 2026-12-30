//! The project's own models along a line in a 3D level: one after another, or bent with
//! it, cut finer where it bends so they never look chopped.

use crate::in3d::{V3, along, cross, length};
use crate::laid3::{Along3, Runs3, up_at};
use crate::lines3::{Stop3, stop_at};
use std::sync::Arc;

/// The most copies of one that lie along a line.
pub const MOST_COPIES: usize = 2_000;
/// The most triangles one makes along a line: past that it stops short.
const MOST_TRIANGLES: usize = 400_000;

/// Where a copy stands: where one unit along its own x, y and z goes, and its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Copy3 {
    /// Where one unit along its own x, y and z goes.
    pub ways: [V3; 3],
    /// Its place.
    pub at: V3,
}

impl Copy3 {
    /// Where what's at `own` in it is.
    pub fn point(&self, own: V3) -> V3 {
        (0..3).fold(self.at, |at, n| along(at, self.ways[n], own[n]))
    }
}

/// A corner of a model: where it is, which way it's turned, and what's halfway between
/// two's halfway along: its place on the picture and its colour.
pub type Own3 = (V3, V3, [f32; 6]);

/// How a model is bent along a line.
#[derive(Debug, Clone)]
pub struct Bent3 {
    stops: Arc<[Stop3]>,
    ups: Vec<V3>,
    closed: bool,
    /// Where along the line each piece begins and ends.
    pieces: Vec<[f32; 2]>,
    own: Turned,
    beside: [f32; 2],
}

/// How a model lies along a line.
#[derive(Debug, Clone)]
pub enum Mine3 {
    /// One after another.
    Copies(Vec<Copy3>),
    /// Bent with it.
    Bent(Bent3),
}

/// A model turned and sized to lie along a line, and where it begins and ends that way.
#[derive(Debug, Clone, Copy)]
struct Turned {
    sine: f32,
    cosine: f32,
    size: f32,
    from: f32,
    long: f32,
}

impl Turned {
    fn new(own: &Along3, [low, high]: [V3; 2]) -> Self {
        let turned = own.turned.unwrap_or_else(|| turned_along([low, high]));
        let (sine, cosine) = turned.to_radians().sin_cos();
        let mut made = Self {
            sine,
            cosine,
            size: own.scale,
            from: 0.0,
            long: 0.0,
        };
        let ends = (0..4).map(|n| {
            let x = if n & 1 == 0 { low[0] } else { high[0] };
            let z = if n & 2 == 0 { low[2] } else { high[2] };
            made.turn([x, 0.0, z])[2] * made.size
        });
        let [from, to] = ends.fold([f32::MAX, f32::MIN], |[a, b], v| [a.min(v), b.max(v)]);
        (made.from, made.long) = (from, (to - from).max(0.01));
        made
    }

    fn turn(&self, [x, y, z]: V3) -> V3 {
        [
            x * self.cosine + z * self.sine,
            y,
            z * self.cosine - x * self.sine,
        ]
    }

    /// Where a copy stands whose own right, up and ahead go `right`, `up` and `ahead`.
    fn copy(&self, at: V3, [right, up, ahead]: [V3; 3]) -> Copy3 {
        let s = self.size;
        let mix = |a: f32, b: f32| [0, 1, 2].map(|n| (right[n] * a + ahead[n] * b) * s);
        Copy3 {
            ways: [
                mix(self.cosine, -self.sine),
                up.map(|v| v * s),
                mix(self.sine, self.cosine),
            ],
            at,
        }
    }
}

/// How far the model of a box from `low` to `high` is turned for its long side to go along
/// a line, in degrees.
pub fn turned_along([low, high]: [V3; 2]) -> f32 {
    if high[0] - low[0] > 1.01 * (high[2] - low[2]) {
        90.0
    } else {
        0.0
    }
}

/// How long the model of a box from `low` to `high` is along the line, as `own` has it.
pub fn long_along(own: &Along3, bounds: [V3; 2]) -> f32 {
    Turned::new(own, bounds).long
}

impl Mine3 {
    /// The model with a box from the first of `bounds` to the last, and so many
    /// `triangles`, as `own` has it along a line.
    pub(crate) fn of(
        stops: &Arc<[Stop3]>,
        closed: bool,
        own: &Along3,
        bounds: [V3; 2],
        triangles: usize,
    ) -> Self {
        let turned = Turned::new(own, bounds);
        let whole = stops.last().map_or(0.0, |stop| stop.far);
        let every = if own.every > 0.0 {
            own.every.max(0.05)
        } else {
            turned.long
        };
        let most = (MOST_TRIANGLES / triangles.max(1)).clamp(1, MOST_COPIES);
        let count = if own.loose {
            (whole / every + 1.0e-3).floor()
        } else {
            (whole / every).round().max(1.0)
        };
        let count = (count as usize).min(most);
        let each = if own.loose || count == most {
            every
        } else {
            whole / count as f32
        };
        let touches = every <= 1.02 * turned.long;
        if !own.repeats {
            let piece = |n: usize| {
                let from = n as f32 * each;
                // One that's shorter than there's room for isn't stretched over it.
                let long = if touches { each } else { turned.long };
                [from, from + long]
            };
            return Self::Bent(Bent3 {
                ups: stops.iter().map(|stop| up_at(stop, Runs3::Wall)).collect(),
                stops: Arc::clone(stops),
                closed,
                pieces: (0..count).map(piece).collect(),
                own: turned,
                beside: own.beside,
            });
        }
        let up = [0.0, 1.0, 0.0];
        let on = |far: f32| {
            let stop = stop_at(stops, closed, far)?;
            let at = along(stop.at, stop.right, own.beside[0]);
            Some((along(at, up_at(&stop, Runs3::Wall), own.beside[1]), stop))
        };
        let copy = |n: usize| {
            let [from, to] = [n, n + 1].map(|n| n as f32 * each);
            if touches && !own.straight {
                // From one place on it to the next, upright: they meet at their ends.
                let (a, b) = (on(from)?.0, on(to.min(whole))?.0);
                let by = along(b, a, -1.0);
                let far = length(by);
                if far < 1.0e-4 {
                    return None;
                }
                let stretch = far / turned.long;
                let ahead = by.map(|v| v / far * stretch);
                let right = cross(up, by);
                let level = length(right);
                if level < 1.0e-4 * far {
                    return None;
                }
                let right = right.map(|v| v / level);
                let at = along(a, ahead, -turned.from);
                return Some(turned.copy(at, [right, up, ahead]));
            }
            let (at, stop) = on(0.5 * (from + to))?;
            let ways = if own.straight {
                [[1.0, 0.0, 0.0], up, [0.0, 0.0, 1.0]]
            } else {
                [stop.right, up, cross(stop.right, up)]
            };
            Some(turned.copy(at, ways))
        };
        Self::Copies((0..count).filter_map(copy).collect())
    }

    /// The model's triangles as they lie along the line, each corner's rest with it.
    pub fn lay(&self, corners: &[Own3], triangles: &[[u32; 3]]) -> (Vec<Own3>, Vec<[u32; 3]>) {
        match self {
            Self::Bent(bent) => bent.lay(corners, triangles),
            Self::Copies(copies) => {
                let mut made = (Vec::new(), Vec::new());
                for copy in copies {
                    let first = made.0.len() as u32;
                    made.0.extend(
                        corners
                            .iter()
                            .map(|(at, out, rest)| (copy.point(*at), *out, *rest)),
                    );
                    let moved = triangles.iter().map(|three| three.map(|n| n + first));
                    made.1.extend(moved);
                }
                made
            }
        }
    }
}

fn between(a: &Own3, b: &Own3, share: f32) -> Own3 {
    let mix = |a: V3, b: V3| along(a, along(b, a, -1.0), share);
    let mut rest = a.2;
    for (own, other) in rest.iter_mut().zip(b.2) {
        *own += (other - *own) * share;
    }
    (mix(a.0, b.0), mix(a.1, b.1), rest)
}

impl Bent3 {
    /// A corner that's `far` along the line and to the right and up from it, turned `out`.
    fn put(&self, [x, y, far]: V3, out: V3, near: usize) -> (V3, V3) {
        let last = self.stops.len() - 1;
        let n = near.min(last - 1);
        let (a, b) = (&self.stops[n], &self.stops[n + 1]);
        let share = ((far - a.far) / (b.far - a.far).max(1.0e-6)).clamp(0.0, 1.0);
        let mix = |a: V3, b: V3| along(a, along(b, a, -1.0), share);
        let up = mix(self.ups[n], self.ups[n + 1]);
        let at = along(mix(a.at, b.at), mix(a.across, b.across), x + self.beside[0]);
        let at = along(at, up, y + self.beside[1]);
        let (right, ahead) = (mix(a.right, b.right), mix(a.ahead, b.ahead));
        let lit = [0, 1, 2].map(|k| right[k] * out[0] + up[k] * out[1] + ahead[k] * out[2]);
        let long = length(lit).max(1.0e-6);
        (at, lit.map(|v| v / long))
    }

    fn lay(&self, corners: &[Own3], triangles: &[[u32; 3]]) -> (Vec<Own3>, Vec<[u32; 3]>) {
        let mut made = (Vec::new(), Vec::new());
        if self.stops.len() < 2 {
            return made;
        }
        let turned: Vec<Own3> = corners
            .iter()
            .map(|(at, out, rest)| {
                let at = self.own.turn(*at).map(|v| v * self.own.size);
                (at, self.own.turn(*out), *rest)
            })
            .collect();
        let whole = self.stops[self.stops.len() - 1].far;
        for [from, to] in &self.pieces {
            let stretch = (to - from) / self.own.long;
            let end = if self.closed { whole } else { to.min(whole) };
            let first = self.stops.partition_point(|stop| stop.far <= *from);
            for three in triangles {
                let own = three.map(|n| {
                    let ([x, y, z], out, rest) = turned[n as usize];
                    let far = from + (z - self.own.from) * stretch;
                    ([x, y, far.min(end)], out, rest)
                });
                self.lay_one(&own, first, &mut made);
            }
        }
        made
    }

    /// Lays one triangle, cut where the line's places are: `first` is the first place past
    /// where its piece begins.
    fn lay_one(&self, own: &[Own3; 3], first: usize, made: &mut (Vec<Own3>, Vec<[u32; 3]>)) {
        let far = own.map(|corner| corner.0[2]);
        let least = far[0].min(far[1]).min(far[2]);
        let most = far[0].max(far[1]).max(far[2]);
        let last = self.stops.len() - 1;
        let mut n = first;
        while n < last && self.stops[n].far <= least {
            n += 1;
        }
        let mut left = own.to_vec();
        while left.len() >= 3 {
            // What's before the place `n`, between it and the one before.
            let edge = self.stops[n.min(last)].far;
            let is_last = n >= last || most <= edge;
            let (before, after) = if is_last {
                (std::mem::take(&mut left), Vec::new())
            } else {
                cut(&left, edge)
            };
            left = after;
            if before.len() >= 3 {
                let first = made.0.len() as u32;
                for (at, out, rest) in &before {
                    let (at, out) = self.put(*at, *out, n.max(1) - 1);
                    made.0.push((at, out, *rest));
                }
                for k in 1..before.len() as u32 - 1 {
                    made.1.push([first, first + k, first + k + 1]);
                }
            }
            n += 1;
            // Two at one place, where it turns at once.
            while n < last && self.stops[n].far <= edge {
                n += 1;
            }
        }
    }
}

/// What of the outline `round` is before `edge` along, and what's after.
fn cut(round: &[Own3], edge: f32) -> (Vec<Own3>, Vec<Own3>) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    for (n, a) in round.iter().enumerate() {
        let b = &round[(n + 1) % round.len()];
        let (from, to) = (a.0[2] - edge, b.0[2] - edge);
        if from <= 0.0 {
            before.push(*a);
        }
        if from >= 0.0 {
            after.push(*a);
        }
        if from * to < 0.0 {
            let mut on = between(a, b, from / (from - to));
            on.0[2] = edge;
            before.push(on);
            after.push(on);
        }
    }
    let has_room = |round: &[Own3]| round.iter().any(|at| (at.0[2] - edge).abs() > 1.0e-6);
    if !has_room(&before) {
        before.clear();
    }
    if !has_room(&after) {
        after.clear();
    }
    (before, after)
}

#[cfg(test)]
#[path = "mine3_tests.rs"]
mod tests;
