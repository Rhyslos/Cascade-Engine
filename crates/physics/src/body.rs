//! What a body is told to be when it's put in, and what's kept of it.

use crate::maths::{Bounds, Place, Turn, V2, most, v2};
use crate::shapes::{Bit, Bulk, Joins, Shape, Unfit, bulk_of};

/// What a body is called: whatever number whoever puts it in gives it.
/// Everything is worked out in the order of these, so the same numbers go
/// the same way.
pub type Key = u64;

/// How a body moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// Pulled by gravity, pushed about by what it meets.
    #[default]
    Falls,
    /// Moved by whoever put it in: pushes what's in its way, and is never
    /// pushed itself.
    Moved,
    /// Never moves.
    Still,
    /// Stands in for something that walks: placed anew before each step,
    /// never turned, pushing and pushed for that step alone.
    Walks,
}

/// What a surface is like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// How well it grips: 0 is ice.
    pub grip: f32,
    /// How much of its speed something bounces off with, 0 to 1.
    pub bounce: f32,
    /// How hard it is to roll on.
    pub rolls: f32,
    /// How fast it carries along what's on it, to the right as it's stood
    /// on.
    pub along: f32,
    /// Its own grip and bounce count, whatever it meets.
    pub wins: bool,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            grip: 0.6,
            bounce: 0.0,
            rolls: 0.02,
            along: 0.0,
            wins: false,
        }
    }
}

/// One shape of a body.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its shape.
    pub shape: Shape,
    /// What it's like to touch.
    pub surface: Surface,
    /// Its weight a square unit.
    pub weight: f32,
    /// The layers it's on: two parts meet only if they share one.
    pub layers: u32,
    /// Solid only from this side, as a platform jumped up through is from
    /// above.
    pub one_way: Option<V2>,
}

impl Part {
    /// A plain part of `shape`.
    pub fn new(shape: Shape) -> Self {
        Self {
            shape,
            surface: Surface::default(),
            weight: 1.0,
            layers: 1,
            one_way: None,
        }
    }
}

/// What a body is to be.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    /// How it moves.
    pub kind: Kind,
    /// Where its own place is.
    pub place: Place,
    /// How it's turned.
    pub turn: Turn,
    /// How fast it's going, units a second, its middle.
    pub moving: V2,
    /// How fast it's spinning, radians a second, anticlockwise.
    pub spinning: f32,
    /// Its weight, if not from its parts.
    pub weight: Option<f32>,
    /// Its middle, if not from its parts.
    pub middle: Option<V2>,
    /// How hard it is to turn, if not from its parts.
    pub turning: Option<f32>,
    /// Its share of the world's gravity.
    pub gravity: f32,
    /// How quickly it slows down by itself: 1 loses about two thirds of its
    /// speed a second.
    pub slows: f32,
    /// How quickly it stops spinning by itself.
    pub spin_slows: f32,
    /// How hard what it lies on drags on it, units a second each second,
    /// for what's seen from above.
    pub drag: f32,
    /// A push it's always given.
    pub push: V2,
    /// A twist it's always given.
    pub twist: f32,
    /// Never moved across.
    pub lock_across: bool,
    /// Never moved up or down.
    pub lock_up: bool,
    /// Never turned.
    pub lock_turn: bool,
    /// Never skips past other moving things however fast it goes, as well
    /// as still ones.
    pub fast: bool,
    /// Falls asleep when it's still.
    pub sleeps: bool,
    /// Stands still for now, as a solid thing, keeping its speed for after.
    pub held: bool,
    /// Bodies of the same family never meet: 0 is none.
    pub family: u64,
    /// The bodies it never meets.
    pub never: Vec<Key>,
    /// What it is, a bit each, for `never_tags`.
    pub tags: u32,
    /// It never meets what's any of these.
    pub never_tags: u32,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            kind: Kind::Falls,
            place: Place::default(),
            turn: Turn::NONE,
            moving: V2::ZERO,
            spinning: 0.0,
            weight: None,
            middle: None,
            turning: None,
            gravity: 1.0,
            slows: 0.0,
            spin_slows: 0.0,
            drag: 0.0,
            push: V2::ZERO,
            twist: 0.0,
            lock_across: false,
            lock_up: false,
            lock_turn: false,
            fast: false,
            sleeps: true,
            held: false,
            family: 0,
            never: Vec::new(),
            tags: 0,
            never_tags: 0,
        }
    }
}

/// A bit of a body, and its box in the tree.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KeptBit {
    pub(crate) bit: Bit,
    pub(crate) part: u32,
    pub(crate) leaf: u32,
    pub(crate) bounds: Bounds,
}

/// A body as it's kept.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Kept {
    pub(crate) key: Key,
    pub(crate) made: Body,
    pub(crate) parts: Vec<Part>,
    pub(crate) bits: Vec<KeptBit>,
    /// Where its middle is.
    pub(crate) at: Place,
    pub(crate) turn: Turn,
    /// Its middle from its own place.
    pub(crate) middle: V2,
    pub(crate) moving: V2,
    pub(crate) spinning: f32,
    pub(crate) weight: f32,
    /// How hard it is to turn.
    pub(crate) turning: f32,
    /// How easily it's moved, across and up, and turned: 0 for not at all.
    pub(crate) ease: V2,
    pub(crate) turn_ease: f32,
    /// How far its farthest point is from its middle.
    pub(crate) reach: f32,
    /// How thin its thinnest bit is.
    pub(crate) thin: f32,
    /// Only round about its own middle, so spinning moves nothing.
    pub(crate) round: bool,
    /// Pushes and twists asked for since the last step.
    pub(crate) pushed: V2,
    pub(crate) twisted: f32,
    pub(crate) awake: bool,
    /// How long it's been still, in seconds.
    pub(crate) rested: f32,
    /// Whether it still lies where it was put in.
    pub(crate) unmoved: bool,
    /// Where it's hung about without getting anywhere, how it was turned
    /// there, and for how long.
    pub(crate) lingers: (Place, Turn, f32),
    /// The sleeping group it's in.
    pub(crate) group: Option<u32>,
    /// How far it went and turned in the last step.
    pub(crate) went: V2,
    pub(crate) spun: f32,
    /// Where a moved one is to be after the next step.
    pub(crate) glides: Option<(Place, Turn)>,
    /// One-way parts it's passing through, by body and part.
    pub(crate) passes: Vec<(Key, u32)>,
    /// For something that walks: what it stands on, which it weighs on by a
    /// push at its feet and not by touching it.
    pub(crate) stands_on: Option<Key>,
    /// Its bits' boxes are to be looked round for new neighbours.
    pub(crate) stirred: bool,
}

/// The least a falling body weighs.
const LEAST_WEIGHT: f32 = 1.0e-4;

impl Kept {
    /// Whether pushes move it.
    pub(crate) fn is_loose(&self) -> bool {
        matches!(self.made.kind, Kind::Falls | Kind::Walks) && !self.made.held
    }

    /// Whether it's to be thought about this step.
    pub(crate) fn is_active(&self) -> bool {
        match self.made.kind {
            Kind::Falls => self.awake && !self.made.held,
            Kind::Walks => true,
            Kind::Moved => self.glides.is_some(),
            Kind::Still => false,
        }
    }

    /// Where its own place is.
    pub(crate) fn place(&self) -> Place {
        self.at.moved(-self.turn.turn(self.middle))
    }

    /// How fast the point `from_middle` of it is going.
    pub(crate) fn speed_at(&self, from_middle: V2) -> V2 {
        self.moving + crate::maths::spun(self.spinning, from_middle)
    }

    /// Its weight, middle and reach worked out from its parts and what it's
    /// made to be, its own place staying where it is.
    pub(crate) fn weigh(&mut self) {
        let place = self.place();
        let mut bulk = Bulk::default();
        let mut shape = Bulk::default();
        for kept in &self.bits {
            if kept.bit.is_line() {
                continue;
            }
            let own = bulk_of(&kept.bit);
            shape = shape.with(own);
            let by = most(self.parts[kept.part as usize].weight, 0.0);
            if by > 0.0 {
                bulk = bulk.with(Bulk {
                    area: own.area * by,
                    middle: own.middle,
                    turning: own.turning * by,
                });
            }
        }
        // Weightless as made: as its shape would weigh, spread evenly.
        if bulk.area <= 0.0 {
            bulk = shape;
        }
        let made = &self.made;
        let from = bulk.area;
        let weight = most(made.weight.unwrap_or(from), LEAST_WEIGHT);
        let mut turning = if from > 0.0 {
            bulk.turning * (weight / from)
        } else {
            0.0
        };
        self.middle = made.middle.unwrap_or(bulk.middle);
        // Turned about a middle that isn't its shape's own.
        turning += weight * (self.middle - bulk.middle).length_squared();
        let turning = made.turning.unwrap_or(turning);
        self.weight = weight;
        self.at = place.moved(self.turn.turn(self.middle));
        self.reach = 0.0;
        self.thin = f32::INFINITY;
        self.round = true;
        for kept in &self.bits {
            for p in kept.bit.corners() {
                let far = (*p - self.middle).length();
                self.reach = most(self.reach, far + kept.bit.radius);
                self.round &= kept.bit.count == 1 && far < 1.0e-4;
            }
            self.thin = crate::maths::least(self.thin, kept.bit.thinness());
        }
        self.turning = most(turning, 0.0);
        self.ease_out();
    }

    /// How easily it's moved and turned, from its weight and what's locked.
    pub(crate) fn ease_out(&mut self) {
        let loose = self.is_loose();
        let weight = self.weight;
        let easy = |locked: bool| if locked || !loose { 0.0 } else { 1.0 / weight };
        self.ease = v2(easy(self.made.lock_across), easy(self.made.lock_up));
        let stiff = !loose || self.made.lock_turn || self.made.kind == Kind::Walks;
        let least_turning = weight * crate::shapes::SLOP * crate::shapes::SLOP;
        self.turn_ease = if stiff || self.turning <= 0.0 {
            0.0
        } else {
            1.0 / most(self.turning, least_turning)
        };
    }

    /// How far its middle may go in `seconds` as it's going now.
    pub(crate) fn may_go(&self, gravity: V2, seconds: f32) -> V2 {
        if !self.is_active() {
            return V2::ZERO;
        }
        let falls = self.made.kind == Kind::Falls;
        let pull = |ease: f32, pull: f32| {
            if falls && ease > 0.0 {
                pull * self.made.gravity * seconds
            } else {
                0.0
            }
        };
        let faster = v2(pull(self.ease.x, gravity.x), pull(self.ease.y, gravity.y));
        (self.moving + faster) * seconds
    }

    /// The box round `bit` where it is now.
    pub(crate) fn bounds_of(&self, bit: &Bit) -> Bounds {
        let place = self.place();
        bit.bounds(v2(place.x as f32, place.y as f32), self.turn)
    }
}

/// A part's bits: a one-way part's are the sides that face its way, but for
/// one that `falls`, which must lie on something too.
pub(crate) fn bits_of(part: &Part, falls: bool) -> Result<Vec<Bit>, Unfit> {
    let bits = part.shape.bits()?;
    let Some(way) = part.one_way.filter(|_| !falls) else {
        return Ok(bits);
    };
    let (way, long) = way.direction();
    if long <= 0.0 {
        return Err(Unfit::new("A one-way part needs a way it's solid from."));
    }
    let mut sides: Vec<(V2, V2)> = Vec::new();
    for bit in &bits {
        if bit.is_line() {
            let (a, b) = (bit.points[0], bit.points[1]);
            let faces = bit.outs[0].dot(way);
            if faces > 0.25 {
                sides.push((a, b));
            } else if faces < -0.25 {
                sides.push((b, a));
            }
            continue;
        }
        let points: Vec<V2> = if bit.radius > 0.0 {
            // Near enough round: sixteen sides at each corner.
            let rounds: Vec<V2> = bit
                .corners()
                .iter()
                .flat_map(|c| crate::cutting::ring_of(*c, bit.radius, 16))
                .collect();
            crate::cutting::wrapped(&rounds)
        } else {
            bit.corners().to_vec()
        };
        let count = points.len();
        for n in 0..count {
            let (a, b) = (points[n], points[(n + 1) % count]);
            let is_cut = bit.radius <= 0.0 && bit.inside & (1 << n) != 0;
            if !is_cut && (b - a).right().direction().0.dot(way) > 0.25 {
                sides.push((a, b));
            }
        }
    }
    if sides.is_empty() {
        return Err(Unfit::new(
            "No side of a one-way part faces the way it's solid from.",
        ));
    }
    let joined = |a: V2, b: V2| (a - b).length_squared() < 1.0e-8;
    Ok(sides
        .iter()
        .map(|(a, b)| {
            let joins = Joins {
                before: sides.iter().find(|(_, q)| joined(*q, *a)).map(|(p, _)| *p),
                after: sides.iter().find(|(p, _)| joined(*p, *b)).map(|(_, q)| *q),
                both_sides: false,
            };
            Bit::piece(*a, *b, joins)
        })
        .collect())
}
