//! Holding things: one entity carrying another's body, tossing it, and a
//! body pulled to a place for a tick, as the mouse drags one. What's held is
//! pulled to where it's held no harder than it takes, so a wall stops it; it
//! and who holds it pass through each other until they're apart.

use crate::bodies::Bodies;
use crate::body::Moves;
use crate::carrying3::Hold3;
use crate::joints::{from, on_body};
use crate::walkers::PUSHES;
use crate::world::{EntityId, World, length};
use physics::joints as rows;
use physics::maths::{Place, V2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The hardest what's held is pulled, for each unit of its weight: eight
/// times what gravity pulls.
const PULLS: f32 = 400.0;
/// How far behind what's carried may be before it's let go of, in units.
pub const FARTHEST: f32 = 2.5;

/// How one body is held.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Hold {
    /// Who carries it: none for a place in the world.
    #[serde(skip)]
    pub(crate) by: Option<EntityId>,
    /// Where it's pulled to, from who carries it or in the world.
    pub(crate) at: [f32; 2],
    /// Where it's held, from its own place.
    pub(crate) on: [f32; 2],
    /// How it's turned as who carries it sees it, for one that's carried.
    pub(crate) angle: f32,
    /// It's been where it's held: left behind after that, it's let go of.
    pub(crate) reached: bool,
    /// How it's held in a 3D level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) solid: Option<Hold3>,
}

/// Everything held.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Holds {
    /// What's held, by what it is.
    pub(crate) held: BTreeMap<EntityId, Hold>,
    /// Let go of but still in each other, the lower first: they don't meet
    /// until they're apart.
    pub(crate) leaving: BTreeSet<(EntityId, EntityId)>,
}

impl Holds {
    /// Whether `a` and `b` pass through each other, as one holds the other or
    /// lately did.
    pub(crate) fn apart(&self, a: EntityId, b: EntityId) -> bool {
        let holds = |a, b| self.held.get(&a).is_some_and(|h| h.by == Some(b));
        holds(a, b) || holds(b, a) || self.leaving.contains(&(a.min(b), a.max(b)))
    }

    /// Those that pass through `id`.
    pub(crate) fn passing(&self, id: EntityId) -> impl Iterator<Item = EntityId> + '_ {
        let own = self.held.get(&id).and_then(|h| h.by);
        let carried = self.held.iter().filter(move |(_, h)| h.by == Some(id));
        let leaving = self.leaving.iter().filter_map(move |(a, b)| match () {
            () if *a == id => Some(*b),
            () if *b == id => Some(*a),
            () => None,
        });
        own.into_iter()
            .chain(carried.map(|(what, _)| *what))
            .chain(leaving)
    }
}

/// What the physics calls the hold on `id`: beside its own joint's number.
fn key_of(id: EntityId) -> rows::JointKey {
    id.to_bits() | 1 << 63
}

impl World {
    /// What `id` carries.
    pub fn carried_by(&self, id: EntityId) -> Option<EntityId> {
        let mut held = self.holds.held.iter();
        held.find(|(_, h)| h.by == Some(id)).map(|(what, _)| *what)
    }

    /// Who carries `id`.
    pub fn carrier_of(&self, id: EntityId) -> Option<EntityId> {
        self.holds.held.get(&id)?.by
    }

    /// Tells the physics and the recorder that who passes through whom
    /// changed.
    fn holds_changed(&mut self, ids: [EntityId; 2]) {
        for id in ids {
            self.bodies.mark(id.slot() as u32);
            self.recording.mark(id.slot() as u32);
        }
        self.note_holds();
    }

    /// Has `by` carry `what`, held at `at` from its own place, letting go of
    /// what it carried: or why it can't.
    pub fn carry(&mut self, by: EntityId, what: EntityId, at: [f32; 2]) -> Result<(), String> {
        let turned = |id| self.world_transform(id).map_or(0.0, |t| t.rotation);
        let hold = Hold {
            by: Some(by),
            at,
            on: [0.0, 0.0],
            angle: turned(what) - turned(by),
            reached: false,
            solid: None,
        };
        self.carry_as(by, what, hold)
    }

    /// Whether the body of `id` is one that falls.
    pub(crate) fn has_loose_body(&self, id: EntityId) -> bool {
        self.get(id).is_some_and(|e| match e.in3d.as_deref() {
            Some(is) => is.body.as_ref().is_some_and(|b| b.moves == Moves::Falls),
            None => e.body.as_deref().is_some_and(crate::body::Body::is_loose),
        })
    }

    /// Has `by` carry `what` as `hold` says.
    pub(crate) fn carry_as(
        &mut self,
        by: EntityId,
        what: EntityId,
        hold: Hold,
    ) -> Result<(), String> {
        let name = |id: EntityId| self.get(id).map_or("It", |e| e.name.as_str());
        if by == what {
            return Err(format!("{} can't carry itself", name(by)));
        }
        if !self.has_loose_body(what) {
            return Err(format!(
                "{} can't be carried, as it has no body that falls: give it one with + Component › Body",
                name(what)
            ));
        }
        if self.carrier_of(by) == Some(what) {
            return Err(format!("{} is carried by {}", name(by), name(what)));
        }
        if self.carrier_of(what) == Some(by) {
            if let Some(held) = self.holds.held.get_mut(&what) {
                held.at = hold.at;
                if let (Some(held), Some(hold)) = (&mut held.solid, hold.solid) {
                    held.at = hold.at;
                }
            }
            self.note_holds();
            return Ok(());
        }
        if let Some(before) = self.carried_by(by) {
            self.drop_held(before);
        }
        self.drop_held(what);
        self.holds.held.insert(what, hold);
        self.holds_changed([by, what]);
        Ok(())
    }

    /// Lets go of `what`, if it's held: it goes on as fast as it was.
    pub fn drop_held(&mut self, what: EntityId) -> bool {
        let Some(hold) = self.holds.held.remove(&what) else {
            return false;
        };
        if let Some(by) = hold.by {
            self.holds.leaving.insert((by.min(what), by.max(what)));
            self.holds_changed([by, what]);
        }
        true
    }

    /// Has `id` let go of whatever it carries and holds on to, and be let go
    /// of: it's elsewhere now.
    pub(crate) fn let_all_go(&mut self, id: EntityId) {
        if let Some(what) = self.carried_by(id) {
            self.drop_held(what);
        }
        self.drop_held(id);
        self.feet.remove(&id);
    }

    /// Pulls the body of `id` to `to` in the world for the next tick, by the
    /// place `on` it: whether it has one that falls.
    pub fn pull_to(&mut self, id: EntityId, to: [f32; 2], on: [f32; 2]) -> bool {
        if !self.has_loose_body(id) {
            return false;
        }
        if self.carrier_of(id).is_none() {
            let hold = Hold {
                by: None,
                at: to,
                on,
                angle: 0.0,
                reached: false,
                solid: None,
            };
            self.holds.held.insert(id, hold);
            self.note_holds();
        }
        true
    }
}

impl Bodies {
    /// Tells the physics what's held, and where to, before a step.
    pub(crate) fn follow_holds(&mut self, world: &mut World) {
        let gone: Vec<EntityId> = (world.holds.held.iter())
            .filter(|(id, h)| !world.lives(**id) || h.by.is_some_and(|by| !world.lives(by)))
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            world.holds.held.remove(&id);
        }
        let held = std::mem::take(&mut world.holds.held);
        self.pulled.retain(|id| {
            let stays = held.contains_key(id);
            if !stays {
                self.space.take_joint(key_of(*id));
            }
            stays
        });
        for (id, hold) in &held {
            let key = key_of(*id);
            let Some(made) = self.hold_of(world, *id, hold) else {
                self.space.take_joint(key);
                self.pulled.remove(id);
                continue;
            };
            let same = self.space.joint(key).map(|j| (j.a, j.b)) == Some((made.a, made.b));
            if same {
                if self.space.joint(key) != Some(&made) {
                    self.space.change_joint(key, |joint| *joint = made);
                }
            } else if self.space.put_joint(key, made) {
                self.pulled.insert(*id);
            }
        }
        world.holds.held = held;
    }

    /// `hold` on the body of `id`, as the physics has it.
    fn hold_of(&self, world: &World, id: EntityId, hold: &Hold) -> Option<rows::Joint> {
        let known = self.known.get(&id)?;
        let state = self.space.state(known.key)?;
        let by = hold.by.and_then(|by| self.joined(world, by));
        let at_a = match (hold.by, by) {
            (Some(by), Some((owner, _))) => Place::from(on_body(world, by, owner, hold.at)?),
            (Some(by), None) => Place::from(from(&world.world_transform(by)?, hold.at)),
            (None, _) => Place::from(hold.at),
        };
        let strength = state.weight * PULLS;
        // More than its carrier can push hangs and drags behind.
        let hertz = hold.by.map_or(6.0, |by| {
            let character = world.get(by).and_then(|e| e.character.as_deref());
            let pushes = character.map_or(PUSHES, |c| c.pushes);
            12.0 * (pushes / state.weight.max(0.01)).sqrt().clamp(0.25, 1.0)
        });
        Some(rows::Joint {
            a: by.map(|(_, key)| key),
            b: known.key,
            at_a,
            at_b: V2::from(on_body(world, id, id, hold.on)?),
            angle: match by {
                // As it was turned to who carries it, upright with them.
                Some((_, key)) => {
                    hold.angle + world.world_transform(hold.by?)?.rotation - self.turned(key)?
                }
                None => hold.angle,
            },
            hold: rows::Hold::Pull {
                spring: rows::Spring {
                    hertz,
                    damping: 1.0,
                },
                strength,
                twist: if hold.by.is_some() { strength } else { 0.0 },
            },
            meet: hold.by.is_none(),
            breaks_at: None,
            breaks_twisted: None,
        })
    }

    /// How the body `key` is turned.
    fn turned(&self, key: physics::body::Key) -> Option<f32> {
        Some(self.space.state(key)?.turn.angle())
    }

    /// After a step: lets go of what was only pulled for the tick, and of
    /// what's been left behind, which is given back with who carried it; and
    /// has those that are apart by now meet again.
    pub(crate) fn write_holds(&mut self, world: &mut World) -> Vec<(EntityId, EntityId)> {
        world.holds.held.retain(|_, hold| hold.by.is_some());
        let mut dropped = Vec::new();
        let ids: Vec<EntityId> = world.holds.held.keys().copied().collect();
        for what in ids {
            let Some(hold) = world.holds.held.get(&what).copied() else {
                continue;
            };
            let place = |id| world.world_transform(id);
            let far = place(what).zip(hold.by.and_then(place)).map(|(what, by)| {
                let (at, to) = (what.position, from(&by, hold.at));
                length([at[0] - to[0], at[1] - to[1]])
            });
            let Some((by, far)) = hold.by.zip(far) else {
                continue;
            };
            if hold.reached && far > FARTHEST {
                dropped.push((by, what));
            } else if far < FARTHEST * 0.5
                && let Some(hold) = world.holds.held.get_mut(&what)
            {
                hold.reached = true;
            }
        }
        for (_, what) in &dropped {
            world.drop_held(*what);
        }
        let mut met = Vec::new();
        for (a, b) in &world.holds.leaving {
            let bounds = |id: &EntityId| self.space.bounds(self.known.get(id)?.key);
            let still = bounds(a)
                .zip(bounds(b))
                .is_some_and(|(a, b)| a.grown(0.02).meets(&b));
            if !still {
                met.push((*a, *b));
            }
        }
        for (a, b) in met {
            world.holds.leaving.remove(&(a, b));
            for id in [a, b] {
                self.changed.insert(id.slot() as u32);
            }
        }
        dropped
    }
}

#[cfg(test)]
#[path = "carrying_tests.rs"]
mod tests;
