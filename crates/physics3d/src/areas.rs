//! Places that do something to what's in them: gravity of their own, a pull to
//! a point, wind, thick air, and water. Each answers
//! [`Force`](crate::forces::Force) and knows nothing of the others.

use crate::body::Key;
use crate::flow::{Flow, Level};
use crate::forces::{Felt, Force, Sees, Who};
use crate::maths::{Bounds, M3, Place, S3, Turn, V3, least, most, v3, within};
use crate::ripples::Ripples;
use crate::tanks::Tank;
use std::sync::Arc;

/// What a cubic unit of air weighs: ten times what it does, so a wind that
/// looks strong is.
pub const AIR: f32 = 0.012;

/// Where something's felt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Room {
    /// All over.
    Everywhere,
    /// In a box.
    Box {
        /// Its middle.
        at: Place,
        /// How it's turned.
        turn: Turn,
        /// From its middle to its sides.
        half: V3,
    },
    /// In a ball.
    Ball {
        /// Its middle.
        at: Place,
        /// From there to its edge.
        round: f32,
    },
}

impl Room {
    /// The box round it: none for everywhere.
    pub fn bounds(&self) -> Option<Bounds> {
        match self {
            Self::Everywhere => None,
            Self::Box { at, turn, half } => {
                let M3 { ways: [a, b, c] } = turn.table();
                let far = (a * half.x).sizes() + (b * half.y).sizes() + (c * half.z).sizes();
                let at = at.near();
                Some(Bounds::new(at - far, at + far))
            }
            Self::Ball { at, round } => {
                let far = v3(*round, *round, *round);
                Some(Bounds::new(at.near() - far, at.near() + far))
            }
        }
    }

    /// How far in the place `at` is from its nearest side: under 0 outside.
    /// `up` and down count only if they're asked for.
    fn deep(&self, at: Place, up: bool) -> f32 {
        match self {
            Self::Everywhere => f32::INFINITY,
            Self::Box {
                at: middle,
                turn,
                half,
            } => {
                let own = turn.back(at.seen_from(*middle)).sizes();
                let sides = least(half.x - own.x, half.z - own.z);
                if up {
                    least(sides, half.y - own.y)
                } else {
                    sides
                }
            }
            Self::Ball { at: middle, round } => round - at.seen_from(*middle).length(),
        }
    }

    /// How much of something `reach` big round `at` is in it, near enough: 0 to
    /// 1, going smoothly from one to the other.
    pub fn share(&self, at: Place, reach: f32) -> f32 {
        within(
            0.5 + 0.5 * self.deep(at, true) / most(reach, 1.0e-6),
            0.0,
            1.0,
        )
    }
}

/// A gravity of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Gravity {
    /// Where.
    pub room: Room,
    /// How it pulls: a speed gained a second.
    pub pull: V3,
    /// In place of the world's, not on top of it.
    pub instead: bool,
}

impl Force for Gravity {
    fn reaches(&self) -> Option<Bounds> {
        self.room.bounds()
    }

    fn felt(&self, who: &Who<'_>) -> Felt {
        let share = self.room.share(who.at, who.reach) * who.weight;
        let pull = if self.instead {
            self.pull * who.gravity - who.pull
        } else {
            self.pull * who.gravity
        };
        Felt::pushed(pull * share, V3::ZERO)
    }

    fn pulls(&self, at: Place, pull: V3) -> V3 {
        if self.room.deep(at, true) < 0.0 {
            V3::ZERO
        } else if self.instead {
            self.pull - pull
        } else {
            self.pull
        }
    }

    fn copy(&self) -> Box<dyn Force> {
        Box::new(self.clone())
    }
}

/// A pull to a point, or a push from it under 0: the heavy as fast as the
/// light.
#[derive(Debug, Clone, PartialEq)]
pub struct Pull {
    /// Where it's felt.
    pub room: Room,
    /// The point.
    pub to: Place,
    /// How hard: a speed gained a second.
    pub strength: f32,
    /// How hard it takes things round it: the way of the line it takes them
    /// round, as long as it's hard.
    pub round: V3,
    /// How far off it's faded to nothing: 0 never fades.
    pub fades: f32,
}

impl Force for Pull {
    fn reaches(&self) -> Option<Bounds> {
        self.room.bounds()
    }

    fn felt(&self, who: &Who<'_>) -> Felt {
        let (to, far) = self.to.seen_from(who.at).direction();
        let fades = if self.fades > 0.0 {
            most(1.0 - far / self.fades, 0.0)
        } else {
            1.0
        };
        // Gently right at the middle, or it would be flung through.
        let near = least(far * 2.0, 1.0);
        let by = fades * near * who.weight * self.room.share(who.at, who.reach);
        let push = (to * self.strength - self.round.cross(to)) * by;
        // It turns with the way to the point, as the body goes round it.
        let turns = by * self.strength / most(far, 0.5);
        let along = if far < 0.5 { V3::ZERO } else { to };
        Felt {
            push,
            firm: S3([turns, turns, turns, 0.0, 0.0, 0.0]).with(&S3::squared(along, -turns)),
            ..Felt::default()
        }
    }

    fn pulls(&self, at: Place, _: V3) -> V3 {
        if self.room.deep(at, true) < 0.0 {
            return V3::ZERO;
        }
        let (to, far) = self.to.seen_from(at).direction();
        let fades = if self.fades > 0.0 {
            most(1.0 - far / self.fades, 0.0)
        } else {
            1.0
        };
        to * (self.strength * fades)
    }

    fn copy(&self) -> Box<dyn Force> {
        Box::new(self.clone())
    }
}

/// Wind: pushes by the side it catches.
#[derive(Debug, Clone, PartialEq)]
pub struct Wind {
    /// Where.
    pub room: Room,
    /// How fast it goes.
    pub goes: V3,
    /// How strong it is: 1 is ordinary air.
    pub strength: f32,
}

impl Force for Wind {
    fn reaches(&self) -> Option<Bounds> {
        self.room.bounds()
    }

    fn felt(&self, who: &Who<'_>) -> Felt {
        let share = self.room.share(who.at, who.reach);
        let flow = Flow {
            goes: self.goes,
            heavy: AIR * most(self.strength, 0.0) * share,
            thick: 1.0,
        };
        flow.round(who)
    }

    fn copy(&self) -> Box<dyn Force> {
        Box::new(self.clone())
    }
}

/// Thick air: things stop going and spinning in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Thick {
    /// Where.
    pub room: Room,
    /// How quickly it stops them going, a second.
    pub slows: f32,
    /// How quickly it stops them spinning.
    pub spin_slows: f32,
}

impl Force for Thick {
    fn reaches(&self) -> Option<Bounds> {
        self.room.bounds()
    }

    fn felt(&self, who: &Who<'_>) -> Felt {
        let share = self.room.share(who.at, who.reach);
        let slows = most(self.slows, 0.0) * share * who.weight;
        let spin = most(self.spin_slows, 0.0) * share;
        let spin_slows = S3(who.hard.0.map(|v| v * spin));
        Felt {
            push: who.moving * -slows,
            slows: S3([slows, slows, slows, 0.0, 0.0, 0.0]),
            twist: -spin_slows.of(who.spinning),
            spin_slows,
            ..Felt::default()
        }
    }

    fn copy(&self) -> Box<dyn Force> {
        Box::new(self.clone())
    }
}

/// A surface of water: asked how high it is, so one with waves is only another
/// answer.
pub trait Surface: std::fmt::Debug + Send + Sync {
    /// How high it is over or under the place `at`, `now` seconds since the
    /// start, as something `across` big from its middle feels it, and the way
    /// out of it there.
    fn high(&self, at: Place, now: f64, across: f32) -> (f64, V3);

    /// How fast the water at the place `at` goes with it, besides its current.
    fn goes(&self, at: Place, now: f64, across: f32) -> V3 {
        let _ = (at, now, across);
        V3::ZERO
    }

    /// Whether it never leaves in peace what's `deep` under it.
    fn stirs(&self, deep: f32) -> bool {
        let _ = deep;
        false
    }

    /// How far it may be over how high it is when it's calm.
    fn over(&self) -> f32 {
        0.0
    }
}

/// A flat one, this high.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flat(pub f64);

impl Surface for Flat {
    fn high(&self, _: Place, _: f64, _: f32) -> (f64, V3) {
        (self.0, V3::UP)
    }
}

/// Water: holds up what's under its surface by how much room it takes, slows
/// it by the side it shows, and is moved out of the way.
#[derive(Debug, Clone)]
pub struct Water {
    /// Where: its sides and how far down it goes, its top as high as its
    /// surface is when it's calm. How high it is now, that says.
    pub room: Room,
    /// Its surface.
    pub surface: Arc<dyn Surface>,
    /// What a cubic unit of it weighs: 1 is water.
    pub heavy: f32,
    /// How fast it flows.
    pub current: V3,
    /// How thick it is: 1 is water, more is mud.
    pub thick: f32,
    /// What's stirred up on it.
    pub ripples: Ripples,
    /// It's only so much, in a room of its own.
    pub of: Option<Stands>,
}

/// A tank's water, and what the tank stands on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stands {
    /// The tank.
    pub tank: Tank,
    /// The body it's part of, that carries its water.
    pub on: Option<Key>,
}

impl Water {
    /// Plain, still water in `room`, its surface `high`.
    pub fn new(room: Room, high: f64) -> Self {
        let ripples = match &room {
            Room::Box { at, turn, half } => Ripples::new(*at, &turn.table(), *half),
            Room::Ball { at, round } => Ripples::new(*at, &M3::NONE, v3(*round, *round, *round)),
            Room::Everywhere => {
                let far = v3(1.0e5, 1.0e5, 1.0e5);
                Ripples::new(Place::default(), &M3::NONE, far)
            }
        };
        Self {
            ripples,
            room,
            surface: Arc::new(Flat(high)),
            heavy: 1.0,
            current: V3::ZERO,
            thick: 1.0,
            of: None,
        }
    }

    /// The water in `tank`, which the body `on` carries: other water stays out
    /// of there.
    pub fn in_tank(tank: Tank, on: Option<Key>) -> Self {
        let room = Room::Box {
            at: tank.middle,
            turn: tank.turn,
            half: tank.half,
        };
        Self {
            of: Some(Stands { tank, on }),
            ..Self::new(room, tank.level())
        }
    }
}

impl Water {
    /// How high it is over the place `at` with everything on it, as something
    /// `across` big feels it, the way out of it there, and how fast it goes
    /// besides its current.
    fn high(&self, at: Place, now: f64, across: f32) -> (f64, V3, V3) {
        let (high, up) = self.surface.high(at, now, across);
        let goes = self.surface.goes(at, now, across);
        if self.ripples.is_calm() {
            return (high, up, goes);
        }
        let (more, slope, rises) = self.ripples.at(at, across);
        let up = (up * (1.0 / most(up.y, 0.1)) - slope).unit_or(V3::UP);
        (high + f64::from(more), up, goes + V3::UP * rises)
    }
}

impl Water {
    /// What the water in `tank` does to `who` that carries it.
    fn carried(&self, tank: &Tank, who: &Who<'_>) -> Felt {
        let held = tank.held();
        let weighs = held.room * most(self.heavy, 0.0);
        let push = who.pull * weighs;
        let from = tank.middle.seen_from(who.at) + held.middle;
        Felt {
            heavier: weighs,
            ..Felt::pushed(push, from.cross(push))
        }
    }
}

impl Force for Water {
    fn reaches(&self) -> Option<Bounds> {
        let over = V3::UP * self.surface.over();
        self.room
            .bounds()
            .map(|b| Bounds::new(b.low, b.high + over))
    }

    fn felt(&self, who: &Who<'_>) -> Felt {
        if let Some(of) = &self.of {
            if of.on == Some(who.key) {
                return self.carried(&of.tank, who);
            }
            if of.tank.full <= 0.0 {
                return Felt::default();
            }
        }
        let (high, up, goes) = self.high(who.at, who.now, who.reach);
        // How far out of the slanting surface its middle is.
        let level = Level {
            up,
            high: (high - who.at.y) as f32 * up.y,
        };
        let share = if self.of.is_some() {
            self.keeps_out(who)
        } else {
            let sides = self.room.deep(who.at, false);
            within(0.5 + 0.5 * sides / most(who.reach, 1.0e-6), 0.0, 1.0)
        };
        if level.high < -who.reach || share <= 0.0 {
            return Felt::default();
        }
        let heavy = most(self.heavy, 0.0) * share;
        let flow = Flow {
            goes: self.current + goes,
            heavy,
            thick: most(self.thick, 0.0),
        };
        let (pushed, under) = flow.under(who, &level);
        if under.room <= 0.0 {
            return Felt::default();
        }
        // A slope of water pushes down along itself too.
        let pull = if up == V3::UP {
            who.pull
        } else {
            up * -who.pull.length()
        };
        let mut felt = pushed.with(&under.held_up(
            &level,
            heavy,
            pull,
            [who.moving - flow.goes, who.spinning],
        ));
        felt.restless = self.surface.stirs(level.high - who.reach);
        felt
    }

    fn deep(&self, at: Place, now: f64) -> Option<f32> {
        if self.of.is_some_and(|of| of.tank.full <= 0.0) {
            return None;
        }
        let (high, up, _) = self.high(at, now, 0.0);
        let deep = (high - at.y) as f32 * up.y;
        // On the top of a wave it's over its room.
        let over = most(
            self.surface.over(),
            if self.ripples.is_calm() { 0.0 } else { 1.0 },
        );
        let in_room = at.moved(V3::UP * -over);
        let is_in = self.room.deep(at, true) > 0.0 || self.room.deep(in_room, true) > 0.0;
        (deep > 0.0 && is_in).then_some(deep)
    }

    fn surface(&self, at: Place, now: f64, sees: Sees) -> Option<(f64, V3)> {
        if let Sees::Across(across) = sees {
            return Some(self.surface.high(at, now, across));
        }
        let (high, up, _) = self.high(at, now, 0.0);
        Some((high, up))
    }

    fn ripples(&self) -> Option<&Ripples> {
        Some(&self.ripples)
    }

    fn ripples_mut(&mut self) -> Option<&mut Ripples> {
        Some(&mut self.ripples)
    }

    fn current(&self) -> V3 {
        self.current
    }

    fn is_kept_out(&self) -> bool {
        self.of.is_none()
    }

    fn keeps_out(&self, who: &Who<'_>) -> f32 {
        let Some(of) = self.of.filter(|of| of.on != Some(who.key)) else {
            return 0.0;
        };
        // Whatever has its middle in there is in it.
        let deep = Room::Box {
            at: of.tank.middle,
            turn: of.tank.turn,
            half: of.tank.half,
        }
        .deep(who.at, true);
        within(1.0 + deep / most(0.25 * who.reach, 1.0e-6), 0.0, 1.0)
    }

    fn is_dry_from(&self, at: Place) -> bool {
        // Whoever stands on its floor is in it.
        self.of.is_some_and(|of| of.tank.has(at, 0.05))
    }

    fn stands_on(&self) -> Option<Key> {
        self.of?.on
    }

    fn copy(&self) -> Box<dyn Force> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
#[path = "areas_tests.rs"]
mod tests;
