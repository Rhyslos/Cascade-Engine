//! The grid of what's where: the world cut into square cells, each knowing
//! the entities whose box reaches into it, so "what's in this part of the
//! world" asks only the cells there, never every entity. The view uses it
//! to draw only what's in sight; colliders, picking, rays and "what's
//! near" use it too.
//!
//! A [`Kept`] grid stays current as the world changes: the world marks
//! each entity it hands out to change, and only those (and their
//! children, which move with them) are placed again when the grid is next
//! asked. So a frame costs what changed, never the whole world.

use crate::world::{Entity, EntityId, NO_SLOT, Transform, World};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A quick hash for a cell's two numbers: the standard one guards against
/// crafted keys, which a cell's place can't be, at many times the cost.
#[derive(Default)]
pub(crate) struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }
    fn write_i32(&mut self, n: i32) {
        self.write_u64(u64::from(n as u32));
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

type Far = HashMap<(i32, i32), Vec<EntityId>, BuildHasherDefault<Quick>>;

/// The most cells the plain part of the grid holds (a square of 512 on a
/// side, 2,048 units): beyond it, cells are kept in a lookup table.
const MOST_PLAIN: i64 = 1 << 18;

/// The grid's cells: a plain block of them where things are, found
/// straight from a cell's place like a square on squared paper, grown as
/// things spread; and the few cells beyond it, too far out to be worth a
/// bigger block, in a lookup table.
#[derive(Debug, Clone, Default)]
struct Cells {
    /// The block's least cell, across and up, and its size in cells.
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    plain: Vec<Vec<EntityId>>,
    far: Far,
}

impl Cells {
    /// Where cell `(x, y)` is in the block, if it's in it.
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        let (dx, dy) = (x.wrapping_sub(self.x0), y.wrapping_sub(self.y0));
        (dx >= 0 && dy >= 0 && dx < self.w && dy < self.h)
            .then(|| dy as usize * self.w as usize + dx as usize)
    }

    fn get(&self, x: i32, y: i32) -> Option<&Vec<EntityId>> {
        match self.at(x, y) {
            Some(at) => self.plain.get(at),
            None => self.far.get(&(x, y)),
        }
    }

    /// Adds `id` to cell `(x, y)`, growing the block to take it in when
    /// it can.
    fn add(&mut self, x: i32, y: i32, id: EntityId) {
        if self.at(x, y).is_none() {
            self.grow_for(x, y);
        }
        match self.at(x, y) {
            Some(at) => self.plain[at].push(id),
            None => self.far.entry((x, y)).or_default().push(id),
        }
    }

    /// Takes `id` out of cell `(x, y)`.
    fn take(&mut self, x: i32, y: i32, id: EntityId) {
        match self.at(x, y) {
            Some(at) => {
                let list = &mut self.plain[at];
                if let Some(i) = list.iter().position(|e| *e == id) {
                    list.swap_remove(i);
                }
            }
            None => {
                if let Some(list) = self.far.get_mut(&(x, y)) {
                    if let Some(i) = list.iter().position(|e| *e == id) {
                        list.swap_remove(i);
                    }
                    if list.is_empty() {
                        self.far.remove(&(x, y));
                    }
                }
            }
        }
    }

    /// Grows the block to take in cell `(x, y)`, twice as big each way it
    /// grows so growing is rare, if the result isn't too big; the cells
    /// beyond the old block that it now covers come in from the table.
    fn grow_for(&mut self, x: i32, y: i32) {
        let (nx0, ny0, nx1, ny1) = if self.w == 0 {
            (x - 8, y - 8, x + 8, y + 8)
        } else {
            let (x1, y1) = (self.x0 + self.w - 1, self.y0 + self.h - 1);
            let (mut nx0, mut ny0, mut nx1, mut ny1) = (self.x0, self.y0, x1, y1);
            if x < nx0 {
                nx0 = x.min(nx0 - self.w);
            } else if x > nx1 {
                nx1 = x.max(nx1 + self.w);
            }
            if y < ny0 {
                ny0 = y.min(ny0 - self.h);
            } else if y > ny1 {
                ny1 = y.max(ny1 + self.h);
            }
            (nx0, ny0, nx1, ny1)
        };
        let (w, h) = (
            i64::from(nx1) - i64::from(nx0) + 1,
            i64::from(ny1) - i64::from(ny0) + 1,
        );
        if w * h > MOST_PLAIN {
            return;
        }
        let mut grown = Cells {
            x0: nx0,
            y0: ny0,
            w: w as i32,
            h: h as i32,
            plain: vec![Vec::new(); (w * h) as usize],
            far: Far::default(),
        };
        let old = std::mem::take(self);
        for (at, list) in old.plain.into_iter().enumerate() {
            if !list.is_empty() {
                let (cx, cy) = (old.x0 + (at as i32 % old.w), old.y0 + (at as i32 / old.w));
                // The grown block holds the old one, so each cell has a place.
                if let Some(new) = grown.at(cx, cy) {
                    grown.plain[new] = list;
                }
            }
        }
        for ((cx, cy), list) in old.far {
            match grown.at(cx, cy) {
                Some(new) => grown.plain[new] = list,
                None => {
                    grown.far.insert((cx, cy), list);
                }
            }
        }
        *self = grown;
    }

    /// Every cell within `reach` that holds something, for a question
    /// bigger than the block.
    fn each_within(&self, reach: [i32; 4], mut with: impl FnMut(&Vec<EntityId>)) {
        let xs = reach[0].max(self.x0)..=reach[2].min(self.x0 + self.w - 1);
        let ys = reach[1].max(self.y0)..=reach[3].min(self.y0 + self.h - 1);
        for y in ys {
            for x in xs.clone() {
                if let Some(list) = self.get(x, y) {
                    with(list);
                }
            }
        }
        for (at, list) in &self.far {
            if (reach[0]..=reach[2]).contains(&at.0) && (reach[1]..=reach[3]).contains(&at.1) {
                with(list);
            }
        }
    }

    /// How many cells a question would look at, at most, beyond the ones
    /// it covers: the block's and the table's.
    fn len(&self) -> usize {
        self.plain.len() + self.far.len()
    }
}

/// A box of the world, in units: its least corner, then its most.
pub type Area = [[f32; 2]; 2];

/// A cell's side, in units. A view of the game's picture at 1× (20 by
/// 11 units) is about five cells by three.
pub const CELL: f32 = 4.0;

/// An entry reaching into more cells than this is kept apart, in a short
/// list every question looks at, instead of in each cell: a huge tile map
/// would otherwise sit in tens of thousands of cells, and be moved out of
/// and into all of them whenever it's painted.
const BIG: i64 = 256;

/// The farthest cell either way, so a box at a nonsense place still finds
/// a cell.
const FARTHEST: f32 = 1.0e6;

/// Where an entity is in the grid: its number, its box, and the cells it
/// reaches (least across, least up, most across, most up), or none for one
/// kept apart as big.
type Placed = (EntityId, Area, Option<[i32; 4]>);

/// The grid: each entity's box, found by where it is.
#[derive(Debug, Clone, Default)]
pub struct Grid {
    cells: Cells,
    /// Entries too big for the cells.
    big: Vec<EntityId>,
    /// Each slot's entry, if it has one.
    placed: Vec<Option<Placed>>,
    count: usize,
}

/// The cell a point is in, one way. (Rounded down by hand: `floor` is a
/// call into the maths library on many machines, and this is asked for
/// every box placed.)
fn cell(v: f32) -> i32 {
    let at = (v / CELL).clamp(-FARTHEST, FARTHEST);
    let whole = at as i32;
    if (whole as f32) > at {
        whole - 1
    } else {
        whole
    }
}

/// Whether `area` lies within the cells `reach` (least across, least up,
/// most across, most up): four comparisons, no rounding.
fn within(area: &Area, reach: [i32; 4]) -> bool {
    area[0][0] >= reach[0] as f32 * CELL
        && area[0][1] >= reach[1] as f32 * CELL
        && area[1][0] < (reach[2] + 1) as f32 * CELL
        && area[1][1] < (reach[3] + 1) as f32 * CELL
}

/// Whether `area` is a real box: every number real, least below most.
fn real(area: &Area) -> bool {
    area.iter().flatten().all(|v| v.is_finite())
        && area[0][0] <= area[1][0]
        && area[0][1] <= area[1][1]
}

/// Whether two boxes meet (touching edges count).
pub fn meet(a: &Area, b: &Area) -> bool {
    a[0][0] <= b[1][0] && b[0][0] <= a[1][0] && a[0][1] <= b[1][1] && b[0][1] <= a[1][1]
}

/// The upright box in the world round `local`, a box as something
/// standing at `placed` sees it: its four corners carried into the world,
/// however it's moved, turned, grown or mirrored.
pub fn around(placed: &Transform, local: Area) -> Area {
    let [[x0, y0], [x1, y1]] = local;
    // As [`Transform::then`] places a point, its turn worked out once.
    let (sin, cos) = crate::world::turn(placed.rotation);
    let mirror = if placed.flip_x { -1.0 } else { 1.0 };
    let [px, py] = placed.position;
    let corners = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]].map(|[cx, cy]| {
        let (x, y) = (cx * mirror * placed.scale, cy * placed.scale);
        [px + x * cos - y * sin, py + x * sin + y * cos]
    });
    let fold =
        |n: usize, f: fn(f32, f32) -> f32| corners.iter().map(|c| c[n]).reduce(f).unwrap_or(0.0);
    [
        [fold(0, f32::min), fold(1, f32::min)],
        [fold(0, f32::max), fold(1, f32::max)],
    ]
}

impl Grid {
    /// Puts `id` in the grid with the box `area`, in place of what its slot
    /// held. A box that isn't real (a number that isn't) leaves it out, so
    /// it's never found. Moved within the cells it was in, only its box
    /// changes: the cells' lists aren't touched.
    pub fn set(&mut self, id: EntityId, area: Area) {
        if !real(&area) {
            self.remove(id);
            return;
        }
        // Still within the cells it was listed in: only its box changes.
        // (One that shrank stays listed in a cell or two it no longer
        // reaches until it moves out: asking checks each box, so it's
        // never wrongly found.)
        if let Some(Some((was, kept, Some(cells)))) = self.placed.get_mut(id.slot())
            && *was == id
            && within(&area, *cells)
        {
            *kept = area;
            return;
        }
        let reach = [
            cell(area[0][0]),
            cell(area[0][1]),
            cell(area[1][0]),
            cell(area[1][1]),
        ];
        if let Some(Some((was, kept, cells))) = self.placed.get_mut(id.slot())
            && *was == id
            && *cells == Some(reach)
        {
            *kept = area;
            return;
        }
        self.remove(id);
        let many = (i64::from(reach[2]) - i64::from(reach[0]) + 1)
            * (i64::from(reach[3]) - i64::from(reach[1]) + 1);
        let cells = if many > BIG {
            self.big.push(id);
            None
        } else {
            for y in reach[1]..=reach[3] {
                for x in reach[0]..=reach[2] {
                    self.cells.add(x, y, id);
                }
            }
            Some(reach)
        };
        let slot = id.slot();
        if self.placed.len() <= slot {
            self.placed.resize(slot + 1, None);
        }
        self.placed[slot] = Some((id, area, cells));
        self.count += 1;
    }

    /// Takes whatever `id`'s slot holds out of the grid.
    pub fn remove(&mut self, id: EntityId) {
        let Some((was, _, cells)) = self.placed.get_mut(id.slot()).and_then(Option::take) else {
            return;
        };
        self.count -= 1;
        let Some(reach) = cells else {
            self.big.retain(|b| *b != was);
            return;
        };
        for y in reach[1]..=reach[3] {
            for x in reach[0]..=reach[2] {
                self.cells.take(x, y, was);
            }
        }
    }

    /// Takes whatever `slot` holds out of the grid, whoever it was.
    pub(crate) fn remove_slot(&mut self, slot: usize) {
        if let Some(Some((was, _, _))) = self.placed.get(slot) {
            let was = *was;
            self.remove(was);
        }
    }

    /// Empties it.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// How many entities it holds.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// `id`'s box, if it's in the grid.
    pub fn area(&self, id: EntityId) -> Option<Area> {
        match self.placed.get(id.slot())? {
            Some((was, area, _)) if *was == id => Some(*area),
            _ => None,
        }
    }

    /// The box round every entry's box; nothing for no entries.
    pub fn bounds(&self) -> Option<Area> {
        self.placed
            .iter()
            .flatten()
            .map(|(_, area, _)| *area)
            .reduce(|a, b| {
                [
                    [a[0][0].min(b[0][0]), a[0][1].min(b[0][1])],
                    [a[1][0].max(b[1][0]), a[1][1].max(b[1][1])],
                ]
            })
    }

    /// The entities whose box meets `area`, each once, in the order of
    /// their numbers: the same on every computer, however they were added.
    pub fn find(&self, area: Area) -> Vec<EntityId> {
        let mut found = Vec::new();
        self.candidates(area, &mut found);
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The entities whose box meets `area`, added to `found` as they're
    /// come to: an entry in several cells comes more than once, and the
    /// order is the grid's own.
    pub(crate) fn candidates(&self, area: Area, found: &mut Vec<EntityId>) {
        if !real(&area) {
            return;
        }
        let reach = [
            cell(area[0][0]),
            cell(area[0][1]),
            cell(area[1][0]),
            cell(area[1][1]),
        ];
        let many = (i64::from(reach[2]) - i64::from(reach[0]) + 1)
            * (i64::from(reach[3]) - i64::from(reach[1]) + 1);
        let fits = |id: &EntityId| self.area(*id).is_some_and(|a| meet(&a, &area));
        if many as usize > self.cells.len() {
            // A question bigger than the world: the cells there are, not
            // every cell it covers.
            self.cells.each_within(reach, |list| {
                found.extend(list.iter().filter(|id| fits(id)))
            });
        } else {
            for y in reach[1]..=reach[3] {
                for x in reach[0]..=reach[2] {
                    if let Some(list) = self.cells.get(x, y) {
                        found.extend(list.iter().filter(|id| fits(id)));
                    }
                }
            }
        }
        found.extend(self.big.iter().filter(|id| fits(id)));
    }
}

/// No slot.
const NONE: u32 = u32::MAX;

/// A branch reaching further than this from its root, in units, is split:
/// its root kept alone, each child the root of an entry of its own. So a
/// parent holding a whole level's things never makes every look at the
/// grid work out everything under it.
const SPLIT: f32 = 2.0 * CELL;

/// A branch of more parts than this is split too, however close together
/// they are: a question that meets a branch checks each of its parts, so
/// none checks more than this many for one entry.
const MOST: u32 = 128;

/// How a slot was marked: moved only (its place, as set), or changed in
/// any way.
const MOVED: u8 = 1;
const CHANGED: u8 = 2;

/// A grid kept current with a world, holding branches, not single
/// entities (the transform study's method 5): an entry is an entity and
/// everything under it, its box round the furthest any part of it could
/// reach, however its parts turn. So a branch moving as one is one entry
/// moving, and a part turning inside it touches nothing at all.
///
/// The world marks each slot that changed: moved only
/// ([`crate::world::World::place_mut`]), or changed in any way. At the
/// next question, [`Kept::update`] measures again only the branches with a
/// part that changed, and boxes again those that moved, touching the
/// grid's cells only when a box leaves the cells it was in. Asking
/// ([`Kept::find`]) works out the places of the parts of each branch whose
/// box meets the question, and checks each, so the answer is exact.
///
/// Copying a world doesn't copy its grids: the copy's are made whole the
/// first time they're asked.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    pub(crate) grid: Grid,
    /// Slots marked since the last update, each once, with how.
    waiting: Vec<u32>,
    marked: Vec<u8>,
    /// What the boxes were worked out with, from whoever asks; none until
    /// the grid is first made.
    stamp: Option<u64>,
    /// Each slot's entry: the slot of its branch's root (itself for a
    /// root), or none.
    entry_of: Vec<u32>,
    /// Each slot's own reach: how far its box goes from its place, at its
    /// own size; below 0 for nothing seen, not a number until measured.
    own: Vec<f32>,
    /// Each root's reach, in its own units: how far any part of its branch
    /// could reach from its place; below 0 for nothing seen.
    reach: Vec<f32>,
    /// Each root's branches inside it that are entries of their own.
    subs: Vec<Vec<u32>>,
    /// Which update each slot was last measured in, and last boxed in or
    /// looked at by a question (each counts once a time).
    measured_at: Vec<u64>,
    boxed_at: Vec<u64>,
    done: u64,
    /// Each part's offset length and size as last measured: a part moved
    /// with neither changed only turned, which never changes its branch's
    /// reach.
    shape: Vec<[f32; 2]>,
    /// Each part's box as last worked out, with the place it stood at: used
    /// again while it hasn't changed and stands there still (a tile map's
    /// box walks its chunks, too dear to work out for every question).
    boxes: Vec<Option<(Transform, Option<Area>)>>,
    /// Each root with nothing under it, as last boxed: its box in the grid
    /// is exactly its own, so a question it meets finds it with no look at
    /// the world.
    leaf: Vec<bool>,
    /// Lists kept between calls, so a branch moved doesn't make new ones.
    slots_going: Vec<usize>,
    roots_found: Vec<EntityId>,
    /// The list [`Kept::parts_near`] fills, handed back after (see
    /// [`Kept::give_back`]) so asking never makes a new one.
    parts_found: Vec<(EntityId, Transform)>,
    parts: Vec<Part>,
    chain: Vec<Transform>,
    /// Each root's place in the world as last boxed: where a question
    /// starts placing its parts, and where an entry inside it starts
    /// working out its own place, with no walk up through the world.
    placed: Vec<Option<Transform>>,
}

/// A part of a branch being measured, in the order parents come before
/// their children.
#[derive(Debug, Clone, Copy)]
struct Part {
    id: EntityId,
    /// Where its parent is in the list (none for the branch's root).
    up: u32,
    /// An entry of its own already: noted, not measured.
    entry: bool,
    /// How far it and everything under it in the branch could reach, in
    /// its own units; below 0 for nothing seen.
    reach: f32,
    /// How many parts it and those under it are.
    many: u32,
    /// Its own reach, its offset's length and its size.
    own: f32,
    length: f32,
    size: f32,
}

impl Clone for Kept {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// How far `area`, measured standing still, can reach from its place
/// however the thing it belongs to turns: the distance to its middle, then
/// half its diagonal. That holds for a box that turns whole (a sprite) and
/// for one that stays upright while its middle turns with it (a collider's
/// box), which a box's furthest corner alone wouldn't.
fn furthest(area: &Area) -> f32 {
    let [[x0, y0], [x1, y1]] = *area;
    let middle = ((x0 + x1) / 2.0).hypot((y0 + y1) / 2.0);
    middle + ((x1 - x0) / 2.0).hypot((y1 - y0) / 2.0)
}

impl Kept {
    /// Marks the entity in `slot` as changed in any way.
    pub(crate) fn mark(&mut self, slot: usize) {
        self.mark_as(slot, CHANGED);
    }

    /// Marks the entity in `slot` as moved only: its place as set, not
    /// what it is.
    pub(crate) fn mark_moved(&mut self, slot: usize) {
        self.mark_as(slot, MOVED);
    }

    fn mark_as(&mut self, slot: usize, how: u8) {
        if self.stamp.is_none() {
            return;
        }
        if self.marked.len() <= slot {
            self.marked.resize(slot + 1, 0);
        }
        if self.marked[slot] == 0 {
            self.waiting.push(slot as u32);
        }
        self.marked[slot] = self.marked[slot].max(how);
    }

    /// Makes room for `slot` in the lists by slot.
    fn room(&mut self, slot: usize) {
        if self.entry_of.len() <= slot {
            let n = slot + 1;
            self.entry_of.resize(n, NONE);
            self.own.resize(n, f32::NAN);
            self.reach.resize(n, -1.0);
            self.subs.resize(n, Vec::new());
            self.measured_at.resize(n, 0);
            self.boxed_at.resize(n, 0);
            self.leaf.resize(n, false);
            self.placed.resize(n, None);
            self.shape.resize(n, [f32::NAN; 2]);
            self.boxes.resize(n, None);
        }
    }

    /// Brings the grid up to date with `world`: the branches with a part
    /// changed measured again, those moved boxed again, each box from what
    /// `area_of` gives (none for one not seen). A `stamp` other than last
    /// time's means the boxes are worked out differently now (a picture
    /// loaded, say), so every branch is measured again.
    pub(crate) fn update(
        &mut self,
        world: &World,
        stamp: u64,
        mut area_of: impl FnMut(EntityId, &Entity, &Transform) -> Option<Area>,
    ) {
        self.done += 1;
        if self.stamp != Some(stamp) {
            let done = self.done;
            *self = Self {
                stamp: Some(stamp),
                done,
                ..Self::default()
            };
            for (id, entity) in world.iter() {
                if entity.parent().is_none_or(|up| world.get(up).is_none()) {
                    let slot = id.slot();
                    self.room(slot);
                    self.entry_of[slot] = slot as u32;
                    self.measure(world, slot, &mut area_of);
                    self.rebox(world, slot, &mut area_of);
                }
            }
            return;
        }
        let mut measure: Vec<usize> = Vec::new();
        let mut rebox: Vec<usize> = Vec::new();
        for slot in std::mem::take(&mut self.waiting) {
            let slot = slot as usize;
            let how = std::mem::take(&mut self.marked[slot]);
            self.room(slot);
            let Some(id) = world.at_slot(slot) else {
                // Removed: an entry it was the root of goes.
                if self.entry_of[slot] == slot as u32 {
                    self.grid.remove_slot(slot);
                }
                self.entry_of[slot] = NONE;
                self.own[slot] = f32::NAN;
                self.subs[slot].clear();
                self.boxes[slot] = None;
                self.leaf[slot] = false;
                self.placed[slot] = None;
                self.reach[slot] = -1.0;
                self.shape[slot] = [0.0, 0.0];
                continue;
            };
            if how == CHANGED {
                self.own[slot] = f32::NAN;
                self.boxes[slot] = None;
            }
            let entry = self.entry_of[slot];
            if how == MOVED
                && entry != slot as u32
                && self.subs.get(entry as usize).is_some_and(Vec::is_empty)
            {
                // A part that only turned leaves its branch's reach as it
                // was, and its root where it was: nothing to do. (Not when
                // the branch has entries of their own inside it: turning
                // the part may carry one of them.)
                // Its place alone, from the packed list: its record isn't
                // touched.
                if let Some(local) = world.places.get(slot)
                    && self.shape[slot] == [local.position[0].hypot(local.position[1]), local.scale]
                {
                    continue;
                }
            }
            if self.entry_of[slot] == slot as u32
                && self.subs[slot].is_empty()
                && (how == MOVED || world.link(slot).is_some_and(|link| !link.parent_of))
            {
                // A root that only moved, with no entries inside it, or one
                // with nothing under it at all (boxed exactly, so nothing to
                // measure): boxed again where it stands, at once.
                self.box_one(world, id, slot, &mut area_of);
                continue;
            }
            let entry = self.entry_for(world, id);
            if how == MOVED && entry == slot {
                rebox.push(entry);
            } else {
                measure.push(entry);
            }
        }
        for entry in measure {
            if self.entry_of[entry] == entry as u32 && self.measured_at[entry] != self.done {
                self.measure(world, entry, &mut area_of);
                rebox.push(entry);
            }
        }
        for entry in rebox {
            self.rebox(world, entry, &mut area_of);
        }
    }

    /// The root of the branch `id` is in: the nearest of it and the
    /// entities above it that's a root. One with no parent is always a
    /// root, made one if it wasn't.
    fn entry_for(&mut self, world: &World, id: EntityId) -> usize {
        let mut at = id;
        loop {
            let slot = at.slot();
            self.room(slot);
            if self.entry_of[slot] == slot as u32 {
                return slot;
            }
            match world.get(at).and_then(Entity::parent) {
                Some(up) if world.get(up).is_some() => at = up,
                _ => {
                    self.entry_of[slot] = slot as u32;
                    return slot;
                }
            }
        }
    }

    /// A part's own reach: how far its box goes from its place, standing
    /// still at its own size, worked out once until it changes.
    fn own_of(
        &mut self,
        id: EntityId,
        entity: &Entity,
        area_of: &mut impl FnMut(EntityId, &Entity, &Transform) -> Option<Area>,
    ) -> f32 {
        let slot = id.slot();
        if self.own[slot].is_nan() {
            self.own[slot] = match area_of(id, entity, &Transform::default()) {
                Some(area) if real(&area) => furthest(&area),
                _ => -1.0,
            };
        }
        self.own[slot]
    }

    /// Measures the branch rooted at `root` again: how far any of its parts
    /// could reach from its place, however they turn (each part's offset
    /// length, then its own reach, at its size, never less than 1, so a box
    /// that keeps its size counts too), worked out from the bottom up in
    /// one walk. Parts that are entries of their own are noted, not
    /// measured. A branch reaching too far, or of too many parts, is split:
    /// its root kept alone, each of its children an entry, split in turn
    /// the same way. No part is walked more than once, however deep.
    fn measure(
        &mut self,
        world: &World,
        root: usize,
        area_of: &mut impl FnMut(EntityId, &Entity, &Transform) -> Option<Area>,
    ) {
        let Some(root_id) = world.at_slot(root) else {
            return;
        };
        let Some(root_entity) = world.get(root_id) else {
            return;
        };
        self.measured_at[root] = self.done;
        // Measured again, it's boxed again, even if a quick move boxed it
        // already this time with the reach it had.
        self.boxed_at[root] = 0;
        self.subs[root].clear();
        if root_entity.children().is_empty() {
            // Nothing under it: it's boxed exactly, so no reach is needed.
            return;
        }
        let mut parts = std::mem::take(&mut self.parts);
        parts.clear();
        let own = self.own_of(root_id, root_entity, area_of);
        parts.push(Part {
            id: root_id,
            up: NONE,
            entry: false,
            reach: own,
            many: 1,
            own,
            length: 0.0,
            size: 1.0,
        });
        // Parents before children.
        let mut at = 0;
        while at < parts.len() {
            let part = parts[at];
            if !part.entry
                && let Some(entity) = world.get(part.id)
            {
                for child in entity.children() {
                    let (Some(below), Some(local)) = (world.get(*child), world.local(*child))
                    else {
                        continue;
                    };
                    let slot = child.slot();
                    self.room(slot);
                    if self.entry_of[slot] == slot as u32 {
                        parts.push(Part {
                            id: *child,
                            up: at as u32,
                            entry: true,
                            reach: -1.0,
                            many: 0,
                            own: -1.0,
                            length: 0.0,
                            size: 1.0,
                        });
                        continue;
                    }
                    let length = local.position[0].hypot(local.position[1]);
                    self.shape[slot] = [length, local.scale];
                    let own = self.own_of(*child, below, area_of);
                    parts.push(Part {
                        id: *child,
                        up: at as u32,
                        entry: false,
                        reach: own,
                        many: 1,
                        own,
                        length,
                        size: local.scale.abs().max(1.0),
                    });
                }
            }
            at += 1;
        }
        // Children before parents: each part's reach and count carried up.
        for at in (1..parts.len()).rev() {
            let part = parts[at];
            let up = &mut parts[part.up as usize];
            up.many += part.many;
            if part.reach >= 0.0 {
                up.reach = up.reach.max(part.length + part.size * part.reach);
            }
        }
        // Parents before children again: each part given its entry, and
        // each entry that reaches too far or holds too many split.
        let splits = |part: &Part| part.reach > SPLIT || part.many > MOST;
        let mut entry_at = vec![root as u32; parts.len()];
        let mut split = vec![false; parts.len()];
        split[0] = splits(&parts[0]);
        self.reach[root] = if split[0] {
            parts[0].own
        } else {
            parts[0].reach
        };
        for at in 1..parts.len() {
            let part = parts[at];
            let slot = part.id.slot();
            let up = part.up as usize;
            let entry = entry_at[up] as usize;
            if part.entry {
                self.subs[entry].push(slot as u32);
                continue;
            }
            if split[up] {
                self.entry_of[slot] = slot as u32;
                self.measured_at[slot] = self.done;
                self.boxed_at[slot] = 0;
                self.subs[slot].clear();
                self.subs[entry].push(slot as u32);
                split[at] = splits(&part) && part.many > 1;
                self.reach[slot] = if split[at] { part.own } else { part.reach };
                entry_at[at] = slot as u32;
            } else {
                self.entry_of[slot] = entry as u32;
                entry_at[at] = entry as u32;
            }
        }
        self.parts = parts;
    }

    /// Where the entity `id` stands in the world, as
    /// [`World::world_transform`] gives it, bit for bit: worked out from
    /// the root at the top down, starting from the nearest entry above it
    /// already boxed this time, so a deep chain is never walked again for
    /// each of its entries.
    fn placed_of(&mut self, world: &World, id: EntityId) -> Option<Transform> {
        if !world.lives(id) {
            return None;
        }
        let mut chain = std::mem::take(&mut self.chain);
        chain.clear();
        let mut top = None;
        let mut slot = id.slot();
        loop {
            if slot != id.slot()
                && self.entry_of.get(slot) == Some(&(slot as u32))
                && self.boxed_at.get(slot) == Some(&self.done)
                && let Some(placed) = self.placed[slot]
            {
                top = Some(placed);
                break;
            }
            chain.push(world.places[slot]);
            match world.link(slot) {
                Some(link) if link.up != NO_SLOT && world.link(link.up as usize).is_some() => {
                    slot = link.up as usize;
                }
                _ => break,
            }
        }
        let mut placed = match top {
            Some(placed) => placed,
            None => chain.pop()?,
        };
        for local in chain.iter().rev() {
            placed = placed.then(local);
        }
        self.chain = chain;
        Some(placed)
    }

    /// Boxes the branch rooted at `root` again where it stands, and the
    /// branches inside it that are entries of their own: the grid's cells
    /// are touched only for one that left the cells it was in.
    fn rebox(
        &mut self,
        world: &World,
        root: usize,
        area_of: &mut impl FnMut(EntityId, &Entity, &Transform) -> Option<Area>,
    ) {
        let mut going = std::mem::take(&mut self.slots_going);
        going.clear();
        going.push(root);
        while let Some(slot) = going.pop() {
            if self.boxed_at.get(slot) == Some(&self.done) {
                continue;
            }
            let Some(id) = world.at_slot(slot) else {
                continue;
            };
            if self.entry_of.get(slot) != Some(&(slot as u32)) {
                continue;
            }
            self.box_one(world, id, slot, area_of);
            going.extend(self.subs[slot].iter().map(|s| *s as usize));
        }
        self.slots_going = going;
    }

    /// Boxes the root `id`, in `slot`, again where it stands. One with no
    /// parts under it (most things) is boxed exactly, as `area_of` gives,
    /// and the box is kept for asking; a branch, by its reach round its
    /// place, at its size if it's grown.
    fn box_one(
        &mut self,
        world: &World,
        id: EntityId,
        slot: usize,
        area_of: &mut impl FnMut(EntityId, &Entity, &Transform) -> Option<Area>,
    ) {
        self.leaf[slot] = false;
        self.placed[slot] = None;
        let link = match world.link(slot) {
            Some(link) if world.lives(id) => link,
            _ => {
                self.boxed_at[slot] = self.done;
                self.grid.remove(id);
                return;
            }
        };
        let placed = if link.up == NO_SLOT {
            world.places.get(slot).copied()
        } else {
            self.placed_of(world, id)
        };
        self.boxed_at[slot] = self.done;
        let Some(placed) = placed else {
            self.grid.remove(id);
            return;
        };
        self.placed[slot] = Some(placed);
        if !link.parent_of {
            // Its record is read only here, for its box.
            let seen = world
                .get(id)
                .and_then(|entity| area_of(id, entity, &placed));
            self.boxes[slot] = Some((placed, seen));
            self.leaf[slot] = true;
            match seen {
                Some(area) => self.grid.set(id, area),
                None => self.grid.remove(id),
            }
            return;
        }
        let reach = self.reach[slot];
        if reach >= 0.0 {
            let r = reach * placed.scale.abs().max(1.0);
            let [x, y] = placed.position;
            self.grid.set(id, [[x - r, y - r], [x + r, y + r]]);
        } else {
            self.grid.remove(id);
        }
    }

    /// Every part of each branch whose box meets `area`, with where it
    /// stands in the world, in the order of their numbers: for a question
    /// that checks each part exactly itself (what blocks), so no box is
    /// worked out twice.
    pub(crate) fn parts_near(&mut self, world: &World, area: Area) -> Vec<(EntityId, Transform)> {
        let mut roots = std::mem::take(&mut self.roots_found);
        roots.clear();
        self.grid.candidates(area, &mut roots);
        self.done += 1;
        let mut found = std::mem::take(&mut self.parts_found);
        found.clear();
        for &root in &roots {
            let slot = root.slot();
            self.room(slot);
            if self.boxed_at[slot] == self.done {
                continue;
            }
            self.boxed_at[slot] = self.done;
            if self.leaf[slot]
                && let Some((placed, _)) = self.boxes[slot]
            {
                found.push((root, placed));
                continue;
            }
            let Some(placed) = self.placed[slot].or_else(|| world.world_transform(root)) else {
                continue;
            };
            let start = found.len();
            found.push((root, placed));
            let mut at = start;
            while at < found.len() {
                let (id, placed) = found[at];
                at += 1;
                let Some(entity) = world.get(id) else {
                    continue;
                };
                for child in entity.children() {
                    let slot = child.slot();
                    if self.entry_of.get(slot) == Some(&(slot as u32)) {
                        continue;
                    }
                    if let Some(part) = world.local(*child) {
                        found.push((*child, placed.then(&part)));
                    }
                }
            }
        }
        self.roots_found = roots;
        found.sort_unstable_by_key(|(id, _)| id.slot());
        found
    }

    /// As [`Kept::parts_near`], each part handed to `each` as it's found,
    /// in no particular order: for a question asked many times a tick
    /// whose answers are put in order once at the end (what's in each
    /// zone), so nothing is sorted or made for each.
    pub(crate) fn each_near(
        &mut self,
        world: &World,
        area: Area,
        mut each: impl FnMut(EntityId, &Transform),
    ) {
        let mut found = std::mem::take(&mut self.parts_found);
        found.clear();
        let mut roots = std::mem::take(&mut self.roots_found);
        roots.clear();
        self.grid.candidates(area, &mut roots);
        self.done += 1;
        for &root in &roots {
            let slot = root.slot();
            self.room(slot);
            if self.boxed_at[slot] == self.done {
                continue;
            }
            self.boxed_at[slot] = self.done;
            if self.leaf[slot]
                && let Some((placed, _)) = &self.boxes[slot]
            {
                each(root, placed);
                continue;
            }
            let Some(placed) = self.placed[slot].or_else(|| world.world_transform(root)) else {
                continue;
            };
            found.clear();
            found.push((root, placed));
            let mut at = 0;
            while at < found.len() {
                let (id, placed) = found[at];
                at += 1;
                each(id, &placed);
                let Some(entity) = world.get(id) else {
                    continue;
                };
                for child in entity.children() {
                    let slot = child.slot();
                    if self.entry_of.get(slot) == Some(&(slot as u32)) {
                        continue;
                    }
                    if let Some(part) = world.local(*child) {
                        found.push((*child, placed.then(&part)));
                    }
                }
            }
        }
        self.roots_found = roots;
        self.parts_found = found;
    }

    /// Takes back the list [`Kept::parts_near`] gave, to fill next time.
    pub(crate) fn give_back(&mut self, parts: Vec<(EntityId, Transform)>) {
        self.parts_found = parts;
    }

    /// The entities whose box, from `area_of` as each stands in the world,
    /// meets `area`, in the order of their numbers: each branch whose box
    /// meets it has its parts placed from its root down and checked.
    pub(crate) fn find(
        &mut self,
        world: &World,
        area: Area,
        mut area_of: impl FnMut(EntityId, &Entity, &Transform) -> Option<Area>,
    ) -> Vec<EntityId> {
        let mut roots = std::mem::take(&mut self.roots_found);
        roots.clear();
        self.grid.candidates(area, &mut roots);
        self.done += 1;
        let mut found = Vec::new();
        let mut going = Vec::new();
        for &root in &roots {
            // An entry in several cells comes more than once: looked at once.
            let slot = root.slot();
            self.room(slot);
            if self.boxed_at[slot] == self.done {
                continue;
            }
            self.boxed_at[slot] = self.done;
            if self.leaf[slot] {
                // Its box in the grid is its own, and met the question.
                found.push(root);
                continue;
            }
            let Some(placed) = self.placed[slot].or_else(|| world.world_transform(root)) else {
                continue;
            };
            going.push((root, placed));
            while let Some((id, placed)) = going.pop() {
                let Some(entity) = world.get(id) else {
                    continue;
                };
                let slot = id.slot();
                self.room(slot);
                let seen = match &self.boxes[slot] {
                    Some((at, seen)) if *at == placed => *seen,
                    _ => {
                        let seen = area_of(id, entity, &placed);
                        self.boxes[slot] = Some((placed, seen));
                        seen
                    }
                };
                if seen.is_some_and(|a| meet(&a, &area)) {
                    found.push(id);
                }
                for child in entity.children() {
                    let slot = child.slot();
                    if self.entry_of.get(slot) == Some(&(slot as u32)) {
                        continue;
                    }
                    if let Some(part) = world.local(*child) {
                        going.push((*child, placed.then(&part)));
                    }
                }
            }
        }
        self.roots_found = roots;
        // In the order of their numbers: a live entity's slot is its own,
        // so the slot alone gives that order, one number to compare.
        found.sort_unstable_by_key(EntityId::slot);
        found
    }
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
