//! A shape: its corners, and the faces that go round them, holes and all.

use crate::{NEAR, V3, cross, dot, long, minus, plus, unit};
use std::collections::{BTreeMap, BTreeSet};

/// The most corners a shape may have: past that it's a model's job.
pub(crate) const MOST: usize = 20_000;

/// How the picture of what a face is made of lies on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Laid {
    /// How many times as big as its material has it.
    pub size: f32,
    /// How far it's turned, in degrees.
    pub turn: f32,
    /// How far it's moved, right and up, in metres.
    pub moved: [f32; 2],
}

impl Default for Laid {
    fn default() -> Self {
        Self {
            size: 1.0,
            turn: 0.0,
            moved: [0.0; 2],
        }
    }
}

/// One flat side.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Face {
    /// The corners round it, by their numbers: anticlockwise seen from outside. Any
    /// after the first go round holes in it, the other way.
    pub rings: Vec<Vec<u32>>,
    /// Which of the shape's materials it's made of.
    pub wears: u16,
    /// How that lies.
    pub laid: Laid,
    /// It's part of a bent side: lit as going on into those beside it that are too.
    pub bends: bool,
}

/// A shape made of flat faces.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Block {
    /// Where its corners are.
    pub corners: Vec<V3>,
    /// Its faces.
    pub faces: Vec<Face>,
    /// Where the pictures on its faces are measured from.
    pub from: V3,
}

/// Three corners of a face, to be drawn or bumped into.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    /// Their numbers, anticlockwise from outside.
    pub corners: [u32; 3],
    /// Which face they're of.
    pub face: u32,
}

/// Why a shape can't be, or can't be changed so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// It has more corners than one may.
    TooMany,
    /// It isn't closed: an edge has a face on one side only.
    Open,
    /// A corner isn't a place, or a face goes round one that isn't there.
    Broken,
    /// There's nothing left of it.
    Nothing,
    /// A wall's shorter than its corners take of it.
    Short,
    /// Walls run into each other.
    Crosses,
}

impl Trouble {
    /// In words, and what to do about it.
    pub fn words(self) -> &'static str {
        match self {
            Self::TooMany => {
                "That's more corners than a block can have: make it as a model, or in more blocks"
            }
            Self::Open => "That would leave the block open: nothing was changed",
            Self::Broken => "Its corners aren't places a block can have",
            Self::Nothing => "That would leave nothing of it",
            Self::Short => "That wall's too short for its corners: make it longer, or thinner",
            Self::Crosses => {
                "Those walls run into each other: end them here, and draw the next as new ones"
            }
        }
    }
}

impl Face {
    /// The edges round it and its holes, each from a corner to the next.
    pub fn edges(&self) -> impl Iterator<Item = [u32; 2]> + '_ {
        self.rings.iter().flat_map(|ring| {
            let next = ring.iter().cycle().skip(1);
            ring.iter().zip(next).map(|(a, b)| [*a, *b])
        })
    }

    /// Every corner it goes round.
    pub fn corners(&self) -> impl Iterator<Item = u32> + '_ {
        self.rings.iter().flatten().copied()
    }
}

/// Which way the ring of `places` faces, as long as twice how big it is.
pub(crate) fn area_of(places: &[V3]) -> V3 {
    let Some(first) = places.first() else {
        return [0.0; 3];
    };
    let mut sum = [0.0; 3];
    for two in places.windows(2) {
        let [a, b] = [two[0], two[1]].map(|p| minus(p, *first));
        sum = plus(sum, cross(a, b), 1.0);
    }
    sum
}

/// Two ways along a face that's turned `out`: right and up on it.
pub(crate) fn along(out: V3) -> [V3; 2] {
    // On a floor up is forward.
    let up = if out[1].abs() > 0.999 {
        [0.0, 0.0, out[1].signum()]
    } else {
        [0.0, 1.0, 0.0]
    };
    let right = unit(cross(up, out)).unwrap_or([1.0, 0.0, 0.0]);
    [right, cross(out, right)]
}

impl Block {
    /// A shape of these, if it's one that can be.
    pub fn new(corners: Vec<V3>, faces: Vec<Face>) -> Result<Self, Trouble> {
        let made = Self {
            corners,
            faces,
            from: [0.0; 3],
        };
        made.check()?;
        Ok(made)
    }

    /// Why it can't be, if it can't.
    pub fn check(&self) -> Result<(), Trouble> {
        if self.corners.len() > MOST {
            return Err(Trouble::TooMany);
        }
        if self.faces.is_empty() {
            return Err(Trouble::Nothing);
        }
        let is_place = |c: &V3| c.iter().all(|v| v.is_finite() && v.abs() < 1.0e6);
        let is_there = |n: u32| (n as usize) < self.corners.len();
        let is_ring = |ring: &Vec<u32>| {
            let each: BTreeSet<u32> = ring.iter().copied().collect();
            ring.len() >= 3 && each.len() == ring.len() && ring.iter().all(|n| is_there(*n))
        };
        let is_face = |face: &Face| !face.rings.is_empty() && face.rings.iter().all(is_ring);
        if !self.corners.iter().all(is_place) || !self.faces.iter().all(is_face) {
            return Err(Trouble::Broken);
        }
        let mut sides: BTreeMap<[u32; 2], i32> = BTreeMap::new();
        for [a, b] in self.faces.iter().flat_map(Face::edges) {
            *sides.entry([a.min(b), a.max(b)]).or_default() += if a < b { 1 } else { -1 };
        }
        if sides.values().any(|all| *all != 0) {
            return Err(Trouble::Open);
        }
        Ok(())
    }

    /// The places of the corners of `ring`.
    pub(crate) fn places(&self, ring: &[u32]) -> Vec<V3> {
        ring.iter().map(|n| self.corners[*n as usize]).collect()
    }

    /// Which way the face `n` is turned.
    pub fn out(&self, n: usize) -> V3 {
        let ring = self.faces.get(n).and_then(|face| face.rings.first());
        let out = ring.map(|ring| area_of(&self.places(ring)));
        out.and_then(unit).unwrap_or([0.0, 1.0, 0.0])
    }

    /// The middle of the face `n`.
    pub fn middle(&self, n: usize) -> V3 {
        let Some(ring) = self.faces.get(n).and_then(|face| face.rings.first()) else {
            return [0.0; 3];
        };
        let sum = self
            .places(ring)
            .iter()
            .fold([0.0; 3], |sum, at| plus(sum, *at, 1.0));
        sum.map(|v| v / ring.len() as f64)
    }

    /// Every edge once, its lower corner first, with the faces on either side.
    pub fn edges(&self) -> BTreeMap<[u32; 2], Vec<usize>> {
        let mut all: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
        for (n, face) in self.faces.iter().enumerate() {
            for [a, b] in face.edges() {
                all.entry([a.min(b), a.max(b)]).or_default().push(n);
            }
        }
        all
    }

    /// How much it holds, in cubic metres.
    pub fn holds(&self) -> f64 {
        let each = self.pieces().into_iter().map(|piece| {
            let [a, b, c] = piece.corners.map(|n| self.corners[n as usize]);
            dot(a, cross(b, c)) / 6.0
        });
        each.sum()
    }

    /// The pieces of it that touch none of the others, each by itself, in the order of
    /// their first faces.
    pub fn pieces_apart(&self) -> Vec<Self> {
        // Which corner stands for all that each is joined to.
        let mut whose: Vec<usize> = (0..self.corners.len()).collect();
        fn top(whose: &mut [usize], mut n: usize) -> usize {
            while whose[n] != n {
                whose[n] = whose[whose[n]];
                n = whose[n];
            }
            n
        }
        for face in &self.faces {
            let mut corners = face.corners().map(|n| n as usize);
            let Some(first) = corners.next() else {
                continue;
            };
            for other in corners {
                let (a, b) = (top(&mut whose, first), top(&mut whose, other));
                whose[a.max(b)] = a.min(b);
            }
        }
        let mut made: Vec<(usize, Self, BTreeMap<u32, u32>)> = Vec::new();
        for face in &self.faces {
            let Some(first) = face.corners().next() else {
                continue;
            };
            let own = top(&mut whose, first as usize);
            let n = made.iter().position(|(which, ..)| *which == own);
            let n = n.unwrap_or_else(|| {
                let piece = Self {
                    from: self.from,
                    ..Self::default()
                };
                made.push((own, piece, BTreeMap::new()));
                made.len() - 1
            });
            let (_, piece, had) = &mut made[n];
            let mut face = face.clone();
            for corner in face.rings.iter_mut().flatten() {
                *corner = *had.entry(*corner).or_insert_with(|| {
                    piece.corners.push(self.corners[*corner as usize]);
                    piece.corners.len() as u32 - 1
                });
            }
            piece.faces.push(face);
        }
        made.into_iter().map(|(_, piece, _)| piece).collect()
    }

    /// The low and the high corner of the room it takes up.
    pub fn takes_up(&self) -> [V3; 2] {
        let mut room = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for at in &self.corners {
            for n in 0..3 {
                room[0][n] = room[0][n].min(at[n]);
                room[1][n] = room[1][n].max(at[n]);
            }
        }
        if self.corners.is_empty() {
            return [[0.0; 3]; 2];
        }
        room
    }

    /// Every face in threes of corners.
    pub fn pieces(&self) -> Vec<Piece> {
        let mut all = Vec::new();
        for (n, face) in self.faces.iter().enumerate() {
            let of = |corners| Piece {
                corners,
                face: n as u32,
            };
            all.extend(self.threes(face, self.out(n)).into_iter().map(of));
        }
        all
    }

    /// Where the picture lies at the place `at` on the face `n`: right and up on it,
    /// in metres of a picture as big as its material has it.
    pub fn lies(&self, n: usize, at: V3) -> [f32; 2] {
        let laid = self.faces.get(n).map(|face| face.laid).unwrap_or_default();
        let at = minus(at, self.from);
        let on = along(self.out(n)).map(|way| dot(way, at));
        let (sin, cos) = f64::from(laid.turn).to_radians().sin_cos();
        let turned = [on[0] * cos + on[1] * sin, on[1] * cos - on[0] * sin];
        let size = f64::from(laid.size.max(0.001));
        [0, 1].map(|n| (turned[n] / size - f64::from(laid.moved[n])) as f32)
    }

    /// The threes of corners of `face`, that's turned `out`.
    fn threes(&self, face: &Face, out: V3) -> Vec<[u32; 3]> {
        let ways = along(out);
        let flat = |n: u32| ways.map(|way| dot(way, self.corners[n as usize]));
        let mut rings = face.rings.iter();
        let Some(outer) = rings.next() else {
            return Vec::new();
        };
        let mut round: Vec<(u32, [f64; 2])> = outer.iter().map(|n| (*n, flat(*n))).collect();
        // Each hole joined to the outside by a line there and back, the rightmost first.
        let mut holes: Vec<Vec<(u32, [f64; 2])>> = rings
            .map(|ring| ring.iter().map(|n| (*n, flat(*n))).collect())
            .collect();
        let right = |hole: &Vec<(u32, [f64; 2])>| {
            hole.iter()
                .map(|(_, p)| p[0])
                .fold(f64::NEG_INFINITY, f64::max)
        };
        holes.sort_by(|a, b| right(b).total_cmp(&right(a)));
        let mut left: Vec<Vec<(u32, [f64; 2])>> = holes;
        while !left.is_empty() {
            let hole = left.remove(0);
            let Some((from, to)) = bridge(&round, &hole, &left) else {
                continue;
            };
            let there = hole.iter().cycle().skip(from).take(hole.len() + 1);
            let mut joined = round[..=to].to_vec();
            joined.extend(there.copied());
            joined.extend(round[to..].iter().copied());
            round = joined;
        }
        clipped(round)
    }
}

fn turns(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Whether the lines from `a` to `b` and from `c` to `d` cross, or touch other than at
/// their ends.
fn crosses([a, b]: [[f64; 2]; 2], [c, d]: [[f64; 2]; 2]) -> bool {
    let is_same = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).abs() + (p[1] - q[1]).abs() < 1.0e-9;
    if [(a, c), (a, d), (b, c), (b, d)]
        .iter()
        .any(|(p, q)| is_same(*p, *q))
    {
        return false;
    }
    let sides = |a, b, c, d| (turns(a, b, c), turns(a, b, d));
    let (p, q) = sides(a, b, c, d);
    let (r, s) = sides(c, d, a, b);
    p * q <= 0.0 && r * s <= 0.0 && (p != 0.0 || q != 0.0)
}

/// Where a line may join `hole` to `round`, by the place in each: the shortest that
/// crosses nothing.
fn bridge(
    round: &[(u32, [f64; 2])],
    hole: &[(u32, [f64; 2])],
    others: &[Vec<(u32, [f64; 2])>],
) -> Option<(usize, usize)> {
    let mut all = Vec::new();
    for (h, (_, p)) in hole.iter().enumerate() {
        for (r, (_, q)) in round.iter().enumerate() {
            let by = [q[0] - p[0], q[1] - p[1]];
            all.push((by[0] * by[0] + by[1] * by[1], h, r));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let rings = [round, hole]
        .into_iter()
        .chain(others.iter().map(Vec::as_slice));
    let sides: Vec<[[f64; 2]; 2]> = rings
        .flat_map(|ring| {
            let next = ring.iter().cycle().skip(1);
            ring.iter().zip(next).map(|(a, b)| [a.1, b.1])
        })
        .collect();
    let is_clear = |(_, h, r): &&(f64, usize, usize)| {
        let line = [hole[*h].1, round[*r].1];
        let count = round.len();
        // One that touches is joined there, if that's the side it's on.
        let touches = hole[*h].0 == round[*r].0;
        let to = if touches {
            hole[(h + 1) % hole.len()].1
        } else {
            line[0]
        };
        // It leaves a corner of the outside into the face, not out of it.
        let [before, at, after] = [r + count - 1, *r, r + 1].map(|n| round[n % count].1);
        let is_in = if turns(before, at, after) >= 0.0 {
            turns(before, at, to) > 0.0 && turns(at, after, to) > 0.0
        } else {
            turns(before, at, to) > 0.0 || turns(at, after, to) > 0.0
        };
        is_in && (touches || !sides.iter().any(|side| crosses(line, *side)))
    };
    let found = all.iter().find(is_clear).or(all.first())?;
    Some((found.1, found.2))
}

/// The threes of the ring `round`, that goes anticlockwise: an ear at a time.
fn clipped(mut round: Vec<(u32, [f64; 2])>) -> Vec<[u32; 3]> {
    let mut all = Vec::with_capacity(round.len().saturating_sub(2));
    while round.len() > 3 {
        let count = round.len();
        let three = |n: usize| [(n + count - 1) % count, n, (n + 1) % count];
        // The roundest ear, so there are as few slivers as can be.
        let mut best: Option<(f64, usize)> = None;
        for n in 0..count {
            let [a, b, c] = three(n).map(|n| round[n].1);
            let big = turns(a, b, c);
            if big <= 1.0e-12 {
                continue;
            }
            let is_in = |p: [f64; 2]| {
                let same = |q: [f64; 2]| p == q;
                !same(a)
                    && !same(b)
                    && !same(c)
                    && turns(a, b, p) >= -1.0e-12
                    && turns(b, c, p) >= -1.0e-12
                    && turns(c, a, p) >= -1.0e-12
            };
            if round.iter().any(|(_, p)| is_in(*p)) {
                continue;
            }
            let far = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
            let fair = big / far(a, b).max(far(b, c)).max(far(c, a));
            if best.is_none_or(|(was, _)| fair > was) {
                best = Some((fair, n));
            }
        }
        // None with any size to it: what's left has corners in a line.
        let n = best.map(|(_, n)| n).or_else(|| {
            (0..count).find(|n| {
                let [a, b, c] = three(*n).map(|n| round[n].1);
                turns(a, b, c).abs() <= 1.0e-12
            })
        });
        let n = n.unwrap_or(0);
        let [a, b, c] = three(n).map(|n| round[n].0);
        if best.is_some() && a != b && b != c && c != a {
            all.push([a, b, c]);
        }
        round.remove(n);
    }
    if let [(a, p), (b, q), (c, r)] = round[..]
        && turns(p, q, r) > 1.0e-12
        && a != b
        && b != c
        && c != a
    {
        all.push([a, b, c]);
    }
    all
}

impl Block {
    /// Leaves out the corners nothing goes round, and those in the middle of a straight
    /// edge in every face that has them.
    pub(crate) fn tidy(&mut self) {
        let mut stays = vec![false; self.corners.len()];
        for face in &self.faces {
            for ring in &face.rings {
                let count = ring.len();
                for n in 0..count {
                    let [a, b, c] =
                        [n + count - 1, n, n + 1].map(|n| self.corners[ring[n % count] as usize]);
                    let (Some(p), Some(q)) = (unit(minus(b, a)), unit(minus(c, b))) else {
                        continue;
                    };
                    if long(cross(p, q)) > 1.0e-6 || dot(p, q) < 0.0 {
                        stays[ring[n] as usize] = true;
                    }
                }
            }
        }
        let mut numbers = vec![u32::MAX; self.corners.len()];
        let mut corners = Vec::new();
        for (n, at) in self.corners.iter().enumerate() {
            if stays[n] {
                numbers[n] = corners.len() as u32;
                corners.push(*at);
            }
        }
        for face in &mut self.faces {
            for ring in &mut face.rings {
                *ring = ring
                    .iter()
                    .map(|n| numbers[*n as usize])
                    .filter(|n| *n != u32::MAX)
                    .collect();
            }
            face.rings.retain(|ring| ring.len() >= 3);
        }
        self.faces.retain(|face| !face.rings.is_empty());
        self.corners = corners;
    }

    /// Makes corners in the same place one, and leaves out what that makes nothing of.
    pub(crate) fn weld(&mut self) {
        let mut kept: Vec<V3> = Vec::new();
        let numbers = welded(&self.corners, &mut kept);
        self.corners = kept;
        for face in &mut self.faces {
            for ring in &mut face.rings {
                let mut now: Vec<u32> = ring.iter().map(|n| numbers[*n as usize]).collect();
                now.dedup();
                while now.len() > 1 && now.first() == now.last() {
                    now.pop();
                }
                *ring = now;
            }
            face.rings.retain(|ring| ring.len() >= 3);
        }
        self.faces.retain(|face| !face.rings.is_empty());
    }
}

/// The number in `kept` of each of `places`, those as near as can be being one.
pub(crate) fn welded(places: &[V3], kept: &mut Vec<V3>) -> Vec<u32> {
    let mut cells: BTreeMap<[i64; 3], Vec<u32>> = BTreeMap::new();
    let wide = NEAR * 4.0;
    let cell = |at: &V3| at.map(|v| (v / wide).floor() as i64);
    places
        .iter()
        .map(|at| {
            let [x, y, z] = cell(at);
            for n in 0..27 {
                let by = [n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1];
                let near = cells.get(&[x + by[0], y + by[1], z + by[2]]);
                let same = |n: &&u32| long(minus(kept[**n as usize], *at)) <= NEAR * 2.0;
                if let Some(n) = near.and_then(|all| all.iter().find(same)) {
                    return *n;
                }
            }
            let n = kept.len() as u32;
            kept.push(*at);
            cells.entry([x, y, z]).or_default().push(n);
            n
        })
        .collect()
}
