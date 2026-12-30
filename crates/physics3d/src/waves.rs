//! Waves on water: several long and short ones going nearly the same way, each
//! at its own speed, so the surface never looks the same twice. Whoever asks
//! how high the water is gets the same answer, here or where it's drawn.

use crate::areas::Surface;
use crate::maths::{Place, V3, least, most, v3, within};
use physics::maths::sine_and_cosine;

/// Every wave: how long it is and how high, as shares of the main one's, how
/// far off the main way it goes, in radians, and where it starts.
const PARTS: [[f64; 4]; 7] = [
    [1.0, 1.0, 0.0, 0.0],
    [0.73, 0.62, 0.38, 2.1],
    [0.57, 0.5, -0.47, 4.4],
    [0.41, 0.33, 0.9, 1.3],
    [0.29, 0.22, -0.83, 5.2],
    [0.19, 0.13, 0.31, 3.6],
    [0.13, 0.08, -1.2, 0.7],
];
/// How hard gravity pulls waves on, as made: what sets how fast they go.
const PULLS: f64 = 20.0;
/// The steepest they get: higher ones would break.
const STEEPEST: f32 = 0.09;
/// Slower than this, water's as good as still, in units a second.
const STILL: f32 = 0.05;

/// One of them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Wave {
    /// Along x and z, how much of a turn it goes on each unit, in radians.
    turns: [f64; 2],
    /// How much each second.
    goes: f64,
    /// The way it goes.
    way: V3,
    high: f32,
    from: f64,
}

/// Waves on a level surface.
#[derive(Debug, Clone, PartialEq)]
pub struct Waves {
    level: f64,
    all: [Wave; PARTS.len()],
    high: f32,
}

impl Waves {
    /// Waves on water that's `level` high when it's calm: `high` from there to
    /// the top of the highest, the main ones `long` from top to top, going
    /// `way`, as far as that's level. Too high for how long they are, they're
    /// made lower.
    pub fn new(level: f64, high: f32, long: f32, way: V3) -> Self {
        let long = most(long, 0.1);
        let high = within(high, 0.0, STEEPEST * long);
        let way = v3(way.x, 0.0, way.z).unit_or(v3(0.0, 0.0, 1.0));
        let of_all: f64 = PARTS.iter().map(|p| p[1]).sum();
        let all = PARTS.map(|[longer, higher, off, from]| {
            let (s, c) = sine_and_cosine(off);
            let (s, c) = (s as f32, c as f32);
            let way = v3(way.x * c + way.z * s, 0.0, way.z * c - way.x * s);
            let each = std::f64::consts::TAU / (f64::from(long) * longer);
            Wave {
                turns: [each * f64::from(way.x), each * f64::from(way.z)],
                goes: (PULLS * each).sqrt(),
                way,
                high: high * (higher / of_all) as f32,
                from,
            }
        });
        Self { level, all, high }
    }

    /// How far over its level the highest gets.
    pub fn highest(&self) -> f32 {
        self.high
    }

    /// How high they are and the way out of them, as [`Surface::high`] says for
    /// something small, wherever a line `across` meets one `ahead`: so far along
    /// each of the two `ways` from the place `from`, every one across for the first
    /// ahead, then for the next. Far quicker than asking of each.
    pub fn laid(
        &self,
        now: f64,
        (from, ways): (Place, [V3; 2]),
        [across, ahead]: [&[f32]; 2],
    ) -> Vec<(f64, V3)> {
        let mut all = vec![(0.0_f32, V3::ZERO); across.len() * ahead.len()];
        for wave in &self.all {
            let along =
                |way: V3| wave.turns[0] * f64::from(way.x) + wave.turns[1] * f64::from(way.z);
            let first = wave.turns[0] * from.x + wave.turns[1] * from.z;
            let first = first - wave.goes * now + wave.from;
            let turned = |by: f64, first: f64, lines: &[f32]| -> Vec<[f32; 2]> {
                let each = lines.iter();
                let each = each.map(|v| sine_and_cosine(first + by * f64::from(*v)));
                each.map(|(s, c)| [s as f32, c as f32]).collect()
            };
            let of_across = turned(along(ways[0]), 0.0, across);
            let of_ahead = turned(along(ways[1]), first, ahead);
            let slopes = v3(wave.turns[0] as f32, 0.0, wave.turns[1] as f32);
            for (row, [sz, cz]) in all.chunks_exact_mut(across.len().max(1)).zip(of_ahead) {
                for ((high, slope), [sx, cx]) in row.iter_mut().zip(&of_across) {
                    *high += wave.high * (sx * cz + cx * sz);
                    *slope += slopes * (wave.high * (cx * cz - sx * sz));
                }
            }
        }
        let done = |(high, slope): (f32, V3)| {
            let up = v3(-slope.x, 1.0, -slope.z).unit_or(V3::UP);
            (self.level + f64::from(high), up)
        };
        all.into_iter().map(done).collect()
    }

    /// Each wave at the place `at`: it, the sine and cosine of where along it
    /// that is, and how much of it something `across` big feels, `deep` under.
    fn each(
        &self,
        at: Place,
        now: f64,
        (across, deep): (f32, f32),
    ) -> impl Iterator<Item = (&Wave, f32, f32, f32)> {
        self.all.iter().map(move |wave| {
            let turned = wave.turns[0] * at.x + wave.turns[1] * at.z - wave.goes * now + wave.from;
            let (s, c) = sine_and_cosine(turned);
            let tight = (wave.goes * wave.goes / PULLS) as f32;
            // What's longer than a wave is held up by its tops and hollows
            // alike.
            let wide = 0.35 * tight * across;
            let felt = 1.0 / (1.0 + wide * wide * (1.0 + wide * wide));
            // Halved for each ninth of its length down.
            let sinks = 1.0 + tight * deep * (1.0 + 0.5 * tight * deep);
            (wave, s as f32, c as f32, felt / sinks)
        })
    }
}

impl Surface for Waves {
    fn high(&self, at: Place, now: f64, across: f32) -> (f64, V3) {
        let (mut high, mut slope) = (0.0, V3::ZERO);
        for (wave, s, c, felt) in self.each(at, now, (across, 0.0)) {
            let tall = wave.high * felt;
            high += tall * s;
            slope += v3(wave.turns[0] as f32, 0.0, wave.turns[1] as f32) * (tall * c);
        }
        let up = v3(-slope.x, 1.0, -slope.z).unit_or(V3::UP);
        (self.level + f64::from(high), up)
    }

    fn goes(&self, at: Place, now: f64, across: f32) -> V3 {
        let deep = most((self.level - at.y) as f32, 0.0);
        let mut goes = V3::ZERO;
        for (wave, s, c, felt) in self.each(at, now, (across, deep)) {
            // Round and round: on with it at its top, back in its hollow, up
            // before the top comes and down behind it.
            let fast = wave.high * felt * wave.goes as f32;
            goes += (wave.way * s - V3::UP * c) * fast;
        }
        goes
    }

    fn stirs(&self, deep: f32) -> bool {
        let sinks = |wave: &Wave| {
            let tight = (wave.goes * wave.goes / PULLS) as f32;
            wave.high * wave.goes as f32 / (1.0 + tight * most(deep, 0.0))
        };
        self.all.iter().map(sinks).sum::<f32>() > STILL
    }

    fn over(&self) -> f32 {
        self.high
    }
}

/// How high waves `long` from top to top may be.
pub fn highest_for(long: f32) -> f32 {
    STEEPEST * least(most(long, 0.1), 1.0e5)
}

#[cfg(test)]
#[path = "waves_tests.rs"]
mod tests;
