//! Effects: particles, each a file of its own (`sparks.ceffect`, TOML)
//! made on the editor's Effects tab. An effect is emitters (one, for now),
//! each a fixed column of cards, in the order a particle goes through
//! them: Burst (how many start, once or every so often), Where (at the
//! effect, anywhere in a box round it, or over the whole view), Particle
//! (how long each lives, how fast and which way it starts, how big it is),
//! Gravity (a pull up or down), Sway (from side to side), Colour over life
//! (its colour from birth to death) and Look (square pixels, soft dots or
//! a picture of the project's, long along its way, drawn normally or
//! adding light).
//!
//! Effects are decoration: they never change the game. Their particles
//! come from their own random numbers, from a seed, so a preview looks the
//! same every time it plays. Everything is in the game's pixels, up as up,
//! from where the effect is.

use crate::random::Random;
use serde::{Deserialize, Serialize};

/// An effect file's extension.
pub const EXTENSION: &str = "ceffect";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes an effect file may have.
pub const MAX_BYTES: usize = 1 << 20;
/// The most particles a burst may start.
pub const MOST_IN_A_BURST: u32 = 2_000;
/// The most particles an emitter keeps at once: past it, a burst starts
/// only as many as there's room for.
pub const MOST_ALIVE: usize = 10_000;
/// The longest a particle may live, or a burst wait, in seconds.
pub const LONGEST: f32 = 60.0;
/// The shortest wait between bursts, in seconds.
pub const SHORTEST_WAIT: f32 = 0.01;
/// The fastest a particle may start, or gravity pull, in pixels a second
/// (a second each second, for gravity).
pub const FASTEST: f32 = 10_000.0;
/// The biggest a particle may be, in pixels.
pub const BIGGEST: f32 = 512.0;
/// The biggest box particles may start in, each way, in pixels.
pub const BIGGEST_BOX: f32 = 10_000.0;
/// The longest a particle may be along its way, times its size.
pub const MOST_LONG: f32 = 100.0;
/// How far past the view's edges an effect over the whole view reaches, in
/// pixels, so nothing appears or goes in sight of them.
pub const PAST_VIEW: f32 = 24.0;
/// The most colour stops a Colour over life card may have.
pub const MOST_STOPS: usize = 16;

/// Why an effect file can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectError(pub String);

impl std::fmt::Display for EffectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EffectError {}

/// An effect: its emitters.
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    /// Its emitters, drawn in order, the last in front.
    pub emitters: Vec<Emitter>,
    /// Baked: the seed it always plays from, so it plays the same way
    /// every time. Not baked, each play takes new random numbers.
    pub baked: Option<u64>,
}

impl Default for Effect {
    fn default() -> Self {
        Self {
            emitters: vec![Emitter::default()],
            baked: None,
        }
    }
}

impl Effect {
    /// The seed a play of it starts from: its baked one, or `fresh`.
    pub fn seed_or(&self, fresh: u64) -> u64 {
        self.baked.unwrap_or(fresh)
    }
}

/// An emitter: where particles start, as its cards say.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Emitter {
    /// Its name, as the Effects tab shows it.
    pub name: String,
    /// Whether it plays: one switched off starts nothing.
    #[serde(default = "yes")]
    pub on: bool,
    /// How many particles start, and when.
    #[serde(default)]
    pub burst: Burst,
    /// Where they start.
    #[serde(default, rename = "where", skip_serializing_if = "Where::is_point")]
    pub place: Where,
    /// How each particle starts.
    #[serde(default)]
    pub particle: Start,
    /// The pull on every particle.
    #[serde(default)]
    pub gravity: Gravity,
    /// Their sway from side to side.
    #[serde(default, skip_serializing_if = "Sway::is_none")]
    pub sway: Sway,
    /// Each particle's colour through its life.
    #[serde(default)]
    pub colour: ColourOverLife,
    /// How each particle is drawn.
    #[serde(default)]
    pub look: Look,
}

fn yes() -> bool {
    true
}

impl Default for Emitter {
    fn default() -> Self {
        Self {
            name: "Sparks".to_string(),
            on: true,
            burst: Burst::default(),
            place: Where::default(),
            particle: Start::default(),
            gravity: Gravity::default(),
            sway: Sway::default(),
            colour: ColourOverLife::default(),
            look: Look::default(),
        }
    }
}

/// The Burst card: how many particles start, once as the effect starts or
/// every so often.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Burst {
    /// How many start each time.
    pub count: u32,
    /// Seconds between bursts: none for once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<f32>,
}

impl Default for Burst {
    fn default() -> Self {
        Self {
            count: 20,
            every: None,
        }
    }
}

/// The Where card: where particles start.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "lowercase", tag = "from")]
pub enum Where {
    /// All at the effect.
    #[default]
    Point,
    /// Anywhere in a box, the effect at its middle.
    Box {
        /// Across and up, in pixels.
        size: [f32; 2],
    },
    /// Anywhere the game's camera sees, wherever the effect is, going with
    /// it as it moves: rain and snow.
    View,
}

impl Where {
    fn is_point(&self) -> bool {
        *self == Self::Point
    }
}

/// The Sway card: how particles go from side to side on their way, each
/// starting at a moment of its own.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sway {
    /// How far to each side, in pixels: 0 for none.
    pub far: f32,
    /// How long there and back takes, in seconds.
    pub every: f32,
}

impl Sway {
    fn is_none(&self) -> bool {
        self.far == 0.0
    }
}

impl Default for Sway {
    fn default() -> Self {
        Self {
            far: 0.0,
            every: 2.0,
        }
    }
}

/// The Particle card: each particle's start, each number picked anywhere
/// between its two ends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    /// How long it lives, in seconds.
    pub lifetime: [f32; 2],
    /// How fast it starts, in pixels a second.
    pub speed: [f32; 2],
    /// Which way it starts, in degrees anticlockwise from right (90 is up).
    pub direction: f32,
    /// How far either side of that it may start, all told, in degrees.
    pub spread: f32,
    /// How big it is, in pixels across.
    pub size: [f32; 2],
}

impl Default for Start {
    fn default() -> Self {
        Self {
            lifetime: [0.3, 0.6],
            speed: [40.0, 80.0],
            direction: 90.0,
            spread: 70.0,
            size: [2.0, 3.0],
        }
    }
}

/// The Gravity card: a pull up (more than 0) or down (less), in pixels a
/// second each second.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gravity {
    /// How hard it pulls.
    pub pull: f32,
}

impl Default for Gravity {
    fn default() -> Self {
        Self { pull: -120.0 }
    }
}

/// The Colour over life card: colours at points of a particle's life,
/// from its birth (0) to its death (1), blended between.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourOverLife {
    /// The colour stops, in order.
    #[serde(rename = "stop")]
    pub stops: Vec<ColourStop>,
}

impl Default for ColourOverLife {
    fn default() -> Self {
        Self {
            stops: vec![
                ColourStop {
                    at: 0.0,
                    colour: [1.0, 0.95, 0.75, 1.0],
                },
                ColourStop {
                    at: 0.35,
                    colour: [0.95, 0.76, 0.3, 1.0],
                },
                ColourStop {
                    at: 0.7,
                    colour: [0.9, 0.4, 0.3, 1.0],
                },
                ColourStop {
                    at: 1.0,
                    colour: [0.5, 0.5, 0.5, 0.0],
                },
            ],
        }
    }
}

/// A colour at a point of a particle's life.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourStop {
    /// Where, from birth (0) to death (1).
    pub at: f32,
    /// Its colour: red, green, blue and how solid, each 0 to 1.
    pub colour: [f32; 4],
}

impl ColourOverLife {
    /// The colour `share` of the way through a life: between the stops
    /// either side, the first's before it and the last's after; white
    /// with no stops.
    pub fn at(&self, share: f32) -> [f32; 4] {
        let stops = &self.stops;
        let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
            return [1.0; 4];
        };
        if share <= first.at {
            return first.colour;
        }
        if share >= last.at {
            return last.colour;
        }
        let next = stops
            .partition_point(|s| s.at <= share)
            .min(stops.len() - 1);
        let (a, b) = (stops[next.saturating_sub(1)], stops[next]);
        let t = if b.at - a.at > f32::EPSILON {
            ((share - a.at) / (b.at - a.at)).clamp(0.0, 1.0)
        } else {
            1.0
        };
        std::array::from_fn(|i| a.colour[i] + (b.colour[i] - a.colour[i]) * t)
    }
}

/// The Look card: how each particle is drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// Its shape.
    #[serde(default)]
    pub shape: Shape,
    /// The project's picture drawn, by its key, for [`Shape::Picture`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// How long it is along the way it goes, times its size, turned that
    /// way: 1 for as it is, upright.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub long: f32,
    /// How it's laid over what's behind.
    #[serde(default)]
    pub blend: Blend,
}

fn one() -> f32 {
    1.0
}

fn is_one(n: &f32) -> bool {
    *n == 1.0
}

impl Default for Look {
    fn default() -> Self {
        Self {
            shape: Shape::default(),
            picture: String::new(),
            long: 1.0,
            blend: Blend::default(),
        }
    }
}

/// A particle's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// A square of whole pixels: crisp, for pixel art.
    #[default]
    Square,
    /// A soft round dot, fading at its edge.
    Dot,
    /// A picture of the project's.
    Picture,
}

/// How a particle is laid over what's behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    /// Covering it, as solid as its colour.
    #[default]
    Normal,
    /// Adding its light to it: sparks and fire glow.
    Add,
}

impl Emitter {
    /// How long a round of it takes, in seconds: the time between bursts,
    /// or for a burst once, the longest a particle lives.
    pub fn length(&self) -> f32 {
        self.burst
            .every
            .unwrap_or(self.particle.lifetime[0].max(self.particle.lifetime[1]))
            .max(SHORTEST_WAIT)
    }
}

impl Effect {
    /// How long a round of it takes: its longest emitter's.
    pub fn length(&self) -> f32 {
        self.emitters
            .iter()
            .map(Emitter::length)
            .fold(SHORTEST_WAIT, f32::max)
    }

    /// Whether it plays for ever: an emitter on bursts again and again.
    pub fn repeats(&self) -> bool {
        self.emitters
            .iter()
            .any(|e| e.on && e.burst.every.is_some())
    }
}

/// A particle alive: where it is and how it moves, in the game's pixels
/// from where its effect is, up as up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    /// Where it is.
    pub at: [f32; 2],
    /// How fast it moves, in pixels a second each way.
    pub moving: [f32; 2],
    /// How long it's lived, in seconds.
    pub age: f32,
    /// How long it lives.
    pub life: f32,
    /// How big it is, in pixels across.
    pub size: f32,
    /// Where in its sway it started, from 0 to 1.
    pub sway: f32,
}

impl Particle {
    /// The way it goes, 1 long: none standing still.
    pub fn way(&self) -> Option<[f32; 2]> {
        let fast = self.moving[0].hypot(self.moving[1]);
        (fast > f32::EPSILON).then(|| self.moving.map(|v| v / fast))
    }

    /// Where it's seen: where it is, swayed as `emitter` says.
    pub fn seen(&self, emitter: &Emitter) -> [f32; 2] {
        let Sway { far, every } = emitter.sway;
        if far == 0.0 {
            return self.at;
        }
        let turns = self.age / every.max(SHORTEST_WAIT) + self.sway;
        [
            self.at[0] + far * (turns * std::f32::consts::TAU).sin(),
            self.at[1],
        ]
    }

    /// How far through its life it is, from 0 to 1.
    pub fn share(&self) -> f32 {
        (self.age / self.life.max(f32::EPSILON)).clamp(0.0, 1.0)
    }
}

/// An effect playing: each emitter's particles alive, from its own random
/// numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct Playing {
    /// Each emitter's particles, in the effect's order.
    pub particles: Vec<Vec<Particle>>,
    /// How long it's played, in seconds.
    pub time: f32,
    /// Each emitter's bursts so far.
    bursts: Vec<u32>,
    /// The size of the game's view, in pixels, for an effect over it all.
    pub view: [f32; 2],
    seed: u64,
    random: Random,
}

impl Playing {
    /// An effect starting, its random numbers from `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            particles: Vec::new(),
            time: 0.0,
            bursts: Vec::new(),
            view: [320.0, 180.0],
            seed,
            random: Random::new(seed),
        }
    }

    /// Starts it again from nothing, with the same random numbers.
    pub fn restart(&mut self) {
        self.again(self.seed);
    }

    /// Starts it again from nothing, its random numbers from `seed`.
    pub fn again(&mut self, seed: u64) {
        *self = Self {
            view: self.view,
            ..Self::new(seed)
        };
    }

    /// The seed its random numbers come from.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// How many particles are alive.
    pub fn alive(&self) -> usize {
        self.particles.iter().map(Vec::len).sum()
    }

    /// Whether it has finished: every burst made and every particle gone.
    /// One that repeats never finishes.
    pub fn finished(&self, effect: &Effect) -> bool {
        !effect.repeats()
            && self.alive() == 0
            && effect
                .emitters
                .iter()
                .enumerate()
                .all(|(at, e)| !e.on || self.bursts.get(at).copied().unwrap_or(0) > 0)
    }

    /// Plays `effect` on by `step` seconds: particles age, move and fall,
    /// those past their life go, and bursts due start new ones.
    pub fn step(&mut self, effect: &Effect, step: f32) {
        self.step_with(effect, step, true);
    }

    /// As [`Playing::step`], but none start: those alive live out their
    /// lives, and what was due meanwhile is passed over.
    pub fn step_ending(&mut self, effect: &Effect, step: f32) {
        self.step_with(effect, step, false);
    }

    /// Plays on through the longest life of an effect over the whole view,
    /// so it's all over it at once, as it is when it's been going a while.
    pub fn been_going(&mut self, effect: &Effect) {
        let over = |e: &&Emitter| e.on && e.place == Where::View && e.burst.every.is_some();
        let lives = effect.emitters.iter().filter(over);
        let longest = lives.fold(0.0, |most: f32, e| most.max(e.particle.lifetime[1]));
        for _ in 0..(longest / 0.1).ceil() as usize {
            self.step(effect, 0.1);
        }
    }

    fn step_with(&mut self, effect: &Effect, step: f32, starting: bool) {
        let step = step.clamp(0.0, 1.0);
        let count = effect.emitters.len();
        self.particles.resize_with(count, Vec::new);
        self.bursts.resize(count, 0);
        for (at, emitter) in effect.emitters.iter().enumerate() {
            let pull = emitter.gravity.pull;
            let alive = &mut self.particles[at];
            for p in alive.iter_mut() {
                p.age += step;
                p.moving[1] += pull * step;
                p.at[0] += p.moving[0] * step;
                p.at[1] += p.moving[1] * step;
            }
            alive.retain(|p| p.age < p.life);
        }
        self.time += step;
        for (at, emitter) in effect.emitters.iter().enumerate() {
            if !emitter.on {
                continue;
            }
            // A burst at the start, then every `every` seconds.
            let due = match emitter.burst.every {
                None => 1,
                Some(every) => (self.time / every.max(SHORTEST_WAIT)).floor() as u32 + 1,
            };
            while self.bursts[at] < due {
                // How long ago it was due: its particles have lived that long.
                let late = emitter
                    .burst
                    .every
                    .map_or(self.time, |every| {
                        self.time - self.bursts[at] as f32 * every.max(SHORTEST_WAIT)
                    })
                    .max(0.0);
                self.bursts[at] += 1;
                if starting {
                    self.burst(emitter, at, late.min(step));
                }
            }
        }
    }

    /// Starts one burst of `emitter`'s particles, `late` seconds old.
    fn burst(&mut self, emitter: &Emitter, at: usize, late: f32) {
        let room = MOST_ALIVE.saturating_sub(self.particles[at].len());
        let start = &emitter.particle;
        for _ in 0..(emitter.burst.count as usize).min(room) {
            let life = between(&mut self.random, start.lifetime);
            let speed = between(&mut self.random, start.speed);
            let way =
                (start.direction + (self.random.float() as f32 - 0.5) * start.spread).to_radians();
            let size = between(&mut self.random, start.size);
            let moving = [way.cos() * speed, way.sin() * speed];
            let mut anywhere = |[across, up]: [f32; 2]| {
                [across, up].map(|far| (self.random.float() as f32 - 0.5) * far)
            };
            let from = match emitter.place {
                Where::Point => [0.0, 0.0],
                Where::Box { size } => anywhere(size),
                Where::View => anywhere(self.view.map(|far| far + PAST_VIEW * 2.0)),
            };
            let sway = match emitter.sway.is_none() {
                true => 0.0,
                false => self.random.float() as f32,
            };
            let mut particle = Particle {
                at: from,
                moving,
                age: 0.0,
                life,
                size,
                sway,
            };
            if late > 0.0 {
                particle.age = late;
                particle.moving[1] += emitter.gravity.pull * late;
                particle.at = [from[0] + moving[0] * late, from[1] + moving[1] * late];
            }
            if particle.age < particle.life {
                self.particles[at].push(particle);
            }
        }
    }
}

/// Where a particle at `at` of an effect over the whole view is seen, with
/// the `view`'s middle at `middle`: one going out at an edge comes in at
/// the other, so the view is as full wherever it goes. All in pixels.
pub fn over_view(at: [f32; 2], middle: [f32; 2], view: [f32; 2]) -> [f32; 2] {
    std::array::from_fn(|n| {
        let whole = view[n] + PAST_VIEW * 2.0;
        (at[n] - middle[n] + whole / 2.0).rem_euclid(whole) - whole / 2.0 + middle[n]
    })
}

/// A number anywhere from `ends[0]` to `ends[1]`.
fn between(random: &mut Random, ends: [f32; 2]) -> f32 {
    ends[0] + (ends[1] - ends[0]) * random.float() as f32
}

#[derive(Serialize, Deserialize)]
struct File {
    format: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    baked: Option<u64>,
    #[serde(default, rename = "emitter")]
    emitters: Vec<Emitter>,
}

/// An effect's text, as its file holds it.
pub fn write(effect: &Effect) -> String {
    toml::to_string(&File {
        format: FORMAT,
        baked: effect.baked,
        emitters: effect.emitters.clone(),
    })
    .unwrap_or_default()
}

/// An effect file's text read, or why it can't be: damaged, newer, too
/// big, with no emitter or more than one (for now), or numbers that
/// aren't real or are out of range, each said in plain words.
pub fn read(text: &str) -> Result<Effect, EffectError> {
    let fail = |why: String| Err(EffectError(why));
    if text.len() > MAX_BYTES {
        return fail("it's bigger than 1 MB".to_string());
    }
    let file: File =
        toml::from_str(text).map_err(|e| EffectError(format!("it's damaged: {}", e.message())))?;
    if file.format > FORMAT {
        return fail("it was made by a newer Cascade Engine".to_string());
    }
    if file.emitters.len() != 1 {
        return fail(format!(
            "it has {} emitters: an effect has one for now",
            file.emitters.len()
        ));
    }
    for emitter in &file.emitters {
        let name = &emitter.name;
        let fine = |n: f32, low: f32, high: f32| n.is_finite() && (low..=high).contains(&n);
        let start = &emitter.particle;
        let problem = if emitter.burst.count > MOST_IN_A_BURST {
            Some(format!(
                "its Burst starts {} particles: it can start up to {MOST_IN_A_BURST}",
                emitter.burst.count
            ))
        } else if emitter
            .burst
            .every
            .is_some_and(|e| !fine(e, SHORTEST_WAIT, LONGEST))
        {
            Some(format!(
                "its Burst waits too long or too little between bursts: {SHORTEST_WAIT} to {LONGEST} seconds"
            ))
        } else if !start.lifetime.iter().all(|n| fine(*n, 0.0, LONGEST)) {
            Some(format!(
                "its particles live too long: up to {LONGEST} seconds"
            ))
        } else if !start.speed.iter().all(|n| fine(*n, -FASTEST, FASTEST)) {
            Some(format!(
                "its particles start too fast: up to {FASTEST} pixels a second"
            ))
        } else if !start.size.iter().all(|n| fine(*n, 0.0, BIGGEST)) {
            Some(format!("its particles are too big: up to {BIGGEST} pixels"))
        } else if !start.direction.is_finite() || !fine(start.spread, 0.0, 360.0) {
            Some("its particles' way or spread isn't a number of degrees it can use".to_string())
        } else if !fine(emitter.gravity.pull, -FASTEST, FASTEST) {
            Some(format!("its Gravity pulls too hard: up to {FASTEST}"))
        } else if matches!(emitter.place, Where::Box { size } if !size.iter().all(|n| fine(*n, 0.0, BIGGEST_BOX)))
        {
            Some(format!(
                "its Where has too big a box: up to {BIGGEST_BOX} pixels each way"
            ))
        } else if !fine(emitter.sway.far, 0.0, BIGGEST_BOX)
            || !fine(emitter.sway.every, SHORTEST_WAIT, LONGEST)
        {
            Some(format!(
                "its Sway goes too far or takes too long or too little: up to {BIGGEST_BOX} pixels, {SHORTEST_WAIT} to {LONGEST} seconds"
            ))
        } else if !fine(emitter.look.long, 1.0, MOST_LONG) {
            Some(format!("its particles are 1 to {MOST_LONG} times as long"))
        } else if emitter.colour.stops.len() > MOST_STOPS {
            Some(format!(
                "its Colour over life has more than {MOST_STOPS} stops"
            ))
        } else if !emitter
            .colour
            .stops
            .iter()
            .all(|s| fine(s.at, 0.0, 1.0) && s.colour.iter().all(|c| fine(*c, 0.0, 1.0)))
        {
            Some("its Colour over life has a stop or a colour out of 0 to 1".to_string())
        } else if !emitter.colour.stops.windows(2).all(|w| w[0].at <= w[1].at) {
            Some("its Colour over life has its stops out of order".to_string())
        } else {
            None
        };
        if let Some(why) = problem {
            return fail(format!("the emitter `{name}`: {why}"));
        }
    }
    Ok(Effect {
        emitters: file.emitters,
        baked: file.baked,
    })
}
