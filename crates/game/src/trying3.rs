//! A model tried on its own, in a small level with a floor and nothing else: let
//! fall and pulled by its limbs, or going round while what sways on it does.

use crate::body::Moves;
use crate::in3d::{In3d, Is3, Model3, Place3, Shape3, Shells, Turn3, V3, along, length};
use crate::joints::{Is, Joint};
use crate::joints3::Solid;
use crate::kinds::Kind;
use crate::limp::Which;
use crate::solid3::{Body3, Collider3};
use crate::world::{EntityId, Transform, World};
use models::{Pose, Rows};
use std::sync::Arc;

/// How long a tick of it is, in seconds.
const TICK: f32 = 1.0 / 60.0;
/// The most ticks made up for at once.
const MOST_BEHIND: f32 = 6.0;
/// How wide its floor is, in metres.
const FLOOR: f32 = 400.0;
/// How quickly a pulled limb comes to where it's pulled, a second.
const PULLS: f32 = 14.0;
/// How fast it tips over as it's let fall, in metres a second for each metre up.
const TIPS: f32 = 0.8;
/// The fastest it's pulled, in metres a second.
const FASTEST: f32 = 12.0;
/// How far a line looks for a limb, in metres.
const FAR: f32 = 1.0e4;

/// A limb that's held.
#[derive(Debug, Clone, Copy)]
struct Held {
    /// What holds it, joined to it, and where that's wanted.
    by: EntityId,
    to: V3,
}

/// A model in a level of its own.
pub struct Trying3 {
    world: World,
    id: EntityId,
    /// Time not yet gone through.
    left: f32,
    held: Option<Held>,
    /// How far round it's gone, in radians.
    round: f32,
    /// Where it was a tick ago.
    was: Place3,
}

impl Trying3 {
    /// The model `file` of `shells`, standing over a floor as high as `floor`.
    pub fn new(shells: &Arc<Shells>, file: &str, floor: f32) -> Self {
        let mut world = World::default();
        world.set_shells(shells);
        world.tick = TICK;
        let mut add = |name: &str, is: In3d| {
            let id = world.spawn(name, Transform::default());
            if let Some(entity) = world.get_mut(id) {
                entity.in3d = Some(Box::new(is));
            }
            id
        };
        let shape = Shape3 {
            is: Is3::Box,
            size: [FLOOR, 1.0, FLOOR],
            ..Shape3::default()
        };
        add(
            "Floor",
            In3d {
                shape: Some(shape),
                collider: Some(Collider3::default()),
                ..In3d::at([0.0, floor - 1.0, 0.0])
            },
        );
        let model = Model3 {
            file: file.to_string(),
            ..Model3::default()
        };
        let id = add(
            "Model",
            In3d {
                model: Some(model),
                ..In3d::at([0.0; 3])
            },
        );
        Self {
            world,
            id,
            left: 0.0,
            held: None,
            round: 0.0,
            was: STILL,
        }
    }

    /// Has it be as `shells` say now.
    pub fn follow(&mut self, shells: &Arc<Shells>) {
        self.world.set_shells(shells);
    }

    /// Has all of it go limp, tipping over ahead: why not, if it can't.
    pub fn fall(&mut self) -> Result<(), String> {
        self.world.go_limp3(self.id, Which::All, 0.0, None)?;
        for limb in self.world.having(Kind::Body3) {
            let up = self.world.place3(limb).map_or(0.0, |place| place.at[1]);
            let tips = [0.0, 0.0, up * TIPS];
            self.world.set_speed3(limb, Some(tips), None);
        }
        Ok(())
    }

    /// Has it play the animation `name`, or stand as it's made for none.
    pub fn play(&mut self, name: Option<&str>) {
        // One that's gone since is as good as none.
        let _ = self.world.play3(self.id, name, None, false);
    }

    /// Whether it lies still, with nothing holding it.
    pub fn rests(&self) -> bool {
        let limbs = self.world.having(Kind::Body3).into_iter();
        let is_asleep = |id: EntityId| {
            let body = self.world.in3d(id).and_then(|is| is.body.as_ref());
            body.and_then(|body| body.going).is_some_and(|g| g.asleep)
        };
        self.held.is_none() && limbs.into_iter().all(is_asleep)
    }

    /// Takes hold of the limb first met from `from` the way `way`: whether there's
    /// one. It's wanted where it's held until [`Self::pull`] says.
    pub fn hold(&mut self, from: V3, way: V3) -> bool {
        let to = along(from, way, FAR / length(way).max(1.0e-6));
        let met = self.world.line_all3(from, to, &[][..]).into_iter().next();
        let on = met.and_then(|hit| {
            let is_limb = self.world.in3d(hit.id)?.limb.is_some();
            let place = self.world.place3(hit.id).filter(|_| is_limb)?;
            Some((hit.id, hit.point, place.into_own(hit.point)))
        });
        self.let_go();
        self.held = on.map(|(limb, at, there)| {
            let by = self.world.spawn("Hand", Transform::default());
            if let Some(entity) = self.world.get_mut(by) {
                entity.in3d = Some(Box::new(In3d {
                    shape: Some(Shape3 {
                        is: Is3::Ball,
                        size: [0.02; 3],
                        ..Shape3::default()
                    }),
                    collider: Some(Collider3 {
                        layers: 0,
                        ..Collider3::default()
                    }),
                    body: Some(Body3 {
                        moves: Moves::ByHand,
                        ..Body3::default()
                    }),
                    ..In3d::at(at)
                }));
                entity.joint = Some(Box::new(Joint {
                    to: Some(limb),
                    solid: Some(Box::new(Solid {
                        there: Some(there),
                        ..Solid::default()
                    })),
                    ..Joint::new(Is::Ball)
                }));
            }
            Held { by, to: at }
        });
        self.held.is_some()
    }

    /// Where what's held is held.
    pub fn held(&self) -> Option<V3> {
        Some(self.world.place3(self.held?.by)?.at)
    }

    /// Has what's held come to `to`.
    pub fn pull(&mut self, to: V3) {
        if let Some(held) = &mut self.held {
            held.to = to;
        }
    }

    /// Lets it go.
    pub fn let_go(&mut self) {
        if let Some(held) = self.held.take() {
            self.world.despawn(held.by);
        }
    }

    /// Goes on by `seconds`: on the spot, or round a ring this `wide` from its
    /// middle and this fast, in metres and metres a second.
    pub fn go_on(&mut self, seconds: f32, round: Option<[f32; 2]>) {
        self.left = (self.left + seconds).min(MOST_BEHIND * TICK);
        while self.left >= TICK {
            self.left -= TICK;
            self.tick(round);
        }
    }

    fn tick(&mut self, round: Option<[f32; 2]>) {
        self.was = self.place();
        if !self.world.is_limp3(self.id) {
            let place = round.map(|[wide, fast]| {
                self.round += fast * TICK / wide.max(1.0e-3);
                let (sin, cos) = self.round.sin_cos();
                // Its front is ahead of it as it goes.
                Place3 {
                    at: [sin * wide, 0.0, -cos * wide],
                    turn: Turn3::facing([cos, 0.0, sin]),
                    size: 1.0,
                }
            });
            self.world.put3(self.id, &place.unwrap_or(STILL));
        }
        if let Some((held, now)) = self.held.zip(self.held()) {
            let left = along(held.to, now, -1.0);
            let most = FASTEST / length(left).max(1.0e-6);
            let at = along(now, left, PULLS.min(most) * TICK);
            self.world.put3(held.by, &Place3 { at, ..STILL });
        }
        self.world.step_moves3(TICK);
        self.world.hold_limbs3(TICK);
        self.world.step_bodies3(TICK);
        self.world.follow_limbs3(TICK);
        self.world.reach3(TICK);
    }

    /// How its bones stand, and where it is.
    pub fn stands(&self) -> (Option<Pose>, Rows) {
        let share = self.left / TICK;
        let (was, now) = (self.was, self.place());
        let [right, up, ahead] = was.turn.towards(&now.turn, share).0;
        let at = along(was.at, along(now.at, was.at, -1.0), share);
        let rows = [0, 1, 2].map(|n| [right[n], up[n], ahead[n], at[n]]);
        (self.world.pose3(self.id, TICK - self.left), rows)
    }

    fn place(&self) -> Place3 {
        self.world.place3(self.id).unwrap_or(STILL)
    }
}

/// Where it stands at first.
const STILL: Place3 = Place3 {
    at: [0.0; 3],
    turn: Turn3::NONE,
    size: 1.0,
};

#[cfg(test)]
#[path = "trying3_tests.rs"]
mod tests;
