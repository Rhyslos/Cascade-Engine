//! Effects while the game plays: the particles of each entity's effect
//! (its Effect component), played again as each round ends, and of the
//! effects game code asked for with `Effects.play`, played once where it
//! asked and then let go. One over the whole view goes with the game's
//! camera, and has been going a while already in a level come to. They're decoration: the game's world never
//! holds them, nothing reads them back, and they're gone when it stops.
//! Each is stepped as the game's ticks run, so pausing pauses them.

use super::between::Between;
use game::effects::{self, Blend, Effect, Emitter, Met, Playing, Shape, Where};
use game::rays::{OneWay, Ray};
use game::world::{EntityId, World};
use render::{PictureId, Sprite};
use std::collections::HashMap;

/// How far in front of what stands beside them particles are drawn.
const IN_FRONT: f32 = 1_000.0;
/// How long after a level's come to an effect turned on has been going a
/// while already, in seconds: game code needs a tick or two to say so.
const ARRIVING: f32 = 0.1;
/// The most effects started by other effects' particles at once.
const MOST_STARTED: usize = 256;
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
    /// Effects playing at a place, once.
    loose: Vec<Loose>,
    /// What the game's camera sees: its middle, in units, and its size, in
    /// pixels.
    sees: Option<([f32; 2], [f32; 2])>,
    /// How long the level's been played, in seconds, since it was come to.
    here: f32,
    /// The seed the next effect plays from: each looks its own.
    next_seed: u64,
}

/// An effect playing once at a place.
#[derive(Debug)]
struct Loose {
    /// Where, in the world.
    at: [f32; 2],
    /// Its file's ID.
    key: String,
    playing: Playing,
    /// Whether another effect's particle started it: it starts none itself.
    by_another: bool,
}

/// What blocks a particle of an effect playing at `origin`: the nearest on
/// its way in `world` that isn't `whose`, as rays find it. `sees` is what the
/// game's camera sees, in units and pixels.
fn ground_in<'a>(
    world: &'a mut World,
    per_unit: f32,
    origin: [f32; 2],
    whose: Option<EntityId>,
    sees: Option<([f32; 2], [f32; 2])>,
) -> impl FnMut(&Emitter, [f32; 2], [f32; 2]) -> Option<Met> + 'a {
    move |emitter, from, to| {
        let start = in_world(emitter, from, origin, sees, per_unit);
        let way = [(to[0] - from[0]) / per_unit, (to[1] - from[1]) / per_unit];
        let hit = world.ray(
            Ray {
                from: start,
                to: [start[0] + way[0], start[1] + way[1]],
                layers: emitter.hits.layers,
                one_way: OneWay::FromAbove,
                caster: whose,
                infinite: false,
            },
            per_unit,
        )?;
        Some(Met {
            at: [0, 1].map(|n| from[n] + (hit.point[n] - start[n]) * per_unit),
            faces: hit.normal,
        })
    }
}

/// Where a particle of `emitter`, `at` pixels from its effect at `origin`,
/// is in the world.
fn in_world(
    emitter: &Emitter,
    at: [f32; 2],
    origin: [f32; 2],
    sees: Option<([f32; 2], [f32; 2])>,
    per_unit: f32,
) -> [f32; 2] {
    match emitter.place {
        Where::View => {
            let (middle, view) = sees.unwrap_or_default();
            effects::over_view(at, middle.map(|v| v * per_unit), view).map(|v| v / per_unit)
        }
        _ => [origin[0] + at[0] / per_unit, origin[1] + at[1] / per_unit],
    }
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
    /// Those set to hit the ground meet what blocks a walker in it, a unit
    /// `per_unit` pixels. Gives back the names asked for that the project has
    /// no effect for.
    pub(crate) fn step(
        &mut self,
        world: &mut World,
        per_unit: f32,
        asked: Vec<game::bridge::EffectAsk>,
        seconds: f32,
    ) -> Vec<String> {
        let mut unknown = Vec::new();
        self.here += seconds;
        let arriving = self.here <= ARRIVING;
        let per_unit = per_unit.max(f32::EPSILON);
        let camera = self.sees;
        let sees = camera.map(|(_, size)| size);
        // What particles started: which, and where in the world.
        let mut started: Vec<(String, [f32; 2])> = Vec::new();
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
                    self.loose.push(Loose {
                        at: ask.at,
                        key,
                        playing,
                        by_another: false,
                    });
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
                    let at = world.world_transform(id).map_or([0.0; 2], |t| t.position);
                    let place = Place {
                        at,
                        whose: Some(id),
                        camera,
                        per_unit,
                    };
                    place.play_on(world, playing, effect, seconds, false, &mut started);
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
            let place = Place {
                at: world.world_transform(id).map_or([0.0; 2], |t| t.position),
                whose: Some(id),
                camera,
                per_unit,
            };
            place.play_on(world, playing, effect, seconds, true, &mut started);
            // Each round takes new random numbers, unless it's baked.
            if playing.finished(effect) {
                playing.again(effect.seed_or(fresh));
            }
        }
        let files = &self.files;
        let mut by_loose = Vec::new();
        self.loose.retain_mut(|loose| {
            let Some(effect) = files.get(&loose.key) else {
                return false;
            };
            let place = Place {
                at: loose.at,
                whose: None,
                camera,
                per_unit,
            };
            by_loose.clear();
            place.play_on(
                world,
                &mut loose.playing,
                effect,
                seconds,
                true,
                &mut by_loose,
            );
            if !loose.by_another {
                started.append(&mut by_loose);
            }
            !loose.playing.finished(effect)
        });
        let already = self.loose.iter().filter(|l| l.by_another).count();
        for (key, at) in started
            .into_iter()
            .take(MOST_STARTED.saturating_sub(already))
        {
            let fresh = self.seed();
            // One that goes on for ever would never leave: it isn't started.
            let Some(effect) = self.files.get(&key).filter(|e| !e.repeats()) else {
                continue;
            };
            let mut playing = Playing::new(effect.seed_or(fresh));
            playing.view = sees.unwrap_or(playing.view);
            self.loose.push(Loose {
                at,
                key,
                playing,
                by_another: true,
            });
        }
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
            .chain(self.loose.iter().map(|l| l.playing.alive()))
            .sum()
    }

    /// Every particle as a sprite, on its entity's draw layer and order (the
    /// default layer for an effect played at a place) and in front of what
    /// stands beside it: a
    /// `square` picture (one white pixel) for square pixels, the `dot`
    /// picture for soft dots, or the effect's picture, as `picture_of`
    /// finds it by its key (with its size), tinted its colour. A hidden
    /// entity's effect isn't drawn. `per_unit` is the game's pixels a unit;
    /// they're drawn as far back as `between` says, a tick being `tick`
    /// seconds.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sprites_between(
        &self,
        world: &World,
        per_unit: f32,
        between: &Between,
        tick: f32,
        square: PictureId,
        dot: PictureId,
        picture_of: impl Fn(&str) -> Option<(PictureId, [u32; 2])>,
    ) -> Vec<Sprite> {
        let per_unit = per_unit.max(f32::EPSILON);
        let mut sprites = Vec::new();
        let late = between.late(tick);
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
            for (n, (emitter, particles)) in
                effect.emitters.iter().zip(&playing.particles).enumerate()
            {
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
                let adds = emitter.look.blend == Blend::Add;
                for (which, p) in particles.iter().enumerate() {
                    let now = p.size_now(emitter);
                    let scale = now / across;
                    let mut at = p.seen(emitter);
                    if late > 0.0 && !p.rests {
                        at = [0, 1].map(|n| at[n] - p.moving[n] * late);
                    }
                    let centre = in_world(emitter, at, origin, self.sees, per_unit);
                    let tint = emitter.colour.at(p.share());
                    // Its trail, each piece a stretched pixel under it.
                    if emitter.trail.lasts > 0.0 {
                        for streak in playing.trail(emitter, n, which) {
                            let way = [0, 1].map(|n| streak.from[n] - streak.to[n]);
                            let long = way[0].hypot(way[1]);
                            let wide = now * streak.wide;
                            if long <= f32::EPSILON || wide <= f32::EPSILON {
                                continue;
                            }
                            let feet =
                                [0, 1].map(|n| centre[n] + (streak.to[n] - at[n]) / per_unit);
                            let mut tint = emitter.trail.colour.unwrap_or(tint);
                            tint[3] *= streak.solid;
                            sprites.push(drawn.on(Sprite {
                                scale: wide,
                                stretch: [1.0, long / wide],
                                rotation: (-way[0]).atan2(way[1]),
                                tint,
                                adds,
                                ..Sprite::new(square, feet)
                            }));
                        }
                    }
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
                        tint,
                        adds,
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
            let by = between.shift(world, *id);
            let at = [0, 1].map(|n| placed.position[n] + by[n]);
            draw(at, drawn, effect, playing);
        }
        for loose in &self.loose {
            if let Some(effect) = self.files.get(&loose.key) {
                draw(loose.at, loose_drawn, effect, &loose.playing);
            }
        }
        sprites
    }

    /// As [`Particles::sprites_between`], right on a tick.
    #[cfg(test)]
    pub(crate) fn sprites(
        &self,
        world: &World,
        per_unit: f32,
        square: PictureId,
        dot: PictureId,
        picture_of: impl Fn(&str) -> Option<(PictureId, [u32; 2])>,
    ) -> Vec<Sprite> {
        let on_it = Between::default();
        self.sprites_between(world, per_unit, &on_it, 0.0, square, dot, picture_of)
    }
}

/// Where an effect plays.
struct Place {
    /// Where, in the world.
    at: [f32; 2],
    /// Whose it is: its own colliders don't stop its particles.
    whose: Option<EntityId>,
    /// What the game's camera sees, in units and pixels.
    camera: Option<([f32; 2], [f32; 2])>,
    per_unit: f32,
}

impl Place {
    /// Plays `playing` on here by `seconds` in `world`, with new bursts if
    /// `starting`, adding what its particles started to `started`.
    fn play_on(
        &self,
        world: &mut World,
        playing: &mut Playing,
        effect: &Effect,
        seconds: f32,
        starting: bool,
        started: &mut Vec<(String, [f32; 2])>,
    ) {
        if effect.emitters.iter().any(|e| e.hits.on) {
            let mut ground = ground_in(world, self.per_unit, self.at, self.whose, self.camera);
            playing.step_with(effect, seconds, starting, Some(&mut ground));
        } else {
            playing.step_with(effect, seconds, starting, None);
        }
        for (emitter, at) in playing.take_started(effect) {
            started.push((
                emitter.another.effect.clone(),
                in_world(emitter, at, self.at, self.camera, self.per_unit),
            ));
        }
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
            particles.step(&mut world, 16.0, Vec::new(), 0.01);
            let (_, playing) = &particles.on_entities[&torch];
            seen.push(playing.particles[0].iter().map(|p| p.at).collect());
            // On past the round's end, so the next starts.
            for _ in 0..40 {
                particles.step(&mut world, 16.0, Vec::new(), 0.05);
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
            let mut world = World::default();
            let ask = game::bridge::EffectAsk {
                effect: "Puff".into(),
                at: [2.0, 3.0],
            };
            particles.step(&mut world, 16.0, vec![ask], 0.01);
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
        particles.step(&mut world, 16.0, Vec::new(), 0.01);
        assert_eq!(particles.alive(), 20);
        // Long after its sparks are gone, it has burst again.
        for _ in 0..100 {
            particles.step(&mut world, 16.0, Vec::new(), 0.05);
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
        particles.step(&mut world, 16.0, Vec::new(), 0.01);
        assert_eq!(particles.alive(), 0);
    }

    #[test]
    fn an_effect_game_code_asks_for_plays_once_and_goes() {
        let mut particles = Particles::default();
        particles.start(vec![("Sparks".into(), "k1".into(), sparks())]);
        let mut world = World::default();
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
        let unknown = particles.step(&mut world, 16.0, asked, 0.01);
        assert_eq!(unknown, ["Smoke"]);
        assert_eq!(particles.alive(), 20);
        for _ in 0..100 {
            particles.step(&mut world, 16.0, Vec::new(), 0.05);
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
        particles.step(&mut world, 16.0, vec![ask], 0.01);
        assert_eq!(particles.alive(), 40);
        particles.left_level();
        assert_eq!(particles.alive(), 0);
        // The effects are still known: the new level's play.
        particles.step(&mut world, 16.0, Vec::new(), 0.01);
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
        particles.step(&mut world, 16.0, Vec::new(), 0.02);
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
            particles.step(&mut world, 16.0, Vec::new(), 0.5);
        }
        assert_eq!(particles.alive(), 0);
        world.get_mut(sky).unwrap().effect_off = false;
        particles.step(&mut world, 16.0, Vec::new(), 0.02);
        assert_eq!(particles.alive(), 10);
    }

    /// Sparks falling fast onto ground a unit thick, its top at 0.
    fn over_ground(change: impl FnOnce(&mut Emitter)) -> (Particles, World) {
        let mut effect = Effect::default();
        let emitter = &mut effect.emitters[0];
        emitter.burst.count = 8;
        emitter.particle.speed = [0.0, 0.0];
        emitter.particle.lifetime = [2.0, 2.0];
        emitter.gravity.pull = -400.0;
        emitter.hits.on = true;
        emitter.hits.then = effects::Then::Stays;
        change(emitter);
        let mut splash = Effect::default();
        splash.emitters[0].burst.count = 1;
        let mut particles = Particles::default();
        particles.start(vec![
            ("Drops".into(), "k1".into(), effect),
            ("Splash".into(), "k2".into(), splash),
        ]);
        let mut world = World::default();
        let ground = world.spawn("Ground", Transform::at([0.0, -0.5]));
        world.get_mut(ground).unwrap().collider = Some(game::colliders::Collider::solid(
            game::colliders::Shape::Box {
                size: [20.0, 1.0],
                offset: [0.0, 0.0],
            },
        ));
        (particles, world)
    }

    #[test]
    fn particles_land_on_what_blocks_in_the_level_and_start_another_there() {
        let (mut particles, mut world) = over_ground(|e| {
            e.another.when = effects::When::Hits;
            e.another.effect = "k2".into();
        });
        let ask = game::bridge::EffectAsk {
            effect: "Drops".into(),
            at: [2.0, 1.0],
        };
        particles.step(&mut world, 16.0, vec![ask], 1.0 / 60.0);
        let mut most = 0;
        for _ in 0..60 {
            particles.step(&mut world, 16.0, Vec::new(), 1.0 / 60.0);
            most = most.max(particles.loose.len());
        }
        assert_eq!(most, 9, "a splash for each");
        let drops = particles.loose.iter().find(|l| !l.by_another).unwrap();
        assert!(
            drops.playing.particles[0]
                .iter()
                .all(|p| (p.at[1] + 16.0).abs() < 0.1),
            "on the ground's top, a unit under"
        );
        let splashes = particles.loose.iter().filter(|l| l.by_another);
        assert!(splashes.into_iter().all(|l| l.at[1].abs() < 0.01));
    }

    #[test]
    fn an_entity_s_particles_pass_its_own_collider_and_layers_not_ticked() {
        let lands = |change: fn(&mut Emitter), own: bool| {
            let (mut particles, mut world) = over_ground(change);
            let id = world.spawn("Torch", Transform::at([0.0, 1.0]));
            if own {
                // The ground as part of the torch itself, just as far under.
                let ground = world.iter().next().unwrap().0;
                let mut collider = world.get_mut(ground).unwrap().collider.take().unwrap();
                collider.shape = game::colliders::Shape::Box {
                    size: [20.0, 1.0],
                    offset: [0.0, -1.5],
                };
                world.get_mut(id).unwrap().collider = Some(collider);
            }
            world.get_mut(id).unwrap().effect = Some("k1".into());
            for _ in 0..60 {
                particles.step(&mut world, 16.0, Vec::new(), 1.0 / 60.0);
            }
            particles.on_entities[&id].1.particles[0][0].rests
        };
        assert!(lands(|_| (), false));
        assert!(!lands(|_| (), true), "its own never stops them");
        assert!(!lands(|e| e.hits.layers = 2, false), "ground's on layer 1");
        assert!(!lands(|e| e.hits.on = false, false));
    }

    #[test]
    fn a_trail_is_drawn_behind_each_particle_in_its_colour() {
        let (mut particles, mut world) = over_ground(|e| {
            e.hits.on = false;
            e.trail.lasts = 0.2;
            e.trail.colour = Some([0.0, 0.0, 1.0, 1.0]);
        });
        let ask = game::bridge::EffectAsk {
            effect: "Drops".into(),
            at: [0.0, 0.0],
        };
        particles.step(&mut world, 16.0, vec![ask], 1.0 / 60.0);
        for _ in 0..30 {
            particles.step(&mut world, 16.0, Vec::new(), 1.0 / 60.0);
        }
        let any = PictureId::nth(0);
        let drawn = particles.sprites(&world, 16.0, any, any, |_| None);
        let blue: Vec<_> = drawn
            .iter()
            .filter(|s| s.tint[2] == 1.0 && s.tint[0] == 0.0)
            .collect();
        assert!(blue.len() >= 8 * 5, "{} pieces", blue.len());
        assert!(blue.iter().all(|s| s.tint[3] < 1.0 && s.stretch[1] > 0.0));
    }
}
