//! Which recording of a sound plays next, and how: shuffled so the same is
//! never heard twice running, each a little different, climbing a scale when
//! they come close together, and none too soon after the last.

use crate::making::chance;
use crate::recipe::{Picks, Recipe};

/// The notes plays close together climb, in half tones from the first.
const CLIMB: [u8; 8] = [0, 2, 4, 5, 7, 9, 11, 12];

/// One play of a sound: which recording, how loud and how high.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    /// Its place among the sound's recordings; 0 for a made one.
    pub recording: usize,
    /// How loud: the sound's volume and the recording's together.
    pub volume: f32,
    /// How fast, and so how high.
    pub rate: f64,
}

/// What a sound has played so far, to choose what's next.
#[derive(Debug, Clone)]
pub struct Chooser {
    /// Recordings still to come this round.
    round: Vec<usize>,
    last: Option<usize>,
    /// When it last started, in seconds.
    at: Option<f64>,
    /// How far up the climb it is.
    climbed: usize,
    state: u32,
}

impl Chooser {
    /// A sound that hasn't played, its chances from `seed`.
    pub fn new(seed: u32) -> Self {
        Self {
            round: Vec::new(),
            last: None,
            at: None,
            climbed: 0,
            state: seed | 1,
        }
    }

    /// Whether it would be too soon to play `recipe` again at `now`, in
    /// seconds.
    pub fn too_soon(&self, recipe: &Recipe, now: f64) -> bool {
        self.at
            .is_some_and(|at| now >= at && now - at < f64::from(recipe.gap))
    }

    /// The next play of `recipe`, at `now` in seconds; none when it has
    /// nothing to play.
    pub fn next(&mut self, recipe: &Recipe, now: f64) -> Option<Choice> {
        let recording = if recipe.made.is_some() {
            0
        } else {
            self.recording(recipe)?
        };
        let own = match recipe.made {
            Some(_) => 1.0,
            None => recipe.recordings.get(recording)?.volume,
        };
        let close = self
            .at
            .is_some_and(|at| now >= at && now - at < f64::from(recipe.starts_over));
        self.climbed = if recipe.climbs && close {
            (self.climbed + 1).min(CLIMB.len() - 1)
        } else {
            0
        };
        self.at = Some(now);
        let mut rate = 1.0;
        if recipe.climbs {
            rate *= (f64::from(CLIMB[self.climbed]) / 12.0).exp2();
        }
        if recipe.pitch_off > 0.0 {
            rate *= 1.0 + f64::from((chance(&mut self.state) * 2.0 - 1.0) * recipe.pitch_off);
        }
        let mut volume = recipe.volume * own;
        if recipe.volume_off > 0.0 {
            volume *= 1.0 - chance(&mut self.state) * recipe.volume_off;
        }
        Some(Choice {
            recording,
            volume,
            rate,
        })
    }

    /// The recording last played, by its place.
    pub fn last(&self) -> Option<usize> {
        self.last
    }

    /// The next recording's place.
    fn recording(&mut self, recipe: &Recipe) -> Option<usize> {
        let ready = |n: usize| recipe.recordings.get(n).is_some_and(|r| r.on);
        self.round.retain(|&n| ready(n));
        if recipe.picks == Picks::Order {
            self.round.clear();
            let next = self
                .last
                .and_then(|last| recipe.picked().find(|&n| n > last))
                .or_else(|| recipe.picked().next())?;
            self.last = Some(next);
            return Some(next);
        }
        if self.round.is_empty() {
            self.round.extend(recipe.picked());
            // Shuffled, the last of this round never the first of the next.
            for n in (1..self.round.len()).rev() {
                let with = (chance(&mut self.state) * (n + 1) as f32) as usize;
                self.round.swap(n, with.min(n));
            }
            if self.round.len() > 1 && self.round.last().copied() == self.last {
                let end = self.round.len() - 1;
                self.round.swap(0, end);
            }
        }
        let next = self.round.pop()?;
        self.last = Some(next);
        Some(next)
    }
}
