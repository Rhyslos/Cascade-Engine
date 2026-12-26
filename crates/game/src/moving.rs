//! Moving an entity against colliders: it goes as far as it can, stopping
//! against what blocks it instead of passing through, and says what it
//! touched: the ground under it, a wall beside it, a ceiling over it.
//!
//! The entity moves as its collider's box, standing upright on its place
//! as if it weren't turned (so a character leaning into its walk doesn't
//! sink into the ground), or as a point at its place if it has no box. It moves across first, then
//! up or down, each the whole way at once, so however fast it goes it
//! can't skip through something thin. It's blocked by solid colliders,
//! and by one-way colliders only from above: when it comes down onto one
//! from over its top. It's blocked only by colliders sharing one of its
//! layers (a pointlike mover is on layer 1), and never by its own, its
//! parents' or its children's, all the way up and down; brothers and
//! sisters still block each other. Something it already overlaps doesn't hold it, so it can
//! always get out.
//!
//! An entity can drop down through the one-way platforms it stands on
//! ([`World::drop_down`]): they stop holding it until it has fallen clear
//! of them.
//!
//! A collider that carries what stands on it (a moving platform) takes
//! along whatever ended its last move standing on it: before that thing's
//! next move, it's first moved by however far the platform moved since,
//! however it was moved, the platform itself not blocking it.
//!
//! Lines are ground drawn point to point, for hills and slopes. They're
//! met by the middle of the mover's feet, and only from above: it lands
//! on one coming down onto it, jumps up through it from below, and walks
//! along it up and down slopes as steep as the game allows ([`STEEPEST`]
//! unless its settings say otherwise). A steeper slope
//! stops it as a wall would while it walks; in the air, it lands on it.
//! Walking down a slope keeps it on the ground, as long as the slope
//! isn't steeper than that.

use crate::colliders::{Block, FIRST_LAYER, Shape, box_area};
use crate::grid::Area;
use crate::world::{EntityId, Transform, World};
use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    /// Lists of blocks to fill and filter while moving, kept between
    /// moves so a move never makes new ones; taken out while in use, so a
    /// move asking again inside another gets one of its own.
    static SPARE: RefCell<Vec<Vec<Block>>> = const { RefCell::new(Vec::new()) };
}

/// A list of blocks from the spares, empty.
fn spare() -> Vec<Block> {
    SPARE.with(|s| s.borrow_mut().pop()).unwrap_or_default()
}

/// Gives `list` back to the spares.
fn keep(mut list: Vec<Block>) {
    list.clear();
    SPARE.with(|s| {
        let mut spares = s.borrow_mut();
        if spares.len() < 8 {
            spares.push(list);
        }
    });
}

/// What moving remembers about each entity between its moves.
pub(crate) type Moves = BTreeMap<EntityId, Memory>;

/// What moving remembers about one entity.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Memory {
    /// The one-way blocks it's dropping through, by their entity and cell,
    /// until it has fallen clear of them.
    dropping: Vec<Piece>,
    /// What carries it, if its last move ended standing on something that
    /// carries what stands on it, and where that was in the world then.
    on: Option<(EntityId, [f32; 2])>,
}

/// What a move touched.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Touched {
    /// It stands on something, after the move: something solid or one-way
    /// right under any part of it.
    pub ground: bool,
    /// Something stopped it going across.
    pub wall: bool,
    /// Something stopped it going up.
    pub ceiling: bool,
    /// It's pushing a body across: neither a wall nor the ground. Only by
    /// full movement.
    pub pushing: bool,
    /// Something slanted or round stopped it, and it went on along that: only
    /// seen from above, by full movement.
    pub slid: bool,
}

/// How near two edges count as touching, in units: well under a pixel,
/// and over what adding numbers loses.
pub const TOUCHING: f32 = 1.0e-3;

/// The steepest slope a line can be walked up or down, in degrees from
/// flat, unless the game sets another ([`World::set_steepest_slope`]).
pub const STEEPEST: f32 = 50.0;

/// The least and most the steepest slope may be set to, in degrees: flat
/// ground only, to nearly a wall.
pub const STEEPEST_RANGE: (f32, f32) = (0.0, 85.0);

impl World {
    /// Whether things move by full movement (`mover.rs`), at home among
    /// bodies, or by legacy movement, as they did before there were any.
    pub fn set_full_movement(&mut self, full: bool) {
        self.full_movement = full;
    }

    /// How long a tick is, in seconds.
    pub(crate) fn tick_seconds(&self) -> f32 {
        if self.tick > 0.0 {
            self.tick
        } else {
            1.0 / 60.0
        }
    }

    /// Sets the steepest slope walkers can walk, in degrees from flat, kept
    /// to [`STEEPEST_RANGE`]; a number that isn't one leaves [`STEEPEST`].
    pub fn set_steepest_slope(&mut self, degrees: f32) {
        self.steepest_slope = degrees
            .is_finite()
            .then(|| degrees.clamp(STEEPEST_RANGE.0, STEEPEST_RANGE.1));
    }

    /// The steepest slope walkers can walk, in degrees from flat.
    pub fn steepest_slope(&self) -> f32 {
        self.steepest_slope.unwrap_or(STEEPEST)
    }

    /// How far up the steepest walkable slope rises for each unit across.
    fn steepest_rise(&self) -> f32 {
        let (sin, cos) = crate::world::turn(self.steepest_slope() * (std::f32::consts::PI / 180.0));
        sin / cos
    }
}

/// Where the piece of line from `a` to `b` is at `x`, if it's there
/// (never for a piece standing straight up).
pub(crate) fn height_at(piece: [[f32; 2]; 2], x: f32) -> Option<f32> {
    let [a, b] = piece;
    let (low, high) = (a[0].min(b[0]), a[0].max(b[0]));
    if high - low <= f32::EPSILON || x < low - TOUCHING || x > high + TOUCHING {
        return None;
    }
    let t = ((x - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
    Some(a[1] + (b[1] - a[1]) * t)
}

/// The highest of `lines` at `x` between `low` and `high`, and the piece
/// it's on.
fn highest(lines: &[Block], x: f32, low: f32, high: f32) -> Option<(f32, Block)> {
    lines
        .iter()
        .filter_map(|b| Some((height_at(b.line?.1, x)?, *b)))
        .filter(|(h, _)| (low..=high).contains(h))
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

/// What a block is, for remembering it: its entity, and its tile map's
/// cell or its line's piece.
type Piece = (EntityId, Option<i32>, Option<usize>);

fn piece(b: &Block) -> Piece {
    match b.cell {
        Some((_, row)) => (b.entity, Some(row), None),
        None => (b.entity, None, b.line.map(|(n, _)| n)),
    }
}

impl World {
    /// Moves `id` by `by` (across and up, in the world's units) as far as
    /// colliders let it, and says what it touched; nothing if it isn't
    /// there. A tile map's cells are measured at `per_unit` pixels a unit.
    /// A child is moved in its parent's terms, so it ends up where the
    /// world sees it moved to.
    pub fn move_by(&mut self, id: EntityId, by: [f32; 2], per_unit: f32) -> Option<Touched> {
        if self.full_movement {
            return self.go_by(id, by, per_unit);
        }
        if self.get(id)?.character.is_none() {
            self.bodies.walked(id);
        }
        // Carried first, by however far what carries it moved since.
        if let Some((carrier, shift)) = self.carried(id) {
            self.sweep(id, shift, per_unit, Some(carrier));
        }
        let (touched, under) = self.sweep(id, by, per_unit, None)?;
        // Standing on something that carries it: remembered with where
        // that is now.
        let on = under.iter().find_map(|b| {
            let carries = self.get(b.entity)?.blocking()?.carries;
            carries
                .then(|| self.world_transform(b.entity))
                .flatten()
                .map(|placed| (b.entity, placed.position))
        });
        match (on, self.moves.get_mut(&id)) {
            (_, Some(memory)) => {
                memory.on = on;
                if *memory == Memory::default() {
                    self.moves.remove(&id);
                }
            }
            (Some(on), None) => {
                self.moves.insert(
                    id,
                    Memory {
                        on: Some(on),
                        ..Memory::default()
                    },
                );
            }
            (None, None) => {}
        }
        Some(touched)
    }

    /// What carries `id` and how far it moved since `id`'s last move:
    /// nothing if nothing carries it, it no longer carries, or it hasn't
    /// moved.
    fn carried(&self, id: EntityId) -> Option<(EntityId, [f32; 2])> {
        let (carrier, was) = self.moves.get(&id)?.on?;
        if !self.get(carrier)?.blocking()?.carries {
            return None;
        }
        let now = self.world_transform(carrier)?.position;
        let shift = [now[0] - was[0], now[1] - was[1]];
        (shift != [0.0, 0.0] && shift.iter().all(|v| v.is_finite())).then_some((carrier, shift))
    }

    /// Moves `id` by `by` as far as colliders let it, `passing` (what
    /// carries it) not blocking it: what it touched, and what it stands on
    /// after.
    fn sweep(
        &mut self,
        id: EntityId,
        by: [f32; 2],
        per_unit: f32,
        passing: Option<EntityId>,
    ) -> Option<(Touched, Vec<Block>)> {
        let (placed, mut area, layers) = self.mover(id)?;
        let by = by.map(|v| if v.is_finite() { v } else { 0.0 });
        let start = area;
        let mut touched = Touched::default();

        // What could block it: within the box swept the whole way, sharing
        // a layer, not its own, its parents' or its children's, not
        // overlapped already.
        let swept = [
            [
                area[0][0] + by[0].min(0.0),
                area[0][1] + by[1].min(0.0) - TOUCHING,
            ],
            [area[1][0] + by[0].max(0.0), area[1][1] + by[1].max(0.0)],
        ];
        let mut blocks = spare();
        self.blocks_into(swept, per_unit, &mut blocks);
        // Lines near the middle of its feet, the whole way, and as far up
        // and down as it could walk a slope.
        let feet = [(area[0][0] + area[1][0]) / 2.0, area[0][1]];
        let reach = by[0].abs() * self.steepest_rise() + TOUCHING;
        let tall = (area[1][1] - area[0][1]).max(reach);
        let mut lines = spare();
        self.blocks_into(
            [
                [feet[0] + by[0].min(0.0), feet[1] + by[1].min(0.0) - reach],
                [feet[0] + by[0].max(0.0), feet[1] + by[1].max(0.0) + tall],
            ],
            per_unit,
            &mut lines,
        );
        // What it's dropping through (copied: almost always none, which
        // copies nothing).
        let dropping = self
            .moves
            .get(&id)
            .map(|m| m.dropping.clone())
            .unwrap_or_default();
        let holds = |b: &Block| !(b.one_way && dropping.contains(&piece(b)));
        {
            blocks.retain(|b| {
                b.line.is_none()
                    && b.layers & layers != 0
                    && !self.is_family(id, b.entity)
                    && !overlap(&b.area, &start)
                    && holds(b)
                    && Some(b.entity) != passing
            });
            lines.retain(|b| {
                b.line.is_some()
                    && b.layers & layers != 0
                    && !self.is_family(id, b.entity)
                    && holds(b)
                    && Some(b.entity) != passing
            });
        }
        // Walking: standing on something (a line, or the top of a box or
        // a tile, so it can step from flat ground onto a slope), and not
        // going up.
        let walking = by[1] <= 0.0
            && self
                .under(id, start, layers, per_unit)
                .iter()
                .any(|b| holds(b) && Some(b.entity) != passing);

        // Across: only solid blocks, level with it. Walking up a line, a
        // block whose top the line reaches by the block's edge is where the
        // line leads, not a wall (a slope up onto a step's top).
        let mut dx = by[0];
        let walked_on = walking
            .then(|| highest(&lines, feet[0], feet[1] - TOUCHING, feet[1] + TOUCHING))
            .flatten()
            .and_then(|(_, b)| b.line)
            .map(|(_, piece)| piece);
        let rightward = by[0] > 0.0;
        let led_onto = |b: &Block| {
            walked_on.is_some_and(|piece| {
                let edge = if rightward {
                    b.area[0][0]
                } else {
                    b.area[1][0]
                };
                let (low, high) = (piece[0][0].min(piece[1][0]), piece[0][0].max(piece[1][0]));
                height_at(piece, edge.clamp(low, high))
                    .is_some_and(|h| b.area[1][1] <= h + TOUCHING)
            })
        };
        for b in blocks
            .iter()
            .filter(|b| !b.one_way && meets(&b.area, &area, 1) && !led_onto(b))
        {
            if dx > 0.0 && b.area[0][0] >= area[1][0] - TOUCHING {
                let room = (b.area[0][0] - area[1][0]).max(0.0);
                if room < dx {
                    dx = room;
                    touched.wall = true;
                }
            } else if dx < 0.0 && b.area[1][0] <= area[0][0] + TOUCHING {
                let room = (b.area[1][0] - area[0][0]).min(0.0);
                if room > dx {
                    dx = room;
                    touched.wall = true;
                }
            }
        }
        // Walking along a line: up or down it as far as the slope's as
        // steep as can be walked; a steeper one up stops it as a wall.
        let mut dy = by[1];
        if walking && dx != 0.0 {
            let x = feet[0] + dx;
            let reach = dx.abs() * self.steepest_rise() + TOUCHING;
            // A steep piece rising from its feet, or from under them, which
            // it walks into.
            let span = (feet[0].min(x) - TOUCHING, feet[0].max(x) + TOUCHING);
            let steep = lines.iter().any(|b| {
                let Some((_, piece)) = b.line else {
                    return false;
                };
                let foot = if piece[0][1] <= piece[1][1] {
                    piece[0]
                } else {
                    piece[1]
                };
                let starts_here = (span.0..=span.1).contains(&foot[0])
                    && (feet[1] - reach..=feet[1] + reach).contains(&foot[1]);
                let under_feet = height_at(piece, feet[0])
                    .is_some_and(|h| (feet[1] - reach..=feet[1] + TOUCHING).contains(&h));
                height_at(piece, x).is_some_and(|h| h > feet[1] + reach && h <= feet[1] + tall)
                    && (starts_here || under_feet)
            });
            if steep {
                dx = 0.0;
                touched.wall = true;
            } else if let Some((h, _)) = highest(&lines, x, feet[1] - reach, feet[1] + reach) {
                dy = h - feet[1];
            }
        }
        area[0][0] += dx;
        area[1][0] += dx;

        // Up or down: blocks over or under it once it's moved across; a
        // one-way one only coming down onto it from above.
        for b in blocks.iter().filter(|b| meets(&b.area, &area, 0)) {
            if dy > 0.0 && !b.one_way && b.area[0][1] >= area[1][1] - TOUCHING {
                let room = (b.area[0][1] - area[1][1]).max(0.0);
                if room < dy {
                    dy = room;
                    touched.ceiling = true;
                }
            } else if dy < 0.0 && b.area[1][1] <= area[0][1] + TOUCHING {
                let room = (b.area[1][1] - area[0][1]).min(0.0);
                if room > dy {
                    dy = room;
                }
            }
        }
        // Coming down onto a line it was over.
        if dy < 0.0 {
            let x = feet[0] + dx;
            if let Some((h, _)) = highest(&lines, x, feet[1] + dy - TOUCHING, feet[1] + TOUCHING) {
                dy = dy.max(h - feet[1]);
            }
        }
        area[0][1] += dy;
        area[1][1] += dy;

        // Standing on something: a top just under its feet, under any
        // part of it.
        let under: Vec<Block> = self
            .under(id, area, layers, per_unit)
            .into_iter()
            .filter(holds)
            .collect();
        touched.ground = !under.is_empty();

        // The platforms it's dropping through, until it's clear of them.
        if !dropping.is_empty() {
            let near = [
                [area[0][0] - TOUCHING, area[0][1] - TOUCHING],
                [area[1][0] + TOUCHING, area[1][1] + TOUCHING],
            ];
            let still: Vec<_> = self
                .blocks_in(near, per_unit)
                .iter()
                .map(piece)
                .filter(|b| dropping.contains(b))
                .collect();
            if let Some(memory) = self.moves.get_mut(&id) {
                memory.dropping = still;
                if *memory == Memory::default() {
                    self.moves.remove(&id);
                }
            }
        }

        if dx != 0.0 || dy != 0.0 {
            let to = [placed.position[0] + dx, placed.position[1] + dy];
            let parent = self.get(id)?.parent();
            let local = match parent.and_then(|p| self.world_transform(p)) {
                Some(parent) => parent.into_local(to),
                None => to,
            };
            self.place_mut(id)?.position = local;
        }
        keep(blocks);
        keep(lines);
        Some((touched, under))
    }

    /// Lets `id` drop down through the one-way platforms it stands on:
    /// they stop holding it until it has fallen clear of them. Whether it
    /// stood on any.
    pub fn drop_down(&mut self, id: EntityId, per_unit: f32) -> bool {
        if self.full_movement {
            return self.go_down(id, per_unit);
        }
        let Some((_, area, layers)) = self.mover(id) else {
            return false;
        };
        let platforms: Vec<_> = self
            .under(id, area, layers, per_unit)
            .iter()
            .filter(|b| b.one_way)
            .map(piece)
            .collect();
        if platforms.is_empty() {
            return false;
        }
        let memory = self.moves.entry(id).or_default();
        for platform in platforms {
            if !memory.dropping.contains(&platform) {
                memory.dropping.push(platform);
            }
        }
        true
    }

    /// Where `id` stands as a mover, and the layers it's on: its
    /// collider's box upright on its place (so leaning or spinning doesn't
    /// sink it into the ground), or a point at its place on layer 1.
    pub(crate) fn mover(&self, id: EntityId) -> Option<(Transform, Area, u16)> {
        let placed = self.world_transform(id)?;
        let entity = self.get(id)?;
        let upright = Transform {
            rotation: 0.0,
            ..placed
        };
        let (area, layers) = match entity.blocking() {
            Some(collider) => match &collider.shape {
                Shape::Box { size, offset } => {
                    (box_area(&upright, *size, *offset), collider.layers)
                }
                Shape::Tiles | Shape::Line { .. } => {
                    ([placed.position, placed.position], collider.layers)
                }
                round => (
                    crate::colliders::round_area(&upright, round)
                        .unwrap_or([placed.position, placed.position]),
                    collider.layers,
                ),
            },
            None => ([placed.position, placed.position], FIRST_LAYER),
        };
        Some((placed, area, layers))
    }

    /// What `id`, standing in `area` on `layers`, stands on: the blocks
    /// sharing a layer with it, not its own family's, whose top is just
    /// under its feet, under any part of it.
    fn under(&mut self, id: EntityId, area: Area, layers: u16, per_unit: f32) -> Vec<Block> {
        let feet = [
            [area[0][0], area[0][1] - TOUCHING],
            [area[1][0], area[0][1] + TOUCHING],
        ];
        let middle = (area[0][0] + area[1][0]) / 2.0;
        let mut found = spare();
        self.blocks_into(feet, per_unit, &mut found);
        let under = found
            .drain(..)
            .filter(|b| b.layers & layers != 0 && !self.is_family(id, b.entity))
            .filter(|b| match b.line {
                // A line, right at the middle of its feet.
                Some((_, piece)) => {
                    height_at(piece, middle).is_some_and(|h| (h - area[0][1]).abs() <= TOUCHING)
                }
                None => {
                    level(&b.area, &area, 0)
                        && (b.area[1][1] - area[0][1]).abs() <= TOUCHING
                        && b.area[0][1] < area[0][1]
                }
            })
            .collect();
        keep(found);
        under
    }

    /// Whether `other` is `id`, one of its children, grandchildren and so
    /// on, or one of its parents, grandparents and so on: never brothers
    /// and sisters, cousins or the like.
    pub(crate) fn is_family(&self, id: EntityId, other: EntityId) -> bool {
        self.is_below(other, id) || self.is_below(id, other)
    }

    /// Whether `low` is `high` or below it: its child, grandchild and so on.
    fn is_below(&self, low: EntityId, high: EntityId) -> bool {
        if low == high {
            return true;
        }
        if !self.lives(low) || !self.lives(high) {
            return false;
        }
        // Up the packed links, not the records: a living entity's parents
        // are all living, so its slots name them.
        let mut at = low.slot();
        while let Some(link) = self.link(at) {
            if link.up == crate::world::NO_SLOT {
                return false;
            }
            at = link.up as usize;
            if at == high.slot() {
                return true;
            }
        }
        false
    }
}

/// Whether two boxes overlap by more than touching, both ways.
fn overlap(a: &Area, b: &Area) -> bool {
    level(a, b, 0) && level(a, b, 1)
}

/// Whether the block `b` stands in the mover's (`area`) way along `axis`,
/// as [`level`] says, but for a mover with no collider: a point exactly on
/// the line between two blocks meets the one after the line (above it, or
/// right of it), so it never slips between them; one resting on a block's
/// top or beside its right edge doesn't meet it.
pub(crate) fn meets(b: &Area, area: &Area, axis: usize) -> bool {
    if area[1][axis] - area[0][axis] > 0.0 {
        return level(b, area, axis);
    }
    let at = area[0][axis];
    b[0][axis] <= at && at < b[1][axis]
}

/// Whether two boxes overlap by more than touching along `axis` (0 across,
/// 1 up): side by side for 1, one over the other for 0.
pub(crate) fn level(a: &Area, b: &Area, axis: usize) -> bool {
    a[0][axis] < b[1][axis] - TOUCHING && b[0][axis] < a[1][axis] - TOUCHING
}

/// A world on legacy movement, for the tests both movers pass.
#[cfg(test)]
fn new_world() -> World {
    World::default()
}

#[cfg(test)]
#[allow(clippy::duplicate_mod)]
#[path = "moving_tests.rs"]
mod tests;
