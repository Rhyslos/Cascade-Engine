//! What a line meets in a 3D level, down to which part of someone: a character
//! with a model that has bones is met where its limbs are, not where the pill it
//! walks as is, so a shot between its legs misses, and one that hits says what.

use crate::asking3::{Hit3, Of3};
use crate::in3d::{Is3, Known3, Place3, V3, along, dot, length};
use crate::kinds::Kind;
use crate::limbs3::Part3;
use crate::limp3::stands;
use crate::reaching3::unit;
use crate::world::{EntityId, World};

/// Where a line from `from` by `by` first meets a round-ended pill along up from
/// the origin, `long` between the middles of its ends and `round` thick: how far
/// along it, as a share, and the way the pill faces there.
fn meets_pill(from: V3, by: V3, long: f32, round: f32) -> Option<(f32, V3)> {
    let mut first: Option<(f32, V3)> = None;
    let mut look = |share: f32| {
        if !(0.0..=1.0).contains(&share) || first.is_some_and(|(s, _)| s <= share) {
            return;
        }
        let at = along(from, by, share);
        let near = [0.0, at[1].clamp(0.0, long), 0.0];
        let out = along(at, near, -1.0);
        if (length(out) - round).abs() < 1.0e-3 * (1.0 + round) {
            first = Some((share, unit(out, [0.0, 1.0, 0.0])));
        }
    };
    let mut roots = |a: f32, b: f32, c: f32| {
        // a t² + 2 b t + c = 0
        let inside = b * b - a * c;
        if a > 1.0e-12 && inside >= 0.0 {
            look((-b - inside.sqrt()) / a);
        }
    };
    let flat = |v: V3| [v[0], 0.0, v[2]];
    let (f, b) = (flat(from), flat(by));
    roots(dot(b, b), dot(f, b), dot(f, f) - round * round);
    for end in [0.0, long] {
        let f = along(from, [0.0, end, 0.0], -1.0);
        roots(dot(by, by), dot(f, by), dot(f, f) - round * round);
    }
    first
}

/// The same of a box standing on the origin.
fn meets_box(from: V3, by: V3, size: V3) -> Option<(f32, V3)> {
    let low = [-size[0] / 2.0, 0.0, -size[2] / 2.0];
    let (mut goes_in, mut goes_out) = (f32::MIN, f32::MAX);
    let mut way = [0.0; 3];
    for n in 0..3 {
        let (low, high) = (low[n], low[n] + size[n]);
        if by[n].abs() < 1.0e-12 {
            if from[n] < low || from[n] > high {
                return None;
            }
            continue;
        }
        let ends = [(low - from[n]) / by[n], (high - from[n]) / by[n]];
        let (near, far) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        if near > goes_in {
            goes_in = near;
            way = [0.0; 3];
            way[n] = -by[n].signum();
        }
        goes_out = goes_out.min(far);
    }
    (goes_in <= goes_out && (0.0..=1.0).contains(&goes_in)).then_some((goes_in, way))
}

/// Where a line from `from` by `by` meets `part`, standing at `stands`: how far
/// along it, as a share, and the way it faces there.
fn meets_part(part: &Part3, stands: &Place3, from: V3, by: V3) -> Option<(f32, V3)> {
    let own = |v: V3| along(stands.into_own(v), part.at, -1.0);
    let (own_from, own_to) = (own(from), own(along(from, by, 1.0)));
    let own_by = along(own_to, own_from, -1.0);
    let (share, out) = match part.is {
        Is3::Pill => {
            let round = part.size[0].min(part.size[1]) / 2.0;
            let from = along(own_from, [0.0, round, 0.0], -1.0);
            meets_pill(from, own_by, part.size[1] - 2.0 * round, round)?
        }
        _ => meets_box(own_from, own_by, part.size)?,
    };
    Some((share, stands.turn.turn(out)))
}

/// How far `at` is from the skin of `part`, standing at `stands`: under 0 inside.
fn off_part(part: &Part3, stands: &Place3, at: V3) -> f32 {
    let own = along(stands.into_own(at), part.at, -1.0);
    let off = match part.is {
        Is3::Pill => {
            let round = part.size[0].min(part.size[1]) / 2.0;
            let near = [0.0, own[1].clamp(round, part.size[1] - round), 0.0];
            length(along(own, near, -1.0)) - round
        }
        _ => {
            let [w, h, d] = part.size;
            let over = [
                own[0].abs() - w / 2.0,
                (own[1] - h / 2.0).abs() - h / 2.0,
                own[2].abs() - d / 2.0,
            ];
            let out = length(over.map(|v| v.max(0.0)));
            out + over[0].max(over[1]).max(over[2]).min(0.0)
        }
    };
    off * stands.size
}

impl World {
    /// Where each part of the model `model` is now, for one that has some.
    fn parts_now3(&self, model: EntityId) -> Option<(Known3, Vec<Place3>)> {
        let known = self.known3(model)?.clone();
        let place = self.place3(model)?;
        let moves = known.moves.clone()?;
        let pose = self.pose3(model, 0.0);
        let places = match &pose {
            Some(pose) => moves.skeleton.places(pose),
            None => moves.limbs.rest.clone(),
        };
        let all = known.parts().iter().map(|part| Place3 {
            size: place.size,
            ..stands(&moves, part, &places, &place)
        });
        let all = all.collect();
        Some((known, all))
    }

    /// Everything on the line from `from` to `to`, the nearest first, someone with
    /// limbs being met where those are.
    pub fn shoot3<'a>(&mut self, from: V3, to: V3, of: impl Into<Of3<'a>>) -> Vec<Hit3> {
        let of = of.into();
        let mut found = self.line_all3(from, to, of);
        // Who's limp is met as who they are.
        for hit in &mut found {
            if let Some(whose) = self.kin.get(&hit.id) {
                hit.id = *whose;
            }
        }
        let by = along(to, from, -1.0);
        let far = length(by);
        for id in self.having(Kind::Character3) {
            let Some(model) = self.limp_model3(id) else {
                continue;
            };
            let character = self.in3d(id).and_then(|is| is.character.as_deref());
            let Some((character, place)) = character.zip(self.place3(id)) else {
                continue;
            };
            let has_parts = self.known3(model).is_some_and(|k| !k.parts().is_empty());
            if !has_parts || character.going.is_some_and(|goes| goes.limp) {
                continue;
            }
            let high = character.high * place.size;
            let is_on = u32::from(character.layers) & of.layers != 0;
            found.retain(|hit| hit.id != id);
            let is_spared = of.but.iter().any(|but| self.is_family(id, *but));
            if is_spared || !is_on || self.hidden(model) {
                continue;
            }
            // Is it anywhere near it, arms out and all?
            let middle = along(place.at, place.turn.0[1], high / 2.0);
            let share = dot(along(middle, from, -1.0), by) / dot(by, by).max(1.0e-12);
            let near = along(from, by, share.clamp(0.0, 1.0));
            if length(along(near, middle, -1.0)) > 1.2 * high {
                continue;
            }
            let Some((known, places)) = self.parts_now3(model) else {
                continue;
            };
            let parts = known.parts().iter().zip(&places);
            let met = parts.filter_map(|(part, stands)| meets_part(part, stands, from, by));
            if let Some((share, normal)) = met.min_by(|a, b| a.0.total_cmp(&b.0)) {
                found.push(Hit3 {
                    id,
                    point: along(from, by, share),
                    normal,
                    distance: share * far,
                });
            }
        }
        found.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        // Someone limp has many limbs, and is met once.
        let mut met: Vec<EntityId> = Vec::new();
        found.retain(|hit| {
            let is_new = !met.contains(&hit.id);
            met.push(hit.id);
            is_new
        });
        found
    }

    /// What code calls the bone of `id` that `point` is on, `Hero.Head`: of the
    /// limb whose skin is nearest it. None for one with no limbs.
    pub fn bone_at3(&self, id: EntityId, point: V3) -> Option<String> {
        let model = self.limp_model3(id)?;
        let (known, places) = self.parts_now3(model)?;
        let parts = known.parts().iter().zip(&places);
        let near = parts.min_by(|a, b| {
            let [a, b] = [a, b].map(|(part, stands)| off_part(part, stands, point));
            a.total_cmp(&b)
        });
        let moves = known.moves.as_deref()?;
        let bone = &moves.skeleton.bones[near?.0.bone].name;
        (!known.called.is_empty()).then(|| format!("{}.{bone}", known.called))
    }
}

#[cfg(test)]
#[path = "shots3_tests.rs"]
mod tests;
