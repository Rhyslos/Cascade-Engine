//! Copies of saved entities: an entity linked to a `.centity` file, which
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
    /// Its light.
    Light,
    /// Its trail.
    Trail,
    /// Its sound.
    Sound,
    /// Its path.
    Path,
    /// The path it follows.
    Follows,
    /// Its camera area.
    CameraArea,
    /// Its ready-made character.
    Character,
    /// Its body.
    Body,
    /// Its Trace: a line that says what's first in its way.
    Trace,
    /// Its Joint: what holds its body to another's, or to a place.
    Joint,
    /// Its strands: a rope, grass or a cape, for looks alone.
    Strand,
    /// How it breaks: how hard a hit, into how many bits.
    Breaks,
    /// What it is in 3D, but for its place.
    In3d,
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
    pub const ALL: [Part; 26] = [
        Part::Look,
        Part::Tiles,
        Part::Collider,
        Part::Camera,
        Part::Parallax,
        Part::Zone,
        Part::Projectile,
        Part::Skeleton,
        Part::Effect,
        Part::Light,
        Part::Trail,
        Part::Sound,
        Part::Path,
        Part::Follows,
        Part::CameraArea,
        Part::Character,
        Part::Body,
        Part::Trace,
        Part::Joint,
        Part::Strand,
        Part::Breaks,
        Part::In3d,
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
            Part::Light => "light",
            Part::Trail => "trail",
            Part::Sound => "sound",
            Part::Path => "path",
            Part::Follows => "follows",
            Part::CameraArea => "camera area",
            Part::Character => "character",
            Part::Body => "body",
            Part::Trace => "trace",
            Part::Joint => "joint",
            Part::Strand => "strand",
            Part::Breaks => "breaks",
            Part::In3d => "in 3D",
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
    /// The file's links its top entity sends are added to `onto`'s own. A
    /// camera, a link or anything else in the file pointing at the file's
    /// own entities points at the copy's. The copy's entities, by the
    /// file's.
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
                copy.effect_off = top.effect_off;
            }
            if !own.contains(&Part::Light) {
                copy.light.clone_from(&top.light);
            }
            if !own.contains(&Part::Trail) {
                copy.trail.clone_from(&top.trail);
            }
            if !own.contains(&Part::Sound) {
                copy.sound.clone_from(&top.sound);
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
            if !own.contains(&Part::Body) {
                copy.body.clone_from(&top.body);
            }
            if !own.contains(&Part::Trace) {
                copy.trace.clone_from(&top.trace);
            }
            if !own.contains(&Part::Joint) {
                copy.joint.clone_from(&top.joint);
            }
            if !own.contains(&Part::Strand) {
                copy.strand.clone_from(&top.strand);
            }
            if !own.contains(&Part::Breaks) {
                copy.breaks.clone_from(&top.breaks);
            }
            if !own.contains(&Part::In3d)
                && let Some(theirs) = top.in3d.as_deref()
            {
                copy.in3d.get_or_insert_default().take_parts_of(theirs);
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
        let mapped = |links: &[crate::links::Link]| -> Vec<crate::links::Link> {
            let inside = links.iter().filter_map(|link| {
                let to = *made.get(&link.to)?;
                Some(crate::links::Link { to, ..link.clone() })
            });
            inside.collect()
        };
        let sent = mapped(&top.links);
        // What pointed inside the file points inside the copy.
        for id in made.values().filter(|id| **id != onto) {
            if let Some(entity) = self.get_mut(*id) {
                entity.links = mapped(&entity.links);
            }
        }
        if let Some(copy) = self.get_mut(onto) {
            for link in sent {
                if !copy.links.contains(&link) {
                    copy.links.push(link);
                }
            }
        }
        for (theirs, id) in &made {
            // Held by a place in the world, it's held as far from it there.
            let own = *id == onto && own.contains(&Part::Joint);
            if let Some(stood) = from.world_transform(*theirs).filter(|_| !own) {
                self.hang_as(*id, &stood);
            }
        }
        for id in made.values() {
            // What the copy has as its own points into its own world already.
            let theirs = |part| *id != onto || !own.contains(&part);
            let (camera, follows) = (theirs(Part::Camera), theirs(Part::Follows));
            let joint = theirs(Part::Joint);
            let Some(entity) = self.get_mut(*id) else {
                continue;
            };
            if let Some(kept) = entity.camera.as_deref_mut().filter(|_| camera) {
                kept.follows = kept.follows.and_then(|f| made.get(&f).copied());
                kept.stay_inside = kept.stay_inside.and_then(|m| made.get(&m).copied());
            }
            if let Some(kept) = entity.follows.as_deref_mut().filter(|_| follows) {
                kept.path = kept.path.and_then(|p| made.get(&p).copied());
            }
            if let Some(kept) = entity.joint.as_deref_mut().filter(|_| joint) {
                kept.to = kept.to.and_then(|to| made.get(&to).copied());
            }
        }
        // A path inside the copy isn't written with it, so one of its own
        // following none, or one taken away, follows the file's.
        let there = |id: &EntityId| self.get(*id).is_some();
        let path = self.get(onto).and_then(|e| e.follows.as_ref()?.path);
        let path = path.filter(there).or_else(|| {
            let theirs = top.follows.as_ref()?.path?;
            made.get(&theirs).copied()
        });
        if let Some(follows) = self.get_mut(onto).and_then(|e| e.follows.as_deref_mut()) {
            follows.path = path;
        }
        self.join_inside(onto);
        made
    }

    /// Takes away what [`World::graft`] put under `copy`, with the links it
    /// sends there, to graft its file again.
    pub fn ungraft(&mut self, copy: EntityId) {
        for id in self.having(crate::kinds::Kind::Joint) {
            let to = self.get(id).and_then(|e| e.joint.as_deref()?.to);
            let way = to.and_then(|to| self.way_into_copy(to));
            if let Some((_, down)) = way.filter(|(top, _)| *top == copy)
                && let Some(joint) = self.get_mut(id).and_then(|e| e.joint.as_mut())
            {
                (joint.to, joint.down) = (Some(copy), down);
            }
        }
        let children = self.get(copy).map(|e| e.children().to_vec());
        for child in children.unwrap_or_default() {
            if self.get(child).is_some_and(|e| e.in_copy) {
                self.despawn(child);
            }
        }
        let kept = self.get(copy).map(|e| {
            let there = e.links.iter().filter(|l| self.get(l.to).is_some());
            there.cloned().collect()
        });
        if let (Some(kept), Some(entity)) = (kept, self.get_mut(copy)) {
            entity.links = kept;
        }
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
