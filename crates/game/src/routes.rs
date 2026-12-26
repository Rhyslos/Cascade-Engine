//! Finding a way: someone walking to a place round what blocks, cell by
//! cell on the tile map they stand on (a villager to the shop). The way is
//! found once, as they set off, and walked at one speed, turning their
//! look and playing their character's clips as its own walking does.
//!
//! A cell can be walked on when it's painted, not with a tile villagers
//! keep off, and nothing blocks someone their size there. Characters and others walking don't count: they'll
//! have moved. A way goes any of eight ways, never cutting a corner.

use crate::kinds::Kind;
use crate::tiles::{TileMap, cell_at, cell_middle};
use crate::world::{Entity, EntityId, Transform, World, length};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// The most cells looked at for one way: past it, there's none.
pub const MOST_LOOKED_AT: usize = 50_000;
/// The most points a way kept in a saved game may have.
pub const MOST_POINTS: usize = MOST_LOOKED_AT;
/// How fast someone walks when nothing says, in units a second.
pub const SPEED: f32 = 3.0;

/// Someone walking a way that was found for them.
#[derive(Debug, Clone, PartialEq)]
pub struct Walk {
    /// The points still ahead, in the world, the next one last.
    pub ahead: Vec<[f32; 2]>,
    /// How fast, in units a second.
    pub speed: f32,
    /// How long something's been in its way, in seconds.
    pub stuck: f32,
}

/// How long something may be in someone's way before they look for another,
/// in seconds.
const WAITS: f32 = 0.5;

type Cell = (i32, i32);

/// How dear a step is, across and slantwise, in tenths of a cell.
const STEP: u32 = 10;
const SLANT: u32 = 14;

/// Something about each cell, kept in squares of 32 by 32 cells, made as
/// they're come to: cells looked at together are found together.
#[derive(Debug, Clone)]
struct Cells<T> {
    places: HashMap<Cell, usize>,
    squares: Vec<Vec<Option<T>>>,
    /// The square looked in last, and where it's kept.
    last: Option<(Cell, usize)>,
}

impl<T: Copy> Cells<T> {
    fn new() -> Self {
        Self {
            places: HashMap::new(),
            squares: Vec::new(),
            last: None,
        }
    }

    /// What's kept about `at`, to read or set.
    fn at(&mut self, at: Cell) -> &mut Option<T> {
        let square = (at.0 >> 5, at.1 >> 5);
        let kept = match self.last {
            Some((last, kept)) if last == square => kept,
            _ => {
                let next = self.squares.len();
                let kept = *self.places.entry(square).or_insert(next);
                if kept == next {
                    self.squares.push(vec![None; 32 * 32]);
                }
                self.last = Some((square, kept));
                kept
            }
        };
        let place = ((at.1 & 31) << 5 | (at.0 & 31)) as usize;
        &mut self.squares[kept][place]
    }
}

/// The least a way from `a` to `b` can cost.
fn least(a: Cell, b: Cell) -> u32 {
    let (dx, dy) = (a.0.abs_diff(b.0), a.1.abs_diff(b.1));
    let slants = dx.min(dy);
    slants * SLANT + (dx.max(dy) - slants) * STEP
}

/// The cheapest way from `from` to `to`, both ends in it, over cells `free`
/// says can be walked on (the first needn't be); none if there isn't one.
fn way(from: Cell, to: Cell, mut free: impl FnMut(Cell) -> bool) -> Option<Vec<Cell>> {
    let mut open = BinaryHeap::new();
    // Each cell reached: what it cost and the cell before it.
    let mut reached: Cells<(u32, Cell)> = Cells::new();
    *reached.at(from) = Some((0, from));
    // Of two as good, the one nearer the end, then by place: always the
    // same way for the same level.
    open.push(Reverse((least(from, to), least(from, to), from)));
    let mut looked = 0;
    while let Some(Reverse((guess, ahead, at))) = open.pop() {
        if at == to {
            let mut cells = vec![at];
            let mut here = at;
            while here != from {
                here = (*reached.at(here))?.1;
                cells.push(here);
            }
            cells.reverse();
            return Some(cells);
        }
        let cost = (*reached.at(at))?.0;
        if guess > cost + ahead {
            continue;
        }
        looked += 1;
        if looked > MOST_LOOKED_AT {
            return None;
        }
        for (dx, dy) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let next = (at.0 + dx, at.1 + dy);
            let slant = dx != 0 && dy != 0;
            if !free(next) || slant && !(free((at.0 + dx, at.1)) && free((at.0, at.1 + dy))) {
                continue;
            }
            let cost = cost + if slant { SLANT } else { STEP };
            let there = reached.at(next);
            if there.is_none_or(|(was, _)| cost < was) {
                *there = Some((cost, at));
                let ahead = least(next, to);
                open.push(Reverse((cost + ahead, ahead, next)));
            }
        }
    }
    None
}

/// `points` without those on the straight line between their neighbours.
fn straightened(points: Vec<Cell>) -> Vec<Cell> {
    let turn = |a: Cell, b: Cell| (b.0 - a.0, b.1 - a.1);
    let mut out: Vec<Cell> = Vec::new();
    for (n, at) in points.iter().enumerate() {
        let on_the_way =
            n > 0 && n + 1 < points.len() && turn(points[n - 1], *at) == turn(*at, points[n + 1]);
        if !on_the_way {
            out.push(*at);
        }
    }
    out
}

/// Cells found free or not, for someone of one size on some layers walking
/// on one tile map.
#[derive(Debug, Clone)]
pub struct Known {
    whose: Whose,
    cells: Cells<bool>,
}

/// Whom cells were found free for: the map they walk on, the box they take
/// round their feet (in thousandths of a unit), their layers, and the
/// pixels a unit.
#[derive(Debug, Clone, PartialEq)]
struct Whose {
    map: EntityId,
    box_round: [[i32; 2]; 2],
    layers: u16,
    per_unit: u32,
}

/// Whether `entity` is a character with no parent and no children, or a
/// loose body: something that's never in the way of another's.
pub(crate) fn walks_alone(entity: &Entity) -> bool {
    let moves = entity.character.is_some() || entity.body.as_ref().is_some_and(|b| b.is_loose());
    moves && entity.parent().is_none() && entity.children().is_empty()
}

impl World {
    /// The tile map `who` walks on, with where it stands: of those painted
    /// under their feet, the one with most painted.
    fn walked_map(&self, feet: [f32; 2], per_unit: f32) -> Option<(EntityId, &TileMap, Transform)> {
        let maps = self.iter().filter_map(|(id, entity)| {
            let map = entity.tiles.as_deref()?;
            let seen = self.world_transform(id)?;
            map.get(cell_at(&seen, units(map, per_unit), feet))?;
            Some((id, map, seen))
        });
        maps.max_by_key(|(_, map, _)| map.len())
    }

    /// The way for `who` to walk to `to` in the world, cells measured at
    /// `per_unit` pixels a unit: the points to walk to in turn, `to` itself
    /// last. Somewhere that blocks (someone at a counter) is walked up to,
    /// to a cell beside it. None when there's no way.
    pub fn find_way(
        &mut self,
        who: EntityId,
        to: [f32; 2],
        per_unit: f32,
    ) -> Option<Vec<[f32; 2]>> {
        let mut known = self.known_cells.take();
        let mut colliders = self.lend_colliders(per_unit);
        let found = self.way_through(&mut colliders, &mut known, who, to, per_unit);
        self.colliders = Some(colliders);
        self.known_cells = known.filter(|_| self.get(who).is_some_and(walks_alone));
        found
    }

    fn way_through(
        &self,
        colliders: &mut crate::grid::Kept,
        known: &mut Option<Box<Known>>,
        who: EntityId,
        to: [f32; 2],
        per_unit: f32,
    ) -> Option<Vec<[f32; 2]>> {
        let (placed, area, layers) = self.mover(who)?;
        let feet = placed.position;
        let (on, map, seen) = self.walked_map(feet, per_unit)?;
        let cell = units(map, per_unit);
        let (from, goal) = (cell_at(&seen, cell, feet), cell_at(&seen, cell, to));
        let kept_off = self.maps_kept_off();
        let mut blocks = Vec::new();
        // What others like them found since anything changed holds for them
        // too, unless they've parents or children of their own.
        let thousandths = |p: [f32; 2]| [0, 1].map(|n| ((p[n] - feet[n]) * 1000.0).round() as i32);
        let whose = Whose {
            map: on,
            box_round: area.map(thousandths),
            layers,
            per_unit: per_unit.to_bits(),
        };
        let alone = self.get(who).is_some_and(walks_alone);
        if !alone || known.as_ref().is_none_or(|k| k.whose != whose) {
            *known = Some(Box::new(Known {
                whose,
                cells: Cells::new(),
            }));
        }
        let cells = &mut known.as_mut()?.cells;
        let mut free = |at: Cell| {
            if let Some(known) = *cells.at(at) {
                return known;
            }
            let mut look = || {
                if map.get(at).is_none() {
                    return false;
                }
                let [x, y] = cell_middle(&seen, cell, at);
                let off = |(map, seen): &(&TileMap, Transform)| {
                    let there = map.get(cell_at(seen, units(map, per_unit), [x, y]));
                    there.and_then(|n| map.tile(n)).is_some_and(|t| t.kept_off)
                };
                if kept_off.iter().any(off) {
                    return false;
                }
                let by = [x - feet[0], y - feet[1]];
                let there = area.map(|p| [p[0] + by[0], p[1] + by[1]]);
                self.blocks_with(colliders, there, per_unit, &mut blocks);
                blocks.iter().all(|b| {
                    b.one_way
                        || b.layers & layers == 0
                        || self.is_with(b.entity, who)
                        || self.walks(b.entity)
                        || self.real(b).is_some_and(|real| !real.overlaps_area(&there))
                })
            };
            let found = look();
            *cells.at(at) = Some(found);
            found
        };
        let mut goals = vec![goal];
        if !free(goal) && goal != from {
            let around = (-1..=1).flat_map(|x| (-1..=1).map(move |y| (goal.0 + x, goal.1 + y)));
            goals = around
                .filter(|at| *at != goal && (*at == from || free(*at)))
                .collect();
            goals.sort_by_key(|at| (least(*at, goal), least(*at, from), *at));
        }
        let (end, cells) = goals
            .into_iter()
            .find_map(|end| Some((end, way(from, end, &mut free)?)))?;
        let mut points: Vec<[f32; 2]> = straightened(cells)
            .into_iter()
            .skip(1)
            .map(|at| cell_middle(&seen, cell, at))
            .collect();
        if end == goal {
            // The last cell's middle gives way to the very place.
            points.pop();
            points.push(to);
        }
        Some(points)
    }

    /// The tile maps with tiles villagers keep off, with where each stands.
    fn maps_kept_off(&self) -> Vec<(&TileMap, Transform)> {
        self.iter()
            .filter_map(|(id, entity)| {
                let map = entity.tiles.as_deref()?;
                map.tiles.iter().any(|t| t.kept_off).then_some(())?;
                Some((map, self.world_transform(id)?))
            })
            .collect()
    }

    /// Whether `id` is `who`, or one of its parents or children.
    fn is_with(&self, id: EntityId, who: EntityId) -> bool {
        let up = |mut at: EntityId, to: EntityId| {
            while at != to {
                match self.get(at).and_then(|e| e.parent()) {
                    Some(parent) => at = parent,
                    None => return false,
                }
            }
            true
        };
        up(id, who) || up(who, id)
    }

    /// Whether `id` is someone who walks about.
    pub(crate) fn walks(&self, id: EntityId) -> bool {
        self.get(id)
            .is_some_and(|e| e.character.is_some() || e.walk.is_some())
    }

    /// Moves everyone walking a way on by `seconds`, at game time `now`:
    /// who moved, and who came to the end of theirs.
    /// By full movement they stop at what's in their way, and after a while
    /// go round it.
    pub fn walk_ways(
        &mut self,
        seconds: f32,
        now: f64,
        per_unit: f32,
    ) -> (Vec<EntityId>, Vec<EntityId>) {
        let (mut moved, mut arrived) = (Vec::new(), Vec::new());
        for id in self.having(Kind::Walk) {
            if !self.runs(id) {
                continue;
            }
            let (Some(mut walk), Some(placed)) = (
                self.get(id).and_then(|e| e.walk.clone()),
                self.world_transform(id),
            ) else {
                continue;
            };
            let start = walk.ahead.clone();
            let mut at = placed.position;
            let mut left = walk.speed.max(0.0) * seconds.max(0.0);
            let mut way = [0.0, 0.0];
            while let Some(next) = walk.ahead.last().copied() {
                let by = [next[0] - at[0], next[1] - at[1]];
                let far = length(by);
                if far > left {
                    way = by;
                    at = [at[0] + by[0] / far * left, at[1] + by[1] / far * left];
                    break;
                }
                if far > 0.0 {
                    way = by;
                }
                left -= far;
                at = next;
                walk.ahead.pop();
            }
            if self.full_movement && self.is_stopped(id, at, per_unit) {
                // As it was, but for how far it got.
                walk.ahead = start;
                walk.stuck += seconds;
                moved.push(id);
                if walk.stuck >= WAITS
                    && let Some(to) = walk.ahead.first().copied()
                {
                    walk.stuck = 0.0;
                    self.known_cells = None;
                    if let Some(mut ahead) = self.find_way(id, to, per_unit) {
                        ahead.reverse();
                        walk.ahead = ahead;
                    }
                }
                self.show_way(id, way, now);
                if let Some(entity) = self.state_mut(id) {
                    entity.walk = Some(walk);
                }
                continue;
            }
            walk.stuck = 0.0;
            let parent = self.get(id).and_then(|e| e.parent());
            let local = match parent.and_then(|p| self.world_transform(p)) {
                Some(up) => up.into_local(at),
                None => at,
            };
            if let Some(place) = self.place_mut(id) {
                place.position = local;
                moved.push(id);
            }
            self.show_way(id, way, now);
            if walk.ahead.is_empty() {
                self.stop_way(id, now);
                arrived.push(id);
            } else if let Some(entity) = self.state_mut(id) {
                entity.walk = Some(walk);
            }
        }
        (moved, arrived)
    }

    /// Goes with `id` towards `at` by full movement: whether something stopped
    /// it on the way.
    fn is_stopped(&mut self, id: EntityId, at: [f32; 2], per_unit: f32) -> bool {
        let Some(from) = self.world_transform(id).map(|t| t.position) else {
            return false;
        };
        let by = [at[0] - from[0], at[1] - from[1]];
        self.go_by(id, by, per_unit);
        let to = self.world_transform(id).map_or(from, |t| t.position);
        let short = length([at[0] - to[0], at[1] - to[1]]);
        short > crate::moving::TOUCHING.max(length(by) * 0.5)
    }

    /// Stops `id` walking its way, standing as its character does: whether
    /// it was walking one.
    pub fn stop_way(&mut self, id: EntityId, now: f64) -> bool {
        let was = self.get_mut(id).and_then(|e| e.walk.take()).is_some();
        if was {
            self.stop_walking(id, now);
        }
        was
    }

    /// Turns the look of `id`'s top-down character the way it walks.
    fn show_way(&mut self, id: EntityId, way: [f32; 2], now: f64) {
        let character = self.get(id).and_then(|e| e.character.clone());
        if let Some(character) = character.filter(|c| c.top_down && c.on)
            && way != [0.0, 0.0]
        {
            self.show_walking(id, &character, way, now);
        }
    }
}

/// A map's cell in units.
fn units(map: &TileMap, per_unit: f32) -> [f32; 2] {
    let per_unit = per_unit.max(f32::EPSILON);
    [map.cell[0] as f32 / per_unit, map.cell[1] as f32 / per_unit]
}

/// What's wrong with a walk from a saved game, if anything.
pub fn walk_problem(walk: &Walk) -> Option<String> {
    let far = crate::paths::FURTHEST;
    let fine = |v: &f32| v.is_finite() && v.abs() <= far;
    (walk.ahead.len() > MOST_POINTS
        || !walk.ahead.iter().flatten().all(fine)
        || !(0.0..=crate::paths::FASTEST).contains(&walk.speed))
    .then(|| "the way it was walking can't be read".to_string())
}

#[cfg(test)]
#[path = "routes_tests.rs"]
mod tests;
