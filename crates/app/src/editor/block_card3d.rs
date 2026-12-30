//! The Block card of a 3D level: a block joined to another, taken apart where its pieces
//! don't touch, and saved as a model of the project's.

use super::Editor;
use super::view3d::View3;
use crate::ui::fields;
use crate::ui::widgets;
use blocks::Block;
use eframe::egui::{self, Pos2};
use game::blocks3::parts;
use game::in3d::{Is3, Place3, Shape3};
use game::model_is::ModelIs;
use game::world::EntityId;
use std::collections::BTreeMap;

/// Where models saved from a level go in the project.
const MODELS: &str = "models";

/// What the card asked for.
#[derive(Debug, Clone, Copy)]
pub(super) enum Asked {
    Join,
    TakeApart,
    Save,
}

impl Editor {
    /// The Block card of what's picked: one block, or some shapes that can be joined. What
    /// it's asked is done by [`Self::do_with_block3`], once every card's been shown.
    pub(super) fn block_card3(&mut self, ui: &mut egui::Ui) {
        let ids = self.selection.ids().to_vec();
        let block = |id: &EntityId| {
            let entity = self.world.get(*id).filter(|e| !e.in_copy)?;
            let is = entity.in3d.as_ref().filter(|is| is.broken.is_none())?;
            let shape = is.shape.as_ref()?;
            Some((shape.is, shape.block()?))
        };
        let blocks: Option<Vec<(Is3, Block)>> = ids.iter().map(block).collect();
        let Some(blocks) = blocks.filter(|_| !self.running()) else {
            return;
        };
        let mut asked = None;
        match &blocks[..] {
            [(Is3::Block, block)] => {
                let joins = self.joining3 == Some(ids[0]);
                fields::card(ui, "Block", |ui| {
                    fields::row(ui, "Faces", |ui| {
                        widgets::sentence(ui, &block.faces.len().to_string());
                    });
                    ui.horizontal(|ui| {
                        let words = if joins {
                            "Click the other"
                        } else {
                            "Join to another"
                        };
                        let r = widgets::plain(ui, words);
                        if r.on_hover_text("Makes it one with the next block you click")
                            .clicked()
                        {
                            asked = Some(Asked::Join);
                        }
                        let r = widgets::plain(ui, "Take apart");
                        if r.on_hover_text(
                            "Pieces of it that don't touch become blocks of their own",
                        )
                        .clicked()
                        {
                            asked = Some(Asked::TakeApart);
                        }
                    });
                    let r = widgets::plain(ui, "Save as a model");
                    if r.on_hover_text("A model in the Library, to use again and along lines")
                        .clicked()
                    {
                        asked = Some(Asked::Save);
                    }
                    fields::tip_line(ui, "It's solid just as it looks, holes and all.");
                });
            }
            [_, _, ..] => fields::card(ui, "Blocks", |ui| {
                if widgets::plain(ui, "Join them into one").clicked() {
                    asked = Some(Asked::Join);
                }
            }),
            _ => {}
        }
        self.block_asked = asked;
    }

    /// Does what the Block card was asked.
    pub(super) fn do_with_block3(&mut self) {
        let asked = self.block_asked.take();
        let ids = self.selection.ids().to_vec();
        match (asked, &ids[..]) {
            (Some(Asked::Join), [id]) => {
                let joins = self.joining3 == Some(*id);
                self.joining3 = (!joins).then_some(*id);
                if !joins {
                    self.message = Some("Click the block to join it to, or Esc".into());
                }
            }
            (Some(Asked::Join), [id, others @ ..]) => self.join_blocks3(*id, others),
            (Some(Asked::TakeApart), [id]) => self.take_apart3(*id),
            (Some(Asked::Save), [id]) => self.save_as_model3(*id),
            _ => {}
        }
    }

    /// The next click while a block waits to be joined to another. Whether it's for that.
    pub(super) fn join_click3(&mut self, response: &egui::Response, view: &View3) -> bool {
        let Some(id) = self.joining3 else {
            return false;
        };
        if self.selection.ids() != [id] || self.running() {
            self.joining3 = None;
            return false;
        }
        if response.hovered() {
            let icon = egui::CursorIcon::PointingHand;
            response.ctx.set_cursor_icon(icon);
        }
        let Some(at) = response
            .interact_pointer_pos()
            .filter(|_| response.clicked())
        else {
            return true;
        };
        self.joining3 = None;
        match self.under_block3(view, at).filter(|other| *other != id) {
            Some(other) => self.join_blocks3(id, &[other]),
            None => self.message = Some("That isn't another block: nothing was joined".into()),
        }
        true
    }

    fn under_block3(&self, view: &View3, at: Pos2) -> Option<EntityId> {
        let id = self.under3(view, at)?;
        let entity = self.world.get(id).filter(|e| !e.in_copy)?;
        entity.in3d.as_ref()?.shape.as_ref()?.block()?;
        Some(id)
    }

    /// Has `id` be one block with `others`, that go: what was under those goes under it.
    fn join_blocks3(&mut self, id: EntityId, others: &[EntityId]) {
        let own = |id: EntityId| {
            let shape = self.world.in3d(id)?.shape.clone()?;
            let block = shape.block()?;
            Some((shape, block, self.world.place3(id)?))
        };
        let Some((mut shape, mut made, place)) = own(id) else {
            return;
        };
        let all: Vec<(Shape3, Block, Place3)> = others.iter().filter_map(|id| own(*id)).collect();
        if let Err(why) = shape.be_block(&made) {
            self.message = Some(why.words().to_string());
            return;
        }
        for (worn, block, stands) in all {
            let joined = brought(&mut shape, &made, &place, (&worn, &block, &stands));
            let joined = joined.map(|block| made.join(&block));
            match joined {
                Some(Ok(block)) => made = block,
                Some(Err(why)) => {
                    self.message = Some(why.words().to_string());
                    return;
                }
                None => {
                    self.message = Some("A block can have 64 materials: leave them as two".into());
                    return;
                }
            }
        }
        let is = self.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
        if let Some(is) = is {
            is.shape = Some(shape);
        }
        if let Err(why) = self.be_block3(id, &made) {
            self.message = Some(why.words().to_string());
            return;
        }
        for other in others {
            let children = self.world.get(*other).map(|e| e.children().to_vec());
            for child in children.unwrap_or_default() {
                let stood = self.world.place3(child);
                if self.world.set_parent(child, Some(id)).is_ok()
                    && let Some(stood) = stood
                {
                    self.world.put3(child, &stood);
                }
            }
            self.world.despawn(*other);
        }
        let step = super::selection::step_name(&self.world, "Join blocks into", &[id]);
        self.commit(&step);
        self.message = Some(step);
        self.selection.only(id);
    }

    /// Has each piece of the block `id` that touches none of the others be its own.
    fn take_apart3(&mut self, id: EntityId) {
        let own = self.world.get(id).and_then(|entity| {
            let is = entity.in3d.as_deref()?.clone();
            let block = is.shape.as_ref()?.block()?;
            Some((entity.name.clone(), entity.parent(), is, block))
        });
        let Some((name, parent, is, block)) = own else {
            return;
        };
        let pieces = block.pieces_apart();
        let [first, others @ ..] = &pieces[..] else {
            return;
        };
        if others.is_empty() {
            self.message =
                Some("It's all one piece: cut away what joins its parts first".to_string());
            return;
        }
        let place = self.world.place3(id).unwrap_or_else(|| is.place());
        if let Err(why) = self.be_block3(id, first) {
            self.message = Some(why.words().to_string());
            return;
        }
        let mut all = vec![id];
        for piece in others {
            let name = super::commands::free_name(&self.world, &name);
            let new = self
                .world
                .spawn(&name, game::world::Transform::at([0.0; 2]));
            if let Some(entity) = self.world.get_mut(new) {
                entity.in3d = Some(Box::new(is.clone()));
            }
            if parent.is_some() {
                let _ = self.world.set_parent(new, parent);
            }
            self.world.put3(new, &place);
            if self.be_block3(new, piece).is_ok() {
                all.push(new);
            }
        }
        let step = super::selection::step_name(&self.world, "Take apart", &[id]);
        self.commit(&step);
        self.message = Some(format!("Taken apart into {} blocks", all.len()));
        self.selection.set(all);
    }

    /// Saves the block `id` as a model in the project, wearing what it wears.
    fn save_as_model3(&mut self, id: EntityId) {
        let own = self.world.get(id).and_then(|entity| {
            let shape = entity.in3d.as_deref()?.shape.clone()?;
            Some((entity.name.clone(), shape))
        });
        let Some((name, shape)) = own else {
            return;
        };
        let Some(block) = shape.block() else {
            return;
        };
        let materials: BTreeMap<String, String> =
            self.material_file_choices().into_iter().collect();
        let mut wears = BTreeMap::new();
        let sent: Vec<models::Sent> = parts(&block)
            .into_iter()
            .map(|part| {
                let key = shape.worn(part.wears);
                let named = materials.get(key).cloned();
                let material = named.unwrap_or_else(|| "Plain".to_string());
                // Two may be called the same.
                let material = game::names::free(&material, |name| wears.contains_key(name));
                wears.insert(material.clone(), key.to_string());
                models::Sent {
                    material,
                    colour: if part.wears == 0 {
                        shape.colour
                    } else {
                        [1.0; 3]
                    },
                    corners: part
                        .corners
                        .iter()
                        .map(|(at, out, [right, up])| (*at, *out, [*right, -up]))
                        .collect(),
                    triangles: part.each,
                }
            })
            .collect();
        wears.retain(|_, key| !key.is_empty());
        let Some(library) = &mut self.library else {
            self.message = Some("Open a project first: models are kept in it".to_string());
            return;
        };
        // A name code can use.
        let stem: String = name.chars().filter(|c| c.is_alphanumeric()).collect();
        let starts = stem.starts_with(|c: char| c.is_alphabetic());
        let stem = if starts { stem } else { format!("Block{stem}") };
        let place = |stem: &str| format!("{MODELS}/{stem}.glb");
        let stem = game::names::free(&stem, |stem| library.at(&place(stem)).is_some());
        let path = place(&stem);
        let bytes = models::write_glb(&stem, &sent);
        if let Err(why) = crate::files::write_whole(&library.root().join(&path), bytes) {
            self.message = Some(format!("Couldn't make {stem}: {why}"));
            return;
        }
        library.rescan();
        let is = ModelIs {
            materials: wears,
            ..ModelIs::default()
        };
        if let Err(why) = library.set_model(&path, &is) {
            self.message = Some(format!(
                "Made {stem}, but it couldn't keep its materials: {why}"
            ));
            return;
        }
        self.message = Some(format!(
            "Made the model {stem}: it's in the Library's models"
        ));
    }
}

/// `block`, worn as `worn` has it and standing at `stands`, as one beside `made`, of `shape`
/// at `place`: its pictures stay as they lay. None if there's no room for its materials.
fn brought(
    shape: &mut Shape3,
    made: &Block,
    place: &Place3,
    (worn, block, stands): (&Shape3, &Block, &Place3),
) -> Option<Block> {
    let mut here = block.clone();
    for at in &mut here.corners {
        let there = stands.point(at.map(|v| v as f32));
        *at = place.into_own(there).map(f64::from);
    }
    here.from = made.from;
    let bigger = stands.size / place.size.max(f32::EPSILON);
    for n in 0..here.faces.len() {
        let corner = here.faces[n].corners().next()?;
        let was = block.lies(n, block.corners[corner as usize]);
        here.faces[n].laid.size *= bigger;
        let is = here.lies(n, here.corners[corner as usize]);
        let face = &mut here.faces[n];
        for k in 0..2 {
            face.laid.moved[k] += is[k] - was[k];
        }
        face.wears = shape.number_of(worn.worn(face.wears))?;
    }
    Some(here)
}

#[cfg(test)]
#[path = "block_card3d_tests.rs"]
mod tests;
