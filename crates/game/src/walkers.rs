//! What walks, among bodies: how a character, someone sent somewhere, or
//! anything code moves with `move` presses on bodies and is pressed by them.
//!
//! It's moved by rules (`mover.rs`), and for each step of the physics it
//! stands in as something of its full size and weight that can't be turned,
//! nor lifted or pressed down, going as fast as it really went. What it
//! wants to go faster than that is its push, no harder than its card says.
//! It weighs on what it stands on, with whatever is on its head, and pushes
//! back on it as hard as it pushes ahead.

use crate::bodies::{Bodies, JUMP};
use crate::character::{Character, Keeps};
use crate::world::{EntityId, World, turn};
use physics::body::{Body, Key, Part};
use physics::maths::{Place, Turn, V2, v2};
use physics::shapes::Shape as Is;

/// The weight something that walks may push when no card says, on level
/// ground.
pub const PUSHES: f32 = 2.0;
/// The pull pushes are counted in when the world's is less: they're as hard
/// in a game seen from above.
const LEAST_PULL: f32 = 50.0;
/// The grip a push is counted in, that of most things.
const GRIP: f32 = 0.6;
/// How much of a jump's speed kicks what it leaves.
const KICK: f32 = 0.2;
/// It's stood in this much shorter at its head and its feet, in units, so it
/// never rests on what it only stands on.
const SHORTER: f32 = 0.005;
/// How thick the top of its head is, and how far in from its sides, in
/// units.
const CAP: f32 = 0.05;
/// How many ticks after it last moved itself it still walks.
const WALKED_FOR: u64 = 30;

/// Makes `body` and `parts` something that walks, as the card of `id` says.
pub(crate) fn made_walker(world: &World, id: EntityId, body: &mut Body, parts: &mut Vec<Part>) {
    let entity = world.get(id);
    let character = entity.and_then(|e| e.character.as_deref());
    body.weight = character.and_then(|c| c.weight);
    // It slides along what it pushes, or its sides would lift it, but keeps
    // what's on its head.
    let caps: Vec<Part> = parts.iter().filter_map(cap).collect();
    for part in parts.iter_mut() {
        (part.surface.grip, part.surface.wins) = (0.0, true);
    }
    // Legacy movement knows nothing of being shoved.
    if character.is_some_and(|c| c.firm) || !world.full_movement {
        (body.lock_across, body.lock_up) = (true, true);
        return;
    }
    if world.is_flat(id) {
        return;
    }
    // Which way it can't be moved is the way its feet are.
    let leans = character.is_some_and(|c| c.leans);
    let (sin, cos) = world
        .world_transform(id)
        .filter(|_| leans)
        .map_or((0.0, 1.0), |placed| turn(placed.rotation));
    if f32::abs(sin) > f32::abs(cos) {
        body.lock_across = true;
    } else {
        body.lock_up = true;
        for part in parts.iter_mut() {
            if let Is::Box { size, angle, .. } = &mut part.shape
                && *angle == 0.0
                && size.y > 4.0 * SHORTER
            {
                size.y -= 2.0 * SHORTER;
            }
        }
        parts.extend(caps);
    }
}

/// The top of an upright box, as it is to touch: a thin piece a little
/// narrower than it, so nothing beside it meets it.
fn cap(part: &Part) -> Option<Part> {
    let Is::Box {
        at, size, angle, ..
    } = part.shape
    else {
        return None;
    };
    if angle != 0.0 || size.y < 4.0 * CAP || size.x < 4.0 * CAP {
        return None;
    }
    let shape = Is::Box {
        at: at + v2(0.0, size.y * 0.5 - SHORTER - CAP * 0.5 + 0.001),
        size: v2(size.x - 2.0 * CAP, CAP),
        angle,
        rounded: 0.0,
    };
    Some(Part {
        shape,
        weight: 0.0,
        ..part.clone()
    })
}

impl Bodies {
    /// Stands everything that walks where it is, going as fast as it went,
    /// pushing as it wants to go on and weighing on what it stands on.
    pub(crate) fn stand_walkers(&mut self, world: &World, seconds: f32) {
        let pull = world.gravity().map(f64::from);
        let pull = v2(pull[0] as f32, pull[1] as f32);
        let mut presses: Vec<(Key, V2, Place, bool)> = Vec::new();
        let mut knocks: Vec<(Key, V2, Place)> = Vec::new();
        let ids: Vec<EntityId> = self.walkers.iter().copied().collect();
        for id in ids {
            let Some(now) = world.world_transform(id) else {
                continue;
            };
            let feet = world.feet.get(&id);
            // The body it stands on, by a child's collider or its own.
            let (on, on_body) = feet
                .and_then(|f| f.on.as_ref())
                .map(|on| (on, Self::owner(world, on.entity)))
                .filter(|(_, body)| world.is_loose_body(*body))
                .unzip();
            let on_key = on_body.and_then(|on| self.known.get(&on)).map(|k| k.key);
            let place = Place::from(now.position);
            let Some(known) = self.known.get_mut(&id) else {
                continue;
            };
            let key = known.key;
            let went = place.seen_from(Place::from(known.placed.position));
            let moving = if went.length() > JUMP {
                V2::ZERO
            } else {
                went * (1.0 / seconds)
            };
            let before = V2::from(known.moving.0);
            let stood_on = known.stood_on;
            known.placed = now;
            known.moving = (moving.into(), 0.0);
            known.stood_on = on_body;
            let left = stood_on.filter(|was| known.stood_on != Some(*was));
            let left = left.and_then(|was| self.known.get(&was)).map(|k| k.key);
            // How hard what's on its head pressed, before it's stood anew.
            let Some(weight) = self.space.state(key).map(|s| s.weight) else {
                continue;
            };
            let up = on.map_or(v2(0.0, 1.0), |on| V2::from(on.normal));
            let load: f32 = self
                .space
                .meetings(key)
                .iter()
                .map(|m| m.push.0 * (-m.out.dot(up)).max(0.0))
                .sum();
            self.space.stand(key, place, Turn::NONE, moving, on_key);
            // What it wants to go beyond how fast it goes is its push, and
            // what holds it against being shoved.
            let character = world.get(id).and_then(|e| e.character.as_deref());
            let pushes = character.map_or(PUSHES, |c| c.pushes);
            let mut strength = pushes * pull.length().max(LEAST_PULL) * GRIP;
            let pressed = pull * weight - up * load;
            if on.is_some() {
                // What it stands on gives way: no harder than its feet grip.
                strength = strength.min(pressed.length() * GRIP);
            }
            let wanted = V2::from(feet.map_or([0.0, 0.0], |f| f.wanted));
            let flat = world.is_flat(id);
            let level = |v: V2| if flat { v } else { v - up * v.dot(up) };
            // What's pushed is something else than what it stands on: its
            // hands and its feet would only undo each other.
            let pushing = feet.is_some_and(|f| f.pushing.is_some() && f.pushing != on_body);
            let gain = if pushing {
                // Weaker the nearer the thing goes to its own speed.
                strength / level(wanted).length().max(1.0)
            } else {
                strength
            };
            // Slow ticks push for longer: no harder than speeds the two up.
            let pushed = feet.and_then(|f| self.known.get(&f.pushing?));
            let pushed = pushed.map(|k| k.key);
            let ahead = pushed.and_then(|key| Some(self.space.state(key)?.weight));
            let gain = gain.min(0.5 * (weight + ahead.unwrap_or(0.0)) / seconds);
            let short = level(wanted - moving) * gain;
            let (way, hard) = short.direction();
            let push = way * hard.min(strength);
            if feet.is_some() && hard > 0.0 {
                self.space.push(key, push, None, true);
                // It fell asleep against them, so they aren't going into it.
                if let Some(pushed) = pushed {
                    self.space.wake(pushed);
                }
            }
            if let (Some(on), Some(on_key)) = (on, on_key) {
                let at = Place::from(on.at);
                let back = if pushing { -push } else { V2::ZERO };
                presses.push((on_key, pressed + back, at, pushing));
                if stood_on != on_body {
                    // Landing.
                    let fall = (-before.dot(up)).max(0.0);
                    knocks.push((on_key, up * (-fall * weight), at));
                }
            }
            if let Some(left) = left {
                let leapt = moving.y.max(0.0);
                if leapt > 1.0 {
                    let kick = v2(0.0, -leapt * weight * KICK);
                    knocks.push((left, kick, place));
                }
            }
        }
        for (key, push, at, wakes) in presses {
            self.space.push(key, push, Some(at), wakes);
        }
        for (key, knock, at) in knocks {
            if knock.length() > 0.1 {
                self.space.knock(key, knock, Some(at));
            }
        }
    }

    /// Forgets what hasn't moved itself for a while: it stands still again.
    pub(crate) fn forget_walked(&mut self) {
        let tick = self.tick;
        let changed = &mut self.changed;
        self.walked.retain(|id, last| {
            let keeps = tick.saturating_sub(*last) <= WALKED_FOR;
            if !keeps {
                changed.insert(id.slot() as u32);
            }
            keeps
        });
    }

    /// Whether the body of `id` stands on something that's no steeper than
    /// `least` (how much its way out goes up), and which way what's beside it
    /// faces.
    fn stands(&self, id: EntityId, least: f32) -> (bool, Option<f32>) {
        let Some(known) = self.known.get(&id) else {
            return (false, None);
        };
        let (mut ground, mut wall) = (false, None);
        for meeting in self.space.meetings(known.key) {
            ground |= meeting.out.y >= least;
            if f32::abs(meeting.out.x) > 0.8 {
                wall = Some(meeting.out.x);
            }
        }
        (ground, wall)
    }
}

impl World {
    /// Whether `id` is a character that's a body all through: it runs and
    /// jumps by its body's own speed, and is knocked about as any body is.
    pub(crate) fn is_body_character(&self, id: EntityId) -> bool {
        self.full_movement && self.is_loose_body(id)
    }

    /// What the body of the character `id` stands on and has beside it:
    /// whether there's ground, and which way a wall faces.
    pub(crate) fn body_stands(&self, id: EntityId) -> (bool, Option<f32>) {
        let least = Turn::by(self.steepest_slope() * (std::f32::consts::PI / 180.0)).c;
        self.bodies
            .get()
            .map_or((false, None), |b| b.stands(id, least))
    }

    /// The speed what `id` stands on goes at, for leaving with, as its card
    /// says it keeps.
    pub(crate) fn kept_speed(&self, id: EntityId, c: &Character) -> [f32; 2] {
        if !self.full_movement {
            return [0.0, 0.0];
        }
        let [x, y] = self.feet.get(&id).map_or([0.0, 0.0], |f| f.carried);
        match c.keeps {
            Keeps::All => [x, y.max(0.0)],
            Keeps::Up => [0.0, y.max(0.0)],
            Keeps::Nothing => [0.0, 0.0],
        }
    }
}

#[cfg(test)]
#[path = "walkers_tests.rs"]
mod tests;
