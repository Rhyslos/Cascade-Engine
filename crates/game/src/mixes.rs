//! Mixes of a model's animations: several seen at once, each as much as a number
//! says, such as walking into running by how fast it goes, or as two say, such
//! as ahead and sideways.

use crate::animation_is::Own;
use crate::in3d::{Known3, V3};
use models::{Pose, Skeleton};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The most animations in one.
pub const MOST_IN: usize = 16;
/// The furthest one may be along its numbers.
pub const FURTHEST: f32 = 10_000.0;
/// What's seen this little isn't worked out.
const UNSEEN: f32 = 0.002;
/// Rounds of a mix in step are counted up to this many, which every number of
/// steps up to five goes into.
const ROUNDS: f32 = 60.0;
/// And seconds of one that isn't up to this many.
const SECONDS: f32 = 3_600.0;

/// What a mix goes by.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Number {
    /// How fast it goes over the ground, in metres a second.
    #[default]
    Speed,
    /// How fast it goes the way it faces: less than nothing backwards.
    Ahead,
    /// How fast it goes to its right.
    Side,
    /// How fast it goes up.
    Up,
    /// A number of the game's own: a field of a component, `Hero.aims`.
    Own(String),
}

/// An animation in a mix.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct InMix {
    /// What the animation's kept by.
    pub animation: String,
    /// The number it's all of it at, and the second for a mix by two.
    #[serde(with = "crate::short")]
    pub at: [f32; 2],
}

/// Animations mixed by a number, or by two.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Mix {
    /// What it goes by.
    pub by: Number,
    /// What it goes by too, up a square, if by two.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub and: Option<Number>,
    /// The animations in it.
    #[serde(rename = "in")]
    pub all: Vec<InMix>,
    /// Their feet come down together.
    pub in_step: bool,
    /// Past the last of them it's played faster, so its feet still don't slide.
    pub faster: bool,
}

impl Default for Mix {
    fn default() -> Self {
        Self {
            by: Number::Speed,
            and: None,
            all: Vec::new(),
            in_step: true,
            faster: true,
        }
    }
}

impl Mix {
    /// Every number brought to one it can have.
    pub fn tidy(&mut self) {
        self.all.truncate(MOST_IN);
        for at in self.all.iter_mut().flat_map(|one| &mut one.at) {
            *at = if at.is_finite() {
                at.clamp(-FURTHEST, FURTHEST)
            } else {
                0.0
            };
        }
    }

    /// The numbers it goes by.
    pub fn numbers(&self) -> impl Iterator<Item = &Number> {
        std::iter::once(&self.by).chain(&self.and)
    }
}

/// How much is seen of each of those `at` places, for `now`: all of one where it
/// is, and shared between those round it elsewhere.
pub fn shares(at: &[[f32; 2]], now: [f32; 2]) -> Vec<f32> {
    let less = |a: [f32; 2], b: [f32; 2]| [a[0] - b[0], a[1] - b[1]];
    let along = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
    let own = |own: &[f32; 2]| {
        let to_now = less(now, *own);
        let past = |other: &[f32; 2]| {
            let to = less(*other, *own);
            let far = along(to, to);
            if far < 1.0e-12 {
                return 1.0;
            }
            (1.0 - along(to_now, to) / far).clamp(0.0, 1.0)
        };
        at.iter().map(past).fold(1.0, f32::min)
    };
    let mut shares: Vec<f32> = at.iter().map(own).collect();
    // Two at one place: the first is seen.
    for n in 1..at.len() {
        if at[..n].contains(&at[n]) {
            shares[n] = 0.0;
        }
    }
    let all: f32 = shares.iter().sum();
    if all > 1.0e-6 {
        shares.iter_mut().for_each(|share| *share /= all);
    } else if let Some(first) = shares.first_mut() {
        *first = 1.0;
    }
    shares
}

/// What a model plays by a name: an animation, or a mix of them.
#[derive(Debug, Clone)]
pub enum Plays<'a> {
    /// One animation.
    One(Own<'a>),
    /// A mix, as it's now.
    Mix(Mixed<'a>),
}

/// A mix at the numbers it has now.
#[derive(Debug, Clone)]
pub struct Mixed<'a> {
    /// The mix.
    pub mix: &'a Mix,
    /// Those seen in it, each with how much.
    pub seen: Vec<(Own<'a>, f32)>,
}

impl Known3 {
    /// What code calls `name`, a mix for the numbers `now` gives it.
    pub fn plays_for(&self, name: &str, now: impl Fn(&Mix) -> [f32; 2]) -> Option<Plays<'_>> {
        if let Some(mix) = self.is.mixes.get(name) {
            return Some(Plays::Mix(self.mixed(mix, now(mix))));
        }
        self.own(name).map(Plays::One)
    }

    /// `mix` as it's for the numbers `now`.
    pub fn mixed<'a>(&'a self, mix: &'a Mix, now: [f32; 2]) -> Mixed<'a> {
        let there: Vec<(Own<'_>, [f32; 2])> = mix
            .all
            .iter()
            .filter_map(|one| {
                let y = if mix.and.is_some() { one.at[1] } else { 0.0 };
                Some((self.kept_by(&one.animation)?, [one.at[0], y]))
            })
            .collect();
        let now = [now[0], if mix.and.is_some() { now[1] } else { 0.0 }];
        let at: Vec<[f32; 2]> = there.iter().map(|(_, at)| *at).collect();
        let shares = shares(&at, now);
        let seen = there.into_iter().zip(shares);
        Mixed {
            mix,
            seen: seen
                .filter(|(_, share)| *share > UNSEEN)
                .map(|((own, _), share)| (own, share))
                .collect(),
        }
    }

    /// The names of all it plays: its animations, and its mixes.
    pub fn all_names(&self) -> impl Iterator<Item = &str> {
        let mixes = self.is.mixes.keys().map(String::as_str);
        self.owns().map(|own| own.name).chain(mixes)
    }
}

/// Where an animation is in a mix that's in step: its first step of the foot that
/// leads, and how many times that foot comes down in it.
fn step_of(own: &Own<'_>) -> (f32, f32) {
    let from = own.part()[0];
    let mut steps: Vec<(f32, &str)> = own.steps().collect();
    let lead = steps
        .iter()
        .map(|(_, foot)| *foot)
        .min_by_key(|foot| (crate::animation_is::side_of(foot) == Some("Right"), *foot));
    let Some(lead) = lead else {
        return (0.0, 1.0);
    };
    steps.retain(|(_, foot)| *foot == lead);
    (steps[0].0 - from, (steps.len() as f32).min(5.0))
}

impl<'a> Mixed<'a> {
    /// The one most is seen of.
    pub fn most(&self) -> Option<&Own<'a>> {
        let most = self.seen.iter().max_by(|a, b| a.1.total_cmp(&b.1));
        most.map(|(own, _)| own)
    }

    /// How long one step of it takes, if it's in step, or a second, as it's made.
    fn long(&self) -> f32 {
        if !self.mix.in_step {
            return 1.0;
        }
        let long = |(own, share): &(Own<'_>, f32)| {
            share * own.long() / step_of(own).1 / own.is.speed.max(1.0e-3)
        };
        self.seen.iter().map(long).sum::<f32>().max(1.0e-3)
    }

    /// How fast it's played for someone who goes `speed` metres a second.
    pub fn pace(&self, speed: f32) -> f32 {
        let goes: f32 = self
            .seen
            .iter()
            .map(|(own, share)| own.goes() * share)
            .sum();
        let most = if self.mix.faster { f32::MAX } else { 1.0 };
        crate::animation_is::in_pace(goes, speed).min(most)
    }

    /// Where `own` of it is, in seconds into its part, when it's `at`.
    fn time_of(&self, own: &Own<'_>, at: f32) -> f32 {
        let long = own.long().max(1.0e-3);
        let time = if self.mix.in_step {
            let (first, steps) = step_of(own);
            first + at * long / steps
        } else {
            at * own.is.speed
        };
        time.rem_euclid(long)
    }
}

impl<'a> Plays<'a> {
    /// The animation most is seen of.
    pub fn most(&self) -> Option<&Own<'a>> {
        match self {
            Self::One(own) => Some(own),
            Self::Mix(mixed) => mixed.most(),
        }
    }

    /// Whether it goes round and round.
    pub fn round(&self) -> bool {
        match self {
            Self::One(own) => own.round(),
            Self::Mix(_) => true,
        }
    }

    /// Where it comes to its end, as `at` counts: seconds of an animation, steps
    /// or seconds of a mix.
    pub fn long(&self) -> f32 {
        match self {
            Self::One(own) => own.long(),
            Self::Mix(mixed) if mixed.mix.in_step => ROUNDS,
            Self::Mix(_) => SECONDS,
        }
    }

    /// How fast `at` goes, for a model that goes `speed` metres a second.
    pub fn pace(&self, speed: f32) -> f32 {
        match self {
            Self::One(own) => own.pace(speed),
            Self::Mix(mixed) => mixed.pace(speed) / mixed.long(),
        }
    }

    /// Where the one most is seen of is, in seconds into its part.
    pub fn time(&self, at: f32) -> f32 {
        match self {
            Self::One(_) => at,
            Self::Mix(mixed) => mixed.most().map_or(0.0, |own| mixed.time_of(own, at)),
        }
    }

    /// How `skeleton` stands in it, `at` that far.
    pub fn pose(&self, skeleton: &Skeleton, at: f32) -> Pose {
        let mut pose = skeleton.rest();
        match self {
            Self::One(own) => own.put(at, &mut pose),
            Self::Mix(mixed) => {
                let mut all = 0.0;
                for (own, share) in &mixed.seen {
                    let mut one = skeleton.rest();
                    own.put(mixed.time_of(own, at), &mut one);
                    all += share;
                    let share = share / all;
                    if share >= 1.0 {
                        pose = one;
                        continue;
                    }
                    for (stand, to) in pose.iter_mut().zip(&one) {
                        *stand = stand.towards(to, share);
                    }
                }
            }
        }
        pose
    }
}

/// The numbers `mix` goes by for a model `moving` so fast to its right, up and
/// ahead, `own` being the game's own.
pub fn numbers(mix: &Mix, moving: V3, own: &BTreeMap<String, f32>) -> [f32; 2] {
    let of = |of: &Number| number(of, moving, own);
    [of(&mix.by), mix.and.as_ref().map_or(0.0, of)]
}

/// What `number` is, for one `moving` so.
pub fn number(number: &Number, moving: V3, own: &BTreeMap<String, f32>) -> f32 {
    match number {
        Number::Speed => moving[0].hypot(moving[2]),
        Number::Side => moving[0],
        Number::Up => moving[1],
        Number::Ahead => moving[2],
        Number::Own(name) => own.get(name).copied().unwrap_or(0.0),
    }
}

#[cfg(test)]
#[path = "mixes_tests.rs"]
mod tests;
