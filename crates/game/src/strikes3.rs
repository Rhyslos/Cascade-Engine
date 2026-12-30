//! What a model's animation strikes on the way: a blade's length from a bone,
//! swept from where it was a tick ago, so that a quick swing misses nothing.

use crate::animation_is::Own;
use crate::asking3::{Asked3, Of3};
use crate::in3d::{Known3, Place3, Turn3, V3, along, length};
use crate::world::{EntityId, World};
use models::{Rows, Skeleton};
use serde::{Deserialize, Serialize};

/// How far one may reach from its bone, in metres, and how thick it may be.
pub const FURTHEST: f32 = 100.0;
/// And at least.
pub const THINNEST: f32 = 0.005;
/// Where a swing is looked at between two ticks, at most.
const MOST_BETWEEN: usize = 8;
/// How far one reaches from a bone with nothing on it.
const REACHES: f32 = 0.3;

/// A spell of an animation in which something strikes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct StrikeAt {
    /// What code knows it as.
    pub name: String,
    /// From when, in seconds of its file.
    #[serde(with = "crate::short")]
    pub from: f32,
    /// Until when.
    #[serde(with = "crate::short")]
    pub to: f32,
    /// The bone it's on.
    pub bone: String,
    /// How far it reaches from there, along that bone's own ways, in metres.
    #[serde(with = "crate::short")]
    pub reach: V3,
    /// How thick it is from its middle, in metres.
    #[serde(with = "crate::short")]
    pub thick: f32,
    /// The layers it strikes, one bit each.
    pub layers: u16,
}

impl Default for StrikeAt {
    fn default() -> Self {
        Self {
            name: "Swing".into(),
            from: 0.0,
            to: 0.0,
            bone: String::new(),
            reach: [0.0; 3],
            thick: 0.1,
            layers: u16::MAX,
        }
    }
}

impl StrikeAt {
    /// Every number brought to one it can have.
    pub fn tidy(&mut self) {
        let fine = |v: f32, or: f32| if v.is_finite() { v } else { or };
        self.reach = self.reach.map(|v| fine(v, 0.0).clamp(-FURTHEST, FURTHEST));
        self.thick = fine(self.thick, 0.1).clamp(THINNEST, FURTHEST);
        self.from = fine(self.from, 0.0).max(0.0);
        self.to = fine(self.to, 0.0).max(self.from);
    }

    /// Where it starts and ends in the model, its bones being at `places`.
    pub fn ends(&self, skeleton: &Skeleton, places: &[Rows]) -> Option<[V3; 2]> {
        let bone = skeleton.bones.iter().position(|b| b.name == self.bone)?;
        let rows = places.get(bone)?;
        let from = rows.map(|row| row[3]);
        let ways = ways_of(rows);
        let to = (0..3).fold(from, |to, n| along(to, ways[n], self.reach[n]));
        Some([from, to])
    }
}

/// The ways of a bone at `rows`, one long each.
fn ways_of(rows: &Rows) -> [V3; 3] {
    [0, 1, 2].map(|way| {
        let way = rows.map(|row| row[way]);
        let long = length(way).max(1.0e-12);
        way.map(|v| v / long)
    })
}

/// The reach from the bone `bone` of `skeleton`, at `places`, to `to` in the
/// model: as [`StrikeAt::reach`] has it.
pub fn reach_to(places: &[Rows], bone: usize, to: V3) -> Option<V3> {
    let rows = places.get(bone)?;
    let by = along(to, rows.map(|row| row[3]), -1.0);
    let ways = ways_of(rows);
    Some(ways.map(|way| (0..3).map(|n| way[n] * by[n]).sum()))
}

/// How far something held by the bone `bone` of `skeleton` reaches to begin with:
/// to the bone on it, or on past it from the one it's on.
pub fn reach_of(skeleton: &Skeleton, bone: usize) -> V3 {
    let places = skeleton.places(&skeleton.rest());
    let at = |n: usize| places[n].map(|row| row[3]);
    let on_it = skeleton.bones.iter().position(|b| b.on == Some(bone));
    let to = match (on_it, skeleton.bones.get(bone).and_then(|b| b.on)) {
        (Some(on_it), _) => at(on_it),
        (None, Some(on)) => {
            let way = along(at(bone), at(on), -1.0);
            let long = length(way).max(1.0e-6);
            along(at(bone), way, REACHES / long)
        }
        (None, None) => along(at(bone), [0.0, 1.0, 0.0], REACHES),
    };
    reach_to(&places, bone, to).unwrap_or([0.0, REACHES, 0.0])
}

/// A strike that's on: where it was, and what it has struck.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Swinging {
    pub(crate) name: String,
    pub(crate) ends: [V3; 2],
    pub(crate) struck: Vec<EntityId>,
}

/// An animation that's played, the spells of its file that went by in the tick,
/// and the time it's at.
pub(crate) type Played<'a> = (Own<'a>, [[f32; 2]; 2], f32);

/// The box from one end to the other of a blade `thick` from its middle, and its
/// middle.
fn blade([from, to]: [V3; 2], thick: f32) -> (Asked3, V3) {
    let by = along(to, from, -1.0);
    let long = length(by);
    let middle = along(from, by, 0.5);
    if long < 1.0e-4 {
        return (Asked3::Ball(thick), middle);
    }
    let ahead = by.map(|v| v / long);
    let size = [2.0 * thick, 2.0 * thick, long + 2.0 * thick];
    (Asked3::Box(size, Turn3::facing(ahead)), middle)
}

impl World {
    /// What `id` strikes in the animations it's `playing`, each thing once a
    /// swing: `was` is what was on a tick ago, and becomes what's on now.
    pub(crate) fn strikes3(
        &mut self,
        id: EntityId,
        known: &Known3,
        playing: &[Played<'_>],
        was: &mut Vec<Swinging>,
    ) -> Vec<(EntityId, String)> {
        let on: Vec<&StrikeAt> = playing
            .iter()
            .flat_map(|(own, spells, time)| {
                // One shorter than a tick may have come and gone in it.
                let is_on = move |strike: &&StrikeAt| {
                    let has = |[a, b]: &[f32; 2]| *a <= strike.from && strike.to <= *b;
                    (strike.from..strike.to).contains(time)
                        || strike.from < strike.to && spells.iter().any(has)
                };
                own.is.strikes.iter().filter(is_on)
            })
            .collect();
        was.retain(|one| on.iter().any(|strike| strike.name == one.name));
        if on.is_empty() {
            return Vec::new();
        }
        let ends = |world: &Self| -> Option<Vec<[V3; 2]>> {
            let skeleton = &known.moves.as_deref()?.skeleton;
            let places = skeleton.places(&world.pose3(id, 0.0)?);
            let place: Place3 = world.place3(id)?;
            let ends = on.iter().map(|strike| {
                let ends = strike.ends(skeleton, &places)?;
                Some(ends.map(|end| place.point(end)))
            });
            ends.collect()
        };
        let Some(ends) = ends(self) else {
            return Vec::new();
        };
        let size = self.place3(id).map_or(1.0, |place| place.size);
        let mut all = Vec::new();
        for (strike, now) in on.into_iter().zip(ends) {
            let there = was.iter().position(|one| one.name == strike.name);
            let there = there.unwrap_or_else(|| {
                was.push(Swinging {
                    name: strike.name.clone(),
                    ends: now,
                    struck: Vec::new(),
                });
                was.len() - 1
            });
            let from = std::mem::replace(&mut was[there].ends, now);
            let thick = strike.thick * size;
            let far = [0, 1].map(|n| length(along(now[n], from[n], -1.0)));
            let count = (far[0].max(far[1]) / thick).ceil() as usize;
            let count = count.clamp(1, MOST_BETWEEN);
            for n in 1..=count {
                let share = n as f32 / count as f32;
                let ends = [0, 1].map(|e| {
                    let by = along(now[e], from[e], -1.0);
                    along(from[e], by, share)
                });
                let (shape, middle) = blade(ends, thick);
                let of = Of3 {
                    layers: u32::from(strike.layers),
                    but: &[id],
                };
                for what in self.within_shape3(&shape, middle, of) {
                    let struck = &mut was[there].struck;
                    if !struck.contains(&what) && !self.is_family(id, what) {
                        struck.push(what);
                        all.push((what, strike.name.clone()));
                    }
                }
            }
        }
        all
    }
}

#[cfg(test)]
#[path = "strikes3_tests.rs"]
mod tests;
