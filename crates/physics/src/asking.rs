//! Asking what's where: along a line, in the way of a shape, at a point,
//! in a shape, and how near.

use crate::body::{Kept, Key, Kind};
use crate::maths::{Bounds, Place, Turn, V2, v2};
use crate::reaching::{apart, cast};
use crate::shapes::{Bit, Shape, Unfit};
use crate::space::{Space, slot_and_bit};

/// What to look for.
#[derive(Debug, Clone, PartialEq)]
pub struct Looking {
    /// Only what's on one of these layers.
    pub layers: u32,
    /// None of these bodies.
    pub but: Vec<Key>,
    /// None of this family: 0 is none.
    pub family: u64,
    /// Bodies that fall.
    pub falling: bool,
    /// Bodies that stand still or are moved by hand.
    pub firm: bool,
    /// Something it starts inside of counts, met at once.
    pub from_inside: bool,
    /// One-way parts count from their back too.
    pub one_way_back: bool,
}

impl Default for Looking {
    fn default() -> Self {
        Self {
            layers: u32::MAX,
            but: Vec::new(),
            family: 0,
            falling: true,
            firm: true,
            from_inside: false,
            one_way_back: false,
        }
    }
}

/// Something found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// The body.
    pub key: Key,
    /// Which of its parts.
    pub part: u32,
    /// Which of its bits, for one made of many (a line's pieces).
    pub bit: u32,
    /// How much of the way it was met, from 0 to 1.
    pub at: f32,
    /// Where.
    pub place: Place,
    /// The way out of it.
    pub out: V2,
}

/// How near something is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearest {
    /// How far apart: under 0 when they overlap.
    pub far: f32,
    /// The nearest place on the first.
    pub on_a: Place,
    /// The nearest place on the second.
    pub on_b: Place,
    /// The way from the first to the second.
    pub way: V2,
}

fn near_place(place: Place) -> V2 {
    v2(place.x as f32, place.y as f32)
}

impl Space {
    fn wanted(&self, looking: &Looking, kept: &Kept, part: u32) -> bool {
        let kind = match kept.made.kind {
            Kind::Falls => looking.falling,
            Kind::Still | Kind::Moved => looking.firm,
            Kind::Walks => false,
        };
        let layers = kept.parts[part as usize].layers;
        kind && layers & looking.layers != 0
            && (looking.family == 0 || kept.made.family != looking.family)
            && !looking.but.contains(&kept.key)
    }

    /// Hands `found` each bit wanted whose box meets `area`, in the order of
    /// the bodies' keys.
    fn bits_near(&self, looking: &Looking, area: &Bounds) -> Vec<(Key, u32, u32)> {
        let mut found = Vec::new();
        for tree in [&self.still, &self.loose] {
            tree.near(area, &mut |holds| {
                let (slot, n) = slot_and_bit(holds);
                if let Some(kept) = self.kept(slot)
                    && let Some(bit) = kept.bits.get(n)
                    && self.wanted(looking, kept, bit.part)
                {
                    found.push((kept.key, n as u32, slot));
                }
                true
            });
        }
        found.sort_unstable();
        found
    }

    /// Everything `shape` meets as it goes from `from`, turned `turn`, by
    /// `by`: the first place it meets each body, nearest first.
    pub fn sweep_all(
        &self,
        shape: &Shape,
        from: Place,
        turn: Turn,
        by: V2,
        looking: &Looking,
    ) -> Result<Vec<Found>, Unfit> {
        let bits: Vec<Bit> = shape
            .bits()?
            .iter()
            .map(|b| b.placed(V2::ZERO, turn))
            .collect();
        Ok(self.sweep_bits(&bits, from, by, looking, false))
    }

    /// The first thing `shape` meets as it goes from `from`, turned `turn`,
    /// by `by`.
    pub fn sweep(
        &self,
        shape: &Shape,
        from: Place,
        turn: Turn,
        by: V2,
        looking: &Looking,
    ) -> Result<Option<Found>, Unfit> {
        let bits: Vec<Bit> = shape
            .bits()?
            .iter()
            .map(|b| b.placed(V2::ZERO, turn))
            .collect();
        Ok(self
            .sweep_bits(&bits, from, by, looking, true)
            .first()
            .copied())
    }

    /// The first thing a line from `from` going `by` meets.
    pub fn ray(&self, from: Place, by: V2, looking: &Looking) -> Option<Found> {
        self.sweep_bits(&[Bit::round(V2::ZERO, 0.0)], from, by, looking, true)
            .first()
            .copied()
    }

    /// Everything a line from `from` going `by` meets, nearest first.
    pub fn ray_all(&self, from: Place, by: V2, looking: &Looking) -> Vec<Found> {
        self.sweep_bits(&[Bit::round(V2::ZERO, 0.0)], from, by, looking, false)
    }

    /// What the body called `key` would meet going `by`, itself left out.
    pub fn sweep_body(&self, key: Key, by: V2, looking: &Looking) -> Option<Found> {
        let kept = self.kept(self.slot(key)?)?;
        let bits: Vec<Bit> = kept
            .bits
            .iter()
            .map(|b| b.bit.placed(V2::ZERO, kept.turn))
            .collect();
        let mut looking = looking.clone();
        looking.but.push(key);
        self.sweep_bits(&bits, kept.place(), by, &looking, true)
            .first()
            .copied()
    }

    /// The first place `bits`, seen from `from`, meet each body as they go
    /// by `by`; only the first of all, if `only_first`.
    pub(crate) fn sweep_bits(
        &self,
        bits: &[Bit],
        from: Place,
        by: V2,
        looking: &Looking,
        only_first: bool,
    ) -> Vec<Found> {
        let mut all: Vec<Found> = Vec::new();
        if !from.is_finite() || !by.is_finite() {
            return all;
        }
        for own in bits {
            let round = own.bounds(V2::ZERO, Turn::NONE);
            let half = (round.high - round.low) * 0.5;
            let middle = near_place(from) + (round.high + round.low) * 0.5;
            let mut first = 1.0;
            for tree in [&self.still, &self.loose] {
                tree.along(middle, half, by, &mut |holds, wanted| {
                    let (slot, n) = slot_and_bit(holds);
                    let Some(kept) = self.kept(slot) else {
                        return wanted;
                    };
                    let Some(bit) = kept.bits.get(n) else {
                        return wanted;
                    };
                    if !self.wanted(looking, kept, bit.part) {
                        return wanted;
                    }
                    let Some(found) = meet(kept, n, own, from, by, looking) else {
                        return wanted;
                    };
                    let same = all.iter_mut().find(|f| f.key == found.key);
                    match same {
                        Some(was) if (was.at, was.bit) <= (found.at, found.bit) => {}
                        Some(was) => *was = found,
                        None => all.push(found),
                    }
                    if only_first && found.at < first {
                        first = found.at;
                    }
                    if only_first { first } else { wanted }
                });
            }
        }
        all.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.key.cmp(&b.key)));
        all
    }

    /// The bodies overlapping `shape` at `at`, turned `turn`, in order.
    pub fn within(
        &self,
        shape: &Shape,
        at: Place,
        turn: Turn,
        looking: &Looking,
    ) -> Result<Vec<Key>, Unfit> {
        let bits: Vec<Bit> = shape
            .bits()?
            .iter()
            .map(|b| b.placed(V2::ZERO, turn))
            .collect();
        Ok(self.overlapping(&bits, at, looking))
    }

    pub(crate) fn overlapping(&self, bits: &[Bit], at: Place, looking: &Looking) -> Vec<Key> {
        let mut found: Vec<Key> = Vec::new();
        for own in bits {
            let area = own.bounds(near_place(at), Turn::NONE);
            for (key, n, slot) in self.bits_near(looking, &area) {
                if let Some(kept) = self.kept(slot)
                    && !found.contains(&key)
                {
                    let bit = kept.bits[n as usize].bit;
                    let seen = bit.placed(kept.place().seen_from(at), kept.turn);
                    if apart(own, &seen).far < 0.0 {
                        found.push(key);
                    }
                }
            }
        }
        found.sort_unstable();
        found
    }

    /// The bodies at `at`, in order.
    pub fn at(&self, at: Place, looking: &Looking) -> Vec<Key> {
        self.overlapping(&[Bit::round(V2::ZERO, 1.0e-4)], at, looking)
    }

    /// How near two bodies are to each other.
    pub fn nearest(&self, a: Key, b: Key) -> Option<Nearest> {
        let (a, b) = (self.kept(self.slot(a)?)?, self.kept(self.slot(b)?)?);
        let between = b.place().seen_from(a.place());
        let mut best: Option<Nearest> = None;
        for one in &a.bits {
            let seen_one = one.bit.placed(V2::ZERO, a.turn);
            for other in &b.bits {
                let seen = other.bit.placed(between, b.turn);
                let gap = apart(&seen_one, &seen);
                if best.is_none_or(|b| gap.far < b.far) {
                    best = Some(Nearest {
                        far: gap.far,
                        on_a: a.place().moved(gap.on_a),
                        on_b: a.place().moved(gap.on_b),
                        way: gap.way,
                    });
                }
            }
        }
        best
    }

    /// The nearest place on the body called `key` to `at`, and how far:
    /// under 0 for a place inside it.
    pub fn nearest_to(&self, key: Key, at: Place) -> Option<(Place, f32)> {
        let kept = self.kept(self.slot(key)?)?;
        let dot = Bit::round(kept.turn.back(at.seen_from(kept.place())), 0.0);
        let mut best: Option<(V2, f32)> = None;
        for bit in &kept.bits {
            let gap = apart(&bit.bit, &dot);
            if best.is_none_or(|(_, far)| gap.far < far) {
                best = Some((gap.on_a, gap.far));
            }
        }
        best.map(|(on, far)| (kept.place().moved(kept.turn.turn(on)), far))
    }
}

/// Where `own`, seen from `from` and going `by`, meets the bit `n` of
/// `kept`.
fn meet(kept: &Kept, n: usize, own: &Bit, from: Place, by: V2, looking: &Looking) -> Option<Found> {
    let bit = kept.bits.get(n)?;
    let mut seen = bit.bit.placed(kept.place().seen_from(from), kept.turn);
    let joins = seen.line.take();
    let gap = apart(&seen, own);
    let made = |at: f32, place: V2, out: V2| Found {
        key: kept.key,
        part: bit.part,
        bit: n as u32,
        at,
        place: from.moved(place),
        out,
    };
    if gap.far < 0.0 {
        return looking.from_inside.then(|| made(0.0, gap.on_a, gap.way));
    }
    let is_one_way = kept.parts[bit.part as usize].one_way.is_some();
    if let Some(joins) = joins
        && !joins.both_sides
        && !(is_one_way && looking.one_way_back)
        && by.dot(seen.outs[0]) >= 0.0
    {
        return None;
    }
    let met = cast(&seen, own, by)?;
    Some(made(met.part, met.at, met.out))
}
