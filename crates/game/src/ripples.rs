//! The surface of water, for looks alone: a row of columns that rise and fall
//! with small waves of their own, and ripple out from what goes through them.
//! Worked out from the level apart from the game, as strands are; nothing
//! reads it back.

use crate::areas::What;
use crate::grid::Area;
use crate::kinds::Kind;
use crate::strands::{Passing, passing};
use crate::world::{EntityId, Transform, World};
use crate::zones::Zone;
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
/// So far below the highest of its water, a rim no longer rises and falls.
const RIM: f32 = 0.25;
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

/// The water between two places across: straight along its bottom and top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    /// Where it begins and ends.
    pub across: [f32; 2],
    /// How high its bottom is at the two.
    pub bottom: [f32; 2],
    /// And its top.
    pub top: [f32; 2],
    /// Whether its top is part of the surface, not under a roof.
    pub open: bool,
}

/// One surface.
#[derive(Debug, Clone)]
struct Surface {
    area: Area,
    /// Its water between one place across and the next, and what that was
    /// worked out from.
    strips: Vec<Strip>,
    from: (Zone, Transform),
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
        let mut wet: BTreeMap<EntityId, (Area, &Zone, Transform)> = BTreeMap::new();
        for id in having {
            let zone = world.get(id).and_then(|e| e.zone.as_ref());
            let area = zone.and_then(|z| z.area.as_deref());
            let shown = area.is_some_and(|a| a.does == What::Water && a.drawn.is_some() && !a.off);
            let filled = zone
                .filter(|_| shown)
                .zip(world.world_transform(id))
                .and_then(|(zone, placed)| Some((zone.area(&placed)?, zone, placed)));
            let Some(([low, high], zone, placed)) = filled else {
                continue;
            };
            let in_view = low[0] < seen[1][0]
                && high[0] > seen[0][0]
                && low[1] < seen[1][1]
                && high[1] + HIGHEST > seen[0][1];
            if in_view {
                wet.insert(id, ([low, high], zone, placed));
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
        for (id, (area, zone, placed)) in wet {
            let wide = area[1][0] - area[0][0];
            let count = ((wide / APART).ceil() as usize).clamp(2, MOST) + 1;
            let surface = self.live.entry(id).or_insert_with(|| Surface {
                area,
                strips: strips_of(zone, &placed, &area),
                from: (zone.clone(), placed),
                high: vec![0.0; count],
                speed: vec![0.0; count],
            });
            if surface.high.len() != count || still {
                surface.high = vec![0.0; count];
                surface.speed = vec![0.0; count];
            }
            surface.area = area;
            if surface.from.1 != placed || surface.from.0 != *zone {
                surface.strips = strips_of(zone, &placed, &area);
                surface.from = (zone.clone(), placed);
            }
            for _ in 0..steps {
                surface.go(&passing);
            }
        }
    }

    /// Each surface: whose, and its water in strips, its ripples and its own
    /// small waves counted, at the game's `time`.
    pub fn each<'a>(
        &'a self,
        world: &'a World,
        time: f64,
    ) -> impl Iterator<Item = (EntityId, Vec<Strip>)> + 'a {
        self.live.iter().map(move |(id, surface)| {
            let area = world
                .get(*id)
                .and_then(|e| e.zone.as_ref()?.area.as_deref());
            let waves = area.and_then(|a| a.drawn.as_ref()).map_or(0.0, |d| d.waves);
            let highest = surface.area[1][1];
            let risen = |strip: &Strip| {
                let top = [0, 1].map(|n| {
                    let (x, top) = (strip.across[n], strip.top[n]);
                    let rim = (highest - top) / RIM;
                    if !strip.open || rim >= 1.0 {
                        return top;
                    }
                    let far = f64::from(x);
                    let own = (far * 1.3 + time * 1.7).sin() + 0.6 * (far * 2.9 - time * 2.3).sin();
                    let up = surface.high_at(x) + own as f32 / 1.6 * waves;
                    (top + up * (1.0 - rim.max(0.0))).max(strip.bottom[n])
                });
                Strip { top, ..*strip }
            };
            (*id, surface.strips.iter().map(risen).collect())
        })
    }
}

/// The water filling `zone` as it stands at `placed`, in strips no wider than
/// the columns of its surface: `area` is the box round it.
fn strips_of(zone: &Zone, placed: &Transform, area: &Area) -> Vec<Strip> {
    let from = placed.position;
    let pieces: Vec<Vec<[f32; 2]>> = crate::areas::pieces_of(zone, placed)
        .iter()
        .map(|ring| {
            ring.iter()
                .map(|p| [p.x + from[0], p.y + from[1]])
                .collect()
        })
        .collect();
    let wide = area[1][0] - area[0][0];
    let count = ((wide / APART).ceil() as usize).clamp(2, MOST);
    let mut across: Vec<f32> = (0..=count)
        .map(|n| area[0][0] + wide * n as f32 / count as f32)
        .chain(pieces.iter().flatten().map(|p| p[0]))
        .collect();
    across.sort_by(f32::total_cmp);
    across.dedup_by(|a, b| (*a - *b).abs() < 1.0e-3);
    // How high a piece's bottom and top are at `x`.
    let ends = |ring: &[[f32; 2]], x: f32| {
        let mut ends: Option<[f32; 2]> = None;
        for (n, a) in ring.iter().enumerate() {
            let b = ring[(n + 1) % ring.len()];
            let [low, high] = [a[0].min(b[0]), a[0].max(b[0])];
            if x < low - 1.0e-3 || x > high + 1.0e-3 {
                continue;
            }
            let shares = if high - low < 1.0e-3 {
                [0.0, 1.0]
            } else {
                [((x - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0); 2]
            };
            for share in shares {
                let y = a[1] + (b[1] - a[1]) * share;
                let [least, most] = ends.unwrap_or([y, y]);
                ends = Some([least.min(y), most.max(y)]);
            }
        }
        ends
    };
    let mut strips = Vec::new();
    for two in across.windows(2) {
        let (a, b) = (two[0], two[1]);
        let middle = (a + b) / 2.0;
        let here: Vec<(usize, [f32; 2])> = pieces
            .iter()
            .enumerate()
            .filter_map(|(n, ring)| Some((n, ends(ring, middle)?)))
            .filter(|(_, [low, high])| high - low > 1.0e-4)
            .collect();
        for (n, [_, high]) in &here {
            // Straight between the two, so what's just inside them says how
            // it ends: a side that stands straight up counts for neither.
            let inside = (b - a) * 0.01;
            let (Some(from), Some(to)) =
                (ends(&pieces[*n], a + inside), ends(&pieces[*n], b - inside))
            else {
                continue;
            };
            strips.push(Strip {
                across: [a, b],
                bottom: [from[0], to[0]],
                top: [from[1], to[1]],
                open: !here
                    .iter()
                    .any(|(m, [l, h])| m != n && *h > high + 1.0e-3 && *l < high + 1.0e-3),
            });
        }
    }
    // The surface is what goes on from the highest without a break: water
    // under a roof has none.
    let highest = |s: &Strip| s.top[0].max(s.top[1]) > area[1][1] - 1.0e-3;
    let mut found: Vec<bool> = strips.iter().map(|s| s.open && highest(s)).collect();
    let goes_on =
        |a: &Strip, b: &Strip| a.across[1] == b.across[0] && (a.top[1] - b.top[0]).abs() < 0.02;
    let count = strips.len();
    let near = pieces.len() * 2 + 2;
    for n in 0..count {
        let before = n.saturating_sub(near)..n;
        found[n] |= strips[n].open
            && (before.into_iter()).any(|m| found[m] && goes_on(&strips[m], &strips[n]));
    }
    for n in (0..count).rev() {
        let after = n + 1..(n + near).min(count);
        found[n] |= strips[n].open
            && (after.into_iter()).any(|m| found[m] && goes_on(&strips[n], &strips[m]));
    }
    for (strip, open) in strips.iter_mut().zip(found) {
        strip.open = open;
    }
    strips
}

impl Surface {
    /// How far its surface is above where it rests, at `x` across.
    fn high_at(&self, x: f32) -> f32 {
        let last = self.high.len() - 1;
        let along = ((x - self.area[0][0]) / self.apart()).clamp(0.0, last as f32);
        let n = (along as usize).min(last - 1);
        self.high[n] + (self.high[n + 1] - self.high[n]) * (along - n as f32)
    }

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
