//! What a line meets in a 3D level: the one from the camera through the mouse,
//! or, for a game that holds the mouse, through the middle of the picture; and
//! the one from an entity's Trace.

use crate::asking3::{Asked3, Hit3, Of3};
use crate::in3d::{SIZES, V3, along, length};
use crate::world::{EntityId, World};
use serde::{Deserialize, Serialize};

/// How far the mouse points, in metres.
pub const POINTS: f32 = 1000.0;

/// A Trace in 3D: a line, or something as wide as a ball, from its entity's
/// place to a point beside it, always saying what's first in its way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Trace3 {
    /// Where it starts, from the entity's place.
    #[serde(with = "crate::short")]
    pub from: V3,
    /// Where it ends, from the entity's place.
    #[serde(with = "crate::short")]
    pub to: V3,
    /// How far it reaches to each side: 0 is a line.
    #[serde(with = "crate::short")]
    pub reach: f32,
    /// The layers it meets, one bit each.
    #[serde(skip_serializing_if = "crate::solid3::is_first")]
    pub layers: u16,
    /// Switched off, it meets nothing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

impl Default for Trace3 {
    fn default() -> Self {
        Self {
            from: [0.0, 0.5, 0.0],
            to: [0.0, 0.5, 3.0],
            reach: 0.0,
            layers: 1,
            off: false,
        }
    }
}

/// Why `trace` can't be used as it is, if it can't.
pub fn trace3_problem(trace: &Trace3) -> Option<String> {
    let far = SIZES[1];
    let numbers = trace.from.iter().chain(&trace.to);
    let fine = numbers.clone().all(|v| v.abs() <= far) && (0.0..=far).contains(&trace.reach);
    (!fine).then(|| format!("a Trace's numbers go up to {far} metres"))
}

impl World {
    /// What the 3D Trace of `id` meets first now: nothing without one, or with
    /// it off.
    pub fn traced3(&mut self, id: EntityId) -> Option<Hit3> {
        let trace = self.in3d(id)?.trace.as_deref();
        let trace = trace.filter(|t| !t.off)?.clone();
        let place = self.place3(id)?;
        let of = Of3 {
            layers: u32::from(trace.layers),
            but: &[id],
        };
        let asked = if trace.reach > 0.0 {
            Asked3::Ball(trace.reach * place.size)
        } else {
            let all = self.shoot3(place.point(trace.from), place.point(trace.to), of);
            return all.into_iter().next();
        };
        self.sweep3(&asked, place.point(trace.from), place.point(trace.to), of)
    }

    /// Where the mouse at `at` on the game's picture points from, and which way:
    /// `at` from its middle, right and up, half its height being 1. None without
    /// a camera.
    pub fn points3(&self, at: [f32; 2]) -> Option<(V3, V3)> {
        let id = self.camera3()?;
        let place = self.place3(id)?;
        let angle = self.sees3(id)?;
        let half = physics::maths::sine_and_cosine(f64::from(angle).to_radians() / 2.0);
        let wide = (half.0 / half.1) as f32;
        let way = place.turn.turn([at[0] * wide, at[1] * wide, 1.0]);
        let long = length(way);
        Some((place.at, way.map(|v| v / long)))
    }

    /// The first solid thing the mouse at `at` on the game's picture points at,
    /// never who the camera goes round.
    pub fn pointed3(&mut self, at: [f32; 2]) -> Option<Hit3> {
        let (from, way) = self.points3(at)?;
        let whose = self.camera3().and_then(|id| self.get(id)?.parent());
        let but: Vec<EntityId> = whose.into_iter().collect();
        let all = self.shoot3(from, along(from, way, POINTS), but.as_slice());
        all.into_iter().next()
    }
}

#[cfg(test)]
#[path = "pointing3_tests.rs"]
mod tests;
