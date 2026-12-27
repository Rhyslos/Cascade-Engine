//! What pushes things without touching them. Each is a part of its own that
//! answers [`Force`]: asked once a tick what it does to a body, whatever that
//! is. A new one needs nothing else changed.

use crate::body::{Key, Part};
use crate::maths::{Bounds, M3, Place, S3, V3};
use crate::ripples::Ripples;

/// A body as something that pushes it sees it.
#[derive(Debug, Clone, Copy)]
pub struct Who<'a> {
    /// What it's called.
    pub key: Key,
    /// Its weight.
    pub weight: f32,
    /// Where its middle is.
    pub at: Place,
    /// How fast that goes.
    pub moving: V3,
    /// How fast it spins.
    pub spinning: V3,
    /// How hard it is to turn about each axis.
    pub hard: S3,
    /// How far its farthest point is from its middle.
    pub reach: f32,
    /// Its share of gravity.
    pub gravity: f32,
    /// What pulls it down as things are, its own share counted: a speed gained
    /// a second.
    pub pull: V3,
    /// How long the space has gone on, in seconds.
    pub now: f64,
    pub(crate) parts: &'a [crate::body::KeptPart],
    pub(crate) hollows: &'a [crate::body::KeptPart],
}

impl Who<'_> {
    /// Each part of it, where its middle is from the body's as the world's ways
    /// lie, and how it's turned.
    pub fn parts(&self) -> impl Iterator<Item = (&Part, V3, &M3)> {
        self.parts.iter().map(|p| (&p.made, p.from, &p.table))
    }

    /// Its rooms that keep water out, each as a part of it is told.
    pub fn hollows(&self) -> impl Iterator<Item = (&Part, V3, &M3)> {
        self.hollows.iter().map(|p| (&p.made, p.from, &p.table))
    }

    /// How fast the place `from` its middle goes.
    pub fn speed_at(&self, from: V3) -> V3 {
        self.moving + self.spinning.cross(from)
    }

    /// Its skin in triangles, their corners from its middle as the world's ways
    /// lie, each going round the way it faces as x goes to y round z.
    pub fn skin(&self, hear: &mut dyn FnMut([V3; 3])) {
        for part in self.parts {
            part.made.shape.solid().skin(&mut |three| {
                hear(three.map(|p| part.from + part.table.turn(p)));
            });
        }
    }

    /// The box round it.
    pub fn bounds(&self) -> Bounds {
        self.parts
            .iter()
            .fold(Bounds::NONE, |all, p| all.with(&p.bounds))
    }
}

/// What a force does to a body for a tick.
///
/// A push that changes as the body moves tells how, or what bobs would bob
/// higher each time: `slows` and `spin_slows` are how much less it pushes for
/// each unit a second faster, `firm` and `firm_turns` for each unit farther.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Felt {
    /// The push, as it goes and stands now.
    pub push: V3,
    /// The twist about its middle.
    pub twist: V3,
    /// How much less push for each unit a second faster along each axis.
    pub slows: S3,
    /// How much less twist for each radian a second faster.
    pub spin_slows: S3,
    /// How much less push for each unit farther from where it is.
    pub firm: S3,
    /// How much less twist for each radian turned on.
    pub firm_turns: S3,
    /// How much heavier it makes it to move, and harder to turn by the same
    /// share: water has to be moved too.
    pub heavier: f32,
    /// The world's own gravity doesn't pull it.
    pub no_gravity: bool,
    /// It isn't to fall asleep in it.
    pub restless: bool,
}

impl Felt {
    /// Only pushed.
    pub fn pushed(push: V3, twist: V3) -> Self {
        Self {
            push,
            twist,
            ..Self::default()
        }
    }

    /// Both at once.
    pub fn with(&self, other: &Self) -> Self {
        Self {
            push: self.push + other.push,
            twist: self.twist + other.twist,
            slows: self.slows.with(&other.slows),
            spin_slows: self.spin_slows.with(&other.spin_slows),
            firm: self.firm.with(&other.firm),
            firm_turns: self.firm_turns.with(&other.firm_turns),
            heavier: self.heavier + other.heavier,
            no_gravity: self.no_gravity || other.no_gravity,
            restless: self.restless || other.restless,
        }
    }

    /// So much of it, 0 to 1.
    pub fn times(&self, by: f32) -> Self {
        let each = |s: &S3| S3(s.0.map(|v| v * by));
        Self {
            push: self.push * by,
            twist: self.twist * by,
            slows: each(&self.slows),
            spin_slows: each(&self.spin_slows),
            firm: each(&self.firm),
            firm_turns: each(&self.firm_turns),
            heavier: self.heavier * by,
            no_gravity: self.no_gravity && by > 0.5,
            restless: self.restless && by > 0.0,
        }
    }

    /// Whether it does nothing at all.
    pub fn is_nothing(&self) -> bool {
        *self == Self::default()
    }
}

/// How a surface is looked at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sees {
    /// As it is right there, ripples and all.
    Whole,
    /// As something so big from its middle feels it, but for ripples.
    Across(f32),
}

/// Something that pushes things.
pub trait Force: std::fmt::Debug + Send + Sync {
    /// The box it's felt in, or everywhere.
    fn reaches(&self) -> Option<Bounds>;

    /// What it does to a body now.
    fn felt(&self, who: &Who<'_>) -> Felt;

    /// How far under its surface the place `at` is, `now` seconds since the
    /// start: none for what isn't something to be under, or outside it.
    fn deep(&self, at: Place, now: f64) -> Option<f32> {
        let _ = (at, now);
        None
    }

    /// What it adds to `pull`, how things fall there, at the place `at`: a speed
    /// gained a second. Only what pulls as gravity does adds any.
    fn pulls(&self, at: Place, pull: V3) -> V3 {
        let _ = (at, pull);
        V3::ZERO
    }

    /// How high its surface is over or under the place `at`, and the way out of
    /// it there, as `sees` says: none for what has no surface.
    fn surface(&self, at: Place, now: f64, sees: Sees) -> Option<(f64, V3)> {
        let _ = (at, now, sees);
        None
    }

    /// The ripples on it, for one that has a surface to ripple.
    fn ripples(&self) -> Option<&Ripples> {
        None
    }

    /// The same, to stir.
    fn ripples_mut(&mut self) -> Option<&mut Ripples> {
        None
    }

    /// How fast that flows along.
    fn current(&self) -> V3 {
        V3::ZERO
    }

    /// Whether it's water that a room of its own keeps out: a sea round a ship.
    fn is_kept_out(&self) -> bool {
        false
    }

    /// How much of a body such water's kept from, 0 to 1, as it's in this.
    fn keeps_out(&self, who: &Who<'_>) -> f32 {
        let _ = who;
        0.0
    }

    /// Whether the place `at` is in this, where such water doesn't come.
    fn is_dry_from(&self, at: Place) -> bool {
        let _ = at;
        false
    }

    /// The body it stands on: what this holds up, that carries.
    fn stands_on(&self) -> Option<Key> {
        None
    }

    /// One the same.
    fn copy(&self) -> Box<dyn Force>;
}

impl Clone for Box<dyn Force> {
    fn clone(&self) -> Self {
        self.copy()
    }
}
