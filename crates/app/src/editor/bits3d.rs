//! Bits of broken things in a 3D level's view: each its own triangles on the
//! graphics card, a shape's sides or its model cut down to it, for as long as
//! the level has it.

use super::material_looks::MaterialLooks;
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
    /// How its shape looks, or which of its model's parts were cut.
    from: Whose,
    parts: Vec<(MeshId, Of)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Whose {
    /// Its colour, and whether it wears a material, with the colour inside
    /// that, if it has one.
    Shape(V3, Option<Option<V3>>),
    /// Which reading of its file, and the colour inside the material most of it
    /// wears, if it has one.
    Model(u64, Option<V3>),
}

/// What some of a bit's triangles are of.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Of {
    /// The outside of a shape: it wears what that does.
    Shape,
    /// The outside of a model, where its file has the material of that name.
    Own(String),
    /// Where it broke, in its colours.
    Inside,
}

/// A colour as the card has it.
fn dots([r, g, b]: V3) -> [u8; 4] {
    let one = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [one(r), one(g), one(b), 255]
}

/// The triangles of `bit`, broken off a shape of this `colour`. If that `wears`
/// a material, the sides where it broke are apart if they've a colour of their
/// own.
fn of_shape(bit: &Broken3, colour: V3, wears: Option<Option<V3>>) -> Vec<(Mesh, Of)> {
    let known = bit.triangles();
    let own = bit.inside.or(wears.flatten());
    let (outside, inside) = (dots(colour), dots(own.unwrap_or(colour)));
    let corners = known.corners.iter().zip(bit.is_inside());
    let corners: Vec<Corner> = corners
        .map(|((at, out), is_inside)| Corner {
            at: *at,
            out: *out,
            colour: if *is_inside { inside } else { outside },
            on: [0.0; 2],
        })
        .collect();
    let mesh = |triangles: Vec<[u32; 3]>| Mesh {
        corners: corners.clone(),
        triangles,
        holds: Vec::new(),
        skin: None,
    };
    if wears.is_none() || own.is_none() {
        return vec![(mesh(known.each.clone()), Of::Shape)];
    }
    let broke = |each: &&[u32; 3]| bit.is_inside().get(each[0] as usize) == Some(&true);
    let (within, without) = known.each.iter().partition(|each| broke(each));
    vec![(mesh(without), Of::Shape), (mesh(within), Of::Inside)]
}

/// A bit to be put on the card: its entity, what it is, what it's of, and its
/// model's file.
type New<'a> = (EntityId, Arc<Broken3>, Whose, Option<&'a str>);

/// The triangles of each of `new`, worked out on every core: a big model
/// breaking would hold the game up.
fn meshes_of(new: &[New<'_>], models: &OnCard) -> Vec<Vec<(Mesh, Of)>> {
    let one = |(_, bit, from, file): &New<'_>| match (from, file) {
        (Whose::Shape(colour, wears), _) => of_shape(bit, *colour, *wears),
        (Whose::Model(_, inside), Some(file)) => {
            let parts = models.cut_down(file, bit, *inside).into_iter();
            let of = |own: Option<String>| own.map_or(Of::Inside, Of::Own);
            parts.map(|(mesh, own)| (mesh, of(own))).collect()
        }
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
    /// The triangles of the bit `id`, coloured already, and what they're of.
    pub(super) fn parts(&self, id: EntityId) -> &[(MeshId, Of)] {
        self.kept.get(&id).map_or(&[], |kept| &kept.parts)
    }

    /// Puts what `world` has broken on the graphics card, and lets go of what's
    /// gone: whether any changed.
    pub(super) fn follow(
        &mut self,
        gpu: &eframe::egui_wgpu::RenderState,
        (solids, models, looks): (&mut Solids, &OnCard, &MaterialLooks),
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
                (Some(model), _) => models.serial(&model.file).map(|serial| {
                    let inside = world.worn3(id).and_then(|key| looks.inside(key));
                    Whose::Model(serial, inside)
                }),
                (None, shape) => shape.as_ref().map(|shape| {
                    let wears = !shape.material.is_empty();
                    Whose::Shape(shape.colour, wears.then(|| looks.inside(&shape.material)))
                }),
            };
            let Some(from) = from else {
                continue;
            };
            if let Some(kept) = had.remove(&id) {
                if Arc::ptr_eq(&kept.of, &bit) && kept.from == from {
                    self.kept.insert(id, kept);
                    continue;
                }
                kept.parts.into_iter().for_each(|(m, _)| solids.forget(m));
            }
            any = true;
            let file = is.model.as_ref().map(|model| model.file.as_str());
            new.push((id, bit, from, file));
        }
        for ((id, of, from, _), meshes) in new.iter().zip(meshes_of(&new, models)) {
            let parts = meshes.into_iter().filter_map(|(mesh, of)| {
                Some((solids.add_mesh(&gpu.device, &gpu.queue, &mesh)?, of))
            });
            let kept = Kept {
                parts: parts.collect(),
                of: of.clone(),
                from: *from,
            };
            self.kept.insert(*id, kept);
        }
        for kept in had.into_values() {
            any = true;
            kept.parts.into_iter().for_each(|(m, _)| solids.forget(m));
        }
        any
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_a_bit_broke_wears_no_material_when_its_got_a_colour_inside() {
        let corners = [0.0, 1.0].map(|x| [0.0, 1.0].map(|y| [0.0, 1.0].map(|z| [x, y, z])));
        let cell = game::broken3::Cell3 {
            solids: vec![corners.concat().concat()],
            cuts: vec![([1.0, 0.0, 0.0], 1.0)],
        };
        let sides = |inside: Option<V3>, wears| {
            let bit = Broken3::new(vec![cell.clone()], inside);
            let meshes = of_shape(&bit, [1.0; 3], wears);
            meshes
                .iter()
                .map(|(m, _)| m.triangles.len())
                .collect::<Vec<_>>()
        };
        let red = Some([1.0, 0.0, 0.0]);
        assert_eq!(sides(red, None), [12], "all in its colours");
        assert_eq!(sides(None, Some(None)), [12], "all in its material");
        assert_eq!(sides(None, Some(red)), [10, 2]);
        assert_eq!(sides(red, Some(None)), [10, 2]);
    }
}
