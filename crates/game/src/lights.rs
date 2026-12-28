//! Lights: something that shines where the level is dark (a lantern, a
//! glowing rock). A light reaches so far, fading evenly to nothing, and
//! lights the ground and what stands on it in its colour. Tiles that stop
//! light throw a shadow; they're lit themselves a cell deep, so a cave's
//! walls show where its rock begins.
//!
//! [`World::lit`] works out what each light in view shines on, as a shape
//! round it; the renderer adds the lights up over the dark.

use crate::grid::Area;
use crate::kinds::Kind;
use crate::tiles::TileMap;
use crate::world::{EntityId, Transform, World};

/// The furthest a light may reach, in units.
pub const FURTHEST: f32 = 100.0;
/// How far above its entity's feet a light shines from, in units at its
/// size 1: the middle of something about a cell high.
pub const ABOVE: f32 = 0.5;
/// How deep into what stops it a light shows, in units.
const DEEP: f32 = 1.0;
/// The fewest rays a light is cut into, so its edge is round.
const RAYS: usize = 96;

/// An entity's light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// How far it reaches, in units at its entity's size 1.
    pub reach: f32,
    /// Its colour: red, green, blue, 0 to 1.
    pub colour: [f32; 3],
    /// Whether it wavers a little, like a flame.
    pub flickers: bool,
    /// Whether it's lit: game code puts it out and lights it.
    pub on: bool,
}

impl Default for Light {
    /// A lantern's.
    fn default() -> Self {
        Self {
            reach: 5.0,
            colour: [1.0, 0.78, 0.45],
            flickers: false,
            on: true,
        }
    }
}

/// What a light shines on.
#[derive(Debug, Clone, PartialEq)]
pub struct Lit {
    /// Where it shines from, in the world.
    pub at: [f32; 2],
    /// How far it reaches now, in units.
    pub reach: f32,
    /// Its colour as bright as it is now.
    pub colour: [f32; 3],
    /// The edge of what it reaches, going round.
    pub edge: Vec<[f32; 2]>,
}

/// What's wrong with a light, if anything.
pub fn light_problem(light: &Light) -> Option<String> {
    let bright = light.colour.iter().all(|c| (0.0..=1.0).contains(c));
    if !(0.0..=FURTHEST).contains(&light.reach) {
        return Some(format!("its reach can be 0 to {FURTHEST} units"));
    }
    (!bright).then(|| "its colour's parts can be 0 to 1".to_string())
}

/// How bright and how far a flickering light is at `time`, its own way by
/// `n`: each about 1.
pub(crate) fn flicker(time: f64, n: u32) -> (f32, f32) {
    let own = f64::from(n) * 2.4;
    let wave = |fast: f64, off: f64| (time * fast + own * off).sin();
    let sway = (wave(11.0, 1.0) * 0.5 + wave(17.3, 2.0) * 0.3 + wave(5.1, 0.7) * 0.2) as f32;
    (0.92 + 0.08 * sway, 0.98 + 0.02 * sway)
}

/// A side of something that stops light, and whether light comes in by it
/// (or goes out).
#[derive(Debug, Clone, Copy)]
struct Side {
    a: [f32; 2],
    b: [f32; 2],
    comes_in: bool,
}

fn cross(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

/// Adds the sides of the shape `points` (going round) as light from `at`
/// meets them, but for those `inner` says are inside something bigger.
/// Nothing for a shape the light is in.
fn add_sides(
    points: &[[f32; 2]],
    at: [f32; 2],
    inner: impl Fn(usize) -> bool,
    sides: &mut Vec<Side>,
) {
    if points.len() < 3 || crate::zones::inside_outline(points, at) {
        return;
    }
    let pairs = (0..points.len()).map(|n| (points[n], points[(n + 1) % points.len()]));
    let round: f32 = pairs.clone().map(|(a, b)| cross(a, b)).sum();
    for (n, (a, b)) in pairs.enumerate() {
        // With the shape to its left, light on its right comes in.
        let facing = cross(sub(b, a), sub(at, a)) * round.signum();
        if !inner(n) && facing != 0.0 {
            sides.push(Side {
                a,
                b,
                comes_in: facing < 0.0,
            });
        }
    }
}

/// How far along the ray from `at` toward `way` it meets `side`.
fn meets(at: [f32; 2], way: [f32; 2], side: &Side) -> Option<f32> {
    let along = sub(side.b, side.a);
    let across = cross(way, along);
    if across.abs() < 1e-9 {
        return None;
    }
    let to = sub(side.a, at);
    let far = cross(to, along) / across;
    let share = cross(to, way) / across;
    // A hair past its ends, so two sides that meet leave no gap.
    (far > 1e-5 && (-1e-4..=1.0 + 1e-4).contains(&share)).then_some(far)
}

/// How far `p` is from the nearest of `side`.
fn nearest(p: [f32; 2], side: &Side) -> f32 {
    let along = sub(side.b, side.a);
    let to = sub(p, side.a);
    let long = (along[0] * along[0] + along[1] * along[1]).max(f32::EPSILON);
    let share = ((to[0] * along[0] + to[1] * along[1]) / long).clamp(0.0, 1.0);
    (to[0] - along[0] * share).hypot(to[1] - along[1] * share)
}

/// The edge of what a light at `at`, reaching `reach`, shines on past
/// `sides`.
fn edge(at: [f32; 2], reach: f32, sides: &[Side]) -> Vec<[f32; 2]> {
    use std::f32::consts::{PI, TAU};
    let mut angles: Vec<f32> = (0..RAYS)
        .map(|n| TAU * n as f32 / RAYS as f32 - PI)
        .collect();
    // The sides seen in each slice of the round, so a ray looks only at its
    // own slice's.
    let mut slices: Vec<Vec<&Side>> = vec![Vec::new(); RAYS];
    let slice = |angle: f32| ((angle + PI) / TAU * RAYS as f32).floor() as i32;
    for side in sides.iter().filter(|s| nearest(at, s) <= reach) {
        let [from, to] = [side.a, side.b].map(|end| {
            let [x, y] = sub(end, at);
            y.atan2(x)
        });
        // Just either side of a corner: past it, and stopped by it.
        for angle in [from, to] {
            angles.extend([angle - 1e-3, angle, angle + 1e-3]);
        }
        let (low, high) = (from.min(to), from.max(to));
        // The short way round, which may be over the back.
        let (low, high) = match high - low > PI {
            true => (high, low + TAU),
            false => (low, high),
        };
        // One more to each side, for the rays just past its corners.
        for n in slice(low) - 1..=slice(high) + 1 {
            slices[n.rem_euclid(RAYS as i32) as usize].push(side);
        }
    }
    angles.sort_by(f32::total_cmp);
    angles.dedup();
    let ends = angles.into_iter().map(|angle| {
        let way = [angle.cos(), angle.sin()];
        let near = &slices[slice(angle).rem_euclid(RAYS as i32) as usize];
        let (mut first, mut out) = (f32::INFINITY, f32::INFINITY);
        for side in near.iter().filter(|s| s.comes_in) {
            if let Some(far) = meets(at, way, side) {
                first = first.min(far);
            }
        }
        if first < reach {
            for side in near.iter().filter(|s| !s.comes_in) {
                if let Some(far) = meets(at, way, side)
                    && far > first - 1e-3
                {
                    out = out.min(far);
                }
            }
        }
        let far = reach.min(first + DEEP).min(out);
        [at[0] + way[0] * far, at[1] + way[1] * far]
    });
    ends.collect()
}

/// Adds the sides of `map`'s cells that stop light within `reach` of
/// `at`, the map standing at `placed` and `per_unit` pixels a unit.
fn add_map(
    map: &TileMap,
    placed: &Transform,
    per_unit: f32,
    at: [f32; 2],
    reach: f32,
    sides: &mut Vec<Side>,
) {
    let per_unit = per_unit.max(f32::EPSILON);
    let cell = map.cell.map(|v| v as f32 / per_unit);
    let stops = |c: (i32, i32)| {
        map.get(c)
            .and_then(|name| map.tile(name))
            .filter(|t| t.stops_light)
    };
    let whole = |c: (i32, i32)| stops(c).is_some_and(|t| t.outline.len() < 3);
    let corners = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]]
        .map(|[x, y]| [at[0] + x * reach, at[1] + y * reach])
        .map(|p| crate::tiles::cell_at(placed, cell, p));
    let of = |f: fn(i32, i32) -> i32, pick: fn(&(i32, i32)) -> i32| {
        corners.iter().map(pick).reduce(f).unwrap_or(0)
    };
    for x in of(i32::min, |c| c.0)..=of(i32::max, |c| c.0) {
        for y in of(i32::min, |c| c.1)..=of(i32::max, |c| c.1) {
            let Some(tile) = stops((x, y)) else {
                continue;
            };
            let in_world = |p: [f32; 2]| {
                let local = [(x as f32 + p[0]) * cell[0], (y as f32 + p[1]) * cell[1]];
                placed.then(&Transform::at(local)).position
            };
            if tile.outline.len() < 3 {
                let points = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].map(in_world);
                let beside = [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)];
                add_sides(&points, at, |n| whole(beside[n]), sides);
                continue;
            }
            let [nx, ny] = map.nudge(tile);
            let outline = tile.outline.iter().map(|p| [p[0] + nx, p[1] + ny]);
            let outline = map.turn((x, y)).outline(outline.collect(), map.cell);
            let size = map.cell.map(|v| v.max(1) as f32);
            let points: Vec<[f32; 2]> = outline
                .iter()
                .map(|p| in_world([p[0] / size[0], 1.0 - p[1] / size[1]]))
                .collect();
            add_sides(&points, at, |_| false, sides);
        }
    }
}

impl World {
    /// Where the light of `id` shines from and how far, as it's set.
    pub fn light_place(&self, id: EntityId) -> Option<([f32; 2], f32)> {
        let light = self.get(id)?.light.as_deref()?;
        let placed = self.world_transform(id)?;
        let at = placed.then(&Transform::at([0.0, ABOVE])).position;
        Some((at, light.reach * placed.scale.abs()))
    }

    /// Whether `id` is shown: neither it nor a parent is hidden.
    fn is_shown(&self, id: EntityId) -> bool {
        let mut at = Some(id);
        while let Some(entity) = at.and_then(|id| self.get(id)) {
            if entity.hidden {
                return false;
            }
            at = entity.parent();
        }
        true
    }

    /// What each light seen within `view` shines on at game time `time`,
    /// cells measured at `per_unit` pixels a unit. One put out, or whose
    /// entity is hidden, shines on nothing.
    pub fn lit(&self, view: Area, per_unit: f32, time: f64) -> Vec<Lit> {
        let lights = self.having(Kind::Light);
        if lights.is_empty() {
            return Vec::new();
        }
        let maps: Vec<(&TileMap, Transform)> = self
            .iter()
            .filter_map(|(id, entity)| {
                let map = entity.tiles.as_deref()?;
                map.tiles.iter().any(|t| t.stops_light).then_some(())?;
                Some((map, self.world_transform(id)?))
            })
            .collect();
        lights
            .into_iter()
            .filter_map(|id| {
                let light = self.get(id)?.light.as_deref().filter(|l| l.on)?;
                let (at, reach) = self.light_place(id)?;
                let (bright, far) = match light.flickers {
                    true => flicker(time, id.slot() as u32),
                    false => (1.0, 1.0),
                };
                let reach = reach * far;
                let seen = (0..2).all(|n| at[n] + reach > view[0][n] && at[n] - reach < view[1][n]);
                if !(reach > 0.0 && reach.is_finite() && seen && self.is_shown(id)) {
                    return None;
                }
                let mut sides = Vec::new();
                for (map, placed) in &maps {
                    add_map(map, placed, per_unit, at, reach, &mut sides);
                }
                Some(Lit {
                    at,
                    reach,
                    colour: light.colour.map(|c| c * bright),
                    edge: edge(at, reach, &sides),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "lights_tests.rs"]
mod tests;
