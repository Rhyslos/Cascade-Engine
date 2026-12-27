//! What makes something in a 3D level solid, and what makes it fall: its
//! Collider and its Body. Worked out by Cascade's own 3D physics
//! (`bodies3.rs`).

use crate::body::{FASTEST, HEAVIEST, MOST_GRAVITY, MOST_SLOWING, Moves};
use crate::in3d::{SIZES, V3};
use serde::{Deserialize, Serialize};

/// The least and the most a cubic metre of something weighs, where water is 1.
pub const HEAVY: [f32; 2] = [0.001, 1_000.0];
/// The most something grips.
pub const MOST_GRIP: f32 = 10.0;

/// A collider in 3D: the entity's shape is solid. With no Body on it or on
/// what it's in, it stands still.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Collider3 {
    /// The project's material it's made of, by name, whose numbers count
    /// instead of its own: empty for its own.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub material: String,
    /// How well it grips: 0 is ice, 1 rubber.
    #[serde(with = "crate::short")]
    pub grip: f32,
    /// How much of its speed something bounces off with: 0 none, 1 all.
    #[serde(with = "crate::short")]
    pub bounce: f32,
    /// How hard it is to roll on: 0 lets a ball roll for ever.
    #[serde(with = "crate::short")]
    pub rolls: f32,
    /// What a cubic metre of it weighs, in tonnes: water is 1.
    #[serde(with = "crate::short")]
    pub heavy: f32,
    /// How fast it carries what's on it along, its own right, up and forward,
    /// in metres a second: a conveyor.
    #[serde(with = "crate::short", skip_serializing_if = "is_none")]
    pub along: V3,
    /// Its own grip and bounce count, whatever it meets.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wins: bool,
    /// The layers it's on, one bit each (layer 1 is the lowest bit): two things
    /// meet only if they share a layer.
    #[serde(skip_serializing_if = "is_first")]
    pub layers: u16,
    /// The tags of what it never meets.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub never: Vec<String>,
    /// How many solids its model is cut into, at most: 1 is one wrapped round
    /// it all, and 0 as it looks, or wrapped round if it falls. None for as the
    /// model's own page says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pieces: Option<u8>,
    /// Switched off: as if it weren't there.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

/// The most solids a model's cut into.
pub const MOST_PIECES: u8 = physics3d::carving::MOST_PIECES as u8;

/// Whether `layers` is only the first, as made.
pub(crate) fn is_first(layers: &u16) -> bool {
    *layers == 1
}

impl Default for Collider3 {
    fn default() -> Self {
        Self {
            material: String::new(),
            grip: 0.6,
            bounce: 0.0,
            rolls: 0.05,
            heavy: 1.0,
            along: [0.0; 3],
            wins: false,
            layers: 1,
            never: Vec::new(),
            pieces: None,
            off: false,
        }
    }
}

/// [`Moves`] as its word in a level file.
mod word {
    use super::Moves;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub(super) fn serialize<S: Serializer>(moves: &Moves, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(moves.word())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Moves, D::Error> {
        let word = String::deserialize(from)?;
        Moves::named(&word).ok_or_else(|| {
            D::Error::custom(format!(
                "a body moves as falls, by hand or still, not {word}"
            ))
        })
    }
}

/// A body in 3D: its settings, and how it's moving while the game runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Body3 {
    /// How it moves.
    #[serde(with = "word")]
    pub moves: Moves,
    /// Its weight, in tonnes: none for what its shapes weigh.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub weight: Option<f32>,
    /// The most it pushes when code moves it, as the tonnes it could hold up:
    /// what's in its way can hold it up. None pushes as hard as it takes.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub strength: Option<f32>,
    /// Its share of the world's gravity: 0 floats, under 0 rises.
    #[serde(with = "crate::short")]
    pub gravity: f32,
    /// How quickly it slows down by itself: 1 loses about two thirds of its
    /// speed a second.
    #[serde(with = "crate::short")]
    pub slows: f32,
    /// How quickly it stops spinning by itself.
    #[serde(with = "crate::short")]
    pub spin_slows: f32,
    /// How fast it sets off as the level starts, in metres a second.
    #[serde(with = "crate::short", skip_serializing_if = "is_none")]
    pub sets_off: V3,
    /// Never moved along these axes of the world.
    #[serde(skip_serializing_if = "is_free")]
    pub locks: [bool; 3],
    /// Never turned about these.
    #[serde(skip_serializing_if = "is_free")]
    pub turn_locks: [bool; 3],
    /// It never skips past other moving things, however fast it goes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fast: bool,
    /// A push it's always given, right, up and forward: a rocket, a balloon.
    #[serde(with = "crate::short", skip_serializing_if = "is_none")]
    pub push: V3,
    /// A twist it's always given, about each axis.
    #[serde(with = "crate::short", skip_serializing_if = "is_none")]
    pub twist: V3,
    /// Its middle, from its place: none for its shapes' own.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub middle: Option<V3>,
    /// It never falls asleep, however still it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wakeful: bool,
    /// Switched off: as if it had no body, nor any collider.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// How it goes while the game runs: none before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub going: Option<Going3>,
}

/// How a body goes while the game runs.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Going3 {
    /// How fast it goes, in metres a second.
    pub moving: V3,
    /// How fast it spins about each axis, in radians a second.
    pub spinning: V3,
    /// It's asleep: still, until something wakes it.
    pub asleep: bool,
    /// Game code holds it still: it goes on as it was once it's let go.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub frozen: bool,
    /// Its number among all bodies, saved with it so a loaded game works them
    /// out in the same order: 0 before.
    #[serde(skip_serializing_if = "is_unborn")]
    pub born: u64,
}

fn is_unborn(born: &u64) -> bool {
    *born == 0
}

fn is_none(v: &V3) -> bool {
    *v == [0.0; 3]
}

fn is_free(locks: &[bool; 3]) -> bool {
    *locks == [false; 3]
}

impl Default for Body3 {
    fn default() -> Self {
        Self {
            moves: Moves::Falls,
            weight: None,
            strength: None,
            gravity: 1.0,
            slows: 0.0,
            spin_slows: 0.1,
            sets_off: [0.0; 3],
            locks: [false; 3],
            turn_locks: [false; 3],
            fast: false,
            push: [0.0; 3],
            twist: [0.0; 3],
            middle: None,
            wakeful: false,
            off: false,
            going: None,
        }
    }
}

/// Why a collider can't be used as it is, if it can't.
pub fn collider_problem(is: &Collider3) -> Option<String> {
    if !(0.0..=MOST_GRIP).contains(&is.grip) {
        return Some(format!("its grip is from 0 to {MOST_GRIP}"));
    }
    if !(0.0..=1.0).contains(&is.bounce) {
        return Some("its bounce is from 0 to 1".into());
    }
    if !(0.0..=1.0).contains(&is.rolls) {
        return Some("how hard it is to roll on is from 0 to 1".into());
    }
    if !is.along.iter().all(|v| v.abs() <= FASTEST) {
        return Some(format!(
            "it carries things along at up to {FASTEST} metres a second"
        ));
    }
    if !(HEAVY[0]..=HEAVY[1]).contains(&is.heavy) {
        return Some(format!(
            "a cubic metre of it weighs from {} to {}, where water is 1",
            HEAVY[0], HEAVY[1]
        ));
    }
    if is.pieces.is_some_and(|n| n > MOST_PIECES) {
        return Some(format!("its model is cut into up to {MOST_PIECES} pieces"));
    }
    None
}

/// Why a body can't be used as it is, if it can't.
pub fn body_problem(is: &Body3) -> Option<String> {
    let within = |v: f32, most: f32| v.is_finite() && v.abs() <= most;
    if is.weight.is_some_and(|w| !within(w, HEAVIEST) || w <= 0.0) {
        return Some(format!("its weight must be over 0 and at most {HEAVIEST}"));
    }
    if is
        .strength
        .is_some_and(|s| !within(s, HEAVIEST) || s <= 0.0)
    {
        return Some(format!(
            "what it pushes up to must be over 0 and at most {HEAVIEST}"
        ));
    }
    if !within(is.gravity, MOST_GRAVITY) {
        return Some(format!(
            "its share of gravity must be from -{MOST_GRAVITY} to {MOST_GRAVITY}"
        ));
    }
    if [is.slows, is.spin_slows]
        .iter()
        .any(|v| !(0.0..=MOST_SLOWING).contains(v))
    {
        return Some(format!("its slowing must be from 0 to {MOST_SLOWING}"));
    }
    if is
        .push
        .iter()
        .chain(&is.twist)
        .any(|v| !within(*v, HEAVIEST))
    {
        return Some(format!("its push must be at most {HEAVIEST}"));
    }
    if is
        .middle
        .is_some_and(|m| m.iter().any(|v| !within(*v, SIZES[1])))
    {
        return Some("its middle is too far from it".into());
    }
    if is.sets_off.iter().any(|v| !within(*v, FASTEST)) {
        return Some(format!("it sets off at up to {FASTEST} metres a second"));
    }
    let going = is.going.unwrap_or_default();
    if going
        .moving
        .iter()
        .chain(&going.spinning)
        .any(|v| !v.is_finite())
    {
        return Some("its speed must be a number".into());
    }
    None
}
