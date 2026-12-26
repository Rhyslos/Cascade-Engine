//! Projectiles: an entity that flies straight the way it
//! faces at its speed, every tick, and says what it hits. A projectile faces
//! along its turn (0 is to the right, counting up anticlockwise), the
//! other way when mirrored. Each tick it looks along the stretch it moves
//! for colliders ([`World::ray`]): a wall is a tile map's tile or a line
//! of ground, anything else is a thing. What it hits is told, once per
//! thing; it stops there when it's set to stop on that kind, and is taken
//! away once it has gone as far as it may. It meets only colliders on the
//! layers it hits (so a side's bullets can pass through their own side),
//! and one-way platforms as its `one_way` says: as solid (the first way),
//! only coming down onto them, or never.

use crate::colliders::Block;
use crate::rays::{OneWay, Ray};
use crate::world::{EntityId, World, length};

/// The fastest a projectile goes, in units a second, and the furthest it may
/// be set to go.
pub const FASTEST: f32 = 10_000.0;
/// The furthest a projectile may be set to go, in units.
pub const FURTHEST: f32 = 100_000.0;
/// The most things a projectile passing through things meets in one tick.
const MOST_A_TICK: usize = 16;

/// An entity's projectile.
#[derive(Debug, Clone, PartialEq)]
pub struct Projectile {
    /// How fast it flies, in units a second.
    pub speed: f32,
    /// How far it goes before it's taken away, in units; 0 for no limit.
    pub range: f32,
    /// Whether a wall (a tile map's tile, a line of ground) stops it.
    pub stops_on_walls: bool,
    /// Whether another thing it hits stops it; otherwise it goes through.
    pub stops_on_things: bool,
    /// The collision layers it hits, one bit each: every layer as made.
    pub layers: u16,
    /// How it meets one-way platforms: as solid as made.
    pub one_way: OneWay,
    /// How far it has gone, while playing.
    pub gone: f32,
    /// The things it has hit, each told once, and those it started inside
    /// (its maker, say), which it ignores.
    pub met: Vec<EntityId>,
    /// Whether it has moved yet: the first tick notes what it starts in.
    pub started: bool,
}

impl Default for Projectile {
    /// 12 units a second, 20 units at most, stopped by walls and things.
    fn default() -> Self {
        Self {
            speed: 12.0,
            range: 20.0,
            stops_on_walls: true,
            stops_on_things: true,
            layers: u16::MAX,
            one_way: OneWay::Always,
            gone: 0.0,
            met: Vec::new(),
            started: false,
        }
    }
}

/// What happened to a projectile in a tick.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Flight {
    /// What it hit this tick, in order.
    pub hits: Vec<EntityId>,
    /// Whether it's to be taken away: stopped, or gone as far as it may.
    pub done: bool,
}

/// Which way a projectile at `id` faces, a unit long.
fn heading(world: &World, id: EntityId) -> [f32; 2] {
    let Some(place) = world.world_transform(id) else {
        return [1.0, 0.0];
    };
    let (y, x) = crate::world::turn(place.rotation);
    if place.flip_x { [-x, -y] } else { [x, y] }
}

/// Whether what's at `entity` is a wall for a projectile: a tile map, or a line
/// of ground.
fn is_wall(world: &World, entity: EntityId) -> bool {
    world.get(entity).is_some_and(|e| {
        e.collider.as_ref().is_some_and(|c| {
            matches!(
                c.shape,
                crate::colliders::Shape::Tiles | crate::colliders::Shape::Line { .. }
            )
        })
    })
}

/// What a stretch from `from` to `to` may meet, and a hair round it.
fn along(world: &mut World, from: [f32; 2], to: [f32; 2], per_unit: f32) -> Vec<Block> {
    let area = [
        [from[0].min(to[0]) - 0.001, from[1].min(to[1]) - 0.001],
        [from[0].max(to[0]) + 0.001, from[1].max(to[1]) + 0.001],
    ];
    world.blocks_in(area, per_unit)
}

/// The things (not tiles or lines) whose colliders hold the point `at`.
fn inside_at(world: &mut World, at: [f32; 2], per_unit: f32) -> Vec<Block> {
    let mut found = along(world, at, at, per_unit);
    found.retain(|b| {
        b.cell.is_none() && b.line.is_none() && world.real(b).is_none_or(|real| real.holds(at))
    });
    found
}

/// Moves every projectile in `world` one tick of `seconds`, a tile map's cells
/// measured at `per_unit` pixels a unit: what each hit, and those done.
pub fn fly(world: &mut World, seconds: f32, per_unit: f32) -> Vec<(EntityId, Flight)> {
    let projectiles = world.having(crate::kinds::Kind::Projectile);
    let mut flights = Vec::new();
    for id in projectiles {
        if !world.runs(id) {
            continue;
        }
        let flight = fly_one(world, id, seconds, per_unit);
        if flight != Flight::default() {
            flights.push((id, flight));
        }
    }
    flights
}

fn fly_one(world: &mut World, id: EntityId, seconds: f32, per_unit: f32) -> Flight {
    let Some(mut projectile) = world.get(id).and_then(|e| e.projectile.clone()) else {
        return Flight::default();
    };
    let Some(place) = world.world_transform(id) else {
        return Flight::default();
    };
    let from = place.position;
    if !projectile.started {
        projectile.started = true;
        projectile.met = inside_at(world, from, per_unit)
            .iter()
            .map(|b| b.entity)
            .collect();
    }
    let speed = if projectile.speed.is_finite() {
        projectile.speed.clamp(0.0, FASTEST)
    } else {
        0.0
    };
    let mut step = speed * seconds.max(0.0);
    let limit = projectile.range.is_finite() && projectile.range > 0.0;
    if limit {
        step = step.min((projectile.range - projectile.gone).max(0.0));
    }
    let way = heading(world, id);
    let to = [from[0] + way[0] * step, from[1] + way[1] * step];
    let mut flight = Flight::default();
    let mut start = from;
    let mut reached = to;
    // Asked once for the whole stretch, since most ticks nothing is near.
    let near = along(world, from, to, per_unit)
        .iter()
        .any(|b| b.entity != id);
    // What walked onto it since its last tick is hit where it is: a ray
    // starting inside a collider never meets it.
    let inside = if near {
        inside_at(world, from, per_unit)
    } else {
        Vec::new()
    };
    for block in inside {
        if projectile.met.contains(&block.entity)
            || block.layers & projectile.layers == 0
            || (block.one_way && projectile.one_way != OneWay::Always)
            || world.is_family(id, block.entity)
        {
            continue;
        }
        projectile.met.push(block.entity);
        flight.hits.push(block.entity);
        if projectile.stops_on_things {
            reached = from;
            flight.done = true;
            break;
        }
    }
    for _ in 0..MOST_A_TICK {
        if flight.done || !near {
            break;
        }
        let ray = Ray {
            from: start,
            to,
            layers: projectile.layers,
            one_way: projectile.one_way,
            caster: Some(id),
            infinite: false,
        };
        let Some(hit) = world.ray(ray, per_unit) else {
            break;
        };
        let wall = is_wall(world, hit.entity);
        let new = !projectile.met.contains(&hit.entity);
        if new {
            projectile.met.push(hit.entity);
            flight.hits.push(hit.entity);
        }
        let stops = if wall {
            projectile.stops_on_walls
        } else {
            projectile.stops_on_things && new
        };
        if stops {
            reached = hit.point;
            flight.done = true;
            break;
        }
        // Through it: look on from just past where it was met.
        start = [hit.point[0] + way[0] * 0.01, hit.point[1] + way[1] * 0.01];
        if (to[0] - start[0]) * way[0] + (to[1] - start[1]) * way[1] <= 0.0 {
            break;
        }
    }
    let moved = length([reached[0] - from[0], reached[1] - from[1]]);
    projectile.gone += moved;
    if limit && projectile.gone >= projectile.range - 0.0001 {
        flight.done = true;
    }
    let local = match world.get(id).and_then(|e| e.parent()) {
        Some(parent) => world
            .world_transform(parent)
            .map(|p| p.into_local(reached))
            .unwrap_or(reached),
        None => reached,
    };
    if let Some(place) = world.place_mut(id) {
        place.position = local;
    }
    if let Some(entity) = world.state_mut(id) {
        entity.projectile = Some(projectile);
    }
    flight
}

#[cfg(test)]
#[path = "projectiles_tests.rs"]
mod tests;
