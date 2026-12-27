//! Holding things in a 3D level: carried, tossed, or pulled to a place for a
//! tick, as in 2D (`carrying.rs`), with places and turns of three numbers; and
//! who goes through whom.

use crate::bodies3::{Bodies3, turn_of};
use crate::carrying::Hold;
use crate::in3d::{Place3, Turn3, V3, along, length};
use crate::world::{EntityId, World};
use physics3d::body::Key;
use physics3d::joints as rows;
use physics3d::maths::{Place, Turn, V3 as Way};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The hardest what's held is pulled, for each tonne of it: eight times what
/// gravity pulls.
const PULLS: f32 = 160.0;
/// How far behind what's carried may be before it's let go of, in metres.
const FARTHEST: f32 = 1.5;
/// How hard gravity pulls a tonne, to tell what's heavy to carry by.
const HEAVY: f32 = 20.0;

/// How one body is held in 3D.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hold3 {
    /// Where it's pulled to, from who carries it or in the world.
    pub(crate) at: V3,
    /// Where it's held, from its own place: none for its middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) on: Option<V3>,
    /// How it's turned as who carries it sees it.
    pub(crate) turn: [f32; 4],
}

impl Hold3 {
    /// Whether it's made of numbers.
    pub(crate) fn is_fine(&self) -> bool {
        let on = self.on.unwrap_or_default();
        let mut all = self.at.iter().chain(&on).chain(&self.turn);
        all.all(|v| v.is_finite())
    }
}

/// `turn` as four numbers.
fn four(turn: Turn) -> [f32; 4] {
    [turn.v.x, turn.v.y, turn.v.z, turn.w]
}

fn turn_from([x, y, z, w]: [f32; 4]) -> Turn {
    Turn {
        v: Way::of([x, y, z]),
        w,
    }
    .tidied()
}

/// What the physics calls the hold on `id`: beside its own joint's number.
fn key_of(id: EntityId) -> rows::JointKey {
    id.to_bits() | 1 << 63
}

impl World {
    /// Has `by` carry `what` in a 3D level, its middle held at `at` from who
    /// carries it, letting go of what they carried: or why it can't.
    pub fn carry3(&mut self, by: EntityId, what: EntityId, at: V3) -> Result<(), String> {
        let turned = |id| {
            let place = self.place3(id);
            place.map_or(Turn::NONE, |place| turn_of(&place.turn))
        };
        let hold = Hold {
            by: Some(by),
            at: [0.0; 2],
            on: [0.0; 2],
            angle: 0.0,
            reached: false,
            solid: Some(Hold3 {
                at,
                on: None,
                turn: four(turned(what).seen_from(turned(by))),
            }),
        };
        self.carry_as(by, what, hold)
    }

    /// Pulls the body of `id` to `to` in the world for the next tick, by the
    /// place `on` it, or its middle: whether it has one that falls.
    pub fn pull_to3(&mut self, id: EntityId, to: V3, on: Option<V3>) -> bool {
        if !self.has_loose_body(id) {
            return false;
        }
        if self.carrier_of(id).is_none() {
            let hold = Hold {
                by: None,
                at: [0.0; 2],
                on: [0.0; 2],
                angle: 0.0,
                reached: false,
                solid: Some(Hold3 {
                    at: to,
                    on,
                    turn: four(Turn::NONE),
                }),
            };
            self.holds.held.insert(id, hold);
            self.note_holds();
        }
        true
    }
}

impl Bodies3 {
    /// Tells the physics who goes through whom, as one carries the other or
    /// game code said so.
    pub(crate) fn follow_apart(&mut self, world: &World) {
        let holds = &world.holds;
        if world.never.is_empty()
            && holds.held.is_empty()
            && holds.leaving.is_empty()
            && self.apart.is_empty()
        {
            return;
        }
        let carried = holds.held.iter().filter_map(|(a, h)| Some((*a, h.by?)));
        let pairs = world.never.iter().chain(&holds.leaving).copied();
        let mut wanted: BTreeMap<EntityId, Vec<Key>> = BTreeMap::new();
        for id in &self.apart {
            wanted.insert(*id, Vec::new());
        }
        self.apart.clear();
        for (a, b) in pairs.chain(carried) {
            let [a, b] = [a, b].map(|id| Self::owner(world, id));
            let keys = [a, b].map(|id| self.key_as_owner(id));
            if let [Some(key_a), Some(key_b)] = keys
                && a != b
            {
                wanted.entry(a).or_default().push(key_b);
                wanted.entry(b).or_default().push(key_a);
                self.apart.extend([a, b]);
            }
        }
        for (id, mut never) in wanted {
            never.sort_unstable();
            never.dedup();
            let Some(key) = self.key_as_owner(id) else {
                continue;
            };
            let made = self.space().made(key);
            if made.is_some_and(|made| made.never != never) {
                self.space_mut().remake(key, |body| body.never = never);
            }
        }
    }

    /// Tells the physics what's held, and where to, before a step.
    pub(crate) fn follow_holds(&mut self, world: &mut World) {
        let is_gone = |(id, h): &(&EntityId, &Hold)| {
            !world.lives(**id) || h.by.is_some_and(|by| !world.lives(by))
        };
        let gone: Vec<EntityId> = (world.holds.held.iter().filter(is_gone))
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            world.holds.held.remove(&id);
        }
        let held = &world.holds.held;
        let pulled = std::mem::take(&mut self.pulled);
        for id in pulled {
            if held.contains_key(&id) {
                self.pulled.insert(id);
            } else {
                self.space_mut().take_joint(key_of(id));
            }
        }
        for (id, hold) in held {
            let key = key_of(*id);
            let Some(made) = self.hold_of(world, *id, hold) else {
                self.space_mut().take_joint(key);
                self.pulled.remove(id);
                continue;
            };
            match self.space().joint(key).map(|j| (j.a, j.b)) {
                Some(two) if two == (made.a, made.b) => {
                    if self.space().joint(key) != Some(&made) {
                        self.space_mut().change_joint(key, |joint| *joint = made);
                    }
                }
                _ => {
                    if self.space_mut().put_joint(key, made) {
                        self.pulled.insert(*id);
                    }
                }
            }
        }
    }

    /// `hold` on the body of `id`, as the physics has it.
    fn hold_of(&self, world: &World, id: EntityId, hold: &Hold) -> Option<rows::Joint> {
        let solid = hold.solid?;
        let b = self.key_of(id)?;
        let state = self.space().state(b)?;
        let by = match hold.by {
            Some(by) => Some((world.place3(by)?, self.key_under(world, by))),
            None => None,
        };
        let to = by.map_or(solid.at, |(place, _)| place.point(solid.at));
        // As a loose carrier's body sees it, so the two pull on each other.
        let a = by.and_then(|(_, key)| key);
        let a_place = a.and_then(|key| self.space().state(key));
        let a_place = a_place.map(|state| Place3 {
            at: state.place.near().three(),
            turn: Turn3(state.turn.table().ways.map(Way::three)),
            size: 1.0,
        });
        let at_a = a_place.map_or(to, |place| place.into_own(to));
        let turned = by.map_or(Turn::NONE, |(place, _)| {
            turn_of(&place.turn).then(turn_from(solid.turn))
        });
        let turn_a = a_place.map_or(turned, |place| turned.seen_from(turn_of(&place.turn)));
        let at_b = match solid.on {
            Some(on) => on.map(|v| v * world.place3(id).map_or(1.0, |place| place.size)),
            None => state
                .turn
                .undone()
                .turn(state.middle.seen_from(state.place))
                .three(),
        };
        let strength = state.weight * PULLS;
        // More than its carrier can push hangs and drags behind.
        let hertz = hold.by.map_or(6.0, |by| {
            let character = world.in3d(by).and_then(|is| is.character.as_deref());
            let pushes = character.map_or(f32::MAX, |c| c.pushes * HEAVY);
            let weighs = state.weight.max(1.0e-4) * HEAVY;
            12.0 * (pushes / weighs).sqrt().clamp(0.25, 1.0)
        });
        Some(rows::Joint {
            a,
            b,
            at_a: Place::at(Way::of(at_a)),
            at_b: Way::of(at_b),
            turn_a,
            turn_b: Turn::NONE,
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
            let middle = self.key_of(what).and_then(|key| self.space().state(key));
            let far = middle.zip(hold.by.and_then(|by| world.place3(by)));
            let far = far.zip(hold.solid).map(|((state, by), solid)| {
                let to = by.point(solid.at);
                length(along(state.middle.near().three(), to, -1.0))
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
        world.holds.leaving.retain(|(a, b)| {
            let bounds = |id| self.space().bounds(self.key_of(id)?);
            let two = bounds(*a).zip(bounds(*b));
            two.is_some_and(|(a, b)| a.grown(0.02).meets(&b))
        });
        dropped
    }
}

#[cfg(test)]
#[path = "carrying3_tests.rs"]
mod tests;
