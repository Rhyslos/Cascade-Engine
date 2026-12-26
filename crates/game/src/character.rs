//! The ready-made character (Alpha 1): a part that walks, jumps and falls
//! well, set on its card, so a platformer needn't write it. Each tick,
//! before game code, every character on reads its input actions and moves
//! against colliders itself ([`World::run_characters`]):
//!
//! - **Moving:** it speeds up to its run speed and slows to a stop over
//!   the times set.
//! - **Jumping:** to a height in a time (gravity worked out from them);
//!   still jumping a moment after leaving an edge, and a press a moment
//!   before landing still counting; letting go early lowers the jump.
//! - **Falling:** no faster than its fastest fall.
//! - **Dropping through** one-way platforms with down and jump together.
//!
//! It moves with an axis action (Move, as a new project has it: across to
//! run, down with jump to drop through) and jumps with a button (Jump).
//!
//! Seen from above it walks every way instead, its look turned the way it
//! walks, playing its walking and standing clips.
//!
//! What it touched is kept, so game code's `isOnGround` reads it, and it
//! tells game code as it jumps and lands.

use crate::clips::Facing;
use crate::input::Frame;
use crate::moving::Touched;
use crate::world::{EntityId, World};

/// The fastest a character may run or fall, in units a second.
pub const FASTEST: f32 = 1_000.0;
/// The highest it may jump, in units.
pub const HIGHEST: f32 = 1_000.0;
/// The longest any of its times may be, in seconds.
pub const LONGEST: f32 = 10.0;

/// A character: its settings, and how it's moving while the game runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    /// Its top speed across, in units a second.
    pub run_speed: f32,
    /// Seconds from standing to its top speed: 0 at once.
    pub speed_up: f32,
    /// Seconds from its top speed to a stop: 0 at once.
    pub slow_down: f32,
    /// How high a jump goes, in units.
    pub jump_height: f32,
    /// Seconds a jump takes to its top.
    pub time_up: f32,
    /// Letting go of jump while rising lowers the jump.
    pub lower_jump: bool,
    /// Seconds after leaving an edge it can still jump.
    pub grace: f32,
    /// Seconds before landing a jump press still counts.
    pub early_press: f32,
    /// Its fastest fall, in units a second.
    pub fastest_fall: f32,
    /// The input action it moves with, by name: an axis, across for
    /// running (a stick part way runs part speed), held down with jump
    /// pressed to drop through one-way platforms.
    pub moves: String,
    /// The input action it jumps with, by name.
    pub jump: String,
    /// On: it moves itself. Off: it stays still for game code to move.
    pub on: bool,
    /// Top-down: it walks every way with its axis, with no jumping or
    /// falling, as in a game seen from above. Off: side-view, running
    /// across and jumping.
    pub top_down: bool,
    /// Top-down: its look faces the way it walks.
    pub turns: bool,
    /// Top-down: the clip of its look shown while it walks, by name; with
    /// one of the two empty, its clips are left to game code.
    pub walk_clip: String,
    /// Top-down: the clip shown while it stands.
    pub stand_clip: String,
    /// How high a step it climbs without jumping, in units. This and the
    /// next few only count by full movement.
    pub climbs: f32,
    /// The steepest slope it walks, in degrees: none for the project's.
    pub steepest: Option<f32>,
    /// It walks as fast along a slope as on level ground, not as fast across.
    pub even: bool,
    /// Its up is the way it's turned, for walking round a planet.
    pub leans: bool,
    /// The weight it can push along level ground: nothing heavier moves.
    pub pushes: f32,
    /// Its own weight: none for its size's.
    pub weight: Option<f32>,
    /// It stands firm: nothing shoves it.
    pub firm: bool,
    /// What it keeps of the speed of what it stood on, leaving it.
    pub keeps: Keeps,
    /// How fast it's moving, across and up, while the game runs.
    pub moving: [f32; 2],
    /// Seconds since it last stood on the ground.
    pub since_ground: f32,
    /// Seconds since jump was last pressed.
    pub since_press: f32,
    /// Rising from a jump, jump still held.
    pub rising: bool,
    /// What its last move touched; none before it has moved.
    pub touched: Option<Touched>,
    /// The speed its times are counted from: its run speed, or the speed
    /// it had when its run speed was set below that.
    pub from_speed: f32,
    /// A push from game code (`entity.push`), in units a second, slowing
    /// by [`PUSH_FADE`] on top of its own moving: knock-back. Side-view,
    /// only its part across: a push up goes into its fall at once.
    pub pushed: [f32; 2],
    /// The speed across it keeps in the air from what it left, in units a
    /// second.
    pub drift: f32,
    /// How fast the areas it's in blow it along, in units a second.
    pub blown: [f32; 2],
}

/// What of the speed of what it stood on a character keeps, leaving it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keeps {
    /// Its speed across, and up if it was rising.
    #[default]
    All,
    /// Only how fast it was rising.
    Up,
    /// None of it.
    Nothing,
}

impl Keeps {
    /// Every one, in the order they're shown.
    pub const ALL: [Keeps; 3] = [Keeps::All, Keeps::Up, Keeps::Nothing];

    /// Its name, in a level file.
    pub fn word(self) -> &'static str {
        match self {
            Keeps::All => "all",
            Keeps::Up => "up",
            Keeps::Nothing => "nothing",
        }
    }

    /// The one a level file calls `word`.
    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.word() == word)
    }
}

/// How fast a push slows, in units a second each second: a push of 10
/// lasts a quarter of a second and carries it 1.25 units.
pub const PUSH_FADE: f32 = 40.0;

/// The fastest push, in units a second either way.
pub const HARDEST_PUSH: f32 = 1_000.0;

impl Default for Character {
    fn default() -> Self {
        Self {
            run_speed: 6.0,
            speed_up: 0.08,
            slow_down: 0.05,
            jump_height: 3.0,
            time_up: 0.35,
            lower_jump: true,
            grace: 0.1,
            early_press: 0.1,
            fastest_fall: 20.0,
            moves: "Move".to_string(),
            jump: "Jump".to_string(),
            on: true,
            top_down: false,
            turns: true,
            walk_clip: String::new(),
            stand_clip: String::new(),
            climbs: 0.0,
            steepest: None,
            even: false,
            leans: false,
            pushes: crate::walkers::PUSHES,
            weight: None,
            firm: false,
            keeps: Keeps::All,
            moving: [0.0, 0.0],
            since_ground: f32::INFINITY,
            since_press: f32::INFINITY,
            rising: false,
            touched: None,
            from_speed: 0.0,
            pushed: [0.0, 0.0],
            drift: 0.0,
            blown: [0.0, 0.0],
        }
    }
}

impl Character {
    /// It as set on its card, with nothing of a game's run.
    pub fn settings(&self) -> Self {
        Self {
            run_speed: self.run_speed,
            speed_up: self.speed_up,
            slow_down: self.slow_down,
            jump_height: self.jump_height,
            time_up: self.time_up,
            lower_jump: self.lower_jump,
            grace: self.grace,
            early_press: self.early_press,
            fastest_fall: self.fastest_fall,
            moves: self.moves.clone(),
            jump: self.jump.clone(),
            on: self.on,
            top_down: self.top_down,
            turns: self.turns,
            walk_clip: self.walk_clip.clone(),
            stand_clip: self.stand_clip.clone(),
            climbs: self.climbs,
            steepest: self.steepest,
            even: self.even,
            leans: self.leans,
            pushes: self.pushes,
            weight: self.weight,
            firm: self.firm,
            keeps: self.keeps,
            ..Self::default()
        }
    }

    /// Pushes it by `speed` (units a second, across and up), as a hit
    /// knocks it back: across, the push slows by [`PUSH_FADE`] on top of
    /// its walking; up, it leaves the ground at once and falls as after a
    /// jump (a top-down character fades both ways). Out of range, nothing.
    pub fn push(&mut self, speed: [f32; 2]) -> bool {
        if speed
            .iter()
            .any(|v| !v.is_finite() || v.abs() > HARDEST_PUSH)
        {
            return false;
        }
        if self.top_down {
            self.pushed = [self.pushed[0] + speed[0], self.pushed[1] + speed[1]];
        } else {
            self.pushed[0] += speed[0];
            if speed[1] != 0.0 {
                self.moving[1] = speed[1];
                self.rising = false;
                self.since_ground = f32::INFINITY;
            }
        }
        true
    }

    /// How fast it goes on its own, pushed and blown along: units a second,
    /// across and up.
    pub(crate) fn going(&self) -> [f32; 2] {
        let across = self.moving[0] + self.pushed[0] + self.drift + self.blown[0];
        [across, self.moving[1] + self.pushed[1] + self.blown[1]]
    }

    /// Has it stand still, whatever pushed it forgotten.
    pub(crate) fn stop(&mut self) {
        (self.moving, self.pushed) = ([0.0; 2], [0.0; 2]);
        (self.blown, self.drift) = ([0.0; 2], 0.0);
        self.rising = false;
    }

    /// How much its speed changes a second, to change by all of it in
    /// `time` seconds.
    fn rate(&self, time: f32) -> f32 {
        if time <= 0.0 {
            f32::INFINITY
        } else {
            self.from_speed / time
        }
    }

    /// Notes the speed its times are counted from, before it changes speed.
    fn note_speed(&mut self) {
        let now = self.moving[0].abs().max(if self.top_down {
            self.moving[1].abs()
        } else {
            0.0
        });
        self.from_speed = if now > self.run_speed {
            self.from_speed.max(now)
        } else {
            self.run_speed
        };
    }

    /// The push left after `seconds` more, fading to nothing.
    fn faded(&self, seconds: f32) -> [f32; 2] {
        self.pushed.map(|v| toward(v, 0.0, PUSH_FADE, seconds))
    }

    /// Its pull down, in units a second each second: what makes a jump
    /// reach its height in its time.
    pub fn gravity(&self) -> f32 {
        let up = self.time_up.max(0.01);
        2.0 * self.jump_height / (up * up)
    }

    /// How fast a jump starts, up, in units a second.
    pub fn jump_speed(&self) -> f32 {
        2.0 * self.jump_height / self.time_up.max(0.01)
    }

    /// How far a jump goes across at full run, in units: up and back down
    /// to where it started.
    pub fn jump_across(&self) -> f32 {
        self.run_speed * self.time_up * 2.0
    }
}

/// What a character did this tick, for game code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Did {
    /// It jumped.
    Jumped,
    /// It came down onto the ground.
    Landed,
    /// It started touching a wall.
    HitWall,
}

/// Moves `speed` toward `target` by `rate` a second for `seconds`.
fn toward(speed: f32, target: f32, rate: f32, seconds: f32) -> f32 {
    let step = rate * seconds;
    if (target - speed).abs() <= step {
        target
    } else {
        speed + step * (target - speed).signum()
    }
}

/// How quickly what blows a character along lets go of it, a second: a push
/// that would speed it up by 6 a second blows it along at 1.
const BLOWN_FADES: f32 = 6.0;
/// How much of what blows a character along moves it while it stands.
const BLOWN_STANDING: f32 = 0.5;
/// How much of it must be under water for it to swim: a jump is a stroke.
const SWIMS: f32 = 0.5;

/// Ground that grips less than this is slid on.
const SLIPPERY: f32 = 0.4;

impl World {
    /// `rate`, how fast `c` of `id` changes speed, as what it stands on lets
    /// it: less the less that grips, for one on slippery ground.
    fn gripped(&self, id: EntityId, grounded: bool, rate: f32, c: &Character) -> f32 {
        let feet = self
            .feet
            .get(&id)
            .filter(|_| grounded && self.full_movement);
        let grip = feet.and_then(|f| f.on.as_ref()).map_or(1.0, |on| on.grip);
        if grip >= SLIPPERY {
            return rate;
        }
        // Even one that starts and stops at once takes a while here.
        let quickest = c.run_speed / 0.1;
        rate.min(quickest) * (grip / SLIPPERY).max(0.02)
    }
}

impl Character {
    /// Blown along by `gains`, in units a second each second.
    fn blow(&mut self, gains: [f32; 2], seconds: f32) {
        for (blown, gains) in self.blown.iter_mut().zip(gains) {
            *blown = (*blown + gains * seconds) / (1.0 + BLOWN_FADES * seconds);
        }
    }
}

impl World {
    /// How the areas `id` is in move it as its own `up` is, going across and
    /// up at `moving`: how fast it's blown each second, its share of its own
    /// gravity, and how much of it is under water. None in no area.
    fn feels_as_up(
        &mut self,
        id: EntityId,
        c: &Character,
        moving: [f32; 2],
        seconds: f32,
        per_unit: f32,
    ) -> Option<([f32; 2], f32, f32)> {
        let turned = self.world_transform(id)?.rotation;
        let turn = physics::maths::Turn::by(if c.leans { turned } else { 0.0 });
        let going = turn.turn(moving.into());
        let felt = self.character_feels(id, going.into(), seconds, per_unit)?;
        let mut gains = turn.back(felt.gains.into());
        let gravity = turn.back(felt.gravity.into());
        let usual = self.gravity();
        let mut share = 1.0;
        if felt.gravity != usual {
            let hard = crate::world::length(usual);
            let hard = if hard > 0.0 {
                hard
            } else {
                -crate::world::GRAVITY[1]
            };
            share = -gravity.y / hard;
            gains.x += gravity.x;
        }
        Some((gains.into(), share, felt.under))
    }

    /// Runs every character that's on for a tick `seconds` long, on the
    /// input `frame`: moving, jumping, falling and dropping through as
    /// its card says, against colliders at `per_unit` pixels a unit.
    /// Gives the characters moved, and what each did for game code. `now`
    /// is the game's time, which a clip it starts plays from.
    pub fn run_characters(
        &mut self,
        frame: &Frame,
        seconds: f32,
        per_unit: f32,
        now: f64,
    ) -> (Vec<EntityId>, Vec<(EntityId, Did)>) {
        let mut moved = Vec::new();
        let mut did = Vec::new();
        for id in self.having(crate::kinds::Kind::Character) {
            if !self.runs(id) {
                continue;
            }
            let Some(mut c) = self.get(id).and_then(|e| e.character.clone()) else {
                continue;
            };
            // Sent somewhere by game code, it walks there instead.
            if !c.on || self.get(id).is_some_and(|e| e.walk.is_some()) {
                continue;
            }
            let axis = frame.get(&c.moves).axis;
            if c.top_down {
                self.show_walking(id, &c, axis, now);
                if self.is_body_character(id) {
                    self.walk_as_body(id, *c, axis, seconds, &mut did);
                    moved.push(id);
                    continue;
                }
                if let Some(c) = self.walk_top_down(id, *c, axis, seconds, per_unit, &mut did)
                    && let Some(entity) = self.state_mut(id)
                {
                    entity.character = Some(Box::new(c));
                    moved.push(id);
                }
                continue;
            }
            if self.is_body_character(id) {
                self.run_as_body(id, *c, axis, frame, seconds, &mut did);
                moved.push(id);
                continue;
            }
            let across = axis[0].clamp(-1.0, 1.0);
            let down = axis[1] < -0.5;
            let jump = frame.get(&c.jump);
            let grounded = c.touched.is_some_and(|t| t.ground);
            let going = [c.moving[0] + c.blown[0], c.moving[1]];
            let felt = self.feels_as_up(id, &c, going, seconds, per_unit);
            let (gains, share, under) = felt.unwrap_or(([0.0, 0.0], 1.0, 0.0));
            c.since_ground = if grounded || under > SWIMS {
                0.0
            } else {
                c.since_ground + seconds
            };
            c.since_press = if jump.pressed {
                0.0
            } else {
                c.since_press + seconds
            };

            // Across: up to speed, or down to a stop, over the times set.
            let target = across * c.run_speed;
            c.note_speed();
            let faster = target.abs() > c.moving[0].abs()
                && target.signum() == c.moving[0].signum()
                || c.moving[0] == 0.0;
            let time = if faster { c.speed_up } else { c.slow_down };
            let rate = self.gripped(id, grounded, c.rate(time), &c);
            c.moving[0] = toward(c.moving[0], target, rate, seconds);

            // Dropping through, or jumping.
            if down && jump.pressed && grounded {
                if self.drop_down(id, per_unit) {
                    c.since_press = f32::INFINITY;
                }
            } else if c.since_press <= c.early_press && c.since_ground <= c.grace {
                let [x, y] = self.kept_speed(id, &c);
                c.drift = x;
                c.moving[1] = c.jump_speed() + y;
                c.rising = true;
                c.since_press = f32::INFINITY;
                c.since_ground = f32::INFINITY;
                did.push((id, Did::Jumped));
            }
            if c.rising && (c.moving[1] <= 0.0 || !jump.held) {
                if c.lower_jump && c.moving[1] > 0.0 {
                    c.moving[1] *= 0.5;
                }
                c.rising = false;
            }
            c.moving[1] = (c.moving[1] - c.gravity() * share * seconds).max(-c.fastest_fall);
            c.moving[1] += gains[1] * seconds;
            let stands = if grounded { BLOWN_STANDING } else { 1.0 };
            c.blow([gains[0] * stands, 0.0], seconds);

            let was_grounded = grounded && !c.rising;
            let leaving = self.kept_speed(id, &c);
            let by = [
                (c.moving[0] + c.pushed[0] + c.drift + c.blown[0]) * seconds,
                c.moving[1] * seconds,
            ];
            c.pushed = c.faded(seconds);
            let Some(touched) = self.move_by(id, by, per_unit) else {
                continue;
            };
            if touched.ground && c.touched.is_some_and(|t| !t.ground) {
                did.push((id, Did::Landed));
            }
            if touched.wall && c.touched.is_none_or(|t| !t.wall) {
                did.push((id, Did::HitWall));
            }
            if touched.ground && c.moving[1] < 0.0 {
                c.moving[1] = 0.0;
            }
            if touched.ceiling && c.moving[1] > 0.0 {
                c.moving[1] = 0.0;
                c.rising = false;
            }
            if touched.wall {
                c.moving[0] = 0.0;
                c.pushed[0] = 0.0;
                c.blown[0] = 0.0;
            }
            if touched.wall || touched.ground {
                c.drift = 0.0;
            } else if was_grounded {
                // Walked off what carried it.
                c.drift = leaving[0];
            }
            c.touched = Some(touched);
            // Its speed and what it touched are its running state: its
            // place was moved, and marked, by `move_by`.
            if let Some(entity) = self.state_mut(id) {
                entity.character = Some(c);
                moved.push(id);
            }
        }
        (moved, did)
    }
}

impl World {
    /// Whether the character `c` of `id` goes by its body's own speed.
    fn runs_as_body(&self, id: EntityId, c: &Character) -> bool {
        c.on && self.is_body_character(id)
    }

    /// Pushes the character of `id` as [`Character::push`] does, one that's a
    /// body all through by its body: whether it has one, and the push is in
    /// range.
    pub fn push_character(&mut self, id: EntityId, speed: [f32; 2], per_unit: f32) -> bool {
        let character = self.get_mut(id).and_then(|e| e.character.as_deref_mut());
        if !character.is_some_and(|c| c.push(speed)) {
            return false;
        }
        let character = self.get(id).and_then(|e| e.character.as_deref());
        let character = character.filter(|c| self.runs_as_body(id, c));
        if let Some((top_down, ([x, y], _))) = character.map(|c| c.top_down).zip(self.speed_of(id))
        {
            let up = match (top_down, speed[1]) {
                (true, by) => y + by,
                (false, 0.0) => y,
                (false, up) => up,
            };
            self.set_speed(id, Some([x + speed[0], up]), None, per_unit);
        }
        true
    }

    /// Notes that a knock sped the body of the character of `id` up by
    /// `speed`, so its running doesn't end it at once.
    pub(crate) fn note_knocked(&mut self, id: EntityId, speed: [f32; 2]) {
        let character = self.get(id).and_then(|e| e.character.as_deref());
        if character.is_some_and(|c| self.runs_as_body(id, c))
            && let Some(c) = self.state_mut(id).and_then(|e| e.character.as_deref_mut())
        {
            c.pushed[0] += speed[0];
            if c.top_down {
                c.pushed[1] += speed[1];
            }
        }
    }

    /// One tick of a character that's a body all through: it speeds its body
    /// up towards where its keys go and jumps with it, and the physics does
    /// the rest.
    fn run_as_body(
        &mut self,
        id: EntityId,
        mut c: Character,
        axis: [f32; 2],
        frame: &Frame,
        seconds: f32,
        did: &mut Vec<(EntityId, Did)>,
    ) {
        let (ground, wall) = self.body_stands(id);
        let Some(body) = self.get(id).and_then(|e| e.body.as_deref()) else {
            return;
        };
        let was = body.moving;
        let mut moving = was;
        let jump = frame.get(&c.jump);
        c.since_ground = if ground {
            0.0
        } else {
            c.since_ground + seconds
        };
        c.since_press = if jump.pressed {
            0.0
        } else {
            c.since_press + seconds
        };
        let runs = axis[0].clamp(-1.0, 1.0) * c.run_speed;
        let target = runs + c.pushed[0];
        c.pushed = c.faded(seconds);
        if wall.is_some_and(|out| out * c.pushed[0] < 0.0) {
            c.pushed[0] = 0.0;
        }
        let time = if runs == 0.0 { c.slow_down } else { c.speed_up };
        c.from_speed = c.run_speed.max(moving[0].abs());
        moving[0] = toward(moving[0], target, c.rate(time), seconds);
        // No harder against a wall than into the air beside it: it would hang
        // there.
        if !ground && wall.is_some_and(|out| out * target < 0.0) {
            moving[0] = was[0];
        }
        let pull = -self.gravity()[1] * body.gravity;
        if c.since_press <= c.early_press && c.since_ground <= c.grace {
            moving[1] = if pull > 0.0 {
                (2.0 * pull * c.jump_height).sqrt()
            } else {
                c.jump_speed()
            };
            c.rising = true;
            (c.since_press, c.since_ground) = (f32::INFINITY, f32::INFINITY);
            did.push((id, Did::Jumped));
        }
        if c.rising && (moving[1] <= 0.0 || !jump.held) {
            if c.lower_jump && moving[1] > 0.0 {
                moving[1] *= 0.5;
            }
            c.rising = false;
        }
        moving[1] = moving[1].max(-c.fastest_fall);
        if ground && c.touched.is_some_and(|t| !t.ground) {
            did.push((id, Did::Landed));
        }
        let is_wall = wall.is_some();
        if is_wall && c.touched.is_none_or(|t| !t.wall) {
            did.push((id, Did::HitWall));
        }
        c.touched = Some(Touched {
            ground,
            wall: is_wall,
            ..Touched::default()
        });
        c.moving = moving;
        let changes = moving != was;
        let entity = if changes {
            self.get_mut(id)
        } else {
            self.state_mut(id)
        };
        if let Some(entity) = entity {
            if let Some(body) = entity.body.as_deref_mut() {
                body.moving = moving;
            }
            entity.character = Some(Box::new(c));
        }
    }
}

impl World {
    /// One tick of a character seen from above that's a body all through: it
    /// speeds its body up the way `axis` points, and the physics does the
    /// rest.
    fn walk_as_body(
        &mut self,
        id: EntityId,
        mut c: Character,
        axis: [f32; 2],
        seconds: f32,
        did: &mut Vec<(EntityId, Did)>,
    ) {
        let Some(was) = self.get(id).and_then(|e| Some(e.body.as_deref()?.moving)) else {
            return;
        };
        let way = c.way_of(axis);
        c.moving = was;
        c.note_speed();
        let mut wants = [0.0, 0.0];
        for n in 0..2 {
            wants[n] = way[n] * c.run_speed + c.pushed[n];
            let time = if way[n] == 0.0 {
                c.slow_down
            } else {
                c.speed_up
            };
            c.moving[n] = toward(was[n], wants[n], c.rate(time), seconds);
        }
        c.pushed = c.faded(seconds);
        // What it goes against that doesn't give is a wall, whichever way.
        let stops = |at: &crate::body_calls::Contact| {
            let into = at.normal[0] * wants[0] + at.normal[1] * wants[1];
            into < -0.5 * crate::world::length(wants) && !self.is_loose_body(at.other)
        };
        let wall = self.contacts(id).iter().any(stops);
        if wall && c.touched.is_none_or(|t| !t.wall) {
            did.push((id, Did::HitWall));
        }
        c.touched = Some(Touched {
            wall,
            ..Touched::default()
        });
        let moving = c.moving;
        let entity = if moving == was {
            self.state_mut(id)
        } else {
            self.get_mut(id)
        };
        if let Some(entity) = entity {
            if let Some(body) = entity.body.as_deref_mut() {
                body.moving = moving;
            }
            entity.character = Some(Box::new(c));
        }
    }
}

impl Character {
    /// The way `axis` points, for one seen from above: never faster
    /// diagonally.
    fn way_of(&self, axis: [f32; 2]) -> [f32; 2] {
        let way = axis.map(|v| {
            if v.is_finite() {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        });
        let length = (way[0] * way[0] + way[1] * way[1]).sqrt();
        if length > 1.0 {
            way.map(|v| v / length)
        } else {
            way
        }
    }

    /// Whether it changes its look's clip itself: its walking and standing
    /// clips are both chosen.
    fn plays_clips(&self) -> bool {
        self.top_down && !self.walk_clip.is_empty() && !self.stand_clip.is_empty()
    }
}

impl World {
    /// Turns the look of the top-down character `c`, on entity `id`, the
    /// way `axis` points, and plays its walking or its standing clip. A clip
    /// that's neither was played by game code (a swing), and is left until
    /// code plays one of the two again; only a character that hasn't moved
    /// yet takes over whatever its look starts with.
    pub(crate) fn show_walking(&mut self, id: EntityId, c: &Character, axis: [f32; 2], now: f64) {
        let way = Facing::toward(axis);
        let Some(playing) = self.get(id).and_then(|e| e.look.as_ref()?.clips.as_ref()) else {
            return;
        };
        let facing = way.filter(|f| c.turns && *f != playing.facing);
        let own = playing.clip == c.walk_clip || playing.clip == c.stand_clip;
        let clip = match way {
            Some(_) => &c.walk_clip,
            None => &c.stand_clip,
        };
        let clip = (c.plays_clips() && (own || c.touched.is_none()) && playing.clip != *clip)
            .then(|| clip.clone());
        if facing.is_none() && clip.is_none() {
            return;
        }
        if let Some(playing) = self
            .get_mut(id)
            .and_then(|e| e.look.as_mut()?.clips.as_mut())
        {
            if let Some(facing) = facing {
                playing.facing = facing;
            }
            if let Some(clip) = clip {
                playing.clip = clip;
                playing.started = now;
            }
        }
    }

    /// Stands the character on entity `id` as it's turned off mid-walk, so
    /// it isn't left walking on the spot. Whether its clip changed.
    pub fn stop_walking(&mut self, id: EntityId, now: f64) -> bool {
        let Some(entity) = self.get_mut(id) else {
            return false;
        };
        if let Some(c) = entity.character.as_deref().filter(|c| c.plays_clips())
            && let Some(playing) = entity.look.as_mut().and_then(|l| l.clips.as_mut())
            && playing.clip == c.walk_clip
        {
            playing.clip.clone_from(&c.stand_clip);
            playing.started = now;
            return true;
        }
        false
    }

    /// One tick of a top-down character `c` on entity `id`: it walks the
    /// way `axis` points (a stick part way, part speed; never faster
    /// diagonally), speeding up and slowing down over its card's times,
    /// with no jumping or falling, against colliders every way. A side it
    /// starts touching is a wall (`HitWall`). Gives it back, its running
    /// state brought up to date, or nothing if it couldn't move.
    fn walk_top_down(
        &mut self,
        id: EntityId,
        mut c: Character,
        axis: [f32; 2],
        seconds: f32,
        per_unit: f32,
        did: &mut Vec<(EntityId, Did)>,
    ) -> Option<Character> {
        let way = c.way_of(axis);
        c.note_speed();
        for (n, way) in way.into_iter().enumerate() {
            let target = way * c.run_speed;
            let faster = target.abs() > c.moving[n].abs()
                && target.signum() == c.moving[n].signum()
                || c.moving[n] == 0.0;
            let time = if faster { c.speed_up } else { c.slow_down };
            let rate = c.rate(time);
            c.moving[n] = toward(c.moving[n], target, rate, seconds);
        }
        c.rising = false;
        let going = [0, 1].map(|n| c.moving[n] + c.blown[n]);
        let usual = self.gravity();
        let gains = self
            .character_feels(id, going, seconds, per_unit)
            .map_or([0.0, 0.0], |f| {
                [0, 1].map(|n| f.gains[n] + f.gravity[n] - usual[n])
            });
        c.blow(gains, seconds);
        let by = [0, 1].map(|n| (c.moving[n] + c.pushed[n] + c.blown[n]) * seconds);
        c.pushed = c.faded(seconds);
        let touched = self.move_by(id, by, per_unit)?;
        let against = touched.wall || touched.ground || touched.ceiling;
        let was_against = c.touched.is_some_and(|t| t.wall || t.ground || t.ceiling);
        if against && !was_against {
            did.push((id, Did::HitWall));
        }
        if touched.wall && !touched.slid {
            c.moving[0] = 0.0;
            c.pushed[0] = 0.0;
        }
        let stopped =
            (touched.ground && c.moving[1] < 0.0) || (touched.ceiling && c.moving[1] > 0.0);
        if stopped && !touched.slid {
            c.moving[1] = 0.0;
        }
        if (touched.ground || touched.ceiling) && !touched.slid {
            c.pushed[1] = 0.0;
        }
        c.touched = Some(touched);
        Some(c)
    }
}

/// What's wrong with a character's settings, if anything.
pub fn character_problem(c: &Character) -> Option<String> {
    let fine = |v: f32, high: f32| v.is_finite() && (0.0..=high).contains(&v);
    if !fine(c.run_speed, FASTEST) || !fine(c.fastest_fall, FASTEST) {
        return Some(format!("its speeds can be 0 to {FASTEST} units a second"));
    }
    if !fine(c.jump_height, HIGHEST) {
        return Some(format!("its jump can be 0 to {HIGHEST} units high"));
    }
    if ![c.speed_up, c.slow_down, c.time_up, c.grace, c.early_press]
        .iter()
        .all(|t| fine(*t, LONGEST))
        || c.time_up < 0.01
    {
        return Some(format!(
            "its times can be 0 to {LONGEST} seconds, its jump's time up at least 0.01"
        ));
    }
    if !fine(c.climbs, HIGHEST) {
        return Some(format!(
            "the steps it climbs can be 0 to {HIGHEST} units high"
        ));
    }
    if c.steepest.is_some_and(|s| !fine(s, 89.0)) {
        return Some("its steepest slope can be 0 to 89 degrees".to_string());
    }
    let heaviest = crate::body::HEAVIEST;
    if !fine(c.pushes, heaviest) || c.weight.is_some_and(|w| !fine(w, heaviest) || w == 0.0) {
        return Some(format!("what it weighs and pushes can be up to {heaviest}"));
    }
    if [&c.moves, &c.jump].iter().any(|a| a.chars().count() > 64) {
        return Some("an action's name is too long: up to 64 letters".to_string());
    }
    if [&c.walk_clip, &c.stand_clip]
        .iter()
        .any(|a| a.chars().count() > 200)
    {
        return Some("an animation's name is too long: up to 200 letters".to_string());
    }
    None
}
