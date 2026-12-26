//! The surface of water, for looks alone: a row of columns that rise and fall
//! with small waves of their own, and ripple out from what goes through them.
//! Worked out from the level apart from the game, as strands are; nothing
//! reads it back.

use crate::areas::What;
use crate::grid::Area;
use crate::kinds::Kind;
use crate::strands::{Passing, passing};
use crate::world::{EntityId, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How far apart the columns are, in units, as near as can be.
const APART: f32 = 0.2;
/// The most columns one surface has.
const MOST: usize = 512;
/// How long one step takes, in seconds.
const STEP: f32 = 1.0 / 60.0;
/// The most steps caught up on at once.
const MOST_STEPS: u32 = 4;
/// The highest a ripple goes, in units.
const HIGHEST: f32 = 0.8;

/// How an area of water is drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Drawn {
    /// The water's colour, and how solid.
    #[serde(with = "crate::short")]
    pub colour: [f32; 4],
    /// The colour of the line along its top.
    #[serde(with = "crate::short")]
    pub top: [f32; 4],
    /// How thick that line is, in units.
    #[serde(with = "crate::short")]
    pub line: f32,
    /// How high its own waves are, in units.
    #[serde(with = "crate::short")]
    pub waves: f32,
}

impl Default for Drawn {
    fn default() -> Self {
        Self {
            colour: [0.16, 0.42, 0.72, 0.5],
            top: [0.72, 0.9, 1.0, 0.8],
            line: 0.0625,
            waves: 0.05,
        }
    }
}

/// Every water's surface in view, as it is now.
#[derive(Debug, Clone, Default)]
pub struct Ripples {
    live: BTreeMap<EntityId, Surface>,
    at: f64,
}

/// One surface.
#[derive(Debug, Clone)]
struct Surface {
    area: Area,
    /// How far each column is above where it rests, and how fast it goes.
    high: Vec<f32>,
    speed: Vec<f32>,
}

impl Ripples {
    /// Lets them all go: the game stopped, or went to another level.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Moves the surfaces in `seen` on to `time`; `still` for one that doesn't
    /// move, as while the game's stopped.
    pub fn step(&mut self, world: &World, time: f64, seen: &Area, still: bool) {
        let having = world.having(Kind::Area);
        let mut wet: BTreeMap<EntityId, Area> = BTreeMap::new();
        for id in having {
            let zone = world.get(id).and_then(|e| e.zone.as_ref());
            let area = zone.and_then(|z| z.area.as_deref());
            let shown = area.is_some_and(|a| a.does == What::Water && a.drawn.is_some() && !a.off);
            let boxed = zone
                .filter(|z| shown && matches!(z.shape, crate::zones::ZoneShape::Box { .. }))
                .zip(world.world_transform(id))
                .and_then(|(z, placed)| z.area(&placed));
            let Some([low, high]) = boxed else {
                continue;
            };
            let in_view = low[0] < seen[1][0]
                && high[0] > seen[0][0]
                && low[1] < seen[1][1]
                && high[1] + HIGHEST > seen[0][1];
            if in_view {
                wet.insert(id, [low, high]);
            }
        }
        self.live.retain(|id, _| wet.contains_key(id));
        let due = ((time - self.at) / f64::from(STEP) + 0.01).floor();
        let steps = if still || due < 0.0 || due > f64::from(MOST_STEPS) {
            self.at = time;
            0
        } else {
            self.at += due * f64::from(STEP);
            due as u32
        };
        if wet.is_empty() {
            return;
        }
        let passing = if steps > 0 {
            passing(world, seen)
        } else {
            Vec::new()
        };
        for (id, area) in wet {
            let wide = area[1][0] - area[0][0];
            let count = ((wide / APART).ceil() as usize).clamp(2, MOST) + 1;
            let surface = self.live.entry(id).or_insert_with(|| Surface {
                area,
                high: vec![0.0; count],
                speed: vec![0.0; count],
            });
            if surface.high.len() != count || still {
                surface.high = vec![0.0; count];
                surface.speed = vec![0.0; count];
            }
            surface.area = area;
            for _ in 0..steps {
                surface.go(&passing);
            }
        }
    }

    /// Each surface: whose, the bottom and top of its water, and how far each
    /// point along its top, evenly apart, is above that, its own small waves
    /// counted, at the game's `time`.
    pub fn each<'a>(
        &'a self,
        world: &'a World,
        time: f64,
    ) -> impl Iterator<Item = (EntityId, Area, Vec<f32>)> + 'a {
        self.live.iter().map(move |(id, surface)| {
            let area = world
                .get(*id)
                .and_then(|e| e.zone.as_ref()?.area.as_deref());
            let waves = area.and_then(|a| a.drawn.as_ref()).map_or(0.0, |d| d.waves);
            let apart = surface.apart();
            let own = |n: usize| {
                let x = f64::from(surface.area[0][0]) + n as f64 * f64::from(apart);
                let far = (x * 1.3 + time * 1.7).sin() + 0.6 * (x * 2.9 - time * 2.3).sin();
                far as f32 / 1.6 * waves
            };
            let high = surface.high.iter().enumerate();
            (*id, surface.area, high.map(|(n, h)| h + own(n)).collect())
        })
    }
}

impl Surface {
    fn apart(&self) -> f32 {
        (self.area[1][0] - self.area[0][0]) / (self.high.len() - 1) as f32
    }

    fn go(&mut self, passing: &[Passing]) {
        let (apart, top) = (self.apart(), self.area[1][1]);
        let count = self.high.len();
        for one in passing {
            let [low, high] = one.area;
            if low[1] > top || high[1] < top {
                continue;
            }
            let from = ((low[0] - self.area[0][0]) / apart).ceil().max(0.0) as usize;
            let to = ((high[0] - self.area[0][0]) / apart).floor();
            if to < 0.0 || from >= count {
                continue;
            }
            let to = (to as usize).min(count - 1);
            let middle = (from + to) as f32 / 2.0;
            for n in from..=to {
                // Up or down with it, and heaped up before it as it goes along.
                let before = (n as f32 - middle) / (middle - from as f32).max(1.0);
                let push = one.moving[1] * 0.5 + before * one.moving[0] * 0.25;
                self.speed[n] += (push - self.speed[n]) * 0.12;
            }
        }
        let was = self.high.clone();
        let spread = (4.0 / apart).powi(2);
        for n in 0..count {
            let left = was[n.saturating_sub(1)];
            let right = was[(n + 1).min(count - 1)];
            let gains = spread * (left + right - 2.0 * was[n]) - 12.0 * was[n];
            self.speed[n] = (self.speed[n] + gains * STEP) * (1.0 - 1.6 * STEP);
        }
        for (high, speed) in self.high.iter_mut().zip(&mut self.speed) {
            *high += *speed * STEP;
            if high.abs() > HIGHEST {
                *high = high.clamp(-HIGHEST, HIGHEST);
                *speed = 0.0;
            }
        }
    }
}

#[cfg(test)]
#[path = "ripples_tests.rs"]
mod tests;
