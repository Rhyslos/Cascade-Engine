//! What lies along lines in a 3D level's view: its triangles on the graphics card, made
//! again only once a line changes.

use super::between::Between;
use super::view3d::{flashed, is_picked};
use super::{material_looks::MaterialLooks, selection::Selection};
use eframe::egui_wgpu;
use game::kinds::Kind;
use game::laid3::Laid3;
use game::world::{EntityId, World};
use render::solid::{Corner, Mesh, MeshId, Solid, Solids, Stands};
use std::collections::BTreeMap;
use std::sync::Arc;

/// What lies along one of them, and what it was made from.
#[derive(Debug)]
struct Kept {
    is: Arc<Laid3>,
    parts: Vec<Option<MeshId>>,
}

/// What lies along lines on the graphics card.
#[derive(Debug, Default)]
pub(super) struct LinesOnCard {
    kept: BTreeMap<EntityId, Kept>,
}

impl LinesOnCard {
    /// Has them as `world` has its lines: whether any was made again.
    pub(super) fn follow(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        solids: &mut Solids,
        world: &World,
    ) -> bool {
        let mut any = false;
        let mut had = std::mem::take(&mut self.kept);
        for id in world.having(Kind::Line3) {
            let Some(line) = world.in3d(id).and_then(|is| is.line.as_deref()) else {
                continue;
            };
            let laid = line.laid();
            if let Some(was) = had.remove(&id) {
                if Arc::ptr_eq(&was.is, &laid) {
                    self.kept.insert(id, was);
                    continue;
                }
                let old = was.parts.into_iter().flatten();
                old.for_each(|mesh| solids.forget(mesh));
            }
            any = true;
            let made = laid.ran.iter().map(|ran| {
                let corners = ran.corners.iter().map(|(at, out, [right, up])| Corner {
                    at: *at,
                    out: *out,
                    // See-through by none: its picture lies as its corners say.
                    colour: [255, 255, 255, 0],
                    on: [*right, -up],
                });
                let mesh = Mesh {
                    corners: corners.collect(),
                    triangles: ran.each.clone(),
                    holds: Vec::new(),
                    skin: None,
                };
                solids.add_mesh(&gpu.device, &gpu.queue, &mesh)
            });
            let parts = made.collect();
            self.kept.insert(id, Kept { is: laid, parts });
        }
        for mesh in had.into_values().flat_map(|was| was.parts).flatten() {
            any = true;
            solids.forget(mesh);
        }
        any
    }

    /// Those of `world`, to draw onto the end of `into`: all in one grey if `plain`,
    /// between two ticks if `between` says where, and that of `edited` not outlined.
    pub(super) fn draw(
        &self,
        world: &World,
        (looks, picked, edited): (&MaterialLooks, &Selection, Option<EntityId>),
        (plain, between): (bool, Option<&Between>),
        into: &mut Vec<Solid>,
    ) {
        for (id, kept) in &self.kept {
            let Some(place) = world.place3(*id).filter(|_| !world.hidden(*id)) else {
                continue;
            };
            let Some(line) = world.in3d(*id).and_then(|is| is.line.as_deref()) else {
                continue;
            };
            let place = between.map_or(place, |between| between.on_its_way3(*id, place));
            let ways = place.turn.0.map(|way| way.map(|v| v * place.size));
            let is_picked = edited != Some(*id) && is_picked(world, picked, *id);
            for (own, mesh) in line.along.iter().zip(&kept.parts) {
                let Some(mesh) = *mesh else {
                    continue;
                };
                let colour = if plain { [0.5; 3] } else { own.colour };
                into.push(Solid {
                    mesh,
                    wears: looks.skin(&own.material),
                    stands: Stands { ways, at: place.at },
                    tint: flashed(world, *id, colour),
                    hooks: None,
                    shades: !own.no_shadow,
                    picked: is_picked,
                    stays_out: false,
                });
            }
        }
    }
}
