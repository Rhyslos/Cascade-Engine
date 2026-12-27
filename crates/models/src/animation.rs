//! A model's animations: how its bones move over time.

use crate::model::V3;
use crate::skeleton::{Spin, Stand, tidy, turned};

/// How it goes from one key to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Between {
    /// It stays till the next.
    Step,
    /// Straight there.
    Line,
    /// Along a curve: each key has the way in before it and the way out after.
    Curve,
}

/// What of a bone is moved.
#[derive(Debug, Clone, PartialEq)]
pub enum Moves {
    /// Where it is.
    At(Vec<V3>),
    /// How it's turned.
    Turn(Vec<Spin>),
    /// How big it is.
    Size(Vec<V3>),
}

/// One thing of one bone, over time.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// Which bone.
    pub bone: usize,
    /// When each key is, in seconds, each after the last.
    pub times: Vec<f32>,
    /// How it goes between them.
    pub between: Between,
    /// Each key.
    pub moves: Moves,
}

/// An animation.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Animation {
    /// Its name in the file.
    pub name: String,
    /// How long it is, in seconds.
    pub long: f32,
    /// What it moves.
    pub tracks: Vec<Track>,
}

/// A place along a curve, `share` of the way from `a` to `b`, which are `long`
/// seconds apart: out of `a` as `out` says and into `b` as `into` does.
fn curved<const N: usize>(
    (a, out): ([f32; N], [f32; N]),
    (b, into): ([f32; N], [f32; N]),
    share: f32,
    long: f32,
) -> [f32; N] {
    let (s, s2, s3) = (share, share * share, share * share * share);
    let shares = [
        2.0 * s3 - 3.0 * s2 + 1.0,
        (s3 - 2.0 * s2 + s) * long,
        3.0 * s2 - 2.0 * s3,
        (s3 - s2) * long,
    ];
    std::array::from_fn(|n| {
        a[n] * shares[0] + out[n] * shares[1] + b[n] * shares[2] + into[n] * shares[3]
    })
}

impl Track {
    /// How many values each key has.
    fn each(&self) -> usize {
        if self.between == Between::Curve { 3 } else { 1 }
    }

    /// Whether every key has all it needs, and times go on.
    pub(crate) fn is_whole(&self) -> bool {
        let count = match &self.moves {
            Moves::At(all) | Moves::Size(all) => all
                .iter()
                .flatten()
                .all(|v| v.is_finite())
                .then_some(all.len()),
            Moves::Turn(all) => all
                .iter()
                .flatten()
                .all(|v| v.is_finite())
                .then_some(all.len()),
        };
        let goes_on = self.times.windows(2).all(|w| w[0] <= w[1]);
        let fine = self.times.iter().all(|t| t.is_finite() && *t >= 0.0);
        !self.times.is_empty() && goes_on && fine && count == Some(self.times.len() * self.each())
    }

    /// The value at `time` of `keys`, `mixed` being how two are mixed straight.
    fn at<const N: usize>(
        &self,
        keys: &[[f32; N]],
        time: f32,
        mixed: fn([f32; N], [f32; N], f32) -> [f32; N],
    ) -> Option<[f32; N]> {
        let after = self.times.partition_point(|t| *t <= time);
        let key = |n: usize, part: usize| keys.get(n * self.each() + part).copied();
        let own = usize::from(self.between == Between::Curve);
        let Some(from) = after.checked_sub(1) else {
            return key(0, own);
        };
        let Some(next) = self.times.get(after) else {
            return key(from, own);
        };
        let long = next - self.times[from];
        let share = if long > 0.0 {
            (time - self.times[from]) / long
        } else {
            0.0
        };
        let (a, b) = (key(from, own)?, key(after, own)?);
        Some(match self.between {
            Between::Step => a,
            Between::Line => mixed(a, b, share),
            Between::Curve => curved((a, key(from, 2)?), (b, key(after, 0)?), share, long),
        })
    }
}

/// `share` of the way from `a` to `b`.
fn straight(a: V3, b: V3, share: f32) -> V3 {
    [0, 1, 2].map(|n| a[n] + (b[n] - a[n]) * share)
}

impl Track {
    /// Has its bone `stand` as it does at `time`, in seconds, in what it moves.
    pub fn put(&self, time: f32, stand: &mut Stand) {
        match &self.moves {
            Moves::At(keys) => {
                stand.at = self.at(keys, time, straight).unwrap_or(stand.at);
            }
            Moves::Size(keys) => {
                stand.size = self.at(keys, time, straight).unwrap_or(stand.size);
            }
            Moves::Turn(keys) => {
                stand.turn = self.at(keys, time, turned).map_or(stand.turn, tidy);
            }
        }
    }
}

impl Animation {
    /// Has the bones it moves stand in `pose` as they do at `time`, in seconds;
    /// the others are left as they are.
    pub fn put(&self, time: f32, pose: &mut [Stand]) {
        for track in &self.tracks {
            if let Some(stand) = pose.get_mut(track.bone) {
                track.put(time, stand);
            }
        }
    }
}
