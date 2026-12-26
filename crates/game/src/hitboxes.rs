//! Hitboxes at work: each tick, each entity whose clip has hitboxes on the
//! frame showing finds the colliders they strike: those of things on the
//! hitbox's layers overlapping it by more than touching, never its own
//! family's. Game code is told what each strikes once a swing (from when
//! the hitbox comes on until it goes off), by the bridge.

use crate::clips::{Clips, Hitbox};
use crate::grid::Area;
use crate::world::{EntityId, World};
use std::collections::BTreeMap;

/// A hitbox striking something this tick.
#[derive(Debug, Clone, PartialEq)]
pub struct Strike {
    /// The entity whose hitbox it is.
    pub by: EntityId,
    /// The hitbox's name.
    pub hitbox: String,
    /// What it strikes.
    pub what: EntityId,
}

/// Whether two boxes overlap by more than touching.
fn overlap(a: &Area, b: &Area) -> bool {
    a[0][0] < b[1][0] && b[0][0] < a[1][0] && a[0][1] < b[1][1] && b[0][1] < a[1][1]
}

impl World {
    /// The hitboxes on at the game's time `now` (each entity's playing
    /// clip, from `clips` by its file's ID, at the frame it shows), each by
    /// its entity and name with its box in the world.
    pub fn hitboxes_on(
        &self,
        clips: &BTreeMap<String, Clips>,
        now: f64,
    ) -> Vec<(EntityId, Hitbox, Area)> {
        let mut on = Vec::new();
        for id in self.having(crate::kinds::Kind::Clips) {
            let Some(entity) = self.get(id) else {
                continue;
            };
            let Some(playing) = entity.look.as_ref().and_then(|l| l.clips.as_ref()) else {
                continue;
            };
            let Some(clip) = clips.get(&playing.file).and_then(|c| c.clip(&playing.clip)) else {
                continue;
            };
            if clip.hitboxes.is_empty() {
                continue;
            }
            let count = clip.frames(playing.facing).len();
            let frame = clip.frame_at(now - playing.started, count) as u32 + 1;
            let Some(mut placed) = self.world_transform(id) else {
                continue;
            };
            placed.flip_x ^= clip.flips(playing.facing);
            for hitbox in &clip.hitboxes {
                if hitbox.frames.contains(&frame) {
                    let area = crate::colliders::box_area(&placed, hitbox.size, hitbox.offset);
                    on.push((id, hitbox.clone(), area));
                }
            }
        }
        on
    }

    /// What the hitboxes `on` (from [`World::hitboxes_on`]) strike, in
    /// their order, then the order of what they strike.
    pub fn strikes(&mut self, on: &[(EntityId, Hitbox, Area)], per_unit: f32) -> Vec<Strike> {
        let mut found = Vec::new();
        for (by, hitbox, area) in on {
            let (by, area) = (*by, *area);
            let mut struck: Vec<EntityId> = self
                .blocks_in(area, per_unit)
                .into_iter()
                .filter(|b| {
                    b.cell.is_none()
                        && b.line.is_none()
                        && b.layers & hitbox.layers != 0
                        && overlap(&b.area, &area)
                        && self.real(b).is_none_or(|real| real.overlaps_area(&area))
                })
                .map(|b| b.entity)
                .filter(|what| !self.is_family(by, *what))
                .collect();
            struck.sort_unstable();
            struck.dedup();
            found.extend(struck.into_iter().map(|what| Strike {
                by,
                hitbox: hitbox.name.clone(),
                what,
            }));
        }
        found
    }
}
