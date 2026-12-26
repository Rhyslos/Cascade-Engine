//! Places that push what's in them: wind by the side it catches, gravity of
//! their own, a pull to a point, thick air, and water that floats things by
//! how much of them is under. How hard something is pushed is worked out here
//! ([`Area::felt`]), from its outlines; whoever keeps the areas pushes it.

use crate::body::Key;
use crate::maths::{Bounds, Place, Turn, V2, least, most, v2};
use crate::shapes::{Bit, bulk_inside};
use crate::space::Space;

/// How hard air going a unit a second pushes on a side a unit long.
const AIR: f32 = 0.2;
/// How many corners stand for a whole round.
const ROUND: usize = 16;

/// What an area does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Does {
    /// Air going this fast, this strong: 1 is ordinary air.
    Wind {
        /// How fast it goes.
        speed: V2,
        /// How strong it is.
        strength: f32,
    },
    /// Its own gravity.
    Gravity {
        /// How it pulls, in units a second each second.
        pull: V2,
        /// In place of what's there already, not on top of it.
        instead: bool,
    },
    /// A pull to a place, or a push from it under 0, as gravity pulls: the
    /// heavy as fast as the light.
    Pull {
        /// Where to.
        at: Place,
        /// How hard, in units a second each second.
        strength: f32,
        /// How hard it takes things round it, anticlockwise.
        round: f32,
        /// How far off it's faded to nothing: 0 never fades.
        reach: f32,
    },
    /// Thick air: how quickly things stop going and spinning, a second.
    Slow {
        /// Going.
        going: f32,
        /// Spinning.
        spinning: f32,
    },
    /// Water.
    Water {
        /// What a square unit of it weighs.
        heavy: f32,
        /// How fast it flows.
        current: V2,
        /// How thick it is.
        thick: f32,
    },
}

/// An area: where it is and what it does.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    /// Its shape's plain pieces, anticlockwise, from `from`.
    pub pieces: Vec<Vec<V2>>,
    /// Where they're from.
    pub from: Place,
    /// What it does.
    pub does: Does,
}

/// The edge of a plain piece of something, from its middle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outline {
    /// Its corners, anticlockwise.
    pub points: Vec<V2>,
    /// The sides, from each corner to the next, that are only cuts inside a
    /// bigger shape.
    pub cuts: Vec<bool>,
}

/// Something in an area, as it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Going {
    /// Its middle.
    pub middle: Place,
    /// How fast it goes.
    pub moving: V2,
    /// How fast it spins.
    pub spinning: f32,
    /// What it weighs.
    pub weight: f32,
    /// How hard it is to turn.
    pub turning: f32,
}

/// What something feels of an area.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Felt {
    /// How much of it is in the area: 0 to 1.
    pub share: f32,
    /// How it's pushed.
    pub push: V2,
    /// How it's twisted.
    pub twist: f32,
}

impl Outline {
    /// The edge of `bit`, turned by `turn` and moved by `by`.
    pub(crate) fn of(bit: &Bit, by: V2, turn: Turn) -> Self {
        let bit = bit.placed(by, turn);
        let corners = bit.corners();
        let count = corners.len();
        let mut made = Self::default();
        if count == 1 || bit.radius > 0.0 {
            let per = (ROUND / count).max(2);
            for (n, corner) in corners.iter().enumerate() {
                // Round each corner from the side before to the side after.
                let (from, to) = match count {
                    1 => (v2(1.0, 0.0), v2(1.0, 0.0)),
                    _ => (bit.outs[(n + count - 1) % count], bit.outs[n]),
                };
                let whole = 2.0 * std::f32::consts::PI;
                let mut angle = Turn { c: to.x, s: to.y }
                    .seen_from(Turn {
                        c: from.x,
                        s: from.y,
                    })
                    .angle();
                if angle <= 0.0 {
                    angle += whole;
                }
                let steps = if count == 1 { ROUND } else { per };
                let last = if count == 1 { ROUND } else { per + 1 };
                for step in 0..last {
                    let out = Turn::by(angle * step as f32 / steps as f32).turn(from);
                    made.points.push(*corner + out * bit.radius);
                    made.cuts
                        .push(step + 1 == last && count > 1 && bit.inside >> n & 1 == 1);
                }
            }
            return made;
        }
        made.points.extend(corners);
        made.cuts
            .extend((0..count).map(|n| bit.inside >> n & 1 == 1));
        made
    }
}

/// The part of `points`, a plain piece, that's inside `of`, another, both
/// anticlockwise.
fn inside(points: &[V2], of: &[V2]) -> Vec<V2> {
    let mut left = points.to_vec();
    for n in 0..of.len() {
        let (a, b) = (of[n], of[(n + 1) % of.len()]);
        let side = b - a;
        let within = |p: V2| side.cross(p - a);
        let was = std::mem::take(&mut left);
        for m in 0..was.len() {
            let (p, q) = (was[m], was[(m + 1) % was.len()]);
            let (at_p, at_q) = (within(p), within(q));
            if at_p >= 0.0 {
                left.push(p);
            }
            if (at_p > 0.0 && at_q < 0.0) || (at_p < 0.0 && at_q > 0.0) {
                left.push(p + (q - p) * (at_p / (at_p - at_q)));
            }
        }
        if left.len() < 3 {
            return Vec::new();
        }
    }
    left
}

impl Area {
    /// The box round it.
    pub fn bounds(&self) -> Option<Bounds> {
        let from = v2(self.from.x as f32, self.from.y as f32);
        let mut all = self.pieces.iter().flatten().map(|p| *p + from);
        let first = all.next()?;
        Some(all.fold(Bounds::new(first, first), |b, p| {
            Bounds::new(b.low.least(p), b.high.most(p))
        }))
    }

    /// What something going as `going`, its edges `outlines`, feels of it over
    /// the next `seconds`, where `gravity` pulls it: nothing outside it.
    pub fn felt(
        &self,
        outlines: &[Outline],
        going: &Going,
        gravity: V2,
        seconds: f32,
    ) -> Option<Felt> {
        let half = seconds * 0.5;
        // Where it'll be half way through: a push held for the whole step
        // would otherwise lag, and what floats would bob higher and higher.
        let ahead = going.moving * half;
        let off = self.from.seen_from(going.middle) - ahead;
        let (mut whole, mut within) = (0.0, 0.0);
        let mut middles: Vec<(f32, V2)> = Vec::new();
        for outline in outlines {
            whole += bulk_inside(&outline.points).area;
            for piece in &self.pieces {
                let piece: Vec<V2> = piece.iter().map(|p| *p + off).collect();
                let part = inside(&outline.points, &piece);
                if part.len() > 2 {
                    let bulk = bulk_inside(&part);
                    within += bulk.area;
                    middles.push((bulk.area, bulk.middle));
                }
            }
        }
        if within <= 0.0 || whole <= 0.0 {
            return None;
        }
        let share = least(within / whole, 1.0);
        let mut felt = Felt {
            share,
            ..Felt::default()
        };
        let at = |r: V2| going.moving + crate::maths::spun(going.spinning, r);
        let mut push = |by: V2, r: V2| {
            felt.push += by;
            felt.twist += r.cross(by);
        };
        // The most of its speed one step may take, or it would swing back.
        let slowed = |rate: f32| rate / (1.0 + rate * seconds);
        match self.does {
            Does::Wind { speed, strength } => {
                let mut all = Vec::new();
                for outline in outlines {
                    let count = outline.points.len();
                    for n in 0..count {
                        if outline.cuts.get(n).copied().unwrap_or(false) {
                            continue;
                        }
                        let (a, b) = (outline.points[n], outline.points[(n + 1) % count]);
                        let middle = (a + b) * 0.5;
                        let (out, long) = (b - a).right().direction();
                        let into = -(speed - at(middle)).dot(out);
                        if into > 0.0 {
                            let by = -out * (into * into * long * AIR * strength * share);
                            all.push((by, middle));
                        }
                    }
                }
                // Never so hard in one step that it's blown past the wind.
                let sum = all.iter().fold(V2::ZERO, |sum, (by, _)| sum + *by);
                let faster = (speed - going.moving).length() * going.weight / seconds;
                let by = least(1.0, 0.5 * faster / most(sum.length(), 1.0e-6));
                for (one, middle) in all {
                    push(one * by, middle);
                }
            }
            Does::Gravity { pull, instead } => {
                let by = if instead { pull - gravity } else { pull };
                push(by * (going.weight * share), V2::ZERO);
            }
            Does::Pull {
                at,
                strength,
                round,
                reach,
            } => {
                let (to, far) = at.seen_from(going.middle).direction();
                let fades = if reach > 0.0 {
                    most(1.0 - far / reach, 0.0)
                } else {
                    1.0
                };
                // Gently right at the middle, or it would be flung through.
                let by = fades * share * going.weight * least(far * 2.0, 1.0);
                push((to * strength - to.left() * round) * by, V2::ZERO);
            }
            Does::Slow {
                going: slows,
                spinning,
            } => {
                push(
                    going.moving * (-slowed(slows * share) * going.weight),
                    V2::ZERO,
                );
                felt.twist -= going.spinning * slowed(spinning * share) * going.turning;
            }
            Does::Water {
                heavy,
                current,
                thick,
            } => {
                for (area, middle) in middles {
                    push(-gravity * (heavy * area), middle);
                    let rate = slowed(thick * heavy * area / going.weight);
                    push((current - at(middle)) * (rate * going.weight), middle);
                }
                felt.twist -= going.spinning * slowed(thick * share) * going.turning;
            }
        }
        Some(felt)
    }
}

impl Space {
    /// The edges of the body called `key`, from its middle, as it's turned:
    /// none of its lines.
    pub fn outlines(&self, key: Key) -> Vec<Outline> {
        let Some(kept) = self.slot(key).and_then(|slot| self.kept(slot)) else {
            return Vec::new();
        };
        let from = kept.turn.turn(-kept.middle);
        let bits = kept.bits.iter().filter(|b| !b.bit.is_line());
        bits.map(|b| Outline::of(&b.bit, from, kept.turn)).collect()
    }

    /// The bodies that fall and are near `area`, in order.
    pub fn loose_near(&self, area: &Bounds) -> Vec<Key> {
        let mut found = Vec::new();
        self.loose_slots(area, &mut found);
        let keys = found.iter().filter_map(|slot| Some(self.kept(*slot)?.key));
        keys.collect()
    }
}

/// The edges of a shape's bits as they stand, from `middle`.
pub fn outlines_from(bits: &[Bit], middle: V2) -> Vec<Outline> {
    let solid = bits.iter().filter(|b| !b.is_line());
    solid.map(|b| Outline::of(b, -middle, Turn::NONE)).collect()
}

#[cfg(test)]
#[path = "areas_tests.rs"]
mod tests;
