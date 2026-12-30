//! Joints: what holds an entity's body to another's, or to a place in the
//! world. A pin it turns about, a rod, a rope, a spring, a slider, a weld, a
//! wheel, or a pull; each with its limits, its motor and what it takes to
//! break it. An entity has one; a child without a body of its own joins its
//! parent's, so a body can have as many as it has children.

use crate::bodies::Bodies;
use crate::joints3::Solid;
use crate::kinds::Kind;
use crate::world::{EntityId, Transform, World};
use physics::body::Key;
use physics::joints as rows;
use physics::maths::{Place, V2};
use serde::{Deserialize, Serialize};

/// The stiffest a joint springs, in times a second.
pub const STIFFEST: f32 = 60.0;
/// The hardest a motor pushes, and the hardest a joint is said to break at.
pub const HARDEST: f32 = 1.0e9;

/// What a joint is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Is {
    /// Turns about one point: a door, a seesaw, a chain's link.
    #[default]
    Pin,
    /// Stays as far apart as it is.
    Rod,
    /// Goes no farther apart than it is long.
    Rope,
    /// A spring: goes back to its length.
    Elastic,
    /// Slides along a line, not turning: a lift, a piston.
    Slider,
    /// Stays as it is.
    Weld,
    /// A wheel: turns freely, and gives along a line.
    Wheel,
    /// Is pulled to a place, no harder than so much.
    Pull,
    /// Turns any way about one point: a shoulder. Only in 3D.
    Ball,
}

impl Is {
    /// Each, in order.
    pub const ALL: [Is; 8] = [
        Is::Pin,
        Is::Rod,
        Is::Rope,
        Is::Elastic,
        Is::Slider,
        Is::Weld,
        Is::Wheel,
        Is::Pull,
    ];

    /// Each there is in 3D, the one asked for most first.
    pub const IN_3D: [Is; 9] = [
        Is::Pin,
        Is::Ball,
        Is::Rod,
        Is::Rope,
        Is::Elastic,
        Is::Slider,
        Is::Weld,
        Is::Wheel,
        Is::Pull,
    ];

    /// Its name, in game code and on its card.
    pub fn name(self) -> &'static str {
        match self {
            Is::Pin => "Pin",
            Is::Rod => "Rod",
            Is::Rope => "Rope",
            Is::Elastic => "Elastic",
            Is::Slider => "Slider",
            Is::Weld => "Weld",
            Is::Wheel => "Wheel",
            Is::Pull => "Pull",
            Is::Ball => "Ball",
        }
    }

    /// The one called `name`.
    pub fn named(name: &str) -> Option<Self> {
        Self::IN_3D.into_iter().find(|is| is.name() == name)
    }

    /// Whether its limits and its motor are about turning, in degrees, rather
    /// than going along, in units.
    pub fn turns(self) -> bool {
        matches!(self, Is::Pin | Is::Wheel | Is::Ball)
    }

    /// Whether it's as long as its ends are apart.
    pub fn has_length(self) -> bool {
        matches!(self, Is::Rod | Is::Rope | Is::Elastic)
    }
}

/// How something springs: how many times a second, and how quickly it stops.
pub type Springs = [f32; 2];

/// A Joint part. Its angles are in degrees.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Joint {
    /// What it is.
    pub is: Is,
    /// Whose body it's joined to: none for a place in the world. Written with
    /// the level apart, by its number.
    #[serde(skip)]
    pub to: Option<EntityId>,
    /// The way down from `to`, a copy, to what's inside it that it's really
    /// joined to, child by child: only until the copy has its insides.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub down: Vec<usize>,
    /// Where it's joined, from its own entity's place.
    #[serde(with = "crate::short")]
    pub at: [f32; 2],
    /// Where on the other, from its place, or where in the world: none to be
    /// found as the game starts, from how the two stand.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub there: Option<[f32; 2]>,
    /// How far it turns or goes along, from how it stands as the game
    /// starts; how near and far apart a rod, a rope or a spring goes.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub limits: Option<[f32; 2]>,
    /// How fast its motor goes and how hard it pushes, for one that goes by
    /// itself.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub motor: Option<[f32; 2]>,
    /// Where a pin springs back to, in degrees from how it stood as the game
    /// started.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub rest: f32,
    /// How it springs, for one that does.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub springs: Option<Springs>,
    /// Which way a slider goes, or a wheel gives, as the other's turned.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub way: f32,
    /// The hardest a Pull pulls.
    #[serde(with = "crate::short")]
    pub strength: f32,
    /// The two still block each other.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub meet: bool,
    /// Breaks when pulled harder than this.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub breaks: Option<f32>,
    /// Switched off, or broken: it holds nothing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// How it's joined, once the game has started; kept by a saved game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<Held>,
    /// What it has of its own in a 3D level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solid: Option<Box<Solid>>,
}

/// How a joint was joined as the game started.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Held {
    /// Where on the other, or in the world.
    pub there: [f32; 2],
    /// How the entity's body was turned as the other saw it, in radians.
    pub angle: f32,
    /// How far apart its ends were.
    pub long: f32,
    /// How far it's turned since, whole turns counted, in radians.
    pub turned: f32,
}

fn is_nothing(v: &f32) -> bool {
    *v == 0.0
}

impl Default for Joint {
    fn default() -> Self {
        Self {
            is: Is::Pin,
            to: None,
            down: Vec::new(),
            at: [0.0, 0.0],
            there: None,
            limits: None,
            motor: None,
            rest: 0.0,
            springs: None,
            way: 0.0,
            strength: 500.0,
            meet: false,
            breaks: None,
            off: false,
            held: None,
            solid: None,
        }
    }
}

impl Joint {
    /// A joint of this kind, set as it's usually wanted.
    pub fn new(is: Is) -> Self {
        Self {
            is,
            springs: match is {
                Is::Elastic => Some([2.0, 0.2]),
                Is::Wheel => Some([8.0, 0.7]),
                Is::Pull => Some([5.0, 1.0]),
                _ => None,
            },
            way: if is == Is::Wheel { 90.0 } else { 0.0 },
            ..Self::default()
        }
    }

    /// It without how it was joined: as it's set.
    pub fn settings(&self) -> Self {
        let mut set = Self {
            to: None,
            ..self.clone()
        };
        set.let_go();
        set
    }

    /// Has it be joined anew, as the two stand then.
    pub fn let_go(&mut self) {
        self.held = None;
        if let Some(solid) = &mut self.solid {
            solid.held = None;
        }
    }

    /// Has it forget where on the other it's joined.
    pub fn forget_there(&mut self) {
        self.there = None;
        if let Some(solid) = &mut self.solid {
            solid.there = None;
        }
    }
}

/// Where something stands in the world, in a flat level and in a 3D one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stood {
    flat: Transform,
    solid: Option<crate::in3d::Place3>,
}

/// Why `joint` can't be used as it is, if it can't.
pub fn joint_problem(joint: &Joint) -> Option<String> {
    let most = crate::colliders::BIGGEST;
    let near = |p: [f32; 2]| p.iter().all(|v| v.is_finite() && v.abs() <= most);
    let within = |v: f32, least: f32, most: f32| v.is_finite() && (least..=most).contains(&v);
    if !near(joint.at) || !joint.there.is_none_or(near) {
        return Some(format!("its ends can be {most} units away at most"));
    }
    if let Some(why) = joint
        .solid
        .as_deref()
        .and_then(crate::joints3::solid_problem)
    {
        return Some(why);
    }
    if let Some([least, far]) = joint.limits {
        let bound = if joint.is.turns() { 36_000.0 } else { most };
        if !within(least, -bound, bound) || !within(far, -bound, bound) || least > far {
            return Some("its limits go from the less to the more".to_string());
        }
    }
    if joint
        .springs
        .is_some_and(|[often, stops]| !within(often, 0.01, STIFFEST) || !within(stops, 0.0, 10.0))
    {
        return Some(format!("it can spring up to {STIFFEST} times a second"));
    }
    let fast = |[speed, hard]: [f32; 2]| within(speed, -1.0e5, 1.0e5) && within(hard, 0.0, HARDEST);
    if !joint.motor.is_none_or(fast) || !within(joint.strength, 0.0, HARDEST) {
        return Some("its motor is too fast or too strong".to_string());
    }
    if !within(joint.rest, -36_000.0, 36_000.0) {
        return Some("it springs back to an angle too far round".to_string());
    }
    if !joint.breaks.is_none_or(|b| within(b, 0.0, HARDEST)) || !within(joint.way, -360.0, 360.0) {
        return Some("what breaks it, or its way, isn't a number it can have".to_string());
    }
    None
}

/// A joint the physics has.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KnownJoint {
    made: rows::Joint,
}

fn key_of(id: EntityId) -> rows::JointKey {
    id.to_bits()
}

/// What `joint` holds, joined as `held`.
fn rows_of(joint: &Joint, held: &Held) -> rows::Hold {
    let spring = joint
        .springs
        .map(|[hertz, damping]| rows::Spring { hertz, damping });
    let turned = |v: f32| v.to_radians();
    let motor = joint.motor.map(|[speed, strength]| rows::Motor {
        speed: if joint.is.turns() {
            turned(speed)
        } else {
            speed
        },
        strength,
    });
    let limits = joint.limits.map(|[low, high]| (low, high));
    let (sin, cos) = crate::world::turn(turned(joint.way));
    let way = physics::maths::v2(cos, sin);
    match joint.is {
        // Flat, turning any way is turning the one way there is.
        Is::Pin | Is::Ball => rows::Hold::Pin {
            limits: limits.map(|(low, high)| (turned(low), turned(high))),
            motor,
            spring: spring.map(|s| (s, turned(joint.rest))),
        },
        Is::Rod | Is::Rope | Is::Elastic => {
            let (least, most) = match (joint.is, limits) {
                (Is::Rod, _) => (held.long, held.long),
                (Is::Rope, Some((_, most))) => (0.0, most),
                (Is::Rope, None) => (0.0, held.long),
                (_, Some(limits)) => limits,
                (_, None) => (0.0, crate::colliders::BIGGEST),
            };
            let springs = spring.filter(|_| joint.is == Is::Elastic);
            rows::Hold::Reach {
                least: least.max(0.0),
                most: most.max(0.0),
                spring: springs.map(|s| (s, held.long)),
                motor: motor.filter(|_| joint.is != Is::Rod),
            }
        }
        Is::Slider => rows::Hold::Slide {
            way,
            limits,
            motor,
            spring: spring.map(|s| (s, 0.0)),
        },
        Is::Weld => rows::Hold::Weld {
            gives: spring,
            turns: spring,
        },
        Is::Wheel => rows::Hold::Wheel {
            way,
            limits: Some((-0.5, 0.5)),
            spring,
            motor,
        },
        Is::Pull => rows::Hold::Pull {
            spring: spring.unwrap_or(rows::Spring {
                hertz: 5.0,
                damping: 1.0,
            }),
            strength: joint.strength,
            twist: 0.0,
        },
    }
}

/// `p` in the world, from the place of something standing at `placed`.
pub(crate) fn from(placed: &Transform, p: [f32; 2]) -> [f32; 2] {
    placed.then(&Transform::at(p)).position
}

/// Where `p` of `id` is on the body of `owner`, one of its parents or itself,
/// unturned and standing at the middle of the world.
pub(crate) fn on_body(
    world: &World,
    id: EntityId,
    owner: EntityId,
    p: [f32; 2],
) -> Option<[f32; 2]> {
    let mut way = Vec::new();
    let mut at = id;
    while at != owner {
        way.push(world.local(at)?);
        at = world.get(at)?.parent()?;
    }
    let mut seen = Transform {
        position: [0.0, 0.0],
        rotation: 0.0,
        ..world.world_transform(owner)?
    };
    for local in way.iter().rev() {
        seen = seen.then(local);
    }
    Some(from(&seen, p))
}

impl Bodies {
    /// Whose body holds the collider of `id`, for a joint: none for something
    /// the physics doesn't know.
    pub(crate) fn joined(&self, world: &World, id: EntityId) -> Option<(EntityId, Key)> {
        let owner = Self::owner(world, id);
        Some((owner, self.known.get(&owner)?.key))
    }

    /// The joint of `id` as the physics is to have it, joined as it stands if
    /// it wasn't yet: none for one that's off, or has nothing to hold.
    fn joint_of(&self, world: &mut World, id: EntityId) -> Option<rows::Joint> {
        let joint = world.get(id)?.joint.as_deref()?.clone();
        if joint.off || joint_problem(&joint).is_some() {
            return None;
        }
        let (own, b) = self.joined(world, id)?;
        if joint.to.is_some_and(|to| !world.lives(to)) {
            return None;
        }
        let other = joint.to.and_then(|to| self.joined(world, to));
        if other.is_some_and(|(other, _)| other == own) {
            return None;
        }
        let at = from(&world.world_transform(id)?, joint.at);
        let seen_by = joint.to.and_then(|to| world.world_transform(to));
        let turn_of = |key: Key| self.space.state(key).map(|s| s.turn);
        let held = match joint.held {
            Some(held) => held,
            None => {
                let there = joint
                    .there
                    .unwrap_or(match (&seen_by, joint.is.has_length()) {
                        // One with a length goes to the other's place.
                        (Some(_), true) => [0.0, 0.0],
                        (Some(seen), false) => seen.into_local(at),
                        (None, true) => [at[0], at[1] + 2.0],
                        (None, false) => at,
                    });
                let own_turn = turn_of(b)?;
                let angle = match other {
                    Some((_, a)) => own_turn.seen_from(turn_of(a)?).angle(),
                    None => own_turn.angle(),
                };
                let there_now = seen_by.as_ref().map_or(there, |seen| from(seen, there));
                let apart = [there_now[0] - at[0], there_now[1] - at[1]];
                let held = Held {
                    there,
                    angle,
                    long: crate::world::length(apart).max(0.01),
                    turned: 0.0,
                };
                if let Some(kept) = world.state_mut(id).and_then(|e| e.joint.as_mut()) {
                    kept.held = Some(held);
                }
                held
            }
        };
        let at_a = match (joint.to, other) {
            (Some(to), Some((owner, _))) => {
                let on = on_body(world, to, owner, held.there)?;
                Place::from(on)
            }
            // What has no body is a place in the world, wherever it goes.
            _ => Place::from(
                seen_by
                    .as_ref()
                    .map_or(held.there, |seen| from(seen, held.there)),
            ),
        };
        Some(rows::Joint {
            a: other.map(|(_, key)| key),
            b,
            at_a,
            at_b: V2::from(on_body(world, id, own, joint.at)?),
            angle: held.angle,
            hold: rows_of(&joint, &held),
            meet: joint.meet,
            breaks_at: joint.breaks,
            breaks_twisted: None,
        })
    }

    /// What the joint of `id` depends on: it, what it's joined to, and their
    /// parents.
    fn watched(world: &World, id: EntityId) -> Vec<u32> {
        let to = world.get(id).and_then(|e| e.joint.as_ref()?.to);
        let mut slots = Vec::new();
        for start in [Some(id), to].into_iter().flatten() {
            slots.push(start.slot() as u32);
            let mut at = world.get(start).and_then(|e| e.parent());
            while let Some(up) = at {
                slots.push(up.slot() as u32);
                at = world.get(up).and_then(|e| e.parent());
            }
        }
        slots
    }

    /// Tells the physics about the joints that what's in `slots` has to do
    /// with, or about every one.
    pub(crate) fn follow_joints(&mut self, world: &mut World, slots: Option<&[u32]>) {
        let which: std::collections::BTreeSet<EntityId> = match slots {
            None => world.having(Kind::Joint).into_iter().collect(),
            Some(slots) => {
                let watching = slots.iter().filter_map(|s| self.watching.get(s));
                let known = watching.flatten().copied();
                let new = slots.iter().filter_map(|s| world.at_slot(*s as usize));
                let has = |id: &EntityId| world.get(*id).is_some_and(|e| e.joint.is_some());
                known.chain(new.filter(has)).collect()
            }
        };
        // Joints that are gone are no longer watched for.
        for slot in slots.unwrap_or_default() {
            if let Some(ids) = self.watching.get_mut(slot) {
                ids.retain(|id| world.get(*id).is_some_and(|e| e.joint.is_some()));
                if ids.is_empty() {
                    self.watching.remove(slot);
                }
            }
        }
        for id in which {
            for slot in Self::watched(world, id) {
                self.watching.entry(slot).or_default().insert(id);
            }
            let was_held = world.get(id).and_then(|e| e.joint.as_ref()?.held).is_some();
            let wanted = self.joint_of(world, id);
            let key = key_of(id);
            match (wanted, self.joints.get(&id)) {
                (None, None) => {}
                (None, Some(_)) => {
                    self.space.take_joint(key);
                    self.joints.remove(&id);
                }
                (Some(made), Some(known))
                    if known.made == made && self.space.joint(key).is_some() => {}
                // One joined anew hasn't turned yet, nor is it pulled.
                (Some(made), Some(known))
                    if was_held
                        && (known.made.a, known.made.b, known.made.meet)
                            == (made.a, made.b, made.meet)
                        && self.space.joint(key).is_some() =>
                {
                    self.space.change_joint(key, |joint| *joint = made.clone());
                    self.joints.insert(id, KnownJoint { made });
                }
                (Some(made), _) => {
                    let held = world.get(id).and_then(|e| e.joint.as_ref()?.held);
                    if self.space.put_joint(key, made.clone()) {
                        self.space.recall_joint(key, held.map_or(0.0, |h| h.turned));
                        self.joints.insert(id, KnownJoint { made });
                    } else {
                        self.joints.remove(&id);
                    }
                }
            }
        }
    }

    /// After a step: how far each joint has turned written down, and those in
    /// `broke` let go, which are given back.
    pub(crate) fn write_joints(
        &mut self,
        world: &mut World,
        broke: &[rows::JointKey],
    ) -> Vec<EntityId> {
        for key in self.space.worked_joints() {
            let now = self.space.joint_now(*key);
            let held = world
                .state_mut(EntityId::from_bits(*key))
                .and_then(|e| e.joint.as_mut());
            if let (Some(now), Some(held)) = (now, held.and_then(|j| j.held.as_mut())) {
                held.turned = now.angle;
            }
        }
        let mut let_go = Vec::new();
        for key in broke {
            let id = EntityId::from_bits(*key);
            if self.joints.remove(&id).is_some()
                && world.lives(id)
                && let Some(joint) = world.state_mut(id).and_then(|e| e.joint.as_mut())
                && !joint.off
            {
                joint.off = true;
                joint.held = None;
                let_go.push(id);
            }
        }
        let_go
    }
}

/// How a joint is now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct JointNow {
    /// How hard it's pulled.
    pub pull: f32,
    /// How far it's turned from how it stood as it was joined, in degrees,
    /// whole turns counted.
    pub angle: f32,
    /// How long it is, or how far along.
    pub along: f32,
    /// It's as far as it goes.
    pub at_limit: bool,
}

impl World {
    /// How the joint of `id` is now, while it holds something.
    pub fn joint_now(&self, id: EntityId) -> Option<JointNow> {
        self.get(id)?.joint.as_deref().filter(|j| !j.off)?;
        if self.in3d(id).is_some() {
            let now = self.joint_now3(id)?;
            return Some(JointNow {
                pull: now.pull,
                angle: now.angle.to_degrees(),
                along: now.along,
                at_limit: now.at_limit,
            });
        }
        let now = self.bodies.get()?.space.joint_now(key_of(id))?;
        Some(JointNow {
            pull: now.pull,
            angle: now.angle.to_degrees(),
            along: now.along,
            at_limit: now.at_limit,
        })
    }

    /// Where the joint of `id` has its two ends in the world, its other's
    /// first: as it's set, before the game has joined it.
    pub fn joint_ends(&self, id: EntityId) -> Option<[[f32; 2]; 2]> {
        let joint = self.get(id)?.joint.as_deref()?;
        let at = from(&self.world_transform(id)?, joint.at);
        let seen_by = joint.to.and_then(|to| self.world_transform(to));
        let there = joint.held.map(|h| h.there).or(joint.there);
        let there = match (there, &seen_by) {
            (Some(there), Some(seen)) => from(seen, there),
            (Some(there), None) => there,
            (None, Some(seen)) if joint.is.has_length() => seen.position,
            (None, None) if joint.is.has_length() => [at[0], at[1] + 2.0],
            (None, _) => at,
        };
        Some([there, at])
    }

    /// Where `id` stands in the world.
    pub fn stood(&self, id: EntityId) -> Option<Stood> {
        Some(Stood {
            flat: self.world_transform(id)?,
            solid: self.place3(id),
        })
    }

    /// Has the joint of `id`, copied from something that stood as `was`, held
    /// by the same place from where it stands: one held by a place in the
    /// world that was set.
    pub fn hang_as(&mut self, id: EntityId, was: &Stood) {
        let Some(now) = self.stood(id) else {
            return;
        };
        let joint = self.get(id).and_then(|e| e.joint.as_deref());
        let Some(joint) = joint.filter(|j| j.to.is_none()) else {
            return;
        };
        let flat = joint
            .there
            .map(|at| from(&now.flat, was.flat.into_local(at)));
        let solid = joint.solid.as_deref().and_then(|solid| solid.there);
        let solid = solid
            .zip(now.solid.zip(was.solid))
            .map(|(there, (now, was))| now.point(was.into_own(there)));
        if flat.is_none() && solid.is_none() {
            return;
        }
        if let Some(joint) = self.get_mut(id).and_then(|e| e.joint.as_mut()) {
            joint.there = flat;
            if let Some(own) = joint.solid.as_mut().filter(|_| solid.is_some()) {
                own.there = solid;
            }
        }
    }

    /// The copy that `id` is inside, and the way down to it from there.
    pub(crate) fn way_into_copy(&self, id: EntityId) -> Option<(EntityId, Vec<usize>)> {
        let (mut at, mut way) = (id, Vec::new());
        while self.get(at)?.in_copy {
            let parent = self.get(at)?.parent()?;
            way.push(self.get(parent)?.children().iter().position(|c| *c == at)?);
            at = parent;
        }
        way.reverse();
        (!way.is_empty()).then_some((at, way))
    }

    /// Joins to what's inside `copy`, now that it's there, the joints that
    /// were waiting for it.
    pub(crate) fn join_inside(&mut self, copy: EntityId) {
        for id in self.having(crate::kinds::Kind::Joint) {
            let joint = self.get(id).and_then(|e| e.joint.as_deref());
            let Some(joint) = joint.filter(|j| j.to == Some(copy) && !j.down.is_empty()) else {
                continue;
            };
            let to = joint.down.iter().try_fold(copy, |at, n| {
                self.get(at).and_then(|e| e.children().get(*n)).copied()
            });
            if let Some(joint) = self.get_mut(id).and_then(|e| e.joint.as_mut()) {
                joint.down.clear();
                joint.to = to;
                if to.is_none() {
                    // It's gone: held by nothing, not by the world.
                    (joint.off, joint.there) = (true, None);
                }
            }
        }
    }

    /// Switches the joint of `id` on, joined as the two stand now, or off:
    /// whether it has one.
    pub fn set_joint_on(&mut self, id: EntityId, on: bool) -> bool {
        let Some(joint) = self.get_mut(id).and_then(|e| e.joint.as_mut()) else {
            return false;
        };
        if joint.off == on {
            joint.off = !on;
            joint.let_go();
            // Only one with a length has its ends apart.
            if on && !joint.is.has_length() {
                joint.forget_there();
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "joints_tests.rs"]
mod tests;
