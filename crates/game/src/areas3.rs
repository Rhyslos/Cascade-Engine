//! Areas in a 3D level: rooms that do something to the bodies in them. Water,
//! wind, a gravity of their own, a pull to their middle, and thick air.
//! Cascade's own 3D physics does it (`bodies3.rs`).

use crate::areas::{HARDEST, MOST, What};
use crate::in3d::{Place3, SIZES, V3};
use physics3d::areas::{Gravity, Pull, Room, Thick, Water, Wind};
use physics3d::forces::Force;
use physics3d::maths::{Place, V3 as Way, v3};
use serde::{Deserialize, Serialize};

/// An area: a room standing on its entity's place, and what it does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Area3 {
    /// What it does.
    pub does: What,
    /// How wide, high and deep it is, at the entity's size 1.
    #[serde(with = "crate::short")]
    pub size: V3,
    /// How fast the wind or the water goes, or how gravity pulls: turning with
    /// its entity.
    #[serde(with = "crate::short", skip_serializing_if = "is_none")]
    pub way: V3,
    /// How strong the wind is, how hard it pulls (under 0, pushes), how quickly
    /// things slow down, or how thick the water is.
    #[serde(with = "crate::short")]
    pub strength: f32,
    /// How hard a pull takes things round its middle, to the right seen from
    /// above.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub round: f32,
    /// How far from its middle a pull has faded to nothing: 0 never fades.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub reach: f32,
    /// Its gravity is on top of the world's, not in place of it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub adds: bool,
    /// What a cubic metre of the water weighs, in tonnes: what weighs less
    /// floats.
    #[serde(with = "crate::short")]
    pub heavy: f32,
    /// The water's colour.
    #[serde(with = "crate::short")]
    pub colour: [f32; 3],
    /// Switched off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

fn is_none(v: &V3) -> bool {
    *v == [0.0; 3]
}

fn is_nothing(v: &f32) -> bool {
    *v == 0.0
}

impl Default for Area3 {
    fn default() -> Self {
        Self::new(What::Water)
    }
}

impl Area3 {
    /// One that does `does`, set as it's usually wanted.
    pub fn new(does: What) -> Self {
        Self {
            does,
            size: match does {
                What::Water => [10.0, 3.0, 10.0],
                _ => [6.0, 6.0, 6.0],
            },
            way: match does {
                What::Wind => [0.0, 0.0, 10.0],
                What::Gravity => [0.0, 5.0, 0.0],
                _ => [0.0; 3],
            },
            strength: match does {
                What::Wind | What::Water => 1.0,
                What::Pull => 30.0,
                What::Slow => 3.0,
                What::Gravity => 0.0,
            },
            round: 0.0,
            reach: 0.0,
            adds: false,
            heavy: 1.0,
            colour: [0.16, 0.42, 0.55],
            off: false,
        }
    }

    /// What it does to bodies, standing at `place`: nothing when it's off.
    pub(crate) fn force(&self, place: &Place3) -> Option<Box<dyn Force>> {
        if self.off {
            return None;
        }
        let [w, h, d] = self.size.map(|s| s * place.size);
        let middle = Place::at(Way::of(place.point([0.0, 0.5 * self.size[1], 0.0])));
        let half = v3(w, h, d) * 0.5;
        let turn = crate::bodies3::turn_of(&place.turn);
        let room = Room::Box {
            at: middle,
            turn,
            half,
        };
        let way = Way::of(place.turn.turn(self.way));
        Some(match self.does {
            What::Wind => Box::new(Wind {
                room,
                goes: way,
                strength: self.strength,
            }),
            What::Gravity => Box::new(Gravity {
                room,
                pull: way,
                instead: !self.adds,
            }),
            What::Pull => Box::new(Pull {
                room,
                to: middle,
                strength: self.strength,
                round: Way::of(place.turn.turn([0.0, -self.round, 0.0])),
                fades: self.reach * place.size,
            }),
            What::Slow => Box::new(Thick {
                room,
                slows: self.strength,
                spin_slows: self.strength,
            }),
            What::Water => Box::new(Water {
                heavy: self.heavy,
                current: way,
                thick: self.strength,
                ..Water::new(room, f64::from(place.at[1] + h))
            }),
        })
    }
}

/// Why `area` can't be used as it is, if it can't.
pub fn area3_problem(area: &Area3) -> Option<String> {
    let within = |v: f32, most: f32| v.is_finite() && v.abs() <= most;
    if !area.size.iter().all(|s| (SIZES[0]..=SIZES[1]).contains(s)) {
        return Some(format!(
            "it measures from {} to {} metres each way",
            SIZES[0], SIZES[1]
        ));
    }
    let hard = area.way.iter().chain([&area.strength, &area.round]);
    if !hard.into_iter().all(|v| within(*v, HARDEST)) {
        return Some(format!("its strength can be {HARDEST} at most"));
    }
    if !(within(area.heavy, MOST) && area.heavy >= 0.0) {
        return Some(format!("its water weighs from 0 to {MOST}"));
    }
    if !(within(area.reach, SIZES[1]) && area.reach >= 0.0) {
        return Some("it fades too far off".to_string());
    }
    let colours = area.colour.iter().all(|c| (0.0..=1.0).contains(c));
    (!colours).then(|| "its colour is three shares from 0 to 1".to_string())
}

#[cfg(test)]
#[path = "areas3_tests.rs"]
mod tests;
