//! Things fastened to a bone of a model: a sword in a hand, a hat on a head, a
//! camera at the eyes. Each goes where its bone goes, turned as far as the bone
//! has turned from how it's at rest, so that one put straight in the editor is
//! straight on the model. What's fastened is in nobody's way.

use crate::in3d::{Place3, Turn3, V3, length};
use crate::kinds::Kind;
use crate::world::{EntityId, World};
use models::Rows;
use std::collections::BTreeMap;

/// A place or a way that changed by less than this is as it was.
const SAME: f32 = 1.0e-6;

/// How `rows` turns things, their size left out.
pub(crate) fn rows_turn(rows: &Rows) -> Turn3 {
    Turn3([0, 1, 2].map(|way| {
        let way = rows.map(|row| row[way]);
        let long = length(way).max(1.0e-12);
        way.map(|v| v / long)
    }))
}

/// Where what's fastened to a bone is, in the model: the bone being at `now`, and
/// at `rest` as the model's made.
pub(crate) fn hook(now: &Rows, rest: &Rows) -> Place3 {
    Place3 {
        at: now.map(|row| row[3]),
        turn: rows_turn(now).then(&rows_turn(rest).undone()),
        size: 1.0,
    }
}

fn same(a: &Place3, b: &Place3) -> bool {
    let near = |a: V3, b: V3| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= SAME);
    near(a.at, b.at) && a.turn.0.iter().zip(b.turn.0).all(|(a, b)| near(*a, b))
}

impl World {
    /// Whether `id`, or something it's under, is fastened to a bone.
    pub(crate) fn is_fastened3(&self, id: EntityId) -> bool {
        let mut on = Some(id);
        while let Some(at) = on {
            if self.hook3(at).is_some() {
                return true;
            }
            on = self.get(at).and_then(|entity| entity.parent());
        }
        false
    }

    /// Where the bone `id` is fastened to has it, in the model it's under.
    pub(crate) fn hook3(&self, id: EntityId) -> Option<&Place3> {
        // Nothing's looked for in most levels, and for most things in the others.
        if self.hooks3.is_empty() || self.in3d(id)?.bone.is_empty() {
            return None;
        }
        self.hooks3.get(&id)
    }

    /// Puts all that's fastened to bones where those are now, and finds what's
    /// there to hold: after models were moved, and as a level's worked on.
    pub fn follow_bones3(&mut self) {
        self.find_grips3();
        self.hang3();
    }

    /// Puts all that's fastened to bones where those are now.
    pub(crate) fn hang3(&mut self) {
        let fastened = self.having(Kind::OnBone3);
        if fastened.is_empty() && self.hooks3.is_empty() {
            return;
        }
        let mut to: BTreeMap<EntityId, Vec<(EntityId, String)>> = BTreeMap::new();
        for id in fastened {
            let bone = self.in3d(id).map(|is| is.bone.clone());
            let model = self.get(id).and_then(|entity| entity.parent());
            if let Some((model, bone)) = model.zip(bone) {
                to.entry(model).or_default().push((id, bone));
            }
        }
        let mut hooks = BTreeMap::new();
        for (model, fastened) in to {
            let Some(moves) = self.moves3(model).cloned() else {
                continue;
            };
            let skeleton = &moves.skeleton;
            let rest = skeleton.places(&skeleton.rest());
            let pose = self.pose3(model, 0.0);
            let now = pose.map(|pose| skeleton.places(&pose));
            let now = now.as_ref().unwrap_or(&rest);
            for (id, bone) in fastened {
                // On a bone that's gone it stays where the model is.
                if let Some(n) = moves.bone(&bone) {
                    hooks.insert(id, hook(&now[n], &rest[n]));
                }
            }
        }
        let was = std::mem::take(&mut self.hooks3);
        for (id, hook) in &mut hooks {
            match was.get(id) {
                Some(was) if same(was, hook) => *hook = *was,
                Some(_) => {}
                // It's in nobody's way from now on.
                None => self.mark(id.slot()),
            }
        }
        let gone: Vec<EntityId> = was
            .into_keys()
            .filter(|id| !hooks.contains_key(id))
            .collect();
        self.hooks3 = hooks;
        for id in gone {
            self.mark(id.slot());
        }
    }

    /// Fastens `what` to the bone `bone` of the model `id`, `at` a place and
    /// turned so from it, as the model's ways are at rest: it goes where that
    /// does till it's let go.
    pub fn fasten3(
        &mut self,
        id: EntityId,
        what: EntityId,
        bone: &str,
        (at, turn): (V3, V3),
    ) -> Result<(), String> {
        let Some(moves) = self.moves3(id) else {
            let name = self.get(id).map_or("It", |e| e.name.as_str());
            return Err(format!(
                "{name} has no model with bones, so nothing can be fastened to it."
            ));
        };
        if moves.bone(bone).is_none() {
            let name = self.get(id).map_or("It", |e| e.name.as_str());
            return Err(format!(
                "{name}'s model has no bone called {bone}: its page lists those it has."
            ));
        }
        if self.in3d(what).is_none() {
            return Err("what's fastened isn't in the level".into());
        }
        self.set_parent(what, Some(id)).map_err(|_| {
            "it can't be fastened to something that's under it, or to itself".to_string()
        })?;
        if let Some(is) = self.get_mut(what).and_then(|e| e.in3d.as_deref_mut()) {
            is.bone = bone.to_string();
            (is.position, is.turn) = (at, turn);
        }
        self.follow_bones3();
        Ok(())
    }

    /// Lets go of `what`, that was fastened to a bone: it stays where it is, on its
    /// own. Whether it was.
    pub fn unfasten3(&mut self, what: EntityId) -> bool {
        let is_on = self.in3d(what).is_some_and(|is| !is.bone.is_empty());
        let Some(place) = self.place3(what).filter(|_| is_on) else {
            return false;
        };
        if self.set_parent(what, None).is_err() {
            return false;
        }
        if let Some(is) = self.get_mut(what).and_then(|e| e.in3d.as_deref_mut()) {
            is.bone.clear();
            is.put(&place);
        }
        self.follow_bones3();
        true
    }
}

#[cfg(test)]
#[path = "fastened3_tests.rs"]
mod tests;
