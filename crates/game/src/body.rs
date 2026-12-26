//! The Body part: what makes an entity fall, stack, roll and be knocked
//! about, worked out by Cascade's own physics (`bodies.rs`). It's shaped by
//! its entity's collider and its children's. An entity without one that has
//! a collider stands still, or pushes what's in its way when something
//! moves it.

/// How a body moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Moves {
    /// It falls, and is pushed about by what it meets.
    #[default]
    Falls,
    /// Only code, paths and the like move it: it pushes what's in its way
    /// and is never pushed.
    ByHand,
    /// It never moves.
    Still,
}

impl Moves {
    /// Every one, in the order they're shown.
    pub const ALL: [Moves; 3] = [Moves::Falls, Moves::ByHand, Moves::Still];

    /// Its name, in a level file.
    pub fn word(self) -> &'static str {
        match self {
            Moves::Falls => "falls",
            Moves::ByHand => "by hand",
            Moves::Still => "still",
        }
    }

    /// The one a level file calls `word`.
    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.word() == word)
    }
}

/// The heaviest a body may be set to, and the most it may be pushed or
/// twisted all the time.
pub const HEAVIEST: f32 = 1_000_000.0;
/// The most a body's share of gravity may be, either way.
pub const MOST_GRAVITY: f32 = 100.0;
/// The quickest a body may slow down by itself.
pub const MOST_SLOWING: f32 = 1_000.0;
/// The fastest a body may go, in units a second.
pub const FASTEST: f32 = 400.0;

/// A body: its settings, and how it's moving while the game runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    /// How it moves.
    pub moves: Moves,
    /// On: it's part of the physics. Off: it's as if it had no body, nor
    /// its collider any place in the physics.
    pub on: bool,
    /// Its weight: none for its size times what each square unit weighs.
    pub weight: Option<f32>,
    /// Its share of the world's gravity: 0 floats, under 0 rises.
    pub gravity: f32,
    /// How quickly it slows down by itself, as in thick air: 1 loses about
    /// two thirds of its speed a second.
    pub slows: f32,
    /// How quickly it stops spinning by itself.
    pub spin_slows: f32,
    /// How hard the ground under it drags on it, in units a second each
    /// second: for a game seen from above, where nothing presses it down.
    pub drag: f32,
    /// A push it's always given, across and up: a rocket, a balloon.
    pub push: [f32; 2],
    /// A twist it's always given, anticlockwise.
    pub twist: f32,
    /// Never moved across, or up and down.
    pub lock: [bool; 2],
    /// Never turned: it stands upright.
    pub upright: bool,
    /// Fast: it never skips past other bodies, however fast it goes. It
    /// never does past what stands still.
    pub fast: bool,
    /// It falls asleep when it's still, until something wakes it.
    pub sleeps: bool,
    /// Its middle, from its entity's place: none for its shape's own.
    pub middle: Option<[f32; 2]>,
    /// How hard it is to turn: none for what its shape and weight make it.
    pub turning: Option<f32>,
    /// How fast it's going, across and up, while the game runs.
    pub moving: [f32; 2],
    /// How fast it's spinning, in radians a second, anticlockwise.
    pub spinning: f32,
    /// Asleep: still, and not worked out until something wakes it.
    pub asleep: bool,
    /// Game code holds it still by itself: it goes on as it was once it's let
    /// go.
    pub frozen: bool,
    /// Its number among all bodies, given as it's first met and saved with
    /// it, so a loaded game works them out in the same order: 0 before.
    pub born: u64,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            moves: Moves::Falls,
            on: true,
            weight: None,
            gravity: 1.0,
            slows: 0.0,
            spin_slows: 0.3,
            drag: 0.0,
            push: [0.0, 0.0],
            twist: 0.0,
            lock: [false, false],
            upright: false,
            fast: false,
            sleeps: true,
            middle: None,
            turning: None,
            moving: [0.0, 0.0],
            spinning: 0.0,
            asleep: false,
            frozen: false,
            born: 0,
        }
    }
}

impl Body {
    /// It as set on its card, with nothing of a game's run.
    pub fn settings(&self) -> Self {
        Self {
            moving: [0.0, 0.0],
            spinning: 0.0,
            asleep: false,
            frozen: false,
            born: 0,
            ..self.clone()
        }
    }

    /// Whether it falls and is on.
    pub fn is_loose(&self) -> bool {
        self.on && self.moves == Moves::Falls
    }
}

/// What's wrong with a body's settings, in words.
pub fn body_problem(body: &Body) -> Option<String> {
    let within = |v: f32, most: f32| v.is_finite() && v.abs() <= most;
    if body
        .weight
        .is_some_and(|w| !within(w, HEAVIEST) || w <= 0.0)
    {
        return Some(format!("its weight must be over 0 and at most {HEAVIEST}"));
    }
    if body.turning.is_some_and(|t| !t.is_finite() || t <= 0.0) {
        return Some("how hard it is to turn must be over 0".to_string());
    }
    if !within(body.gravity, MOST_GRAVITY) {
        return Some(format!(
            "its share of gravity must be from -{MOST_GRAVITY} to {MOST_GRAVITY}"
        ));
    }
    if [body.slows, body.spin_slows, body.drag]
        .iter()
        .any(|v| !within(*v, MOST_SLOWING) || *v < 0.0)
    {
        return Some(format!("its slowing must be from 0 to {MOST_SLOWING}"));
    }
    if body
        .push
        .iter()
        .chain([&body.twist])
        .any(|v| !within(*v, HEAVIEST))
    {
        return Some(format!("its push must be at most {HEAVIEST}"));
    }
    if body.moving.iter().any(|v| !v.is_finite()) || !body.spinning.is_finite() {
        return Some("its speed must be a number".to_string());
    }
    if body
        .middle
        .is_some_and(|m| m.iter().any(|v| !within(*v, crate::colliders::BIGGEST)))
    {
        return Some("its middle is too far from it".to_string());
    }
    None
}
