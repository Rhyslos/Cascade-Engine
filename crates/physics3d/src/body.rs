//! What a body is told to be when it's put in, and what's kept of it.

use crate::flow::Face;
use crate::maths::{Bounds, M3, Place, S3, Turn, V3, least, most, v3, within};
use crate::shapes::{Bulk, Shape, Unfit, reach};
use crate::solver::Heft;
use crate::spinning::is_even;
use crate::touching::SLOP;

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
    /// pushed itself, unless it's given a [`Body::strength`].
    Moved,
    /// Never moves.
    Still,
}

/// What a surface is like. What's not told is as made ([`Surface::default`]),
/// so more can be added.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// How well it grips: 0 is ice.
    pub grip: f32,
    /// How much of its speed something bounces off with, 0 to 1.
    pub bounce: f32,
    /// How hard it is to roll on.
    pub rolls: f32,
    /// How fast it carries along what's on it, as the body's own ways lie.
    pub along: V3,
    /// Its own grip and bounce count, whatever it meets.
    pub wins: bool,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            grip: 0.6,
            bounce: 0.0,
            rolls: 0.05,
            along: V3::ZERO,
            wins: false,
        }
    }
}

impl Surface {
    /// How the two meet: the grip, the bounce and how hard it is to roll.
    pub fn meets(&self, other: &Surface) -> (f32, f32, f32) {
        let (grip, bounce) = match (self.wins, other.wins) {
            (true, false) => (self.grip, self.bounce),
            (false, true) => (other.grip, other.bounce),
            _ => (
                (most(self.grip, 0.0) * most(other.grip, 0.0)).sqrt(),
                most(self.bounce, other.bounce),
            ),
        };
        let bounce = crate::maths::within(bounce, 0.0, 1.0);
        (grip, bounce, most(self.rolls, other.rolls))
    }
}

/// One shape of a body.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its shape.
    pub shape: Shape,
    /// Its middle, from the body's own place.
    pub at: V3,
    /// How it's turned on the body.
    pub turn: Turn,
    /// What it's like to touch.
    pub surface: Surface,
    /// Its weight a cubic unit.
    pub weight: f32,
    /// The layers it's on: two parts meet only if they share one.
    pub layers: u32,
}

impl Part {
    /// A plain part of `shape`, in the body's own place.
    pub fn new(shape: Shape) -> Self {
        Self {
            shape,
            at: V3::ZERO,
            turn: Turn::NONE,
            surface: Surface::default(),
            weight: 1.0,
            layers: 1,
        }
    }
}

/// Room in a body that keeps water out, and isn't solid: the hold of a ship.
/// Water pushes it up as if it were.
#[derive(Debug, Clone, PartialEq)]
pub struct Hollow {
    /// Its shape.
    pub shape: Shape,
    /// Its middle, from the body's own place.
    pub at: V3,
    /// How it's turned on the body.
    pub turn: Turn,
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
    pub moving: V3,
    /// How fast it's spinning, radians a second about each axis.
    pub spinning: V3,
    /// Its weight, if not from its parts.
    pub weight: Option<f32>,
    /// Its middle, if not from its parts.
    pub middle: Option<V3>,
    /// The most a moved one pushes: what's in its way can hold it up. None
    /// pushes as hard as it takes.
    pub strength: Option<f32>,
    /// Its share of the world's gravity.
    pub gravity: f32,
    /// How quickly it slows down by itself: 1 loses about two thirds of its
    /// speed a second.
    pub slows: f32,
    /// How quickly it stops spinning by itself.
    pub spin_slows: f32,
    /// A push it's always given.
    pub push: V3,
    /// A twist it's always given.
    pub twist: V3,
    /// Never moved along these axes of the world.
    pub locks: [bool; 3],
    /// Never turned about these.
    pub turn_locks: [bool; 3],
    /// Never skips past other moving things however fast it goes, as well
    /// as still ones.
    pub fast: bool,
    /// Falls asleep when it's still.
    pub sleeps: bool,
    /// Stands still for now, as a solid thing, keeping its speed for after.
    pub held: bool,
    /// Bodies of the same family never meet: 0 is none.
    pub family: u64,
    /// Its rooms that keep water out.
    pub hollows: Vec<Hollow>,
    /// The bodies it never meets.
    pub never: Vec<Key>,
    /// What it is, a bit each, for `never_tags`.
    pub tags: u128,
    /// It never meets what's any of these.
    pub never_tags: u128,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            kind: Kind::Falls,
            place: Place::default(),
            turn: Turn::NONE,
            moving: V3::ZERO,
            spinning: V3::ZERO,
            weight: None,
            middle: None,
            strength: None,
            gravity: 1.0,
            slows: 0.0,
            spin_slows: 0.0,
            push: V3::ZERO,
            twist: V3::ZERO,
            locks: [false; 3],
            turn_locks: [false; 3],
            fast: false,
            sleeps: true,
            held: false,
            family: 0,
            hollows: Vec::new(),
            never: Vec::new(),
            tags: 0,
            never_tags: 0,
        }
    }
}

/// A part of a body, where it lies now, and its box in the tree.
#[derive(Debug, Clone)]
pub(crate) struct KeptPart {
    pub(crate) made: Part,
    /// How big a ball holds it round its own middle.
    pub(crate) reach: f32,
    /// Its middle from the body's middle, as the world's ways lie.
    pub(crate) from: V3,
    /// How it's turned in the world.
    pub(crate) table: M3,
    /// The flat pieces of its skin, once they're asked for.
    pub(crate) skin: std::sync::OnceLock<std::sync::Arc<[Face]>>,
    pub(crate) leaf: u32,
    pub(crate) bounds: Bounds,
    /// The box round it where it lies now.
    pub(crate) now: Bounds,
    /// The box round all it may touch in this step.
    pub(crate) touches: Bounds,
}

impl KeptPart {
    /// `part` as it's kept, not laid anywhere yet.
    fn new(part: Part) -> Self {
        Self {
            reach: reach(part.shape.solid()),
            from: V3::ZERO,
            table: M3::default(),
            skin: std::sync::OnceLock::new(),
            leaf: 0,
            bounds: Bounds::NONE,
            now: Bounds::NONE,
            touches: Bounds::NONE,
            made: Part {
                turn: part.turn.tidied(),
                ..part
            },
        }
    }

    /// A hollow as it's kept.
    fn hollow(is: &Hollow) -> Self {
        Self::new(Part {
            at: is.at,
            turn: is.turn,
            ..Part::new(is.shape.clone())
        })
    }
}

/// A body as it's kept.
#[derive(Debug, Clone)]
pub(crate) struct Kept {
    pub(crate) key: Key,
    pub(crate) made: Body,
    pub(crate) parts: Vec<KeptPart>,
    /// Its rooms that keep water out, in no tree.
    pub(crate) hollows: Vec<KeptPart>,
    /// Where its middle is.
    pub(crate) at: Place,
    pub(crate) turn: Turn,
    /// Its middle from its own place, as its own ways lie.
    pub(crate) middle: V3,
    pub(crate) moving: V3,
    pub(crate) spinning: V3,
    pub(crate) weight: f32,
    /// How its own three even ways lie on it, how hard it is to turn about
    /// each, and one over that.
    pub(crate) ways: Turn,
    pub(crate) hard: V3,
    pub(crate) turn_eases: V3,
    /// How far its farthest point is from its middle.
    pub(crate) reach: f32,
    /// How thin its thinnest part is, from its middle out.
    pub(crate) thin: f32,
    /// Pushes and twists asked for since the last step.
    pub(crate) pushed: V3,
    pub(crate) twisted: V3,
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
    pub(crate) went: V3,
    pub(crate) turned: Turn,
    /// Where a moved one is to be after the next step.
    pub(crate) glides: Option<(Place, Turn)>,
    /// Where one with a strength was last asked to be.
    pub(crate) asked: Option<(Place, Turn)>,
    /// How fast it's to go and spin for that.
    pub(crate) wants: (V3, V3),
    /// How long it's hardly got anywhere, in seconds.
    pub(crate) held_up: f32,
    /// Its parts' boxes are to be looked round for new neighbours.
    pub(crate) stirred: bool,
}

/// Asked to go slower than this, a moved body's as good as still.
const HARDLY: f32 = 0.01;
/// The least a falling body weighs.
const LEAST_WEIGHT: f32 = 1.0e-6;

impl Kept {
    /// A body made to be `made` of `parts`.
    pub(crate) fn new(key: Key, made: Body, parts: Vec<Part>) -> Result<Self, Unfit> {
        if parts.is_empty() {
            return Err(Unfit::new("A body needs a shape."));
        }
        let mut kept_parts = Vec::with_capacity(parts.len());
        for part in parts {
            part.shape.check()?;
            if made.kind == Kind::Falls && matches!(part.shape, Shape::Ground(_)) {
                return Err(Unfit::new(
                    "Ground of triangles stands still: it can't fall.",
                ));
            }
            if !part.at.is_finite() {
                return Err(Unfit::new("A part's place is three ordinary numbers."));
            }
            kept_parts.push(KeptPart::new(part));
        }
        for hollow in &made.hollows {
            hollow.shape.check()?;
        }
        if !made.place.is_finite() || !made.moving.is_finite() || !made.spinning.is_finite() {
            return Err(Unfit::new("A body's place and speed are ordinary numbers."));
        }
        let turn = made.turn.tidied();
        let mut kept = Self {
            key,
            parts: kept_parts,
            hollows: Vec::new(),
            at: made.place,
            turn,
            middle: V3::ZERO,
            moving: made.moving,
            spinning: made.spinning,
            weight: 1.0,
            ways: Turn::NONE,
            hard: V3::ZERO,
            turn_eases: V3::ZERO,
            reach: 0.0,
            thin: 0.0,
            pushed: V3::ZERO,
            twisted: V3::ZERO,
            awake: made.kind == Kind::Falls,
            rested: 0.0,
            unmoved: true,
            lingers: (made.place, turn, 0.0),
            group: None,
            went: V3::ZERO,
            turned: Turn::NONE,
            glides: None,
            asked: None,
            wants: (V3::ZERO, V3::ZERO),
            held_up: 0.0,
            stirred: true,
            made,
        };
        kept.weigh();
        Ok(kept)
    }

    /// Whether pushes move it.
    pub(crate) fn is_loose(&self) -> bool {
        self.made.kind == Kind::Falls && !self.made.held
    }

    /// The most it pushes, for a moved one that may be held up.
    pub(crate) fn strength(&self) -> Option<f32> {
        let strength = self.made.strength?;
        (self.made.kind == Kind::Moved).then_some(most(strength, 0.0))
    }

    /// Has a moved one that may be held up go only along its way, after a step
    /// `seconds` long, and notes how long it's hardly got anywhere.
    pub(crate) fn keep_to_its_way(&mut self, seconds: f32) {
        let along = |goes: V3, wants: V3| {
            let (way, far) = wants.direction();
            // A hair back too, out of what it's pressed into.
            way * within(goes.dot(way), -far * seconds, far * seconds)
        };
        self.went = along(self.went, self.wants.0);
        self.turned = Turn::NONE.turned(along(self.turned.as_way(), self.wants.1));
        let gets = |wants: V3, goes: V3| wants.dot(goes) > 0.1 * wants.length_squared();
        let (moving, spinning) = self.wants;
        let (goes, spins) = (moving.length() > HARDLY, spinning.length() > HARDLY);
        let gets_there =
            goes && gets(moving, self.moving) || spins && gets(spinning, self.spinning);
        if gets_there || !(goes || spins) {
            self.held_up = 0.0;
        } else {
            self.held_up += seconds;
        }
    }

    /// Whether it's to be thought about this step.
    pub(crate) fn is_active(&self) -> bool {
        match self.made.kind {
            Kind::Falls => self.awake && !self.made.held,
            Kind::Moved => self.glides.is_some(),
            Kind::Still => false,
        }
    }

    /// Where its own place is.
    pub(crate) fn place(&self) -> Place {
        self.at.moved(-self.turn.turn(self.middle))
    }

    /// How fast it goes and spins, but for what's locked.
    pub(crate) fn goes(&self) -> (V3, V3) {
        if self.made.kind != Kind::Falls {
            return (self.moving, self.spinning);
        }
        let but =
            |v: V3, locks: [bool; 3]| v.each_by(V3::of(locks.map(|l| f32::from(u8::from(!l)))));
        (
            but(self.moving, self.made.locks),
            but(self.spinning, self.made.turn_locks),
        )
    }

    /// How fast the point `from_middle` of it is going.
    pub(crate) fn speed_at(&self, from_middle: V3) -> V3 {
        self.moving + self.spinning.cross(from_middle)
    }

    /// Its weight, middle and reach worked out from its parts and what it's
    /// made to be, its own place staying where it is.
    pub(crate) fn weigh(&mut self) {
        let place = self.place();
        let (mut bulk, mut even) = (Bulk::default(), Bulk::default());
        for part in &self.parts {
            let table = part.made.turn.table();
            let own = part.made.shape.solid().bulk().stood(part.made.at, &table);
            even = even.with(&own);
            let by = most(part.made.weight, 0.0);
            if by > 0.0 {
                bulk = bulk.with(&own.times(by));
            }
        }
        // Weightless as made: as its shapes would weigh, spread evenly.
        if bulk.size <= 0.0 {
            bulk = even;
        }
        let weight = most(self.made.weight.unwrap_or(bulk.size), LEAST_WEIGHT);
        if bulk.size > 0.0 {
            bulk = bulk.times(weight / bulk.size);
        }
        if let Some(middle) = self.made.middle {
            bulk.hard = bulk.hard_about(middle - bulk.middle);
            bulk.middle = middle;
        }
        let (ways, hard) = bulk.main_ways();
        // Never so easy to turn that rounding could spin it.
        let least_hard = weight * SLOP * SLOP * 0.04;
        self.hard = hard.most(v3(least_hard, least_hard, least_hard));
        self.ways = ways;
        self.turn_eases = v3(1.0 / self.hard.x, 1.0 / self.hard.y, 1.0 / self.hard.z);
        self.weight = weight;
        self.middle = bulk.middle;
        self.at = place.moved(self.turn.turn(self.middle));
        self.reach = 0.0;
        self.thin = f32::INFINITY;
        for part in &self.parts {
            let far = (part.made.at - self.middle).length() + part.reach;
            self.reach = most(self.reach, far);
            self.thin = least(self.thin, part.made.shape.solid().thin());
        }
        self.hollows = self.made.hollows.iter().map(KeptPart::hollow).collect();
        self.lie();
    }

    /// Where its parts lie, from how it's turned.
    pub(crate) fn lie(&mut self) {
        let turn = self.turn;
        for part in self.parts.iter_mut().chain(&mut self.hollows) {
            part.from = turn.turn(part.made.at - self.middle);
            part.table = turn.then(part.made.turn).table();
            let solid = part.made.shape.solid();
            part.now = solid.bounds(self.at.near() + part.from, &part.table);
        }
    }

    /// Has its part `n` be another shape where it is.
    pub(crate) fn reshape(&mut self, n: usize, shape: Shape) {
        let at = self.at.near();
        if let Some(part) = self.parts.get_mut(n) {
            part.made.shape = shape;
            part.skin = std::sync::OnceLock::new();
            let solid = part.made.shape.solid();
            (part.reach, part.now) = (reach(solid), solid.bounds(at + part.from, &part.table));
        }
    }

    /// How easily it's moved and turned, from its weight and what's locked.
    pub(crate) fn heft(&self) -> Heft {
        if !self.is_loose() && self.strength().is_none() {
            return Heft::default();
        }
        // What's moved goes where it's asked, whatever's locked.
        let is_loose = self.is_loose();
        let easy = |locked: bool| {
            if locked && is_loose {
                0.0
            } else {
                1.0 / self.weight
            }
        };
        let ways = self.turn.then(self.ways);
        let table = ways.table();
        let locks = self.made.turn_locks.map(|locked| locked && is_loose);
        let turn_ease = if locks == [false; 3] {
            S3::turned(&table, self.turn_eases)
        } else {
            S3::turned(&table, self.hard).undone_but(locks)
        };
        let tumbles = locks == [false; 3] && !is_even(self.hard);
        Heft {
            ease: V3::of(self.made.locks.map(easy)),
            turn_ease,
            tumbles: tumbles.then_some((ways, self.hard, self.turn_eases)),
        }
    }

    /// How far its middle may go in `seconds` as it's going now.
    pub(crate) fn may_go(&self, gravity: V3, seconds: f32) -> V3 {
        if !self.is_active() {
            return V3::ZERO;
        }
        let mut faster = V3::ZERO;
        if self.made.kind == Kind::Falls {
            let pulls = self.made.locks.map(|locked| if locked { 0.0 } else { 1.0 });
            faster = gravity.each_by(V3::of(pulls)) * (self.made.gravity * seconds);
        }
        (self.moving + faster) * seconds
    }

    /// The box round part `n` where it is now.
    pub(crate) fn bounds_of(&self, n: usize) -> Bounds {
        self.parts[n].now
    }
}
