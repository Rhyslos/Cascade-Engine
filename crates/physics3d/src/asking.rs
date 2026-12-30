//! Asking a space what's where, with nothing moved: what a line or a shape
//! meets on its way, and what a shape touches where it's put.

use crate::body::{Kept, KeptPart, Key, Kind, Surface};
use crate::general;
use crate::maths::{Bounds, M3, Place, V3, least, most};
use crate::shapes::{Convex, Shape};
use crate::space::Space;
use crate::touching::{MARGIN, Touch, touch};

/// How much of its way something may go into what it passes along.
pub(crate) const GRAZES: f32 = 0.004;

/// What's asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Among<'a> {
    /// Parts on any of these layers.
    pub layers: u32,
    /// None of these bodies.
    pub but: &'a [Key],
    /// Only what doesn't fall.
    pub only_firm: bool,
    /// What asks is any of these: not what never meets that.
    pub tags: u128,
}

impl Default for Among<'_> {
    fn default() -> Self {
        Self {
            layers: u32::MAX,
            but: &[],
            only_firm: false,
            tags: 0,
        }
    }
}

/// What's met on the way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Met {
    /// Whose it is, and which of its parts.
    pub key: Key,
    /// Its part.
    pub part: u32,
    /// How much of the way there is to it.
    pub share: f32,
    /// Where it's met.
    pub at: Place,
    /// The way out of it there.
    pub out: V3,
    /// What it's like to touch.
    pub surface: Surface,
}

/// The size a point is taken as.
const DOT: f32 = 1.0e-4;

/// The nearest place on something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nearest {
    /// Whose it is.
    pub key: Key,
    /// Its part.
    pub part: u32,
    /// Where.
    pub at: Place,
    /// How far off that is: 0 from inside it.
    pub far: f32,
}

/// Something touched, or nearly: out of it, from the middle of what was put
/// there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beside {
    /// Whose it is.
    pub key: Key,
    /// Its part.
    pub part: u32,
    /// The way out of it.
    pub out: V3,
    /// Where, from the middle of what was put there, and how far apart they are
    /// there: under 0 they're into each other.
    pub points: [(V3, f32); 4],
    /// How many points.
    pub count: usize,
    /// What it's like to touch.
    pub surface: Surface,
}

impl Beside {
    /// Its points.
    pub fn points(&self) -> &[(V3, f32)] {
        &self.points[..self.count]
    }

    /// The least gap of its points.
    pub fn nearest(&self) -> f32 {
        let all = self.points().iter();
        all.fold(f32::INFINITY, |n, (_, gap)| least(n, *gap))
    }
}

impl Space {
    fn is_among(kept: &Kept, part: usize, among: &Among<'_>) -> bool {
        let is_firm = kept.made.kind != Kind::Falls || kept.made.held;
        (is_firm || !among.only_firm)
            && kept.parts[part].made.layers & among.layers != 0
            && kept.made.never_tags & among.tags == 0
            && !among.but.contains(&kept.key)
    }

    /// The first thing `shape`, turned by `turn`, meets going from `from` by
    /// `by`: but for what it's into already where it starts.
    pub fn sweep(
        &self,
        shape: &Shape,
        turn: &M3,
        from: Place,
        by: V3,
        among: &Among<'_>,
    ) -> Option<Met> {
        let solid = shape.solid();
        let bounds = solid.bounds(from.near(), turn);
        let (middle, half) = (bounds.middle(), (bounds.high - bounds.low) * 0.5);
        let mut first: Option<Met> = None;
        let mut look = |holds: u64, wanted: f32| {
            let (kept, n) = self.held(holds);
            let Some(kept) = kept.filter(|k| Self::is_among(k, n, among)) else {
                return wanted;
            };
            let part = &kept.parts[n];
            let apart = kept.at.seen_from(from) + part.from;
            let theirs = part.made.shape.solid();
            let met = if let Shape::Ground(ground) = &part.made.shape {
                let own = |v: V3| part.table.back(v);
                let turn = part.table.flipped().then(turn);
                let met = ground.met(solid, &turn, own(-apart), own(by));
                met.map(|(share, out, which)| {
                    let surface = ground.surface(which).copied();
                    (share, part.table.turn(out), surface)
                })
            } else {
                let share = general::cast(solid, turn, theirs, &part.table, apart, -by);
                // Into it from the start, it's left to be asked for by itself.
                let share = share.filter(|s| {
                    *s > 0.0
                        || general::far_apart(solid, turn, theirs, &part.table, apart).0 > -MARGIN
                });
                share.map(|share| {
                    let there = apart - by * share;
                    let way = general::far_apart(solid, turn, theirs, &part.table, there).1;
                    (share, -way, None)
                })
            };
            let Some((share, out, surface)) = met else {
                return wanted;
            };
            // Along it, and no more into it than a hair, it's passed by.
            let goes_in = by.dot(out) < -GRAZES * by.length();
            if first.is_none_or(|f| share < f.share) && goes_in {
                let on = turn.turn(solid.farthest(-turn.back(out))) - out * solid.round();
                first = Some(Met {
                    key: kept.key,
                    part: n as u32,
                    share,
                    at: from.moved(by * share + on),
                    out,
                    surface: surface.unwrap_or(part.made.surface),
                });
            }
            least(wanted, first.map_or(1.0, |f| f.share))
        };
        self.along(middle, half, by, &mut look);
        first
    }

    /// The first thing a line from `from` by `by` meets.
    pub fn line(&self, from: Place, by: V3, among: &Among<'_>) -> Option<Met> {
        // As fine as a hair: next to nothing beside what it's asked of.
        let hair = Shape::ball(1.0e-4);
        self.sweep(&hair, &M3::NONE, from, by, among)
    }

    /// The nearest place to `at` on anything within `far` of it: the least named
    /// of those as near.
    pub fn nearest(&self, at: Place, far: f32, among: &Among<'_>) -> Option<Nearest> {
        let room = Bounds::new(at.near(), at.near()).grown(far);
        let mut all: Vec<(Key, u32, u64)> = Vec::new();
        self.near_box(&room, &mut |holds| {
            let (kept, n) = self.held(holds);
            if let Some(kept) = kept.filter(|k| Self::is_among(k, n, among)) {
                all.push((kept.key, n as u32, holds));
            }
        });
        all.sort_unstable();
        let mut best: Option<Nearest> = None;
        for (key, n, holds) in all {
            let within = best.map_or(far, |b| b.far);
            let Some(kept) = self.held(holds).0 else {
                continue;
            };
            let near = Self::nearest_of(kept, n, at, within);
            if let Some(near) = near.filter(|n| n.far < within || best.is_none()) {
                best = Some(Nearest { key, ..near });
            }
        }
        best
    }

    /// The nearest place to `at` on the body `key`, wherever it is.
    pub fn nearest_on(&self, key: Key, at: Place) -> Option<Nearest> {
        let kept = self.kept(self.slot(key)?)?;
        let mut best: Option<Nearest> = None;
        for n in 0..kept.parts.len() as u32 {
            let within = best.map_or(f32::MAX, |b| b.far);
            let near = Self::nearest_of(kept, n, at, within);
            if let Some(near) = near.filter(|n| best.is_none() || n.far < within) {
                best = Some(near);
            }
        }
        best
    }

    /// The nearest place to `at` on a body's part, if it's within `far`.
    fn nearest_of(kept: &Kept, n: u32, at: Place, far: f32) -> Option<Nearest> {
        let part = &kept.parts[n as usize];
        let apart = kept.at.seen_from(at) + part.from;
        let to = if let Shape::Ground(ground) = &part.made.shape {
            let own = part.table.back(-apart);
            part.table.turn(ground.nearest(own, far)? - own)
        } else {
            let point = Shape::ball(DOT);
            let theirs = part.made.shape.solid();
            let (gap, way) =
                general::far_apart(point.solid(), &M3::NONE, theirs, &part.table, apart);
            let gap = most(gap, 0.0);
            way * if gap > 0.0 { gap + DOT } else { 0.0 }
        };
        let long = to.length();
        (long <= far).then(|| Nearest {
            key: kept.key,
            part: n,
            at: at.moved(to),
            far: long,
        })
    }

    /// How far two bodies are apart, 0 if they touch: but for ground, which is
    /// told by the nearest place on it to the other's middle.
    pub fn far_apart(&self, a: Key, b: Key) -> Option<f32> {
        let (ka, kb) = (self.kept(self.slot(a)?)?, self.kept(self.slot(b)?)?);
        let mut nearest = f32::INFINITY;
        for pa in &ka.parts {
            for pb in &kb.parts {
                let is_ground = |p: &KeptPart| matches!(p.made.shape, Shape::Ground(_));
                if is_ground(pa) || is_ground(pb) {
                    continue;
                }
                let apart = kb.at.seen_from(ka.at) + pb.from - pa.from;
                let (sa, sb) = (pa.made.shape.solid(), pb.made.shape.solid());
                let gap = general::far_apart(sa, &pa.table, sb, &pb.table, apart).0;
                nearest = least(nearest, most(gap, 0.0));
            }
        }
        if nearest.is_finite() {
            return Some(nearest);
        }
        let of = |key: Key, at: Place| self.nearest_on(key, at).map(|n| n.far);
        Some(least(of(a, kb.at)?, of(b, ka.at)?))
    }

    /// Everything that may move and is at least partly in `shape`, turned by
    /// `turn` with its middle at `at`.
    pub fn moving_in(&self, shape: &Shape, turn: &M3, at: Place, among: &Among<'_>) -> Vec<Key> {
        let solid = shape.solid();
        let bounds = solid.bounds(at.near(), turn);
        let mut found: Vec<Key> = Vec::new();
        self.near_moving(&bounds, &mut |holds| {
            let (kept, n) = self.held(holds);
            let Some(kept) = kept.filter(|k| Self::is_among(k, n, among)) else {
                return true;
            };
            if found.last() == Some(&kept.key) {
                return true;
            }
            let part = &kept.parts[n];
            let apart = kept.at.seen_from(at) + part.from;
            let theirs = part.made.shape.solid();
            let point = Shape::ball(DOT);
            let is_in = |theirs: &dyn Convex| {
                general::far_apart(solid, turn, theirs, &part.table, apart).0 < 0.0
            };
            // Its middle in it settles it for nearly all.
            let is = !matches!(part.made.shape, Shape::Ground(_))
                && (is_in(point.solid()) || is_in(theirs));
            if is {
                found.push(kept.key);
            }
            true
        });
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Everything `shape`, turned by `turn` with its middle at `at`, touches or
    /// is nearer than `near` to, no more than [`MARGIN`].
    pub fn beside(
        &self,
        shape: &Shape,
        turn: &M3,
        at: Place,
        among: &Among<'_>,
        hear: &mut dyn FnMut(&Beside),
    ) {
        let bounds = shape.solid().bounds(at.near(), turn).grown(MARGIN);
        let mut all: Vec<(Key, u32, u64)> = Vec::new();
        self.near_box(&bounds, &mut |holds| {
            let (kept, n) = self.held(holds);
            if let Some(kept) = kept.filter(|k| Self::is_among(k, n, among)) {
                all.push((kept.key, n as u32, holds));
            }
        });
        all.sort_unstable();
        let mut found = Vec::new();
        for (key, n, holds) in all {
            let Some(kept) = self.held(holds).0 else {
                continue;
            };
            let part = &kept.parts[n as usize];
            let apart = kept.at.seen_from(at) + part.from;
            let mut tell = |touch: &Touch, surface: Surface| {
                if touch.is_none() {
                    return;
                }
                let mut points = [(V3::ZERO, 0.0); 4];
                for (own, p) in points.iter_mut().zip(touch.points()) {
                    *own = (p.at, p.gap);
                }
                hear(&Beside {
                    key,
                    part: n,
                    out: touch.way,
                    points,
                    count: touch.points().len(),
                    surface,
                });
            };
            if let Shape::Ground(ground) = &part.made.shape {
                let own = part.table.flipped().then(turn);
                let place = part.table.back(-apart);
                ground.touches(shape, &own, place, V3::ZERO, &mut found);
                for (touch, which, _) in &found {
                    let surface = ground.surface(*which).copied();
                    let touch = touch.stood(&part.table).seen_from(-apart);
                    tell(&touch, surface.unwrap_or(part.made.surface));
                }
            } else {
                let told = touch(&part.made.shape, &part.table, shape, turn, -apart);
                tell(&told.seen_from(-apart), part.made.surface);
            }
        }
    }
}

#[cfg(test)]
#[path = "asking_tests.rs"]
mod tests;
