//! An entity's Trace: a line, or something as wide as a ball, from its place
//! to a point beside it, always saying what's first in its way. It moves,
//! turns, grows and mirrors with its entity.

use crate::asking::{Asked, Looking};
use crate::colliders::{BIGGEST, FIRST_LAYER};
use crate::rays::Hit;
use crate::world::{EntityId, Transform, World};
use serde::{Deserialize, Serialize};

/// A Trace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    /// Where it starts, from the entity's place.
    #[serde(default, with = "crate::short")]
    pub from: [f32; 2],
    /// Where it ends, from the entity's place.
    #[serde(with = "crate::short")]
    pub to: [f32; 2],
    /// How far it reaches to each side: 0 is a line.
    #[serde(default, with = "crate::short")]
    pub reach: f32,
    /// The layers it meets, one bit each.
    #[serde(with = "crate::short::layers")]
    pub layers: u16,
    /// Whether it meets zones too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub zones: bool,
    /// Whether it's switched off, and meets nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

impl Default for Trace {
    fn default() -> Self {
        Self {
            from: [0.0, 0.5],
            to: [3.0, 0.5],
            reach: 0.0,
            layers: FIRST_LAYER,
            zones: false,
            off: false,
        }
    }
}

/// Why `trace` can't be used as it is, if it can't.
pub fn trace_problem(trace: &Trace) -> Option<String> {
    let numbers = [trace.from, trace.to].concat();
    let fine = numbers.iter().all(|v| v.is_finite() && v.abs() <= BIGGEST)
        && (0.0..=BIGGEST).contains(&trace.reach);
    (!fine).then(|| format!("its numbers go up to {BIGGEST} units"))
}

impl Trace {
    /// Where it goes in the world, with its entity at `placed`: from, to, and
    /// how far it reaches to each side.
    pub fn placed(&self, placed: &Transform) -> ([f32; 2], [f32; 2], f32) {
        let at = |p: [f32; 2]| placed.then(&Transform::at(p)).position;
        (at(self.from), at(self.to), self.reach * placed.scale.abs())
    }
}

impl World {
    /// What the Trace of `id` meets first now: nothing without one, or with
    /// it off.
    pub fn traced(&mut self, id: EntityId, per_unit: f32) -> Option<Hit> {
        let trace = self.get(id)?.trace.as_deref().filter(|t| !t.off)?.clone();
        let (from, to, reach) = trace.placed(&self.world_transform(id)?);
        let looking = Looking {
            layers: trace.layers,
            caster: Some(id),
            zones: trace.zones,
            ..Looking::default()
        };
        let by = [to[0] - from[0], to[1] - from[1]];
        let hits = self.sweep_all(&Asked::Circle(from, reach), by, &looking, per_unit);
        hits.into_iter().next()
    }
}

#[cfg(test)]
#[path = "traces_tests.rs"]
mod tests;
