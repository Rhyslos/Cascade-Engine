//! Bones that sway in 3D: hair, a tail, a lantern on its ring. Each lags behind and
//! swings as what it's on moves, hangs down as much as it's told to, and keeps out
//! of the body it's on. Worked out for each by itself, without the physics.

use crate::fastened3::rows_turn;
use crate::in3d::{Known3, Place3, V3, along, dot, length};
use crate::kinds::Kind;
use crate::reaching3::{swing, turn_by, turned, unit};
use crate::world::{EntityId, World};
use models::{Pose, Rows, Spin};
use serde::{Deserialize, Serialize};

/// The least and the most often a second one springs back.
const OFTEN: [f32; 2] = [1.5, 8.0];
/// How quickly it stops swinging: 1 would stop it without a swing.
const STOPS: f32 = 0.25;
/// Moved faster than this, in metres a second, what it's on was put elsewhere.
const JUMPS: f32 = 60.0;
/// How much looser each bone after the first is.
const LOOSER: f32 = 1.15;
/// How far off its body it's kept, in shares of its own length.
const OFF: f32 = 0.02;
/// The farthest one leans, in degrees.
const MOST_LEAN: f32 = 175.0;

/// How a bone sways.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SwayIs {
    /// How loose it is, from 0 to 1.
    #[serde(with = "crate::short")]
    pub loose: f32,
    /// How much it hangs straight down, whatever its animation does, from 0 to 1.
    #[serde(with = "crate::short")]
    pub hangs: f32,
    /// How far it leans from where its animation has it at most, in degrees.
    #[serde(with = "crate::short")]
    pub leans: f32,
    /// It keeps out of the body it's on.
    pub clear: bool,
    /// Every bone on it sways too.
    pub all: bool,
}

impl Default for SwayIs {
    fn default() -> Self {
        Self {
            loose: 0.5,
            hangs: 0.2,
            leans: 80.0,
            clear: true,
            all: true,
        }
    }
}

impl SwayIs {
    /// Every number brought to one it can have.
    pub fn tidy(&mut self) {
        let own = Self::default();
        let fine = |v: f32, or: f32, most: f32| if v.is_finite() { v } else { or }.clamp(0.0, most);
        self.loose = fine(self.loose, own.loose, 1.0);
        self.hangs = fine(self.hangs, own.hangs, 1.0);
        self.leans = fine(self.leans, own.leans, MOST_LEAN);
    }
}

/// How one bone sways now.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sway {
    /// Where its end is in the level, and how fast that goes.
    at: V3,
    going: V3,
    /// Where its joint was.
    joint: V3,
    /// How far it's turned from its animation, in the model, a tick ago and now.
    by: [Spin; 2],
}

/// How the bones of a model that sway do.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Swaying3 {
    /// Each, by its bone, in the order they're on each other.
    all: Vec<(usize, Sway)>,
    /// How long the last tick was.
    seconds: f32,
}

impl Swaying3 {
    /// Has the bones of `pose` sway, as they did `late` seconds ago.
    pub(crate) fn pose(&self, known: &Known3, pose: &mut Pose, late: f32) {
        let Some(moves) = known.moves.as_deref() else {
            return;
        };
        let ago = (late / self.seconds.max(1.0e-6)).clamp(0.0, 1.0);
        for (bone, sway) in &self.all {
            if *bone < pose.len() {
                let by = models::turned(sway.by[1], sway.by[0], ago);
                turn_by(&moves.skeleton, pose, *bone, by);
            }
        }
    }
}

/// The bones of `known` that sway and how, each after the one it's on.
fn swaying(known: &Known3) -> Vec<(usize, SwayIs)> {
    let Some(moves) = known.moves.as_deref() else {
        return Vec::new();
    };
    let bones = &moves.skeleton.bones;
    let mut found: Vec<Option<SwayIs>> = vec![None; bones.len()];
    for (n, bone) in bones.iter().enumerate() {
        let own = known.is.sways.get(&bone.name).cloned();
        found[n] = own.or_else(|| {
            let up = bone.on.and_then(|on| found[on].clone());
            up.filter(|up| up.all).map(|up| SwayIs {
                loose: (up.loose * LOOSER).min(1.0),
                ..up
            })
        });
    }
    let all = found.into_iter().enumerate();
    all.filter_map(|(n, is)| Some((n, is?))).collect()
}

impl Known3 {
    /// How the bone `n` sways, by itself or with one it's on.
    pub fn sway_of(&self, n: usize) -> Option<SwayIs> {
        let all = swaying(self).into_iter();
        all.into_iter().find(|(bone, _)| *bone == n).map(|b| b.1)
    }

    /// Where the end of the bone `n` is, as that sees it.
    pub fn bone_end(&self, n: usize) -> Option<V3> {
        end_of(self, n)
    }
}

/// Where the end of the bone `n` is on it, as it's made: at the next, or in the
/// middle of its skin and as far again.
fn end_of(known: &Known3, n: usize) -> Option<V3> {
    let moves = known.moves.as_deref()?;
    let bones = &moves.skeleton.bones;
    let next = bones.iter().filter(|bone| bone.on == Some(n));
    let next = next.map(|bone| bone.stands.at);
    let far = next.max_by(|a, b| length(*a).total_cmp(&length(*b)));
    if let Some(at) = far.filter(|at| length(*at) > 1.0e-6) {
        return Some(at);
    }
    let rest = &moves.limbs.rest[n];
    let skin = moves
        .limbs
        .skin
        .iter()
        .filter(|(b, _)| usize::from(*b) == n);
    let (sum, count) = skin.fold(([0.0; 3], 0.0), |(sum, n), (_, at)| {
        (along(sum, *at, 1.0), n + 1.0)
    });
    let from = rest.map(|row| row[3]);
    let to = if count > 0.0 {
        let middle = sum.map(|v| v / count);
        along(from, along(middle, from, -1.0), 2.0)
    } else {
        // As long as the one it's on, the same way.
        let up = moves.limbs.rest[bones[n].on?].map(|row| row[3]);
        along(from, along(from, up, -1.0), 1.0)
    };
    let off = along(to, from, -1.0);
    let own = [0, 1, 2].map(|way| {
        let way = rest.map(|row| row[way]);
        dot(way, off) / dot(way, way).max(1.0e-12)
    });
    (length(own) > 1.0e-6).then_some(own)
}

/// A round part of a body that what sways keeps out of: the two ends of its core,
/// and how thick it is round that.
type Core = ([V3; 2], f32);

/// `at` pushed out of `core`, to `off` from it.
fn out_of(at: V3, ([a, b], thick): Core, off: f32) -> V3 {
    let line = along(b, a, -1.0);
    let share = dot(along(at, a, -1.0), line) / dot(line, line).max(1.0e-12);
    let near = along(a, line, share.clamp(0.0, 1.0));
    let way = along(at, near, -1.0);
    let far = length(way);
    let least = thick + off;
    if far >= least || far < 1.0e-6 {
        return at;
    }
    along(near, way, least / far)
}

impl Sway {
    /// A tick of `seconds` on: its joint at `joint`, its end at `made` as the
    /// animation has it, `down` being the way things fall and `cores` what it keeps
    /// out of.
    fn go(&mut self, joint: V3, made: V3, is: &SwayIs, down: V3, cores: &[Core], seconds: f32) {
        let long = length(along(made, joint, -1.0));
        let moved = length(along(joint, self.joint, -1.0));
        self.joint = joint;
        let ahead = unit(along(made, joint, -1.0), down);
        if moved > JUMPS * seconds || long < 1.0e-6 {
            (self.at, self.going) = (made, [0.0; 3]);
            return;
        }
        let hung = along(ahead.map(|v| v * (1.0 - is.hangs)), down, is.hangs);
        let to = along(joint, unit(hung, ahead), long);
        let hertz = OFTEN[1] + (OFTEN[0] - OFTEN[1]) * is.loose;
        let often = std::f32::consts::TAU * hertz;
        // Worked out from where it'll be, so it never swings wider by itself.
        let pulled = along(
            self.going,
            along(to, self.at, -1.0),
            seconds * often * often,
        );
        let stops = 1.0 + 2.0 * STOPS * often * seconds + often * often * seconds * seconds;
        let going = pulled.map(|v| v / stops);
        let was = self.at;
        let mut at = along(was, going, seconds);
        let hold = |at: V3| {
            // As long as it is, and leaning no farther than it may.
            let way = unit(along(at, joint, -1.0), ahead);
            let lean = dot(way, ahead).clamp(-1.0, 1.0).acos();
            let most = is.leans.to_radians();
            let way = if lean > most {
                turned(
                    models::turned(swing(ahead, way), NO_TURN, 1.0 - most / lean),
                    ahead,
                )
            } else {
                way
            };
            along(joint, way, long)
        };
        at = hold(at);
        for core in cores {
            let out = out_of(at, *core, OFF * long);
            if out != at {
                at = hold(out);
            }
        }
        self.going = along(at, was, -1.0).map(|v| v / seconds.max(1.0e-6));
        self.at = at;
    }
}

const NO_TURN: Spin = [0.0, 0.0, 0.0, 1.0];

/// The cores of the parts of `known`, whose bones are at `places` with it at
/// `place`: those the bone `n` isn't of.
fn cores_of(known: &Known3, places: &[Rows], place: &Place3, n: usize) -> Vec<Core> {
    let Some(moves) = known.moves.as_deref() else {
        return Vec::new();
    };
    let bones = &moves.skeleton.bones;
    let parts = known.parts();
    let mut at = Some(n);
    let mut own = None;
    while let Some(on) = at.filter(|_| own.is_none()) {
        own = parts.iter().position(|part| part.bone == on);
        at = bones[on].on;
    }
    let starts = |part: usize| Some(part) == own && parts[part].bone == n;
    let others = (0..parts.len()).filter(|part| !starts(*part));
    others
        .map(|part| {
            let part = &parts[part];
            let (ends, thick) = part.core();
            let rest = rows_turn(&moves.limbs.rest[part.bone]);
            let from = moves.limbs.rest[part.bone].map(|row| row[3]);
            let now = &places[part.bone];
            let turn = rows_turn(now).then(&rest.undone());
            let ends = ends.map(|end| {
                let own = turn.turn(along(end, from, -1.0));
                place.point(along(now.map(|row| row[3]), own, 1.0))
            });
            (ends, thick * place.size)
        })
        .collect()
}

impl World {
    /// Has all that sways on models go on for `seconds`, once everything's where it
    /// is this tick.
    pub(crate) fn sway3(&mut self, seconds: f32) {
        for id in self.having(Kind::Model3) {
            let known = self.known3(id).filter(|known| !known.is.sways.is_empty());
            let Some(known) = known.filter(|_| self.runs(id)).cloned() else {
                continue;
            };
            self.sway_one3(id, &known, seconds);
        }
    }

    fn sway_one3(&mut self, id: EntityId, known: &Known3, seconds: f32) {
        let Some((moves, place)) = known.moves.as_deref().zip(self.place3(id)) else {
            return;
        };
        let Some(playing) = self.playing3(id) else {
            return;
        };
        let was = playing.sways.take().unwrap_or_default();
        let Some(mut pose) = self.pose3(id, 0.0) else {
            return;
        };
        let pull = self.gravity3();
        let down = unit(pull, [0.0, -1.0, 0.0]);
        let mut all = Vec::new();
        let skeleton = &moves.skeleton;
        let mut places = skeleton.places(&pose);
        for (n, is) in swaying(known) {
            let Some(end) = end_of(known, n) else {
                continue;
            };
            let point = |places: &[Rows], own: V3| place.point(models::put(&places[n], own));
            let (joint, made) = (point(&places, [0.0; 3]), point(&places, end));
            let old = was.all.iter().find(|(bone, _)| *bone == n);
            let mut sway = old.map_or(
                Sway {
                    at: made,
                    going: [0.0; 3],
                    joint,
                    by: [NO_TURN; 2],
                },
                |(_, sway)| *sway,
            );
            let cores = if is.clear {
                cores_of(known, &places, &place, n)
            } else {
                Vec::new()
            };
            sway.go(joint, made, &is, down, &cores, seconds);
            let way = |at: V3| {
                let own = along(place.into_own(at), place.into_own(joint), -1.0);
                unit(own, [0.0, -1.0, 0.0])
            };
            let by = swing(way(made), way(sway.at));
            sway.by = [sway.by[1], by];
            turn_by(skeleton, &mut pose, n, by);
            places = skeleton.places(&pose);
            all.push((n, sway));
        }
        if let Some(playing) = self.playing3(id).filter(|_| !all.is_empty()) {
            playing.sways = Some(Box::new(Swaying3 { all, seconds }));
        }
    }
}

#[cfg(test)]
#[path = "sways3_tests.rs"]
mod tests;
