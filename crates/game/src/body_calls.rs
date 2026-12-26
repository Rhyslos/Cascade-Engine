//! What game code does to bodies and asks of them: their speed, knocks and
//! pushes, rest, what they touch and how hard, what never meets, and why two
//! things don't.

use crate::bodies::{Bodies, Lent, Made, What};
use crate::body::{FASTEST, Moves};
use crate::colliders::{Collider, Shape};
use crate::world::{EntityId, World, length};
use physics::body::Key;
use physics::maths::{Place, V2};
use physics::space::Space;
use std::collections::BTreeSet;

/// A place two things touch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// What's touched.
    pub other: EntityId,
    /// Whose collider it is there: the other's own, or a child's.
    pub part: EntityId,
    /// Whose collider touches it: its own, or a child's.
    pub own: EntityId,
    /// Where, in the world.
    pub point: [f32; 2],
    /// Which way what's touched faces there.
    pub normal: [f32; 2],
    /// How hard they press on each other.
    pub push: f32,
}

/// The pairs that never meet, the lower first.
pub(crate) type Never = BTreeSet<(EntityId, EntityId)>;

fn pair(a: EntityId, b: EntityId) -> (EntityId, EntityId) {
    if a < b { (a, b) } else { (b, a) }
}

/// Something asked of a body.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ask {
    /// To go this fast, spin this fast, or both.
    Speed(Option<[f32; 2]>, Option<f32>),
    /// To be knocked, at a place.
    Knock([f32; 2], Option<[f32; 2]>),
    /// To be knocked round.
    KnockRound(f32),
    /// To be pushed through the next tick, at a place.
    Push([f32; 2], Option<[f32; 2]>),
    /// To be twisted through the next tick.
    Twist(f32),
    /// To rest, or to wake.
    Rest(bool),
}

impl Ask {
    fn of(&self, space: &mut Space, key: Key) {
        match *self {
            Ask::Speed(moving, spinning) => {
                let Some(state) = space.state(key) else {
                    return;
                };
                let moving = moving.map_or(state.moving, V2::from);
                space.set_moving(key, moving, spinning.unwrap_or(state.spinning));
            }
            Ask::Knock(knock, at) => space.knock(key, knock.into(), at.map(Place::from)),
            Ask::KnockRound(knock) => space.spin(key, knock),
            Ask::Push(push, at) => space.push(key, push.into(), at.map(Place::from), true),
            Ask::Twist(twist) => space.twist(key, twist),
            Ask::Rest(true) => {
                space.set_moving(key, V2::ZERO, 0.0);
                space.sleep(key);
            }
            Ask::Rest(false) => space.wake(key),
        }
    }
}

/// Whether `own`, tagged `tags`, never meets what's tagged `others`, or the
/// other way round, as their colliders say.
fn tags_never(
    own: Option<&Collider>,
    tags: &[String],
    other: Option<&Collider>,
    others: &[String],
) -> bool {
    let never = |collider: Option<&Collider>, tags: &[String]| {
        collider.is_some_and(|c| c.never.iter().any(|n| tags.contains(n)))
    };
    never(own, others) || never(other, tags)
}

impl World {
    /// Whether `a` and `b` never meet: game code said so, or a collider's tags
    /// do.
    pub(crate) fn never_meet(&self, a: EntityId, b: EntityId) -> bool {
        let kin = |id: EntityId| self.kin.get(&id).copied().unwrap_or(id);
        let kins = !self.kin.is_empty() && kin(a) == kin(b);
        if kins || self.never.contains(&pair(a, b)) || self.holds.apart(a, b) {
            return true;
        }
        let (Some(a), Some(b)) = (self.get(a), self.get(b)) else {
            return false;
        };
        tags_never(a.collider.as_ref(), &a.tags, b.collider.as_ref(), &b.tags)
    }

    /// Has `a` and `b` never meet, or meet again.
    pub fn set_never_meet(&mut self, a: EntityId, b: EntityId, never: bool) {
        if a == b || self.get(a).is_none() || self.get(b).is_none() {
            return;
        }
        let changed = if never {
            self.never.insert(pair(a, b))
        } else {
            self.never.remove(&pair(a, b))
        };
        if changed {
            for id in [a, b] {
                self.bodies.mark(id.slot() as u32);
                self.recording.mark(id.slot() as u32);
            }
            self.note_never();
        }
    }

    /// Works on the physics as the world is now; nothing without it.
    fn with_bodies<R>(
        &mut self,
        per_unit: f32,
        work: impl FnOnce(&mut Bodies, &mut World) -> R,
    ) -> Option<R> {
        let mut bodies = self.take_bodies(per_unit)?;
        bodies.follow(self);
        let made = work(&mut bodies, self);
        self.bodies = Lent::back(bodies);
        Some(made)
    }

    /// Has the body of `id` do what `ask` says, and writes how it goes then:
    /// whether it has one.
    pub(crate) fn ask_body(&mut self, id: EntityId, per_unit: f32, ask: &Ask) -> bool {
        self.note_ask(id, ask);
        self.with_bodies(per_unit, |bodies, world| {
            let Some(known) = bodies.known.get(&id).filter(|k| k.what == What::Body) else {
                return false;
            };
            let key = known.key;
            ask.of(&mut bodies.space, key);
            let Some(state) = bodies.space.state(key) else {
                return false;
            };
            let moving = (state.moving.into(), state.spinning);
            if let Some(body) = world.state_mut(id).and_then(|e| e.body.as_mut()) {
                (body.moving, body.spinning) = moving;
                body.asleep = !state.awake;
            }
            if let Some(known) = bodies.known.get_mut(&id) {
                known.moving = moving;
            }
            true
        })
        .unwrap_or(false)
    }

    /// How fast `id` goes, in units a second, and spins, in radians: a body as
    /// the physics has it, anything that walks as it last really went. None
    /// for what's neither.
    pub fn speed_of(&self, id: EntityId) -> Option<([f32; 2], f32)> {
        let bodies = self.bodies.get();
        let known = bodies.and_then(|b| b.known.get(&id));
        if let Some(body) = self.get(id)?.body.as_deref() {
            let set = (body.moving, body.spinning);
            if body.moves == Moves::ByHand && set == ([0.0; 2], 0.0) {
                // Put here and there by code: as fast as that takes it.
                let state = known.and_then(|k| bodies?.space.state(k.key));
                return Some(state.map_or(set, |s| (s.moving.into(), s.spinning)));
            }
            return Some(set);
        }
        if let Some(known) = known.filter(|k| k.what == What::Walks) {
            return Some(known.moving);
        }
        let character = self.get(id)?.character.as_deref()?;
        Some((character.moving, 0.0))
    }

    /// Sets how fast the body of `id` goes, spins, or both: whether it has
    /// one.
    pub fn set_speed(
        &mut self,
        id: EntityId,
        moving: Option<[f32; 2]>,
        spinning: Option<f32>,
        per_unit: f32,
    ) -> bool {
        let limit = |v: f32| {
            if v.is_finite() {
                v.clamp(-FASTEST, FASTEST)
            } else {
                0.0
            }
        };
        let by_hand = self.get(id).and_then(|e| e.body.as_deref());
        if by_hand.is_some_and(|b| b.moves == Moves::ByHand) {
            let body = self.get_mut(id).and_then(|e| e.body.as_mut());
            if let Some(body) = body {
                body.moving = moving.map_or(body.moving, |v| v.map(limit));
                body.spinning = spinning.map_or(body.spinning, limit);
            }
            return true;
        }
        let speed = Ask::Speed(moving.map(|v| v.map(limit)), spinning.map(limit));
        self.ask_body(id, per_unit, &speed)
    }

    /// Knocks the body of `id`: `knock` over its weight is how much faster it
    /// goes; landing at `at` in the world, it spins too.
    pub fn knock(
        &mut self,
        id: EntityId,
        knock: [f32; 2],
        at: Option<[f32; 2]>,
        per_unit: f32,
    ) -> bool {
        let before = self.speed_of(id);
        let done = self.ask_body(id, per_unit, &Ask::Knock(knock, at));
        if let (Some((before, _)), Some((after, _))) = (before, self.speed_of(id)) {
            self.note_knocked(id, [0, 1].map(|n| after[n] - before[n]));
        }
        done
    }

    /// Knocks the body of `id` round: anticlockwise, over how hard it is to
    /// turn.
    pub fn knock_round(&mut self, id: EntityId, knock: f32, per_unit: f32) -> bool {
        self.ask_body(id, per_unit, &Ask::KnockRound(knock))
    }

    /// Pushes the body of `id` all through the next tick, at `at` in the world
    /// or at its middle.
    pub fn push_body(
        &mut self,
        id: EntityId,
        push: [f32; 2],
        at: Option<[f32; 2]>,
        per_unit: f32,
    ) -> bool {
        self.ask_body(id, per_unit, &Ask::Push(push, at))
    }

    /// Twists the body of `id` all through the next tick.
    pub fn twist_body(&mut self, id: EntityId, twist: f32, per_unit: f32) -> bool {
        self.ask_body(id, per_unit, &Ask::Twist(twist))
    }

    /// Puts the body of `id` to rest at once, or wakes it.
    pub fn rest_body(&mut self, id: EntityId, rests: bool, per_unit: f32) -> bool {
        self.ask_body(id, per_unit, &Ask::Rest(rests))
    }

    /// Sends the body of `id` so it's at `to`, turned `turn` if given, once
    /// the next tick is done, as far as what's in its way lets it.
    pub fn glide_body(
        &mut self,
        id: EntityId,
        to: [f32; 2],
        turned: Option<f32>,
        per_unit: f32,
    ) -> bool {
        let Some(placed) = self.world_transform(id) else {
            return false;
        };
        let by_hand = self.get(id).and_then(|e| e.body.as_deref());
        if by_hand.is_some_and(|b| b.moves == Moves::ByHand) {
            // The next tick takes it there from where it was.
            let to = crate::world::Transform {
                position: to,
                rotation: turned.unwrap_or(placed.rotation),
                ..placed
            };
            self.stand_at(id, &to);
            return true;
        }
        let tick = self.tick_seconds();
        let by = [0, 1].map(|n| (to[n] - placed.position[n]) / tick);
        let around = std::f32::consts::TAU;
        let spin = turned.map(|turned| {
            let by = turned - placed.rotation;
            (by - (by / around).round() * around) / tick
        });
        self.set_speed(id, Some(by), Some(spin.unwrap_or(0.0)), per_unit)
    }

    /// How fast the place `at` of the body of `id` goes: spinning, its edges
    /// go faster than its middle.
    pub fn speed_at(&self, id: EntityId, at: [f32; 2]) -> Option<[f32; 2]> {
        let bodies = self.bodies.get();
        let known = bodies.and_then(|b| Some((b, b.known.get(&id)?)));
        let speed = known.and_then(|(b, k)| b.space.speed_at(k.key, Place::from(at)));
        speed.map(Into::into).or_else(|| Some(self.speed_of(id)?.0))
    }

    /// What the body of `id` weighs, and where its middle is.
    pub fn weight_of(&self, id: EntityId) -> Option<(f32, [f32; 2])> {
        let bodies = self.bodies.get()?;
        let state = bodies.space.state(bodies.known.get(&id)?.key)?;
        Some((state.weight, state.middle.into()))
    }

    /// What touches `id`, in the physics, in order.
    pub fn touching(&self, id: EntityId) -> Vec<EntityId> {
        let Some(bodies) = self.bodies.get() else {
            return Vec::new();
        };
        let Some(known) = bodies.known.get(&id) else {
            return Vec::new();
        };
        let mut found: Vec<EntityId> = bodies
            .space
            .touching(known.key)
            .iter()
            .filter_map(|key| bodies.names.get(key).copied())
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Everywhere something touches `id`, and how hard.
    pub fn contacts(&self, id: EntityId) -> Vec<Contact> {
        let Some(bodies) = self.bodies.get() else {
            return Vec::new();
        };
        let Some(known) = bodies.known.get(&id) else {
            return Vec::new();
        };
        let part_of = |made: Option<&Made>, id: EntityId, part: u32| {
            let owner = made.and_then(|m| m.owners.get(part as usize).copied());
            owner.unwrap_or(id)
        };
        // Those of one body come after each other, so each is looked up once.
        let mut last: Option<(Key, EntityId, Option<&Made>)> = None;
        let mut found = Vec::new();
        for m in bodies.space.meetings(known.key) {
            if last.is_none_or(|(key, ..)| key != m.other) {
                last = bodies.names.get(&m.other).map(|other| {
                    let made = bodies.known.get(other).map(|k| &k.made);
                    (m.other, *other, made)
                });
            }
            let Some((_, other, made)) = last else {
                continue;
            };
            found.push(Contact {
                other,
                part: part_of(made, other, m.parts.1),
                own: part_of(Some(&known.made), id, m.parts.0),
                point: m.at.into(),
                normal: m.out.into(),
                push: m.push.0,
            });
        }
        found
    }

    /// What `id` stands on and which way it faces there: by its feet for
    /// something that walks, by what holds it up for a body.
    pub fn stands_on(&self, id: EntityId) -> Option<(EntityId, [f32; 2])> {
        if let Some(on) = self.feet.get(&id).and_then(|f| f.on.as_ref()) {
            return Some((Bodies::owner(self, on.entity), on.normal));
        }
        let pull = self.gravity();
        let long = length(pull).max(f32::EPSILON);
        let up = pull.map(|v| -v / long);
        let rises = |c: &Contact| c.normal[0] * up[0] + c.normal[1] * up[1];
        self.contacts(id)
            .into_iter()
            .filter(|c| rises(c) > 0.5)
            .max_by(|a, b| rises(a).total_cmp(&rises(b)))
            .map(|c| (c.other, c.normal))
    }

    /// The wall `id` last went against, and which way it faces.
    pub fn wall_of(&self, id: EntityId) -> Option<(EntityId, [f32; 2])> {
        self.feet.get(&id)?.wall
    }

    /// The body `id` pushed in its last move.
    pub fn pushed_by(&self, id: EntityId) -> Option<EntityId> {
        self.feet.get(&id)?.pushing
    }

    /// Has `id`, which walks, hold on to `other`, going where it goes until
    /// it's next moved on to something else: whether it could.
    pub fn hold_on(&mut self, id: EntityId, other: EntityId) -> bool {
        let Some(at) = self.world_transform(id).map(|t| t.position) else {
            return false;
        };
        let Some(placed) = self.world_transform(other) else {
            return false;
        };
        let held = crate::mover::Footing::held(other, at, placed.into_local(at));
        self.feet.entry(id).or_default().holds = Some(held);
        true
    }

    /// Gives `id`'s collider the shape going round `ring`, or cuts that out of
    /// it as a `hole`: or why it can't.
    pub fn shape_by_code(
        &mut self,
        id: EntityId,
        ring: Vec<[f32; 2]>,
        hole: bool,
    ) -> Result<(), String> {
        let most = crate::colliders::MOST_POINTS;
        if !(3..=most).contains(&ring.len()) {
            return Err(format!(
                "a shape goes round 3 to {most} places, and was given {}",
                ring.len()
            ));
        }
        let Some(collider) = self.get(id).and_then(|e| e.collider.as_ref()) else {
            return Err("it has no collider".to_string());
        };
        let mut changed = collider.clone();
        if hole {
            if !matches!(changed.shape, Shape::Outline { .. }) {
                changed.shape = Shape::Outline {
                    points: crate::colliders::points_of(&changed),
                    holes: Vec::new(),
                };
            }
            if let Shape::Outline { holes, .. } = &mut changed.shape {
                holes.push(ring);
            }
        } else {
            changed.shape = Shape::Outline {
                points: ring,
                holes: Vec::new(),
            };
        }
        if let Some(why) = crate::bodies::shape_problem(&changed) {
            return Err(why);
        }
        if let Some(entity) = self.get_mut(id) {
            entity.collider = Some(changed);
        }
        Ok(())
    }

    /// Has `id` let go of what it holds on to.
    pub fn let_go(&mut self, id: EntityId) {
        if let Some(feet) = self.feet.get_mut(&id) {
            feet.holds = None;
        }
    }

    /// Whether a joint holds the bodies `a` and `b` together and has them pass
    /// through each other.
    fn joined_through(&self, a: EntityId, b: EntityId) -> bool {
        self.having(crate::kinds::Kind::Joint)
            .into_iter()
            .any(|id| {
                let joint = self.get(id).and_then(|e| e.joint.as_deref());
                let Some(to) = joint.filter(|j| !j.off && !j.meet).and_then(|j| j.to) else {
                    return false;
                };
                let two = (Bodies::owner(self, id), Bodies::owner(self, to));
                two == (a, b) || two == (b, a)
            })
    }

    /// Why `a` and `b` don't touch, in words for whoever makes the game: the
    /// first thing that keeps them apart, and how to mend it.
    pub fn why_apart(&mut self, a: EntityId, b: EntityId, per_unit: f32) -> String {
        let name = |world: &World, id: EntityId| {
            let name = world.get(id).map(|e| e.name.clone());
            name.unwrap_or_else(|| "Something gone".to_string())
        };
        let (one, two) = (name(self, a), name(self, b));
        if a == b {
            return format!("{one} is one thing, and never meets itself.");
        }
        for (id, name) in [(a, &one), (b, &two)] {
            let Some(entity) = self.get(id) else {
                return format!("{name} isn't there any more.");
            };
            if entity.collider.is_none() && !crate::bodies::has_shape(self, id) {
                return format!("{name} has no collider: give it one with + Component › Collider.");
            }
            if entity.collider.is_some() && entity.blocking().is_none() {
                return format!("{name}'s collider is switched off: tick On on its Collider card.");
            }
            if let Some(why) = entity
                .collider
                .as_ref()
                .and_then(crate::bodies::shape_problem)
            {
                return format!("{name}'s collider can't be used as it is. {why}");
            }
            if entity.body.as_deref().is_some_and(|b| !b.on) {
                return format!("{name}'s body is switched off: tick On on its Body card.");
            }
        }
        if self.touching(a).contains(&b) {
            return format!("{one} and {two} are touching now.");
        }
        let (whose, others) = (Bodies::owner(self, a), Bodies::owner(self, b));
        // A child that falls by itself meets its parent as anything does.
        let falls = whose != others && (self.is_loose_body(whose) || self.is_loose_body(others));
        if self.is_family(a, b) && !falls {
            return format!(
                "{one} and {two} are one family, a parent and its children, and those never meet."
            );
        }
        if self.never.contains(&pair(a, b)) {
            return format!("Game code said {one} and {two} never meet, with passThrough.");
        }
        if self.holds.apart(whose, others) {
            return format!(
                "One of {one} and {two} carries the other, or has only just let go of it: they meet once they're apart."
            );
        }
        if self.joined_through(whose, others) {
            return format!(
                "{one} and {two} are joined, and what's joined passes through each other: tick The two still block each other on the Joint card."
            );
        }
        let limb = |id| self.kin.contains_key(&id);
        if self.never_meet(a, b) && (limb(a) || limb(b)) {
            return format!("{one} and {two} are of one limp body, whose limbs never meet.");
        }
        if self.never_meet(a, b) {
            return format!(
                "One of their Collider cards says it never meets a tag the other has: look at Never meets on {one} and {two}."
            );
        }
        let layers = |world: &World, id: EntityId| {
            let own = world.get(id).and_then(|e| e.collider.as_ref());
            own.map_or(u16::MAX, |c| c.layers)
        };
        if layers(self, a) & layers(self, b) == 0 {
            return format!(
                "{one} and {two} share no layer: put both on one of the same under Layers on their Collider cards."
            );
        }
        let moves = |world: &World, id: EntityId| {
            world.is_loose_body(id)
                || world.walks(id)
                || world.feet.contains_key(&id)
                || world.bodies.is_moved(id)
        };
        if !moves(self, a) && !moves(self, b) {
            return format!(
                "Neither {one} nor {two} moves, and two things standing still are never looked at: give one a Body that falls, or move it."
            );
        }
        match self.between(a, b, per_unit) {
            Some((far, ..)) if far > 0.02 => {
                format!("{one} and {two} can meet: they're {far:.2} units apart.")
            }
            _ => format!(
                "{one} and {two} can meet, and are next to each other: a one-way side, or one asleep, may be why nothing's told."
            ),
        }
    }
}

#[cfg(test)]
#[path = "body_calls_tests.rs"]
mod tests;
