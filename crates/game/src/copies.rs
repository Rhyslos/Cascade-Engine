//! Copies of saved entities: an entity linked to an `.entity` file, which
//! holds one entity at the top and its children.
//!
//! A copy is a real entity in its level, with a [`Link`] to its file. Its
//! children come from the file, grafted in when the level opens
//! ([`World::graft`]) and marked as such (`Entity::in_copy`), so a level
//! never saves them: change the file, and every copy changes. What a copy
//! changed itself is its own ([`Link::own`]): its place, size, turn,
//! facing and name always, and the parts listed, which it keeps whatever
//! the file says. Anything else comes from the file.

use crate::world::{EntityId, World};
use std::collections::BTreeMap;

/// A part of an entity a copy can have as its own, rather than its file's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// Its look: picture, piece, tint, clips.
    Look,
    /// Its tile map.
    Tiles,
    /// Its collider.
    Collider,
    /// Its camera.
    Camera,
    /// Its parallax layer.
    Parallax,
    /// Its trigger zone.
    Zone,
    /// Its projectile.
    Projectile,
    /// Its skeleton.
    Skeleton,
    /// Its effect.
    Effect,
    /// Its path.
    Path,
    /// The path it follows.
    Follows,
    /// Its camera area.
    CameraArea,
    /// Its ready-made character.
    Character,
    /// Its text in the world.
    Text,
    /// Its components written in code, with their values, as one part.
    Code,
    /// Its tags.
    Tags,
    /// How it's drawn: its draw layer, order and sort point.
    Draw,
}

impl Part {
    /// Every part, in order.
    pub const ALL: [Part; 17] = [
        Part::Look,
        Part::Tiles,
        Part::Collider,
        Part::Camera,
        Part::Parallax,
        Part::Zone,
        Part::Projectile,
        Part::Skeleton,
        Part::Effect,
        Part::Path,
        Part::Follows,
        Part::CameraArea,
        Part::Character,
        Part::Text,
        Part::Code,
        Part::Tags,
        Part::Draw,
    ];

    /// Its name, in a level file.
    pub fn word(self) -> &'static str {
        match self {
            Part::Look => "look",
            Part::Tiles => "tiles",
            Part::Collider => "collider",
            Part::Camera => "camera",
            Part::Parallax => "parallax",
            Part::Zone => "zone",
            Part::Projectile => "projectile",
            Part::Skeleton => "skeleton",
            Part::Effect => "effect",
            Part::Path => "path",
            Part::Follows => "follows",
            Part::CameraArea => "camera area",
            Part::Character => "character",
            Part::Text => "text",
            Part::Code => "code",
            Part::Tags => "tags",
            Part::Draw => "draw",
        }
    }

    /// The part a level file's name is, if any.
    pub fn named(word: &str) -> Option<Part> {
        // A projectile was called a shot when it was made.
        let word = if word == "shot" { "projectile" } else { word };
        Part::ALL.into_iter().find(|p| p.word() == word)
    }
}

/// A copy's link to its saved entity file.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Link {
    /// The file, by its Library ID.
    pub file: String,
    /// The parts it has as its own, kept whatever the file says.
    pub own: Vec<Part>,
}

impl World {
    /// Makes `onto` a copy of the entity `root` of `from` (a saved entity
    /// file's world): each part it doesn't have as its own is the file's,
    /// and `root`'s children are grafted under it, marked as from its file.
    /// A camera or anything else in the file pointing at the file's own
    /// entities points at the copy's. The file's entities, by the copy's.
    pub fn graft(
        &mut self,
        from: &World,
        root: EntityId,
        onto: EntityId,
    ) -> BTreeMap<EntityId, EntityId> {
        let mut made = BTreeMap::new();
        let Some(top) = from.get(root) else {
            return made;
        };
        made.insert(root, onto);
        let own = self
            .get(onto)
            .and_then(|e| e.link.as_ref())
            .map(|l| l.own.clone())
            .unwrap_or_default();
        if let Some(copy) = self.get_mut(onto) {
            if !own.contains(&Part::Look) {
                copy.look.clone_from(&top.look);
            }
            if !own.contains(&Part::Tiles) {
                copy.tiles.clone_from(&top.tiles);
            }
            if !own.contains(&Part::Collider) {
                copy.collider.clone_from(&top.collider);
            }
            if !own.contains(&Part::Camera) {
                copy.camera = top.camera.clone();
            }
            if !own.contains(&Part::Parallax) {
                copy.parallax = top.parallax;
            }
            if !own.contains(&Part::Zone) {
                copy.zone.clone_from(&top.zone);
            }
            if !own.contains(&Part::Projectile) {
                copy.projectile.clone_from(&top.projectile);
            }
            if !own.contains(&Part::Skeleton) {
                copy.skeleton.clone_from(&top.skeleton);
            }
            if !own.contains(&Part::Effect) {
                copy.effect.clone_from(&top.effect);
            }
            if !own.contains(&Part::Path) {
                copy.path.clone_from(&top.path);
            }
            if !own.contains(&Part::Follows) {
                copy.follows.clone_from(&top.follows);
            }
            if !own.contains(&Part::CameraArea) {
                copy.camera_area = top.camera_area;
            }
            if !own.contains(&Part::Character) {
                copy.character.clone_from(&top.character);
            }
            if !own.contains(&Part::Text) {
                copy.text.clone_from(&top.text);
            }
            if !own.contains(&Part::Code) {
                copy.code.clone_from(&top.code);
            }
            if !own.contains(&Part::Draw) {
                copy.draw.clone_from(&top.draw);
            }
            // Tags a copy came with that its file hasn't are its own: a level
            // saved before tags were a part kept a copy's tags itself.
            if !own.contains(&Part::Tags) && (copy.tags.is_empty() || copy.tags == top.tags) {
                copy.tags.clone_from(&top.tags);
            } else if !own.contains(&Part::Tags)
                && let Some(link) = copy.link.as_mut()
            {
                link.own.push(Part::Tags);
            }
        }
        let mut waiting: Vec<(EntityId, EntityId)> =
            top.children().iter().rev().map(|c| (*c, onto)).collect();
        while let Some((child, parent)) = waiting.pop() {
            let Some(entity) = from.get(child) else {
                continue;
            };
            let Some(local) = from.local(child) else {
                continue;
            };
            let id = self.spawn_child(parent, &entity.name, local);
            if let Some(copy) = self.get_mut(id) {
                // All of it, code and tags too: a file's child is the file's.
                copy.take_insides_of(entity);
                copy.in_copy = true;
            }
            made.insert(child, id);
            waiting.extend(entity.children().iter().rev().map(|c| (*c, id)));
        }
        // What pointed inside the file points inside the copy.
        for id in made.values() {
            if let Some(camera) = self.get_mut(*id).and_then(|e| e.camera.as_deref_mut()) {
                camera.follows = camera.follows.and_then(|f| made.get(&f).copied());
                camera.stay_inside = camera.stay_inside.and_then(|m| made.get(&m).copied());
            }
            if let Some(follows) = self.get_mut(*id).and_then(|e| e.follows.as_deref_mut()) {
                follows.path = follows.path.and_then(|p| made.get(&p).copied());
            }
        }
        made
    }

    /// The copies in the world, by their links: each entity with a link
    /// that isn't itself inside another copy.
    pub fn copies(&self) -> Vec<EntityId> {
        self.iter()
            .filter(|(_, e)| e.link.is_some() && !e.in_copy)
            .map(|(id, _)| id)
            .collect()
    }
}

#[cfg(test)]
#[path = "copies_tests.rs"]
mod tests;
