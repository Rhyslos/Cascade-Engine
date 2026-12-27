//! Sounds placed in a level: on an entity (a waterfall, a fire), always
//! playing or now and then, heard fully near it and fading to nothing
//! further off; or, on an entity with a trigger zone, everywhere in the
//! zone (a forest's birds). The game says which are heard and how
//! ([`World::sounds_heard`]); the editor plays them.

use crate::kinds::Kind;
use crate::world::{EntityId, World};

/// The furthest a placed sound may be heard, in units.
pub const FURTHEST: f32 = 500.0;
/// The shortest and longest wait between plays now and then, in seconds.
pub const WAITS: (f32, f32) = (0.1, 600.0);

/// When a placed sound plays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plays {
    /// Over and over.
    Always,
    /// Once every so often, somewhere between these many seconds after the
    /// last.
    NowAndThen([f32; 2]),
}

/// An entity's sound.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedSound {
    /// The sound, by its file's key.
    pub sound: String,
    /// When it plays.
    pub plays: Plays,
    /// How near it's heard as loud as it's made, in units.
    pub full: f32,
    /// How far off it fades to nothing, in units.
    pub reach: f32,
    /// Whether it plays: game code turns it on and off
    /// (`entity.soundOn`).
    pub on: bool,
}

impl PlacedSound {
    /// `sound`, always playing, heard across a room.
    pub fn new(sound: impl Into<String>) -> Self {
        Self {
            sound: sound.into(),
            plays: Plays::Always,
            full: 2.0,
            reach: 8.0,
            on: true,
        }
    }
}

/// A placed sound as it's heard now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heard {
    /// The entity it's on.
    pub id: EntityId,
    /// How loud, by how near: 0 to 1.
    pub volume: f32,
    /// To the left (-1) or right (1).
    pub pan: f32,
}

/// What's wrong with a placed sound, if anything.
pub fn sound_problem(sound: &PlacedSound) -> Option<String> {
    let near = |v: f32| (0.0..=FURTHEST).contains(&v);
    if !near(sound.full) || !near(sound.reach) {
        return Some(format!("it can be heard from 0 to {FURTHEST} units off"));
    }
    if let Plays::NowAndThen(waits) = sound.plays
        && !waits.iter().all(|w| (WAITS.0..=WAITS.1).contains(w))
    {
        return Some(format!(
            "it can wait from {} to {} seconds",
            WAITS.0, WAITS.1
        ));
    }
    None
}

/// How loud something `far` off is, heard fully within `full` and fading
/// evenly to nothing at `reach`: none past it.
fn loudness(far: f32, full: f32, reach: f32) -> Option<f32> {
    if far <= full {
        return Some(1.0);
    }
    (far < reach).then(|| 1.0 - (far - full) / (reach - full))
}

impl World {
    /// The placed sounds heard from `listener`, each how loud and from which
    /// side: only those that are on, and near enough. Looks at the entities
    /// with a sound alone, and at those too far off only as far as finding
    /// that out.
    pub fn sounds_heard(&self, listener: [f32; 2]) -> Vec<Heard> {
        let mut heard = Vec::new();
        for id in self.having(Kind::Sound) {
            let Some(entity) = self.get(id) else {
                continue;
            };
            let Some(sound) = entity.sound.as_deref().filter(|s| s.on) else {
                continue;
            };
            let Some(placed) = self.world_transform(id) else {
                continue;
            };
            // From the nearest of its zone, if it has one.
            let in_3d = entity
                .in3d
                .is_some()
                .then(|| self.heard_from3(id))
                .flatten();
            let zone = entity.zone.as_ref().filter(|_| in_3d.is_none());
            let at = match zone.map(|z| z.placed(&placed)) {
                Some(zone) if zone.contains(listener) => listener,
                Some(_) => match entity.zone.as_ref().and_then(|z| z.area(&placed)) {
                    Some([low, high]) => [
                        listener[0].clamp(low[0], high[0]),
                        listener[1].clamp(low[1], high[1]),
                    ],
                    None => placed.position,
                },
                None => in_3d.unwrap_or(placed.position),
            };
            let (dx, dy) = (at[0] - listener[0], at[1] - listener[1]);
            let reach = sound.reach.max(sound.full);
            if !(dx.abs() <= reach && dy.abs() <= reach) {
                continue;
            }
            if let Some(volume) = loudness(dx.hypot(dy), sound.full, reach) {
                heard.push(Heard {
                    id,
                    volume,
                    pan: (dx / (reach / 2.0).max(f32::EPSILON)).clamp(-1.0, 1.0),
                });
            }
        }
        heard
    }

    /// A place in `id`'s zone, by two chances from 0 to 1: where it stands
    /// when it has none.
    pub fn somewhere_in(&self, id: EntityId, chance: [f32; 2]) -> Option<[f32; 2]> {
        if self.in3d(id).is_some() {
            return self.heard_from3(id);
        }
        let placed = self.world_transform(id)?;
        let zone = self.get(id)?.zone.as_ref();
        let Some([low, high]) = zone.and_then(|z| z.area(&placed)) else {
            return Some(placed.position);
        };
        let at = [
            low[0] + (high[0] - low[0]) * chance[0],
            low[1] + (high[1] - low[1]) * chance[1],
        ];
        // In a corner outside a round or bent zone, its middle instead.
        let inside = zone.is_some_and(|z| z.placed(&placed).contains(at));
        Some(if inside {
            at
        } else {
            [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
        })
    }
}

#[cfg(test)]
#[path = "placed_sounds_tests.rs"]
mod tests;
