//! Bodies in the world: before each tick's step the physics is told what
//! was added, changed and moved, and after it the world is told where
//! everything went (`crates/physics` works it all out).
//!
//! Everything with a collider has a place in the physics once anything in
//! the world has a body. What has a Body part falls, or is moved or still
//! as it's set, shaped by its own collider and its children's. Anything
//! else stands still until something moves it, and pushes what's in its
//! way from then on; painted tiles are ground (`body_ground.rs`). What
//! walks (a character, someone sent somewhere) stands in for a tick at a
//! time: bodies stop at it and lean on it.

use crate::body::{Body, Moves};
use crate::body_ground::Solid;
use crate::colliders::{Collider, Shape, Surface, pill_ends};
use crate::kinds::Kind;
use crate::tiles::{CHUNK, Square, TileMap};
use crate::world::{Entity, EntityId, Transform, World};
use physics::body::{Key, Kind as Goes, Part};
use physics::maths::{Place, Turn, V2, v2};
use physics::shapes::GroundPiece;
use physics::space::{Hit, Settings, Space};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The first number of what has no Body part: those that have are numbered
/// from 1, so what falls goes before what it falls on.
const FIRM: Key = 1 << 48;

/// Going farther than this in a tick, in units, is a move to another place,
/// which pushes nothing.
pub(crate) const JUMP: f32 = 3.0;
/// The hardest gravity pulls, across or up.
pub const MOST_PULL: f32 = 1_000.0;

/// The physics of a world, if it's needed: never copied with the world, but
/// made anew.
#[derive(Debug, Default)]
pub(crate) struct Lent(Option<Box<Bodies>>);

impl Clone for Lent {
    fn clone(&self) -> Self {
        Self(None)
    }
}

impl Lent {
    /// The physics, given back.
    pub(crate) fn back(bodies: Box<Bodies>) -> Self {
        Self(Some(bodies))
    }

    /// The physics, if it's there.
    pub(crate) fn get(&self) -> Option<&Bodies> {
        self.0.as_deref()
    }

    /// `id` moved itself: it's something that walks, for a while.
    pub(crate) fn walked(&mut self, id: EntityId) {
        if let Some(bodies) = &mut self.0
            && bodies.walked.insert(id, bodies.tick).is_none()
        {
            bodies.changed.insert(id.slot() as u32);
        }
    }

    /// The physics as it is, to go on by itself.
    pub(crate) fn copy(&self) -> Self {
        Self(self.0.clone())
    }

    /// What's walked, and when: for the recorder.
    pub(crate) fn walked_map(&self) -> BTreeMap<EntityId, u64> {
        self.0
            .as_ref()
            .map_or_else(BTreeMap::new, |b| b.walked.clone())
    }

    /// Has what's walked be `walked`, as it was then.
    pub(crate) fn set_walked(&mut self, walked: &BTreeMap<EntityId, u64>) {
        if let Some(bodies) = &mut self.0 {
            for id in walked.keys().filter(|id| !bodies.walked.contains_key(id)) {
                bodies.changed.insert(id.slot() as u32);
            }
            bodies.walked.clone_from(walked);
        }
    }

    /// What was on the move in the last step: bodies awake, what walks, and
    /// what's moved by code.
    pub(crate) fn on_the_move(&self) -> Vec<EntityId> {
        self.0.as_ref().map_or_else(Vec::new, |b| {
            let named = |key| b.names.get(&key).copied();
            b.space.on_the_move().filter_map(named).collect()
        })
    }

    /// How many pixels a unit it goes by.
    pub(crate) fn per_unit(&self) -> f32 {
        self.0.as_ref().map_or(16.0, |b| b.per_unit)
    }

    /// Whether `id` is moved by code or a path, pushing what's in its way.
    pub(crate) fn is_moved(&self, id: EntityId) -> bool {
        self.0.as_ref().is_some_and(|b| {
            b.known
                .get(&id)
                .is_some_and(|k| k.what == What::Moved || k.made.body.kind == Goes::Moved)
                || b.maps.get(&id).is_some_and(|g| g.moves)
        })
    }

    /// How fast the place `at` of `id` went in the last step, as a part of its
    /// body or its ground.
    pub(crate) fn speed_there(&self, id: EntityId, at: [f32; 2]) -> Option<[f32; 2]> {
        let bodies = self.0.as_ref()?;
        let squares = |id| {
            let ground = bodies.maps.get(id)?;
            ground.squares.values().find_map(|t| t.key)
        };
        let key = match bodies.known.get(&id) {
            Some(known) => known.key,
            None => squares(&id)?,
        };
        Some(bodies.space.speed_at(key, Place::from(at))?.into())
    }

    /// The entity in `slot` changed in some way.
    pub(crate) fn mark(&mut self, slot: u32) {
        if let Some(bodies) = &mut self.0 {
            bodies.changed.insert(slot);
        }
    }

    /// The entity in `slot` moved.
    pub(crate) fn mark_moved(&mut self, slot: u32) {
        if let Some(bodies) = &mut self.0 {
            bodies.moved.insert(slot);
        }
    }
}

/// What a tick's step did to a body, for game code and the editor.
#[derive(Debug, Clone, PartialEq)]
pub enum Happened {
    /// Two bodies began to touch.
    Touched(EntityId, EntityId),
    /// Two that touched no longer do.
    Parted(EntityId, EntityId),
    /// Two came together hard enough to bounce.
    Bumped {
        /// The one.
        a: EntityId,
        /// The other.
        b: EntityId,
        /// Where.
        at: [f32; 2],
        /// The way from the one to the other.
        way: [f32; 2],
        /// How fast they came together, in units a second.
        speed: f32,
        /// The weight it stopped times how fast.
        knock: f32,
        /// What each is made of there, by name: empty for no material.
        made_of: [String; 2],
    },
    /// The same in a 3D level.
    Bumped3 {
        /// The one.
        a: EntityId,
        /// The other.
        b: EntityId,
        /// Where.
        at: crate::in3d::V3,
        /// The way from the one to the other.
        way: crate::in3d::V3,
        /// How fast they came together, in metres a second.
        speed: f32,
        /// The weight it stopped times how fast.
        knock: f32,
        /// The material of each, the first's first: empty for none.
        made_of: [String; 2],
    },
    /// Its joint broke.
    Broke(EntityId),
    /// What code moves is held up by what's in its way.
    HeldUp(EntityId),
    /// Something carried was left too far behind, and let go of.
    Dropped {
        /// Who carried it.
        by: EntityId,
        /// What it was.
        what: EntityId,
    },
    /// It came to rest.
    Rested(EntityId),
    /// Something woke it.
    Woke(EntityId),
    /// Something went wrong with it: it was put back and stopped.
    Lost(EntityId),
    /// Something that walks was pressed between things with nowhere to go.
    Crushed {
        /// Who.
        who: EntityId,
        /// What pressed it.
        by: EntityId,
    },
}

/// What a body in the physics stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum What {
    /// An entity's Body part.
    Body,
    /// A collider with no body, standing still.
    Firm,
    /// The same, once something's moved it.
    Moved,
    /// Something that walks.
    Walks,
}

/// An entity as the physics knows it.
#[derive(Debug, Clone)]
pub(crate) struct Known {
    pub(crate) key: Key,
    pub(crate) what: What,
    pub(crate) made: Made,
    /// Where it was in the world as last told or written.
    pub(crate) placed: Transform,
    /// Its speed and spin as last written.
    pub(crate) moving: ([f32; 2], f32),
    /// The tick it was last placed by hand.
    by_hand: u64,
    /// For something that walks: the body it stood on last.
    pub(crate) stood_on: Option<EntityId>,
    /// Game code holds it still by itself.
    frozen: bool,
}

/// What an entity's body is made as.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Made {
    pub(crate) body: physics::body::Body,
    pub(crate) parts: Vec<Part>,
    /// Whose collider each of its parts is.
    pub(crate) owners: Vec<EntityId>,
    /// It turns with its entity.
    turns: bool,
}

/// A tile map's ground, as far as it's traced.
#[derive(Debug, Clone)]
struct Ground {
    squares: BTreeMap<(i32, i32), Traced>,
    tiles: Arc<Vec<crate::tiles::Tile>>,
    /// The map's palette, which its cells' numbers are of.
    palette: Vec<crate::tiles::Painted>,
    collider: Collider,
    cell: [f32; 2],
    placed: Transform,
    /// Something's moved it, so it pushes.
    moves: bool,
}

/// A traced square of cells: its body, if it has any ground, and it and
/// those round it as they were.
#[derive(Debug, Clone)]
struct Traced {
    key: Option<Key>,
    /// To be traced again, whatever its cells are.
    stale: bool,
    /// What each of its parts is made of: empty for its map's own.
    made_of: Vec<String>,
    was: [Square; 9],
}

/// The physics of a world, and which entity is which body.
#[derive(Debug, Clone)]
pub(crate) struct Bodies {
    pub(crate) space: Space,
    pub(crate) known: BTreeMap<EntityId, Known>,
    pub(crate) names: BTreeMap<Key, EntityId>,
    /// What was taken out since the last step.
    gone: BTreeMap<Key, EntityId>,
    /// By how many of their bodies each two touch, as last told.
    touches: BTreeMap<(EntityId, EntityId), u32>,
    /// A bit for each tag a collider never meets.
    tags: BTreeMap<String, u32>,
    /// Whose body each entity's collider is part of.
    part_of: BTreeMap<EntityId, EntityId>,
    maps: BTreeMap<EntityId, Ground>,
    /// What moved itself lately, and the tick it did.
    pub(crate) walked: BTreeMap<EntityId, u64>,
    /// The entities changed, and moved, since the last step, by slot.
    pub(crate) changed: BTreeSet<u32>,
    moved: BTreeSet<u32>,
    next_firm: Key,
    next_born: Key,
    per_unit: f32,
    held: bool,
    /// Something changed since what's to be held still was last looked at.
    unsure: bool,
    pub(crate) tick: u64,
    /// How long a tick is.
    seconds: f32,
    /// Everything is to be looked at: it's new.
    fresh: bool,
    /// Bodies moved by hand that go on by themselves, at a speed set.
    driven: BTreeSet<EntityId>,
    /// The joints the physics has, by their entities (`joints.rs`).
    pub(crate) joints: BTreeMap<EntityId, crate::joints::KnownJoint>,
    /// The joints each slot has to do with.
    pub(crate) watching: BTreeMap<u32, BTreeSet<EntityId>>,
    /// Those known that walk, and those game code holds still.
    pub(crate) walkers: BTreeSet<EntityId>,
    frozen: BTreeSet<EntityId>,
    /// Those just put in that are to sleep, once all are there.
    sleepers: Vec<Key>,
    /// What's carried or pulled, as the physics holds it (`carrying.rs`).
    pub(crate) pulled: BTreeSet<EntityId>,
    /// The project's materials, as the world had them when last followed.
    materials: crate::materials::Materials,
}

/// `size` a box may be, each way, so it's never nothing.
fn thick(size: [f32; 2], scale: f32) -> V2 {
    let side = |v: f32| (v.clamp(0.0, crate::colliders::BIGGEST) * scale).max(0.02);
    v2(side(size[0]), side(size[1]))
}

/// `felt` as the physics has it, and what a square unit of it weighs.
fn surface_of(felt: &Surface) -> (physics::body::Surface, f32) {
    let s = felt;
    let surface = physics::body::Surface {
        grip: s.grip,
        bounce: s.bounce,
        rolls: s.rolls,
        along: s.along,
        wins: s.wins,
    };
    (surface, s.heavy)
}

/// The shape of `collider`, standing at `seen` in its body's own frame, a
/// box turned with it if `turns`; none for tiles, or too few points.
fn shape_of(collider: &Collider, seen: &Transform, turns: bool) -> Option<physics::shapes::Shape> {
    use physics::shapes::Shape as Is;
    let place = |p: [f32; 2]| V2::from(seen.then(&Transform::at(p)).position);
    let scale = seen.scale.abs();
    match &collider.shape {
        Shape::Box { size, offset } => Some(Is::Box {
            at: place(*offset),
            size: thick(*size, scale),
            angle: if turns { seen.rotation } else { 0.0 },
            rounded: collider.rounded.max(0.0) * scale,
        }),
        Shape::Circle { radius, offset } => Some(Is::Round {
            at: place(*offset),
            radius: (radius.clamp(0.0, crate::colliders::BIGGEST) * scale).max(0.01),
        }),
        Shape::Pill { size, offset } => {
            let ([from, to], radius) = pill_ends(*size, *offset);
            Some(Is::Pill {
                from: place(from),
                to: place(to),
                radius: (radius * scale).max(0.01),
            })
        }
        Shape::Outline { points, holes } => {
            let placed = |ring: &Vec<[f32; 2]>| ring.iter().map(|p| place(*p)).collect();
            Some(Is::Outline {
                points: placed(points),
                holes: holes.iter().map(placed).collect(),
            })
        }
        Shape::Line { points } => Some(Is::Line {
            points: points.iter().map(|p| place(*p)).collect(),
            closed: false,
            both_sides: false,
        }),
        Shape::Tiles => None,
    }
}

/// Whether the entity `id`, or one in it without a body of its own, has a
/// collider to give a body its shape.
pub fn has_shape(world: &World, id: EntityId) -> bool {
    let Some(entity) = world.get(id) else {
        return false;
    };
    entity.collider.is_some()
        || entity.children().iter().any(|child| {
            world.get(*child).is_some_and(|e| e.body.is_none()) && has_shape(world, *child)
        })
}

/// What's wrong with `collider`'s shape, in words that say how to mend it.
pub fn shape_problem(collider: &Collider) -> Option<String> {
    let shape = shape_of(collider, &Transform::at([0.0, 0.0]), true)?;
    shape.bits().err().map(|unfit| unfit.0)
}

/// The way one-way things are solid from, for something turned by `turn`.
fn up_of(turn: f32) -> V2 {
    Turn::by(turn).back(v2(0.0, 1.0))
}

/// The parts of the entity `id`'s own collider, standing at `seen` in its
/// body's frame.
fn parts_of(
    entity: &Entity,
    seen: &Transform,
    turns: bool,
    frame: f32,
    per_unit: f32,
    materials: &crate::materials::Materials,
) -> Vec<Part> {
    let Some(collider) = entity.blocking() else {
        return Vec::new();
    };
    let (surface, weight) = surface_of(&materials.felt(collider.surface.as_deref()));
    let is_line = matches!(collider.shape, Shape::Line { .. });
    let one_way = (collider.one_way || is_line).then(|| up_of(frame));
    let part = |shape| Part {
        shape,
        surface,
        weight,
        layers: u32::from(collider.layers),
        one_way,
    };
    if let (Shape::Tiles, Some(map)) = (&collider.shape, entity.tiles.as_deref()) {
        return tile_shapes(map, collider, seen, per_unit)
            .into_iter()
            .map(part)
            .collect();
    }
    shape_of(collider, seen, turns)
        .map(part)
        .into_iter()
        .collect()
}

/// A tile map's solid cells as shapes with an inside, for one that falls:
/// a box for each run of whole cells, and the outlines of the rest.
fn tile_shapes(
    map: &TileMap,
    collider: &Collider,
    seen: &Transform,
    per_unit: f32,
) -> Vec<physics::shapes::Shape> {
    use physics::shapes::Shape as Is;
    let solid = Solid { map, collider };
    let [w, h] = map.cell.map(|v| v as f32 / per_unit.max(f32::EPSILON));
    let place = |p: V2| V2::from(seen.then(&Transform::at([p.x * w, p.y * h])).position);
    let mut cells: Vec<(i32, i32)> = map.cells().map(|(at, _)| at).collect();
    cells.sort_unstable_by_key(|(x, y)| (*y, *x));
    let mut shapes = Vec::new();
    let mut run: Option<((i32, i32), i32)> = None;
    let made = |((x, y), last): ((i32, i32), i32)| {
        let (low, high) = (
            v2(x as f32, y as f32),
            v2(last as f32 + 1.0, y as f32 + 1.0),
        );
        Is::Box {
            at: place((low + high) * 0.5),
            size: thick([(high.x - low.x) * w, h], seen.scale.abs()),
            angle: seen.rotation,
            rounded: 0.0,
        }
    };
    let all = cells.into_iter().flat_map(|at| {
        let corners = solid.corners(at).into_iter();
        corners.map(move |corners| (at, corners))
    });
    for (at, corners) in all {
        let is_whole = corners.len() == 4
            && corners
                .iter()
                .all(|c| (c.x == 0.0 || c.x == 1.0) && (c.y == 0.0 || c.y == 1.0));
        if !is_whole {
            let base = v2(at.0 as f32, at.1 as f32);
            let points = corners.iter().map(|c| place(base + *c)).collect();
            shapes.push(Is::Outline {
                points,
                holes: Vec::new(),
            });
            continue;
        }
        match &mut run {
            Some((from, last)) if from.1 == at.1 && *last + 1 == at.0 => *last = at.0,
            _ => shapes.extend(run.replace((at, at.0)).map(made)),
        }
    }
    shapes.extend(run.map(made));
    shapes
}

impl Bodies {
    /// Every pair that was told to touch, parting.
    fn all_part(&self) -> Vec<Happened> {
        let told = self.touches.keys();
        told.map(|(a, b)| Happened::Parted(*a, *b)).collect()
    }

    /// `hits` as one for each two entities, the hardest, as strong as all of
    /// them: something landing on two squares of a tile map hits it once.
    fn one_each(&self, hits: &[Hit]) -> Vec<Hit> {
        let mut found: Vec<Hit> = Vec::with_capacity(hits.len());
        let mut at: BTreeMap<(Option<EntityId>, Option<EntityId>), usize> = BTreeMap::new();
        for hit in hits {
            let two = (self.name(hit.a), self.name(hit.b));
            let Some(kept) = at.get(&two).and_then(|n| found.get_mut(*n)) else {
                at.insert(two, found.len());
                found.push(*hit);
                continue;
            };
            let knock = kept.knock + hit.knock;
            if hit.speed > kept.speed {
                *kept = *hit;
            }
            kept.knock = knock;
        }
        found
    }

    /// Which entity's body `key` is, or was until this tick.
    fn name(&self, key: Key) -> Option<EntityId> {
        self.names.get(&key).or(self.gone.get(&key)).copied()
    }

    /// Counts the bodies of two that `ended` and `began` to touch: a tile map
    /// is several, and what goes from one onto the next touches it still.
    /// What's to be told of it.
    fn count_touches(&mut self, ended: &[(Key, Key)], began: &[(Key, Key)]) -> Vec<Happened> {
        type Two = (EntityId, EntityId);
        let mut before: BTreeMap<Two, u32> = BTreeMap::new();
        let mut told: Vec<(Two, Two)> = Vec::new();
        let ended = ended.iter().map(|pair| (pair, false));
        for ((a, b), more) in ended.chain(began.iter().map(|pair| (pair, true))) {
            let (Some(a), Some(b)) = (self.name(*a), self.name(*b)) else {
                continue;
            };
            let two = (a.min(b), a.max(b));
            let count = self.touches.entry(two).or_default();
            if let std::collections::btree_map::Entry::Vacant(new) = before.entry(two) {
                new.insert(*count);
                told.push((two, (a, b)));
            }
            *count = if more {
                *count + 1
            } else {
                count.saturating_sub(1)
            };
        }
        let (mut parted, mut touched) = (Vec::new(), Vec::new());
        for (two, (a, b)) in told {
            let was = before.get(&two).is_some_and(|n| *n > 0);
            let is = self.touches.get(&two).is_some_and(|n| *n > 0);
            if !is {
                self.touches.remove(&two);
            }
            match (was, is) {
                (true, false) => parted.push(Happened::Parted(a, b)),
                (false, true) => touched.push(Happened::Touched(a, b)),
                _ => {}
            }
        }
        parted.append(&mut touched);
        parted
    }

    /// The tags `tags`, a bit each: only those some collider never meets.
    fn tag_bits(&self, tags: &[String]) -> u32 {
        let bit = |tag: &String| self.tags.get(tag).copied();
        tags.iter().filter_map(bit).fold(0, |all, bit| all | bit)
    }

    /// Gives every tag a collider never meets a bit, up to 32 of them: whether
    /// there's a new one, so everything's to be told again.
    fn learn_tags(&mut self, world: &World, id: EntityId) -> bool {
        let Some(collider) = world.get(id).and_then(|e| e.collider.as_ref()) else {
            return false;
        };
        let mut learnt = false;
        for tag in &collider.never {
            let next = self.tags.len();
            if next < 32 && !self.tags.contains_key(tag) {
                self.tags.insert(tag.clone(), 1 << next);
                learnt = true;
            }
        }
        learnt
    }

    fn new(gravity: [f32; 2], per_unit: f32) -> Self {
        Self {
            space: Space::new(Settings {
                gravity: V2::from(gravity),
                jump: JUMP,
                ..Settings::default()
            }),
            known: BTreeMap::new(),
            names: BTreeMap::new(),
            gone: BTreeMap::new(),
            touches: BTreeMap::new(),
            tags: BTreeMap::new(),
            part_of: BTreeMap::new(),
            maps: BTreeMap::new(),
            walked: BTreeMap::new(),
            changed: BTreeSet::new(),
            moved: BTreeSet::new(),
            next_firm: FIRM,
            next_born: 1,
            per_unit,
            held: false,
            unsure: false,
            tick: 0,
            seconds: 1.0 / 60.0,
            fresh: true,
            driven: BTreeSet::new(),
            joints: BTreeMap::new(),
            watching: BTreeMap::new(),
            pulled: BTreeSet::new(),
            walkers: BTreeSet::new(),
            frozen: BTreeSet::new(),
            sleepers: Vec::new(),
            materials: crate::materials::Materials::default(),
        }
    }

    /// Whose body the collider of `id` is part of: the nearest of it and its
    /// parents with a body that's on, or its own.
    pub(crate) fn owner(world: &World, id: EntityId) -> EntityId {
        let mut at = Some(id);
        while let Some(here) = at {
            let Some(entity) = world.get(here) else {
                break;
            };
            if entity.body.as_ref().is_some_and(|b| b.on) {
                return here;
            }
            // Something that walks is never part of what it's on.
            if entity.character.is_some() || entity.walk.is_some() {
                break;
            }
            at = entity.parent();
        }
        id
    }

    /// The entities below `id`, it first.
    fn branch(world: &World, id: EntityId) -> Vec<EntityId> {
        let mut all = vec![id];
        let mut at = 0;
        while let Some(here) = all.get(at).copied() {
            if let Some(entity) = world.get(here) {
                all.extend_from_slice(entity.children());
            }
            at += 1;
        }
        all
    }

    /// What `id` is to be in the physics, if anything.
    fn describe(&self, world: &World, id: EntityId) -> Option<(What, Made)> {
        let entity = world.get(id)?;
        let placed = world.world_transform(id)?;
        // It as if it stood unturned at the middle of the world.
        let frame = Transform {
            position: [0.0, 0.0],
            rotation: 0.0,
            ..placed
        };
        let place = Place::from(placed.position);
        if let Some(body) = entity.body.as_deref().filter(|b| b.on) {
            let turn = placed.rotation;
            let mut parts = parts_of(entity, &frame, true, turn, self.per_unit, &world.materials);
            let mut owners = vec![id; parts.len()];
            let mut waiting: Vec<(EntityId, Transform)> = entity
                .children()
                .iter()
                .rev()
                .map(|c| (*c, frame))
                .collect();
            while let Some((child, above)) = waiting.pop() {
                let (Some(entity), Some(local)) = (world.get(child), world.local(child)) else {
                    continue;
                };
                if Self::owner(world, child) != id {
                    continue;
                }
                let seen = above.then(&local);
                parts.extend(parts_of(
                    entity,
                    &seen,
                    true,
                    turn,
                    self.per_unit,
                    &world.materials,
                ));
                owners.resize(parts.len(), child);
                waiting.extend(entity.children().iter().rev().map(|c| (*c, seen)));
            }
            if parts.is_empty() {
                return None;
            }
            // Full movement has room for a character that's a body all through.
            let walks =
                self.is_walker(entity, id) && !(world.full_movement && body.moves == Moves::Falls);
            let what = if walks { What::Walks } else { What::Body };
            let mut made = made_body(body, &frame);
            if walks {
                made.kind = Goes::Walks;
            }
            (made.place, made.turn) = (place, Turn::by(turn));
            let turns = true;
            return Some((
                what,
                Made {
                    body: made,
                    parts,
                    owners,
                    turns,
                },
            ));
        }
        let collider = entity.blocking()?;
        if collider.shape == Shape::Tiles || Self::owner(world, id) != id {
            return None;
        }
        let turns = collider.turns || !matches!(collider.shape, Shape::Box { .. });
        let seen = if turns {
            frame
        } else {
            Transform {
                rotation: placed.rotation,
                ..frame
            }
        };
        let turn = if turns { placed.rotation } else { 0.0 };
        let parts = parts_of(entity, &seen, turns, turn, self.per_unit, &world.materials);
        if parts.is_empty() {
            return None;
        }
        let walks = self.is_walker(entity, id);
        let (what, kind) = if walks {
            (What::Walks, Goes::Walks)
        } else if self.known.get(&id).is_some_and(|k| k.what == What::Moved) {
            (What::Moved, Goes::Moved)
        } else {
            (What::Firm, Goes::Still)
        };
        let mut parts = parts;
        let mut body = physics::body::Body {
            kind,
            place,
            turn: Turn::by(turn),
            gravity: 0.0,
            ..physics::body::Body::default()
        };
        if walks {
            crate::walkers::made_walker(world, id, &mut body, &mut parts);
        }
        let made = Made {
            owners: vec![id; parts.len()],
            body,
            parts,
            turns,
        };
        Some((what, made))
    }

    /// Tells the physics about `id` as it is now.
    fn tell(&mut self, world: &mut World, id: EntityId) {
        if self.learn_tags(world, id) {
            // Everything known so far is told what it's tagged.
            let all: Vec<EntityId> = self.known.keys().copied().collect();
            for other in all {
                self.changed.insert(other.slot() as u32);
            }
        }
        let described = self.describe(world, id).map(|(what, mut made)| {
            let entity = world.get(id);
            let never = entity.and_then(|e| e.collider.as_ref()).map(|c| &c.never);
            made.body.never_tags = never.map_or(0, |n| self.tag_bits(n));
            made.body.tags = entity.map_or(0, |e| self.tag_bits(&e.tags));
            let kin = world.kin.get(&id).copied().unwrap_or(id);
            if !world.kin.is_empty() && (kin != id || world.kin.values().any(|k| *k == id)) {
                made.body.family = kin.to_bits() | 1 << 63;
            }
            let others = world.never.iter().filter_map(|(a, b)| match () {
                () if *a == id => Some(b),
                () if *b == id => Some(a),
                () => None,
            });
            made.body.never = others
                .copied()
                .chain(world.holds.passing(id))
                .filter_map(|o| Some(self.known.get(&o)?.key))
                .collect();
            (what, made)
        });
        let Some((what, mut made)) = described else {
            self.forget(id);
            return;
        };
        let Some(placed) = world.world_transform(id) else {
            return;
        };
        let running = world.get(id).and_then(|e| e.body.as_deref()).cloned();
        let by_hand = made.body.kind == Goes::Moved;
        if by_hand
            && running
                .as_ref()
                .is_some_and(|b| b.moving != [0.0; 2] || b.spinning != 0.0)
        {
            self.driven.insert(id);
        }
        let moving = running
            .as_ref()
            .filter(|_| !by_hand)
            .map_or(([0.0; 2], 0.0), |b| (b.moving, b.spinning));
        let frozen = running.as_ref().is_some_and(|b| b.frozen);
        let keep = |set: &mut BTreeSet<EntityId>, is: bool| match is {
            true => set.insert(id),
            false => set.remove(&id),
        };
        keep(&mut self.walkers, what == What::Walks);
        keep(&mut self.frozen, frozen);
        if let Some(known) = self.known.get_mut(&id) {
            if std::mem::replace(&mut known.frozen, frozen) != frozen {
                self.space.hold(known.key, frozen || !world.runs(id));
            }
            let same_parts = known.made.parts == made.parts;
            let mut was = known.made.body.clone();
            (was.place, was.turn) = (made.body.place, made.body.turn);
            (was.moving, was.spinning) = (made.body.moving, made.body.spinning);
            let same_kind = was.kind == made.body.kind && known.what == what;
            if same_parts && same_kind {
                if was != made.body {
                    let to = made.body.clone();
                    self.space.remake(known.key, |b| {
                        let now = (b.place, b.turn, b.moving, b.spinning, b.held);
                        *b = to;
                        (b.place, b.turn, b.moving, b.spinning, b.held) = now;
                    });
                }
                known.made = made;
                if known.moving != moving {
                    self.space
                        .set_moving(known.key, V2::from(moving.0), moving.1);
                    known.moving = moving;
                }
                return;
            }
            // Made anew where it is, going as it was.
            if let Some(state) = self.space.state(known.key) {
                if known.moving == moving {
                    (made.body.moving, made.body.spinning) = (state.moving, state.spinning);
                } else {
                    (made.body.moving, made.body.spinning) = (V2::from(moving.0), moving.1);
                }
            }
            if self
                .space
                .put(known.key, made.body.clone(), made.parts.clone())
                .is_err()
            {
                self.forget(id);
                return;
            }
            known.what = what;
            known.made = made;
            known.moving = moving;
            known.placed = placed;
            return;
        }
        (made.body.moving, made.body.spinning) = (V2::from(moving.0), moving.1);
        let key = if what == What::Body {
            self.born(world, id)
        } else {
            self.next_firm += 1;
            self.next_firm - 1
        };
        if self
            .space
            .put(key, made.body.clone(), made.parts.clone())
            .is_err()
        {
            return;
        }
        if running.as_ref().is_some_and(|b| b.asleep) {
            self.sleepers.push(key);
        }
        self.names.insert(key, id);
        let known = Known {
            key,
            what,
            made,
            placed,
            moving,
            by_hand: 0,
            stood_on: None,
            frozen: running.is_some_and(|b| b.frozen),
        };
        self.known.insert(id, known);
    }

    /// Whether `id` walks: a character, someone sent somewhere, or what has
    /// moved itself lately.
    fn is_walker(&self, entity: &Entity, id: EntityId) -> bool {
        entity.character.is_some() || entity.walk.is_some() || self.walked.contains_key(&id)
    }

    /// The number the body of `id` was born with, given now if it hasn't
    /// one, or another has it (a copy made of it).
    fn born(&mut self, world: &mut World, id: EntityId) -> Key {
        let body = world.state_mut(id).and_then(|e| e.body.as_mut());
        let Some(body) = body else {
            self.next_born += 1;
            return self.next_born - 1;
        };
        let taken = self.names.contains_key(&body.born) || body.born >= FIRM;
        if body.born == 0 || taken {
            body.born = self.next_born;
        }
        self.next_born = self.next_born.max(body.born + 1);
        body.born
    }

    fn forget(&mut self, id: EntityId) {
        self.walkers.remove(&id);
        self.frozen.remove(&id);
        if let Some(known) = self.known.remove(&id) {
            self.space.remove(known.key);
            self.names.remove(&known.key);
            // What it touched is still told it no longer does.
            self.gone.insert(known.key, id);
        }
    }

    /// Takes in everything changed and moved since the last step.
    pub(crate) fn follow(&mut self, world: &mut World) {
        let goes_on = std::mem::take(&mut world.goes_on);
        let fresh = self.fresh;
        self.take_in(world);
        if fresh && (goes_on || !self.sleepers.is_empty()) {
            // What sleeps isn't woken by the ground and the areas it's in
            // coming after it.
            self.trace_near(world, 0.0);
            world.know_areas();
            world.areas.stirred.clear();
        }
        if fresh && goes_on {
            let touching = self.space.recall_touching();
            self.count_touches(&[], &touching);
        }
        for key in std::mem::take(&mut self.sleepers) {
            self.space.sleep(key);
        }
    }

    fn take_in(&mut self, world: &mut World) {
        if self.materials != world.materials {
            self.materials = world.materials.clone();
        }
        if std::mem::take(&mut self.fresh) {
            // The numbers saved bodies were born with are theirs.
            for id in world.having(Kind::Body) {
                let born = world
                    .get(id)
                    .and_then(|e| e.body.as_ref())
                    .map_or(0, |b| b.born);
                if born < FIRM {
                    self.next_born = self.next_born.max(born + 1);
                }
            }
            let all: Vec<EntityId> = world
                .iter()
                .filter(|(_, e)| e.collider.is_some() || e.body.is_some())
                .map(|(id, _)| id)
                .collect();
            self.changed.clear();
            self.moved.clear();
            let mut owners = BTreeSet::new();
            for id in all {
                self.note(world, id, &mut owners);
            }
            for id in owners {
                self.tell(world, id);
            }
            self.follow_joints(world, None);
            return;
        }
        let changed = std::mem::take(&mut self.changed);
        let moved = std::mem::take(&mut self.moved);
        if changed.is_empty() && moved.is_empty() {
            return;
        }
        self.unsure = true;
        // What's gone.
        let mut gone: Vec<EntityId> = Vec::new();
        for slot in &changed {
            let known = self.known.range(EntityId::in_slot(*slot));
            let maps = self.maps.range(EntityId::in_slot(*slot));
            let ids = known.map(|(id, _)| *id).chain(maps.map(|(id, _)| *id));
            gone.extend(ids.filter(|id| !world.lives(*id)));
        }
        for id in gone {
            self.forget(id);
            self.forget_ground(id);
        }
        let mut owners = BTreeSet::new();
        let mut lost: Vec<(EntityId, EntityId)> = Vec::new();
        for slot in &changed {
            let parts = self.part_of.range(EntityId::in_slot(*slot));
            lost.extend(parts.map(|(id, owner)| (*id, *owner)));
        }
        for (id, owner) in lost {
            self.part_of.remove(&id);
            if world.lives(owner) {
                owners.insert(owner);
            }
        }
        for slot in &changed {
            let Some(id) = world.at_slot(*slot as usize) else {
                continue;
            };
            for one in Self::branch(world, id) {
                self.note(world, one, &mut owners);
            }
        }
        for id in &owners {
            self.tell(world, *id);
        }
        let mut seen = BTreeSet::new();
        let mut reshaped = BTreeSet::new();
        for slot in changed.iter().chain(&moved) {
            let Some(id) = world.at_slot(*slot as usize) else {
                continue;
            };
            for one in Self::branch(world, id) {
                if seen.insert(one) {
                    self.go_after(world, one, &mut reshaped);
                }
            }
        }
        let slots: Vec<u32> = changed.union(&moved).copied().collect();
        self.follow_joints(world, Some(&slots));
    }

    /// Notes whose body `id`'s collider is part of, and that it's to be told.
    fn note(&mut self, world: &World, id: EntityId, owners: &mut BTreeSet<EntityId>) {
        let Some(entity) = world.get(id) else {
            return;
        };
        let is_tiles = entity
            .collider
            .as_ref()
            .is_some_and(|c| c.shape == Shape::Tiles);
        let owner = Self::owner(world, id);
        let has_body = world
            .get(owner)
            .is_some_and(|e| e.body.as_ref().is_some_and(|b| b.on));
        if is_tiles && !has_body {
            self.forget(id);
            self.note_ground(world, id);
            return;
        }
        self.forget_ground(id);
        if entity.collider.is_some() {
            if owner != id {
                self.forget(id);
            }
            self.part_of.insert(id, owner);
            owners.insert(owner);
        } else if entity.body.is_some() || self.known.contains_key(&id) {
            owners.insert(id);
        }
    }

    /// Has the body of `id` go where the entity went; one whose collider is
    /// part of another's body has that told, unless it's `reshaped` already.
    fn go_after(&mut self, world: &mut World, id: EntityId, reshaped: &mut BTreeSet<EntityId>) {
        if let Some(ground) = self.maps.get(&id) {
            if world
                .world_transform(id)
                .is_some_and(|t| t != ground.placed)
            {
                self.move_ground(world, id);
            }
            return;
        }
        let Some(known) = self.known.get(&id) else {
            // Part of another's body: that's another shape now.
            if let Some(owner) = self.part_of.get(&id).copied()
                && owner != id
                && reshaped.insert(owner)
            {
                self.tell(world, owner);
            }
            return;
        };
        let Some(now) = world.world_transform(id) else {
            return;
        };
        let was = known.placed;
        if now == was || known.what == What::Walks {
            return;
        }
        if now.scale != was.scale || now.flip_x != was.flip_x {
            self.tell(world, id);
        }
        let Some(known) = self.known.get_mut(&id) else {
            return;
        };
        let (place, key) = (Place::from(now.position), known.key);
        let turn = if known.made.turns {
            Turn::by(now.rotation)
        } else {
            Turn::NONE
        };
        let far = place.seen_from(Place::from(was.position)).length();
        match known.what {
            What::Firm => {
                // A box that stands upright round its entity's turn is
                // another shape now.
                if !known.made.turns && now.rotation != was.rotation {
                    known.placed = now;
                    self.tell(world, id);
                }
                let Some(known) = self.known.get_mut(&id) else {
                    return;
                };
                known.placed = now;
                if far > JUMP {
                    self.space.place(key, place, turn);
                    return;
                }
                // From now on it pushes what's in its way.
                known.what = What::Moved;
                known.made.body.kind = Goes::Moved;
                let at = Place::from(was.position);
                let mut body = known.made.body.clone();
                (body.place, body.turn) = (
                    at,
                    if known.made.turns {
                        Turn::by(was.rotation)
                    } else {
                        Turn::NONE
                    },
                );
                if self.space.put(key, body, known.made.parts.clone()).is_ok() {
                    self.space.glide(key, place, turn);
                }
            }
            What::Moved => {
                known.placed = now;
                if !known.made.turns && now.rotation != was.rotation {
                    self.tell(world, id);
                }
                self.space.glide(key, place, turn);
            }
            What::Body => {
                known.placed = now;
                if known.made.body.kind == Goes::Moved {
                    self.space.glide(key, place, turn);
                    return;
                }
                // Dragged along, not only put somewhere: it goes as fast as
                // it's dragged, instead of saving up its fall.
                let dragged = self.tick - known.by_hand <= 2 && known.by_hand > 0;
                known.by_hand = self.tick;
                if dragged && far <= JUMP && !known.frozen && world.runs(id) {
                    // The step takes it there from where it was.
                    let was = Place::from(was.position);
                    let speed = place.seen_from(was) * (1.0 / self.seconds);
                    self.space.place(key, was, turn);
                    self.space.set_moving(key, speed, 0.0);
                } else {
                    self.space.place(key, place, turn);
                }
            }
            What::Walks => {}
        }
    }

    /// Takes in the tile map on `id`: what's traced is kept if it's as it
    /// was.
    fn note_ground(&mut self, world: &World, id: EntityId) {
        let (Some(entity), Some(placed)) = (world.get(id), world.world_transform(id)) else {
            self.forget_ground(id);
            return;
        };
        let (Some(map), Some(collider)) = (entity.tiles.as_deref(), entity.blocking()) else {
            self.forget_ground(id);
            return;
        };
        let cell = map.cell.map(|v| v as f32 / self.per_unit.max(f32::EPSILON));
        let as_was = self.maps.get(&id).is_some_and(|g| {
            Arc::ptr_eq(&g.tiles, &map.tiles)
                && g.collider == *collider
                && g.cell == cell
                && g.placed.scale == placed.scale
                && g.placed.flip_x == placed.flip_x
        });
        if !as_was {
            let moves = self.maps.get(&id).is_some_and(|g| g.moves);
            self.forget_ground(id);
            let ground = Ground {
                squares: BTreeMap::new(),
                tiles: Arc::clone(&map.tiles),
                palette: map.palette().to_vec(),
                collider: collider.clone(),
                cell,
                placed,
                moves,
            };
            self.maps.insert(id, ground);
            return;
        }
        // Squares painted on since are traced anew, as something's near.
        let Some(ground) = self.maps.get_mut(&id) else {
            return;
        };
        // The cells' numbers mean what they did.
        let alike = map.palette().starts_with(&ground.palette);
        if map.palette().len() != ground.palette.len() || !alike {
            ground.palette = map.palette().to_vec();
        }
        let mut changed: Vec<(i32, i32)> = Vec::new();
        for (at, traced) in &mut ground.squares {
            let now = squares_round(map, *at);
            if !traced.stale && now.iter().zip(&traced.was).all(|(a, b)| a.is(b)) {
                continue;
            }
            // Only what's next to it counts of those round it.
            let same = |(n, (a, b)): (usize, (&Square, &Square))| {
                a.is(b) || (n != MIDDLE && a.is_beside(b, side_of(n), crate::body_ground::DEEP))
            };
            if traced.stale || !alike || !now.iter().zip(&traced.was).enumerate().all(same) {
                changed.push(*at);
            } else {
                traced.was = now;
            }
        }
        for at in changed {
            self.trace(id, map, at);
        }
    }

    /// Traces the square `at` of the tile map on `id`, in place of what it
    /// was.
    fn trace(&mut self, id: EntityId, map: &TileMap, at: (i32, i32)) {
        let Some(ground) = self.maps.get_mut(&id) else {
            return;
        };
        let was = ground.squares.remove(&at).and_then(|t| t.key);
        let solid = Solid {
            map,
            collider: &ground.collider,
        };
        let [w, h] = ground.cell;
        let (scale, flipped) = (ground.placed.scale, ground.placed.flip_x);
        let turned_over = flipped != (scale < 0.0);
        let seen = |p: V2| {
            let x = if flipped { -p.x } else { p.x };
            v2(x * w * scale, p.y * h * scale)
        };
        // Mirrored, what was solid on its left would be on its right.
        let mut by_material: BTreeMap<crate::body_ground::Of, Vec<GroundPiece>> = BTreeMap::new();
        for (p, of) in solid.trace(at) {
            let piece = {
                let p = GroundPiece {
                    from: seen(p.from),
                    to: seen(p.to),
                    before: p.before.map(seen),
                    after: p.after.map(seen),
                };
                if turned_over {
                    GroundPiece {
                        from: p.to,
                        to: p.from,
                        before: p.after,
                        after: p.before,
                    }
                } else {
                    p
                }
            };
            by_material.entry(of).or_default().push(piece);
        }
        let named = |of: usize| of.checked_sub(1).and_then(|n| map.tiles.get(n));
        let traced = Traced {
            stale: false,
            made_of: by_material
                .keys()
                .map(|(of, _)| named(*of).map_or(String::new(), |t| t.material.clone()))
                .collect(),
            key: (!by_material.is_empty()).then(|| {
                was.unwrap_or_else(|| {
                    self.next_firm += 1;
                    self.next_firm - 1
                })
            }),
            was: squares_round(map, at),
        };
        if let (Some(old), None) = (was, traced.key) {
            self.space.remove(old);
            self.names.remove(&old);
            self.gone.insert(old, id);
        }
        if let Some(key) = traced.key {
            let own = self.materials.felt(ground.collider.surface.as_deref());
            let up = up_of(ground.placed.rotation);
            let part = |(((_, from_above), pieces), made_of): (
                (crate::body_ground::Of, Vec<GroundPiece>),
                &String,
            )| Part {
                shape: physics::shapes::Shape::Ground(pieces),
                surface: surface_of(&match self.materials.get(made_of) {
                    Some(material) => material.surface(),
                    None => own.clone(),
                })
                .0,
                weight: 0.0,
                layers: u32::from(ground.collider.layers),
                one_way: from_above.then_some(up),
            };
            let (place, turn) = square_place(ground, at);
            let body = physics::body::Body {
                kind: if ground.moves {
                    Goes::Moved
                } else {
                    Goes::Still
                },
                place,
                turn,
                ..physics::body::Body::default()
            };
            let parts = by_material.into_iter().zip(&traced.made_of).map(part);
            if self.space.put(key, body, parts.collect()).is_ok() {
                self.names.insert(key, id);
            }
        }
        ground.squares.insert(at, traced);
    }

    /// A tile map that's moved: its ground goes with it, pushing.
    fn move_ground(&mut self, world: &World, id: EntityId) {
        let Some(now) = world.world_transform(id) else {
            return;
        };
        let Some(ground) = self.maps.get_mut(&id) else {
            return;
        };
        let was = ground.placed;
        if now.scale != was.scale || now.flip_x != was.flip_x {
            self.note_ground(world, id);
            return;
        }
        if !ground.moves {
            ground.moves = true;
            let squares: Vec<(i32, i32)> = ground.squares.keys().copied().collect();
            if let Some(map) = world.get(id).and_then(|e| e.tiles.as_deref()) {
                for at in squares {
                    self.trace(id, map, at);
                }
            }
        }
        let Some(ground) = self.maps.get_mut(&id) else {
            return;
        };
        ground.placed = now;
        for (at, traced) in &ground.squares {
            if let Some(key) = traced.key {
                let (place, turn) = square_place(ground, *at);
                self.space.glide(key, place, turn);
            }
        }
    }

    fn forget_ground(&mut self, id: EntityId) {
        if let Some(ground) = self.maps.remove(&id) {
            for key in ground.squares.values().filter_map(|t| t.key) {
                self.space.remove(key);
                self.names.remove(&key);
                self.gone.insert(key, id);
            }
        }
    }

    /// Traces the ground round everything awake, where it isn't yet.
    fn trace_near(&mut self, world: &World, seconds: f32) {
        if self.maps.is_empty() {
            return;
        }
        let walks = self
            .walkers
            .iter()
            .filter_map(|id| Some(self.known.get(id)?.key));
        let keys: Vec<Key> = self.space.falling().chain(walks).collect();
        let mut wanted: BTreeSet<(EntityId, (i32, i32))> = BTreeSet::new();
        for key in keys {
            let (Some(area), Some(state)) = (self.space.bounds(key), self.space.state(key)) else {
                continue;
            };
            let area = area.swept(state.moving * (seconds * 2.0)).grown(1.0);
            for (id, ground) in &self.maps {
                let corners = [
                    [area.low.x, area.low.y],
                    [area.high.x, area.low.y],
                    [area.low.x, area.high.y],
                    [area.high.x, area.high.y],
                ]
                .map(|p| ground.placed.into_local(p));
                let square = |n: usize| {
                    let side = ground.cell[n].max(f32::EPSILON) * CHUNK as f32;
                    let of = |v: f32| (v / side).floor().clamp(-1.0e6, 1.0e6) as i32;
                    let all = corners.map(|p| of(p[n]));
                    let least = all.into_iter().fold(i32::MAX, i32::min);
                    (least, all.into_iter().fold(i32::MIN, i32::max))
                };
                let ((left, right), (low, high)) = (square(0), square(1));
                for y in low..=high.min(low + 64) {
                    for x in left..=right.min(left + 64) {
                        if !ground.squares.contains_key(&(x, y)) {
                            wanted.insert((*id, (x, y)));
                        }
                    }
                }
            }
        }
        for (id, at) in wanted {
            if let Some(map) = world.get(id).and_then(|e| e.tiles.as_deref()) {
                self.trace(id, map, at);
            }
        }
    }

    /// Holds still what doesn't run while the game is held, and lets it go
    /// after.
    fn hold(&mut self, world: &World) {
        let unsure = std::mem::take(&mut self.unsure);
        let all = world.held != self.held || (world.held && unsure);
        self.held = world.held;
        let space = &mut self.space;
        let mut hold = |id: &EntityId, known: &Known| {
            if known.what == What::Body {
                let body = world.get(*id).and_then(|e| e.body.as_deref());
                let frozen = body.is_some_and(|b| b.frozen);
                space.hold(known.key, frozen || !world.runs(*id));
            }
        };
        if all {
            self.known.iter().for_each(|(id, known)| hold(id, known));
        } else {
            for id in &self.frozen {
                if let Some(known) = self.known.get(id) {
                    hold(id, known);
                }
            }
        }
    }

    /// Eases what's got in under the ground (a tile painted onto it) out by
    /// the nearest open side.
    fn ease_out(&mut self, world: &World, seconds: f32) {
        if self.maps.is_empty() {
            return;
        }
        let keys: Vec<Key> = self.space.falling().collect();
        for key in keys {
            let Some(state) = self.space.state(key) else {
                continue;
            };
            let middle: [f32; 2] = state.middle.into();
            for (id, ground) in &self.maps {
                let Some(map) = world.get(*id).and_then(|e| e.tiles.as_deref()) else {
                    continue;
                };
                let shares = |k: &Known| {
                    k.made
                        .parts
                        .iter()
                        .any(|p| p.layers & u32::from(ground.collider.layers) != 0)
                };
                let meets = self
                    .names
                    .get(&key)
                    .and_then(|id| self.known.get(id))
                    .is_some_and(shares);
                if ground.collider.one_way || !meets {
                    continue;
                }
                let solid = Solid {
                    map,
                    collider: &ground.collider,
                };
                let at = ground.placed.into_local(middle);
                let at = v2(at[0] / ground.cell[0], at[1] / ground.cell[1]);
                if !solid.holds(at) {
                    continue;
                }
                let Some(out) = way_out(&solid, at) else {
                    self.space.set_moving(key, V2::ZERO, 0.0);
                    break;
                };
                let to = v2(at.x + out.x, at.y + out.y);
                let to = [to.x * ground.cell[0], to.y * ground.cell[1]];
                let to = Place::from(ground.placed.then(&Transform::at(to)).position);
                let way = to.seen_from(state.middle).direction().0;
                let by = way * (3.0 * seconds);
                self.space.place(key, state.place.moved(by), state.turn);
                self.space.set_moving(key, V2::ZERO, 0.0);
                break;
            }
        }
    }

    /// The material of the part `part` of the body `key`, which is `id`'s:
    /// empty for none.
    pub(crate) fn made_of(&self, world: &World, key: Key, part: u32, id: EntityId) -> String {
        let part = part as usize;
        let known = self.known.get(&id).filter(|k| k.key == key);
        let owner = known.and_then(|k| k.made.owners.get(part)).copied();
        if owner.is_none()
            && let Some(ground) = self.maps.get(&id)
            && let Some(square) = ground.squares.values().find(|t| t.key == Some(key))
            && let Some(made_of) = square.made_of.get(part).filter(|m| !m.is_empty())
        {
            return made_of.clone();
        }
        let collider = world.get(owner.unwrap_or(id));
        let collider = collider.and_then(|e| e.collider.as_ref());
        collider.map_or(String::new(), |c| {
            crate::materials::material_of(c).to_string()
        })
    }

    /// Where everything went, written in the world, and that `others` slept
    /// or woke: which entities moved.
    fn write(&mut self, world: &mut World, others: [&[Key]; 2]) -> Vec<EntityId> {
        let mut went: Vec<(usize, EntityId, Key)> = self
            .space
            .falling()
            .chain(others.into_iter().flatten().copied())
            .filter_map(|key| {
                let id = *self.names.get(&key)?;
                Some((0, id, key))
            })
            .collect();
        // Parents before what's below them, so each is written as seen from
        // where its parent is now.
        for one in &mut went {
            let mut at = world.get(one.1).and_then(Entity::parent);
            while let Some(up) = at {
                one.0 += 1;
                at = world.get(up).and_then(Entity::parent);
            }
        }
        went.sort_unstable();
        went.dedup();
        // What's below something that went, and has a body of its own, stays
        // where it is in the world.
        let going: BTreeSet<EntityId> = went.iter().map(|(_, id, _)| *id).collect();
        let mut below: Vec<(usize, EntityId, Key)> = Vec::new();
        for (depth, id, _) in &went {
            let has_children = world.get(*id).is_some_and(|e| !e.children().is_empty());
            if has_children {
                for one in Self::branch(world, *id).into_iter().skip(1) {
                    if let Some(known) = self.known.get(&one).filter(|k| k.what == What::Body)
                        && !going.contains(&one)
                    {
                        below.push((depth + 1, one, known.key));
                    }
                }
            }
        }
        went.extend(below);
        let mut moved = Vec::with_capacity(went.len());
        for (_, id, key) in went {
            let Some(state) = self.space.state(key) else {
                continue;
            };
            let Some(was) = world.world_transform(id) else {
                continue;
            };
            let seen = Transform {
                position: state.place.into(),
                rotation: state.turn.angle(),
                ..was
            };
            let parent = world.get(id).and_then(Entity::parent);
            let local = match parent.and_then(|p| world.world_transform(p)) {
                Some(parent) => parent.inside(&seen),
                None => seen,
            };
            if let Some(place) = world.body_place_mut(id) {
                place.position = local.position;
                place.rotation = local.rotation;
            }
            let moving = (state.moving.into(), state.spinning);
            if let Some(body) = world.state_mut(id).and_then(|e| e.body.as_mut()) {
                (body.moving, body.spinning) = moving;
                body.asleep = !state.awake;
            }
            if let (Some(known), Some(now)) = (self.known.get_mut(&id), world.world_transform(id)) {
                known.placed = now;
                known.moving = moving;
            }
            moved.push(id);
        }
        moved
    }
}

/// Which of a square and those round it is the square itself.
const MIDDLE: usize = 4;

/// Which side of a square the `n`th of it and those round it is.
fn side_of(n: usize) -> (i32, i32) {
    (n as i32 % 3 - 1, n as i32 / 3 - 1)
}

/// The square at `at` and those round it, as they are.
fn squares_round(map: &TileMap, at: (i32, i32)) -> [Square; 9] {
    std::array::from_fn(|n| {
        let (x, y) = side_of(n);
        map.square((at.0 + x, at.1 + y))
    })
}

/// Where a tile map's square of cells is, and how it's turned.
fn square_place(ground: &Ground, at: (i32, i32)) -> (Place, Turn) {
    let turn = Turn::by(ground.placed.rotation);
    let far = |n: i32, side: f32| f64::from(n) * f64::from(CHUNK) * f64::from(side);
    let scale = f64::from(ground.placed.scale);
    let x = far(at.0, ground.cell[0]) * scale * if ground.placed.flip_x { -1.0 } else { 1.0 };
    let y = far(at.1, ground.cell[1]) * scale;
    let (c, s) = (f64::from(turn.c), f64::from(turn.s));
    let from = Place::from(ground.placed.position);
    let place = Place::new(from.x + x * c - y * s, from.y + x * s + y * c);
    (place, turn)
}

/// The way to the nearest open cell from `at`, in cells, if one is near.
fn way_out(solid: &Solid, at: V2) -> Option<V2> {
    let cell = (at.x.floor() as i32, at.y.floor() as i32);
    let mut best: Option<(f32, V2)> = None;
    for y in -3..=3_i32 {
        for x in -3..=3_i32 {
            let next = (cell.0 + x, cell.1 + y);
            if !solid.corners(next).is_empty() {
                continue;
            }
            // The nearest place in that cell.
            let near = |v: f32, low: i32| v.clamp(low as f32, low as f32 + 1.0);
            let to = v2(near(at.x, next.0), near(at.y, next.1)) - at;
            let far = to.length();
            // Up, of those as near.
            let far = far - if y > 0 { 1.0e-3 } else { 0.0 };
            if best.is_none_or(|(b, _)| far < b) {
                best = Some((far, to));
            }
        }
    }
    best.map(|(_, to)| to)
}

/// An entity's body as the physics takes it, its entity standing as `frame`
/// unturned.
fn made_body(body: &Body, frame: &Transform) -> physics::body::Body {
    let middle = body
        .middle
        .map(|m| V2::from(frame.then(&Transform::at(m)).position));
    physics::body::Body {
        kind: match body.moves {
            Moves::Falls => Goes::Falls,
            Moves::ByHand => Goes::Moved,
            Moves::Still => Goes::Still,
        },
        weight: body.weight,
        middle,
        turning: body.turning,
        gravity: body.gravity,
        slows: body.slows,
        spin_slows: body.spin_slows,
        drag: body.drag,
        push: V2::from(body.push),
        twist: body.twist,
        lock_across: body.lock[0],
        lock_up: body.lock[1],
        lock_turn: body.upright,
        fast: body.fast,
        sleeps: body.sleeps,
        ..physics::body::Body::default()
    }
}

/// How much the physics is doing, for showing.
pub use physics::space::Counts;

impl World {
    /// Whether anything in the world needs the physics: a body, or by full
    /// movement someone who walks, for a lift to press on and to be touched.
    fn needs_physics(&self) -> bool {
        self.has_any(Kind::Body)
            || (self.full_movement && (self.has_any(Kind::Character) || !self.feet.is_empty()))
    }

    /// How gravity pulls bodies, in units a second each second, across and
    /// up.
    pub fn gravity(&self) -> [f32; 2] {
        self.gravity.0
    }

    /// Sets how gravity pulls bodies; a number that isn't one changes
    /// nothing.
    pub fn set_gravity(&mut self, gravity: [f32; 2]) {
        if gravity.iter().all(|v| v.is_finite()) {
            self.gravity = crate::world::Gravity(gravity, false);
        }
    }

    /// Sets how gravity pulls bodies from game code, which a saved game
    /// keeps.
    pub fn pull_by_code(&mut self, gravity: [f32; 2]) {
        if gravity.iter().all(|v| v.is_finite()) {
            let within = gravity.map(|v| v.clamp(-MOST_PULL, MOST_PULL));
            self.gravity = crate::world::Gravity(within, true);
        }
    }

    /// The gravity game code set, if it has.
    pub(crate) fn gravity_by_code(&self) -> Option<[f32; 2]> {
        self.gravity.1.then_some(self.gravity.0)
    }

    /// The place of the body `id` to set as the physics says: known cells
    /// are kept, as a loose body is never in the way of finding one.
    fn body_place_mut(&mut self, id: EntityId) -> Option<&mut Transform> {
        self.place_mut(id)
    }

    /// The physics out of the world, to read and write the world with: made if
    /// anything needs it, none if nothing does.
    pub(crate) fn take_bodies(&mut self, per_unit: f32) -> Option<Box<Bodies>> {
        match self.bodies.0.take() {
            Some(bodies) if bodies.per_unit == per_unit => Some(bodies),
            _ => self
                .needs_physics()
                .then(|| Box::new(Bodies::new(self.gravity.0, per_unit))),
        }
    }

    /// Moves every body on by a tick of `seconds`, a tile map's cells
    /// measured at `per_unit` pixels a unit: which entities it moved, and
    /// what happened.
    pub fn step_bodies(&mut self, seconds: f32, per_unit: f32) -> (Vec<EntityId>, Vec<Happened>) {
        let (mut moved, mut happened) = self.step_flat(seconds, per_unit);
        self.run_water3(seconds);
        let (moved3, happened3) = self.step_bodies3(seconds);
        moved.extend(moved3);
        happened.extend(happened3);
        (moved, happened)
    }

    /// The same of the bodies of a 2D level alone.
    pub(crate) fn step_flat(
        &mut self,
        seconds: f32,
        per_unit: f32,
    ) -> (Vec<EntityId>, Vec<Happened>) {
        let recording = self.note_step(seconds, per_unit);
        let done = self.step_now(seconds, per_unit);
        self.noted_step(recording);
        done
    }

    fn step_now(&mut self, seconds: f32, per_unit: f32) -> (Vec<EntityId>, Vec<Happened>) {
        self.area_time += f64::from(seconds);
        if !self.needs_physics() {
            self.goes_on = false;
            // Looked at still, for the wind in the grass, but nothing's woken.
            self.know_areas();
            self.areas.stirred.clear();
            // The last body's gone: what still touches no longer does.
            let left = self.bodies.0.take().map(|b| b.all_part());
            return (Vec::new(), left.unwrap_or_default());
        }
        let Some(mut bodies) = self.take_bodies(per_unit) else {
            return (Vec::new(), Vec::new());
        };
        bodies.follow(self);
        if !bodies.driven.is_empty() {
            let driven = std::mem::take(&mut bodies.driven);
            self.bodies = Lent(Some(bodies));
            let driven = self.drive(driven, seconds);
            let Some(back) = self.take_bodies(per_unit) else {
                return (Vec::new(), Vec::new());
            };
            bodies = back;
            bodies.driven = driven;
        }
        bodies.tick += 1;
        bodies.seconds = seconds.max(1.0e-4);
        let gravity = V2::from(self.gravity.0);
        if bodies.space.settings().gravity != gravity {
            let settings = Settings {
                gravity,
                ..*bodies.space.settings()
            };
            bodies.space.set_settings(settings);
        }
        bodies.forget_walked();
        bodies.follow(self);
        bodies.hold(self);
        bodies.stand_walkers(self, seconds);
        bodies.trace_near(self, seconds);
        bodies.ease_out(self, seconds);
        bodies.follow_holds(self);
        bodies.push_areas(self, seconds);
        let report = bodies.space.step(seconds).clone();
        let mut moved = bodies.write(self, [&report.slept, &report.woke]);
        moved.extend(&bodies.driven);
        self.note_sliding(&bodies);
        let broke = bodies.write_joints(self, &report.broke);
        let dropped = bodies.write_holds(self);
        let mut happened = bodies.count_touches(&report.ended, &report.began);
        let hits = bodies.one_each(&report.hits);
        let gone = std::mem::take(&mut bodies.gone);
        let name = |key: &Key| bodies.names.get(key).or(gone.get(key)).copied();
        let pair = |a: &Key, b: &Key| Some((name(a)?, name(b)?));
        for hit in &hits {
            if let Some((a, b)) = pair(&hit.a, &hit.b) {
                let sides = [(hit.a, hit.parts.0, a), (hit.b, hit.parts.1, b)];
                let made_of = sides.map(|(key, part, id)| bodies.made_of(self, key, part, id));
                for (made_of, (_, _, id)) in made_of.iter().zip(sides) {
                    if !made_of.is_empty() {
                        self.feel_hit(made_of, id, hit.at.into(), hit.speed);
                    }
                }
                for id in [a, b] {
                    self.note_break(id, hit.at.into(), hit.knock);
                }
                if bodies.maps.contains_key(&a) || bodies.maps.contains_key(&b) {
                    // Every tile under it feels it, not only where it's hardest.
                    let (map, other) = if bodies.maps.contains_key(&a) {
                        (a, hit.b)
                    } else {
                        (b, hit.a)
                    };
                    let own = |key: Key| bodies.names.get(&key) == Some(&map);
                    let meetings = bodies.space.meetings(other);
                    let places = meetings.iter().filter(|m| own(m.other));
                    let mut places: Vec<[f32; 2]> = places.map(|m| m.at.into()).collect();
                    places.push(hit.at.into());
                    for at in places {
                        let (way, per_unit) = (hit.way.into(), bodies.per_unit);
                        self.note_tile_hit(map, at, way, hit.knock, per_unit);
                    }
                }
                happened.push(Happened::Bumped {
                    a,
                    b,
                    at: hit.at.into(),
                    way: hit.way.into(),
                    speed: hit.speed,
                    knock: hit.knock,
                    made_of,
                });
            }
        }
        happened.extend(broke.into_iter().map(Happened::Broke));
        let slipped = |(by, what)| Happened::Dropped { by, what };
        happened.extend(dropped.into_iter().map(slipped));
        happened.extend(report.slept.iter().filter_map(name).map(Happened::Rested));
        happened.extend(report.woke.iter().filter_map(name).map(Happened::Woke));
        happened.extend(report.lost.iter().filter_map(name).map(Happened::Lost));
        for (id, feet) in &mut self.feet {
            let crushed = feet.crushed.take();
            happened.extend(crushed.map(|by| Happened::Crushed { who: *id, by }));
        }
        self.bodies = Lent(Some(bodies));
        (moved, happened)
    }

    /// Has the physics made anew from everything as it is, going on as it
    /// goes.
    pub(crate) fn forget_told(&mut self) {
        self.bodies3.tell_again();
        let ids: Vec<EntityId> = self
            .iter()
            .filter(|(_, e)| e.collider.is_some() || e.body.is_some())
            .map(|(id, _)| id)
            .collect();
        if let Some(bodies) = &mut self.bodies.0 {
            bodies.changed.extend(ids.iter().map(|id| id.slot() as u32));
            for ground in bodies.maps.values_mut() {
                ground.squares.values_mut().for_each(|s| s.stale = true);
            }
        }
    }

    /// Notes what's heard sliding: whatever's made of a material with a
    /// sound for it, and goes along something fast enough.
    fn note_sliding(&mut self, bodies: &Bodies) {
        self.sliding.clear();
        if !self.materials.any_slides() {
            return;
        }
        for slide in bodies.space.sliding(crate::materials::SLIDES[0]) {
            let name = |key| bodies.names.get(&key).copied();
            let (Some(a), Some(b)) = (name(slide.a), name(slide.b)) else {
                continue;
            };
            let loud = crate::materials::slide_loudness(slide.speed);
            for (key, part, id) in [(slide.a, slide.parts.0, a), (slide.b, slide.parts.1, b)] {
                let made_of = bodies.made_of(self, key, part, id);
                let Some(material) = self.materials.get(&made_of) else {
                    continue;
                };
                if material.slides.is_empty() {
                    continue;
                }
                // Heard from what moves, of the two.
                let on = if bodies.known.contains_key(&a) { a } else { b };
                let heard = self.sliding.entry(on).or_default();
                if heard.1 < loud {
                    *heard = (material.slides.clone(), loud);
                }
            }
        }
    }

    /// Moves `driven`, moved by hand and with a speed, on by it for this
    /// tick: those still going.
    fn drive(&mut self, driven: BTreeSet<EntityId>, seconds: f32) -> BTreeSet<EntityId> {
        let mut going = BTreeSet::new();
        for id in driven {
            let Some(body) = self.get(id).and_then(|e| e.body.as_deref()) else {
                continue;
            };
            let (moving, spinning) = (body.moving, body.spinning);
            if body.moves != Moves::ByHand || (moving == [0.0; 2] && spinning == 0.0) {
                continue;
            }
            going.insert(id);
            let goes = body.on && !body.frozen && self.runs(id);
            let Some(was) = self.world_transform(id).filter(|_| goes) else {
                continue;
            };
            let to = Transform {
                position: [0, 1].map(|n| was.position[n] + moving[n] * seconds),
                rotation: was.rotation + spinning * seconds,
                ..was
            };
            self.stand_at(id, &to);
        }
        going
    }

    /// Puts `id` where `to` is in the world.
    pub(crate) fn stand_at(&mut self, id: EntityId, to: &Transform) {
        let parent = self.get(id).and_then(Entity::parent);
        let local = match parent.and_then(|p| self.world_transform(p)) {
            Some(parent) => parent.inside(to),
            None => *to,
        };
        if let Some(place) = self.place_mut(id) {
            place.position = local.position;
            place.rotation = local.rotation;
        }
    }

    /// The bodies that moved in the last tick, or may have.
    pub(crate) fn bodies_on_the_move(&self) -> Vec<EntityId> {
        let mut found = self.bodies.on_the_move();
        found.retain(|id| self.get(*id).is_some_and(|e| e.body.is_some()));
        found
    }

    /// How much the physics is doing: nothing while nothing needs it.
    pub fn body_counts(&self) -> Counts {
        self.bodies
            .0
            .as_ref()
            .map_or_else(|| self.body_counts3(), |b| b.space.counts())
    }

    /// Everything bodies touch, for showing: where, the way out of what's
    /// touched, and how hard it's pushed.
    pub fn body_touches(&self) -> Vec<([f32; 2], [f32; 2], f32)> {
        let Some(bodies) = &self.bodies.0 else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for known in bodies.known.values().filter(|k| k.what == What::Body) {
            for m in bodies.space.meetings(known.key) {
                found.push((m.at.into(), m.out.into(), m.push.0));
            }
        }
        found
    }
}

#[cfg(test)]
#[path = "bodies_tests.rs"]
mod tests;
