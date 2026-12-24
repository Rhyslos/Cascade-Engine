//! Sounds made here from a few numbers: a coin, a jump, a bang. The same
//! numbers always make the same sound, so only they are kept.

use crate::read::Clip;
use crate::recipe::within;
use kira::Frame;
use serde::{Deserialize, Serialize};

/// Samples a second in a made sound.
const RATE: u32 = 44_100;
/// How long the shortest made sound is, and the longest, in seconds.
const LENGTHS: (f32, f32) = (0.03, 1.6);
/// Its lowest pitch, in waves a second, and how many octaves above it the
/// highest is.
const LOWEST: f32 = 60.0;
const OCTAVES: f32 = 5.5;
/// How loud a made sound is, so it sits with recorded ones.
const LOUD: f32 = 0.5;

/// What a made sound starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MadeKind {
    /// Two notes, the second higher.
    #[default]
    Coin,
    /// A quick slide up.
    Jump,
    /// A short thud.
    Hit,
    /// A long rumble.
    Bang,
    /// A fast slide down.
    Laser,
    /// Climbing, wavering.
    Power,
    /// Hardly there.
    Click,
    /// A soft hiss.
    Splash,
}

impl MadeKind {
    /// Every kind, as the page lists them.
    pub const ALL: [Self; 8] = [
        Self::Coin,
        Self::Jump,
        Self::Hit,
        Self::Bang,
        Self::Laser,
        Self::Power,
        Self::Click,
        Self::Splash,
    ];

    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Coin => "Coin",
            Self::Jump => "Jump",
            Self::Hit => "Hit",
            Self::Bang => "Bang",
            Self::Laser => "Laser",
            Self::Power => "Power",
            Self::Click => "Click",
            Self::Splash => "Splash",
        }
    }

    /// The sliders it starts from.
    fn sliders(self) -> [f32; 6] {
        match self {
            Self::Coin => [70.0, 50.0, 25.0, 60.0, 0.0, 0.0],
            Self::Jump => [40.0, 80.0, 18.0, 45.0, 0.0, 0.0],
            Self::Hit => [28.0, 25.0, 10.0, 45.0, 55.0, 0.0],
            Self::Bang => [12.0, 35.0, 65.0, 70.0, 92.0, 0.0],
            Self::Laser => [82.0, 8.0, 20.0, 45.0, 4.0, 0.0],
            Self::Power => [48.0, 72.0, 48.0, 50.0, 0.0, 55.0],
            Self::Click => [62.0, 50.0, 2.0, 70.0, 6.0, 0.0],
            Self::Splash => [55.0, 38.0, 40.0, 70.0, 85.0, 25.0],
        }
    }
}

/// The numbers a made sound is made from: each slider 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Made {
    /// What it started from.
    pub kind: MadeKind,
    /// How high it is.
    pub pitch: f32,
    /// How far it slides: under 50 down, over it up.
    pub slides: f32,
    /// How long it lasts.
    pub length: f32,
    /// How soon it fades.
    pub fades: f32,
    /// How much of it is noise.
    pub noise: f32,
    /// How much it wavers.
    pub wobble: f32,
    /// Which noise it has.
    #[serde(default)]
    pub seed: u32,
}

impl Default for Made {
    fn default() -> Self {
        Self::new(MadeKind::Coin)
    }
}

/// The next number of a simple chance, 0 up to 1.
pub(crate) fn chance(state: &mut u32) -> f32 {
    // xorshift, which never leaves 0.
    let mut x = (*state).max(1);
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    (x >> 8) as f32 / (1 << 24) as f32
}

impl Made {
    /// A sound of `kind`, as it starts.
    pub fn new(kind: MadeKind) -> Self {
        let [pitch, slides, length, fades, noise, wobble] = kind.sliders();
        Self {
            kind,
            pitch,
            slides,
            length,
            fades,
            noise,
            wobble,
            seed: 1,
        }
    }

    /// Another sound of the same kind, a little different, from `seed`.
    pub fn another(kind: MadeKind, seed: u32) -> Self {
        let mut made = Self::new(kind);
        let mut state = seed.wrapping_mul(0x9e37_79b9) | 1;
        for slider in made.sliders() {
            // What a kind has none of, it stays without.
            if *slider > 0.0 {
                *slider = (*slider + (chance(&mut state) - 0.5) * 36.0).clamp(1.0, 100.0);
            }
        }
        made.seed = seed;
        made
    }

    /// Its sliders, as the page lists them.
    pub fn sliders(&mut self) -> [&mut f32; 6] {
        [
            &mut self.pitch,
            &mut self.slides,
            &mut self.length,
            &mut self.fades,
            &mut self.noise,
            &mut self.wobble,
        ]
    }

    pub(crate) fn tidy(&mut self) {
        for slider in self.sliders() {
            *slider = within(*slider, 0.0, 100.0, 50.0);
        }
    }

    /// How long it lasts, in seconds.
    pub fn seconds(&self) -> f32 {
        let share = (self.length / 100.0).clamp(0.0, 1.0);
        LENGTHS.0 + (LENGTHS.1 - LENGTHS.0) * share * share.sqrt()
    }

    /// Makes the sound.
    pub fn sound(&self) -> Clip {
        let rate = RATE as f32;
        let count = (self.seconds() * rate) as usize;
        let base = LOWEST * (self.pitch / 100.0 * OCTAVES).exp2();
        // Up to two octaves either way by its end.
        let slide = (self.slides - 50.0) / 25.0;
        let noise = self.noise / 100.0;
        let wobble = self.wobble / 100.0 * 0.12;
        let fade = 0.4 + self.fades / 100.0 * 4.0;
        let mut state = self.seed.wrapping_mul(0x9e37_79b9) | 1;
        let (mut turn, mut held, mut hiss) = (0.0_f32, 0.0_f32, 0.0_f32);
        let frames = (0..count)
            .map(|n| {
                let share = n as f32 / count.max(1) as f32;
                let mut pitch = base * (slide * share).exp2();
                pitch *= 1.0 + wobble * (n as f32 / rate * 16.0 * std::f32::consts::TAU).sin();
                if self.kind == MadeKind::Coin && share > 0.28 {
                    // A coin's second note, a fourth up.
                    pitch *= 1.335;
                }
                let before = turn;
                turn = (turn + pitch / rate).fract();
                // A soft-edged square: bright, without being harsh.
                let wave = ((turn * std::f32::consts::TAU).sin() * 3.0).tanh();
                // Noise takes a new value eight times a wave, so its pitch
                // follows the slider too.
                if (turn * 8.0) as u32 != (before * 8.0) as u32 {
                    held = chance(&mut state) * 2.0 - 1.0;
                }
                hiss += (held - hiss) * 0.6;
                let body = wave * (1.0 - noise) + hiss * noise * 1.4;
                let starts = (n as f32 / (rate * 0.003)).min(1.0);
                let ends = ((count - n) as f32 / (rate * 0.004)).min(1.0);
                let loud = (1.0 - share).powf(fade) * starts * ends;
                Frame::from_mono((body * loud * LOUD).clamp(-1.0, 1.0))
            })
            .collect();
        Clip::made(RATE, frames)
    }
}
