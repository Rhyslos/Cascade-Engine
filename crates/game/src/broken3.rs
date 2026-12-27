//! What a bit of something broken in 3D is: the solids left of it and the flat
//! cuts that made it, and how it looks: a shape's sides, or its model cut down
//! to it, with what was inside shown where it broke.

use crate::in3d::{Triangles, V3, along, cross, dot, length};
use models::{Corner, Model, Part};
use physics::maths::{V2, v2};
use physics3d::maths::V3 as Way;
use physics3d::shapes::Convex;
use physics3d::solids::Sided;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// Outlines are filled at so many times their size, where the smallest things
/// told apart are small.
const FILLED_AT: f32 = 16.0;
/// How far apart two ends of edges may be and meet, in 256ths of those.
const NEAR: i64 = 2;
/// A side this near a cut is where it broke.
const ON_CUT: f32 = 1.0e-3;

/// One bit of something, in its entity's own ways at its own size.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Cell3 {
    /// The corners of each solid it's made of.
    pub solids: Vec<Vec<V3>>,
    /// The cuts that made it: the way out of each, and how far along that it is.
    pub cuts: Vec<(V3, f32)>,
}

/// What's left of something broken: one bit of it, or many that still hold
/// together.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Broken3 {
    /// Its bits.
    pub cells: Vec<Cell3>,
    /// Its colour inside, where it broke: none for its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inside: Option<V3>,
    #[serde(skip)]
    made: OnceLock<Made>,
}

/// What's worked out of a bit once.
#[derive(Debug, Clone, Default)]
struct Made {
    solids: Vec<Arc<Sided>>,
    triangles: Triangles,
    /// Whether each of its corners is of a side where it broke.
    is_inside: Vec<bool>,
}

impl PartialEq for Broken3 {
    fn eq(&self, other: &Self) -> bool {
        (&self.cells, self.inside) == (&other.cells, other.inside)
    }
}

/// How one kept by many is read and written: as itself.
pub(crate) mod shared {
    use super::*;

    pub(crate) fn serialize<S: Serializer>(
        bit: &Option<Arc<Broken3>>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        bit.as_deref().serialize(to)
    }

    pub(crate) fn deserialize<'a, D: Deserializer<'a>>(
        from: D,
    ) -> Result<Option<Arc<Broken3>>, D::Error> {
        Ok(Option::<Broken3>::deserialize(from)?.map(Arc::new))
    }
}

impl Cell3 {
    /// Whether a side through `at` facing `out` is where it broke.
    fn broke_at(&self, at: V3, out: V3) -> bool {
        let is_on =
            |(way, far): &(V3, f32)| dot(*way, out) > 0.999 && (dot(*way, at) - far).abs() < ON_CUT;
        self.cuts.iter().any(is_on)
    }
}

impl Broken3 {
    /// One made of `cells`.
    pub fn new(cells: Vec<Cell3>, inside: Option<V3>) -> Self {
        Self {
            cells,
            inside,
            made: OnceLock::new(),
        }
    }

    fn made(&self) -> &Made {
        self.made.get_or_init(|| {
            let mut made = Made::default();
            let solids = self.cells.iter();
            let solids = solids.flat_map(|c| c.solids.iter().map(move |solid| (c, solid)));
            for (cell, corners) in solids {
                let corners: Vec<Way> = corners.iter().map(|c| Way::of(*c)).collect();
                let Ok(solid) = Sided::wrapped(&corners) else {
                    continue;
                };
                solid.skin(&mut |three| {
                    let three = three.map(Way::three);
                    let before = made.triangles.corners.len();
                    made.triangles.side(&three);
                    let out = made.triangles.corners[before].1;
                    let is_inside = cell.broke_at(three[0], out);
                    made.is_inside.extend([is_inside; 3]);
                });
                made.solids.push(Arc::new(solid));
            }
            made
        })
    }

    /// Its solids.
    pub(crate) fn wrapped(&self) -> &[Arc<Sided>] {
        &self.made().solids
    }

    /// The sides of its solids.
    pub fn triangles(&self) -> &Triangles {
        &self.made().triangles
    }

    /// Whether each corner of those is of a side where it broke.
    pub fn is_inside(&self) -> &[bool] {
        &self.made().is_inside
    }

    /// The box round it.
    pub fn bounds(&self) -> Option<[V3; 2]> {
        let solids = self.cells.iter().flat_map(|c| &c.solids);
        let mut all = solids.flatten();
        let first = *all.next()?;
        Some(all.fold([first; 2], |[low, high], p| {
            [
                [0, 1, 2].map(|n| low[n].min(p[n])),
                [0, 1, 2].map(|n| high[n].max(p[n])),
            ]
        }))
    }

    /// What's left of `model` in this bit: its parts, and the sides where it
    /// broke, each corner with the colour that's inside.
    pub fn of_model(&self, model: &Model, inside: [u8; 4]) -> (Vec<Part>, Option<Part>) {
        let cells = self.cells.iter().flat_map(|cell| {
            let mut left = Left::all_of(model);
            for (out, far) in &cell.cuts {
                left.cut_down(*out, *far, inside);
            }
            left.triangles()
        });
        let mut parts: BTreeMap<usize, Part> = BTreeMap::new();
        let mut within = Part {
            material: 0,
            corners: Vec::new(),
            triangles: Vec::new(),
        };
        for (of, corners) in cells {
            let part = match of {
                Some(n) => parts.entry(n).or_insert_with(|| Part {
                    material: model.parts[n].material,
                    corners: Vec::new(),
                    triangles: Vec::new(),
                }),
                None => &mut within,
            };
            let first = part.corners.len() as u32;
            part.corners.extend(corners);
            part.triangles.push([first, first + 1, first + 2]);
        }
        let within = (!within.triangles.is_empty()).then_some(within);
        (parts.into_values().collect(), within)
    }
}

/// A corner `share` of the way from `a` to `b`.
fn between(a: &Corner, b: &Corner, share: f32) -> Corner {
    let mix = |a: f32, b: f32| a + (b - a) * share;
    let out = [0, 1, 2].map(|n| mix(a.out[n], b.out[n]));
    let long = length(out).max(1.0e-12);
    Corner {
        at: [0, 1, 2].map(|n| mix(a.at[n], b.at[n])),
        out: out.map(|v| v / long),
        on: [0, 1].map(|n| mix(a.on[n], b.on[n])),
        colour: [0, 1, 2, 3]
            .map(|n| mix(f32::from(a.colour[n]), f32::from(b.colour[n])).round() as u8),
    }
}

type Of = (Option<usize>, [Corner; 3]);

/// What's left of a model as it's cut down.
struct Left<'a> {
    model: &'a Model,
    /// The triangles no cut went through: which part's, and which of those.
    whole: Vec<(u32, u32)>,
    /// Those one did, and what closes it where it did.
    cut: Vec<Of>,
}

impl<'a> Left<'a> {
    fn all_of(model: &'a Model) -> Self {
        let parts = model.parts.iter().enumerate();
        let all = parts.flat_map(|(n, part)| {
            (0..part.triangles.len() as u32).map(move |which| (n as u32, which))
        });
        Self {
            model,
            whole: all.collect(),
            cut: Vec::new(),
        }
    }

    fn corners(&self, (part, which): (u32, u32)) -> [&'a Corner; 3] {
        let part = &self.model.parts[part as usize];
        part.triangles[which as usize].map(|n| &part.corners[n as usize])
    }

    /// Every triangle left, each with which part it's of.
    fn triangles(self) -> Vec<Of> {
        let whole = self.whole.iter();
        let whole = whole.map(|one| (Some(one.0 as usize), self.corners(*one).map(|c| *c)));
        whole.chain(self.cut.iter().copied()).collect()
    }

    /// Leaves only what's no farther than `far` along `out`, and the flat side
    /// that closes it there, for what was closed before.
    fn cut_down(&mut self, out: V3, far: f32, inside: [u8; 4]) {
        let over = |c: &Corner| dot(c.at, out) - far;
        let mut through: Vec<Of> = Vec::new();
        let mut whole = std::mem::take(&mut self.whole);
        whole.retain(|one| {
            let corners = self.corners(*one);
            let above = corners.map(over);
            if above.iter().all(|v| *v <= 0.0) {
                return true;
            }
            if above.iter().any(|v| *v <= 0.0) {
                through.push((Some(one.0 as usize), corners.map(|c| *c)));
            }
            false
        });
        self.whole = whole;
        through.append(&mut self.cut);
        self.cut = cut_through(through, out, far, inside);
    }
}

/// What's left of the triangles `all` no farther than `far` along `out`, and
/// the flat side that closes them there.
fn cut_through(all: Vec<Of>, out: V3, far: f32, inside: [u8; 4]) -> Vec<Of> {
    let over = |c: &Corner| dot(c.at, out) - far;
    let mut left: Vec<Of> = Vec::with_capacity(all.len());
    let mut edges: Vec<[V3; 2]> = Vec::new();
    for (of, corners) in all {
        let above = [0, 1, 2].map(|n| over(&corners[n]));
        if above.iter().all(|v| *v <= 0.0) {
            left.push((of, corners));
            continue;
        }
        if above.iter().all(|v| *v > 0.0) {
            continue;
        }
        let mut kept: Vec<Corner> = Vec::with_capacity(4);
        let (mut leaves, mut comes) = (None, None);
        for n in 0..3 {
            let next = (n + 1) % 3;
            if above[n] <= 0.0 {
                kept.push(corners[n]);
            }
            if (above[n] <= 0.0) != (above[next] <= 0.0) {
                // The same place whichever way the edge is gone along.
                let (a, b) = if above[n] <= 0.0 {
                    (n, next)
                } else {
                    (next, n)
                };
                let share = above[a] / (above[a] - above[b]);
                let p = between(&corners[a], &corners[b], share);
                kept.push(p);
                if above[n] <= 0.0 {
                    leaves = Some(p.at);
                } else {
                    comes = Some(p.at);
                }
            }
        }
        for n in 2..kept.len() {
            left.push((of, [kept[0], kept[n - 1], kept[n]]));
        }
        // The flat side goes along it the other way.
        edges.extend(comes.zip(leaves).map(|(a, b)| [a, b]));
    }
    close(&edges, out, inside, &mut left);
    left
}

/// Adds the flat side facing `out` that `edges` go round.
fn close(edges: &[[V3; 2]], out: V3, inside: [u8; 4], all: &mut Vec<Of>) {
    let Some([from, _]) = edges.first().copied() else {
        return;
    };
    let way = Way::of(out);
    let across = way.beside();
    let up = way.cross(across);
    let flat = |p: V3| {
        let p = Way::of(along(p, from, -1.0));
        v2(p.dot(across), p.dot(up)) * FILLED_AT
    };
    // Places the same but for rounding are one.
    let key = |p: V2| [p.x, p.y].map(|v| (v * 256.0).round() as i64);
    let mut next: BTreeMap<[i64; 2], Vec<V2>> = BTreeMap::new();
    for [a, b] in edges {
        let (a, b) = (flat(*a), flat(*b));
        if key(a) != key(b) {
            next.entry(key(a)).or_default().push(b);
        }
    }
    let mut rings: Vec<Vec<V2>> = Vec::new();
    while let Some(start) = next.iter().find(|(_, to)| !to.is_empty()).map(|(k, _)| *k) {
        let (mut ring, mut at) = (Vec::new(), start);
        while let Some(to) = next.get_mut(&at).and_then(Vec::pop) {
            ring.push(to);
            at = key(to);
            let near = |other: [i64; 2]| (0..2).all(|n| (at[n] - other[n]).abs() <= NEAR);
            if near(start) {
                at = start;
                break;
            }
            // Rounded the other way, it's right beside.
            if next.get(&at).is_none_or(Vec::is_empty) {
                let row = [at[0] - NEAR, i64::MIN]..=[at[0] + NEAR, i64::MAX];
                let mut beside = next.range(row).filter(|(_, to)| !to.is_empty());
                if let Some((other, _)) = beside.find(|(other, _)| near(**other)) {
                    at = *other;
                }
            }
        }
        // One that doesn't come round is of a model that isn't closed.
        if at == start && ring.len() >= 3 {
            rings.push(ring);
        }
    }
    let size = |ring: &[V2]| physics::cutting::area(ring);
    let (outer, holes): (Vec<_>, Vec<_>) = rings.into_iter().partition(|ring| size(ring) > 0.0);
    let is_in = |ring: &[V2], hole: &[V2]| physics::cutting::is_inside(ring, hole[0]);
    for ring in &outer {
        // Each hole in the least ring round it.
        let own = |hole: &&Vec<V2>| {
            is_in(ring, hole)
                && !outer
                    .iter()
                    .any(|other| size(other) < size(ring) && is_in(other, hole))
        };
        let holes: Vec<Vec<V2>> = holes.iter().filter(own).cloned().collect();
        let Ok(pieces) = physics::breaking::plain_pieces(ring, &holes) else {
            continue;
        };
        for piece in pieces {
            let corner = |p: &V2| {
                let from_first = across * (p.x / FILLED_AT) + up * (p.y / FILLED_AT);
                Corner {
                    at: along(from, from_first.three(), 1.0),
                    out,
                    on: [0.0; 2],
                    colour: inside,
                }
            };
            for n in 2..piece.len() {
                let mut three = [&piece[0], &piece[n - 1], &piece[n]].map(corner);
                let [a, b, c] = three.map(|c| c.at);
                let faces = cross(along(b, a, -1.0), along(c, a, -1.0));
                if dot(faces, out) < 0.0 {
                    three.swap(1, 2);
                }
                all.push((None, three));
            }
        }
    }
}

/// Why `bit` can't be used as it is, if it can't.
pub(crate) fn bit_problem(bit: &Broken3) -> Option<String> {
    let solids = bit.cells.iter().flat_map(|c| &c.solids);
    let numbers = solids.clone().flatten().flatten();
    let cuts = bit.cells.iter().flat_map(|c| &c.cuts);
    let count = cuts.clone().count();
    let cuts = cuts.flat_map(|(out, far)| out.iter().chain([far]));
    let is_fine = |v: &f32| v.is_finite() && v.abs() < 1.0e6;
    if !numbers.chain(cuts).all(is_fine) {
        return Some("its corners are ordinary numbers".to_string());
    }
    if solids.map(Vec::len).sum::<usize>() > 100_000 || count > 10_000 {
        return Some("it's in too many pieces".to_string());
    }
    None
}

#[cfg(test)]
#[path = "broken3_tests.rs"]
mod tests;
