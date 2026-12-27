//! Joints in a 3D level: the same Joint part as in 2D (`joints.rs`), with where
//! its ends are and what it turns about told in three numbers, and a ball that
//! turns any way, as a shoulder does.

use crate::bodies3::{Bodies3, turn_of};
use crate::in3d::{Place3, SIZES, Turn3, V3, along, length};
use crate::joints::{Is, Joint, joint_problem};
use crate::kinds::Kind;
use crate::world::{EntityId, World};
use physics3d::body::Key;
use physics3d::joints as rows;
use physics3d::maths::{Place, Turn, V3 as Way};
use physics3d::walker::upright;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Which of an entity's own ways a joint turns about, goes along or leans from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum About {
    /// Its right.
    X,
    /// Its up.
    #[default]
    Y,
    /// Its forward.
    Z,
}

impl About {
    /// Each, in order.
    pub const ALL: [About; 3] = [About::X, About::Y, About::Z];

    fn way(self) -> Way {
        match self {
            About::X => Way::of([1.0, 0.0, 0.0]),
            About::Y => Way::UP,
            About::Z => Way::of([0.0, 0.0, 1.0]),
        }
    }
}

/// What a joint has of its own in 3D. Its angles are in degrees.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Solid {
    /// Where it's joined, from its own entity's place.
    #[serde(with = "crate::short", skip_serializing_if = "is_none")]
    pub at: V3,
    /// Where on the other, from its place, or where in the world: none to be
    /// found as the game starts, from how the two stand.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub there: Option<V3>,
    /// What it turns about (for a wheel, its axle), goes along, or for a ball,
    /// the way that leans.
    pub about: About,
    /// How far a ball lets it lean from how it stands as the game starts.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub swings: Option<f32>,
    /// How hard a ball is to turn, as muscles hold it.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub stiff: f32,
    /// How far a wheel is steered, to the right.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub steers: f32,
    /// How it's joined, once the game has started; kept by a saved game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<Held3>,
}

/// How a joint in 3D was joined as the game started.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Held3 {
    /// Where on the other's body, or in the world.
    pub there: V3,
    /// How the joint's own ways lay on the other's body, or in the world.
    pub lay: [f32; 4],
    /// How far apart its ends were.
    pub long: f32,
    /// How far it's turned since, whole turns counted, in radians.
    pub turned: f32,
}

fn is_none(v: &V3) -> bool {
    *v == [0.0; 3]
}

fn is_nothing(v: &f32) -> bool {
    *v == 0.0
}

/// Why what `solid` has of its own can't be used as it is, if it can't.
pub(crate) fn solid_problem(solid: &Solid) -> Option<String> {
    let far = SIZES[1];
    let near = |p: &V3| p.iter().all(|v| v.is_finite() && v.abs() <= far);
    if !near(&solid.at) || !solid.there.as_ref().is_none_or(near) {
        return Some(format!("its ends can be {far} metres away at most"));
    }
    if !solid.swings.is_none_or(|s| (0.0..=180.0).contains(&s)) {
        return Some("it leans from 0 to 180 degrees".to_string());
    }
    if !(0.0..=crate::joints::HARDEST).contains(&solid.stiff) || !solid.steers.is_finite() {
        return Some("how stiff it is, or how it's steered, can't be so".to_string());
    }
    None
}

/// How far a wheel gives, down and up, unless it's told.
pub const GIVES: (f32, f32) = (-0.3, 0.3);

/// What's kept of a joint the physics has: how it was told, and the two bodies.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KnownJoint3 {
    told: Joint,
    two: (Option<Key>, Key),
    made: rows::Joint,
}

fn key_of(id: EntityId) -> rows::JointKey {
    id.to_bits()
}

/// How a joint's own ways lie on an entity's, `about` which way, `up` being the
/// world's up as the entity sees it: a wheel gives the way that's nearest up.
fn ways_on(is: Is, about: About, up: Way) -> Turn {
    let main = about.way();
    if is != Is::Wheel {
        return upright(Way::UP, main);
    }
    let (rises, far) = (up - main * up.dot(main)).direction();
    let rises = if far > 0.01 { rises } else { main.beside() };
    Turn::to_ways([main, rises, main.cross(rises)])
}

/// What `joint` holds, as it was joined.
fn rows_of(joint: &Joint, solid: &Solid, held: &Held3) -> rows::Hold {
    let spring = joint
        .springs
        .map(|[hertz, damping]| rows::Spring { hertz, damping });
    let motor = joint.motor.map(|[speed, strength]| rows::Motor {
        speed: if joint.is.turns() {
            speed.to_radians()
        } else {
            speed
        },
        strength,
    });
    let limits = joint.limits.map(|[low, high]| (low, high));
    let turned = limits.map(|(low, high)| (low.to_radians(), high.to_radians()));
    match joint.is {
        Is::Ball => rows::Hold::Ball {
            swings: solid.swings.map(f32::to_radians),
            twists: turned,
            stiff: solid.stiff,
        },
        Is::Pin => rows::Hold::Hinge {
            limits: turned,
            motor,
            spring: spring.map(|s| (s, joint.rest.to_radians())),
        },
        Is::Rod | Is::Rope | Is::Elastic => {
            let (least, most) = match (joint.is, limits) {
                (Is::Rod, _) => (held.long, held.long),
                (Is::Rope, Some((_, most))) => (0.0, most),
                (Is::Rope, None) => (0.0, held.long),
                (_, Some(limits)) => limits,
                (_, None) => (0.0, SIZES[1]),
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
            limits,
            motor,
            spring: spring.map(|s| (s, 0.0)),
        },
        Is::Weld => rows::Hold::Weld {
            gives: spring,
            turns: spring,
        },
        Is::Wheel => rows::Hold::Wheel {
            limits: Some(limits.unwrap_or(GIVES)),
            spring,
            motor,
            steers: solid.steers.to_radians(),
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

impl Bodies3 {
    /// The joint of `id` as the physics is to have it, joined as it stands if it
    /// wasn't yet: none for one that's off, or has nothing to hold.
    fn joint_of(&self, world: &mut World, id: EntityId) -> Option<KnownJoint3> {
        let joint = world.get(id)?.joint.as_deref()?.clone();
        if joint.off || joint_problem(&joint).is_some() {
            return None;
        }
        let solid = joint.solid.as_deref().cloned().unwrap_or_default();
        let (b, b_place) = self.body_under(world, id)?;
        if joint.to.is_some_and(|to| !world.lives(to)) {
            return None;
        }
        let other = joint.to.and_then(|to| self.body_under(world, to));
        if other.is_some_and(|(key, _)| key == b) {
            return None;
        }
        let own = world.place3(id)?;
        let at = own.point(solid.at);
        let up = Way::of(own.turn.back([0.0, 1.0, 0.0]));
        let lies = turn_of(&own.turn).then(ways_on(joint.is, solid.about, up));
        // What has no body is a place in the world, wherever it goes.
        let seen = joint.to.and_then(|to| world.place3(to));
        let held = match solid.held {
            Some(held) => held,
            None => {
                let there = match (solid.there, &seen, joint.is.has_length()) {
                    (Some(there), Some(seen), _) => seen.point(there),
                    (Some(there), None, _) => there,
                    // One with a length goes to the other's place.
                    (None, Some(seen), true) => seen.at,
                    (None, None, true) => along(at, [0.0, 1.0, 0.0], 2.0),
                    (None, _, false) => at,
                };
                let on = |p: V3, place: &Place3| place.into_own(p);
                let held = Held3 {
                    there: other.as_ref().map_or(there, |(_, place)| on(there, place)),
                    lay: {
                        let turn = other.as_ref().map(|(_, place)| turn_of(&place.turn));
                        let lay = turn.map_or(lies, |turn| lies.seen_from(turn));
                        [lay.v.x, lay.v.y, lay.v.z, lay.w]
                    },
                    long: length(along(there, at, -1.0)).max(0.01),
                    turned: 0.0,
                };
                if let Some(kept) = world.state_mut(id).and_then(|e| e.joint.as_mut()) {
                    kept.solid.get_or_insert_default().held = Some(held);
                }
                held
            }
        };
        let [x, y, z, w] = held.lay;
        let turn_a = Turn {
            v: Way::of([x, y, z]),
            w,
        }
        .tidied();
        let at_a = match (other, &seen, solid.there) {
            // It follows what it's held by.
            (None, Some(seen), Some(there)) => seen.point(there),
            (None, Some(seen), None) if joint.is.has_length() => seen.at,
            _ => held.there,
        };
        let made = rows::Joint {
            a: other.map(|(key, _)| key),
            b,
            at_a: Place::at(Way::of(at_a)),
            at_b: Way::of(b_place.into_own(at)),
            turn_a,
            turn_b: lies.seen_from(turn_of(&b_place.turn)),
            hold: rows_of(&joint, &solid, &held),
            meet: joint.meet,
            breaks_at: joint.breaks,
            breaks_twisted: None,
        };
        let told = Joint {
            solid: Some(Box::new(Solid {
                held: None,
                ..solid
            })),
            ..joint
        };
        Some(KnownJoint3 {
            told,
            two: (made.a, made.b),
            made,
        })
    }

    /// The body `id` is part of, and where that stands, its size left out.
    fn body_under(&self, world: &World, id: EntityId) -> Option<(Key, Place3)> {
        let key = self.key_under(world, id)?;
        let state = self.space().state(key)?;
        let place = Place3 {
            at: state.place.near().three(),
            turn: Turn3(state.turn.table().ways.map(Way::three)),
            size: 1.0,
        };
        Some((key, place))
    }

    /// Tells the physics about the joints that what's in `slots` has to do with,
    /// or about every one.
    pub(crate) fn follow_joints(&mut self, world: &mut World, slots: Option<&BTreeSet<u32>>) {
        let which: BTreeSet<EntityId> = match slots {
            None => world.having(Kind::Joint).into_iter().collect(),
            Some(slots) => {
                let watching = slots.iter().filter_map(|s| self.watching.get(s));
                let known = watching.flatten().copied();
                let new = slots.iter().filter_map(|s| world.at_slot(*s as usize));
                let has = |id: &EntityId| world.get(*id).is_some_and(|e| e.joint.is_some());
                known.chain(new.filter(has)).collect()
            }
        };
        for id in which {
            if self.is_as_told(world, id) {
                continue;
            }
            for slot in watched(world, id) {
                self.watching.entry(slot).or_default().insert(id);
            }
            let had = |world: &World| {
                let joint = world.get(id)?.joint.as_deref()?;
                joint.solid.as_deref()?.held
            };
            let was_held = had(world).is_some();
            let wanted = self.joint_of(world, id);
            let key = key_of(id);
            let Some(wanted) = wanted else {
                if self.joints.remove(&id).is_some() {
                    self.space_mut().take_joint(key);
                }
                continue;
            };
            let known = self.joints.get(&id);
            let is_there = self.space().joint(key).is_some();
            let same = known.filter(|k| k.two == wanted.two && k.told.meet == wanted.told.meet);
            if was_held && is_there && same.is_some() {
                // One joined anew hasn't turned yet, nor is it pulled.
                let made = wanted.made.clone();
                self.space_mut().change_joint(key, |joint| *joint = made);
                self.joints.insert(id, wanted);
                continue;
            }
            let turned = had(world).map_or(0.0, |held| held.turned);
            if self.space_mut().put_joint(key, wanted.made.clone()) {
                self.space_mut().recall_joint(key, turned);
                self.joints.insert(id, wanted);
            } else {
                self.joints.remove(&id);
            }
        }
    }

    /// Whether the physics has the joint of `id` as it is: only its bodies have
    /// moved.
    fn is_as_told(&self, world: &World, id: EntityId) -> bool {
        let joint = world.get(id).and_then(|e| e.joint.as_deref());
        let Some((known, joint)) = self.joints.get(&id).zip(joint) else {
            return false;
        };
        let to = joint.to.map(|to| self.key_under(world, to));
        // Held by something with no body, it follows it; and a part of a body may
        // have been moved on it.
        if to == Some(None) || self.name_of(known.two.1) != Some(id) {
            return false;
        }
        let bare = |joint: &Joint| {
            let solid = joint.solid.as_deref().cloned().unwrap_or_default();
            (
                Solid {
                    held: None,
                    ..solid
                },
                joint.settings(),
                joint.to,
            )
        };
        let held = joint.solid.as_deref().is_some_and(|s| s.held.is_some());
        held && self.space().joint(key_of(id)).is_some()
            && (to.flatten(), self.key_under(world, id)) == (known.two.0, Some(known.two.1))
            && bare(joint) == bare(&known.told)
    }

    /// After a step: how far each joint has turned written down, and those in
    /// `broke` let go, which are given back.
    pub(crate) fn write_joints(
        &mut self,
        world: &mut World,
        broke: &[rows::JointKey],
    ) -> Vec<EntityId> {
        for (id, known) in &self.joints {
            let up = [known.two.0, Some(known.two.1)];
            let up = up.into_iter().flatten();
            let space = self.space();
            if !up.filter_map(|key| space.state(key)).any(|s| s.awake) {
                continue;
            }
            let now = space.joint_now(key_of(*id));
            let held = world
                .state_mut(*id)
                .and_then(|e| e.joint.as_mut()?.solid.as_mut()?.held.as_mut());
            if let Some((now, held)) = now.zip(held) {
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
                joint.let_go();
                let_go.push(id);
            }
        }
        let_go
    }
}

/// What the joint of `id` depends on: it, what it's joined to, and their
/// parents.
fn watched(world: &World, id: EntityId) -> Vec<u32> {
    let to = world.get(id).and_then(|e| e.joint.as_ref()?.to);
    let mut slots = Vec::new();
    for start in [Some(id), to].into_iter().flatten() {
        let mut at = Some(start);
        while let Some(up) = at {
            slots.push(up.slot() as u32);
            at = world.get(up).and_then(|e| e.parent());
        }
    }
    slots
}

impl World {
    /// Where the joint of `id` in a 3D level has its two ends, its other's
    /// first, and the way it turns about or goes along: as it's set, before the
    /// game has joined it.
    pub fn joint_ends3(&self, id: EntityId) -> Option<([V3; 2], V3)> {
        let joint = self.get(id)?.joint.as_deref()?;
        let solid = joint.solid.as_deref().cloned().unwrap_or_default();
        let own = self.place3(id)?;
        let at = own.point(solid.at);
        let seen = joint.to.and_then(|to| self.place3(to));
        let bodies = self.bodies3.get();
        let now = bodies.and_then(|b| b.space().joint_ends(key_of(id)));
        let there = match (now, solid.there, &seen) {
            (Some((there, _)), ..) => there.near().three(),
            (None, Some(there), Some(seen)) => seen.point(there),
            (None, Some(there), None) => there,
            (None, None, Some(seen)) if joint.is.has_length() => seen.at,
            (None, None, None) if joint.is.has_length() => along(at, [0.0, 1.0, 0.0], 2.0),
            _ => at,
        };
        let way = own.turn.turn(solid.about.way().three());
        Some(([there, at], way))
    }

    /// How the joint of `id` in a 3D level is now, while it holds something.
    pub(crate) fn joint_now3(&self, id: EntityId) -> Option<rows::JointNow> {
        self.get(id)?.joint.as_deref().filter(|j| !j.off)?;
        self.bodies3.get()?.space().joint_now(key_of(id))
    }
}

#[cfg(test)]
#[path = "joints3_tests.rs"]
mod tests;
