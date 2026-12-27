//! Bits of broken things in a 3D level's view: each its own triangles on the
//! graphics card, a shape's sides or its model cut down to it, for as long as
//! the level has it.

use super::model_files::OnCard;
use game::broken3::Broken3;
use game::in3d::V3;
use game::kinds::Kind;
use game::world::{EntityId, World};
use render::solid::{Corner, Mesh, MeshId, Solids};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The bits on the graphics card.
#[derive(Debug, Default)]
pub(super) struct BitsOnCard {
    kept: BTreeMap<EntityId, Kept>,
}

/// One of them, and what it was made of.
#[derive(Debug)]
struct Kept {
    of: Arc<Broken3>,
    /// Its shape's colour, or which of its model's parts were cut.
    from: Whose,
    parts: Vec<MeshId>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Whose {
    Shape(V3),
    Model(u64),
}

/// A colour as the card has it.
fn dots([r, g, b]: V3) -> [u8; 4] {
    let one = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [one(r), one(g), one(b), 255]
}

/// The triangles of `bit`, broken off a shape of this `colour`.
fn of_shape(bit: &Broken3, colour: V3) -> Mesh {
    let known = bit.triangles();
    let (outside, inside) = (dots(colour), dots(bit.inside.unwrap_or(colour)));
    let corners = known.corners.iter().zip(bit.is_inside());
    Mesh {
        corners: corners
            .map(|((at, out), is_inside)| Corner {
                at: *at,
                out: *out,
                colour: if *is_inside { inside } else { outside },
                on: [0.0; 2],
            })
            .collect(),
        triangles: known.each.clone(),
        skin: None,
    }
}

/// A bit to be put on the card: its entity, what it is, what it's of, and its
/// model's file.
type New<'a> = (EntityId, Arc<Broken3>, Whose, Option<&'a str>);

/// The triangles of each of `new`, worked out on every core: a big model
/// breaking would hold the game up.
fn meshes_of(new: &[New<'_>], models: &OnCard) -> Vec<Vec<Mesh>> {
    let one = |(_, bit, from, file): &New<'_>| match (from, file) {
        (Whose::Shape(colour), _) => vec![of_shape(bit, *colour)],
        (Whose::Model(_), Some(file)) => models.cut_down(file, bit),
        _ => Vec::new(),
    };
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let of_models = new.iter().filter(|(.., file)| file.is_some()).count();
    if of_models < 2 || cores < 2 {
        return new.iter().map(one).collect();
    }
    std::thread::scope(|scope| {
        let each = new.len().div_ceil(cores);
        let shares: Vec<_> = new
            .chunks(each)
            .map(|share| scope.spawn(move || share.iter().map(one).collect::<Vec<_>>()))
            .collect();
        shares
            .into_iter()
            .flat_map(|share| share.join().unwrap_or_default())
            .collect()
    })
}

impl BitsOnCard {
    /// The triangles of the bit `id`, coloured already.
    pub(super) fn parts(&self, id: EntityId) -> &[MeshId] {
        self.kept.get(&id).map_or(&[], |kept| &kept.parts)
    }

    /// Puts what `world` has broken on the graphics card, and lets go of what's
    /// gone: whether any changed.
    pub(super) fn follow(
        &mut self,
        gpu: &eframe::egui_wgpu::RenderState,
        (solids, models): (&mut Solids, &OnCard),
        world: &World,
    ) -> bool {
        let mut had = std::mem::take(&mut self.kept);
        let mut any = false;
        let mut new: Vec<New<'_>> = Vec::new();
        let shapes = world.having(Kind::Shape3).into_iter();
        for id in shapes.chain(world.having(Kind::Model3)) {
            let Some((is, bit)) = world.in3d(id).and_then(|is| Some((is, is.broken.clone()?)))
            else {
                continue;
            };
            let from = match (&is.model, &is.shape) {
                (Some(model), _) => models.serial(&model.file).map(Whose::Model),
                (None, shape) => shape.as_ref().map(|shape| Whose::Shape(shape.colour)),
            };
            let Some(from) = from else {
                continue;
            };
            if let Some(kept) = had.remove(&id) {
                if Arc::ptr_eq(&kept.of, &bit) && kept.from == from {
                    self.kept.insert(id, kept);
                    continue;
                }
                kept.parts.into_iter().for_each(|m| solids.forget(m));
            }
            any = true;
            let file = is.model.as_ref().map(|model| model.file.as_str());
            new.push((id, bit, from, file));
        }
        for ((id, of, from, _), meshes) in new.iter().zip(meshes_of(&new, models)) {
            let parts = meshes
                .iter()
                .filter_map(|mesh| solids.add_mesh(&gpu.device, &gpu.queue, mesh));
            let kept = Kept {
                parts: parts.collect(),
                of: of.clone(),
                from: *from,
            };
            self.kept.insert(*id, kept);
        }
        for kept in had.into_values() {
            any = true;
            kept.parts.into_iter().for_each(|m| solids.forget(m));
        }
        any
    }
}
