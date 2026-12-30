//! What's picked in the level, and the plain arithmetic of picking and
//! moving: where each sprite's outline is in the world, which one is
//! under a point (the one in front), which lie inside a box, and moving,
//! duplicating and deleting the picked entities. Nothing here draws.

use game::world::{EntityId, World};
use render::Sprite;
use rustc_hash::FxHashSet;

/// A sprite's outline in the world: its four corners, anticlockwise from
/// the bottom left, standing on its feet and turned about them.
pub(crate) type Quad = [[f32; 2]; 4];

/// The outline of `sprite`, whose picture is `size` pixels, shown
/// `per_unit` pixels a world unit.
pub(crate) fn quad(sprite: &Sprite, size: [u32; 2], per_unit: f32) -> Quad {
    let units = sprite.scale / per_unit.max(f32::EPSILON);
    let half = size[0] as f32 * units * sprite.stretch[0] / 2.0;
    let height = size[1] as f32 * units * sprite.stretch[1];
    let (sin, cos) = if sprite.rotation.is_finite() {
        sprite.rotation.sin_cos()
    } else {
        (0.0, 1.0)
    };
    let [x, y] = sprite.position;
    [[-half, 0.0], [half, 0.0], [half, height], [-half, height]]
        .map(|[px, py]| [x + px * cos - py * sin, y + px * sin + py * cos])
}

/// Whether `point` is inside `quad` (on its edge counts).
pub(crate) fn contains(quad: &Quad, point: [f32; 2]) -> bool {
    let mut sign = 0.0_f32;
    for i in 0..4 {
        let [ax, ay] = quad[i];
        let [bx, by] = quad[(i + 1) % 4];
        let cross = (bx - ax) * (point[1] - ay) - (by - ay) * (point[0] - ax);
        if cross.abs() <= f32::EPSILON {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    // A quad with no size has nothing inside it.
    sign != 0.0
}

/// The entities' outlines in the order they're drawn, back to front.
pub(crate) fn in_drawing_order(mut shown: Vec<(EntityId, Sprite, Quad)>) -> Vec<(EntityId, Quad)> {
    shown.sort_by(|a, b| a.1.order(&b.1));
    shown.into_iter().map(|(id, _, quad)| (id, quad)).collect()
}

/// The entity under `point`: the one in front, of `shapes` back to front.
pub(crate) fn pick(shapes: &[(EntityId, Quad)], point: [f32; 2]) -> Option<EntityId> {
    shapes
        .iter()
        .rev()
        .find(|(_, quad)| contains(quad, point))
        .map(|(id, _)| *id)
}

/// Every entity whose outline lies wholly inside the box between `a` and
/// `b`, each once.
pub(crate) fn inside_box(shapes: &[(EntityId, Quad)], a: [f32; 2], b: [f32; 2]) -> Vec<EntityId> {
    let (min, max) = (
        [a[0].min(b[0]), a[1].min(b[1])],
        [a[0].max(b[0]), a[1].max(b[1])],
    );
    let mut found: Vec<EntityId> = Vec::new();
    for (id, quad) in shapes {
        let whole = quad
            .iter()
            .all(|[x, y]| *x >= min[0] && *x <= max[0] && *y >= min[1] && *y <= max[1]);
        if whole && !found.contains(id) {
            found.push(*id);
        }
    }
    found
}

/// What's picked, in the order it was picked. The first is the one
/// Properties will show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Selection {
    ids: Vec<EntityId>,
    /// The same, for asking whether one's among many.
    known: FxHashSet<EntityId>,
}

impl Selection {
    /// The picked entities.
    pub(crate) fn ids(&self) -> &[EntityId] {
        &self.ids
    }

    /// Whether `id` is picked.
    pub(crate) fn has(&self, id: EntityId) -> bool {
        self.known.contains(&id)
    }

    /// Picks only `id`.
    pub(crate) fn only(&mut self, id: EntityId) {
        self.set(vec![id]);
    }

    /// Picks exactly `ids`.
    pub(crate) fn set(&mut self, ids: Vec<EntityId>) {
        self.clear();
        for id in ids {
            self.add(id);
        }
    }

    /// Adds `id`, if it isn't picked already.
    pub(crate) fn add(&mut self, id: EntityId) {
        if self.known.insert(id) {
            self.ids.push(id);
        }
    }

    /// Picks `id` if it wasn't, unpicks it if it was.
    pub(crate) fn toggle(&mut self, id: EntityId) {
        if self.known.remove(&id) {
            self.ids.retain(|x| *x != id);
        } else {
            self.add(id);
        }
    }

    /// A click on `hit` (or on nothing): picks it alone, or with Ctrl held
    /// adds or takes it away. A click on nothing unpicks everything unless
    /// Ctrl is held.
    pub(crate) fn click(&mut self, hit: Option<EntityId>, ctrl: bool) {
        match (hit, ctrl) {
            (Some(id), true) => self.toggle(id),
            (Some(id), false) => self.only(id),
            (None, true) => {}
            (None, false) => self.clear(),
        }
    }

    /// Unpicks everything.
    pub(crate) fn clear(&mut self) {
        self.ids.clear();
        self.known.clear();
    }

    /// Lets go of anything no longer in `world` (after an undo, say).
    pub(crate) fn keep_in(&mut self, world: &World) {
        self.ids.retain(|id| world.get(*id).is_some());
        self.known.retain(|id| world.get(*id).is_some());
    }
}

/// Of `ids`, those with no ancestor also in `ids`: moving a parent moves
/// its children, so they aren't moved twice.
pub(crate) fn tops(world: &World, ids: &[EntityId]) -> Vec<EntityId> {
    let known: FxHashSet<EntityId> = ids.iter().copied().collect();
    ids.iter()
        .copied()
        .filter(|id| {
            let mut up = world.get(*id).and_then(|e| e.parent());
            let mut steps = 0;
            while let Some(parent) = up {
                if known.contains(&parent) || steps > world.len() {
                    return false;
                }
                steps += 1;
                up = world.get(parent).and_then(|e| e.parent());
            }
            world.get(*id).is_some()
        })
        .collect()
}

/// `by`, a move in the world, as its parent sees it: turned back, shrunk
/// and mirrored as the parent is.
pub(crate) fn into_parent(world: &World, id: EntityId, by: [f32; 2]) -> [f32; 2] {
    let Some(parent) = world.get(id).and_then(|e| e.parent()) else {
        return by;
    };
    let Some(seen) = world.world_transform(parent) else {
        return by;
    };
    let (sin, cos) = (-seen.rotation).sin_cos();
    let scale = if seen.scale.abs() > f32::EPSILON {
        seen.scale
    } else {
        1.0
    };
    let x = (by[0] * cos - by[1] * sin) / scale;
    let y = (by[0] * sin + by[1] * cos) / scale;
    if seen.flip_x { [-x, y] } else { [x, y] }
}

/// Where each of `ids` started a move: its own place, relative to its
/// parent.
pub(crate) fn starts(world: &World, ids: &[EntityId]) -> Vec<(EntityId, [f32; 2])> {
    tops(world, ids)
        .into_iter()
        .filter_map(|id| Some((id, world.local(id)?.position)))
        .collect()
}

/// Moves each entity of `starts` (from [`starts`]) by `by` in the world,
/// from where it started, its picture `half_width(id)` units either side
/// of its feet: with `step` set (a whole pixel, or the grid), its left edge
/// and its feet land on the step, so it fills whole cells as a tile does
/// instead of standing on a line between two.
pub(crate) fn move_from(
    world: &mut World,
    starts: &[(EntityId, [f32; 2])],
    by: [f32; 2],
    step: Option<f32>,
    half_width: impl Fn(EntityId) -> f32,
) {
    for (id, start) in starts {
        let local = into_parent(world, *id, by);
        let mut place = [start[0] + local[0], start[1] + local[1]];
        if let Some(step) = step {
            place = snapped(place, step, half_width(*id));
        }
        if place.iter().all(|v| v.is_finite())
            && let Some(at) = world.place_mut(*id)
        {
            at.position = place;
        }
    }
}

/// Where feet at `place` land on `step`, for a picture `half` units either
/// side of them: its left edge and its feet on the step. Unchanged for a
/// step that's no size.
pub(crate) fn snapped(place: [f32; 2], step: f32, half: f32) -> [f32; 2] {
    if !(step > 0.0 && step.is_finite()) {
        return place;
    }
    let half = if half.is_finite() { half.abs() } else { 0.0 };
    [
        ((place[0] - half) / step).round() * step + half,
        (place[1] / step).round() * step,
    ]
}

/// Removes `ids` and their children from `world`. How many were picked
/// and still there.
pub(crate) fn delete(world: &mut World, ids: &[EntityId]) -> usize {
    let tops = tops(world, ids);
    for id in &tops {
        world.despawn(*id);
    }
    tops.len()
}

/// Copies `id` and its children where it stands, under the same parent,
/// named the next free name.
pub(crate) fn copy_beside(world: &mut World, id: EntityId) -> Option<EntityId> {
    let parent = world.get(id)?.parent();
    copy_family(world, id, parent, true)
}

/// Copies `ids` (each with its children) beside the originals, under the
/// same parents, each named the next free name. The copies, in order.
pub(crate) fn duplicate(world: &mut World, ids: &[EntityId]) -> Vec<EntityId> {
    let mut copies = Vec::new();
    let mut pairs = Vec::new();
    for id in tops(world, ids) {
        if let Some(copy) = copy_beside(world, id) {
            pairs.extend(paired(world, id, copy));
            copies.push(copy);
        }
    }
    join_among(world, &pairs);
    copies
}

/// `id` and everything below it, each with its own in `copy`, made from it.
fn paired(world: &World, id: EntityId, copy: EntityId) -> Vec<(EntityId, EntityId)> {
    let mut pairs = vec![(id, copy)];
    let below = |id| world.get(id).map(|e| e.children().to_vec());
    for (one, other) in below(id)
        .into_iter()
        .flatten()
        .zip(below(copy).into_iter().flatten())
    {
        pairs.extend(paired(world, one, other));
    }
    pairs
}

/// Has the copies in `pairs` whose joints join them to one that was copied
/// with them join its copy: a chain copied is another chain.
fn join_among(world: &mut World, pairs: &[(EntityId, EntityId)]) {
    let copied: std::collections::HashMap<EntityId, EntityId> = pairs.iter().copied().collect();
    for (_, copy) in pairs {
        if world.get(*copy).is_none_or(|e| e.joint.is_none()) {
            continue;
        }
        if let Some(joint) = world.get_mut(*copy).and_then(|e| e.joint.as_mut()) {
            joint.let_go();
            joint.to = joint.to.map(|to| copied.get(&to).copied().unwrap_or(to));
        }
    }
}

/// Copies `id` (with its children) into a grid `across` by `up`, itself
/// the corner at the bottom left, each copy `step` units on from the last
/// across and up in its parent's terms, under the same parent. The copies,
/// row by row from the bottom; none for a grid of one.
pub(crate) fn copies_in_grid(
    world: &mut World,
    id: EntityId,
    across: u32,
    up: u32,
    step: [f32; 2],
) -> Vec<EntityId> {
    let Some(start) = world.local(id).map(|l| l.position) else {
        return Vec::new();
    };
    let parent = world.get(id).and_then(|e| e.parent());
    let step = step.map(|v| if v.is_finite() { v } else { 0.0 });
    let mut copies = Vec::new();
    for row in 0..up.min(GRID_MOST) {
        for column in 0..across.min(GRID_MOST) {
            if row == 0 && column == 0 {
                continue;
            }
            let Some(copy) = copy_family(world, id, parent, true) else {
                continue;
            };
            if let Some(at) = world.place_mut(copy) {
                at.position = [
                    start[0] + column as f32 * step[0],
                    start[1] + row as f32 * step[1],
                ];
            }
            let pairs = paired(world, id, copy);
            for (one, copy) in &pairs {
                if let Some(stood) = world.world_transform(*one) {
                    world.hang_as(*copy, &stood);
                }
            }
            join_among(world, &pairs);
            copies.push(copy);
        }
    }
    copies
}

/// The most copies a grid has each way.
pub(crate) const GRID_MOST: u32 = 100;

/// Copies `id` and its children under `parent`: renamed if `rename`.
fn copy_family(
    world: &mut World,
    id: EntityId,
    parent: Option<EntityId>,
    rename: bool,
) -> Option<EntityId> {
    let entity = world.get(id)?.clone();
    let local = world.local(id)?;
    let name = if rename {
        next_free_name(world, &entity.name)
    } else {
        entity.name.clone()
    };
    let copy = match parent {
        Some(parent) => world.spawn_child(parent, &name, local),
        None => world.spawn(&name, local),
    };
    if let Some(made) = world.get_mut(copy) {
        // All of it: components, code, tags and links too.
        made.take_insides_of(&entity);
    }
    for child in entity.children() {
        copy_family(world, *child, Some(copy), false);
    }
    Some(copy)
}

/// `name` with the next number no entity has: "Slime 4" becomes the
/// first free of "Slime 5", "Slime 6"…; "Player" becomes "Player 2".
pub(crate) fn next_free_name(world: &World, name: &str) -> String {
    let counted = name
        .rsplit_once(' ')
        .filter(|(_, digits)| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
        .and_then(|(stem, digits)| Some((stem, digits.parse::<u64>().ok()?)));
    let (stem, number) = counted.unwrap_or((name, 1));
    let taken: std::collections::HashSet<&str> =
        world.iter().map(|(_, e)| e.name.as_str()).collect();
    let mut n = number.saturating_add(1);
    loop {
        let candidate = format!("{stem} {n}");
        if !taken.contains(candidate.as_str()) || n == u64::MAX {
            return candidate;
        }
        n += 1;
    }
}

/// The step's name for doing `what` to `ids`: the entity's name for one,
/// a count for more.
pub(crate) fn step_name(world: &World, what: &str, ids: &[EntityId]) -> String {
    match ids {
        [one] => match world.get(*one) {
            Some(entity) => format!("{what} {}", entity.name),
            None => format!("{what} an entity"),
        },
        many => format!("{what} {} entities", many.len()),
    }
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
