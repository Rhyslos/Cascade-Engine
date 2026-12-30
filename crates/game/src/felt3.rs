//! What a 3D level's things are made of, and where things are heard: a place in
//! space as the ear at the camera has it, in the two numbers sounds and moments
//! are placed by, so all of theirs works the same in 3D.

use crate::bodies3::Bodies3;
use crate::in3d::{V3, along, dot, length};
use crate::materials::{Materials, SLIDES, slide_loudness};
use crate::solid3::{Collider3, HEAVY};
use crate::world::{EntityId, World};

/// How far under something it's looked for what it stands on, in metres.
const UNDER: f32 = 0.3;
/// And over and under a foot's bone.
const TREADS: f32 = 0.35;

impl Materials {
    /// `own` with its material's numbers in place of its own; what it carries
    /// along is its own's when it carries anything. With no material of its own
    /// it's made of the one its shape has `worn`.
    pub(crate) fn felt3(&self, own: &Collider3, worn: &str) -> Collider3 {
        let mut felt = own.clone();
        if felt.material.is_empty() {
            felt.material = worn.to_string();
        }
        if let Some(material) = self.get(&felt.material).cloned() {
            felt.material.clone_from(&material.name);
            (felt.grip, felt.bounce) = (material.grip, material.bounce);
            (felt.rolls, felt.wins) = (material.rolls, material.wins);
            felt.heavy = material.heavy.clamp(HEAVY[0], HEAVY[1]);
            if own.along == [0.0; 3] {
                felt.along[0] = material.along;
            }
        }
        felt
    }

    /// What a cubic metre of something with `own` weighs, in tonnes.
    /// with a shape that's `worn` a material.
    pub fn heavy3(&self, own: &Collider3, worn: &str) -> f32 {
        self.felt3(own, worn).heavy
    }
}

impl World {
    /// Where a 3D level is heard from, as [`World::heard_at3`] has places: none
    /// in a flat one.
    pub fn ear3(&self) -> Option<[f32; 2]> {
        self.camera3().map(|_| [0.0; 2])
    }

    /// Where the level's heard from now: its camera.
    pub fn ear(&self) -> Option<[f32; 2]> {
        self.ear3().or_else(|| self.looking_at(0))
    }

    /// Where `at` is to an ear at the game's camera: how far to the right, and
    /// how far off besides, so it's as far away as it is.
    pub fn heard_at3(&self, at: V3) -> [f32; 2] {
        let Some(camera) = self.camera3().and_then(|id| self.place3(id)) else {
            return [at[0], at[1]];
        };
        let by = along(at, camera.at, -1.0);
        let right = dot(by, camera.turn.0[0]);
        let far = length(by);
        [right, (far * far - right * right).max(0.0).sqrt()]
    }

    /// Where the entity `id` in a 3D level is heard: anywhere in its area, if
    /// it has one, or from its place.
    pub(crate) fn heard_from3(&self, id: EntityId) -> Option<[f32; 2]> {
        let (is, place) = self.in3d(id).zip(self.place3(id))?;
        let camera = self.camera3().and_then(|id| self.place3(id));
        let near = is.area.as_deref().zip(camera).map(|(area, ear)| {
            let (middle, half) = area.room(&place);
            let middle = middle.near().three();
            let by = place.turn.back(along(ear.at, middle, -1.0));
            let half = half.three();
            let mut near = by;
            if area.is_ball() {
                let far = length(by).max(half[0]);
                near = by.map(|v| v * half[0] / far);
            } else {
                for (v, half) in near.iter_mut().zip(half) {
                    *v = v.clamp(-half, half);
                }
            }
            along(middle, place.turn.turn(near), 1.0)
        });
        Some(self.heard_at3(near.unwrap_or(place.at)))
    }

    /// The material file the shape of `id` wears, or most of its model does: by
    /// its key.
    pub fn worn3(&self, id: EntityId) -> Option<&str> {
        let is = self.in3d(id)?;
        if let Some(shape) = &is.shape {
            return Some(&shape.material)
                .filter(|m| !m.is_empty())
                .map(String::as_str);
        }
        if let Some(line) = &is.line {
            let own = line.along.first().map(|own| own.material.as_str());
            return own.filter(|material| !material.is_empty());
        }
        let known = self.known3(id)?;
        is.model.as_ref()?.wears(&known.is, known.shell.mostly())
    }

    /// The material `id` is made of in a 3D level.
    pub fn material3(&self, id: EntityId) -> Option<&str> {
        let own = self.in3d(id)?.collider.as_ref();
        let own = own.map(|c| c.material.as_str());
        let material = own.filter(|m| !m.is_empty()).or_else(|| self.worn3(id))?;
        Some(self.materials.called(material)).filter(|m| !m.is_empty())
    }

    /// Has `id` be made of the material called `name`, or of none, in a 3D
    /// level: its shape looks like it too, if that's a file with a look. Whether
    /// it has anything to be made of it.
    pub fn set_material3(&mut self, id: EntityId, name: &str) -> bool {
        let key = self.materials.key_of(name).unwrap_or(name).to_string();
        let looks = name.is_empty() || key != name;
        let Some(is) = self.get_mut(id).and_then(|e| e.in3d.as_deref_mut()) else {
            return false;
        };
        match (&mut is.shape, &mut is.collider) {
            (Some(shape), collider) if looks => {
                shape.material = key;
                if let Some(collider) = collider {
                    collider.material.clear();
                }
            }
            (_, Some(collider)) => collider.material = name.to_string(),
            _ => return false,
        }
        true
    }

    /// The material of the earth of the ground `id` at a place, if that has one.
    pub(crate) fn earth3(&self, id: EntityId, at: V3) -> Option<&str> {
        let ground = self.in3d(id)?.ground.as_deref()?;
        let [x, _, z] = self.place3(id)?.into_own(at);
        let material = &ground.earth_at(x, z)?.material;
        Some(self.materials.called(material)).filter(|m| !m.is_empty())
    }

    /// The material `id` is made of at a place in a 3D level.
    pub fn material_at3(&self, id: EntityId, at: V3) -> Option<&str> {
        self.earth3(id, at).or_else(|| self.material3(id))
    }

    /// What's under `id` in a 3D level is made of, if that's a material.
    pub fn ground_material3(&mut self, id: EntityId) -> Option<String> {
        let place = self.place3(id)?;
        let up = place.turn.0[1];
        let from = along(place.at, up, UNDER);
        let to = along(place.at, up, -UNDER);
        let found = self.line_all3(from, to, &[id][..]);
        let mut found = found.into_iter().filter(|hit| hit.id != id);
        let under = found.next()?;
        let material = self.material_at3(under.id, under.point);
        material.map(str::to_string)
    }

    /// The moment of a foot coming down at `at`, one of `id`'s: its file's key,
    /// if what's under it there has one.
    pub(crate) fn trodden3(&mut self, id: EntityId, at: V3) -> Option<String> {
        let up = self.place3(id)?.turn.0[1];
        let (from, to) = (along(at, up, TREADS), along(at, up, -TREADS));
        let found = self.line_all3(from, to, &[id][..]);
        let mut found = found.into_iter().filter(|hit| !self.is_family(id, hit.id));
        let under = found.next()?;
        let material = self
            .materials
            .get(self.material_at3(under.id, under.point)?)?;
        Some(material.steps.clone()).filter(|key| !key.is_empty())
    }

    /// Notes what's heard sliding in a 3D level.
    pub(crate) fn note_sliding3(&mut self, bodies: &Bodies3) {
        self.sliding.clear();
        if !self.materials.any_slides() {
            return;
        }
        for slide in bodies.space().sliding(SLIDES[0]) {
            let loud = slide_loudness(slide.speed);
            let sides = [(slide.a, slide.parts.0), (slide.b, slide.parts.1)];
            // Heard from what moves, of the two: loose things' names are the
            // lesser.
            let Some(on) = bodies.name_of(slide.a.min(slide.b)) else {
                continue;
            };
            for (key, part) in sides {
                let of = bodies.made_of(key, part);
                let Some(material) = of.and_then(|(_, name)| self.materials.get(name)) else {
                    continue;
                };
                if material.slides.is_empty() {
                    continue;
                }
                let heard = self.sliding.entry(on).or_default();
                if heard.1 < loud {
                    *heard = (material.slides.clone(), loud);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "felt3_tests.rs"]
mod tests;
