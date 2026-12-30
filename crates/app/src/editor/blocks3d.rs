//! Blocks in a 3D level's view: their triangles on the graphics card, those of each
//! material apart, made again only once a block changes.

use super::between::Between;
use super::view3d::{flashed, is_picked};
use super::{material_looks::MaterialLooks, selection::Selection};
use eframe::egui_wgpu;
use game::blocks3::{Block3, parts};
use game::in3d::V3;
use game::kinds::Kind;
use game::world::{EntityId, World};
use render::solid::{Corner, Mesh, MeshId, Solid, Solids, Stands};
use std::collections::BTreeMap;

/// One of them, and what it was made from.
#[derive(Debug)]
struct Kept {
    /// When it last changed ([`World::stamp3`]).
    stamp: Option<u64>,
    is: Block3,
    size: V3,
    parts: Vec<(u16, MeshId)>,
}

/// The blocks on the graphics card.
#[derive(Debug, Default)]
pub(super) struct BlocksOnCard {
    kept: BTreeMap<EntityId, Kept>,
}

impl BlocksOnCard {
    /// Has them as `world` has its blocks: whether any was made again.
    pub(super) fn follow(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        solids: &mut Solids,
        world: &World,
    ) -> bool {
        let mut any = false;
        let mut had = std::mem::take(&mut self.kept);
        for id in world.having(Kind::Block3) {
            let is = world.in3d(id).filter(|is| is.broken.is_none());
            let shape = is.and_then(|is| is.shape.as_ref());
            let Some((shape, own)) = shape.and_then(|s| Some((s, s.block.as_deref()?))) else {
                continue;
            };
            let stamp = world.stamp3(id);
            let was = had.remove(&id);
            if let Some(mut was) = was {
                let is_same = stamp.is_some() && was.stamp == stamp;
                if is_same || (was.size == shape.size && was.is == *own) {
                    was.stamp = stamp;
                    self.kept.insert(id, was);
                    continue;
                }
                was.parts
                    .into_iter()
                    .for_each(|(_, mesh)| solids.forget(mesh));
            }
            any = true;
            let made = parts(&shape.block().unwrap_or_default()).into_iter();
            let made = made.filter_map(|part| {
                let corners = part.corners.iter().map(|(at, out, [right, up])| Corner {
                    at: *at,
                    out: *out,
                    // See-through by none: its picture lies as its corners say.
                    colour: [255, 255, 255, 0],
                    on: [*right, -up],
                });
                let mesh = Mesh {
                    corners: corners.collect(),
                    triangles: part.each,
                    holds: Vec::new(),
                    skin: None,
                };
                Some((part.wears, solids.add_mesh(&gpu.device, &gpu.queue, &mesh)?))
            });
            let kept = Kept {
                stamp,
                is: own.clone(),
                size: shape.size,
                parts: made.collect(),
            };
            self.kept.insert(id, kept);
        }
        for (_, mesh) in had.into_values().flat_map(|was| was.parts) {
            any = true;
            solids.forget(mesh);
        }
        any
    }

    /// Those of `world`, to draw onto the end of `into`: all in one grey if `plain`,
    /// and between two ticks if `between` says where.
    pub(super) fn draw(
        &self,
        world: &World,
        (looks, picked): (&MaterialLooks, &Selection),
        (plain, between): (bool, Option<&Between>),
        into: &mut Vec<Solid>,
    ) {
        for (id, kept) in &self.kept {
            let Some(place) = world.place3(*id).filter(|_| !world.hidden(*id)) else {
                continue;
            };
            let Some(shape) = world.in3d(*id).and_then(|is| is.shape.as_ref()) else {
                continue;
            };
            let place = between.map_or(place, |between| between.on_its_way3(*id, place));
            let felt = super::view3d::stretched(world, *id);
            let ways = [0, 1, 2].map(|n| place.turn.0[n].map(|v| v * place.size * felt[n]));
            let colour = if plain { [0.5; 3] } else { shape.colour };
            let its_own = if plain { colour } else { [1.0; 3] };
            let is_picked = is_picked(world, picked, *id);
            into.extend(kept.parts.iter().map(|(wears, mesh)| Solid {
                mesh: *mesh,
                wears: looks.skin(shape.worn(*wears)),
                stands: Stands { ways, at: place.at },
                // The shape's colour is for what wears the shape's own.
                tint: flashed(world, *id, if *wears == 0 { colour } else { its_own }),
                hooks: None,
                shades: !shape.no_shadow,
                picked: is_picked,
                stays_out: false,
            }));
        }
    }
}
