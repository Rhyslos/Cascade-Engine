//! A solid wrapped round points, as cloth pulled tight: for rocks, furniture and
//! whatever else falls that's no plain shape.
//!
//! Corners are taken one at a time, each the one farthest out of what's there,
//! until nothing's farther out than a hair or there are enough. Flat sides made
//! of several triangles are joined, or things would shake standing on them.

use crate::maths::{V3, v3};
use crate::shapes::{Convex, MOST_CORNERS, SIZES, Unfit};
use crate::solids::Sided;

/// The most corners such a solid has.
pub const MOST_WRAPPED: usize = 32;
/// Past so many points only those farthest out some way are looked at.
const MANY: usize = 400;
/// How many ways that is.
const WAYS: usize = 300;

pub(crate) type D3 = [f64; 3];

fn less(a: D3, b: D3) -> D3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: D3, b: D3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: D3, b: D3) -> D3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: D3) -> Option<D3> {
    let long = dot(a, a).sqrt();
    (long > 0.0).then(|| a.map(|v| v / long))
}

/// The greater of the two, the same on every computer.
fn greater(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// A triangle of the skin: its corners going round the way it faces, that way,
/// and how far out it is.
#[derive(Debug, Clone, Copy)]
struct Flat {
    corners: [usize; 3],
    out: D3,
    level: f64,
}

impl Flat {
    fn new(at: &[D3], corners: [usize; 3]) -> Option<Self> {
        let [a, b, c] = corners.map(|n| at[n]);
        let out = unit(cross(less(b, a), less(c, a)))?;
        Some(Self {
            corners,
            out,
            level: dot(out, a),
        })
    }

    fn over(&self, p: D3) -> f64 {
        dot(self.out, p) - self.level
    }

    fn edges(&self) -> [(usize, usize); 3] {
        let [a, b, c] = self.corners;
        [(a, b), (b, c), (c, a)]
    }
}

/// The number of the one for which `of` is greatest, and that.
fn most_of(at: &[D3], of: impl Fn(D3) -> f64) -> (usize, f64) {
    let mut best = (0, f64::NEG_INFINITY);
    for (n, p) in at.iter().enumerate() {
        let is = of(*p);
        if is > best.1 {
            best = (n, is);
        }
    }
    best
}

/// Those of `points` farthest out some way: enough to wrap them by.
fn outermost(points: &[D3]) -> Vec<D3> {
    let mut taken = vec![false; points.len()];
    for n in 0..WAYS {
        // Evenly all round.
        let up = 1.0 - (2.0 * n as f64 + 1.0) / WAYS as f64;
        let wide = (1.0 - up * up).sqrt();
        let turn = 2.399_963_229_728_653 * n as f64;
        let (s, c) = physics::maths::sine_and_cosine(turn);
        taken[most_of(points, |p| dot(p, [wide * c, up, wide * s])).0] = true;
    }
    for axis in 0..3 {
        taken[most_of(points, |p| p[axis]).0] = true;
        taken[most_of(points, |p| -p[axis]).0] = true;
    }
    let all = points.iter().zip(taken);
    all.filter(|(_, taken)| *taken).map(|(p, _)| *p).collect()
}

/// The skin round `at`, of triangles: anything less than `hair` out of it is
/// left out.
fn skin(at: &[D3], hair: f64) -> Result<Vec<Flat>, Unfit> {
    let flat = || Unfit::new("Its points lie flat or in a line: a solid needs some thickness.");
    let first = most_of(at, |p| -p[0]).0;
    let far = |from: usize| move |p: D3| dot(less(p, at[from]), less(p, at[from]));
    let (second, long) = most_of(at, far(first));
    let along = unit(less(at[second], at[first])).filter(|_| long > hair * hair);
    let along = along.ok_or_else(flat)?;
    let beside = |p: D3| {
        let off = cross(less(p, at[first]), along);
        dot(off, off)
    };
    let (third, wide) = most_of(at, beside);
    if wide <= hair * hair {
        return Err(flat());
    }
    let base = Flat::new(at, [first, second, third]).ok_or_else(flat)?;
    let (fourth, deep) = most_of(at, |p| base.over(p).abs());
    if deep <= hair {
        return Err(flat());
    }
    let turned = base.over(at[fourth]) > 0.0;
    let [a, b, c] = if turned {
        [first, third, second]
    } else {
        [first, second, third]
    };
    let four = [[a, b, c], [a, fourth, b], [b, fourth, c], [c, fourth, a]];
    let mut flats: Vec<Flat> = Vec::new();
    for corners in four {
        flats.push(Flat::new(at, corners).ok_or_else(flat)?);
    }
    for _ in 4..MOST_WRAPPED {
        // The one farthest out of any of them.
        let out_of = |p: D3| {
            let all = flats.iter().map(|f| f.over(p));
            all.fold(f64::NEG_INFINITY, greater)
        };
        let (next, out) = most_of(at, out_of);
        if out <= hair {
            break;
        }
        // The triangles it sees go, and it's joined to the rim they leave.
        let mut rim: Vec<(usize, usize)> = Vec::new();
        flats.retain(|f| {
            if f.over(at[next]) <= hair * 1.0e-3 {
                return true;
            }
            for (p, q) in f.edges() {
                match rim.iter().position(|e| *e == (q, p)) {
                    Some(n) => {
                        rim.swap_remove(n);
                    }
                    None => rim.push((p, q)),
                }
            }
            false
        });
        for (p, q) in rim {
            if p != next && q != next {
                flats.extend(Flat::new(at, [p, q, next]));
            }
        }
    }
    Ok(flats)
}

/// Whether every edge has one triangle on either side.
fn is_closed(flats: &[Flat]) -> bool {
    let mut edges: Vec<(usize, usize)> = flats.iter().flat_map(Flat::edges).collect();
    edges.sort_unstable();
    let is_once = edges.windows(2).all(|two| two[0] != two[1]);
    let has = |e: &(usize, usize)| edges.binary_search(&(e.1, e.0)).is_ok();
    is_once && edges.iter().all(has)
}

/// The flat sides `flats` make, each its corners in order: triangles no corner
/// of which is farther than `hair` from one side are one.
fn sides(at: &[D3], flats: &[Flat], hair: f64) -> Vec<Vec<usize>> {
    let size = |f: &Flat| {
        let [a, b, c] = f.corners.map(|n| at[n]);
        let out = cross(less(b, a), less(c, a));
        dot(out, out)
    };
    let mut order: Vec<usize> = (0..flats.len()).collect();
    order.sort_by(|a, b| size(&flats[*b]).total_cmp(&size(&flats[*a])).then(a.cmp(b)));
    let mut taken = vec![false; flats.len()];
    let mut all = Vec::new();
    for first in order {
        if taken[first] {
            continue;
        }
        taken[first] = true;
        let own = flats[first];
        let mut rim = own.edges().to_vec();
        // Whatever goes on flat over an edge is taken in, till nothing does.
        loop {
            let next = (0..flats.len()).find(|n| {
                let f = &flats[*n];
                let is_beside = f.edges().iter().any(|(p, q)| rim.contains(&(*q, *p)));
                !taken[*n]
                    && is_beside
                    && dot(f.out, own.out) > 0.9
                    && f.corners.iter().all(|c| own.over(at[*c]).abs() <= hair)
                    && rim.len() < MOST_CORNERS
            });
            let Some(next) = next else {
                break;
            };
            taken[next] = true;
            for (p, q) in flats[next].edges() {
                match rim.iter().position(|e| *e == (q, p)) {
                    Some(n) => {
                        rim.remove(n);
                    }
                    None => rim.push((p, q)),
                }
            }
        }
        // Its edges end to end.
        let mut side = Vec::with_capacity(rim.len());
        let mut now = rim[0].0;
        for _ in 0..rim.len() {
            side.push(now);
            match rim.iter().find(|(p, _)| *p == now) {
                Some((_, q)) => now = *q,
                None => break,
            }
        }
        all.push(side);
    }
    all
}

/// The solid with these flat `sides`, corners in a row left out.
fn solid_of(at: &[D3], sides: Vec<Vec<usize>>, hair: f64) -> Result<Sided, Unfit> {
    let mut names: Vec<usize> = Vec::new();
    let mut made: Vec<Vec<u16>> = Vec::new();
    // A corner is one where three sides or more meet: any other only lies along
    // an edge.
    let meet = |n: usize| sides.iter().filter(|s| s.contains(&n)).count();
    for side in &sides {
        let kept: Vec<usize> = side.iter().copied().filter(|n| meet(*n) > 2).collect();
        if kept.len() < 3 {
            continue;
        }
        // One left out lies in a row with those it was between, or it's missed.
        let is_missed = side.iter().any(|n| {
            let along = (0..kept.len()).any(|m| {
                let (from, to) = (at[kept[m]], at[kept[(m + 1) % kept.len()]]);
                unit(less(to, from)).is_some_and(|along| {
                    let off = cross(less(at[*n], from), along);
                    dot(off, off) <= hair * hair
                })
            });
            !along
        });
        if is_missed {
            return Err(Unfit::new("Its flat sides don't close."));
        }
        let own = kept.iter().map(|n| {
            let known = names.iter().position(|m| m == n);
            known.unwrap_or_else(|| {
                names.push(*n);
                names.len() - 1
            }) as u16
        });
        made.push(own.collect());
    }
    let corners = names.iter().map(|n| {
        let [x, y, z] = at[*n].map(|v| v as f32);
        v3(x, y, z)
    });
    Sided::with_hair(corners.collect(), made, hair as f32)
}

/// Whether `solid` goes out as far as every corner of the skin it's made of,
/// but for a `hair`.
fn reaches(solid: &Sided, at: &[D3], flats: &[Flat], hair: f64) -> bool {
    let middle = solid.bulk().middle;
    flats.iter().flat_map(|f| f.corners).all(|n| {
        let [x, y, z] = at[n].map(|v| v as f32);
        let (way, far) = (v3(x, y, z) - middle).direction();
        let told = (solid.farthest(way) - middle).dot(way);
        f64::from(told) >= f64::from(far) - hair
    })
}

/// How much room is in the solid wrapped round `points`, which are whole steps
/// apart: none for flat ones.
pub(crate) fn room_round(points: &[D3]) -> f64 {
    let Some(origin) = points.first().copied() else {
        return 0.0;
    };
    let of = |flat: &Flat| {
        let [a, b, c] = flat.corners.map(|n| less(points[n], origin));
        dot(a, cross(b, c)) / 6.0
    };
    skin(points, 1.0e-3).map_or(0.0, |flats| flats.iter().map(of).sum())
}

/// The sides of the solid wrapped round `points`, which are whole steps apart:
/// the way each faces and how far out it is. None for flat ones.
pub(crate) fn sides_round(points: &[D3]) -> Vec<(D3, f64)> {
    let flats = skin(points, 1.0e-3).unwrap_or_default();
    flats.iter().map(|f| (f.out, f.level)).collect()
}

impl Sided {
    /// A solid wrapped round `points`, with up to [`MOST_WRAPPED`] corners.
    pub fn wrapped(points: &[V3]) -> Result<Self, Unfit> {
        if !points.iter().all(|p| p.is_finite()) {
            return Err(Unfit::new("A solid's points are ordinary numbers."));
        }
        let mut at: Vec<D3> = points.iter().map(|p| p.three().map(f64::from)).collect();
        // The same whatever order they come in, each once.
        at.sort_by(|a, b| {
            let one = |n: usize| a[n].total_cmp(&b[n]);
            one(0).then(one(1)).then(one(2))
        });
        at.dedup();
        if at.len() < 4 {
            return Err(Unfit::new("A solid is wrapped round four points or more."));
        }
        let big = at.iter().flatten().fold(0.0, |b, v| greater(b, v.abs()));
        if big > f64::from(SIZES[1]) {
            return Err(Unfit::new(format!(
                "A solid is within {} units of its middle.",
                SIZES[1]
            )));
        }
        if at.len() > MANY {
            at = outermost(&at);
        }
        let mut size: f64 = 0.0;
        for axis in 0..3 {
            let all = || at.iter().map(|p| p[axis]);
            let high = all().fold(f64::MIN, greater);
            let low = -all().fold(f64::MIN, |low, v| greater(low, -v));
            size = greater(size, high - low);
        }
        // From as fine as these numbers tell to a fiftieth of its size: what
        // can't be wrapped finely is wrapped more roughly.
        let mut why = Unfit::new("No solid could be wrapped round its points.");
        for share in [2.0e-4, 1.0e-3, 5.0e-3, 0.02] {
            let hair = greater(share * size, big * 1.0e-6);
            let flats = skin(&at, hair)?;
            if !is_closed(&flats) {
                continue;
            }
            // Joined where they're flat, or each triangle by itself.
            let apart = || flats.iter().map(|f| f.corners.to_vec()).collect();
            for sides in [sides(&at, &flats, hair), apart()] {
                match solid_of(&at, sides, 2.0 * hair) {
                    Ok(solid) if !reaches(&solid, &at, &flats, 8.0 * hair) => {
                        why = Unfit::new("Part of it was lost as it was wrapped.");
                    }
                    Ok(solid) => return Ok(solid),
                    Err(unfit) => why = unfit,
                }
            }
        }
        Err(why)
    }
}

#[cfg(test)]
#[path = "wrapping_tests.rs"]
mod tests;
