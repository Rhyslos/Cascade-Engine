//! How models with bones stand and move in a 3D level: the animation each plays,
//! eased into from the one before, others played over some of its bones, and what
//! code turns. One place says how a skeleton stands at any moment, in layers,
//! each free to change what the one before it said.

use crate::in3d::V3;
use crate::kinds::Kind;
use crate::world::{EntityId, World};
use models::{Animation, Model, Pose, Rows, Skeleton, Stand};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How long one animation eases into the next as made, in seconds.
pub const EASES: f32 = 0.2;
/// The longest it may take.
pub const MOST_EASE: f32 = 10.0;
/// How fast an animation may be played: a share of how fast it is.
pub const SPEEDS: [f32; 2] = [0.0, 20.0];
/// How many are eased between at once: the oldest goes past them.
const MOST_AT_ONCE: usize = 4;
/// How many are played over bones at once.
const MOST_OVER: usize = 8;
/// An animation whose end is this near its start goes round by itself.
const MEETS: f32 = 0.02;

/// A model's skeleton and animations, by the names code has for them.
#[derive(Debug, Clone, PartialEq)]
pub struct Moves3 {
    /// Its bones, and what hangs on them.
    pub skeleton: Skeleton,
    /// Its animations.
    pub animations: Vec<Animation>,
    /// For each, whether it ends as it starts.
    round: Vec<bool>,
}

/// `name`, from a model's file, as code can use it: `mixamorig:Left Arm` is
/// `LeftArm`. One with nothing usable in it is called `or`.
pub fn code_name(name: &str, or: &str) -> String {
    let own = name.rsplit(':').next().unwrap_or_default();
    let words = own.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    let mut made = String::new();
    for word in words.filter(|word| !word.is_empty()) {
        let mut letters = word.chars();
        made.extend(letters.next().map(|c| c.to_ascii_uppercase()));
        made.push_str(letters.as_str());
    }
    let made = made.trim_start_matches('_');
    if made.starts_with(|c: char| c.is_ascii_digit()) {
        format!("{or}{made}")
    } else if made.is_empty() {
        or.to_string()
    } else {
        made.to_string()
    }
}

/// `names` as code can use them, each once.
pub fn code_names<'a>(names: impl Iterator<Item = &'a str>, or: &str) -> Vec<String> {
    let mut taken = std::collections::HashSet::new();
    names
        .map(|name| {
            let made = code_name(name, or);
            let own = crate::names::free(crate::names::stem(&made), |n| taken.contains(n));
            let own = if taken.contains(&made) { own } else { made };
            taken.insert(own.clone());
            own
        })
        .collect()
}

/// Whether `animation` of `skeleton` ends as it starts.
fn goes_round(skeleton: &Skeleton, animation: &Animation) -> bool {
    let [mut start, mut end] = [skeleton.rest(), skeleton.rest()];
    animation.put(0.0, &mut start);
    animation.put(animation.long, &mut end);
    let near = |(a, b): (&Stand, &Stand)| {
        let alike: f32 = a.turn.iter().zip(b.turn).map(|(a, b)| a * b).sum();
        alike.abs() > 1.0 - MEETS * MEETS
    };
    start.iter().zip(&end).all(near)
}

impl Moves3 {
    /// `model`'s: none if it has no bones.
    pub fn of(model: &Model) -> Option<Self> {
        let mut skeleton = model.skeleton.clone()?;
        let names = skeleton.bones.iter().map(|b| b.name.as_str());
        let names = code_names(names, "Bone");
        for (bone, name) in skeleton.bones.iter_mut().zip(names) {
            bone.name = name;
        }
        let mut animations = model.animations.clone();
        let names = code_names(animations.iter().map(|a| a.name.as_str()), "Animation");
        for (animation, name) in animations.iter_mut().zip(names) {
            animation.name = name;
        }
        let round = animations.iter().map(|a| goes_round(&skeleton, a));
        Some(Self {
            round: round.collect(),
            skeleton,
            animations,
        })
    }

    /// The animation called `name`, and whether it ends as it starts.
    pub fn animation(&self, name: &str) -> Option<(&Animation, bool)> {
        let n = self.animations.iter().position(|a| a.name == name)?;
        Some((&self.animations[n], self.round[n]))
    }

    /// Which bone is called `name`.
    pub fn bone(&self, name: &str) -> Option<usize> {
        self.skeleton.bones.iter().position(|b| b.name == name)
    }

    /// For each bone, whether it's `bone` or on it.
    fn on(&self, bone: usize) -> Vec<bool> {
        let mut on: Vec<bool> = Vec::with_capacity(self.skeleton.bones.len());
        for (n, own) in self.skeleton.bones.iter().enumerate() {
            on.push(n == bone || own.on.is_some_and(|up| on[up]));
        }
        on
    }
}

/// An animation being played.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Play {
    /// Its name: empty for standing as the model's made.
    pub animation: String,
    /// How far into it, in seconds.
    pub at: f32,
    /// How long it eases in, in seconds.
    eases: f32,
    /// How far in it's eased: 1 all the way.
    share: f32,
}

impl Play {
    fn new(animation: &str, eases: f32) -> Self {
        Self {
            animation: animation.to_string(),
            at: 0.0,
            eases,
            share: if eases > 0.0 { 0.0 } else { 1.0 },
        }
    }

    /// Goes on by `seconds`, going `round` or not; whether it came to its end.
    fn go_on(&mut self, seconds: f32, long: f32, round: bool) -> bool {
        let was = self.at;
        self.at += seconds;
        if round && long > 0.0 {
            self.at = self.at.rem_euclid(long);
            return false;
        }
        self.at = self.at.clamp(0.0, long);
        was < long && self.at >= long
    }

    fn ease_on(&mut self, seconds: f32) {
        self.share = if self.eases > 0.0 {
            (self.share + seconds / self.eases).min(1.0)
        } else {
            1.0
        };
    }

    /// How much of it is seen: easing starts and ends gently.
    fn seen(&self) -> f32 {
        self.share * self.share * (3.0 - 2.0 * self.share)
    }
}

/// An animation played over a bone and all that's on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Over {
    bone: String,
    play: Play,
    /// It was told to stop, and eases out.
    leaves: bool,
}

/// A bone code turned, by degrees about its model's own right, up and forward,
/// from however it stands otherwise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Turned {
    bone: String,
    turn: V3,
}

/// What a model in a level is playing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Playing3 {
    /// What's played, the last eased into over those before it.
    plays: Vec<Play>,
    /// What's played over some bones, the last over the others.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    over: Vec<Over>,
    /// The bones code turned.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    turned: Vec<Turned>,
    /// How fast it all goes: 1 as made.
    pub speed: f32,
}

impl Default for Playing3 {
    fn default() -> Self {
        Self {
            plays: Vec::new(),
            over: Vec::new(),
            turned: Vec::new(),
            speed: 1.0,
        }
    }
}

impl Playing3 {
    /// One that starts in `animation`.
    pub fn in_one(animation: &str) -> Self {
        Self {
            plays: vec![Play::new(animation, 0.0)],
            ..Self::default()
        }
    }

    /// What it plays now: empty for nothing.
    pub fn animation(&self) -> &str {
        self.plays.last().map_or("", |play| &play.animation)
    }

    /// How far into that it is, in seconds.
    pub fn at(&self) -> f32 {
        self.plays.last().map_or(0.0, |play| play.at)
    }

    /// Eases into `animation` over `eases` seconds.
    fn ease_into(&mut self, animation: &str, eases: f32) {
        self.plays.push(Play::new(animation, eases));
        let past = self.plays.len().saturating_sub(MOST_AT_ONCE);
        self.plays.drain(..past);
    }

    /// Goes on by `seconds`; the animations that came to their end. `round` says
    /// of each whether it goes round.
    fn go_on(&mut self, moves: &Moves3, seconds: f32, round: &dyn Fn(&str) -> bool) -> Vec<String> {
        let by = seconds * self.speed;
        let mut ended = Vec::new();
        let long = |name: &str| moves.animation(name).map_or(0.0, |(a, _)| a.long);
        let last = self.plays.len().saturating_sub(1);
        for (n, play) in self.plays.iter_mut().enumerate() {
            play.ease_on(seconds);
            let came = play.go_on(by, long(&play.animation), round(&play.animation));
            if came && n == last {
                ended.push(play.animation.clone());
            }
        }
        // Nothing's seen of those under one that's all the way in.
        if let Some(whole) = self.plays.iter().rposition(|play| play.share >= 1.0) {
            self.plays.drain(..whole);
        }
        let speed = self.speed.max(1.0e-3);
        self.over.retain_mut(|over| {
            let name = &over.play.animation;
            let (long, round) = (long(name), round(name));
            let eases = over.play.eases.max(1.0e-3);
            let came = over.play.go_on(by, long, round);
            if over.leaves {
                over.play.share -= seconds / eases;
                return over.play.share > 0.0;
            }
            over.play.ease_on(seconds);
            if came {
                ended.push(over.play.animation.clone());
            } else if !round {
                // Played once, it has eased out as it ends.
                let left = (long - over.play.at) / speed;
                over.play.share = over.play.share.min(left / eases);
            }
            !came
        });
        ended
    }

    /// How the skeleton stands, `late` seconds ago.
    pub fn pose(&self, moves: &Moves3, late: f32, round: &dyn Fn(&str) -> bool) -> Pose {
        let skeleton = &moves.skeleton;
        let one = |play: &Play| {
            let mut pose = skeleton.rest();
            if let Some((animation, _)) = moves.animation(&play.animation) {
                let mut at = play.at - late * self.speed;
                if at < 0.0 && round(&play.animation) && animation.long > 0.0 {
                    at += animation.long;
                }
                animation.put(at.max(0.0), &mut pose);
            }
            pose
        };
        let mut plays = self.plays.iter();
        let mut pose = plays.next().map_or_else(|| skeleton.rest(), one);
        for play in plays {
            let share = play.seen();
            for (stand, to) in pose.iter_mut().zip(one(play)) {
                *stand = stand.towards(&to, share);
            }
        }
        for over in &self.over {
            let Some(bone) = moves.bone(&over.bone) else {
                continue;
            };
            let share = over.play.seen();
            let all = pose.iter_mut().zip(one(&over.play)).zip(moves.on(bone));
            for ((stand, to), _) in all.filter(|(_, on)| *on) {
                *stand = stand.towards(&to, share);
            }
        }
        for turned in &self.turned {
            if let Some(n) = moves.bone(&turned.bone) {
                turn_bone(skeleton, &mut pose, n, turned.turn);
            }
        }
        pose
    }
}

/// The turn `b`, then `a`.
fn after(a: models::Spin, b: models::Spin) -> models::Spin {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// The turn that takes `spin` back.
fn back([x, y, z, w]: models::Spin) -> models::Spin {
    [-x, -y, -z, w]
}

/// Where each of a thing's own ways goes, as a spin: `ways` one unit long each.
fn spin(ways: [V3; 3]) -> models::Spin {
    let at = |row: usize, way: usize| ways[way][row];
    let trace = at(0, 0) + at(1, 1) + at(2, 2);
    let made = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        let of = |a: f32, b: f32| (a - b) / s;
        [
            of(at(2, 1), at(1, 2)),
            of(at(0, 2), at(2, 0)),
            of(at(1, 0), at(0, 1)),
            0.25 * s,
        ]
    } else {
        let n = (0..3).fold(0, |m, n| if at(n, n) > at(m, m) { n } else { m });
        let (j, k) = ((n + 1) % 3, (n + 2) % 3);
        let s = (at(n, n) - at(j, j) - at(k, k) + 1.0).max(1.0e-12).sqrt() * 2.0;
        let mut made = [0.0; 4];
        made[n] = 0.25 * s;
        made[j] = (at(j, n) + at(n, j)) / s;
        made[k] = (at(k, n) + at(n, k)) / s;
        made[3] = (at(k, j) - at(j, k)) / s;
        made
    };
    models::turned(made, made, 0.0)
}

/// How a whole model is turned in the project, its size left out.
fn root_spin(root: &Rows) -> models::Spin {
    let ways = [0, 1, 2].map(|way| {
        let way = root.map(|row| row[way]);
        let long = crate::in3d::length(way).max(1.0e-12);
        way.map(|v| v / long)
    });
    spin(ways)
}

/// Turns the bone `n` of `pose` by `turn` about its model's own right, up and
/// forward, all that's on it with it.
fn turn_bone(skeleton: &Skeleton, pose: &mut Pose, n: usize, turn: V3) {
    let mut under = root_spin(&skeleton.root);
    let mut on = Vec::new();
    let mut up = skeleton.bones.get(n).and_then(|bone| bone.on);
    while let Some(at) = up {
        on.push(at);
        up = skeleton.bones[at].on;
    }
    for at in on.into_iter().rev() {
        under = after(under, pose[at].turn);
    }
    let by = spin(crate::in3d::Turn3::from_degrees(turn).0);
    let own = after(after(back(under), by), under);
    pose[n].turn = models::turned(after(own, pose[n].turn), after(own, pose[n].turn), 0.0);
}

/// Why something can't be done with a model's bones, in words for whoever wrote
/// the code.
fn cant(world: &World, id: EntityId, what: &str) -> String {
    let name = world.get(id).map_or("It", |e| e.name.as_str());
    format!(
        "{name} has no model with bones, so {what}. A model with a skeleton in its file has them."
    )
}

impl World {
    /// The bones and animations of the model `id` shows, if it has any.
    pub fn moves3(&self, id: EntityId) -> Option<&Arc<Moves3>> {
        self.known3(id)?.moves.as_ref()
    }

    /// Whether the animation `name` of the model `id` shows goes round.
    fn round3(&self, id: EntityId, name: &str) -> bool {
        let Some(known) = self.known3(id) else {
            return false;
        };
        let own = known.moves.as_ref().and_then(|m| m.animation(name));
        let said = known.is.rounds.get(name).copied();
        said.unwrap_or(own.is_some_and(|(_, round)| round))
    }

    /// What `id` plays now, by its name: none for nothing.
    pub fn animation3(&self, id: EntityId) -> Option<&str> {
        let model = self.in3d(id)?.model.as_ref()?;
        let playing = model.playing.as_deref();
        let name = playing.map_or(model.animation.as_str(), Playing3::animation);
        Some(name).filter(|name| !name.is_empty())
    }

    fn playing3(&mut self, id: EntityId) -> Option<&mut Playing3> {
        let model = self.get_mut(id)?.in3d.as_mut()?.model.as_mut()?;
        let first = &model.animation;
        let playing = model
            .playing
            .get_or_insert_with(|| Box::new(Playing3::in_one(first)));
        Some(playing)
    }

    /// Has `id` play the animation `name`, or stand as it's made for none, eased
    /// into over `eases` seconds: none for as its Model card says. The one it
    /// plays already goes on, unless it's to be played `again`.
    pub fn play3(
        &mut self,
        id: EntityId,
        name: Option<&str>,
        eases: Option<f32>,
        again: bool,
    ) -> Result<(), String> {
        let name = name.unwrap_or_default();
        self.check_animation3(id, name)?;
        let own = self.in3d(id).and_then(|is| is.model.as_ref());
        let eases = eases.unwrap_or(own.map_or(EASES, |m| m.eases));
        let eases = eases.clamp(0.0, MOST_EASE);
        if let Some(playing) = self.playing3(id)
            && (again || playing.animation() != name)
        {
            playing.ease_into(name, eases);
        }
        Ok(())
    }

    fn check_animation3(&self, id: EntityId, name: &str) -> Result<(), String> {
        let Some(moves) = self.moves3(id) else {
            // One that's still being read is found out about later.
            let shows = self.in3d(id).is_some_and(|is| is.model.is_some());
            return match shows && self.known3(id).is_none() {
                true => Ok(()),
                false => Err(cant(self, id, &format!("it can't play {name}"))),
            };
        };
        if name.is_empty() || moves.animation(name).is_some() {
            return Ok(());
        }
        let own: Vec<&str> = moves.animations.iter().map(|a| a.name.as_str()).collect();
        let who = self.get(id).map_or("It", |e| e.name.as_str());
        Err(match own.as_slice() {
            [] => format!("{who}'s model has no animations, so it can't play {name}."),
            own => format!(
                "{who}'s model has no animation called {name}. It has {}.",
                own.join(", ")
            ),
        })
    }

    fn check_bone3(&self, id: EntityId, bone: &str) -> Result<(), String> {
        let Some(moves) = self.moves3(id) else {
            return Err(cant(self, id, &format!("it has no bone {bone}")));
        };
        if moves.bone(bone).is_some() {
            return Ok(());
        }
        let who = self.get(id).map_or("It", |e| e.name.as_str());
        Err(format!(
            "{who}'s model has no bone called {bone}: its page lists those it has."
        ))
    }

    /// Has `id` play the animation `name` over the bone `bone` and all that's on
    /// it.
    pub fn play_over3(&mut self, id: EntityId, name: &str, bone: &str) -> Result<(), String> {
        self.check_animation3(id, name)?;
        self.check_bone3(id, bone)?;
        let eases = self.in3d(id).and_then(|is| is.model.as_ref());
        let eases = eases.map_or(EASES, |m| m.eases);
        let Some(playing) = self.playing3(id) else {
            return Ok(());
        };
        let there = |o: &&mut Over| o.bone == bone && !o.leaves && o.play.animation == name;
        if playing.over.iter_mut().find(there).is_some() {
            return Ok(());
        }
        for over in playing.over.iter_mut().filter(|o| o.bone == bone) {
            over.leaves = true;
        }
        playing.over.push(Over {
            bone: bone.to_string(),
            play: Play::new(name, eases),
            leaves: false,
        });
        let past = playing.over.len().saturating_sub(MOST_OVER);
        playing.over.drain(..past);
        Ok(())
    }

    /// Has what `id` plays over the bone `bone` ease out.
    pub fn stop_over3(&mut self, id: EntityId, bone: &str) -> Result<(), String> {
        self.check_bone3(id, bone)?;
        if let Some(playing) = self.playing3(id) {
            for over in playing.over.iter_mut().filter(|o| o.bone == bone) {
                over.leaves = true;
            }
        }
        Ok(())
    }

    /// Turns the bone `bone` of `id` by `turn`, in degrees about the model's own
    /// right, up and forward, from however its animation has it: none hands it
    /// back.
    pub fn turn_bone3(&mut self, id: EntityId, bone: &str, turn: Option<V3>) -> Result<(), String> {
        self.check_bone3(id, bone)?;
        if let Some(playing) = self.playing3(id) {
            playing.turned.retain(|t| t.bone != bone);
            playing.turned.extend(turn.map(|turn| Turned {
                bone: bone.to_string(),
                turn,
            }));
        }
        Ok(())
    }

    /// How far into what it plays `id` is, in seconds.
    pub fn animation_at3(&self, id: EntityId) -> Option<f32> {
        let model = self.in3d(id)?.model.as_ref()?;
        Some(model.playing.as_deref().map_or(0.0, Playing3::at))
    }

    /// How fast what `id` plays goes.
    pub fn animation_speed3(&self, id: EntityId) -> Option<f32> {
        let model = self.in3d(id)?.model.as_ref()?;
        Some(model.playing.as_deref().map_or(1.0, |p| p.speed))
    }

    /// Has what `id` plays go `speed` times as fast.
    pub fn set_animation_speed3(&mut self, id: EntityId, speed: f32) -> Result<(), String> {
        if self.moves3(id).is_none() && self.known3(id).is_some() {
            return Err(cant(self, id, "nothing it plays has a speed"));
        }
        if let Some(playing) = self.playing3(id) {
            playing.speed = speed.clamp(SPEEDS[0], SPEEDS[1]);
        }
        Ok(())
    }

    /// Has every model that plays something go on by `seconds`; those that came
    /// to the end of one played once, and which.
    pub(crate) fn step_moves3(&mut self, seconds: f32) -> Vec<(EntityId, String)> {
        let mut ended = Vec::new();
        for id in self.having(Kind::Model3) {
            let model = self.in3d(id).and_then(|is| is.model.as_ref());
            let plays = model.is_some_and(|m| m.playing.is_some() || !m.animation.is_empty());
            if !plays || !self.runs(id) {
                continue;
            }
            let Some(moves) = self.moves3(id).cloned() else {
                continue;
            };
            let Some(mut playing) = self.playing3(id).map(std::mem::take) else {
                continue;
            };
            let came = playing.go_on(&moves, seconds, &|name| self.round3(id, name));
            if let Some(there) = self.playing3(id) {
                *there = playing;
            }
            ended.extend(came.into_iter().map(|name| (id, name)));
        }
        ended
    }

    /// How the bones of the model `id` shows stand, `late` seconds ago: none for
    /// one with nothing done to it, and one without bones.
    pub fn pose3(&self, id: EntityId, late: f32) -> Option<Pose> {
        let model = self.in3d(id)?.model.as_ref()?;
        let moves = self.moves3(id)?;
        let round = |name: &str| self.round3(id, name);
        match &model.playing {
            Some(playing) => Some(playing.pose(moves, late, &round)),
            None if model.animation.is_empty() => None,
            None => Some(Playing3::in_one(&model.animation).pose(moves, 0.0, &round)),
        }
    }

    /// Where the bone `bone` of `id` is in the world.
    pub fn bone_place3(&self, id: EntityId, bone: &str) -> Result<V3, String> {
        self.check_bone3(id, bone)?;
        let found = || {
            let moves = self.moves3(id)?;
            let pose = self.pose3(id, 0.0);
            let pose = pose.unwrap_or_else(|| moves.skeleton.rest());
            let places: Vec<Rows> = moves.skeleton.places(&pose);
            let at = places.get(moves.bone(bone)?)?.map(|row| row[3]);
            Some(self.place3(id)?.point(at))
        };
        found().ok_or_else(|| "it isn't in the level".to_string())
    }
}

#[cfg(test)]
#[path = "moves3_tests.rs"]
pub(crate) mod tests;
