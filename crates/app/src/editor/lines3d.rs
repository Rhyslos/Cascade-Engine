//! What lies along lines in a 3D level's view: its triangles on the graphics card, made
//! again only once a line changes.

use super::between::Between;
use super::model_files::OnCard;
use super::view3d::{flashed, is_picked};
use super::{material_looks::MaterialLooks, selection::Selection};
use eframe::egui_wgpu;
use game::in3d::V3;
use game::kinds::Kind;
use game::laid3::{Laid3, Ran3};
use game::mine3::Mine3;
use game::world::{EntityId, World};
use render::solid::{Corner, Mesh, MeshId, Solid, Solids, Stands};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// What lies along one of them, and what it was made from.
#[derive(Debug)]
struct Kept {
    is: Arc<Laid3>,
    /// Which each of its models was as it was made: none for a shape.
    models: Vec<Option<u64>>,
    /// The meshes of each thing along it, a model's with its material's name in its file.
    /// None for models one after another: those have their own.
    parts: Vec<Vec<(MeshId, String)>>,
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
        (solids, models): (&mut Solids, &OnCard),
        world: &World,
    ) -> bool {
        let mut any = false;
        let mut had = std::mem::take(&mut self.kept);
        for id in world.having(Kind::Line3) {
            let Some(line) = world.in3d(id).and_then(|is| is.line.as_deref()) else {
                continue;
            };
            let laid = line.laid(world.shells());
            let serials = line.along.iter().map(|own| models.serial(&own.file));
            let serials: Vec<Option<u64>> = serials.collect();
            if let Some(was) = had.remove(&id) {
                if Arc::ptr_eq(&was.is, &laid) && was.models == serials {
                    self.kept.insert(id, was);
                    continue;
                }
                let old = was.parts.into_iter().flatten();
                old.for_each(|(mesh, _)| solids.forget(mesh));
            }
            any = true;
            let all = line.along.iter().zip(laid.ran.iter().zip(&laid.mine));
            let made = all.map(|(own, (ran, mine))| {
                let made = match mine {
                    Some(Mine3::Copies(_)) => Vec::new(),
                    Some(mine) => models.along(&own.file, mine),
                    None => vec![(shape(ran), String::new())],
                };
                let put = made.into_iter().filter_map(|(mesh, name)| {
                    Some((solids.add_mesh(&gpu.device, &gpu.queue, &mesh)?, name))
                });
                put.collect()
            });
            let kept = Kept {
                parts: made.collect(),
                is: laid,
                models: serials,
            };
            self.kept.insert(id, kept);
        }
        for (mesh, _) in had.into_values().flat_map(|was| was.parts).flatten() {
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
        (models, rest): (&OnCard, &HashMap<&str, u32>),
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
            for ((own, parts), mine) in line.along.iter().zip(&kept.parts).zip(&kept.is.mine) {
                let colour = if plain { [0.5; 3] } else { own.colour };
                let every = world
                    .shells()
                    .get(&own.file)
                    .map(|known| &known.is.materials);
                let wears = |name: &str| {
                    if own.file.is_empty() {
                        return looks.skin(&own.material);
                    }
                    looks.skin(every?.get(name)?)
                };
                let solid = |mesh: MeshId, name: &str, stands: Stands, hooks| Solid {
                    mesh,
                    wears: wears(name),
                    stands,
                    tint: flashed(world, *id, colour),
                    hooks,
                    shades: !own.no_shadow,
                    picked: is_picked,
                    stays_out: false,
                };
                let whole = Stands { ways, at: place.at };
                into.extend(
                    parts
                        .iter()
                        .map(|(mesh, name)| solid(*mesh, name, whole, None)),
                );
                let Some(Mine3::Copies(copies)) = mine else {
                    continue;
                };
                let hooks = rest.get(own.file.as_str()).copied();
                for copy in copies {
                    let turned = |way: V3| place.turn.turn(way).map(|v| v * place.size);
                    let stands = Stands {
                        ways: copy.ways.map(turned),
                        at: place.point(copy.at),
                    };
                    let parts = models.parts(&own.file).iter();
                    into.extend(parts.map(|(mesh, name)| solid(*mesh, name, stands, hooks)));
                }
            }
        }
    }
}

/// The triangles of a shape along a line, to draw.
fn shape(ran: &Ran3) -> Mesh {
    let corners = ran.corners.iter().map(|(at, out, [right, up])| Corner {
        at: *at,
        out: *out,
        // See-through by none: its picture lies as its corners say.
        colour: [255, 255, 255, 0],
        on: [*right, -up],
    });
    Mesh {
        corners: corners.collect(),
        triangles: ran.each.clone(),
        holds: Vec::new(),
        skin: None,
    }
}
