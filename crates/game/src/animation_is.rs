//! How one of a model's animations is, for every one of the model: which part of
//! it's played, how fast, whether it goes round, and what happens on the way.
//! And what the animation says by itself: where each foot is down, and how fast
//! it goes over the ground.

use crate::in3d::{Known3, V3};
use crate::moves3::Moves3;
use crate::strikes3::StrikeAt;
use models::{Animation, Moves, Pose, Rows, Skeleton, Stand};
use serde::{Deserialize, Serialize};

/// How fast an animation may be made to go: a share of how fast its file has it.
pub const PACES: [f32; 2] = [0.05, 20.0];
/// The least of an animation that's played, in seconds.
pub const LEAST: f32 = 0.02;
/// The fastest one may go over the ground, in metres a second.
pub const MOST_GOES: f32 = 100.0;
/// The most of each kind of thing that happens in one.
pub const MOST_MARKS: usize = 64;

/// An animation whose end is this near its start goes round by itself.
const MEETS: f32 = 0.02;
/// How often it's looked at for its feet, a second, and how often at most.
const LOOKS: f32 = 60.0;
const MOST_LOOKS: usize = 600;
/// A foot this near its lowest is down: a share of how high the skeleton is,
/// and of how high the foot's lifted.
const LOW: f32 = 0.02;
const LIFTED: f32 = 0.12;
/// Feet that never come this near where they stand at rest are in the air.
const IN_AIR: f32 = 0.08;
/// A foot's up or down for no less than this, in seconds.
const BLINK: f32 = 0.05;
/// How far over a skeleton's lowest bone is near the ground: a share of how high
/// it is.
const BY_GROUND: f32 = 0.15;
/// One that ends this far from where it starts travels: a share of how high the
/// skeleton is.
const TRAVELS: f32 = 0.1;

/// While a foot is down.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Down {
    /// The foot's bone.
    pub bone: String,
    /// From when, in seconds of its file.
    #[serde(with = "crate::short")]
    pub from: f32,
    /// Until when.
    #[serde(with = "crate::short")]
    pub to: f32,
}

/// A moment played on the way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct MomentAt {
    /// When, in seconds of its file.
    #[serde(with = "crate::short")]
    pub at: f32,
    /// The moment file's key.
    pub moment: String,
    /// How strong it is, times its own.
    #[serde(with = "crate::short")]
    pub strength: f32,
    /// The bone it's at: empty for where the model is.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bone: String,
    /// What code hears it as too: empty for nothing.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hears: String,
}

impl Default for MomentAt {
    fn default() -> Self {
        Self {
            at: 0.0,
            moment: String::new(),
            strength: 1.0,
            bone: String::new(),
            hears: String::new(),
        }
    }
}

/// Something game code hears on the way.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeardAt {
    /// When, in seconds of its file.
    #[serde(with = "crate::short")]
    pub at: f32,
    /// What code hears it as.
    pub name: String,
}

/// How an animation is, for every one of its model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct AnimationIs {
    /// What code calls it: empty for its file's own name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The animation of its file it's another cut from, by the file's name for
    /// it: empty for that one itself.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cut_from: String,
    /// Where in its file it starts, in seconds.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub from: f32,
    /// Where it ends: none for its file's end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<f32>,
    /// Whether it goes round and round: none for if it ends as it starts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<bool>,
    /// How fast it goes: 1 as in its file.
    #[serde(with = "crate::short", skip_serializing_if = "is_one")]
    pub speed: f32,
    /// How long it's eased into, in seconds: none for as each Model card says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eases: Option<f32>,
    /// How fast it goes over the ground, in metres a second: none for as its
    /// feet say, 0 for it to keep step with nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goes: Option<f32>,
    /// While each foot is down: none for as it's found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feet: Option<Vec<Down>>,
    /// The moments played on the way.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moments: Vec<MomentAt>,
    /// What code hears on the way.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hears: Vec<HeardAt>,
    /// What strikes on the way.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strikes: Vec<StrikeAt>,
    /// It moves its model's whole body along, as a climb or a roll does.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub moves_body: bool,
}

fn is_nothing(v: &f32) -> bool {
    *v == 0.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

/// One nothing was said of.
static AS_MADE: AnimationIs = AnimationIs {
    name: String::new(),
    cut_from: String::new(),
    from: 0.0,
    to: None,
    round: None,
    speed: 1.0,
    eases: None,
    goes: None,
    feet: None,
    moments: Vec::new(),
    hears: Vec::new(),
    strikes: Vec::new(),
    moves_body: false,
};

impl Default for AnimationIs {
    fn default() -> Self {
        AS_MADE.clone()
    }
}

/// `value` between `ends`, or `or` if it's no number.
fn within(value: f32, ends: [f32; 2], or: f32) -> f32 {
    if value.is_finite() {
        value.clamp(ends[0], ends[1])
    } else {
        or
    }
}

impl AnimationIs {
    /// What code calls it, kept by `key`.
    pub fn called<'a>(&'a self, key: &'a str) -> &'a str {
        if self.name.is_empty() {
            key
        } else {
            &self.name
        }
    }

    /// All that code hears on the way.
    pub fn heard(&self) -> impl Iterator<Item = &str> {
        let own = self.hears.iter().map(|heard| heard.name.as_str());
        let more = self.moments.iter().map(|moment| moment.hears.as_str());
        own.chain(more).filter(|name| !name.is_empty())
    }

    /// Whether nothing's said of it.
    pub fn is_as_made(&self) -> bool {
        *self == AS_MADE
    }

    /// Every number brought to one it can have.
    pub fn tidy(&mut self) {
        const EVER: [f32; 2] = [0.0, 3_600.0];
        self.from = within(self.from, EVER, 0.0);
        self.to = self.to.filter(|to| to.is_finite() && *to > self.from);
        self.speed = within(self.speed, PACES, 1.0);
        let most = crate::moves3::MOST_EASE;
        self.eases = self.eases.map(|e| within(e, [0.0, most], 0.0));
        self.goes = self.goes.map(|g| within(g, [0.0, MOST_GOES], 0.0));
        for foot in self.feet.iter_mut().flatten() {
            foot.from = within(foot.from, EVER, 0.0);
            foot.to = within(foot.to, EVER, 0.0).max(foot.from);
        }
        for moment in &mut self.moments {
            moment.at = within(moment.at, EVER, 0.0);
            moment.strength = within(moment.strength, [0.0, crate::moments::STRONGEST], 1.0);
        }
        for heard in &mut self.hears {
            heard.at = within(heard.at, EVER, 0.0);
        }
        self.feet.iter_mut().for_each(|f| f.truncate(MOST_MARKS));
        self.strikes.iter_mut().for_each(StrikeAt::tidy);
        self.strikes.truncate(MOST_MARKS);
        self.moments.truncate(MOST_MARKS);
        self.hears.truncate(MOST_MARKS);
    }
}

/// What an animation says by itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    /// It ends as it starts.
    pub round: bool,
    /// While each foot is down, each foot's one after another.
    pub feet: Vec<Down>,
    /// How fast it goes over the ground: to its right and ahead, in metres a
    /// second.
    pub goes: [f32; 2],
    /// What carries the model along, if it ends elsewhere than it starts.
    pub travels: Option<Travels>,
}

/// How a model's carried along by an animation of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Travels {
    /// The bone that carries all the others.
    pub bone: usize,
    /// Where one along each way of what that bone's on goes in the model, and
    /// the other way round.
    out: [V3; 3],
    back: [V3; 3],
}

/// `ways` shared out by `by`.
pub(crate) fn mixed(ways: &[V3; 3], by: V3) -> V3 {
    [0, 1, 2].map(|n| ways[0][n] * by[0] + ways[1][n] * by[1] + ways[2][n] * by[2])
}

/// What takes back what `ways` does: none if it can't be.
pub(crate) fn turned_back(ways: &[V3; 3]) -> Option<[V3; 3]> {
    let cross = |a: V3, b: V3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let [a, b, c] = *ways;
    let rows = [cross(b, c), cross(c, a), cross(a, b)];
    let whole = a[0] * rows[0][0] + a[1] * rows[0][1] + a[2] * rows[0][2];
    if whole.abs() < 1.0e-20 {
        return None;
    }
    Some([0, 1, 2].map(|n| rows.map(|row| row[n] / whole)))
}

/// The bone of `skeleton` that `animation` carries all of it along with, if one
/// does: the first that's moved, with nothing moved beside it.
fn carrier(skeleton: &Skeleton, animation: &Animation) -> Option<usize> {
    let tracks = animation.tracks.iter();
    let moved = tracks.filter(|track| matches!(track.moves, Moves::At(_)));
    let bone = moved.map(|track| track.bone).min()?;
    skeleton.bones.get(bone).map(|_| bone)
}

/// Where one along each way of what a bone's `on` goes in the model of
/// `skeleton`, whose bones are at `places`.
pub(crate) fn ways_on(skeleton: &Skeleton, places: &[Rows], on: Option<usize>) -> [V3; 3] {
    let on = on.and_then(|on| places.get(on));
    let on = on.unwrap_or(&skeleton.root);
    [0, 1, 2].map(|way| on.map(|row| row[way]))
}

impl Travels {
    fn of(skeleton: &Skeleton, animation: &Animation, high: f32) -> Option<Self> {
        let bone = carrier(skeleton, animation)?;
        let places = skeleton.places(&skeleton.rest());
        let out = ways_on(skeleton, &places, skeleton.bones[bone].on);
        let back = turned_back(&out)?;
        let travels = Self { bone, out, back };
        let [x, _, z] = travels.between(skeleton, animation, [0.0, animation.long]);
        (x.hypot(z) > TRAVELS * high).then_some(travels)
    }

    /// Where its bone is at `at` seconds, on what it's on.
    fn at(&self, skeleton: &Skeleton, animation: &Animation, at: f32) -> V3 {
        let mut stand = skeleton.bones[self.bone].stands;
        let mut own = animation.tracks.iter().filter(|t| t.bone == self.bone);
        if let Some(track) = own.find(|t| matches!(t.moves, Moves::At(_))) {
            track.put(at, &mut stand);
        }
        stand.at
    }

    /// How far it carries the model from one time to another, in the model.
    pub fn between(&self, skeleton: &Skeleton, animation: &Animation, [a, b]: [f32; 2]) -> V3 {
        let [a, b] = [a, b].map(|at| self.at(skeleton, animation, at));
        mixed(&self.out, [0, 1, 2].map(|n| b[n] - a[n]))
    }

    /// Takes `by`, in the model, away from where its bone stands in `pose`.
    pub fn less(&self, pose: &mut [Stand], by: V3) {
        let by = mixed(&self.back, by);
        if let Some(stand) = pose.get_mut(self.bone) {
            stand.at = [0, 1, 2].map(|n| stand.at[n] - by[n]);
        }
    }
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

/// The bones of `skeleton` that are feet, the left ones first, none on another:
/// those named so, or hands that reach the ground; or, with none named, whatever
/// ends near it.
pub fn feet_of(skeleton: &Skeleton) -> Vec<usize> {
    let bones = &skeleton.bones;
    let places = skeleton.places(&skeleton.rest());
    let heights = places.iter().map(|place| place[1][3]);
    let lowest = heights.fold(f32::MAX, f32::min);
    let by_ground = lowest + BY_GROUND * high(&places);
    let is_low = |n: usize| places[n][1][3] < by_ground;
    let named = |n: usize| {
        let name = bones[n].name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
        has(&["foot", "ankle", "paw", "hoof"]) || is_low(n) && has(&["hand", "wrist"])
    };
    let on_one = |n: usize, is_one: &dyn Fn(usize) -> bool| {
        let mut up = bones[n].on;
        while let Some(at) = up {
            if is_one(at) {
                return true;
            }
            up = bones[at].on;
        }
        false
    };
    let of = |is_one: &dyn Fn(usize) -> bool| -> Vec<usize> {
        let all = 0..bones.len();
        all.filter(|n| is_one(*n) && !on_one(*n, is_one)).collect()
    };
    let mut feet = of(&named);
    if feet.is_empty() {
        // The end of a leg: low, on something that isn't.
        let ends = |n: usize| is_low(n) && bones[n].on.is_some_and(|on| !is_low(on));
        feet = of(&ends);
    }
    feet.sort_by_key(|n| side_of(&bones[*n].name) == Some("Right"));
    feet
}

/// Which side the bone called `name` is on, if its name says: `Left` or `Right`.
pub fn side_of(name: &str) -> Option<&'static str> {
    let small = name.to_ascii_lowercase();
    let ends = |letter: char| {
        let cut = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_');
        cut.ends_with(letter) || cut.contains(&format!("_{letter}_"))
    };
    if small.contains("left") || ends('L') {
        Some("Left")
    } else if small.contains("right") || ends('R') {
        Some("Right")
    } else {
        None
    }
}

/// How high a skeleton is, from its lowest bone to its highest.
fn high(places: &[Rows]) -> f32 {
    let heights = places.iter().map(|place| place[1][3]);
    let (low, high) = heights.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
    (high - low).max(1.0e-6)
}

/// The spells `is_down` says yes for, one look after another, in looks: a short
/// one, or a short gap between two, is no more than a flicker.
fn spells(is_down: &[bool], least: usize) -> Vec<[usize; 2]> {
    let mut spells: Vec<[usize; 2]> = Vec::new();
    for (n, _) in is_down.iter().enumerate().filter(|(_, down)| **down) {
        match spells.last_mut() {
            Some(last) if n <= last[1] + least => last[1] = n,
            _ => spells.push([n, n]),
        }
    }
    spells.retain(|[a, b]| b - a >= least || (*a == 0 || *b + 1 == is_down.len()) && b > a);
    spells
}

impl Facts {
    /// What `animation` of `skeleton` says.
    pub fn of(skeleton: &Skeleton, animation: &Animation) -> Self {
        let rest = skeleton.places(&skeleton.rest());
        let high = high(&rest);
        let long = animation.long;
        let mut facts = Self {
            round: goes_round(skeleton, animation),
            travels: Travels::of(skeleton, animation, high),
            ..Self::default()
        };
        let feet = feet_of(skeleton);
        if feet.is_empty() || long <= 0.0 {
            return facts;
        }
        let count = ((long * LOOKS).ceil() as usize).clamp(2, MOST_LOOKS);
        let step = long / count as f32;
        let time = |n: usize| (n as f32 * step).min(long);
        // Where each foot is at each look.
        let mut seen: Vec<Vec<V3>> = vec![Vec::with_capacity(count + 1); feet.len()];
        let mut pose = skeleton.rest();
        for n in 0..=count {
            animation.put(time(n), &mut pose);
            let places = skeleton.places(&pose);
            for (seen, foot) in seen.iter_mut().zip(&feet) {
                seen.push(places[*foot].map(|row| row[3]));
            }
        }
        // How far the model's carried from look to look.
        let along = facts.travels.as_ref().map_or([0.0; 3], |travels| {
            let all = travels.between(skeleton, animation, [0.0, long]);
            all.map(|v| v / count as f32)
        });
        let least = (BLINK / step).round().max(1.0) as usize;
        let mut passes: [Vec<f32>; 2] = Default::default();
        for (seen, foot) in seen.iter().zip(&feet) {
            let heights = seen.iter().map(|at| at[1]);
            let (low, top) = heights.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
            if low > rest[*foot][1][3] + IN_AIR * high {
                continue;
            }
            let over = LOW * high + LIFTED * (top - low);
            let is_down: Vec<bool> = seen.iter().map(|at| at[1] <= low + over).collect();
            for [a, b] in spells(&is_down, least) {
                for (now, next) in seen[a..=b].iter().zip(&seen[a + 1..=b]) {
                    passes[0].push(along[0] - (next[0] - now[0]));
                    passes[1].push(along[2] - (next[2] - now[2]));
                }
                facts.feet.push(Down {
                    bone: skeleton.bones[*foot].name.clone(),
                    from: time(a),
                    to: time(b),
                });
            }
        }
        // The one in the middle, as a foot is slower and faster as it comes down
        // and lifts.
        facts.goes = passes.map(|mut all| {
            all.sort_by(f32::total_cmp);
            all.get(all.len() / 2).map_or(0.0, |v| v / step)
        });
        facts
    }
}

/// An animation of a model as it's played: what its file has, and what's said of
/// it on its page.
#[derive(Debug, Clone, Copy)]
pub struct Own<'a> {
    /// What it's kept by among what's said of its model's animations.
    pub key: &'a str,
    /// What code calls it.
    pub name: &'a str,
    /// What its file has.
    pub animation: &'a Animation,
    /// What that says by itself.
    pub facts: &'a Facts,
    /// What's said of it.
    pub is: &'a AnimationIs,
    skeleton: &'a Skeleton,
}

impl Known3 {
    /// The animation code calls `name`.
    pub fn own(&self, name: &str) -> Option<Own<'_>> {
        let moves = self.moves.as_deref()?;
        let said = self.is.animations.iter();
        let mut said = said.filter(|(key, is)| is.called(key) == name);
        if let Some((key, is)) = said.next() {
            return Own::of(moves, key, is);
        }
        let own = moves.animations.iter().find(|a| a.name == name)?;
        let is_said = self.is.animations.contains_key(&own.name);
        (!is_said).then(|| Own::of(moves, &own.name, &AS_MADE))?
    }

    /// The animation kept by `key`.
    pub fn kept_by(&self, key: &str) -> Option<Own<'_>> {
        let (key, is) = (self.is.animations.get_key_value(key)).unwrap_or_else(|| {
            let moves = self.moves.as_deref();
            let own = moves.and_then(|m| m.animations.iter().find(|a| a.name == key));
            static NONE: String = String::new();
            (own.map_or(&NONE, |own| &own.name), &AS_MADE)
        });
        Own::of(self.moves.as_deref()?, key, is)
    }

    /// All its animations: its file's, each with the others cut from it.
    pub fn owns(&self) -> impl Iterator<Item = Own<'_>> {
        let moves = self.moves.as_deref();
        let all = moves.into_iter().flat_map(|moves| &moves.animations);
        all.flat_map(move |animation| {
            let said = &self.is.animations;
            let (key, own) = said
                .get_key_value(&animation.name)
                .unwrap_or((&animation.name, &AS_MADE));
            let cut = said.iter().filter(|(_, is)| is.cut_from == animation.name);
            std::iter::once((key, own)).chain(cut)
        })
        .filter_map(move |(key, is)| Own::of(moves?, key, is))
    }
}

impl<'a> Own<'a> {
    /// The one of `moves` kept by `key`, that `is` so.
    fn of(moves: &'a Moves3, key: &'a str, is: &'a AnimationIs) -> Option<Self> {
        let in_file = if is.cut_from.is_empty() {
            key
        } else {
            &is.cut_from
        };
        let n = moves.animations.iter().position(|a| a.name == in_file)?;
        Some(Self {
            key,
            name: is.called(key),
            animation: &moves.animations[n],
            facts: moves.facts.get(n)?,
            is,
            skeleton: &moves.skeleton,
        })
    }

    /// The bones it moves.
    pub fn skeleton(&self) -> &'a Skeleton {
        self.skeleton
    }

    /// From when to when of its file it's played.
    pub fn part(&self) -> [f32; 2] {
        let long = self.animation.long;
        let to = self.is.to.map_or(long, |to| to.min(long));
        let from = self.is.from.clamp(0.0, (to - LEAST).max(0.0));
        [from, to]
    }

    /// How long that is, in seconds of its file.
    pub fn long(&self) -> f32 {
        let [from, to] = self.part();
        to - from
    }

    /// Whether it goes round and round.
    pub fn round(&self) -> bool {
        self.is.round.unwrap_or(self.facts.round)
    }

    /// While each foot is down.
    pub fn feet(&self) -> &'a [Down] {
        self.is.feet.as_deref().unwrap_or(&self.facts.feet)
    }

    /// How fast it goes over the ground, in metres a second.
    pub fn goes(&self) -> f32 {
        let [side, ahead] = self.facts.goes;
        self.is.goes.unwrap_or(side.hypot(ahead))
    }

    /// When each foot comes down in the part that's played, and which foot's
    /// bone it is.
    pub fn steps(&self) -> impl Iterator<Item = (f32, &'a str)> {
        let [from, to] = self.part();
        let feet = self.feet();
        let round = self.round();
        feet.iter()
            .filter(move |down| {
                // One that was down as it went round never came down there.
                let is_first = down.from <= from + BLINK;
                let was = |d: &&Down| d.bone == down.bone && d.from < to && d.to >= to - BLINK;
                let was_down = round && feet.iter().any(|d| was(&d));
                (from..to).contains(&down.from) && !(is_first && was_down)
            })
            .map(|down| (down.from, down.bone.as_str()))
    }

    /// Puts `pose`, a whole skeleton at rest, as it has it `at` seconds into the
    /// part that's played. One that goes round is kept on its spot, and so is one
    /// that moves its body, which is moved in its place.
    pub fn put(&self, at: f32, pose: &mut Pose) {
        let [from, to] = self.part();
        let at = at.clamp(0.0, to - from);
        self.animation.put(from + at, pose);
        let Some(travels) = &self.facts.travels else {
            return;
        };
        if self.is.moves_body {
            travels.less(pose, self.carries([0.0, at]));
        } else if self.round() {
            let [x, _, z] = travels.between(self.skeleton, self.animation, [from, to]);
            let share = at / (to - from).max(1.0e-6);
            travels.less(pose, [x * share, 0.0, z * share]);
        }
    }

    /// How far it carries the model from one time in its part to another, in the
    /// model: all of the way across, and up as far as it rises on the whole, not
    /// each bob.
    pub fn carries(&self, times: [f32; 2]) -> V3 {
        let Some(travels) = &self.facts.travels else {
            return [0.0; 3];
        };
        let part = self.part();
        let of = |times| travels.between(self.skeleton, self.animation, times);
        let [x, _, z] = of(times.map(|at| part[0] + at));
        let share = (times[1] - times[0]) / (part[1] - part[0]).max(1.0e-6);
        [x, of(part)[1] * share, z]
    }

    /// How fast it's played for its feet not to slide on someone who goes
    /// `speed` metres a second: as it's made for someone who stands.
    pub fn pace(&self, speed: f32) -> f32 {
        let goes = self.goes();
        // One that moves its body goes as fast as it says itself.
        if self.is.moves_body || is_still(goes, speed) {
            return self.is.speed;
        }
        in_pace(goes, speed)
    }
}

/// Whether what goes over the ground at `goes` has nothing to keep step with in
/// someone who goes at `speed`.
fn is_still(goes: f32, speed: f32) -> bool {
    goes < SLOWEST || speed < STANDS * goes
}

/// How fast to play what goes over the ground at `goes`, for someone who goes at
/// `speed`.
pub(crate) fn in_pace(goes: f32, speed: f32) -> f32 {
    if is_still(goes, speed) {
        return 1.0;
    }
    (speed / goes).clamp(KEEPS[0], KEEPS[1])
}

/// What goes over the ground no faster than this, in metres a second, goes
/// nowhere.
const SLOWEST: f32 = 0.05;
/// Someone who goes slower than this share of what an animation does stands.
const STANDS: f32 = 0.1;
/// How much slower and faster one's played to keep step.
const KEEPS: [f32; 2] = [0.4, 2.0];

#[cfg(test)]
#[path = "animation_is_tests.rs"]
pub(crate) mod tests;
