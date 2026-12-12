//! The transform study (2026-12-11): ways of keeping where everything is
//! after things move, timed against how the engine does it today, to find
//! one 100 times faster. Test-only: nothing here is the engine's yet.
//!
//! Each tick of a case moves what moves, then asks what's in the camera's
//! view, as the editor does every frame. The answer must be the same as
//! today's, entity for entity; each method is checked against it.
//!
//! Run: `cargo test --release -p game transform_study -- --ignored --nocapture --test-threads 1`.

use crate::grid::{Area, Grid, around};
use crate::speed_test::{BOX, Level, Moves, VIEW, box_of, level, step};
use crate::world::{EntityId, Transform, World};
use std::hint::black_box;
use std::time::Instant;

/// A way of keeping where everything is: moved each tick, then asked
/// what's in view.
trait Method {
    fn name(&self) -> &'static str;
    /// Moves what moves, one tick's worth.
    fn tick(&mut self, moving: &[(EntityId, Moves)], tick: u32);
    /// What's in `view`, sorted.
    fn in_view(&mut self, view: Area) -> Vec<EntityId>;
}

/// The engine's own way, as it is now: the world's own entities,
/// `place_mut` marking each that moves, and the world's kept grid (since
/// the speed update, branches with their reach, method 5's way). Before
/// the speed update this was 0.69, 1.16, 0.16 and 2.75 ms (docs/scale.md).
struct Today {
    world: World,
}

impl Method for Today {
    fn name(&self) -> &'static str {
        "the engine now"
    }

    fn tick(&mut self, moving: &[(EntityId, Moves)], tick: u32) {
        let d = step(tick);
        for (id, how) in moving {
            if let Some(local) = self.world.place_mut(*id) {
                match how {
                    Moves::Slides => local.position[0] += d,
                    Moves::Turns => local.rotation += d,
                }
            }
        }
    }

    fn in_view(&mut self, view: Area) -> Vec<EntityId> {
        self.world.seen_in(view, 1, box_of)
    }
}

/// The entities of a world as plain lists by slot: each one's parent,
/// children, place as set, and ID.
struct Lists {
    ids: Vec<EntityId>,
    there: Vec<bool>,
    parent: Vec<Option<u32>>,
    children: Vec<Vec<u32>>,
    local: Vec<Transform>,
}

fn lists(world: &World) -> Lists {
    let count = world.iter().map(|(id, _)| id.slot() + 1).max().unwrap_or(0);
    let mut out = Lists {
        ids: vec![EntityId::from_bits(0); count],
        there: vec![false; count],
        parent: vec![None; count],
        children: vec![Vec::new(); count],
        local: vec![Transform::default(); count],
    };
    for (id, local, e) in world.iter_placed() {
        let at = id.slot();
        out.ids[at] = id;
        out.there[at] = true;
        out.local[at] = *local;
        out.parent[at] = e.parent().map(|p| p.slot() as u32);
        out.children[at] = e.children().iter().map(|c| c.slot() as u32).collect();
    }
    out
}

/// Your tree with dirty flags: each entity's place in the world kept, a
/// move marking the entity, and the marked ones' branches worked out again
/// from their parents' kept places (no walk to the root), then placed in
/// the grid.
struct Tree {
    lists: Lists,
    world: Vec<Transform>,
    dirty: Vec<u32>,
    marked: Vec<bool>,
    grid: Grid,
}

impl Tree {
    fn new(world: &World) -> Self {
        let lists = lists(world);
        let mut tree = Self {
            world: vec![Transform::default(); lists.ids.len()],
            marked: vec![false; lists.ids.len()],
            dirty: Vec::new(),
            grid: Grid::default(),
            lists,
        };
        for at in 0..tree.lists.ids.len() {
            if tree.lists.there[at] && tree.lists.parent[at].is_none() {
                tree.redo(at as u32);
            }
        }
        tree
    }

    fn redo(&mut self, at: u32) {
        let i = at as usize;
        self.world[i] = match self.lists.parent[i] {
            Some(p) => self.world[p as usize].then(&self.lists.local[i]),
            None => self.lists.local[i],
        };
        self.grid
            .set(self.lists.ids[i], around(&self.world[i], BOX));
        for c in 0..self.lists.children[i].len() {
            let child = self.lists.children[i][c];
            self.redo(child);
        }
    }

    fn mark(&mut self, at: usize) {
        if !self.marked[at] {
            self.marked[at] = true;
            self.dirty.push(at as u32);
        }
    }
}

impl Method for Tree {
    fn name(&self) -> &'static str {
        "1. tree with dirty flags"
    }

    fn tick(&mut self, moving: &[(EntityId, Moves)], tick: u32) {
        let d = step(tick);
        for (id, how) in moving {
            let at = id.slot();
            match how {
                Moves::Slides => self.lists.local[at].position[0] += d,
                Moves::Turns => self.lists.local[at].rotation += d,
            }
            self.mark(at);
        }
    }

    fn in_view(&mut self, view: Area) -> Vec<EntityId> {
        // A marked entity under another marked one is redone with it.
        let dirty = std::mem::take(&mut self.dirty);
        for &at in &dirty {
            let mut up = self.lists.parent[at as usize];
            let mut covered = false;
            while let Some(p) = up {
                if self.marked[p as usize] {
                    covered = true;
                    break;
                }
                up = self.lists.parent[p as usize];
            }
            if !covered {
                self.redo(at);
            }
        }
        for at in dirty {
            self.marked[at as usize] = false;
        }
        self.grid.find(view)
    }
}

/// Worked out only when read: each entity keeps its place in the world
/// and the version of its parent it was worked out from; a move bumps the
/// entity's version. The grid still needs each moved one's branch, so
/// reading walks down from each moved entity, each read checking upward.
struct Lazy {
    lists: Lists,
    world: Vec<Transform>,
    version: Vec<u32>,
    from: Vec<u32>,
    moved: Vec<u32>,
    grid: Grid,
}

impl Lazy {
    fn new(world: &World) -> Self {
        let lists = lists(world);
        let count = lists.ids.len();
        let mut lazy = Self {
            world: vec![Transform::default(); count],
            version: vec![1; count],
            from: vec![0; count],
            moved: Vec::new(),
            grid: Grid::default(),
            lists,
        };
        for at in 0..count {
            if !lazy.lists.there[at] {
                continue;
            }
            let placed = lazy.read(at);
            lazy.grid.set(lazy.lists.ids[at], around(&placed, BOX));
        }
        lazy
    }

    /// Its place in the world, worked out again only if it or a parent
    /// changed since.
    fn read(&mut self, at: usize) -> Transform {
        match self.lists.parent[at] {
            None => {
                if self.from[at] != self.version[at] {
                    self.world[at] = self.lists.local[at];
                    self.from[at] = self.version[at];
                }
            }
            Some(p) => {
                let up = self.read(p as usize);
                // Its own version and its parent's together.
                let now = self.version[at]
                    .wrapping_mul(31)
                    .wrapping_add(self.from[p as usize]);
                if self.from[at] != now {
                    self.world[at] = up.then(&self.lists.local[at]);
                    self.from[at] = now;
                }
            }
        }
        self.world[at]
    }

    fn place_branch(&mut self, at: usize) {
        let placed = self.read(at);
        self.grid.set(self.lists.ids[at], around(&placed, BOX));
        for c in 0..self.lists.children[at].len() {
            let child = self.lists.children[at][c] as usize;
            self.place_branch(child);
        }
    }
}

impl Method for Lazy {
    fn name(&self) -> &'static str {
        "2. worked out when read"
    }

    fn tick(&mut self, moving: &[(EntityId, Moves)], tick: u32) {
        let d = step(tick);
        for (id, how) in moving {
            let at = id.slot();
            match how {
                Moves::Slides => self.lists.local[at].position[0] += d,
                Moves::Turns => self.lists.local[at].rotation += d,
            }
            self.version[at] = self.version[at].wrapping_add(1);
            self.moved.push(at as u32);
        }
    }

    fn in_view(&mut self, view: Area) -> Vec<EntityId> {
        for at in std::mem::take(&mut self.moved) {
            self.place_branch(at as usize);
        }
        self.grid.find(view)
    }
}

/// A place as a matrix: x' = a·x + c·y + tx, y' = b·x + d·y + ty. Turned,
/// sized and mirrored at once, so combining two needs no sines.
#[derive(Clone, Copy, Default)]
struct Affine {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    tx: f32,
    ty: f32,
}

impl Affine {
    fn of(t: &Transform) -> Self {
        let (sin, cos) = t.rotation.sin_cos();
        let mirror = if t.flip_x { -1.0 } else { 1.0 };
        Self {
            a: cos * t.scale * mirror,
            b: sin * t.scale * mirror,
            c: -sin * t.scale,
            d: cos * t.scale,
            tx: t.position[0],
            ty: t.position[1],
        }
    }

    fn then(&self, child: &Affine) -> Affine {
        Affine {
            a: self.a * child.a + self.c * child.b,
            b: self.b * child.a + self.d * child.b,
            c: self.a * child.c + self.c * child.d,
            d: self.b * child.c + self.d * child.d,
            tx: self.a * child.tx + self.c * child.ty + self.tx,
            ty: self.b * child.tx + self.d * child.ty + self.ty,
        }
    }

    /// The box round a box `local` placed so: its middle moved, its
    /// half-sizes spread by the matrix's sizes. No corners turned.
    fn around(&self, local: Area) -> Area {
        let (mx, my) = (
            (local[0][0] + local[1][0]) / 2.0,
            (local[0][1] + local[1][1]) / 2.0,
        );
        let (hx, hy) = (
            (local[1][0] - local[0][0]) / 2.0,
            (local[1][1] - local[0][1]) / 2.0,
        );
        let cx = self.a * mx + self.c * my + self.tx;
        let cy = self.b * mx + self.d * my + self.ty;
        let ex = self.a.abs() * hx + self.c.abs() * hy;
        let ey = self.b.abs() * hx + self.d.abs() * hy;
        [[cx - ex, cy - ey], [cx + ex, cy + ey]]
    }
}

/// The tree laid flat: every entity in one list, each parent before its
/// children and each branch together, so a moved entity's branch is one
/// run of the list worked out in order. Places are matrices.
struct Flat {
    ids: Vec<EntityId>,
    /// Each one's place in the list, by slot.
    order: Vec<u32>,
    parent: Vec<u32>,
    /// Where each one's branch ends in the list.
    end: Vec<u32>,
    local: Vec<Transform>,
    local_m: Vec<Affine>,
    world: Vec<Affine>,
    moved: Vec<u32>,
    grid: Grid,
}

const NONE: u32 = u32::MAX;

impl Flat {
    fn new(world: &World) -> Self {
        let lists = lists(world);
        let count = lists.ids.len();
        let mut flat = Self {
            ids: Vec::with_capacity(count),
            order: vec![NONE; count],
            parent: Vec::with_capacity(count),
            end: Vec::with_capacity(count),
            local: Vec::with_capacity(count),
            local_m: Vec::with_capacity(count),
            world: Vec::with_capacity(count),
            moved: Vec::new(),
            grid: Grid::default(),
        };
        fn lay(flat: &mut Flat, lists: &Lists, at: usize, parent: u32) {
            let me = flat.ids.len() as u32;
            flat.order[at] = me;
            flat.ids.push(lists.ids[at]);
            flat.parent.push(parent);
            flat.end.push(me);
            flat.local.push(lists.local[at]);
            flat.local_m.push(Affine::of(&lists.local[at]));
            flat.world.push(Affine::default());
            for &child in &lists.children[at] {
                lay(flat, lists, child as usize, me);
            }
            flat.end[me as usize] = flat.ids.len() as u32;
        }
        for at in 0..count {
            if lists.there[at] && lists.parent[at].is_none() {
                lay(&mut flat, &lists, at, NONE);
            }
        }
        flat.redo(0, flat.ids.len() as u32);
        flat
    }

    fn redo(&mut self, from: u32, to: u32) {
        for i in from as usize..to as usize {
            let p = self.parent[i];
            self.world[i] = if p == NONE {
                self.local_m[i]
            } else {
                self.world[p as usize].then(&self.local_m[i])
            };
            self.grid.set(self.ids[i], self.world[i].around(BOX));
        }
    }
}

impl Method for Flat {
    fn name(&self) -> &'static str {
        "3. tree laid flat, matrices"
    }

    fn tick(&mut self, moving: &[(EntityId, Moves)], tick: u32) {
        let d = step(tick);
        for (id, how) in moving {
            let i = self.order[id.slot()] as usize;
            match how {
                Moves::Slides => self.local[i].position[0] += d,
                Moves::Turns => self.local[i].rotation += d,
            }
            self.local_m[i] = Affine::of(&self.local[i]);
            self.moved.push(i as u32);
        }
    }

    fn in_view(&mut self, view: Area) -> Vec<EntityId> {
        let mut moved = std::mem::take(&mut self.moved);
        moved.sort_unstable();
        // Each run once: a moved one inside a run already redone is in it.
        let mut done_to = 0;
        for i in moved {
            if i < done_to {
                continue;
            }
            let end = self.end[i as usize];
            self.redo(i, end);
            done_to = end;
        }
        self.grid.find(view)
    }
}

/// Round two: the tree laid flat, with one box per branch (a top-level
/// entity and everything under it) in a grid of plain lists. A branch's
/// box holds every part in any turn: the furthest any part reaches from
/// the root, worked out once. A move that leaves a branch in the same
/// cells only rewrites its box. Parts are worked out only when their
/// branch is in view, and checked one by one there, so what's found is
/// exactly what today finds.
struct Branches {
    flat: Flat,
    /// Each branch by its root's place in the flat list: its reach.
    reach: Vec<f32>,
    /// The top-level entities' places in the flat list.
    roots: Vec<u32>,
    /// Each root's branch number, by flat place.
    branch_of: Vec<u32>,
    /// Each branch's box now, and the cells it's in.
    boxes: Vec<Area>,
    cells_of: Vec<[i32; 4]>,
    grid: Cells,
    stamp: Vec<u32>,
    now: u32,
    moved: Vec<u32>,
}

/// A grid of plain lists: each cell a bucket chosen by its place, many
/// cells to a bucket, a branch in each bucket its box meets. Buckets
/// sharing a cell's bucket are told apart by the boxes kept beside.
struct Cells {
    buckets: Vec<Vec<u32>>,
}

const BUCKETS: usize = 1 << 16;
const SIDE: f32 = crate::grid::CELL;

fn bucket(x: i32, y: i32) -> usize {
    ((x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) as u32 as usize) & (BUCKETS - 1)
}

fn cells(area: &Area) -> [i32; 4] {
    [
        (area[0][0] / SIDE).floor() as i32,
        (area[0][1] / SIDE).floor() as i32,
        (area[1][0] / SIDE).floor() as i32,
        (area[1][1] / SIDE).floor() as i32,
    ]
}

impl Cells {
    fn put(&mut self, branch: u32, reach: [i32; 4]) {
        for x in reach[0]..=reach[2] {
            for y in reach[1]..=reach[3] {
                let list = &mut self.buckets[bucket(x, y)];
                if !list.contains(&branch) {
                    list.push(branch);
                }
            }
        }
    }

    fn take(&mut self, branch: u32, reach: [i32; 4]) {
        for x in reach[0]..=reach[2] {
            for y in reach[1]..=reach[3] {
                let list = &mut self.buckets[bucket(x, y)];
                if let Some(at) = list.iter().position(|b| *b == branch) {
                    list.swap_remove(at);
                }
            }
        }
    }
}

impl Branches {
    fn new(world: &World) -> Self {
        let mut flat = Flat::new(world);
        let count = flat.ids.len();
        // Every place is worked out once, so the reaches can be measured.
        flat.redo(0, count as u32);
        let roots: Vec<u32> = (0..count as u32)
            .filter(|i| flat.parent[*i as usize] == NONE)
            .collect();
        let mut branch_of = vec![NONE; count];
        let mut reach = Vec::with_capacity(roots.len());
        // How far each one's joint can be from its branch's root: its
        // parent's, plus its own offset, sized by its parents' sizes.
        let mut from_root = vec![0.0f32; count];
        let mut size = vec![1.0f32; count];
        for (b, &root) in roots.iter().enumerate() {
            branch_of[root as usize] = b as u32;
            let r = root as usize;
            let half = (BOX[1][0] - BOX[0][0]).hypot(BOX[1][1] - BOX[0][1]) / 2.0;
            let mut most = half * flat.local[r].scale.abs();
            size[r] = flat.local[r].scale.abs();
            for i in r + 1..flat.end[r] as usize {
                let p = flat.parent[i] as usize;
                let local = &flat.local[i];
                let offset = local.position[0].hypot(local.position[1]);
                from_root[i] = if p == r { 0.0 } else { from_root[p] } + offset * size[p];
                size[i] = size[p] * local.scale.abs();
                most = most.max(from_root[i] + half * size[i]);
            }
            reach.push(most);
        }
        flat.grid = Grid::default();
        let mut me = Self {
            boxes: vec![[[0.0; 2]; 2]; roots.len()],
            cells_of: vec![[0; 4]; roots.len()],
            grid: Cells {
                buckets: vec![Vec::new(); BUCKETS],
            },
            stamp: vec![0; roots.len()],
            now: 0,
            moved: Vec::new(),
            flat,
            reach,
            roots,
            branch_of,
        };
        for b in 0..me.roots.len() {
            let area = me.branch_box(b);
            let reach = cells(&area);
            me.boxes[b] = area;
            me.cells_of[b] = reach;
            me.grid.put(b as u32, reach);
        }
        me
    }

    /// Branch `b`'s box: round its root, as far as its parts reach.
    fn branch_box(&self, b: usize) -> Area {
        let root = self.roots[b] as usize;
        let m = &self.flat.world[root];
        let r = self.reach[b];
        [[m.tx - r, m.ty - r], [m.tx + r, m.ty + r]]
    }
}

impl Method for Branches {
    fn name(&self) -> &'static str {
        "4. branches boxed, plain grid, parts when seen"
    }

    fn tick(&mut self, moving: &[(EntityId, Moves)], tick: u32) {
        let d = step(tick);
        for (id, how) in moving {
            let i = self.flat.order[id.slot()] as usize;
            match how {
                // Sliding moves the matrix alone: no sines.
                Moves::Slides => {
                    self.flat.local[i].position[0] += d;
                    self.flat.local_m[i].tx += d;
                }
                Moves::Turns => {
                    self.flat.local[i].rotation += d;
                    self.flat.local_m[i] = Affine::of(&self.flat.local[i]);
                }
            }
            if self.flat.parent[i] == NONE {
                self.flat.world[i] = self.flat.local_m[i];
                self.moved.push(i as u32);
            }
            // A part turning inside its branch: its branch's box holds it
            // in any turn, so nothing more until it's seen.
        }
    }

    fn in_view(&mut self, view: Area) -> Vec<EntityId> {
        for i in std::mem::take(&mut self.moved) {
            let b = self.branch_of[i as usize] as usize;
            let area = self.branch_box(b);
            let reach = cells(&area);
            if reach != self.cells_of[b] {
                self.grid.take(b as u32, self.cells_of[b]);
                self.grid.put(b as u32, reach);
                self.cells_of[b] = reach;
            }
            self.boxes[b] = area;
        }
        self.now += 1;
        let now = self.now;
        let mut found = Vec::new();
        let reach = cells(&view);
        for x in reach[0]..=reach[2] {
            for y in reach[1]..=reach[3] {
                for k in 0..self.grid.buckets[bucket(x, y)].len() {
                    let b = self.grid.buckets[bucket(x, y)][k] as usize;
                    if self.stamp[b] == now || !crate::grid::meet(&self.boxes[b], &view) {
                        continue;
                    }
                    self.stamp[b] = now;
                    let root = self.roots[b] as usize;
                    let end = self.flat.end[root] as usize;
                    for j in root..end {
                        if j > root {
                            let p = self.flat.parent[j] as usize;
                            self.flat.world[j] = self.flat.world[p].then(&self.flat.local_m[j]);
                        }
                        if crate::grid::meet(&self.flat.world[j].around(BOX), &view) {
                            found.push(self.flat.ids[j]);
                        }
                    }
                }
            }
        }
        found
    }
}

/// Round three: method 4 with a top-level entity's place and its cells'
/// edges kept side by side by branch, so a move is one pass: the place
/// changed, and four comparisons say whether it left its cells. Only then
/// is the grid touched. Parts are still worked out only when seen.
struct Packed {
    inner: Branches,
    /// Each slot's branch, if it's a branch's root.
    root_branch: Vec<u32>,
    x: Vec<f32>,
    y: Vec<f32>,
    /// Each branch's cells' outer edges: least x, least y, most x, most y.
    edges: Vec<[f32; 4]>,
}

fn edges_of(reach: [i32; 4]) -> [f32; 4] {
    [
        reach[0] as f32 * SIDE,
        reach[1] as f32 * SIDE,
        (reach[2] + 1) as f32 * SIDE,
        (reach[3] + 1) as f32 * SIDE,
    ]
}

impl Packed {
    fn new(world: &World) -> Self {
        let inner = Branches::new(world);
        let slots = inner.flat.order.len();
        let mut root_branch = vec![NONE; slots];
        for (slot, &i) in inner.flat.order.iter().enumerate() {
            if i != NONE && inner.flat.parent[i as usize] == NONE {
                root_branch[slot] = inner.branch_of[i as usize];
            }
        }
        let x = inner
            .roots
            .iter()
            .map(|&r| inner.flat.world[r as usize].tx)
            .collect();
        let y = inner
            .roots
            .iter()
            .map(|&r| inner.flat.world[r as usize].ty)
            .collect();
        let edges = inner.cells_of.iter().map(|c| edges_of(*c)).collect();
        Self {
            inner,
            root_branch,
            x,
            y,
            edges,
        }
    }
}

impl Method for Packed {
    fn name(&self) -> &'static str {
        "5. one pass, cells' edges kept"
    }

    fn tick(&mut self, moving: &[(EntityId, Moves)], tick: u32) {
        let d = step(tick);
        for (id, how) in moving {
            let slot = id.slot();
            let b = self.root_branch[slot];
            if b != NONE && *how == Moves::Slides {
                let b = b as usize;
                let x = self.x[b] + d;
                self.x[b] = x;
                let (y, r, e) = (self.y[b], self.inner.reach[b], self.edges[b]);
                if x - r < e[0] || y - r < e[1] || x + r >= e[2] || y + r >= e[3] {
                    let area = [[x - r, y - r], [x + r, y + r]];
                    let reach = cells(&area);
                    self.inner.grid.take(b as u32, self.inner.cells_of[b]);
                    self.inner.grid.put(b as u32, reach);
                    self.inner.cells_of[b] = reach;
                    self.edges[b] = edges_of(reach);
                }
                continue;
            }
            // Anything else (a part turning, a root turning): as method 4.
            let i = self.inner.flat.order[slot] as usize;
            match how {
                Moves::Slides => self.inner.flat.local[i].position[0] += d,
                Moves::Turns => self.inner.flat.local[i].rotation += d,
            }
            self.inner.flat.local_m[i] = Affine::of(&self.inner.flat.local[i]);
        }
    }

    fn in_view(&mut self, view: Area) -> Vec<EntityId> {
        let inner = &mut self.inner;
        inner.now += 1;
        let now = inner.now;
        let mut found = Vec::new();
        let reach = cells(&view);
        for cx in reach[0]..=reach[2] {
            for cy in reach[1]..=reach[3] {
                let list = bucket(cx, cy);
                for k in 0..inner.grid.buckets[list].len() {
                    let b = inner.grid.buckets[list][k] as usize;
                    if inner.stamp[b] == now {
                        continue;
                    }
                    let (x, y, r) = (self.x[b], self.y[b], inner.reach[b]);
                    if !crate::grid::meet(&[[x - r, y - r], [x + r, y + r]], &view) {
                        continue;
                    }
                    inner.stamp[b] = now;
                    let root = inner.roots[b] as usize;
                    // The root's place, from what moving kept.
                    let m = &mut inner.flat.local_m[root];
                    m.tx = x;
                    m.ty = y;
                    inner.flat.world[root] = *m;
                    let end = inner.flat.end[root] as usize;
                    for j in root..end {
                        if j > root {
                            let p = inner.flat.parent[j] as usize;
                            inner.flat.world[j] = inner.flat.world[p].then(&inner.flat.local_m[j]);
                        }
                        if crate::grid::meet(&inner.flat.world[j].around(BOX), &view) {
                            found.push(inner.flat.ids[j]);
                        }
                    }
                }
            }
        }
        found
    }
}

/// Times `method` over `ticks` ticks of `level`'s moves, each tick moving
/// then asking what's in view: the median tick, in milliseconds.
fn time(method: &mut dyn Method, level: &Level, ticks: u32) -> f64 {
    // A first tick builds what it keeps.
    method.tick(&level.moving, 0);
    black_box(method.in_view(VIEW));
    let mut took: Vec<f64> = (1..=ticks)
        .map(|tick| {
            let start = Instant::now();
            method.tick(&level.moving, tick);
            black_box(method.in_view(VIEW));
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    took.sort_by(f64::total_cmp);
    took[took.len() / 2]
}

/// Plays each method `ticks` ticks of `level` side by side, checking each
/// tick that every one sees what today's way sees.
fn agree(make: &dyn Fn(&World) -> Vec<Box<dyn Method>>, level: &Level, ticks: u32) {
    let mut today = Today {
        world: level.world.clone(),
    };
    let mut others = make(&level.world);
    for tick in 0..ticks {
        today.tick(&level.moving, tick);
        let seen = today.in_view(VIEW);
        for other in &mut others {
            other.tick(&level.moving, tick);
            let mut theirs = other.in_view(VIEW);
            // What's seen is drawn by depth: the order found is free.
            theirs.sort_unstable();
            assert_eq!(theirs, seen, "{} on tick {tick}", other.name());
        }
    }
}

fn methods(world: &World) -> Vec<Box<dyn Method>> {
    vec![
        Box::new(Tree::new(world)),
        Box::new(Lazy::new(world)),
        Box::new(Flat::new(world)),
        Box::new(Branches::new(world)),
        Box::new(Packed::new(world)),
    ]
}

/// The study's cases: each a level, by name.
fn cases() -> Vec<(&'static str, Level)> {
    vec![
        (
            "1,000 units moving on their own (+10,000 still)",
            level(1_000, 0, 0, 10_000),
        ),
        (
            "50 groups of 100 moving as one (+10,000 still)",
            level(0, 50, 0, 10_000),
        ),
        (
            "100 chains 8 long (+10,000 still)",
            level(0, 0, 100, 10_000),
        ),
        (
            "all of it, mostly still (+50,000 still)",
            level(1_000, 50, 100, 50_000),
        ),
    ]
}

#[test]
fn every_method_sees_what_today_sees() {
    for (_, level) in [
        ("small", level(30, 3, 4, 200)),
        ("units", level(200, 0, 0, 500)),
    ] {
        agree(&methods, &level, 90);
    }
}

#[test]
#[ignore = "the transform study, run by hand"]
fn transform_study() {
    for (case, level) in cases() {
        let mut today = Today {
            world: level.world.clone(),
        };
        let base = time(&mut today, &level, 200);
        println!("study | {case} | {} | {base:.4} ms | 1×", today.name());
        for mut method in methods(&level.world) {
            let ms = time(method.as_mut(), &level, 200);
            println!(
                "study | {case} | {} | {ms:.4} ms | {:.1}×",
                method.name(),
                base / ms
            );
        }
    }
}

#[test]
#[ignore = "the transform study, run by hand"]
fn transform_study_where_time_goes() {
    let level = level(1_000, 50, 100, 50_000);
    let mut flat = Flat::new(&level.world);
    flat.tick(&level.moving, 0);
    black_box(flat.in_view(VIEW));
    let runs = 200;
    let mut places = Vec::new();
    let mut grid = Vec::new();
    let mut view = Vec::new();
    for tick in 1..=runs {
        flat.tick(&level.moving, tick);
        let mut moved = std::mem::take(&mut flat.moved);
        moved.sort_unstable();
        let start = Instant::now();
        let mut done_to = 0;
        let mut runs_found = Vec::new();
        for &i in &moved {
            if i < done_to {
                continue;
            }
            let end = flat.end[i as usize];
            for j in i as usize..end as usize {
                let p = flat.parent[j];
                flat.world[j] = if p == NONE {
                    flat.local_m[j]
                } else {
                    flat.world[p as usize].then(&flat.local_m[j])
                };
            }
            runs_found.push((i, end));
            done_to = end;
        }
        places.push(start.elapsed().as_secs_f64() * 1000.0);
        let start = Instant::now();
        for (i, end) in runs_found {
            for j in i as usize..end as usize {
                flat.grid.set(flat.ids[j], flat.world[j].around(BOX));
            }
        }
        grid.push(start.elapsed().as_secs_f64() * 1000.0);
        let start = Instant::now();
        let seen = black_box(flat.grid.find(VIEW));
        view.push(start.elapsed().as_secs_f64() * 1000.0);
        if tick == runs {
            println!(
                "study | seen in view | {} of {}",
                seen.len(),
                flat.ids.len()
            );
        }
    }
    for (what, took) in [
        ("working out places", &mut places),
        ("placing in the grid", &mut grid),
        ("asking what's in view", &mut view),
    ] {
        took.sort_by(f64::total_cmp);
        println!(
            "study | where time goes (all of it, flat) | {what} | {:.4} ms",
            took[took.len() / 2]
        );
    }
}

#[test]
#[ignore = "the transform study, run by hand"]
fn transform_study_where_branches_time_goes() {
    for (case, level) in cases() {
        let mut m = Branches::new(&level.world);
        m.tick(&level.moving, 0);
        black_box(m.in_view(VIEW));
        let (mut moves, mut boxes, mut view) = (Vec::new(), Vec::new(), Vec::new());
        let far: Area = [[-1.0e5, -1.0e5], [-1.0e5 + 1.0, -1.0e5 + 1.0]];
        for tick in 1..=200 {
            let start = Instant::now();
            m.tick(&level.moving, tick);
            moves.push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            black_box(m.in_view(far));
            boxes.push(start.elapsed().as_secs_f64() * 1000.0);
            let start = Instant::now();
            let seen = black_box(m.in_view(VIEW));
            view.push(start.elapsed().as_secs_f64() * 1000.0);
            if tick == 200 {
                println!("study | {case} | seen | {}", seen.len());
            }
        }
        for (what, took) in [
            ("moving", &mut moves),
            ("boxes kept", &mut boxes),
            ("asking what's in view", &mut view),
        ] {
            took.sort_by(f64::total_cmp);
            println!("study | {case} | {what} | {:.4} ms", took[took.len() / 2]);
        }
    }
}

/// The engine's tick split into its three parts: moving, the grid kept
/// current, and asking what's in view.
#[test]
#[ignore = "the transform study, run by hand"]
fn transform_study_engine_split() {
    for (case, level) in cases() {
        let mut today = Today {
            world: level.world.clone(),
        };
        today.tick(&level.moving, 0);
        black_box(today.in_view(VIEW));
        let (mut moving, mut updating, mut finding) = (Vec::new(), Vec::new(), Vec::new());
        for tick in 1..=200 {
            let a = Instant::now();
            today.tick(&level.moving, tick);
            let b = Instant::now();
            // An empty view: only the update.
            black_box(
                today
                    .world
                    .seen_in([[-9e5, -9e5], [-9e5 + 0.1, -9e5 + 0.1]], 1, box_of),
            );
            let c = Instant::now();
            black_box(today.in_view(VIEW));
            let d = Instant::now();
            moving.push((b - a).as_secs_f64() * 1000.0);
            updating.push((c - b).as_secs_f64() * 1000.0);
            finding.push((d - c).as_secs_f64() * 1000.0);
        }
        let mid = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        let seen = today.in_view(VIEW).len();
        println!(
            "split | {case} | {seen} seen | moving {:.4} | updating {:.4} | finding {:.4}",
            mid(&mut moving),
            mid(&mut updating),
            mid(&mut finding)
        );
    }
}
