//! Strands: ropes, vines, hair, capes and flags that hang, and grass that
//! grows. They bend in the wind, sway, trail behind what they're on and are
//! brushed aside by what passes. They're decoration: they're worked out from
//! the level apart from the game ([`Strands::step`]), and nothing reads them
//! back, so a level plays the same without them.

use crate::grid::Area;
use crate::kinds::Kind;
use crate::random::Random;
use crate::world::{EntityId, Transform, World, length};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The longest a strand may be, in units.
pub const LONGEST: f32 = 100.0;
/// The most strands one part has side by side.
pub const MOST: u32 = 64;
/// How long one of a strand's straight pieces is, in units, as near as can
/// be.
const PIECE: f32 = 0.25;
/// The most pieces a strand is made of.
const MOST_PIECES: usize = 24;
/// How long one step takes, in seconds.
const STEP: f32 = 1.0 / 60.0;
/// The most steps caught up on at once.
const MOST_STEPS: u32 = 4;
/// Moved farther than this in a step, a strand comes along whole.
const JUMP: f32 = 3.0;

/// Strands on an entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Strand {
    /// Grows up from its place, as grass does, rather than hanging from it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub grows: bool,
    /// Where it starts, from its entity's place.
    #[serde(with = "crate::short")]
    pub at: [f32; 2],
    /// Where its other end is held: none for one that hangs free.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub to: Option<[f32; 2]>,
    /// How long it is, in units.
    #[serde(with = "crate::short")]
    pub long: f32,
    /// How many side by side.
    pub count: u32,
    /// How far across they're spread, in units.
    #[serde(with = "crate::short")]
    pub across: f32,
    /// How thick it is where it starts, and at its tip, in units.
    #[serde(with = "crate::short")]
    pub thick: [f32; 2],
    /// Its colour where it starts.
    #[serde(with = "crate::short")]
    pub colour: [f32; 4],
    /// Its colour at its tip.
    #[serde(with = "crate::short")]
    pub tip: [f32; 4],
    /// How stiff it is, from 0 to 1.
    #[serde(with = "crate::short")]
    pub stiff: f32,
    /// How well it catches the wind.
    #[serde(with = "crate::short")]
    pub catches: f32,
    /// How much it sways with no wind at all, from 0 to 1.
    #[serde(with = "crate::short")]
    pub sways: f32,
    /// The picture along it: its colours alone if none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shows: Option<Shows>,
}

/// A picture along a strand, in its colours' tint.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Shows {
    /// The picture, by its key.
    pub picture: String,
    /// The piece of it: all of it if none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub piece: Option<String>,
    /// It lies along the strand, its left where that starts, as a flag's does
    /// from its pole; or hangs down it, and stands up what grows.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lies: bool,
    /// It comes again every so many units: 0 for once, over all of it.
    #[serde(with = "crate::short")]
    pub every: f32,
}

impl Default for Strand {
    fn default() -> Self {
        Self {
            grows: false,
            at: [0.0, 0.0],
            to: None,
            long: 2.0,
            count: 1,
            across: 0.0,
            thick: [0.12, 0.12],
            colour: [0.55, 0.42, 0.28, 1.0],
            tip: [0.55, 0.42, 0.28, 1.0],
            stiff: 0.0,
            catches: 1.0,
            sways: 0.1,
            shows: None,
        }
    }
}

impl Strand {
    /// A tuft of grass.
    pub fn grass() -> Self {
        Self {
            grows: true,
            long: 0.8,
            count: 7,
            across: 1.0,
            thick: [0.12, 0.03],
            colour: [0.18, 0.42, 0.24, 1.0],
            tip: [0.45, 0.72, 0.33, 1.0],
            stiff: 0.3,
            sways: 0.4,
            ..Self::default()
        }
    }

    /// A cape, or a flag.
    pub fn cloth() -> Self {
        Self {
            long: 1.2,
            thick: [0.4, 0.8],
            colour: [0.72, 0.16, 0.2, 1.0],
            tip: [0.5, 0.1, 0.16, 1.0],
            catches: 2.0,
            sways: 0.2,
            ..Self::default()
        }
    }
}

/// What's wrong with a strand, if anything.
pub fn strand_problem(strand: &Strand) -> Option<String> {
    let within = |v: f32, least: f32, most: f32| v.is_finite() && (least..=most).contains(&v);
    let ends = strand.at.iter().chain(strand.to.iter().flatten());
    if !within(strand.long, 0.05, LONGEST)
        || !within(strand.across, 0.0, LONGEST)
        || !strand.thick.iter().all(|t| within(*t, 0.0, LONGEST))
        || !ends.into_iter().all(|v| within(*v, -LONGEST, LONGEST))
    {
        return Some(format!("it can be up to {LONGEST} units long"));
    }
    if !(1..=MOST).contains(&strand.count) {
        return Some(format!("it can have 1 to {MOST} side by side"));
    }
    if let Some(shows) = &strand.shows
        && !(shows.every == 0.0 || within(shows.every, 0.05, LONGEST))
    {
        return Some(format!(
            "its picture comes again every 0.05 to {LONGEST} units, or 0 for once"
        ));
    }
    let colours = strand.colour.iter().chain(&strand.tip);
    if !colours.into_iter().all(|c| within(*c, 0.0, 1.0)) {
        return Some("its colours' parts can be 0 to 1".to_string());
    }
    let shares = [strand.stiff, strand.sways];
    if !shares.iter().all(|v| within(*v, 0.0, 1.0)) || !within(strand.catches, 0.0, 100.0) {
        return Some("how stiff it is and how it sways go from 0 to 1".to_string());
    }
    None
}

/// Every strand in the level, as it hangs now.
#[derive(Debug, Clone, Default)]
pub struct Strands {
    live: BTreeMap<EntityId, Live>,
    /// The time they were last moved on to.
    at: f64,
    /// Steps taken, for swaying.
    steps: u64,
}

/// An entity's strands.
#[derive(Debug, Clone)]
struct Live {
    made: Strand,
    placed: Transform,
    blades: Vec<Blade>,
}

/// One strand: the points along it, and where they were a step ago.
#[derive(Debug, Clone)]
struct Blade {
    points: Vec<[f32; 2]>,
    was: Vec<[f32; 2]>,
    /// How far across it starts, how long it is, and how it leans: a little
    /// of its own each.
    across: f32,
    long: f32,
    lean: f32,
}

/// Something going past strands.
pub(crate) struct Passing {
    pub(crate) area: Area,
    pub(crate) moving: [f32; 2],
}

fn add(a: [f32; 2], b: [f32; 2], by: f32) -> [f32; 2] {
    [a[0] + b[0] * by, a[1] + b[1] * by]
}

impl Strands {
    /// Lets them all go: the game stopped, or went to another level.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Moves the strands in `seen` on to `time`; the rest wait. Going back in
    /// time, or with `still` set, as while the game's stopped, they hang as
    /// they come to rest.
    pub fn step(&mut self, world: &World, time: f64, seen: &Area, still: bool) {
        let having = world.having(Kind::Strand);
        if having.is_empty() {
            self.live.clear();
            self.at = time;
            return;
        }
        let due = ((time - self.at) / f64::from(STEP) + 0.01).floor();
        let back = time < self.at;
        let steps = if still || back {
            0
        } else {
            (due.max(0.0) as u32).min(MOST_STEPS)
        };
        if still || back || due > f64::from(MOST_STEPS) {
            self.at = time;
        } else {
            self.at += due.max(0.0) * f64::from(STEP);
        }
        self.live.retain(|id, _| having.binary_search(id).is_ok());
        let passing = if steps > 0 {
            passing(world, seen)
        } else {
            Vec::new()
        };
        let winds = if steps > 0 {
            world.winds()
        } else {
            Default::default()
        };
        for id in having {
            let Some(strand) = world.get(id).and_then(|e| e.strand.as_deref()) else {
                continue;
            };
            let Some(placed) = world.world_transform(id) else {
                continue;
            };
            let far = (strand.long + strand.across) * placed.scale.abs() + 1.0;
            let [x, y] = placed.then(&Transform::at(strand.at)).position;
            let near = x > seen[0][0] - far
                && x < seen[1][0] + far
                && y > seen[0][1] - far
                && y < seen[1][1] + far;
            if !near || strand_problem(strand).is_some() {
                self.live.remove(&id);
                continue;
            }
            let fresh = self.live.get(&id).is_none_or(|live| {
                live.made != *strand || ((still || back) && live.placed != placed)
            });
            if fresh {
                let mut live = Live::new(strand, &placed, id.slot() as u64);
                live.settle(world);
                self.live.insert(id, live);
            }
            let Some(live) = self.live.get_mut(&id) else {
                continue;
            };
            let blows = winds.at([x, y]);
            for step in 0..steps {
                let share = (step + 1) as f32 / steps as f32;
                let now = live.placed.toward(&placed, share);
                live.go(world, &now, blows, &passing, self.steps + u64::from(step));
            }
            live.placed = placed;
        }
        self.steps += u64::from(steps);
    }

    /// Each strand on each entity, in order: whose, how it's made and the
    /// points along it.
    pub fn each(&self) -> impl Iterator<Item = (EntityId, &Strand, &[[f32; 2]])> {
        self.live.iter().flat_map(|(id, live)| {
            let blades = live.blades.iter();
            blades.map(move |b| (*id, &live.made, b.points.as_slice()))
        })
    }
}

impl Transform {
    /// Between it and `to`, `share` of the way.
    fn toward(&self, to: &Transform, share: f32) -> Transform {
        let around = std::f32::consts::TAU;
        let turn = to.rotation - self.rotation;
        let turn = turn - (turn / around).round() * around;
        Transform {
            position: [0, 1]
                .map(|n| self.position[n] + (to.position[n] - self.position[n]) * share),
            rotation: self.rotation + turn * share,
            ..*to
        }
    }
}

/// What goes past strands in `seen` now: bodies and characters on the move.
pub(crate) fn passing(world: &World, seen: &Area) -> Vec<Passing> {
    let mut found = Vec::new();
    for id in world
        .having(Kind::Character)
        .into_iter()
        .chain(world.bodies_on_the_move())
    {
        let Some((moving, _)) = world.speed_of(id) else {
            continue;
        };
        if length(moving) < 0.3 {
            continue;
        }
        let entity = world.get(id);
        let placed = world.world_transform(id);
        let area = entity
            .zip(placed)
            .and_then(|(e, placed)| crate::colliders::area_of(e, &placed, 16.0));
        let Some(area) = area else {
            continue;
        };
        let in_view = area[0][0] < seen[1][0]
            && area[1][0] > seen[0][0]
            && area[0][1] < seen[1][1]
            && area[1][1] > seen[0][1];
        if in_view {
            found.push(Passing { area, moving });
        }
    }
    found
}

impl Live {
    fn new(strand: &Strand, placed: &Transform, seed: u64) -> Self {
        let mut random = Random::new(seed.wrapping_add(7));
        let mut own = |most: f32| (random.float() as f32 * 2.0 - 1.0) * most;
        let count = strand.count as usize;
        let mut live = Self {
            made: strand.clone(),
            placed: *placed,
            blades: Vec::with_capacity(count),
        };
        for n in 0..count {
            let spread = if count > 1 {
                (n as f32 / (count - 1) as f32 - 0.5) * strand.across
            } else {
                0.0
            };
            let several = f32::from(u8::from(count > 1));
            let gap = strand.across / count as f32;
            let long = strand.long * (1.0 - 0.3 * several * own(1.0).abs());
            let pieces = ((long / PIECE).ceil() as usize).clamp(3, MOST_PIECES);
            let mut blade = Blade {
                points: vec![[0.0, 0.0]; pieces + 1],
                was: Vec::new(),
                across: spread + several * own(0.4) * gap,
                long,
                lean: several * own(0.25),
            };
            for n in 0..blade.points.len() {
                blade.points[n] = live.rest(&blade, placed, n);
            }
            blade.was.clone_from(&blade.points);
            live.blades.push(blade);
        }
        live
    }

    /// Where the point `n` of `blade` is with nothing bending it: on a line up
    /// or down from where it starts, or straight to its other end.
    fn rest(&self, blade: &Blade, placed: &Transform, n: usize) -> [f32; 2] {
        let share = n as f32 / (blade.points.len() - 1) as f32;
        let made = &self.made;
        let start = [made.at[0] + blade.across, made.at[1]];
        if let Some(to) = made.to {
            let to = [to[0] + blade.across, to[1]];
            let at = [0, 1].map(|n| start[n] + (to[n] - start[n]) * share);
            return placed.then(&Transform::at(at)).position;
        }
        let along = blade.long * share;
        let up = if made.grows { along } else { -along };
        let at = [start[0] + blade.lean * along * share, start[1] + up];
        placed.then(&Transform::at(at)).position
    }

    /// Has it hang as it comes to rest.
    fn settle(&mut self, world: &World) {
        let (placed, sways) = (self.placed, self.made.sways);
        self.made.sways = 0.0;
        for _ in 0..240 {
            self.go(world, &placed, [0.0, 0.0], &[], 0);
        }
        self.made.sways = sways;
    }

    /// One step, its entity standing at `placed`.
    fn go(
        &mut self,
        world: &World,
        placed: &Transform,
        blows: [f32; 2],
        passing: &[Passing],
        step: u64,
    ) {
        let pull = world.gravity();
        let made = self.made.clone();
        let mut blades = std::mem::take(&mut self.blades);
        let time = step as f32 * STEP;
        for blade in &mut blades {
            let start = self.rest(blade, placed, 0);
            let by = [0, 1].map(|n| start[n] - blade.points[0][n]);
            if length(by) > JUMP {
                for p in blade.points.iter_mut().chain(blade.was.iter_mut()) {
                    *p = add(*p, by, 1.0);
                }
            }
        }
        // Only what's by them brushes them.
        let mut round = [[f32::INFINITY; 2], [f32::NEG_INFINITY; 2]];
        for p in blades.iter().flat_map(|b| &b.points) {
            for x in 0..2 {
                round[0][x] = round[0][x].min(p[x]);
                round[1][x] = round[1][x].max(p[x]);
            }
        }
        let by_them = |one: &&Passing| {
            let [low, high] = one.area;
            (0..2).all(|x| low[x] - 0.05 < round[1][x] && high[x] + 0.05 > round[0][x])
        };
        let passing: Vec<&Passing> = passing.iter().filter(by_them).collect();
        for (which, blade) in blades.iter_mut().enumerate() {
            let last = blade.points.len() - 1;
            let start = self.rest(blade, placed, 0);
            let ripple = time * 1.9 + start[0] * 0.7 + which as f32 * 0.4;
            for n in 1..=last {
                let (at, was) = (blade.points[n], blade.was[n]);
                let speed = [0, 1].map(|x| (at[x] - was[x]) / STEP);
                let mut gains = if made.grows { [0.0, 0.0] } else { pull };
                let share = n as f32 / last as f32;
                // Grass always stands up a little.
                let stiff = if made.grows {
                    made.stiff.max(0.03)
                } else {
                    made.stiff
                };
                if stiff > 0.0 {
                    let rest = self.rest(blade, placed, n);
                    for x in 0..2 {
                        gains[x] += (rest[x] - at[x]) * stiff * 600.0;
                    }
                }
                let swaying = (ripple - share * 1.5).sin() + 0.4 * (ripple * 2.3).sin();
                gains[0] += swaying * made.sways * 14.0 * share;
                for x in 0..2 {
                    if blows != [0.0, 0.0] {
                        gains[x] += (blows[x] - speed[x]) * made.catches * 3.0 * share;
                    }
                }
                if blows != [0.0, 0.0] {
                    // Wind never blows quite evenly: it flutters.
                    let hard = length(blows) * made.catches * 0.8;
                    gains[1] += (time * 11.0 - share * 5.0 + which as f32).sin() * hard;
                }
                for one in &passing {
                    let [low, high] = one.area;
                    let inside = at[0] > low[0] - 0.05
                        && at[0] < high[0] + 0.05
                        && at[1] > low[1] - 0.05
                        && at[1] < high[1] + 0.05;
                    if inside {
                        for x in 0..2 {
                            gains[x] += (one.moving[x] - speed[x]) * 12.0;
                        }
                    }
                }
                let kept = 1.0 - 2.5 * STEP;
                blade.was[n] = at;
                blade.points[n] =
                    [0, 1].map(|x| at[x] + (at[x] - was[x]) * kept + gains[x] * STEP * STEP);
            }
            let held = made.to.map(|_| self.rest(blade, placed, last));
            let piece = blade.long * placed.scale.abs() / last as f32;
            for _ in 0..8 {
                blade.points[0] = start;
                if let Some(held) = held {
                    blade.points[last] = held;
                }
                for n in 0..last {
                    let (a, b) = (blade.points[n], blade.points[n + 1]);
                    let by = [b[0] - a[0], b[1] - a[1]];
                    let far = length(by).max(1.0e-6);
                    let off = (far - piece) / far;
                    let firm = |at: usize| at == 0 || (at == last && held.is_some());
                    let (one, two) = match (firm(n), firm(n + 1)) {
                        (true, true) => (0.0, 0.0),
                        (true, false) => (0.0, 1.0),
                        (false, true) => (1.0, 0.0),
                        (false, false) => (0.5, 0.5),
                    };
                    blade.points[n] = add(a, by, off * one);
                    blade.points[n + 1] = add(b, by, -off * two);
                }
            }
            blade.was[0] = start;
            if let Some(held) = held {
                blade.was[last] = held;
            }
            let lost = blade.points.iter().flatten().any(|v| !v.is_finite());
            if lost {
                for n in 0..=last {
                    blade.points[n] = self.rest(blade, placed, n);
                }
                blade.was.clone_from(&blade.points);
            }
        }
        self.blades = blades;
    }
}

#[cfg(test)]
#[path = "strands_tests.rs"]
mod tests;
