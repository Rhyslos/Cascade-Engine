//! Effects while the game plays: the particles of each entity's effect
//! (its Effect component), played again as each round ends, and of the
//! effects game code asked for with `Effects.play`, played once where it
//! asked and then let go. One over the whole view goes with the game's
//! camera, and has been going a while already in a level come to. They're decoration: the game's world never
//! holds them, nothing reads them back, and they're gone when it stops.
//! Each is stepped as the game's ticks run, so pausing pauses them.

use game::effects::{self, Blend, Effect, Playing, Shape, Where};
use game::world::{EntityId, World};
use render::{PictureId, Sprite};
use std::collections::HashMap;

/// How far in front of what stands beside them particles are drawn.
const IN_FRONT: f32 = 1_000.0;
/// How long after a level's come to an effect turned on has been going a
/// while already, in seconds: game code needs a tick or two to say so.
const ARRIVING: f32 = 0.1;
/// The soft dot's picture's size, in pixels across.
pub(crate) const DOT: u32 = 16;

/// The particles playing.
#[derive(Debug, Default)]
pub(crate) struct Particles {
    /// The project's effects, by their files' IDs, read as the game started.
    files: HashMap<String, Effect>,
    /// Their IDs, by their names in game code.
    named: HashMap<String, String>,
    /// Each entity's effect playing, with its file's ID.
    on_entities: HashMap<EntityId, (String, Playing)>,
    /// Effects game code asked for: where, which, and how far on.
    loose: Vec<([f32; 2], String, Playing)>,
    /// What the game's camera sees: its middle, in units, and its size, in
    /// pixels.
    sees: Option<([f32; 2], [f32; 2])>,
    /// How long the level's been played, in seconds, since it was come to.
    here: f32,
    /// The seed the next effect plays from: each looks its own.
    next_seed: u64,
}

impl Particles {
    /// Starts afresh with the project's effects: `files` by their IDs and
    /// names in game code.
    pub(crate) fn start(&mut self, files: Vec<(String, String, Effect)>) {
        *self = Self::default();
        // Each Play's effects look their own.
        self.next_seed = super::effects_tab::fresh_seed();
        for (name, key, effect) in files {
            self.named.insert(name, key.clone());
            self.files.insert(key, effect);
        }
    }

    /// Lets every particle go and starts each entity's effect afresh: the
    /// game has gone to another level, or a saved game, whose entities
    /// aren't these, even where their IDs are the same.
    pub(crate) fn left_level(&mut self) {
        self.on_entities.clear();
        self.loose.clear();
        self.here = 0.0;
    }

    /// Lets every particle go: the game has stopped.
    pub(crate) fn stop(&mut self) {
        *self = Self::default();
    }

    /// The game's camera sees `size` pixels round `middle`.
    pub(crate) fn seen_by_camera(&mut self, middle: [f32; 2], size: [f32; 2]) {
        self.sees = Some((middle, size));
    }

    /// A seed for the next effect to start.
    fn seed(&mut self) -> u64 {
        self.next_seed = self.next_seed.wrapping_add(0x9e37_79b9);
        self.next_seed
    }

    /// Plays on by `seconds`: each entity in `world` with an effect plays
    /// its own (again from the start as each round ends), effects game
    /// code `asked` for start where it asked, and those finished go.
    /// Gives back the names asked for that the project has no effect for.
    pub(crate) fn step(
        &mut self,
        world: &World,
        asked: Vec<game::bridge::EffectAsk>,
        seconds: f32,
    ) -> Vec<String> {
        let mut unknown = Vec::new();
        self.here += seconds;
        let arriving = self.here <= ARRIVING;
        let sees = self.sees.map(|(_, size)| size);
        for ask in asked {
            // By its name in game code, or its file's key (a moment's).
            let by_key = || {
                self.files
                    .contains_key(&ask.effect)
                    .then(|| ask.effect.clone())
            };
            match self.named.get(&ask.effect).cloned().or_else(by_key) {
                Some(key) => {
                    let fresh = self.seed();
                    let seed = self.files.get(&key).map_or(fresh, |e| e.seed_or(fresh));
                    let mut playing = Playing::new(seed);
                    playing.view = sees.unwrap_or(playing.view);
                    self.loose.push((ask.at, key, playing));
                }
                None => unknown.push(ask.effect),
            }
        }
        let wearing: Vec<(EntityId, String)> = world
            .having(game::kinds::Kind::Effect)
            .into_iter()
            .filter_map(|id| Some((id, world.get(id)?.effect.clone()?)))
            .collect();
        self.on_entities.retain(|id, (key, _)| {
            let now = world.get(*id).and_then(|e| e.effect.as_ref());
            now == Some(key)
        });
        for (id, key) in wearing {
            if !self.files.contains_key(&key) {
                continue;
            }
            let fresh = self.seed();
            let Some(effect) = self.files.get(&key) else {
                continue;
            };
            if world.get(id).is_some_and(|e| e.effect_off) {
                // Turned off: those out live out their lives, then it's
                // afresh for when it's turned on.
                let ended = self.on_entities.get_mut(&id).is_some_and(|(_, playing)| {
                    playing.step_ending(effect, seconds);
                    playing.alive() == 0
                });
                if ended {
                    self.on_entities.remove(&id);
                }
                continue;
            }
            let (_, playing) = self.on_entities.entry(id).or_insert_with(|| {
                let mut playing = Playing::new(effect.seed_or(fresh));
                playing.view = sees.unwrap_or(playing.view);
                if arriving {
                    playing.been_going(effect);
                }
                (key.clone(), playing)
            });
            playing.view = sees.unwrap_or(playing.view);
            playing.step(effect, seconds);
            // Each round takes new random numbers, unless it's baked.
            if playing.finished(effect) {
                playing.again(effect.seed_or(fresh));
            }
        }
        let files = &self.files;
        self.loose.retain_mut(|(_, key, playing)| {
            let Some(effect) = files.get(key) else {
                return false;
            };
            playing.step(effect, seconds);
            !playing.finished(effect)
        });
        unknown
    }

    /// The pictures the project's effects draw their particles with
    /// (emitters shaped as "A picture"), by key: what's to be uploaded for
    /// them to show.
    pub(crate) fn pictures(&self) -> impl Iterator<Item = &str> {
        self.files.values().flat_map(|effect| {
            effect
                .emitters
                .iter()
                .filter(|e| e.look.shape == Shape::Picture && !e.look.picture.is_empty())
                .map(|e| e.look.picture.as_str())
        })
    }

    /// How many particles are alive.
    #[cfg(test)]
    pub(crate) fn alive(&self) -> usize {
        self.on_entities
            .values()
            .map(|(_, p)| p.alive())
            .chain(self.loose.iter().map(|(_, _, p)| p.alive()))
            .sum()
    }

    /// Every particle as a sprite, on its entity's draw layer and order (the
    /// default layer for an effect played at a place) and in front of what
    /// stands beside it: a
    /// `square` picture (one white pixel) for square pixels, the `dot`
    /// picture for soft dots, or the effect's picture, as `picture_of`
    /// finds it by its key (with its size), tinted its colour. A hidden
    /// entity's effect isn't drawn. `per_unit` is the game's pixels a unit.
    pub(crate) fn sprites(
        &self,
        world: &World,
        per_unit: f32,
        square: PictureId,
        dot: PictureId,
        picture_of: impl Fn(&str) -> Option<(PictureId, [u32; 2])>,
    ) -> Vec<Sprite> {
        let per_unit = per_unit.max(f32::EPSILON);
        let (middle, view) = self.sees.unwrap_or_default();
        let middle = middle.map(|v| v * per_unit);
        let mut sprites = Vec::new();
        let default = world.drawing().default;
        let default_by_feet = world
            .drawing()
            .layers
            .get(default)
            .is_none_or(|l| l.by_feet);
        let loose_drawn = crate::level_sprites::Drawn {
            layer: crate::level_sprites::layer_number(default, false),
            order: 0,
            depth: IN_FRONT,
            by_feet: default_by_feet,
        };
        let mut draw = |origin: [f32; 2],
                        drawn: crate::level_sprites::Drawn,
                        effect: &Effect,
                        playing: &Playing| {
            for (emitter, particles) in effect.emitters.iter().zip(&playing.particles) {
                // The picture, how many of its pixels are a particle's size
                // across, and how tall it is.
                let (picture, across, tall) = match emitter.look.shape {
                    Shape::Square => (square, 1.0, 1.0),
                    // The dot's soft edge reaches past the particle's size.
                    Shape::Dot => (dot, DOT as f32 / 2.0, DOT as f32),
                    Shape::Picture => match picture_of(&emitter.look.picture) {
                        Some((picture, [w, h])) => (picture, w.max(1) as f32, h as f32),
                        None => continue,
                    },
                };
                for p in particles {
                    let scale = p.size / across;
                    let at = p.seen(emitter);
                    let centre = match emitter.place {
                        Where::View => effects::over_view(at, middle, view).map(|v| v / per_unit),
                        _ => [origin[0] + at[0] / per_unit, origin[1] + at[1] / per_unit],
                    };
                    // Long, its picture's up is turned the way it goes.
                    let long = emitter.look.long;
                    let half = tall * scale * long / 2.0 / per_unit;
                    let way = if long > 1.0 { p.way() } else { None };
                    let (feet, rotation) = match way {
                        Some([x, y]) => {
                            ([centre[0] - x * half, centre[1] - y * half], (-x).atan2(y))
                        }
                        None => ([centre[0], centre[1] - half], 0.0),
                    };
                    sprites.push(drawn.on(Sprite {
                        scale,
                        stretch: [1.0, long],
                        rotation,
                        tint: emitter.colour.at(p.share()),
                        adds: emitter.look.blend == Blend::Add,
                        ..Sprite::new(picture, feet)
                    }));
                }
            }
        };
        for (id, (key, playing)) in &self.on_entities {
            if world.hidden(*id) {
                continue;
            }
            let (Some(effect), Some(placed)) = (self.files.get(key), world.world_transform(*id))
            else {
                continue;
            };
            // On its entity's draw layer at its order, in front of what
            // stands beside it.
            let drawn =
                world
                    .draw_place(*id)
                    .map_or(loose_drawn, |place| crate::level_sprites::Drawn {
                        depth: IN_FRONT,
                        ..crate::level_sprites::drawn_at(world, &place, None)
                    });
            draw(placed.position, drawn, effect, playing);
        }
        for (at, key, playing) in &self.loose {
            if let Some(effect) = self.files.get(key) {
                draw(*at, loose_drawn, effect, playing);
            }
        }
        sprites
    }
}

/// The soft dot's picture: white, solid in the middle and fading to
/// nothing at its edge, [`DOT`] pixels across, as RGBA bytes.
pub(crate) fn dot_picture() -> Vec<u8> {
    let mut bytes = Vec::with_capacity((DOT * DOT * 4) as usize);
    let middle = (DOT as f32 - 1.0) / 2.0;
    for y in 0..DOT {
        for x in 0..DOT {
            let far = ((x as f32 - middle).powi(2) + (y as f32 - middle).powi(2)).sqrt()
                / (DOT as f32 / 2.0);
            let solid = (1.0 - far).clamp(0.0, 1.0).powf(1.5);
            bytes.extend([255, 255, 255, (solid * 255.0).round() as u8]);
        }
    }
    bytes
}

/// Reads the project's effects for playing: each by its name in game code,
/// its file's ID, and the effect. Ones that can't be read are left out
/// (Problems says why).
pub(crate) fn project_effects(library: &crate::library::Library) -> Vec<(String, String, Effect)> {
    super::code_cards::effect_files(library)
        .into_iter()
        .filter_map(|(name, key)| {
            let id = crate::library::AssetId::parse(&key)?;
            let entry = library.get(&id)?;
            let text =
                crate::files::read_text(&library.full_path(entry), effects::MAX_BYTES).ok()?;
            Some((name, key, effects::read(&text).ok()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::world::Transform;

    fn sparks() -> Effect {
        Effect::default()
    }

    /// Where an entity's sparks are after each of a few rounds.
    fn rounds(effect: Effect) -> Vec<Vec<[f32; 2]>> {
        let mut particles = Particles::default();
        particles.start(vec![("Sparks".into(), "k1".into(), effect)]);
        let mut world = World::default();
        let torch = world.spawn("Torch", Transform::default());
        world.get_mut(torch).unwrap().effect = Some("k1".to_string());
        let mut seen = Vec::new();
        for _ in 0..3 {
            particles.step(&world, Vec::new(), 0.01);
            let (_, playing) = &particles.on_entities[&torch];
            seen.push(playing.particles[0].iter().map(|p| p.at).collect());
            // On past the round's end, so the next starts.
            for _ in 0..40 {
                particles.step(&world, Vec::new(), 0.05);
                if particles.on_entities[&torch].1.time < 0.05 {
                    break;
                }
            }
        }
        seen
    }

    #[test]
    fn each_round_is_new_unless_the_effect_is_baked() {
        let loose = rounds(sparks());
        assert_ne!(loose[0], loose[1], "a new round, new sparks");
        let baked = rounds(Effect {
            baked: Some(42),
            ..sparks()
        });
        assert_eq!(baked[0], baked[1], "baked: the same each round");
        assert_eq!(baked[1], baked[2]);
    }

    #[test]
    fn every_shape_of_particle_is_drawn_about_its_middle() {
        // Each shape, its picture's height in pixels.
        for (shape, tall) in [
            (Shape::Square, 1.0),
            (Shape::Dot, DOT as f32),
            (Shape::Picture, 30.0),
        ] {
            let mut effect = Effect::default();
            let emitter = &mut effect.emitters[0];
            emitter.look.shape = shape;
            emitter.particle.size = [16.0, 16.0];
            emitter.particle.speed = [0.0, 0.0];
            emitter.gravity.pull = 0.0;
            let mut particles = Particles::default();
            particles.start(vec![("Puff".into(), "k1".into(), effect)]);
            let world = World::default();
            let ask = game::bridge::EffectAsk {
                effect: "Puff".into(),
                at: [2.0, 3.0],
            };
            particles.step(&world, vec![ask], 0.01);
            let any = PictureId::nth(0);
            let sprites = particles.sprites(&world, 16.0, any, any, |_| Some((any, [20, 30])));
            let middle = sprites[0].position[1] + tall * sprites[0].scale / 2.0 / 16.0;
            assert!((middle - 3.0).abs() < 1e-5, "{shape:?} at {middle}");
        }
    }

    #[test]
    fn particles_drawn_as_a_picture_ask_for_their_picture() {
        let mut picture = sparks();
        picture.emitters[0].look.shape = Shape::Picture;
        picture.emitters[0].look.picture = "leaf".to_string();
        let mut particles = Particles::default();
        particles.start(vec![
            ("Sparks".into(), "k1".into(), sparks()),
            ("Leaves".into(), "k2".into(), picture),
        ]);
        assert_eq!(particles.pictures().collect::<Vec<_>>(), ["leaf"]);
    }

    #[test]
    fn an_entitys_effect_plays_again_and_again() {
        let mut particles = Particles::default();
        particles.start(vec![("Sparks".into(), "k1".into(), sparks())]);
        let mut world = World::default();
        let torch = world.spawn("Torch", Transform::at([3.0, 0.0]));
        world.get_mut(torch).unwrap().effect = Some("k1".to_string());
        particles.step(&world, Vec::new(), 0.01);
        assert_eq!(particles.alive(), 20);
        // Long after its sparks are gone, it has burst again.
        for _ in 0..100 {
            particles.step(&world, Vec::new(), 0.05);
        }
        assert!(particles.alive() > 0);
        // Its sprites stand round the entity, in front.
        let sprites =
            particles.sprites(&world, 16.0, PictureId::nth(0), PictureId::nth(1), |_| None);
        assert_eq!(sprites.len(), particles.alive());
        assert!(
            sprites
                .iter()
                .all(|s| (s.position[0] - 3.0).abs() < 10.0 && s.depth == IN_FRONT)
        );
        // Taken off, its particles go.
        world.get_mut(torch).unwrap().effect = None;
        particles.step(&world, Vec::new(), 0.01);
        assert_eq!(particles.alive(), 0);
    }

    #[test]
    fn an_effect_game_code_asks_for_plays_once_and_goes() {
        let mut particles = Particles::default();
        particles.start(vec![("Sparks".into(), "k1".into(), sparks())]);
        let world = World::default();
        let asked = vec![
            game::bridge::EffectAsk {
                effect: "Sparks".into(),
                at: [1.0, 2.0],
            },
            game::bridge::EffectAsk {
                effect: "Smoke".into(),
                at: [0.0, 0.0],
            },
        ];
        let unknown = particles.step(&world, asked, 0.01);
        assert_eq!(unknown, ["Smoke"]);
        assert_eq!(particles.alive(), 20);
        for _ in 0..100 {
            particles.step(&world, Vec::new(), 0.05);
        }
        assert_eq!(particles.alive(), 0);
        assert!(particles.loose.is_empty());
    }

    #[test]
    fn going_to_another_level_lets_every_particle_go() {
        let mut particles = Particles::default();
        particles.start(vec![("Sparks".into(), "k1".into(), sparks())]);
        let mut world = World::default();
        let torch = world.spawn("Torch", Transform::default());
        world.get_mut(torch).unwrap().effect = Some("k1".to_string());
        let ask = game::bridge::EffectAsk {
            effect: "Sparks".into(),
            at: [0.0, 0.0],
        };
        particles.step(&world, vec![ask], 0.01);
        assert_eq!(particles.alive(), 40);
        particles.left_level();
        assert_eq!(particles.alive(), 0);
        // The effects are still known: the new level's play.
        particles.step(&world, Vec::new(), 0.01);
        assert_eq!(particles.alive(), 20);
    }

    #[test]
    fn the_dot_is_solid_in_the_middle_and_clear_at_its_edge() {
        let dot = dot_picture();
        assert_eq!(dot.len(), (DOT * DOT * 4) as usize);
        let alpha = |x: u32, y: u32| dot[((y * DOT + x) * 4 + 3) as usize];
        assert!(alpha(DOT / 2, DOT / 2) > 200);
        assert_eq!(alpha(0, 0), 0);
    }

    #[test]
    fn over_the_view_an_effect_goes_with_the_camera_and_waits_when_off() {
        let mut world = World::default();
        let sky = world.spawn("Sky", Transform::default());
        world.get_mut(sky).unwrap().effect = Some("k1".to_string());
        let mut rain = Effect::default();
        rain.emitters[0].place = Where::View;
        rain.emitters[0].burst = effects::Burst {
            count: 10,
            every: Some(0.1),
        };
        rain.emitters[0].particle.lifetime = [2.0, 2.0];
        rain.emitters[0].look.long = 4.0;
        let mut particles = Particles::default();
        particles.start(vec![("Rain".to_string(), "k1".to_string(), rain)]);
        particles.seen_by_camera([500.0, 0.0], [320.0, 180.0]);
        particles.step(&world, Vec::new(), 0.02);
        assert!(particles.alive() > 150, "going a while already");
        let (square, dot) = (PictureId::nth(0), PictureId::nth(1));
        let drawn = particles.sprites(&world, 16.0, square, dot, |_| None);
        let near = |s: &Sprite| (s.position[0] - 500.0).abs() < 13.0 && s.position[1].abs() < 9.0;
        assert!(drawn.iter().all(near), "where the camera sees");
        assert!(drawn.iter().all(|s| s.stretch == [1.0, 4.0]));
        // Off, they live out their lives and no more come; on, it starts
        // from none.
        world.get_mut(sky).unwrap().effect_off = true;
        for _ in 0..5 {
            particles.step(&world, Vec::new(), 0.5);
        }
        assert_eq!(particles.alive(), 0);
        world.get_mut(sky).unwrap().effect_off = false;
        particles.step(&world, Vec::new(), 0.02);
        assert_eq!(particles.alive(), 10);
    }
}
