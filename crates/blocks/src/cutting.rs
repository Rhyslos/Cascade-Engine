//! Shapes cut out of each other and joined: every face cut where the other shape's
//! faces cross it, the bits inside or outside kept, and each face put together again.

use crate::faces::{area_of, welded};
use crate::{Block, Face, NEAR, Trouble, V3, cross, dot, long, minus, plus, unit};
use std::collections::{BTreeMap, BTreeSet};

/// Which way a flat place is turned, and how far along that it is.
type Flat = (V3, f64);

/// A bit of a face, that bends inwards nowhere: its corners, and which face it's of.
#[derive(Debug, Clone)]
struct Bit {
    round: Vec<V3>,
    flat: Flat,
    of: usize,
}

/// `bit` on either side of `flat`: over it and under it; both whole in the one that's
/// first if it lies on it.
struct Sides {
    over: Option<Bit>,
    under: Option<Bit>,
    is_on: bool,
}

fn sides(bit: &Bit, (way, far): Flat) -> Sides {
    let off: Vec<f64> = bit.round.iter().map(|at| dot(way, *at) - far).collect();
    let is_over = off.iter().any(|v| *v > NEAR);
    let is_under = off.iter().any(|v| *v < -NEAR);
    if !is_over || !is_under {
        let whole = Some(bit.clone());
        return Sides {
            is_on: !is_over && !is_under,
            over: whole.clone().filter(|_| is_over),
            under: whole.filter(|_| is_under),
        };
    }
    let (mut over, mut under) = (Vec::new(), Vec::new());
    let count = bit.round.len();
    for n in 0..count {
        let (a, b) = (bit.round[n], bit.round[(n + 1) % count]);
        let (p, q) = (off[n], off[(n + 1) % count]);
        if p >= -NEAR {
            over.push(a);
        }
        if p <= NEAR {
            under.push(a);
        }
        if (p > NEAR && q < -NEAR) || (p < -NEAR && q > NEAR) {
            let on = plus(a, minus(b, a), p / (p - q));
            over.push(on);
            under.push(on);
        }
    }
    let made = |round: Vec<V3>| {
        (round.len() >= 3).then(|| Bit {
            round,
            ..bit.clone()
        })
    };
    Sides {
        over: made(over),
        under: made(under),
        is_on: false,
    }
}

/// A shape's room, told apart by its faces: what's over a place's flat, and under it.
/// With nothing further on, over is outside and under is inside.
struct Room {
    flat: Flat,
    over: Option<usize>,
    under: Option<usize>,
}

/// The places a room's told apart by, the first being the first.
struct Rooms(Vec<Room>);

impl Rooms {
    fn new(bits: Vec<Bit>) -> Self {
        let mut all = Self(Vec::new());
        // Those still to be put in, and whose over or under they are.
        let mut waiting = vec![(bits, None::<(usize, bool)>)];
        while let Some((bits, whose)) = waiting.pop() {
            // One from the middle: the first few are often a shape's two ends.
            let Some(flat) = bits.get(bits.len() / 2).map(|bit| bit.flat) else {
                continue;
            };
            let own = all.0.len();
            all.0.push(Room {
                flat,
                over: None,
                under: None,
            });
            match whose {
                Some((n, true)) => all.0[n].over = Some(own),
                Some((n, false)) => all.0[n].under = Some(own),
                None => {}
            }
            let (mut over, mut under) = (Vec::new(), Vec::new());
            for bit in &bits {
                let cut = sides(bit, flat);
                over.extend(cut.over);
                under.extend(cut.under);
            }
            waiting.push((over, Some((own, true))));
            waiting.push((under, Some((own, false))));
        }
        all
    }

    /// `bit` cut into those that lie inside and those that don't: just `before` it, or
    /// just behind.
    fn told(&self, bit: Bit, before: bool) -> Vec<(Bit, bool)> {
        let mut told = Vec::new();
        if self.0.is_empty() {
            return vec![(bit, false)];
        }
        let mut waiting = vec![(bit, 0)];
        while let Some((bit, n)) = waiting.pop() {
            let room = &self.0[n];
            let mut goes = |bit: Bit, over: bool| {
                let next = if over { room.over } else { room.under };
                match next {
                    Some(next) => waiting.push((bit, next)),
                    None => told.push((bit, !over)),
                }
            };
            let cut = sides(&bit, room.flat);
            if cut.is_on {
                let is_alike = dot(bit.flat.0, room.flat.0) > 0.0;
                goes(bit, is_alike == before);
                continue;
            }
            if let Some(bit) = cut.over {
                goes(bit, true);
            }
            if let Some(bit) = cut.under {
                goes(bit, false);
            }
        }
        told
    }

    /// The bits of `bits` that `stays` says so of, told whether it's inside just before
    /// each and just behind.
    fn kept(&self, bits: Vec<Bit>, stays: impl Fn(bool, bool) -> bool) -> Vec<Bit> {
        let mut kept = Vec::new();
        for bit in bits {
            let before = self.told(bit.clone(), true);
            let both: Vec<(Bit, bool, bool)> = before
                .into_iter()
                .flat_map(|(bit, before)| {
                    let behind = self.told(bit, false).into_iter();
                    behind.map(move |(bit, behind)| (bit, before, behind))
                })
                .collect();
            // Whole if all of it stays, or cuts would show that needn't be there.
            if both
                .iter()
                .all(|(_, before, behind)| stays(*before, *behind))
            {
                kept.push(bit);
                continue;
            }
            let some = both.into_iter().filter(|(_, a, b)| stays(*a, *b));
            kept.extend(some.map(|(bit, ..)| bit));
        }
        kept
    }
}

impl Block {
    fn bits(&self) -> Vec<Bit> {
        let bit = |piece: crate::Piece| {
            let round = piece.corners.map(|n| self.corners[n as usize]).to_vec();
            let way = unit(area_of(&round))?;
            // Those of one face are on the very same place, if it's flat.
            let face = piece.face as usize;
            let own = (self.out(face), dot(self.out(face), self.middle(face)));
            let is_flat = round
                .iter()
                .all(|at| (dot(own.0, *at) - own.1).abs() < NEAR);
            let flat = if is_flat {
                own
            } else {
                (way, dot(way, round[0]))
            };
            Some(Bit {
                round,
                flat,
                of: face,
            })
        };
        self.pieces().into_iter().filter_map(bit).collect()
    }

    /// Takes `other` out of it.
    pub fn cut(&self, other: &Self) -> Result<Self, Trouble> {
        let (own, theirs) = (self.bits(), other.bits());
        let (here, there) = (Rooms::new(own.clone()), Rooms::new(theirs.clone()));
        let mut all = there.kept(own, |_, behind| !behind);
        let count = self.faces.len();
        // What's cut out leaves its own sides, turned over.
        let left = here.kept(theirs, |before, behind| before && behind);
        all.extend(left.into_iter().map(|mut bit| {
            bit.round.reverse();
            bit.flat = (bit.flat.0.map(|v| -v), -bit.flat.1);
            bit.of += count;
            bit
        }));
        self.together(other, all)
    }

    /// Makes it and `other` one.
    pub fn join(&self, other: &Self) -> Result<Self, Trouble> {
        let (own, theirs) = (self.bits(), other.bits());
        let (here, there) = (Rooms::new(own.clone()), Rooms::new(theirs.clone()));
        let mut all = there.kept(own, |before, _| !before);
        let count = self.faces.len();
        let more = here.kept(theirs, |before, behind| !before && !behind);
        all.extend(more.into_iter().map(|mut bit| {
            bit.of += count;
            bit
        }));
        self.together(other, all)
    }

    /// The shape `bits` make: of its own faces, and `other`'s numbered after them.
    fn together(&self, other: &Self, bits: Vec<Bit>) -> Result<Self, Trouble> {
        let mut made = Self::default();
        let places: Vec<V3> = bits.iter().flat_map(|bit| bit.round.clone()).collect();
        let numbers = welded(&places, &mut made.corners);
        if made.corners.len() > crate::faces::MOST {
            return Err(Trouble::TooMany);
        }
        let mut from = 0;
        let mut of: BTreeMap<usize, (Flat, Vec<Vec<u32>>)> = BTreeMap::new();
        for bit in &bits {
            let ring = numbers[from..from + bit.round.len()].to_vec();
            from += bit.round.len();
            let own = of.entry(bit.of).or_insert_with(|| (bit.flat, Vec::new()));
            own.1.push(ring);
        }
        let near = Near::new(&made.corners);
        for (n, (flat, rings)) in of {
            let count = self.faces.len();
            let like = match n.checked_sub(count) {
                None => &self.faces[n],
                Some(n) => &other.faces[n],
            };
            for rings in made.outlines(&near, flat.0, rings) {
                made.faces.push(Face {
                    rings,
                    ..like.clone()
                });
            }
        }
        made.tidy();
        made.check()?;
        Ok(made)
    }

    /// The outlines of what `rings`, beside each other on a place turned `out`, cover
    /// together: each its ring and those of its holes.
    fn outlines(&self, near: &Near, out: V3, rings: Vec<Vec<u32>>) -> Vec<Vec<Vec<u32>>> {
        // Every edge, broken at each corner that's on it, and those there and back gone.
        let mut left: BTreeMap<[u32; 2], i32> = BTreeMap::new();
        for ring in &rings {
            let next = ring.iter().cycle().skip(1);
            for (a, b) in ring.iter().zip(next) {
                let mut was = *a;
                for n in near.on(&self.corners, *a, *b).into_iter().chain([*b]) {
                    if n != was {
                        *left.entry([was.min(n), was.max(n)]).or_default() +=
                            if was < n { 1 } else { -1 };
                    }
                    was = n;
                }
            }
        }
        let mut from: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for ([a, b], times) in left {
            match times.signum() {
                1 => from.entry(a).or_default().insert(b),
                -1 => from.entry(b).or_default().insert(a),
                _ => false,
            };
        }
        let mut outer: Vec<(Vec<u32>, Vec<Vec<u32>>)> = Vec::new();
        let mut holes: Vec<Vec<u32>> = Vec::new();
        while let Some((start, first)) = from.iter().find_map(|(a, all)| Some((*a, *all.first()?)))
        {
            let mut ring = vec![start];
            let (mut was, mut now) = (start, first);
            take(&mut from, was, now);
            while now != start && ring.len() < 1 << 20 {
                ring.push(now);
                let Some(next) = self.sharpest(&from, out, was, now) else {
                    break;
                };
                take(&mut from, now, next);
                (was, now) = (now, next);
            }
            // One that comes through a corner twice is two.
            for ring in apart(ring) {
                let big = dot(area_of(&self.places(&ring)), out);
                if ring.len() < 3 || big.abs() < NEAR * NEAR {
                    continue;
                }
                if big > 0.0 {
                    outer.push((ring, Vec::new()));
                } else {
                    holes.push(ring);
                }
            }
        }
        for hole in holes {
            let at = self.places(&hole);
            // The smallest it's in.
            let mut best: Option<(f64, usize)> = None;
            for (n, (ring, _)) in outer.iter().enumerate() {
                let places = self.places(ring);
                let big = dot(area_of(&places), out);
                let is_in = at.iter().filter(|p| is_round(&places, out, **p)).count() * 2;
                if is_in >= at.len() && best.is_none_or(|(was, _)| big < was) {
                    best = Some((big, n));
                }
            }
            if let Some((_, n)) = best {
                outer[n].1.push(hole);
            }
        }
        let whole =
            |(ring, holes): (Vec<u32>, Vec<Vec<u32>>)| std::iter::once(ring).chain(holes).collect();
        outer.into_iter().map(whole).collect()
    }

    /// Where a ring that came from `was` to `now` goes next: as far to the left as it
    /// can, so what only touches at a corner stays apart.
    fn sharpest(
        &self,
        from: &BTreeMap<u32, BTreeSet<u32>>,
        out: V3,
        was: u32,
        now: u32,
    ) -> Option<u32> {
        let all = from.get(&now)?;
        if all.len() < 2 {
            return all.first().copied();
        }
        let at = |n: u32| self.corners[n as usize];
        let came = unit(minus(at(now), at(was)))?;
        let turn = |n: &u32| {
            let goes = unit(minus(at(*n), at(now))).unwrap_or(came);
            dot(out, cross(came, goes)).atan2(dot(came, goes))
        };
        let mut all: Vec<u32> = all.iter().copied().collect();
        all.sort_by(|a, b| turn(b).total_cmp(&turn(a)));
        all.first().copied()
    }

    /// Cuts the faces that cross `flat` in two along it, those of `only`, or all.
    pub(crate) fn split_by(&mut self, flat: Flat, only: Option<&[usize]>) {
        let mut bits = Vec::new();
        for bit in self.bits() {
            if only.is_some_and(|only| !only.contains(&bit.of)) {
                bits.push((bit, false));
                continue;
            }
            let cut = sides(&bit, flat);
            if cut.is_on {
                bits.push((bit, false));
                continue;
            }
            bits.extend(cut.over.map(|bit| (bit, false)));
            bits.extend(cut.under.map(|bit| (bit, true)));
        }
        // What's under is numbered after what's over, as if it were another's.
        let count = self.faces.len();
        let under: BTreeSet<usize> = bits.iter().filter(|b| b.1).map(|b| b.0.of).collect();
        let over: BTreeSet<usize> = bits.iter().filter(|b| !b.1).map(|b| b.0.of).collect();
        let bits = bits.into_iter().map(|(mut bit, is_under)| {
            if is_under && over.contains(&bit.of) && under.contains(&bit.of) {
                bit.of += count;
            }
            bit
        });
        if let Ok(made) = self.together(self, bits.collect()) {
            *self = made;
        }
    }
}

fn take(from: &mut BTreeMap<u32, BTreeSet<u32>>, a: u32, b: u32) {
    if let Some(all) = from.get_mut(&a) {
        all.remove(&b);
        if all.is_empty() {
            from.remove(&a);
        }
    }
}

/// `ring` as rings that come through no corner twice.
fn apart(ring: Vec<u32>) -> Vec<Vec<u32>> {
    let mut done = Vec::new();
    let mut way: Vec<u32> = Vec::new();
    for n in ring {
        if let Some(at) = way.iter().position(|was| *was == n) {
            done.push(way.split_off(at));
        }
        way.push(n);
    }
    done.push(way);
    done
}

/// Whether the ring of `places`, on a place turned `out`, goes round `at`: its edge
/// counts.
fn is_round(places: &[V3], out: V3, at: V3) -> bool {
    let ways = crate::faces::along(out);
    let flat = |p: V3| ways.map(|way| dot(way, minus(p, at)));
    let mut is_in = false;
    let next = places.iter().cycle().skip(1);
    for (a, b) in places.iter().zip(next) {
        let by = minus(*b, *a);
        let share = (dot(minus(at, *a), by) / dot(by, by).max(1.0e-18)).clamp(0.0, 1.0);
        if long(minus(plus(*a, by, share), at)) < NEAR * 2.0 {
            return true;
        }
        let (a, b) = (flat(*a), flat(*b));
        if (a[1] > 0.0) != (b[1] > 0.0) && a[0] + (b[0] - a[0]) * a[1] / (a[1] - b[1]) > 0.0 {
            is_in = !is_in;
        }
    }
    is_in
}

/// A shape's corners in order across, for finding those on an edge.
struct Near(Vec<(f64, u32)>);

impl Near {
    fn new(corners: &[V3]) -> Self {
        let mut all: Vec<(f64, u32)> = (0..).zip(corners).map(|(n, at)| (at[0], n)).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        Self(all)
    }

    /// The corners on the line from `a` to `b`, but for its ends, in order.
    fn on(&self, corners: &[V3], a: u32, b: u32) -> Vec<u32> {
        let (from, to) = (corners[a as usize], corners[b as usize]);
        let [low, high] = [from[0].min(to[0]) - NEAR, from[0].max(to[0]) + NEAR];
        let by = minus(to, from);
        let all = dot(by, by).max(1.0e-18);
        let start = self.0.partition_point(|(x, _)| *x < low);
        let mut on: Vec<(f64, u32)> = self.0[start..]
            .iter()
            .take_while(|(x, _)| *x <= high)
            .filter(|(_, n)| *n != a && *n != b)
            .filter_map(|(_, n)| {
                let at = corners[*n as usize];
                let share = dot(minus(at, from), by) / all;
                let is_on = share > 0.0
                    && share < 1.0
                    && long(minus(plus(from, by, share), at)) < NEAR * 2.0;
                is_on.then_some((share, *n))
            })
            .collect();
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        on.into_iter().map(|(_, n)| n).collect()
    }
}
