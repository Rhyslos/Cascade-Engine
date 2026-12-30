//! How models with bones stand and move in a 3D level: the animation each plays,
//! eased into from the one before, others played over some of its bones, and what
//! code turns. One place says how a skeleton stands at any moment, in layers,
//! each free to change what the one before it said.

use crate::animation_is::{Facts, MomentAt};
use crate::in3d::{Known3, Place3, V3, along, length};
use crate::kinds::Kind;
use crate::limp3::Limp3;
use crate::mixes::{Mix, Number, Plays};
use crate::model_is::ModelIs;
use crate::reaching3::{Grip3, Limbs, Reaching3, reach_out, turn_by};
use crate::states3::{Knows, Now, Running, States};
use crate::strikes3::{Played, Swinging};
use crate::sways3::Swaying3;
use crate::world::{EntityId, World};
use models::{Animation, Model, Pose, Rows, Skeleton};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// The project's pages of states, by their files' keys.
pub type Pages = BTreeMap<String, Arc<States>>;

/// How long one animation eases into the next as made, in seconds.
pub const EASES: f32 = 0.2;
/// How long how fast a model goes is evened out over, in seconds.
const EVENS: f32 = 0.08;
/// The longest it may take.
pub const MOST_EASE: f32 = 10.0;
/// How fast an animation may be played: a share of how fast it is.
pub const SPEEDS: [f32; 2] = [0.0, 20.0];
/// How many are eased between at once: the oldest goes past them.
const MOST_AT_ONCE: usize = 4;
/// How many are played over bones at once.
const MOST_OVER: usize = 8;
/// Game code hears nothing at an animation's very end but that it ended: what's
/// marked this near it is heard with that.
const END: f32 = 1.0e-3;
/// A moment marked this near a foot coming down is that step's, in seconds.
const OF_STEP: f32 = 0.12;

/// A model's skeleton and animations, by the names code has for them.
#[derive(Debug, Clone, PartialEq)]
pub struct Moves3 {
    /// Its bones, and what hangs on them.
    pub skeleton: Skeleton,
    /// Its animations.
    pub animations: Vec<Animation>,
    /// What each says by itself.
    pub facts: Vec<Facts>,
    /// What its bones are found to be.
    pub limbs: Limbs,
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
        let facts = animations.iter().map(|a| Facts::of(&skeleton, a));
        let mut limbs = Limbs::of(&skeleton);
        limbs.skin = crate::limbs3::skin_of(model, &skeleton, &limbs.rest);
        Some(Self {
            facts: facts.collect(),
            limbs,
            skeleton,
            animations,
        })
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

/// What an animation came to as it went on.
#[derive(Debug, Clone, PartialEq)]
pub enum Came3 {
    /// The end of one that's played once, by its name.
    Ended(String),
    /// What code hears it as.
    Heard(String),
    /// A moment, by its file's key, how strong and where in the level.
    Moment(String, f32, V3),
    /// Something struck, and what with.
    Struck(EntityId, String),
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
    /// How fast it went last, all told.
    #[serde(default)]
    pace: f32,
    /// How fast the state it's of has it go: 1 as made.
    #[serde(default = "as_made")]
    speed: f32,
}

fn as_made() -> f32 {
    1.0
}

impl Play {
    fn new(animation: &str, eases: f32) -> Self {
        Self {
            animation: animation.to_string(),
            at: 0.0,
            eases,
            share: if eases > 0.0 { 0.0 } else { 1.0 },
            pace: 0.0,
            speed: 1.0,
        }
    }

    /// Goes on by `seconds` at `pace`, going `round` or not: the one or two
    /// spells of it that went by, and whether it came to its end.
    fn go_on(&mut self, seconds: f32, pace: f32, long: f32, round: bool) -> ([[f32; 2]; 2], bool) {
        const NONE: [f32; 2] = [0.0; 2];
        let was = self.at;
        self.pace = pace;
        self.at += seconds * pace;
        if round && long > 0.0 {
            let on = self.at < long;
            self.at = self.at.rem_euclid(long);
            let spells = match on {
                true => [[was, self.at], NONE],
                false => [[was, long], [0.0, self.at]],
            };
            return (spells, false);
        }
        self.at = self.at.clamp(0.0, long);
        let ended = was < long && self.at >= long;
        let to = if ended { long + END } else { self.at };
        let spell = if was < long { [was, to] } else { NONE };
        ([spell, NONE], ended)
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
    /// Where it was when it last went on.
    #[serde(skip_serializing_if = "Option::is_none")]
    was: Option<V3>,
    /// How fast it goes, to its right, up and ahead, evened out a little.
    #[serde(skip_serializing_if = "is_still")]
    moving: V3,
    /// What it strikes with now.
    #[serde(skip)]
    swinging: Vec<Swinging>,
    /// What's tried on it on a page of states, in place of what's so.
    #[serde(skip)]
    tried: Option<Box<Knows>>,
    /// Where the page of states it's moved by is.
    #[serde(skip_serializing_if = "Option::is_none")]
    running: Option<Box<Running>>,
    /// The game's own numbers its mixes go by, by their names.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    own: BTreeMap<String, f32>,
    /// What its limbs reach for.
    #[serde(skip_serializing_if = "is_passing")]
    pub(crate) reaching: Option<Box<Reaching3>>,
    /// How it's limp, if any of it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) limp: Option<Box<Limp3>>,
    /// How what sways on it does.
    #[serde(skip)]
    pub(crate) sways: Option<Box<Swaying3>>,
    /// It went on for a tick already.
    #[serde(skip)]
    pub(crate) is_settled: bool,
    /// How it stands as its animations and code have it, once that's asked for:
    /// let go of by all that changes it.
    #[serde(skip)]
    moved: Moved,
}

/// How a model stands as its animations have it, and for what's known of it so.
#[derive(Debug, Default)]
struct Moved(OnceLock<(Arc<Moves3>, Arc<ModelIs>, Pose)>);

impl Clone for Moved {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// It's worked out of all else that's compared.
impl PartialEq for Moved {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Whether there's nothing of `reaching` to keep in a saved game.
fn is_passing(reaching: &Option<Box<Reaching3>>) -> bool {
    reaching.as_ref().is_none_or(|r| r.is_passing())
}

fn is_still(moving: &V3) -> bool {
    *moving == [0.0; 3]
}

impl Default for Playing3 {
    fn default() -> Self {
        Self {
            plays: Vec::new(),
            over: Vec::new(),
            turned: Vec::new(),
            speed: 1.0,
            was: None,
            moving: [0.0; 3],
            swinging: Vec::new(),
            tried: None,
            running: None,
            own: BTreeMap::new(),
            reaching: None,
            limp: None,
            sways: None,
            is_settled: false,
            moved: Moved::default(),
        }
    }
}

/// What went by of an animation: which, the spells of the part of it that's
/// played, and whether it came to its end.
struct Went {
    animation: String,
    spells: [[f32; 2]; 2],
    ended: bool,
    /// Where it is now, in seconds of its file.
    time: f32,
    /// All of the model plays it, not some bones.
    whole: bool,
}

impl Went {
    /// What `went` by of what `plays`, of the animation most is seen of in a mix.
    fn of(plays: &Plays<'_>, at: f32, went: ([[f32; 2]; 2], bool), whole: bool) -> Option<Self> {
        let own = plays.most()?;
        let (spells, ended) = went;
        let from = own.part()[0];
        let time = from + plays.time(at);
        let spells = match plays {
            Plays::One(_) => spells,
            Plays::Mix(_) => {
                let to = if spells[1][1] > 0.0 {
                    spells[1][1]
                } else {
                    spells[0][1]
                };
                let [from, to] = [spells[0][0], to].map(|at| plays.time(at));
                if to >= from {
                    [[from, to], [0.0; 2]]
                } else {
                    [[from, own.long()], [0.0, to]]
                }
            }
        };
        Some(Self {
            animation: own.name.to_string(),
            spells,
            ended,
            time,
            whole,
        })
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
    fn at(&self, known: &Known3) -> f32 {
        let play = self.plays.last();
        play.map_or(0.0, |play| {
            let plays = known.plays_for(&play.animation, |mix| self.numbers(mix));
            plays.map_or(play.at, |plays| plays.time(play.at))
        })
    }

    /// The numbers `mix` goes by now.
    fn numbers(&self, mix: &Mix) -> [f32; 2] {
        crate::mixes::numbers(mix, self.moving, &self.own)
    }

    /// How what's played of all of it, or over `bone`, is: `states` having it
    /// play something, or nothing.
    fn now(&self, known: &Known3, bone: Option<&str>) -> Now {
        let play = match bone {
            None => self.plays.last(),
            Some(bone) => {
                let mut over = self.over.iter().rev();
                over.find(|o| o.bone == bone && !o.leaves).map(|o| &o.play)
            }
        };
        let plays = play.and_then(|play| {
            let plays = known.plays_for(&play.animation, |mix| self.numbers(mix))?;
            Some((
                plays.round(),
                (plays.long() - play.at) / play.pace.max(1.0e-3),
            ))
        });
        match plays {
            Some((true, _)) => Now {
                ended: false,
                left: f32::MAX,
            },
            Some((false, left)) => Now {
                ended: left <= 0.0,
                left,
            },
            // Over some bones it's gone as it ends.
            None => Now {
                ended: bone.is_some(),
                left: 0.0,
            },
        }
    }

    /// Plays what the page of states `states` says after `seconds` more, for a
    /// model with what's `known` of it that it `knows` so of. `eases` says how long
    /// each animation is eased into of itself.
    fn go_by(
        &mut self,
        states: &States,
        (known, knows): (&Known3, &Knows),
        eases: &dyn Fn(&str) -> f32,
        seconds: f32,
    ) {
        let mut running = self.running.take().unwrap_or_default();
        let bone = |n: usize| {
            let part = states.parts.get(n).filter(|_| n > 0);
            part.map(|part| part.bone.as_str())
        };
        let now = |n: usize| {
            let part = states.parts.get(n);
            let state = part.and_then(|part| part.state(running.state(n)));
            let now = self.now(known, bone(n));
            // A state that plays nothing has no end.
            let nothing = state.is_some_and(|state| state.plays.is_empty());
            Now {
                ended: now.ended && !(nothing && !running.is_in_hand(n)),
                ..now
            }
        };
        let mut next = running.clone();
        let goes = next.step(states, knows, &now, seconds);
        for goes in goes {
            let name = goes.state.plays.as_str();
            let mut play = Play::new(name, goes.eases.unwrap_or_else(|| eases(name)));
            (play.at, play.speed) = (goes.starts_at, goes.state.speed);
            match bone(goes.part) {
                None => self.start(play),
                Some(bone) => self.start_over(bone, (!name.is_empty()).then_some(play)),
            }
        }
        running = next;
        self.running = Some(running);
    }

    /// Has code play something itself, over `bone` or all of it, in place of what a
    /// page of states does there; or hands that back.
    fn hand(&mut self, states: Option<&States>, bone: Option<&str>, to_code: bool) -> bool {
        let Some(states) = states else {
            return false;
        };
        let part = match bone {
            None => Some(0),
            Some(bone) => {
                let parts = states.parts.iter().skip(1);
                parts
                    .into_iter()
                    .position(|p| p.bone == bone)
                    .map(|n| n + 1)
            }
        };
        if let Some(n) = part {
            self.running.get_or_insert_default().hand(n, to_code);
        }
        part.is_some()
    }

    /// Notes how fast its model goes, of itself: all the way after a moment.
    fn goes(&mut self, moving: V3, seconds: f32) {
        let share = (seconds / EVENS).min(1.0);
        for (was, now) in self.moving.iter_mut().zip(moving) {
            *was += (now - *was) * share;
            if (now - *was).abs() < 1.0e-3 {
                *was = now;
            }
        }
    }

    /// Eases into `animation` over `eases` seconds.
    fn ease_into(&mut self, animation: &str, eases: f32) {
        self.start(Play::new(animation, eases));
    }

    /// Has `play` be played over the bone `bone` in place of what is, or nothing.
    fn start_over(&mut self, bone: &str, play: Option<Play>) {
        self.moved = Moved::default();
        for over in self.over.iter_mut().filter(|o| o.bone == bone) {
            over.leaves = true;
        }
        self.over.extend(play.map(|play| Over {
            bone: bone.to_string(),
            play,
            leaves: false,
        }));
        let past = self.over.len().saturating_sub(MOST_OVER);
        self.over.drain(..past);
    }

    /// Eases into `play`.
    fn start(&mut self, play: Play) {
        self.moved = Moved::default();
        self.plays.push(play);
        let past = self.plays.len().saturating_sub(MOST_AT_ONCE);
        self.plays.drain(..past);
    }

    /// Goes on by `seconds`: what went by of each that's not on its way out.
    fn go_on(&mut self, known: &Known3, seconds: f32) -> Vec<Went> {
        self.moved = Moved::default();
        let speed = self.speed;
        let going = self.moving[0].hypot(self.moving[2]);
        let (moving, own) = (self.moving, std::mem::take(&mut self.own));
        let plays_now =
            |name: &str| known.plays_for(name, |mix| crate::mixes::numbers(mix, moving, &own));
        let mut went = Vec::new();
        let last = self.plays.len().saturating_sub(1);
        for (n, play) in self.plays.iter_mut().enumerate() {
            play.ease_on(seconds);
            let Some(plays) = plays_now(&play.animation) else {
                continue;
            };
            let pace = plays.pace(going) * speed * play.speed;
            let by = play.go_on(seconds, pace, plays.long(), plays.round());
            if n == last {
                went.extend(Went::of(&plays, play.at, by, true));
            }
        }
        // Nothing's seen of those under one that's all the way in.
        if let Some(whole) = self.plays.iter().rposition(|play| play.share >= 1.0) {
            self.plays.drain(..whole);
        }
        self.over.retain_mut(|over| {
            let Some(plays) = plays_now(&over.play.animation) else {
                return false;
            };
            let eases = over.play.eases.max(1.0e-3);
            // What's over some bones keeps step with nothing.
            let pace = match &plays {
                Plays::One(own) => own.is.speed,
                Plays::Mix(_) => plays.pace(going),
            };
            let pace = pace * speed * over.play.speed;
            let (spells, ended) = over.play.go_on(seconds, pace, plays.long(), plays.round());
            if over.leaves {
                over.play.share -= seconds / eases;
                return over.play.share > 0.0;
            }
            over.play.ease_on(seconds);
            went.extend(Went::of(&plays, over.play.at, (spells, ended), false));
            if !ended && !plays.round() {
                // Played once, it has eased out as it ends.
                let left = (plays.long() - over.play.at) / pace.max(1.0e-3);
                over.play.share = over.play.share.min(left / eases);
            }
            !ended
        });
        self.own = own;
        went
    }

    /// How the skeleton stands, `late` seconds ago, `grips` being what's there for
    /// its hands to hold.
    pub fn pose(&self, known: &Known3, late: f32, grips: &[Grip3]) -> Pose {
        let mut pose = self.standing(known, late, grips);
        if let Some((limp, moves)) = self.limp.as_deref().zip(known.moves.as_deref()) {
            limp.pose(moves, &mut pose, late);
        }
        if let Some(sways) = self.sways.as_deref() {
            sways.pose(known, &mut pose, late);
        }
        pose
    }

    /// The same with none of it limp.
    pub(crate) fn standing(&self, known: &Known3, late: f32, grips: &[Grip3]) -> Pose {
        let mut pose = self.moved(known, late);
        let reaching = self.reaching.as_deref();
        // Nothing's to come of what it's there to hold before its first tick.
        let grips = if self.is_settled { &[] } else { grips };
        let ago = reaching.map_or(0.0, |reaching| reaching.ago(late));
        reach_out(known, &mut pose, reaching, grips, ago);
        pose
    }

    /// How it stands as its animations and code have it, before it reaches for
    /// anything.
    pub(crate) fn moved(&self, known: &Known3, late: f32) -> Pose {
        let Some(moves) = known.moves.as_ref() else {
            return Pose::new();
        };
        if late != 0.0 {
            return self.moved_so(known, moves, late);
        }
        let make = || {
            let pose = self.moved_so(known, moves, 0.0);
            (moves.clone(), known.is.clone(), pose)
        };
        let (of, is, pose) = self.moved.0.get_or_init(make);
        if Arc::ptr_eq(of, moves) && Arc::ptr_eq(is, &known.is) {
            pose.clone()
        } else {
            // Its file was read again since.
            self.moved_so(known, moves, 0.0)
        }
    }

    /// The same, worked out anew for a model that `moves` so.
    fn moved_so(&self, known: &Known3, moves: &Moves3, late: f32) -> Pose {
        let skeleton = &moves.skeleton;
        let one = |play: &Play| {
            let plays = known.plays_for(&play.animation, |mix| self.numbers(mix));
            let Some(plays) = plays else {
                return skeleton.rest();
            };
            let mut at = play.at - late * play.pace;
            if at < 0.0 && plays.round() {
                at += plays.long();
            }
            plays.pose(skeleton, at.max(0.0))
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
                let turn = crate::in3d::Turn3::from_degrees(turned.turn);
                turn_by(skeleton, &mut pose, n, spin(turn.0));
            }
        }
        pose
    }
}

/// The turn `b`, then `a`.
pub(crate) fn after(a: models::Spin, b: models::Spin) -> models::Spin {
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
pub(crate) fn back([x, y, z, w]: models::Spin) -> models::Spin {
    [-x, -y, -z, w]
}

/// Where each of a thing's own ways goes, as a spin: `ways` one unit long each.
pub(crate) fn spin(ways: [V3; 3]) -> models::Spin {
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
pub(crate) fn root_spin(root: &Rows) -> models::Spin {
    let ways = [0, 1, 2].map(|way| {
        let way = root.map(|row| row[way]);
        let long = crate::in3d::length(way).max(1.0e-12);
        way.map(|v| v / long)
    });
    spin(ways)
}

/// Why something can't be done with a model's bones, in words for whoever wrote
/// the code.
pub(crate) fn cant(world: &World, id: EntityId, what: &str) -> String {
    let name = world.get(id).map_or("It", |e| e.name.as_str());
    format!(
        "{name} has no model with bones, so {what}. A model with a skeleton in its file has them."
    )
}

/// How much farther than its animations take it something's taken to get, for what
/// its hips sink and what's left of how far an animation travels.
const FARTHER: f32 = 3.0;

impl Known3 {
    /// How far from its place any of its skin gets, at its own size, whatever it
    /// plays, unless it's limp: `held` is how far the farthest corner on each of its
    /// skeleton's hooks is from the bone that's on.
    pub fn farthest(&self, held: &[f32]) -> f32 {
        *self.worked.farthest.get_or_init(|| {
            let far = |moves: &Arc<Moves3>| moves.farthest(held);
            self.moves.as_ref().map_or(f32::INFINITY, far)
        })
    }
}

impl Moves3 {
    fn farthest(&self, held: &[f32]) -> f32 {
        let most = |all: &mut dyn Iterator<Item = V3>, of: fn(V3) -> f32| {
            all.map(of).fold(0.0_f32, f32::max)
        };
        let widest = |[x, y, z]: V3| x.abs().max(y.abs()).max(z.abs());
        // How far each is from the one it's on, and how much bigger, at most.
        let bones = self.skeleton.bones.iter();
        let mut own: Vec<[f32; 2]> = bones
            .map(|bone| [length(bone.stands.at), widest(bone.stands.size)])
            .collect();
        for track in self.animations.iter().flat_map(|one| &one.tracks) {
            let Some([far, wide]) = own.get_mut(track.bone) else {
                continue;
            };
            // Between two keys a curve goes past them by no more than the ways into and
            // out of them take it.
            let long = track.times.windows(2).map(|w| w[1] - w[0]);
            let long = long.fold(0.0, f32::max);
            let widest_of = |all: &[V3], of: fn(V3) -> f32| match track.between {
                models::Between::Curve => {
                    let part = |n: usize| all.iter().skip(n).step_by(3).copied();
                    let ways = most(&mut part(0).chain(part(2)), of);
                    most(&mut part(1), of) + 0.3 * long * ways
                }
                _ => most(&mut all.iter().copied(), of),
            };
            match &track.moves {
                models::Moves::At(all) => *far = far.max(widest_of(all, length)),
                models::Moves::Size(all) => *wide = wide.max(widest_of(all, widest)),
                models::Moves::Turn(_) => {}
            }
        }
        let root = &self.skeleton.root;
        let wide = root.iter().map(|[x, y, z, _]| x * x + y * y + z * z);
        let root = [length(root.map(|row| row[3])), wide.sum::<f32>().sqrt()];
        // The same from the model's place.
        let mut all: Vec<[f32; 2]> = Vec::with_capacity(own.len());
        for (bone, [far, wide]) in self.skeleton.bones.iter().zip(own) {
            let on = bone.on.and_then(|on| all.get(on)).unwrap_or(&root);
            all.push([on[0] + on[1] * far, on[1] * wide]);
        }
        let hooks = self.skeleton.hooks.iter().zip(held).map(|(hook, held)| {
            let on = hook.bone.and_then(|bone| all.get(bone)).unwrap_or(&root);
            on[0] + on[1] * held
        });
        let bones = all.iter().map(|[far, _]| *far);
        FARTHER * hooks.chain(bones).fold(root[0], f32::max)
    }
}

/// Where each model's bones are, and when it last changed then.
type KeptBones = BTreeMap<EntityId, (u64, Arc<Vec<Rows>>)>;

/// Where the bones of models are, each till its model changes. Not copied with
/// the world.
#[derive(Debug, Default)]
pub(crate) struct Bones3(Mutex<KeptBones>);

impl Clone for Bones3 {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Bones3 {
    /// How many models' are kept at most.
    const MOST: usize = 4096;

    fn all(&self) -> MutexGuard<'_, KeptBones> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Those of `id`, last changed at `stamp`, if they're kept.
    fn of(&self, id: EntityId, stamp: u64) -> Option<Arc<Vec<Rows>>> {
        let all = self.all();
        let (was, places) = all.get(&id)?;
        (*was == stamp).then(|| places.clone())
    }

    fn keep(&self, id: EntityId, stamp: u64, places: Arc<Vec<Rows>>) {
        let mut all = self.all();
        if all.len() >= Self::MOST {
            all.clear();
        }
        all.insert(id, (stamp, places));
    }

    /// Lets go of them all, as something else they're worked out of changed.
    pub(crate) fn forget(&mut self) {
        self.all().clear();
    }
}

impl World {
    /// The bones and animations of the model `id` shows, if it has any.
    pub fn moves3(&self, id: EntityId) -> Option<&Arc<Moves3>> {
        self.known3(id)?.moves.as_ref()
    }

    /// What `id` plays now, by its name: none for nothing.
    pub fn animation3(&self, id: EntityId) -> Option<&str> {
        let model = self.in3d(id)?.model.as_ref()?;
        let playing = model.playing.as_deref();
        let name = playing.map_or(model.animation.as_str(), Playing3::animation);
        Some(name).filter(|name| !name.is_empty())
    }

    /// Has all that start in an animation of the model `file` that `renames`
    /// names, old to new, start in it still: whether any does.
    pub fn rename_animations3(&mut self, file: &str, renames: &BTreeMap<String, String>) -> bool {
        let mut changed = false;
        for id in self.having(Kind::Model3) {
            let model = self.in3d(id).and_then(|is| is.model.as_ref());
            let model = model.filter(|model| model.file == file);
            let Some(now) = model.and_then(|model| renames.get(&model.animation)) else {
                continue;
            };
            let entity = self.get_mut(id).and_then(|e| e.in3d.as_mut());
            if let Some(model) = entity.and_then(|is| is.model.as_mut()) {
                model.animation.clone_from(now);
                changed = true;
            }
        }
        changed
    }

    pub(crate) fn playing3(&mut self, id: EntityId) -> Option<&mut Playing3> {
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
        let eases = eases.unwrap_or_else(|| self.eases3(id, name));
        let eases = eases.clamp(0.0, MOST_EASE);
        let states = self.page3(id).cloned();
        let Some(playing) = self.playing3(id) else {
            return Ok(());
        };
        if name.is_empty() && playing.hand(states.as_deref(), None, false) {
            return Ok(());
        }
        if again || playing.animation() != name {
            playing.ease_into(name, eases);
            playing.hand(states.as_deref(), None, true);
        }
        Ok(())
    }

    /// The project's pages of states, as the world knows them.
    pub fn pages3(&self) -> &Arc<Pages> {
        &self.states3
    }

    /// Lets the world know the project's pages of states.
    pub fn set_pages3(&mut self, pages: Arc<Pages>) {
        self.states3 = pages;
    }

    /// The page of states the model `id` is moved by, if there's one.
    pub fn page3(&self, id: EntityId) -> Option<&Arc<States>> {
        self.states3.get(&self.in3d(id)?.model.as_ref()?.states)
    }

    /// Where the page of states the model `id` is moved by is.
    pub fn running3(&self, id: EntityId) -> Option<&Running> {
        let model = self.in3d(id)?.model.as_ref()?;
        model.playing.as_deref()?.running.as_deref()
    }

    /// Asks the page of states the model `id` is moved by for `ask`: it waits a
    /// moment for an arrow it can take.
    pub fn ask3(&mut self, id: EntityId, ask: &str) -> Result<(), String> {
        let name = self.get(id).map_or("It", |e| e.name.as_str());
        let Some(page) = self.page3(id) else {
            return Err(format!(
                "{name} isn't moved by a page of states, so {ask} can't be asked of it. Choose one on its Model card, under Moved by."
            ));
        };
        if !page.asks.iter().any(|own| own == ask) {
            let own = match page.asks.join(", ") {
                own if own.is_empty() => "Nothing can be asked for there yet".to_string(),
                own => format!("It has {own}"),
            };
            return Err(format!(
                "The page of states {name} is moved by has no {ask} to ask for. {own}."
            ));
        }
        if let Some(playing) = self.playing3(id) {
            playing.running.get_or_insert_default().ask(ask);
        }
        Ok(())
    }

    /// Has the page of states the model `id` is moved by know what `knows` says,
    /// whatever's so: to try it.
    pub fn try_page3(&mut self, id: EntityId, knows: &Knows) {
        if let Some(playing) = self.playing3(id) {
            playing.tried = Some(Box::new(knows.clone()));
        }
    }

    /// Has what models play go on by `seconds`, and nothing else: to try it.
    pub fn step_tried3(&mut self, seconds: f32) {
        self.step_moves3(seconds);
        self.reach3(seconds);
    }

    /// What the page of states the model `id` is moved by knows of it, `own` being
    /// the game's own numbers.
    fn knows3(&self, id: EntityId, moving: V3, own: &BTreeMap<String, f32>) -> Knows {
        let mut on = Some(id);
        let mut going = None;
        while let Some(at) = on.filter(|_| going.is_none()) {
            let character = self.in3d(at).and_then(|is| is.character.as_ref());
            going = character.and_then(|c| c.going);
            on = self.get(at).and_then(|entity| entity.parent());
        }
        Knows {
            moving,
            // What isn't a character stands where it is.
            ground: going.is_none_or(|goes| goes.ground),
            swims: going.is_some_and(|goes| goes.swims),
            crouches: going.is_some_and(|goes| goes.low),
            own: own.clone(),
        }
    }

    /// How long `id` eases into the animation `name`: as that says, or its Model
    /// card.
    fn eases3(&self, id: EntityId, name: &str) -> f32 {
        let known = self.known3(id).and_then(|known| known.own(name)?.is.eases);
        let card = || self.in3d(id)?.model.as_ref().map(|m| m.eases);
        known.or_else(card).unwrap_or(EASES)
    }

    fn check_animation3(&self, id: EntityId, name: &str) -> Result<(), String> {
        let known = self.known3(id).filter(|known| known.moves.is_some());
        let Some(known) = known else {
            // One that's still being read is found out about later.
            let shows = self.in3d(id).is_some_and(|is| is.model.is_some());
            return match shows && self.known3(id).is_none() {
                true => Ok(()),
                false => Err(cant(self, id, &format!("it can't play {name}"))),
            };
        };
        if name.is_empty() || known.own(name).is_some() || known.is.mixes.contains_key(name) {
            return Ok(());
        }
        let own: Vec<&str> = known.all_names().collect();
        let who = self.get(id).map_or("It", |e| e.name.as_str());
        Err(match own.as_slice() {
            [] => format!("{who}'s model has no animations, so it can't play {name}."),
            own => format!(
                "{who}'s model has no animation called {name}. It has {}.",
                own.join(", ")
            ),
        })
    }

    pub(crate) fn check_bone3(&self, id: EntityId, bone: &str) -> Result<(), String> {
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
        let eases = self.eases3(id, name);
        let states = self.page3(id).cloned();
        let Some(playing) = self.playing3(id) else {
            return Ok(());
        };
        let there = |o: &&mut Over| o.bone == bone && !o.leaves && o.play.animation == name;
        if playing.over.iter_mut().find(there).is_some() {
            return Ok(());
        }
        playing.start_over(bone, Some(Play::new(name, eases)));
        playing.hand(states.as_deref(), Some(bone), true);
        Ok(())
    }

    /// Has what `id` plays over the bone `bone` ease out.
    pub fn stop_over3(&mut self, id: EntityId, bone: &str) -> Result<(), String> {
        self.check_bone3(id, bone)?;
        let states = self.page3(id).cloned();
        if let Some(playing) = self.playing3(id) {
            playing.start_over(bone, None);
            playing.hand(states.as_deref(), Some(bone), false);
        }
        Ok(())
    }

    /// Turns the bone `bone` of `id` by `turn`, in degrees about the model's own
    /// right, up and forward, from however its animation has it: none hands it
    /// back.
    pub fn turn_bone3(&mut self, id: EntityId, bone: &str, turn: Option<V3>) -> Result<(), String> {
        self.check_bone3(id, bone)?;
        if let Some(playing) = self.playing3(id) {
            playing.moved = Moved::default();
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
        let known = self.known3(id);
        let playing = model.playing.as_deref().zip(known);
        Some(playing.map_or(0.0, |(playing, known)| playing.at(known)))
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

    /// How fast the model `id` goes, to its right, up and ahead, in metres a
    /// second: as its character does, or as far as it came since it `was`
    /// somewhere.
    fn going3(&self, id: EntityId, was: Option<V3>, seconds: f32) -> V3 {
        let Some(place) = self.place3(id) else {
            return [0.0; 3];
        };
        let own = |moving: V3| {
            let along = |way: V3| (0..3).map(|n| moving[n] * way[n]).sum::<f32>();
            place.turn.0.map(along)
        };
        let mut on = Some(id);
        while let Some(at) = on {
            let character = self.in3d(at).and_then(|is| is.character.as_ref());
            if let Some(goes) = character.and_then(|c| c.going) {
                return own(goes.moving);
            }
            on = self.get(at).and_then(|entity| entity.parent());
        }
        let was = was.unwrap_or(place.at);
        own([0, 1, 2].map(|n| (place.at[n] - was[n]) / seconds.max(1.0e-6)))
    }

    /// The game's own numbers that what models play goes by, each a field of a
    /// component, `Hero.aims`, by whose model it is.
    pub(crate) fn wanted_numbers3(&self) -> Vec<(EntityId, String)> {
        let mut wanted = Vec::new();
        for id in self.having(Kind::Model3) {
            let Some(known) = self.known3(id) else {
                continue;
            };
            let page = self.page3(id).filter(|_| self.runs(id));
            let of_page = page.iter().flat_map(|page| page.own_numbers());
            wanted.extend(of_page.map(|name| (id, name.to_string())));
            if known.is.mixes.is_empty() {
                continue;
            }
            let playing = self
                .in3d(id)
                .and_then(|is| is.model.as_ref()?.playing.as_deref());
            let Some(playing) = playing.filter(|_| self.runs(id)) else {
                continue;
            };
            let over = playing.over.iter().map(|over| &over.play);
            for play in playing.plays.iter().chain(over) {
                let mix = known.is.mixes.get(&play.animation);
                for number in mix.into_iter().flat_map(Mix::numbers) {
                    if let Number::Own(name) = number {
                        wanted.push((id, name.clone()));
                    }
                }
            }
        }
        wanted
    }

    /// Notes one of the game's own numbers for the model `id`.
    pub(crate) fn set_number3(&mut self, id: EntityId, name: String, value: f32) {
        if let Some(playing) = self.playing3(id) {
            playing.moved = Moved::default();
            playing.own.insert(name, value);
        }
    }

    /// Has every model that plays something go on by `seconds`: what each came
    /// to.
    pub(crate) fn step_moves3(&mut self, seconds: f32) -> Vec<(EntityId, Came3)> {
        let mut all = Vec::new();
        for id in self.having(Kind::Model3) {
            let model = self.in3d(id).and_then(|is| is.model.as_ref());
            let plays = model.is_some_and(|m| {
                m.playing.is_some() || !m.animation.is_empty() || !m.states.is_empty()
            });
            if !plays || !self.runs(id) {
                continue;
            }
            let Some(known) = self.known3(id).filter(|k| k.moves.is_some()).cloned() else {
                continue;
            };
            // All limp, it stays as it was.
            if self.is_all_limp3(id) {
                continue;
            }
            let Some(mut playing) = self.playing3(id).map(std::mem::take) else {
                continue;
            };
            let going = self.going3(id, playing.was, seconds);
            playing.was = self.place3(id).map(|place| place.at);
            playing.goes(going, seconds);
            if let Some(tried) = &playing.tried {
                (playing.moving, playing.own) = (tried.moving, tried.own.clone());
            }
            if let Some(states) = self.page3(id).cloned() {
                let knows = match playing.tried.as_deref() {
                    Some(tried) => tried.clone(),
                    None => self.knows3(id, playing.moving, &playing.own),
                };
                let eases = |name: &str| self.eases3(id, name);
                playing.go_by(&states, (&known, &knows), &eases, seconds);
            }
            let went = playing.go_on(&known, seconds);
            let share = playing.plays.last().map_or(1.0, Play::seen);
            let mut swinging = std::mem::take(&mut playing.swinging);
            if let Some(there) = self.playing3(id) {
                *there = playing;
            }
            let own = went.iter().filter_map(|w| {
                let own = known.own(&w.animation)?;
                let from = own.part()[0];
                let spells = w.spells.map(|spell| spell.map(|at| from + at));
                Some((own, spells, w.time))
            });
            let own: Vec<Played<'_>> = own.collect();
            for (what, with) in self.strikes3(id, &known, &own, &mut swinging) {
                all.push((id, Came3::Struck(what, with)));
            }
            for went in went {
                self.lead3(id, &known, &went, share, seconds);
                self.came_to(id, &known, &went, &mut all);
            }
            self.swing3(id, swinging);
        }
        all
    }

    /// Has `id` be in the middle of `swinging`.
    pub(crate) fn swing3(&mut self, id: EntityId, swinging: Vec<Swinging>) {
        if swinging.is_empty() {
            return;
        }
        if let Some(playing) = self.playing3(id) {
            playing.swinging = swinging;
        }
    }

    /// What `id` is in the middle of striking with.
    pub(crate) fn swinging3(&self, id: EntityId) -> &[Swinging] {
        let model = self.in3d(id).and_then(|is| is.model.as_ref());
        let playing = model.and_then(|model| model.playing.as_deref());
        playing.map_or(&[], |playing| &playing.swinging)
    }

    /// Moves the body of the model `id` along as far as what `went` by of an
    /// animation that does so carries it, by the `share` that's seen of it: its
    /// character, or itself.
    fn lead3(&mut self, id: EntityId, known: &Known3, went: &Went, share: f32, seconds: f32) {
        let own = known.own(&went.animation);
        let own = own.filter(|own| went.whole && own.is.moves_body && own.facts.travels.is_some());
        let Some((own, place)) = own.zip(self.place3(id)) else {
            return;
        };
        let long = own.long();
        let by = went.spells.iter().fold([0.0; 3], |all, spell| {
            let by = own.carries(spell.map(|at| at.min(long)));
            along(all, by, share)
        });
        let by = place.turn.turn(by.map(|v| v * place.size));
        let mut on = Some(id);
        while let Some(at) = on {
            let character = self.get_mut(at).and_then(|e| e.in3d.as_mut());
            if let Some(character) = character.and_then(|is| is.character.as_mut()) {
                let goes = character.going.get_or_insert_default();
                goes.led = Some(by.map(|v| v / seconds.max(1.0e-6)));
                return;
            }
            on = self.get(at).and_then(|entity| entity.parent());
        }
        let to = Place3 {
            at: along(place.at, by, 1.0),
            ..place
        };
        self.put3(id, &to);
    }

    /// Adds what `id` came to in what `went` by of an animation.
    fn came_to(
        &mut self,
        id: EntityId,
        known: &Known3,
        went: &Went,
        all: &mut Vec<(EntityId, Came3)>,
    ) {
        let Some(own) = known.own(&went.animation) else {
            return;
        };
        let from = own.part()[0];
        let by = |at: f32| {
            let is_in = |[a, b]: &[f32; 2]| (from + a..from + b).contains(&at);
            went.spells.iter().any(is_in)
        };
        for heard in own
            .is
            .hears
            .iter()
            .filter(|heard| by(heard.at) && !heard.name.is_empty())
        {
            all.push((id, Came3::Heard(heard.name.clone())));
        }
        let near = |a: f32, b: f32| (a - b).abs() <= OF_STEP;
        for moment in own.is.moments.iter().filter(|moment| by(moment.at)) {
            if !moment.hears.is_empty() {
                all.push((id, Came3::Heard(moment.hears.clone())));
            }
            let is_step = own
                .steps()
                .any(|(at, foot)| foot == moment.bone && near(at, moment.at));
            let at = match moment.bone.as_str() {
                "" => self.place3(id).map(|place| place.at),
                bone => self.bone_place3(id, bone).ok(),
            };
            let Some(at) = at else {
                continue;
            };
            let trodden = is_step.then(|| self.trodden3(id, at)).flatten();
            let key = trodden.unwrap_or_else(|| moment.moment.clone());
            all.push((id, Came3::Moment(key, moment.strength, at)));
        }
        if went.whole && self.materials.any_steps() {
            for (at, foot) in own.steps().filter(|(at, _)| by(*at)) {
                let of = |m: &MomentAt| m.bone == foot && near(at, m.at);
                if own.is.moments.iter().any(of) {
                    continue;
                }
                let Ok(at) = self.bone_place3(id, foot) else {
                    continue;
                };
                if let Some(key) = self.trodden3(id, at) {
                    all.push((id, Came3::Moment(key, 1.0, at)));
                }
            }
        }
        if went.ended {
            all.push((id, Came3::Ended(went.animation.clone())));
        }
    }

    /// How the bones of the model `id` shows stand, `late` seconds ago: none for
    /// one with nothing done to it, and one without bones.
    pub fn pose3(&self, id: EntityId, late: f32) -> Option<Pose> {
        let model = self.in3d(id)?.model.as_ref()?;
        let known = self.known3(id).filter(|known| known.moves.is_some())?;
        let grips = self.grips3.get(&id).map_or(&[][..], Vec::as_slice);
        match &model.playing {
            Some(playing) => Some(playing.pose(known, late, grips)),
            None if model.animation.is_empty() && grips.is_empty() => None,
            None => Some(Playing3::in_one(&model.animation).pose(known, 0.0, grips)),
        }
    }

    /// Where each bone of the model `id` shows is in it, `late` seconds ago: none for
    /// one with nothing done to it, and one without bones.
    pub fn bones_of3(&self, id: EntityId, late: f32) -> Option<Arc<Vec<Rows>>> {
        let model = self.in3d(id)?.model.as_ref()?;
        let does = model.playing.is_some() || !model.animation.is_empty();
        if !does && !self.grips3.contains_key(&id) {
            return None;
        }
        if late == 0.0 {
            return self.bones3(id);
        }
        let skeleton = &self.moves3(id)?.skeleton;
        Some(Arc::new(skeleton.places(&self.pose3(id, late)?)))
    }

    /// Whether what the model `id` shows may be anywhere, some of it being limp.
    pub fn strays3(&self, id: EntityId) -> bool {
        let model = self.in3d(id).and_then(|is| is.model.as_ref());
        let playing = model.and_then(|model| model.playing.as_deref());
        playing.is_some_and(|playing| playing.limp.is_some())
    }

    /// Where each bone of the model `id` shows is in it now: none for one without
    /// bones. Kept till it changes.
    pub(crate) fn bones3(&self, id: EntityId) -> Option<Arc<Vec<Rows>>> {
        let moves = self.moves3(id)?;
        let stamp = self.stamps.of(id.slot());
        // What's there to hold isn't its own, and may be in its hands before its
        // first tick.
        let is_own = !self.grips3.contains_key(&id);
        if let Some(kept) = self.bones3.of(id, stamp).filter(|_| is_own) {
            return Some(kept);
        }
        let pose = self.pose3(id, 0.0);
        let pose = pose.unwrap_or_else(|| moves.skeleton.rest());
        let places = Arc::new(moves.skeleton.places(&pose));
        if is_own {
            self.bones3.keep(id, stamp, places.clone());
        }
        Some(places)
    }

    /// Where the bone `bone` of `id` is in the world.
    pub fn bone_place3(&self, id: EntityId, bone: &str) -> Result<V3, String> {
        self.check_bone3(id, bone)?;
        let found = || {
            let bone = self.moves3(id)?.bone(bone)?;
            let at = self.bones3(id)?.get(bone)?.map(|row| row[3]);
            Some(self.place3(id)?.point(at))
        };
        found().ok_or_else(|| "it isn't in the level".to_string())
    }
}

#[cfg(test)]
#[path = "moves3_tests.rs"]
pub(crate) mod tests;
