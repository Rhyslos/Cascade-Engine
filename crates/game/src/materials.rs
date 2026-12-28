//! Materials: what things are made of. How well a material grips and
//! bounces, what it weighs, and what's felt and heard as something made of
//! it is hit or slides. The project has a list of them; a collider's and a
//! tile's is chosen by name.

use crate::colliders::{Collider, FASTEST_ALONG, HEAVIEST_UNIT, MOST_GRIP, Surface};
use crate::world::{EntityId, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The most materials a project has.
pub const MOST_MATERIALS: usize = 256;
/// How fast a soft, a middling and a hard hit are as made, in units a second.
pub const HIT_SPEEDS: [f32; 3] = [2.0, 7.0, 14.0];
/// The ticks between two hits of one material that are felt.
const HIT_APART: u64 = 3;
/// How fast something slides to be heard, and to be heard fully.
pub(crate) const SLIDES: [f32; 2] = [0.6, 6.0];

/// What something is made of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Material {
    /// Its name, one game code can use.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// How well it grips: 0 is ice, 1 rubber.
    #[serde(with = "crate::short")]
    pub grip: f32,
    /// How much of its speed something bounces off with: 0 none, 1 all.
    #[serde(with = "crate::short")]
    pub bounce: f32,
    /// How hard it is to roll on.
    #[serde(with = "crate::short")]
    pub rolls: f32,
    /// How fast it carries what's on it along: a conveyor.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub along: f32,
    /// What each square unit of it weighs.
    #[serde(with = "crate::short")]
    pub heavy: f32,
    /// Its own grip and bounce count, whatever it meets.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wins: bool,
    /// The moments of a soft, a middling and a hard hit, by their files'
    /// keys; empty for none.
    #[serde(skip_serializing_if = "none_of")]
    pub hits: [String; 3],
    /// How fast each of those is at least, in units a second.
    #[serde(with = "crate::short", skip_serializing_if = "as_made")]
    pub speeds: Vec<f32>,
    /// The sound of something sliding on it or of it sliding, by its file's
    /// key; empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub slides: String,
    /// The moment of a foot coming down on it in a 3D level, by its file's key;
    /// empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub steps: String,
}

fn is_nothing(v: &f32) -> bool {
    *v == 0.0
}

fn none_of(hits: &[String; 3]) -> bool {
    hits.iter().all(String::is_empty)
}

fn as_made(speeds: &[f32]) -> bool {
    speeds == HIT_SPEEDS
}

impl Default for Material {
    fn default() -> Self {
        let made = Surface::default();
        Self {
            name: String::new(),
            grip: made.grip,
            bounce: made.bounce,
            rolls: made.rolls,
            along: made.along,
            heavy: made.heavy,
            wins: made.wins,
            hits: Default::default(),
            speeds: HIT_SPEEDS.to_vec(),
            slides: String::new(),
            steps: String::new(),
        }
    }
}

impl Material {
    /// The materials every project can start from.
    pub fn ready_made() -> Vec<Self> {
        let made = |name: &str, grip, bounce, rolls, heavy| Self {
            name: name.to_string(),
            grip,
            bounce,
            rolls,
            heavy,
            ..Self::default()
        };
        vec![
            made("Ice", 0.03, 0.0, 0.0, 0.9),
            made("Metal", 0.4, 0.1, 0.01, 4.0),
            Self {
                wins: true,
                ..made("Rubber", 1.0, 0.75, 0.03, 1.1)
            },
            made("Stone", 0.7, 0.05, 0.02, 2.5),
            made("Wood", 0.55, 0.15, 0.02, 0.7),
        ]
    }

    /// The moment of a hit at `speed`, if it's fast enough for one.
    pub fn hit_at(&self, speed: f32) -> Option<&str> {
        let mut reached = (0..3).filter(|n| self.speeds.get(*n).is_some_and(|s| speed >= *s));
        let hit = reached.next_back().map(|n| self.hits[n].as_str());
        hit.filter(|key| !key.is_empty())
    }

    /// It as what a collider is like to touch.
    pub fn surface(&self) -> Surface {
        Surface {
            material: self.name.clone(),
            grip: self.grip,
            bounce: self.bounce,
            rolls: self.rolls,
            along: self.along,
            wins: self.wins,
            heavy: self.heavy,
        }
    }
}

/// Why `material` can't be used as it is, if it can't.
pub fn material_problem(material: &Material) -> Option<String> {
    let within = |v: f32, least: f32, most: f32| (least..=most).contains(&v);
    let fine = within(material.grip, 0.0, MOST_GRIP)
        && within(material.bounce, 0.0, 1.0)
        && within(material.rolls, 0.0, MOST_GRIP)
        && within(material.along, -FASTEST_ALONG, FASTEST_ALONG)
        && within(material.heavy, 0.0, HEAVIEST_UNIT)
        && material.speeds.len() == 3
        && material.speeds.iter().all(|s| within(*s, 0.0, 1_000.0));
    (!fine).then(|| {
        format!(
            "the material {}'s numbers aren't ones it can have",
            material.name
        )
    })
}

/// The project's materials, by name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Materials(Arc<BTreeMap<String, Arc<Material>>>, Arc<Files>);

/// The names of those that are files of their own, by the files' keys, and the
/// other way round.
#[derive(Debug, Default, PartialEq)]
struct Files {
    names: BTreeMap<String, String>,
    keys: BTreeMap<String, String>,
}

impl Materials {
    /// `materials` by their names; one with numbers it can't have is left
    /// out.
    pub fn new(materials: &[Material]) -> Self {
        let fine = materials.iter().filter(|m| material_problem(m).is_none());
        let named = fine.map(|m| (m.name.clone(), Arc::new(m.clone())));
        Self(Arc::new(named.collect()), Arc::default())
    }

    /// `materials` and, in place of any called the same, those that are `files`
    /// of their own, each with its file's key.
    pub fn with_files(materials: &[Material], files: &[(String, Material)]) -> Self {
        let of_files = files.iter().map(|(_, m)| m);
        let all: Vec<Material> = materials.iter().chain(of_files).cloned().collect();
        let names = files.iter().map(|(key, m)| (key.clone(), m.name.clone()));
        let keys = files.iter().map(|(key, m)| (m.name.clone(), key.clone()));
        Self(
            Self::new(&all).0,
            Arc::new(Files {
                names: names.collect(),
                keys: keys.collect(),
            }),
        )
    }

    /// The one called `name`, or whose file's key that is.
    pub fn get(&self, name: &str) -> Option<&Arc<Material>> {
        self.0.get(self.called(name))
    }

    /// What the one with the key `named` is called: `named` itself if that's
    /// no file's key.
    pub fn called<'a>(&'a self, named: &'a str) -> &'a str {
        self.1.names.get(named).map_or(named, String::as_str)
    }

    /// The key of the file of the one called `name`, if it's a file.
    pub fn key_of(&self, name: &str) -> Option<&str> {
        self.1.keys.get(name).map(String::as_str)
    }

    /// Whether a foot coming down on any is felt.
    pub(crate) fn any_steps(&self) -> bool {
        self.0.values().any(|m| !m.steps.is_empty())
    }

    /// Whether any is heard sliding.
    pub(crate) fn any_slides(&self) -> bool {
        self.0.values().any(|m| !m.slides.is_empty())
    }

    /// What a collider with `surface` is like to touch: its material's
    /// numbers, or its own; one it's carried along by is always its own's
    /// when it has one.
    pub fn felt(&self, surface: Option<&Surface>) -> Surface {
        let Some(own) = surface else {
            return Surface::default();
        };
        match self.get(&own.material) {
            Some(material) => {
                let mut felt = material.surface();
                if own.along != 0.0 {
                    felt.along = own.along;
                }
                felt
            }
            None => own.clone(),
        }
    }
}

/// A hit that's felt: a material's moment, where, how strong, and on whom.
#[derive(Debug, Clone, PartialEq)]
pub struct Knocked {
    /// The moment, by its file's key.
    pub moment: String,
    /// Where, in the world.
    pub at: [f32; 2],
    /// Whose material.
    pub on: EntityId,
}

/// The hits being felt: when each material last was.
#[derive(Debug, Clone, Default)]
pub(crate) struct Felt {
    last: BTreeMap<String, u64>,
    /// This tick's hardest of each: how fast, and what's played.
    now: BTreeMap<String, (f32, Knocked)>,
}

impl World {
    /// The project's materials.
    pub fn materials(&self) -> &Materials {
        &self.materials
    }

    /// Gives it the project's `materials`: everything's told to the physics
    /// again if they changed.
    pub fn set_materials(&mut self, materials: Materials) {
        if self.materials != materials {
            self.materials = materials;
            self.forget_told();
        }
    }

    /// What the tile of `id` in the cell `cell` is like to touch: its own
    /// material's, or its map's.
    pub(crate) fn felt_at(&self, id: EntityId, cell: Option<(i32, i32)>) -> Surface {
        let Some(entity) = self.get(id) else {
            return Surface::default();
        };
        let map = entity.tiles.as_deref().zip(cell);
        let tile = map.and_then(|(map, cell)| map.tile(map.get(cell)?));
        let own = tile.and_then(|t| self.materials.get(&t.material));
        match own {
            Some(material) => material.surface(),
            None => self
                .materials
                .felt(entity.collider.as_ref().and_then(|c| c.surface.as_deref())),
        }
    }

    /// What `id` is made of at `at`: its tile's material there, or its own;
    /// empty for none.
    pub(crate) fn material_there(&self, id: EntityId, at: [f32; 2], per_unit: f32) -> String {
        let map = self.get(id).and_then(|e| e.tiles.as_deref());
        let cell = map.and_then(|map| {
            let size = map.cell.map(|v| v as f32 / per_unit);
            Some(crate::tiles::cell_at(&self.world_transform(id)?, size, at))
        });
        self.felt_at(id, cell).material
    }

    /// What `id` stands on is made of, if that's a material: by its feet for
    /// something that walks, else the topmost tile under it that has one.
    pub fn ground_material(&self, id: EntityId, per_unit: f32) -> Option<String> {
        let feet = self.feet.get(&id).and_then(|f| f.on.as_ref());
        let named = |surface: Surface| Some(surface.material).filter(|m| !m.is_empty());
        if let Some(on) = feet {
            return named(self.felt_at(on.entity, on.cell));
        }
        if let Some((on, way)) = self.stands_on(id) {
            let mut contacts = self.contacts(id).into_iter();
            let at = contacts.find(|c| c.other == on && c.normal == way)?.point;
            let inside = [0, 1].map(|n| at[n] - way[n] * 0.05);
            let material = self.material_there(on, inside, per_unit);
            return Some(material).filter(|m| !m.is_empty());
        }
        let at = self.world_transform(id)?.position;
        self.floor_material(at, per_unit)
    }

    /// The material of the topmost tile at `at` that has one.
    fn floor_material(&self, at: [f32; 2], per_unit: f32) -> Option<String> {
        let mut found = None;
        for (id, entity) in self.iter() {
            let Some(map) = entity.tiles.as_deref() else {
                continue;
            };
            if map.tiles.iter().all(|t| t.material.is_empty()) {
                continue;
            }
            let Some(placed) = self.world_transform(id) else {
                continue;
            };
            let size = map.cell.map(|v| v as f32 / per_unit);
            let cell = crate::tiles::cell_at(&placed, size, at);
            let tile = map.get(cell).and_then(|name| map.tile(name));
            if let Some(tile) = tile.filter(|t| !t.material.is_empty()) {
                found = Some(tile.material.clone());
            }
        }
        found
    }

    /// Notes that something made of `material`, `id`'s, was hit at `at`, as
    /// fast as `speed`: only the hardest of each material is felt, and not
    /// every tick.
    pub(crate) fn feel_hit(&mut self, material: &str, id: EntityId, at: [f32; 2], speed: f32) {
        let Some(moment) = self.materials.get(material).and_then(|m| m.hit_at(speed)) else {
            return;
        };
        let knocked = Knocked {
            moment: moment.to_string(),
            at,
            on: id,
        };
        let felt = &mut self.felt_hits;
        if felt.now.get(material).is_none_or(|(s, _)| speed > *s) {
            felt.now.insert(material.to_string(), (speed, knocked));
        }
    }

    /// Has `moment` played at `at`, for `id` that came there at `speed`: of
    /// those in one tick, the hardest.
    pub(crate) fn play_felt(&mut self, moment: &str, id: EntityId, at: [f32; 2], speed: f32) {
        let knocked = Knocked {
            moment: moment.to_string(),
            at,
            on: id,
        };
        let felt = &mut self.felt_hits;
        if felt.now.get(moment).is_none_or(|(s, _)| speed > *s) {
            felt.now.insert(moment.to_string(), (speed, knocked));
        }
    }

    /// The hits felt in the tick `tick`.
    pub(crate) fn take_felt(&mut self, tick: u64) -> Vec<Knocked> {
        let felt = &mut self.felt_hits;
        let now = std::mem::take(&mut felt.now);
        let mut all = Vec::new();
        for (material, (_, knocked)) in now {
            let last = felt.last.get(&material);
            if last.is_none_or(|last| tick >= last + HIT_APART || tick < *last) {
                felt.last.insert(material, tick);
                all.push(knocked);
            }
        }
        all
    }
}

/// How loud something sliding at `speed` is: 0 to 1.
pub(crate) fn slide_loudness(speed: f32) -> f32 {
    ((speed - SLIDES[0]) / (SLIDES[1] - SLIDES[0])).clamp(0.0, 1.0)
}

/// How near something sliding is heard fully, and how far off not at all, in
/// units.
const HEARD: [f32; 2] = [4.0, 16.0];

impl World {
    /// Where `id` is heard, in 2D or 3D.
    pub(crate) fn heard_place(&self, id: EntityId) -> Option<[f32; 2]> {
        if self.in3d(id).is_some() {
            return self.heard_from3(id);
        }
        Some(self.world_transform(id)?.position)
    }

    /// What's heard sliding from `listener`: each its sound's key, and how
    /// loud and from which side.
    pub fn sliding_heard(&self, listener: [f32; 2]) -> Vec<(String, crate::placed_sounds::Heard)> {
        let mut heard = Vec::new();
        for (id, (sound, loud)) in &self.sliding {
            let at = self.heard_place(*id);
            let Some(at) = at else {
                continue;
            };
            let [dx, dy] = [0, 1].map(|n| at[n] - listener[n]);
            let near = (HEARD[1] - dx.hypot(dy)) / (HEARD[1] - HEARD[0]);
            if near > 0.0 {
                let one = crate::placed_sounds::Heard {
                    id: *id,
                    volume: loud * near.min(1.0),
                    pan: (dx / (HEARD[1] / 2.0)).clamp(-1.0, 1.0),
                };
                heard.push((sound.clone(), one));
            }
        }
        heard
    }
}

/// The material of `collider`, by name: empty for none.
pub(crate) fn material_of(collider: &Collider) -> &str {
    collider.surface.as_deref().map_or("", |s| &s.material)
}

#[cfg(test)]
#[path = "materials_tests.rs"]
mod tests;
