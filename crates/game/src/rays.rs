//! Rays: what's along a line through the world. A ray goes from one point
//! to another and stops at the first collider it meets: any shape, a tile,
//! or a line of ground, sharing one of its layers. It says where it hit, which
//! way the surface there faces (its normal), how far along that was, and
//! whose collider it was.
//!
//! Colliders it starts inside don't stop it, so a ray cast from inside its
//! caster's own box gets out. One-way platforms and lines are met as its
//! [`OneWay`] says: by default only coming down onto them from above, as
//! characters meet them.
//!
//! An infinite ray goes on past its end, the same way, until it meets
//! something or has gone past every collider in the world: it's followed a
//! stretch at a time, so only what's near the line is looked at.

use crate::colliders::Block;
use crate::moving::TOUCHING;
use crate::world::{EntityId, World, length};

/// How a ray meets one-way platforms and lines of ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OneWay {
    /// Only coming down onto them from above, as characters meet them.
    #[default]
    FromAbove,
    /// From every side, as if they were solid.
    Always,
    /// Never: it passes through them.
    Never,
}

/// What a ray hit first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Whose collider it hit.
    pub entity: EntityId,
    /// Where, in the world.
    pub point: [f32; 2],
    /// Which way the surface it hit faces, a unit long, towards where the
    /// ray came from.
    pub normal: [f32; 2],
    /// How far from where the ray started.
    pub distance: f32,
    /// The cell of its tile map, for a tile.
    pub cell: Option<(i32, i32)>,
}

/// What a ray looks at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Where it starts, in the world.
    pub from: [f32; 2],
    /// Where it ends.
    pub to: [f32; 2],
    /// The layers it sees, one bit each (layer 1 the lowest).
    pub layers: u16,
    /// How it meets one-way platforms and lines of ground.
    pub one_way: OneWay,
    /// Whose family it ignores: its caster, its parents and children.
    pub caster: Option<EntityId>,
    /// Goes on past `to`, the same way, as far as there are colliders.
    pub infinite: bool,
}

/// How long a stretch of an infinite ray is looked along at a time, in
/// units.
const STRETCH: f32 = 32.0;

impl World {
    /// The first collider along `ray`, nothing if the way is clear. A tile
    /// map's cells are measured at `per_unit` pixels a unit.
    pub fn ray(&mut self, ray: Ray, per_unit: f32) -> Option<Hit> {
        let [from, to] = [ray.from, ray.to];
        if !from.iter().chain(to.iter()).all(|v| v.is_finite()) {
            return None;
        }
        if ray.infinite {
            return self.endless(ray, per_unit);
        }
        let way = [to[0] - from[0], to[1] - from[1]];
        let long = length(way);
        let area = [
            [from[0].min(to[0]), from[1].min(to[1])],
            [from[0].max(to[0]), from[1].max(to[1])],
        ];
        let mut best: Option<(f32, Block, [f32; 2])> = None;
        for block in self.blocks_in(area, per_unit) {
            if block.layers & ray.layers == 0
                || ray.caster.is_some_and(|c| self.is_family(c, block.entity))
                || (block.one_way && ray.one_way == OneWay::Never)
            {
                continue;
            }
            let met = match block.line {
                Some((_, piece)) => across_piece(from, way, piece),
                None => match self.real(&block) {
                    Some(real) => real.met(from, way),
                    None => into_box(from, way, &block.area),
                },
            };
            let Some((t, normal)) = met else {
                continue;
            };
            // A one-way one only from above, unless every side counts.
            if block.one_way
                && ray.one_way == OneWay::FromAbove
                && !(normal[1] > 0.0 && way[1] < 0.0)
            {
                continue;
            }
            if best.as_ref().is_none_or(|(b, _, _)| t < *b) {
                best = Some((t, block, normal));
            }
        }
        let (t, block, normal) = best?;
        let point = [from[0] + way[0] * t, from[1] + way[1] * t];
        let run = (block.cell, block.run);
        Some(Hit {
            entity: block.entity,
            point,
            normal,
            distance: long * t,
            cell: crate::colliders::cell_of_run(self, block.entity, run, point, per_unit),
        })
    }
}

impl World {
    /// An infinite ray, followed a stretch at a time until it meets
    /// something or is past every collider.
    fn endless(&mut self, ray: Ray, per_unit: f32) -> Option<Hit> {
        let [from, to] = [ray.from, ray.to];
        let way = [to[0] - from[0], to[1] - from[1]];
        let long = length(way);
        if long <= f32::EPSILON {
            return None;
        }
        let dir = [way[0] / long, way[1] / long];
        // Past the farthest corner of every collider, nothing is left.
        let [[x0, y0], [x1, y1]] = self.colliders_bounds(per_unit)?;
        let farthest = [[x0, y0], [x0, y1], [x1, y0], [x1, y1]]
            .iter()
            .map(|c| length([c[0] - from[0], c[1] - from[1]]))
            .fold(0.0f32, f32::max);
        let mut gone = 0.0;
        while gone <= farthest {
            let start = [from[0] + dir[0] * gone, from[1] + dir[1] * gone];
            let end = [start[0] + dir[0] * STRETCH, start[1] + dir[1] * STRETCH];
            let stretch = Ray {
                from: start,
                to: end,
                infinite: false,
                ..ray
            };
            if let Some(hit) = self.ray(stretch, per_unit) {
                return Some(Hit {
                    distance: gone + hit.distance,
                    ..hit
                });
            }
            gone += STRETCH;
        }
        None
    }
}

/// Where along `way` from `from` (0 to 1) it goes into `area`, and the
/// side's normal; nothing if it misses, or starts inside.
fn into_box(from: [f32; 2], way: [f32; 2], area: &[[f32; 2]; 2]) -> Option<(f32, [f32; 2])> {
    let (mut enter, mut leave) = (f32::NEG_INFINITY, f32::INFINITY);
    let mut normal = [0.0, 0.0];
    for axis in 0..2 {
        let (low, high) = (area[0][axis], area[1][axis]);
        if way[axis] == 0.0 {
            // Running straight along it: its lower edge counts and its
            // upper one doesn't, so a ray down the seam between two tiles
            // meets one, and a ray skimming the ground's top meets none.
            if from[axis] < low || from[axis] >= high {
                return None;
            }
            continue;
        }
        let (mut t0, mut t1) = (
            (low - from[axis]) / way[axis],
            (high - from[axis]) / way[axis],
        );
        let mut side = [0.0, 0.0];
        side[axis] = -way[axis].signum();
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        if t0 > enter {
            enter = t0;
            normal = side;
        }
        leave = leave.min(t1);
    }
    // Starting inside (or on its edge going in), or missing it.
    (enter >= 0.0 && enter <= leave && enter <= 1.0).then_some((enter, normal))
}

/// Where along `way` from `from` (0 to 1) it crosses the piece of line,
/// and its normal facing where the ray came from; nothing if it misses or
/// runs along it.
fn across_piece(from: [f32; 2], way: [f32; 2], piece: [[f32; 2]; 2]) -> Option<(f32, [f32; 2])> {
    let [a, b] = piece;
    let edge = [b[0] - a[0], b[1] - a[1]];
    let cross = way[0] * edge[1] - way[1] * edge[0];
    if cross.abs() <= f32::EPSILON {
        return None;
    }
    let gap = [a[0] - from[0], a[1] - from[1]];
    let t = (gap[0] * edge[1] - gap[1] * edge[0]) / cross;
    let u = (gap[0] * way[1] - gap[1] * way[0]) / cross;
    // Starting on it doesn't count: it gets off it.
    let start = TOUCHING / length(way).max(f32::EPSILON);
    if !(start..=1.0).contains(&t) || !(0.0..=1.0).contains(&u) {
        return None;
    }
    let size = length(edge);
    let mut normal = [-edge[1] / size, edge[0] / size];
    if normal[0] * way[0] + normal[1] * way[1] > 0.0 {
        normal = [-normal[0], -normal[1]];
    }
    Some((t, normal))
}

#[cfg(test)]
#[path = "rays_tests.rs"]
mod tests;
