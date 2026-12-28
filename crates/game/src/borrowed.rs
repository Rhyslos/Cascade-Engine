//! Animations from other models' files, for one whose bones have the same names:
//! each bone turned as that file has it, and the whole carried as far as fits how
//! high this one's hips are.

use crate::animation_is::Facts;
use crate::moves3::Moves3;
use models::{Animation, Moves, Rows, Skeleton, Spin, Track};

/// The most files one model has animations from.
pub const MOST_FILES: usize = 32;
/// An animation fits if this much of what it moves is there to be moved.
const FITS: f32 = 0.5;

/// How what `bone` is, or all of it for none, is turned in its model, its size
/// left out.
fn turn_of(skeleton: &Skeleton, places: &[Rows], bone: Option<usize>) -> Spin {
    let rows = bone.and_then(|bone| places.get(bone));
    crate::moves3::root_spin(rows.unwrap_or(&skeleton.root))
}

/// The names code has for the animations of a file called `names` beside those
/// that are `taken` already: each its own, or with a number.
pub fn names_beside<'a>(taken: &[String], names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut all = taken.to_vec();
    names
        .map(|name| {
            let is_taken = |name: &str| all.iter().any(|own| own == name);
            let own = if is_taken(name) {
                crate::names::free(crate::names::stem(name), is_taken)
            } else {
                name.to_string()
            };
            all.push(own.clone());
            own
        })
        .collect()
}

/// `animation` of the skeleton `other` for `own`, or none if hardly any of the
/// bones it moves are there.
fn fitted(own: &Skeleton, other: &Skeleton, animation: &Animation) -> Option<Animation> {
    let found: Vec<Option<usize>> = other
        .bones
        .iter()
        .map(|bone| own.bones.iter().position(|own| own.name == bone.name))
        .collect();
    let places = [own, other].map(|s| s.places(&s.rest()));
    let moved: Vec<bool> = (0..other.bones.len())
        .map(|n| animation.tracks.iter().any(|t| t.bone == n))
        .collect();
    let there = |track: &&Track| found.get(track.bone).copied().flatten().is_some();
    let fits = animation.tracks.iter().filter(there).count();
    if (fits as f32) < FITS * animation.tracks.len() as f32 || fits == 0 {
        return None;
    }
    let tracks = animation.tracks.iter().filter_map(|track| {
        let to = found.get(track.bone).copied().flatten()?;
        let on = other.bones[track.bone].on;
        // What nothing it's on is moved with starts from how each file has that
        // turned, which may differ; the rest is on bones that are turned alike.
        let mut up = on;
        let mut is_first = true;
        while let Some(at) = up {
            is_first &= !moved[at];
            up = other.bones[at].on;
        }
        let turns = [(own, own.bones[to].on), (other, on)];
        let [here, there] = [0, 1].map(|n| turn_of(turns[n].0, &places[n], turns[n].1));
        let moves = match &track.moves {
            Moves::Turn(all) if is_first => {
                let by = crate::moves3::after(crate::moves3::back(here), there);
                Moves::Turn(all.iter().map(|t| crate::moves3::after(by, *t)).collect())
            }
            Moves::Turn(all) => Moves::Turn(all.clone()),
            Moves::Size(all) => Moves::Size(all.clone()),
            // Only what carries the whole of it: the others are as far from each
            // other as this one's bones are.
            Moves::At(all) if is_first => {
                let ways = [
                    crate::animation_is::ways_on(own, &places[0], own.bones[to].on),
                    crate::animation_is::ways_on(other, &places[1], on),
                ];
                let back = crate::animation_is::turned_back(&ways[0])?;
                let ups = [places[0][to][1][3], places[1][track.bone][1][3]];
                let lows = [0, 1].map(|n| lowest(&places[n]));
                let highs = [ups[0] - lows[0], ups[1] - lows[1]];
                let share = if highs[1] > 1.0e-6 && highs[0] > 1.0e-6 {
                    highs[0] / highs[1]
                } else {
                    1.0
                };
                let (rest, other_rest) =
                    (own.bones[to].stands.at, other.bones[track.bone].stands.at);
                let curved = track.between == models::Between::Curve;
                let keys = all.iter().enumerate().map(|(n, key)| {
                    // How a curve comes and goes is a way, not a place.
                    let is_place = !curved || n % 3 == 1;
                    let by = if is_place {
                        [0, 1, 2].map(|n| key[n] - other_rest[n])
                    } else {
                        *key
                    };
                    let by = crate::animation_is::mixed(&ways[1], by).map(|v| v * share);
                    let by = crate::animation_is::mixed(&back, by);
                    if is_place {
                        [0, 1, 2].map(|n| rest[n] + by[n])
                    } else {
                        by
                    }
                });
                Moves::At(keys.collect())
            }
            Moves::At(_) => return None,
        };
        Some(Track {
            bone: to,
            times: track.times.clone(),
            between: track.between,
            moves,
        })
    });
    Some(Animation {
        name: animation.name.clone(),
        long: animation.long,
        tracks: tracks.collect(),
    })
}

/// How far up the lowest of `places` is.
fn lowest(places: &[Rows]) -> f32 {
    places.iter().map(|p| p[1][3]).fold(f32::MAX, f32::min)
}

impl Moves3 {
    /// These with the animations of the `others` that fit, each file's names
    /// beside those before it.
    pub fn with_others<'a>(&self, others: impl Iterator<Item = &'a Self>) -> Self {
        let mut all = self.clone();
        let mut taken: Vec<String> = all.animations.iter().map(|a| a.name.clone()).collect();
        for other in others.take(MOST_FILES) {
            let named = other.animations.iter().map(|a| a.name.as_str());
            let named = names_beside(&taken, named);
            taken.extend(named.iter().cloned());
            for (animation, name) in other.animations.iter().zip(named) {
                let Some(mut fitted) = fitted(&self.skeleton, &other.skeleton, animation) else {
                    continue;
                };
                fitted.name = name;
                all.facts.push(Facts::of(&self.skeleton, &fitted));
                all.animations.push(fitted);
            }
        }
        all
    }
}

#[cfg(test)]
#[path = "borrowed_tests.rs"]
mod tests;
