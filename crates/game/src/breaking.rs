//! Things that break: an entity's collider shattered or sliced into bits,
//! each a body of its own wearing its part of the picture, that weigh and
//! move as the whole did; and tiles with strength, broken out of their map,
//! what's left hanging coming down.

use crate::asking::Looking;
use crate::body::{Body, HEAVIEST, Moves};
use crate::colliders::{Collider, Shape, points_of};
use crate::random::Random;
use crate::tiles::TileMap;
use crate::world::{EntityId, Look, Transform, World, length};
use physics::breaking::{Broken, box_of, shattered, sliced};
use physics::maths::{V2, v2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The most bits something breaks into.
pub const MOST_BITS: u32 = 32;
/// The most bits left lying about: past it, the oldest go first.
pub const MOST_LYING: usize = 300;
/// The longest bits lie about, in seconds.
pub const LONGEST: f32 = 600.0;
/// How long bits take to fade, in seconds.
pub(crate) const FADES: f32 = 0.6;
/// The most tiles that come down as one.
const MOST_HANGING: usize = 200;
/// The fastest bits fly apart, in units a second.
pub(crate) const FLIES: f32 = 10.0;

/// How an entity breaks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Breaks {
    /// How many bits it breaks into.
    pub bits: u32,
    /// How hard a hit breaks it: 0 for only game code.
    #[serde(with = "crate::short")]
    pub hard: f32,
    /// How long its bits lie about, in seconds: 0 for good.
    #[serde(with = "crate::short")]
    pub lasts: f32,
    /// How fast its bits fly from where it's hit: 1 as made.
    #[serde(with = "crate::short")]
    pub flies: f32,
    /// Its bits break too, into fewer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// In 3D, only what's no farther than so many metres from the hit comes off:
    /// the rest stays while something holds it. At 0 all of it breaks up.
    #[serde(with = "crate::short", skip_serializing_if = "is_all")]
    pub near: f32,
    /// In 3D, its colour inside: none for its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inside: Option<[f32; 3]>,
    /// The moment played as it breaks: empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub moment: String,
}

impl Default for Breaks {
    fn default() -> Self {
        Self {
            bits: 6,
            hard: 15.0,
            lasts: 5.0,
            flies: 1.0,
            again: false,
            near: 0.0,
            inside: None,
            moment: String::new(),
        }
    }
}

fn is_all(near: &f32) -> bool {
    *near == 0.0
}

/// What's wrong with how something breaks, if anything.
pub fn breaks_problem(breaks: &Breaks) -> Option<String> {
    let within = |v: f32, most: f32| v.is_finite() && (0.0..=most).contains(&v);
    if !(2..=MOST_BITS).contains(&breaks.bits) {
        return Some(format!("it breaks into 2 to {MOST_BITS} bits"));
    }
    if !within(breaks.hard, HEAVIEST)
        || !within(breaks.lasts, LONGEST)
        || !within(breaks.flies, 100.0)
        || !within(breaks.near, 1_000.0)
    {
        return Some(format!("its bits lie about for up to {LONGEST} seconds"));
    }
    None
}

/// A hit hard enough to break something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hit {
    /// What was hit.
    pub(crate) id: EntityId,
    /// Where.
    pub(crate) at: [f32; 2],
    /// How hard.
    pub(crate) knock: f32,
}

/// A cell of a tile map.
type Cell = (i32, i32);

/// The cells of a tile map that are hit, each where and how hard.
type CellHits = BTreeMap<(i32, i32), ([f32; 2], f32)>;

/// What broke in a tick.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Broke {
    /// What broke, to be taken away once it's been told.
    pub broken: Vec<EntityId>,
    /// Bits that have faded away, to be taken away.
    pub faded: Vec<EntityId>,
    /// Tile maps with tiles broken out of them.
    pub maps: Vec<EntityId>,
}

/// How something's broken.
enum How {
    /// Into so many bits, more of them near a place, if one's given.
    Bits(u32, Option<[f32; 2]>),
    /// Along a line through a place, going a way.
    Along([f32; 2], [f32; 2]),
}

fn given(points: &[[f32; 2]]) -> Vec<V2> {
    points.iter().map(|p| V2::from(*p)).collect()
}

fn back(points: &[V2]) -> Vec<[f32; 2]> {
    points.iter().map(|p| (*p).into()).collect()
}

/// Places to shatter an outline round: `count` inside it, near `at` rather
/// than far, if it's given.
fn places(points: &[V2], count: u32, at: Option<V2>, random: &mut Random) -> Vec<V2> {
    let (low, high) = box_of(points);
    let mut found = Vec::new();
    for _ in 0..count * 12 {
        if found.len() >= count as usize {
            break;
        }
        let share = [random.float() as f32, random.float() as f32];
        let mut p = v2(
            low.x + (high.x - low.x) * share[0],
            low.y + (high.y - low.y) * share[1],
        );
        if let Some(at) = at.filter(|_| found.len() % 2 == 0) {
            let near = random.float() as f32;
            p = at + (p - at) * near;
        }
        if physics::cutting::is_inside(points, p) {
            found.push(p);
        }
    }
    found
}

impl World {
    /// Notes a hit on `id` at `at`, if it's hard enough to break it.
    pub(crate) fn note_break(&mut self, id: EntityId, at: [f32; 2], knock: f32) {
        let breaks = self.get(id).and_then(|e| e.breaks.as_deref());
        if breaks.is_some_and(|b| b.hard > 0.0 && knock >= b.hard)
            && !self.breaking.iter().any(|h| h.id == id)
        {
            self.breaking.push(Hit { id, at, knock });
        }
    }

    /// Notes a hit on the tile map `id` at `at`, `into` pointing into it.
    pub(crate) fn note_tile_hit(
        &mut self,
        id: EntityId,
        at: [f32; 2],
        into: [f32; 2],
        knock: f32,
        per_unit: f32,
    ) {
        for far in [0.05, -0.05] {
            let at = [at[0] + into[0] * far, at[1] + into[1] * far];
            if let Some(cell) = self.strong_cell(id, at, per_unit)
                && cell.1 <= knock
            {
                self.tile_hits.push((cell.0, Hit { id, at, knock }));
                return;
            }
        }
    }

    /// The cell of the tile map `id` at `at` in the world, and how strong its
    /// tile is, for one that breaks.
    fn strong_cell(&self, id: EntityId, at: [f32; 2], per_unit: f32) -> Option<((i32, i32), f32)> {
        let map = self.get(id)?.tiles.as_deref()?;
        let placed = self.world_transform(id)?;
        let size = cell_size(map, per_unit);
        let cell = crate::tiles::cell_at(&placed, size, at);
        Some((cell, strength(map, cell)?))
    }

    /// Breaks what was hit hard enough since last time, brings down tiles left
    /// hanging, and fades the bits lying about over a tick of `seconds`.
    pub fn break_due(&mut self, seconds: f32, per_unit: f32) -> Broke {
        let mut done = Broke::default();
        for hit in std::mem::take(&mut self.breaking) {
            let Some(breaks) = self.get(hit.id).and_then(|e| e.breaks.as_deref()).cloned() else {
                continue;
            };
            let how = How::Bits(breaks.bits, Some(hit.at));
            if self
                .break_up(hit.id, &how, Some((hit.at, hit.knock)), per_unit)
                .is_empty()
            {
                continue;
            }
            done.broken.push(hit.id);
        }
        let mut cells: BTreeMap<EntityId, CellHits> = BTreeMap::new();
        for (cell, hit) in std::mem::take(&mut self.tile_hits) {
            let hits = cells.entry(hit.id).or_default();
            hits.insert(cell, (hit.at, hit.knock));
        }
        for (map, hits) in cells {
            self.break_cells(map, &hits, per_unit);
            done.maps.push(map);
        }
        done.maps.extend(std::mem::take(&mut self.broken_maps));
        done.maps.sort_unstable();
        done.maps.dedup();
        self.break_due3(&mut done);
        self.fade(seconds, &mut done);
        done
    }

    /// Fades the bits lying about, and gives those that are gone to `done`.
    fn fade(&mut self, seconds: f32, done: &mut Broke) {
        let mut lying = std::mem::take(&mut self.lying);
        lying.retain(|id, _| self.lives(*id));
        let over = lying.len().saturating_sub(MOST_LYING);
        if over > 0 {
            // The ones with the least left go first.
            let mut left: Vec<(f32, EntityId)> = lying.iter().map(|(id, l)| (*l, *id)).collect();
            left.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            // With twice as many as may lie about, the rest go at once.
            let at_once = lying.len().saturating_sub(2 * MOST_LYING);
            for (n, (_, id)) in left.into_iter().take(over).enumerate() {
                let least = lying.entry(id).or_default();
                *least = least.min(if n < at_once { 0.0 } else { FADES });
            }
        }
        for (id, left) in &mut lying {
            if !self.runs(*id) {
                continue;
            }
            *left -= seconds;
            if *left <= 0.0 {
                done.faded.push(*id);
            } else if *left < FADES {
                let solid = *left / FADES;
                if let Some(look) = self.get_mut(*id).and_then(|e| e.look.as_mut()) {
                    look.tint[3] = look.tint[3].min(solid);
                }
            }
        }
        for id in &done.faded {
            lying.remove(id);
        }
        self.lying = lying;
    }

    /// Breaks `id` into `bits` bits, more of them near `at` in the world if
    /// it's given: the bits. It's as if it were gone, to be taken away.
    pub fn shatter(
        &mut self,
        id: EntityId,
        bits: u32,
        at: Option<[f32; 2]>,
        per_unit: f32,
    ) -> Vec<EntityId> {
        let how = How::Bits(bits.clamp(2, MOST_BITS), at);
        self.break_up(id, &how, None, per_unit)
    }

    /// Slices `id` along the line through `at` in the world going `way`: its
    /// parts, or nothing if the line misses it.
    pub fn slice(
        &mut self,
        id: EntityId,
        at: [f32; 2],
        way: [f32; 2],
        per_unit: f32,
    ) -> Vec<EntityId> {
        if length(way) < 1.0e-6 {
            return Vec::new();
        }
        self.break_up(id, &How::Along(at, way), None, per_unit)
    }

    fn break_up(
        &mut self,
        id: EntityId,
        how: &How,
        hit: Option<([f32; 2], f32)>,
        per_unit: f32,
    ) -> Vec<EntityId> {
        let Some((entity, placed)) = self.get(id).cloned().zip(self.world_transform(id)) else {
            return Vec::new();
        };
        let Some(collider) = entity.collider.as_ref().filter(|c| c.on) else {
            return Vec::new();
        };
        let points = given(&points_of(collider));
        let holes = match &collider.shape {
            Shape::Outline { holes, .. } => holes.iter().map(|h| given(h)).collect(),
            Shape::Line { .. } | Shape::Tiles => return Vec::new(),
            _ => Vec::new(),
        };
        self.broken_so_far += 1;
        let mut random = Random::new(self.broken_so_far ^ (id.slot() as u64) << 32);
        // Upright boxes stand as they are however their entity's turned.
        let placed = Transform {
            rotation: if collider.turns
                || !matches!(collider.shape, Shape::Box { .. } | Shape::Pill { .. })
            {
                placed.rotation
            } else {
                0.0
            },
            ..placed
        };
        let own = |at: [f32; 2]| V2::from(placed.into_local(at));
        let made = match how {
            How::Bits(count, at) => {
                let round = places(&points, *count, at.map(own), &mut random);
                shattered(&points, &holes, &round)
            }
            How::Along(at, way) => {
                let to = [at[0] + way[0], at[1] + way[1]];
                sliced(&points, &holes, own(*at), own(to) - own(*at))
            }
        };
        let made = made.unwrap_or_default();
        if made.len() < 2 {
            return Vec::new();
        }
        let whole: f32 = made.iter().map(Broken::area).sum();
        let state = self.speed_of(id).unwrap_or_default();
        let middle = self
            .weight_of(id)
            .map_or_else(|| self.middle_of(id, per_unit), |(_, m)| Some(m))
            .unwrap_or(placed.position);
        let weight = entity.body.as_deref().and_then(|b| b.weight);
        let breaks = entity.breaks.as_deref().cloned();
        let mut bits = Vec::new();
        for (n, one) in made.iter().enumerate() {
            let share = one.area() / whole;
            let bit = self.spawn(&format!("{}Bit{}", entity.name, n + 1), placed);
            let place = placed.then(&Transform::at(one.middle().into())).position;
            let from = [place[0] - middle[0], place[1] - middle[1]];
            let (moving, spinning) = state;
            // As fast as that part of it went.
            let mut moving = [
                moving[0] - spinning * from[1],
                moving[1] + spinning * from[0],
            ];
            if let Some((at, knock)) = hit {
                let by = [place[0] - at[0], place[1] - at[1]];
                let far = length(by).max(0.05);
                let heavy = weight
                    .unwrap_or(whole * placed.scale * placed.scale)
                    .max(0.01);
                let flies = breaks.as_ref().map_or(1.0, |b| b.flies);
                let fast = (knock / heavy * 0.6).min(FLIES) * flies / (1.0 + far);
                moving = [0, 1].map(|x| moving[x] + by[x] / far * fast);
            }
            // Far off, sums run out of numbers.
            let fastest = crate::body::FASTEST;
            let moving = moving.map(|v| {
                if v.is_finite() {
                    v.clamp(-fastest, fastest)
                } else {
                    0.0
                }
            });
            let Some(kept) = self.get_mut(bit) else {
                continue;
            };
            kept.look = entity.look.clone().map(|look| Look {
                shard: Some(std::sync::Arc::new(
                    one.pieces.iter().map(|p| back(p)).collect(),
                )),
                ..look
            });
            kept.draw.clone_from(&entity.draw);
            kept.collider = Some(Collider {
                shape: Shape::Outline {
                    points: back(&one.points),
                    holes: one.holes.iter().map(|h| back(h)).collect(),
                },
                turns: true,
                rounded: 0.0,
                one_way: false,
                carries: false,
                ..collider.clone()
            });
            kept.body = Some(Box::new(Body {
                moves: Moves::Falls,
                on: true,
                weight: weight.map(|w| (w * share).max(0.001)),
                middle: None,
                turning: None,
                upright: false,
                lock: [false, false],
                moving,
                spinning,
                asleep: false,
                frozen: false,
                born: 0,
                ..entity.body.as_deref().cloned().unwrap_or_default()
            }));
            kept.breaks = breaks
                .as_ref()
                .filter(|b| b.again && b.bits > 3 && one.area() > 0.05)
                .map(|b| {
                    Box::new(Breaks {
                        bits: (b.bits / 2).max(2),
                        ..b.clone()
                    })
                });
            let lasts = breaks.as_ref().map_or(0.0, |b| b.lasts);
            if lasts > 0.0 {
                // Not all at once.
                let left = lasts * (0.8 + 0.4 * random.float() as f32) + FADES;
                self.lying.insert(bit, left);
            }
            bits.push(bit);
        }
        if let Some(moment) = breaks.map(|b| b.moment).filter(|m| !m.is_empty()) {
            let at = hit.map_or(middle, |(at, _)| at);
            self.play_felt(&moment, id, at, hit.map_or(1.0, |(_, knock)| knock));
        }
        if let Some(entity) = self.get_mut(id) {
            entity.hidden = true;
            entity.breaks = None;
            if let Some(collider) = entity.collider.as_mut() {
                collider.on = false;
            }
            if let Some(body) = entity.body.as_mut() {
                body.on = false;
            }
        }
        bits
    }

    /// Breaks every tile with strength up to `strength` no farther than
    /// `radius` from `at`: how many.
    pub fn break_tiles(&mut self, at: [f32; 2], radius: f32, hard: f32, per_unit: f32) -> usize {
        let maps: Vec<EntityId> = self
            .iter()
            .filter(|(_, e)| {
                e.tiles
                    .as_deref()
                    .is_some_and(|m| m.tiles.iter().any(|t| t.strength > 0.0))
            })
            .map(|(id, _)| id)
            .collect();
        let mut count = 0;
        for id in maps {
            let hits: CellHits = {
                let (Some(map), Some(placed)) = (
                    self.get(id).and_then(|e| e.tiles.as_deref()),
                    self.world_transform(id),
                ) else {
                    continue;
                };
                let size = cell_size(map, per_unit);
                let step = (size[0].min(size[1]) * placed.scale.abs()).max(1.0e-3);
                let cells = ((radius / step).ceil() as i32 + 1).min(256);
                let (x, y) = crate::tiles::cell_at(&placed, size, at);
                let near = (-cells..=cells).flat_map(|dx| (-cells..=cells).map(move |dy| (dx, dy)));
                near.map(|(dx, dy)| (x + dx, y + dy))
                    .filter_map(|cell| {
                        let middle = crate::tiles::cell_middle(&placed, size, cell);
                        let far = length([middle[0] - at[0], middle[1] - at[1]]);
                        let fades = 1.0 - far / (radius + step * 0.5).max(1.0e-3);
                        let felt = hard * fades;
                        let strong = strength(map, cell)?;
                        (fades > 0.0 && (felt >= strong || !hard.is_finite()))
                            .then_some((cell, (at, felt.min(HEAVIEST))))
                    })
                    .collect()
            };
            if !hits.is_empty() {
                count += hits.len();
                self.break_cells(id, &hits, per_unit);
                self.broken_maps.push(id);
            }
        }
        count
    }

    /// Breaks the cells `hits` out of the tile map `id`, and brings down what
    /// they held up.
    fn break_cells(&mut self, id: EntityId, hits: &CellHits, per_unit: f32) {
        let mut round: BTreeSet<(i32, i32)> = BTreeSet::new();
        // One bigger than a cell breaks once, by the hardest hit on it.
        let mut whole: BTreeMap<Vec<Cell>, ([f32; 2], f32)> = BTreeMap::new();
        if let Some(map) = self.get(id).and_then(|e| e.tiles.as_deref()) {
            for (cell, hit) in hits {
                let known = whole.entry(cells_of(map, *cell)).or_insert(*hit);
                if hit.1 > known.1 {
                    *known = *hit;
                }
            }
        }
        let hits = whole;
        // No more bits than may lie about: many tiles break into fewer each,
        // and the most of all leave none here and there.
        let bits = (MOST_LYING / hits.len().max(1)).clamp(2, 4);
        let leave = hits.len().min(MOST_LYING / bits);
        for (n, (cells, (at, knock))) in hits.iter().enumerate() {
            let leaves = n * leave / hits.len() != (n + 1) * leave / hits.len();
            let tile = if leaves {
                let Some(tile) = self.tile_thing(id, &cells[..1], per_unit) else {
                    continue;
                };
                Some(tile)
            } else {
                None
            };
            for cell in cells {
                self.empty_cell(id, *cell);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    round.insert((cell.0 + dx, cell.1 + dy));
                }
            }
            let Some(tile) = tile else {
                continue;
            };
            // A bigger one breaks into more, and one solid in several places
            // breaks in each.
            let bits = (bits * cells.len().min(4)) as u32;
            let how = How::Bits(bits, Some(*at));
            let breaks = Breaks {
                bits,
                lasts: 4.0,
                ..Breaks::default()
            };
            let look = self.get(tile).and_then(|e| e.look.clone());
            let more = self.get(tile).map(|e| e.children().to_vec());
            for one in std::iter::once(tile).chain(more.unwrap_or_default()) {
                if let Some(entity) = self.get_mut(one) {
                    entity.look.clone_from(&look);
                    entity.breaks = Some(Box::new(breaks.clone()));
                }
                self.break_up(one, &how, Some((*at, *knock)), per_unit);
            }
            self.despawn(tile);
        }
        let mut held = BTreeSet::new();
        for from in round {
            let hanging = self.get(id).and_then(|e| {
                let (map, collider) = (e.tiles.as_deref()?, e.collider.as_ref()?);
                hanging(map, collider, from, &mut held)
            });
            let Some(cells) = hanging else {
                continue;
            };
            if self.tile_thing(id, &cells, per_unit).is_some() {
                for cell in cells {
                    self.empty_cell(id, cell);
                }
            }
        }
    }

    fn empty_cell(&mut self, id: EntityId, cell: (i32, i32)) {
        if let Some(map) = self.get_mut(id).and_then(|e| e.tiles.as_deref_mut()) {
            map.paint(cell, None);
        }
    }

    /// A body made of the tiles in `cells` of the map `id`, where they are:
    /// one entity for one, and for more a body with a child for each.
    fn tile_thing(
        &mut self,
        id: EntityId,
        cells: &[(i32, i32)],
        per_unit: f32,
    ) -> Option<EntityId> {
        let placed = self.world_transform(id)?;
        let entity = self.get(id)?;
        let (map, collider) = (entity.tiles.as_deref()?, entity.collider.as_ref()?);
        let size = cell_size(map, per_unit);
        let (draw, chunk) = (entity.draw.clone(), format!("{}Chunk", entity.name));
        // Each as it'll be: its name, where it stands, its look and
        // what's solid of it.
        let mut each: Vec<(String, Transform, Option<Look>, Vec<Collider>)> = Vec::new();
        let mut done: BTreeSet<(i32, i32)> = BTreeSet::new();
        for cell in cells {
            let solid = crate::body_ground::Solid { map, collider };
            let asset = map.asset_at(*cell);
            // One bigger than a cell once, all its picture solid, from the
            // lower left of the cells it covers.
            let (cell, tile, span, corners) = match &asset {
                Some((first, _)) if !done.insert(*first) => continue,
                Some((first, _)) => {
                    let part = map.tile(map.get(*cell)?).and_then(|t| t.asset.as_ref())?;
                    let seen = map.turn(*cell).span(part.span).map(|v| v as f32);
                    let [w, h] = seen;
                    let ring = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
                    let ring = ring.map(|[x, y]| V2 { x, y }).to_vec();
                    (first, map.tile(&part.name), part.span, vec![ring])
                }
                None => {
                    let tile = map.tile(map.get(*cell)?);
                    (cell, tile, [1, 1], solid.corners(*cell))
                }
            };
            if corners.is_empty() {
                continue;
            }
            let turn = map.turn(cells_of(map, *cell).first().copied()?);
            let seen = turn.span(span).map(|v| v as f32);
            // Where its picture's feet go: turned round the cell's middle.
            let quarters = f32::from(turn.quarters()) * std::f32::consts::FRAC_PI_2;
            let turned = Transform {
                rotation: -quarters,
                flip_x: turn.mirrored(),
                ..Transform::default()
            };
            let [nx, ny] = tile.map_or([0.0, 0.0], |t| map.nudge(t));
            let tall = span[1] as f32 * size[1];
            let feet = [nx / per_unit, -tall / 2.0 - ny / per_unit];
            let feet = turned.then(&Transform::at(feet)).position;
            let middle = [
                (cell.0 as f32 + seen[0] / 2.0) * size[0],
                (cell.1 as f32 + seen[1] / 2.0) * size[1],
            ];
            let standing = placed.then(&Transform {
                position: [middle[0] + feet[0], middle[1] + feet[1]],
                ..turned
            });
            let place = |p: &V2| {
                let at = [
                    (cell.0 as f32 + p.x) * size[0],
                    (cell.1 as f32 + p.y) * size[1],
                ];
                standing.into_local(placed.then(&Transform::at(at)).position)
            };
            let look = tile.map(|tile| {
                let mut look = Look::new(&tile.picture);
                look.set_cut(Some(map.part_of(tile)));
                look
            });
            let name = tile.map_or("Tile", |t| t.name.as_str()).to_string();
            // Made of what it was in the map: its tile's material, or its map's.
            let made_of = tile.filter(|t| !t.material.is_empty()).map(|tile| {
                Box::new(crate::colliders::Surface {
                    material: tile.material.clone(),
                    ..Default::default()
                })
            });
            let surface = made_of.or_else(|| collider.surface.clone());
            // Solid in several places, it's one thing still.
            let solids = corners.iter().map(|ring| Collider {
                turns: true,
                layers: collider.layers,
                surface: surface.clone(),
                ..Collider::solid(Shape::Outline {
                    points: ring.iter().map(place).collect(),
                    holes: Vec::new(),
                })
            });
            let solids = solids.collect();
            each.push((name, standing, look, solids));
        }
        let body = || Some(Box::new(Body::default()));
        let whole = match cells {
            [_] => None,
            _ => {
                let first = crate::tiles::cell_middle(&placed, size, *cells.first()?);
                let whole = self.spawn(&chunk, Transform::at(first));
                self.get_mut(whole)?.body = body();
                Some(whole)
            }
        };
        let mut made = None;
        for (name, standing, look, solids) in each {
            let mut solids = solids.into_iter();
            let one = self.spawn(&name, standing);
            let kept = self.get_mut(one)?;
            kept.look = look;
            kept.draw.clone_from(&draw);
            kept.collider = solids.next();
            for more in solids {
                let child = self.spawn_child(one, &name, Transform::default());
                self.get_mut(child)?.collider = Some(more);
            }
            let kept = self.get_mut(one)?;
            match whole {
                Some(whole) => {
                    let above = self.world_transform(whole)?;
                    let _ = self.set_parent(one, Some(whole));
                    *self.place_mut(one)? = above.inside(&standing);
                }
                None => kept.body = body(),
            }
            made = Some(one);
        }
        whole.or(made)
    }

    /// Has a blast at `at` break what it reaches: tiles, and what breaks.
    pub(crate) fn blast_breaks(&mut self, at: [f32; 2], radius: f32, strength: f32, per_unit: f32) {
        self.break_tiles(at, radius, strength, per_unit);
        let looking = Looking {
            inside: true,
            ..Looking::default()
        };
        let asked = crate::asking::Asked::Circle(at, radius);
        for id in self.within_shape(&asked, &looking, per_unit) {
            if self.get(id).is_none_or(|e| e.breaks.is_none()) {
                continue;
            }
            let near = self.nearest_of(id, at, per_unit);
            let far = near.map_or(radius, |p| length([p[0] - at[0], p[1] - at[1]]));
            let felt = strength * (1.0 - far / radius.max(1.0e-3)).max(0.0);
            self.note_break(id, near.unwrap_or(at), felt);
        }
    }
}

/// How big a cell of `map` is, in units.
fn cell_size(map: &TileMap, per_unit: f32) -> [f32; 2] {
    map.cell.map(|v| v as f32 / per_unit.max(f32::EPSILON))
}

/// How strong the tile in `cell` is, if it breaks: any cell of one bigger than
/// a cell is as strong as the whole.
fn strength(map: &TileMap, cell: (i32, i32)) -> Option<f32> {
    let tile = map.tile(map.get(cell)?)?;
    let whole = match &tile.asset {
        Some(asset) => map.tile(&asset.name)?,
        None => tile,
    };
    (whole.strength > 0.0 && tile.solid).then_some(whole.strength)
}

/// The cells of the tile in `cell`: more than one for one bigger than a cell.
fn cells_of(map: &TileMap, cell: (i32, i32)) -> Vec<(i32, i32)> {
    let all = map.asset_at(cell).map(|(_, cells)| cells);
    all.filter(|cells| !cells.is_empty()).unwrap_or(vec![cell])
}

/// The tiles joined to the one in `from` that hold on to nothing: every one of
/// them breaks, so nothing holds them up. None when something does, or there
/// are too many. `held` are those known to be held up, joined to by none that
/// hangs: what's found held is added.
fn hanging(
    map: &TileMap,
    collider: &Collider,
    from: (i32, i32),
    held: &mut BTreeSet<(i32, i32)>,
) -> Option<Vec<(i32, i32)>> {
    if held.contains(&from) {
        return None;
    }
    strength(map, from)?;
    let solid = crate::body_ground::Solid { map, collider };
    let mut seen: BTreeSet<(i32, i32)> = BTreeSet::from([from]);
    let mut waiting = vec![from];
    while let Some(cell) = waiting.pop() {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let next = (cell.0 + dx, cell.1 + dy);
            if seen.contains(&next) || solid.corners(next).is_empty() {
                continue;
            }
            let breaks = strength(map, next).is_some() && !held.contains(&next);
            seen.insert(next);
            waiting.push(next);
            if !breaks || seen.len() > MOST_HANGING {
                held.append(&mut seen);
                return None;
            }
        }
    }
    Some(seen.into_iter().collect())
}

#[cfg(test)]
#[path = "breaking_tests.rs"]
mod tests;
