//! What game code asks of the bodies and characters of a 3D level: how fast
//! they go, knocking and pushing them, rest, what they touch and stand on.

use crate::bodies3::Bodies3;
use crate::body::Moves;
use crate::character::HARDEST_PUSH;
use crate::in3d::V3;
use crate::solid3::Going3;
use crate::world::{EntityId, World};
use physics3d::body::Key;
use physics3d::maths::{Place, V3 as Way};

/// How far up what's under something faces at least.
const UNDER: f32 = 0.6;

/// How a body or a character is made faster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hits {
    /// Once, as a hit does.
    Once,
    /// For this tick, as an engine does.
    ThisTick,
}

impl World {
    /// Runs `with` on the 3D physics, told of all that's changed.
    fn on_bodies3<T>(&mut self, with: impl FnOnce(&mut Bodies3) -> T) -> T {
        let mut bodies = self.lend_bodies3();
        let gave = with(&mut bodies);
        self.take_bodies3(bodies);
        gave
    }

    /// Runs `with` on the 3D physics and what `id`'s body is called there.
    pub(crate) fn on_body3<T>(
        &mut self,
        id: EntityId,
        with: impl FnOnce(&mut Bodies3, Key) -> T,
    ) -> Option<T> {
        self.on_bodies3(|bodies| bodies.key_of(id).map(|key| with(bodies, key)))
    }

    /// Whether `id` is moved by a ready-made character.
    pub(crate) fn is_character3(&self, id: EntityId) -> bool {
        self.in3d(id).is_some_and(|is| is.character.is_some())
    }

    /// How fast `id` goes, in metres a second, and spins about each axis, in
    /// radians a second.
    pub fn speed3(&mut self, id: EntityId) -> (V3, V3) {
        let is = self.in3d(id);
        if let Some(goes) = is.and_then(|is| Some(is.character.as_ref()?.going.unwrap_or_default()))
        {
            let going = [0, 1, 2].map(|n| goes.moving[n] + goes.drift[n] + goes.pushed[n]);
            return (going, [0.0; 3]);
        }
        let state = self.on_body3(id, |bodies, key| bodies.space().state(key));
        state.flatten().map_or(([0.0; 3], [0.0; 3]), |s| {
            (s.moving.three(), s.spinning.three())
        })
    }

    /// Has `id` go and spin so fast, each if it's given: whether it can.
    pub fn set_speed3(&mut self, id: EntityId, moving: Option<V3>, spinning: Option<V3>) -> bool {
        if let Some(goes) = self.goes3(id) {
            if let Some(moving) = moving {
                (goes.moving, goes.drift, goes.pushed) = (moving, [0.0; 3], [0.0; 3]);
            }
            return true;
        }
        let set = self.on_body3(id, |bodies, key| {
            let now = bodies.space().state(key)?;
            let moving = moving.map_or(now.moving, Way::of);
            let spinning = spinning.map_or(now.spinning, Way::of);
            bodies.space_mut().set_moving(key, moving, spinning);
            Some((moving.three(), spinning.three()))
        });
        let Some((moving, spinning)) = set.flatten() else {
            return false;
        };
        // Its card says so, and a saved game keeps it, before the next step.
        let body = self
            .state_mut(id)
            .and_then(|e| e.in3d.as_deref_mut()?.body.as_mut());
        if let Some(body) = body {
            body.going = Some(Going3 {
                moving,
                spinning,
                asleep: false,
                ..body.going.unwrap_or_default()
            });
        }
        true
    }

    /// How the character of `id` goes, to change it.
    fn goes3(&mut self, id: EntityId) -> Option<&mut crate::character3::Goes3> {
        let is = self.state_mut(id)?.in3d.as_deref_mut()?;
        Some(is.character.as_mut()?.going.get_or_insert_default())
    }

    /// Knocks or pushes `id` by `strength`, at a place in the world if there's
    /// one: whether it can be.
    pub fn knock3(&mut self, id: EntityId, strength: V3, at: Option<V3>, hits: Hits) -> bool {
        if self.is_character3(id) {
            let weight = self
                .in3d(id)
                .and_then(|is| Some(is.character.as_ref()?.weight))
                .unwrap_or(1.0);
            // A push lasts a tick: what it comes to in one.
            let over = match hits {
                Hits::Once => 1.0,
                Hits::ThisTick => 1.0 / 60.0,
            };
            return self.push3(id, strength.map(|v| v * over / weight));
        }
        let knocked = self.on_body3(id, |bodies, key| {
            let at = at.map(|at| Place::at(Way::of(at)));
            let space = bodies.space_mut();
            match hits {
                Hits::Once => space.knock(key, Way::of(strength), at),
                Hits::ThisTick => space.push(key, Way::of(strength), at),
            }
        });
        knocked.is_some()
    }

    /// Knocks `id` round once, or twists it for this tick, about the way `about`
    /// goes: whether it can be.
    pub fn spin3(&mut self, id: EntityId, about: V3, hits: Hits) -> bool {
        let spun = self.on_body3(id, |bodies, key| {
            let space = bodies.space_mut();
            match hits {
                Hits::Once => space.spin(key, Way::of(about)),
                Hits::ThisTick => space.twist(key, Way::of(about)),
            }
        });
        spun.is_some()
    }

    /// Pushes the character of `id` by `speed`, as a hit knocks it back: whether
    /// it has one and the push is in range.
    pub fn push3(&mut self, id: EntityId, speed: V3) -> bool {
        if speed.iter().any(|v| !v.is_finite()) {
            return false;
        }
        let Some(goes) = self.goes3(id) else {
            return false;
        };
        let most = |v: f32| v.clamp(-HARDEST_PUSH, HARDEST_PUSH);
        let up = Way::of(goes.up);
        let rises = Way::of(speed).dot(up);
        let across = Way::of(goes.pushed) + Way::of(speed) - up * rises;
        goes.pushed = across.three().map(most);
        if rises != 0.0 {
            // Up, it leaves the ground at once and falls as after a jump.
            let moving = Way::of(goes.moving);
            let was = moving.dot(up);
            let to = most(was.max(0.0) + rises);
            goes.moving = (moving + up * (to - was)).three();
            (goes.rising, goes.ground) = (false, false);
            goes.thrown = rises > 0.0;
        }
        true
    }

    /// Puts `id` to rest, or wakes it.
    pub fn rest3(&mut self, id: EntityId, rests: bool) {
        if rests {
            self.set_speed3(id, Some([0.0; 3]), Some([0.0; 3]));
        } else {
            self.on_body3(id, |bodies, key| bodies.space_mut().wake(key));
        }
    }

    /// Whether the body of `id` is at rest.
    pub fn is_resting3(&mut self, id: EntityId) -> bool {
        let falls = self
            .in3d(id)
            .and_then(|is| Some(is.body.as_ref()?.moves == Moves::Falls));
        if falls != Some(true) {
            return falls.is_some();
        }
        let awake = self.on_body3(id, |bodies, key| bodies.space().state(key).map(|s| s.awake));
        awake.flatten() == Some(false)
    }

    /// How fast the place `at` goes, as part of `id`.
    pub fn speed_at3(&mut self, id: EntityId, at: V3) -> V3 {
        let at = Place::at(Way::of(at));
        let speed = self.on_body3(id, |bodies, key| bodies.space().speed_at(key, at));
        speed.flatten().map_or([0.0; 3], Way::three)
    }

    /// What `id` touches now, in the order of the level.
    pub fn touching3(&mut self, id: EntityId) -> Vec<EntityId> {
        let found = self.on_body3(id, |bodies, key| {
            let touched = bodies.space().touching(key);
            touched
                .into_iter()
                .filter_map(|key| bodies.name_of(key))
                .collect()
        });
        let mut found: Vec<EntityId> = found.unwrap_or_default();
        found.extend(self.stands_on3(id));
        found.sort_unstable();
        found.dedup();
        found
    }

    /// What `id` stands on.
    pub fn stands_on3(&mut self, id: EntityId) -> Option<EntityId> {
        if self.is_character3(id) {
            return self.on_bodies3(|bodies| bodies.name_of(bodies.stood_on(id)?));
        }
        let under = self.on_body3(id, |bodies, key| {
            // What holds it up most: whatever faces up most under it.
            let meetings = bodies.space().meetings(key);
            let up = meetings.iter().filter(|m| m.way.y > UNDER);
            let most = up.max_by(|a, b| a.way.y.total_cmp(&b.way.y));
            most.and_then(|m| bodies.name_of(m.other))
        });
        under.flatten()
    }

    /// How deep under water the place of `id` is, in metres: 0 out of it.
    pub fn depth3(&mut self, id: EntityId) -> f32 {
        let Some(place) = self.place3(id) else {
            return 0.0;
        };
        let at = Place::at(Way::of(place.at));
        self.on_bodies3(|bodies| bodies.space().deep(at))
            .map_or(0.0, |deep| deep.max(0.0))
    }
}
