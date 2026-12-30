//! A 3D level's shapes as they're drawn: their triangles on the graphics card, and
//! what each was last drawn as, worked out again only once it changes.

use super::between::Between;
use super::material_looks::MaterialLooks;
use super::selection::Selection;
use super::view3d::{flashed, is_picked, stretched};
use eframe::egui_wgpu;
use game::in3d::{In3d, Is3, Place3, Shape3, Triangles, V3};
use game::kinds::Kind;
use game::world::{EntityId, World};
use render::solid::{Corner, Mesh, MeshId, Solid, Solids, Stands};
use std::collections::BTreeMap;

/// What tells a shape's own triangles from others'.
type OwnShape = (Is3, Vec<u32>);

/// What `shape`'s own triangles are known by: none for one drawn as an even one
/// pulled to its size.
fn own_shape(shape: &Shape3) -> Option<OwnShape> {
    if shape.is == Is3::Drawn {
        let points = shape.drawn().iter().flatten().map(|v| v.to_bits());
        return Some((shape.is, points.collect()));
    }
    let edge = shape.edges();
    let numbers = || shape.size.into_iter().chain([edge]).map(f32::to_bits);
    (edge > 0.0).then(|| (shape.is, numbers().collect()))
}

/// The triangles of the shape `is`, one unit each way.
pub(super) fn mesh_of(is: Is3) -> Mesh {
    mesh_from(is.known())
}

fn mesh_from(known: &Triangles) -> Mesh {
    let corners = known.corners.iter().map(|(at, out)| Corner {
        at: *at,
        out: *out,
        colour: [255; 4],
        on: [0.0; 2],
    });
    Mesh {
        corners: corners.collect(),
        triangles: known.each.clone(),
        holds: Vec::new(),
        skin: None,
    }
}

/// Where something at `place` stands that measures `size`, stretched as `felt`.
fn standing(place: &Place3, size: V3, felt: V3) -> Stands {
    let size = [0, 1, 2].map(|n| size[n] * place.size * felt[n]);
    Stands {
        ways: [0, 1, 2].map(|n| place.turn.0[n].map(|v| v * size[n])),
        at: place.at,
    }
}

/// How the shapes of a level are drawn, besides what each of them is.
pub(super) struct How<'a> {
    pub(super) looks: &'a MaterialLooks,
    /// How often those have changed.
    pub(super) looks_changed: u64,
    /// All in one grey.
    pub(super) plain: bool,
    pub(super) picked: &'a Selection,
    /// Where things are between two ticks: none for where the level has them.
    pub(super) between: Option<&'a Between>,
}

/// One as it was last drawn.
#[derive(Debug)]
struct Kept {
    id: EntityId,
    /// When it last changed ([`World::stamp3`]).
    stamp: Option<u64>,
    /// Which time it was drawn last.
    time: u64,
    /// The triangles only shapes like it have, if it's drawn with those.
    own: Option<OwnShape>,
    /// How much its triangles are pulled to be as big as it is.
    size: V3,
    /// It where the level has it, and that place: none for one that isn't seen.
    solid: Option<(Solid, Place3)>,
}

/// The shapes of a level on the graphics card.
#[derive(Debug, Default)]
pub(super) struct ShapesOnCard {
    /// One of each there is, a unit each way.
    known: Vec<Option<MeshId>>,
    /// Those with triangles of their own, rounded and drawn ones, and how many
    /// things have them.
    own: BTreeMap<OwnShape, (Option<MeshId>, usize)>,
    /// Each by its entity's slot, and how many are kept.
    kept: Vec<Option<Kept>>,
    count: usize,
    time: u64,
    /// What they were all made with: how often looks had changed, and plain.
    made_with: (u64, bool),
}

impl ShapesOnCard {
    pub(super) fn new(gpu: &egui_wgpu::RenderState, solids: &mut Solids) -> Self {
        let mut put = |is: &Is3| solids.add_mesh(&gpu.device, &gpu.queue, &mesh_of(*is));
        Self {
            known: Is3::ALL.iter().map(&mut put).collect(),
            ..Self::default()
        }
    }

    /// The shape `is`, a unit each way.
    pub(super) fn known(&self, is: Is3) -> Option<MeshId> {
        *self
            .known
            .get(Is3::ALL.iter().position(|one| *one == is)?)?
    }

    /// Those of `world`, to draw as `how` says, onto the end of `into`; and whether
    /// any got triangles of its own, which may have the number of what's gone.
    pub(super) fn follow(
        &mut self,
        (gpu, solids): (&egui_wgpu::RenderState, &mut Solids),
        world: &World,
        how: &How<'_>,
        into: &mut Vec<Solid>,
    ) -> bool {
        self.time += 1;
        let mut any = false;
        let made_with = (how.looks_changed, how.plain);
        let all_old = std::mem::replace(&mut self.made_with, made_with) != made_with;
        let is_any_picked = !how.picked.ids().is_empty();
        let mut count = 0;
        for id in world.having(Kind::Shape3) {
            let (slot, stamp) = (id.slot(), world.stamp3(id));
            if self.kept.len() <= slot {
                self.kept.resize_with(slot + 1, || None);
            }
            let is_same = |kept: &Kept| kept.id == id && kept.stamp == stamp && stamp.is_some();
            let is_same = !all_old && self.kept[slot].as_ref().is_some_and(is_same);
            if !is_same {
                any |= self.make(gpu, solids, world, (id, stamp), how);
            }
            let Some(kept) = &mut self.kept[slot] else {
                continue;
            };
            kept.time = self.time;
            count += 1;
            let Some((mut solid, place)) = kept.solid else {
                continue;
            };
            let felt = stretched(world, id);
            let still = |between: &Between| stamp.is_some_and(|at| between.is_still3(id, at));
            let between = how.between.filter(|between| !still(between));
            if between.is_some() || felt != [1.0; 3] {
                let on_its_way = |between: &Between| between.on_its_way3(id, place);
                solid.stands = standing(&between.map_or(place, on_its_way), kept.size, felt);
            }
            solid.tint = flashed(world, id, solid.tint);
            solid.picked = is_any_picked && is_picked(world, how.picked, id);
            into.push(solid);
        }
        if count < self.count {
            self.let_go(solids);
        }
        any
    }

    /// Works out how the shape of `id`, last changed at `stamp`, is drawn: whether
    /// that takes new triangles.
    fn make(
        &mut self,
        gpu: &egui_wgpu::RenderState,
        solids: &mut Solids,
        world: &World,
        (id, stamp): (EntityId, Option<u64>),
        how: &How<'_>,
    ) -> bool {
        let whole = |is: &In3d| is.broken.is_none();
        let shape = world.in3d(id).filter(|is| whole(is));
        let shape = shape.and_then(|is| is.shape.as_ref());
        let own = shape.and_then(own_shape);
        let mut any = false;
        let mesh = match (&own, shape) {
            (Some(own), Some(shape)) => {
                let mut made = || {
                    any = true;
                    let made = shape.own_triangles()?;
                    solids.add_mesh(&gpu.device, &gpu.queue, &mesh_from(&made))
                };
                // Counted before what it had is let go of, as that may be the same.
                let has = self.own.entry(own.clone());
                let (mesh, count) = has.or_insert_with(|| (made(), 0));
                *count += 1;
                *mesh
            }
            (None, Some(shape)) => self.known(shape.is),
            _ => None,
        };
        // Its own triangles are as big as it is, but for a drawn one's.
        let size = match (&own, shape) {
            (Some((is, _)), _) if *is != Is3::Drawn => [1.0; 3],
            (_, shape) => shape.map_or([1.0; 3], |shape| shape.size),
        };
        let seen = shape.filter(|_| !world.hidden(id));
        let solid = seen.zip(mesh).zip(world.place3(id));
        let solid = solid.map(|((shape, mesh), place)| {
            let solid = Solid {
                mesh,
                wears: how.looks.skin(&shape.material),
                stands: standing(&place, size, [1.0; 3]),
                tint: if how.plain { [0.5; 3] } else { shape.colour },
                hooks: None,
                shades: !shape.no_shadow,
                picked: false,
                stays_out: false,
            };
            (solid, place)
        });
        let now = Kept {
            id,
            stamp,
            time: self.time,
            own,
            size,
            solid,
        };
        match self.kept[id.slot()].replace(now) {
            Some(was) => self.forget(solids, was),
            None => self.count += 1,
        }
        any
    }

    /// Lets go of the triangles `was` had, if nothing else has them.
    fn forget(&mut self, solids: &mut Solids, was: Kept) {
        let Some(own) = was.own else {
            return;
        };
        let Some((mesh, count)) = self.own.get_mut(&own) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            if let Some(mesh) = *mesh {
                solids.forget(mesh);
            }
            self.own.remove(&own);
        }
    }

    /// Lets go of those that weren't drawn this time.
    fn let_go(&mut self, solids: &mut Solids) {
        let time = self.time;
        for slot in 0..self.kept.len() {
            if self.kept[slot].as_ref().is_some_and(|k| k.time != time)
                && let Some(was) = self.kept[slot].take()
            {
                self.count -= 1;
                self.forget(solids, was);
            }
        }
    }
}

#[cfg(test)]
#[path = "shapes3d_tests.rs"]
mod tests;
