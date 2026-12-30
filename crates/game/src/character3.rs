//! The ready-made character of a 3D level: it runs, jumps, climbs stairs,
//! pushes, swims and falls as set on its card, so a game needn't write it. How
//! it's moved is `physics3d`'s walker's; this is what its input asks for.
//!
//! It moves the way the camera looks: up on its Move action is away from the
//! camera. In water over its chest it swims, down where the camera looks once
//! it's under, up while Jump is held.

use crate::character::{Did, FASTEST, HIGHEST, LONGEST, PUSH_FADE};
use crate::in3d::{Place3, Turn3, V3, length};
use crate::input::Frame;
use crate::world::{EntityId, World};
use physics::maths::angle_of;
use physics3d::maths::{V3 as Way, v3};
use physics3d::shapes::Unfit;
use physics3d::walker::{On, Walker, upright};
use serde::{Deserialize, Serialize};

/// The least and the most a character measures, in metres.
pub const MEASURES: [f32; 2] = [0.05, 100.0];
/// The steepest slope a character may stand on, in degrees.
pub const STEEPEST: f32 = 80.0;
/// The most a character may push, and weigh, in tonnes.
pub const STRONGEST: f32 = 10_000.0;

/// A character in 3D: its settings, and how it goes while the game runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Character3 {
    /// From its feet to its head, in metres.
    #[serde(with = "crate::short")]
    pub high: f32,
    /// How wide it is.
    #[serde(with = "crate::short")]
    pub wide: f32,
    /// Its top speed, in metres a second.
    #[serde(with = "crate::short")]
    pub run_speed: f32,
    /// Seconds from standing to its top speed: 0 at once.
    #[serde(with = "crate::short")]
    pub speed_up: f32,
    /// Seconds from its top speed to a stop.
    #[serde(with = "crate::short")]
    pub slow_down: f32,
    /// How high a jump goes, in metres.
    #[serde(with = "crate::short")]
    pub jump_height: f32,
    /// Seconds a jump takes to its top.
    #[serde(with = "crate::short")]
    pub time_up: f32,
    /// Letting go of jump while rising lowers the jump.
    pub lower_jump: bool,
    /// Seconds after leaving an edge it can still jump.
    #[serde(with = "crate::short")]
    pub grace: f32,
    /// Seconds before landing a jump press still counts.
    #[serde(with = "crate::short")]
    pub early_press: f32,
    /// Its fastest fall, in metres a second.
    #[serde(with = "crate::short")]
    pub fastest_fall: f32,
    /// How fast it swims, in metres a second.
    #[serde(with = "crate::short")]
    pub swims: f32,
    /// How fast it runs while the sprint action's held, in metres a second.
    #[serde(with = "crate::short")]
    pub sprints: f32,
    /// How high it is crouching, in metres.
    #[serde(with = "crate::short")]
    pub low: f32,
    /// How fast it goes crouching, in metres a second.
    #[serde(with = "crate::short")]
    pub creeps: f32,
    /// It flies: nothing pulls it down, and it goes where the camera looks.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flies: bool,
    /// It stands the way gravity pulls where it is: round a planet, or on a
    /// ceiling.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub any_way: bool,
    /// The steepest slope it walks on, in degrees.
    #[serde(with = "crate::short")]
    pub steepest: f32,
    /// How high a step it walks up, in metres.
    #[serde(with = "crate::short")]
    pub climbs: f32,
    /// The weight it can push along level ground, in tonnes.
    #[serde(with = "crate::short")]
    pub pushes: f32,
    /// Its own weight, in tonnes.
    #[serde(with = "crate::short")]
    pub weight: f32,
    /// The layers it's on, one bit each: it meets what shares one.
    #[serde(skip_serializing_if = "crate::solid3::is_first")]
    pub layers: u16,
    /// It stands firm: nothing loose shoves it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub firm: bool,
    /// It turns to face the way it goes.
    pub turns: bool,
    /// The input action it moves with, by name.
    pub moves: String,
    /// The input action it jumps with, by name.
    pub jump: String,
    /// The input action it crouches with while it's held, by name.
    pub crouch: String,
    /// The input action it sprints with while it's held, by name.
    pub sprint: String,
    /// On: it moves itself. Off: it stays where it is.
    pub on: bool,
    /// How it goes while the game runs: none before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub going: Option<Goes3>,
}

impl Default for Character3 {
    fn default() -> Self {
        Self {
            high: 1.8,
            wide: 0.6,
            run_speed: 5.0,
            speed_up: 0.12,
            slow_down: 0.08,
            jump_height: 1.3,
            time_up: 0.35,
            lower_jump: true,
            grace: 0.1,
            early_press: 0.1,
            fastest_fall: 30.0,
            swims: 3.0,
            sprints: 8.0,
            low: 1.0,
            creeps: 2.0,
            flies: false,
            any_way: false,
            steepest: 46.0,
            climbs: 0.4,
            pushes: 1.5,
            weight: 0.08,
            layers: 1,
            firm: false,
            turns: true,
            moves: "Move".to_string(),
            jump: "Jump".to_string(),
            crouch: "Crouch".to_string(),
            sprint: "Sprint".to_string(),
            on: true,
            going: None,
        }
    }
}

/// How a character goes while the game runs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Goes3 {
    /// The way its head is.
    #[serde(skip_serializing_if = "is_up")]
    pub up: V3,
    /// How fast it goes, in metres a second.
    pub moving: V3,
    /// How fast it still goes from what it left, as a jump off a lift does.
    pub drift: V3,
    /// A push from outside, in metres a second across, that fades.
    pub pushed: V3,
    /// It was thrown up: it leaves the ground, jump or not.
    pub thrown: bool,
    /// Seconds since it last stood on the ground.
    pub since_ground: f32,
    /// Seconds since jump was last pressed.
    pub since_press: f32,
    /// Rising from a jump, jump still held.
    pub rising: bool,
    /// It stands on something.
    pub ground: bool,
    /// Something's in its way.
    pub wall: bool,
    /// It swims.
    pub swims: bool,
    /// It dived, and swims under water the way it looks.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dived: bool,
    /// It crouches, or there's no room for it to stand up.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub low: bool,
    /// It climbs out of the water.
    pub climbs: bool,
    /// It's all limp: nothing of it walks, nor is in the way.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub limp: bool,
    /// How fast an animation that moves its body has it go this tick, in place of
    /// what it would do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub led: Option<V3>,
}

impl Default for Goes3 {
    fn default() -> Self {
        Self {
            up: UP,
            moving: [0.0; 3],
            drift: [0.0; 3],
            pushed: [0.0; 3],
            thrown: false,
            // Longer than any time that counts, and an ordinary number, for a
            // saved game.
            since_ground: LONG_AGO,
            since_press: LONG_AGO,
            rising: false,
            ground: false,
            wall: false,
            swims: false,
            dived: false,
            low: false,
            climbs: false,
            limp: false,
            led: None,
        }
    }
}

/// The way everything's head is, but for what stands any way.
const UP: V3 = [0.0, 1.0, 0.0];

fn is_up(up: &V3) -> bool {
    *up == UP
}

impl Goes3 {
    /// Its speeds with each turned `by`.
    fn turned(&mut self, by: impl Fn(Way) -> Way) {
        for speed in [&mut self.moving, &mut self.drift, &mut self.pushed] {
            *speed = by(Way::of(*speed)).three();
        }
        self.led = self.led.map(|led| by(Way::of(led)).three());
    }
}

/// An animation that takes its body up or down faster than this carries it.
const RISES: f32 = 0.05;
/// Seconds long enough ago to count for nothing.
const LONG_AGO: f32 = 1.0e6;
/// How deep it's in water, of its height, before it swims, and how deep before
/// it stands again.
const SWIMS: [f32; 2] = [0.66, 0.6];
/// How deep it's in water, of its height, before it swims.
pub(crate) fn swims_from() -> f32 {
    SWIMS[0]
}

/// How deep it floats, of its height.
const FLOATS: f32 = 0.74;
/// How deep it's in, of its height, before it's under water without diving.
const SUNK: f32 = 1.4;
/// How much slower it wades, in water almost up to where it swims.
const WADES: f32 = 0.45;
/// How quickly it turns to face the way it goes, in degrees a second.
const TURNS: f32 = 720.0;
/// How quickly its speed changes swimming, in metres a second each second.
const STROKES: f32 = 9.0;
/// Looking down steeper than this it dives from the surface: how far down its
/// way forward goes.
const DIVES: f32 = 0.5;
/// How much slower it goes carrying as much as it can push.
const SLOWED: f32 = 0.6;
/// Ground that grips less than this is slid on.
const SLIPPERY: f32 = 0.4;

/// Moves `speed` toward `target` by `by` at most.
fn toward(speed: Way, target: Way, by: f32) -> Way {
    let (way, far) = (target - speed).direction();
    if far <= by { target } else { speed + way * by }
}

impl Character3 {
    /// What moves it, `size` times as big as set.
    pub(crate) fn walker(&self, size: f32) -> Result<Walker, Unfit> {
        let high = (self.high * size).max(self.wide * size);
        let climbs = (self.climbs * size).min(high);
        Walker::new(high, self.wide * size, self.steepest, climbs)
    }

    /// What moves it crouching.
    pub(crate) fn crouched(&self, size: f32) -> Result<Walker, Unfit> {
        let high = self.low.clamp(self.wide, self.high.max(self.wide)) * size;
        let climbs = (self.climbs * size).min(high);
        Walker::new(high, self.wide * size, self.steepest, climbs)
    }

    /// How much lower than standing it is now, in metres at its own size.
    fn lower_by(&self) -> f32 {
        let is_low = self.going.is_some_and(|goes| goes.low);
        if is_low {
            (self.high - self.low.max(self.wide)).max(0.0)
        } else {
            0.0
        }
    }

    /// Its pull down, that takes a jump to its height in its time.
    fn gravity(&self) -> f32 {
        let up = self.time_up.max(0.01);
        2.0 * self.jump_height / (up * up)
    }

    /// How fast a jump starts, up.
    fn jump_speed(&self) -> f32 {
        2.0 * self.jump_height / self.time_up.max(0.01)
    }

    /// How much its speed may change in `seconds`, to change by all of it in
    /// `time`.
    fn change(&self, time: f32, seconds: f32) -> f32 {
        if time <= seconds {
            f32::INFINITY
        } else {
            self.run_speed * seconds / time
        }
    }
}

/// Why a character can't be used as it is, if it can't.
pub fn character3_problem(is: &Character3) -> Option<String> {
    let within = |v: f32, low: f32, high: f32| (low..=high).contains(&v);
    let [low, high] = MEASURES;
    if [is.high, is.wide, is.low]
        .iter()
        .any(|v| !within(*v, low, high))
    {
        return Some(format!(
            "a character is from {low} to {high} metres high and wide"
        ));
    }
    if is.wide > is.high {
        return Some("a character is at least as high as it's wide".into());
    }
    let speeds = [is.run_speed, is.fastest_fall, is.swims, is.creeps];
    if speeds.iter().any(|v| !within(*v, 0.0, FASTEST)) {
        return Some(format!(
            "a character goes at up to {FASTEST} metres a second"
        ));
    }
    if !within(is.jump_height, 0.0, HIGHEST) {
        return Some(format!("a character jumps up to {HIGHEST} metres high"));
    }
    let times = [
        is.speed_up,
        is.slow_down,
        is.time_up,
        is.grace,
        is.early_press,
    ];
    if times.iter().any(|v| !within(*v, 0.0, LONGEST)) {
        return Some(format!(
            "a character's times are from 0 to {LONGEST} seconds"
        ));
    }
    if !within(is.steepest, 0.0, STEEPEST) {
        return Some(format!(
            "a character walks on slopes up to {STEEPEST} degrees"
        ));
    }
    if !within(is.climbs, 0.0, is.high) {
        return Some("a character walks up steps no higher than itself".into());
    }
    if !within(is.pushes, 0.0, STRONGEST) || !(is.weight > 0.0 && is.weight <= STRONGEST) {
        return Some(format!(
            "a character weighs over 0 and pushes 0 or more, up to {STRONGEST} tonnes"
        ));
    }
    let going = is.going.unwrap_or_default();
    let numbers = going.moving.iter().chain(&going.drift).chain(&going.pushed);
    let numbers = numbers.chain(&going.up);
    if numbers
        .chain([&going.since_ground, &going.since_press])
        .any(|v| !v.is_finite())
    {
        return Some("a character's speed must be a number".into());
    }
    None
}

/// What a character's input asks of it this tick.
#[derive(Debug, Clone, Copy)]
struct Asks {
    /// Across, right and forward as the camera sees it: 1 long at most.
    across: Way,
    /// The way the camera looks.
    looks: Way,
    /// How far forward it's asked: 1 is all the way.
    ahead: f32,
    jump: crate::input::ActionState,
    crouch: bool,
    sprints: bool,
    /// How fast it can go with what it carries, 1 as usual.
    laden: f32,
}

/// What's true of where a character is, as its tick starts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Finds {
    /// What it stands on.
    pub(crate) on: Option<On>,
    /// How fast that goes there.
    pub(crate) carries: Way,
    /// How far under water its feet are.
    pub(crate) deep: f32,
    /// How hard it's pulled down, 1 as usual.
    pub(crate) pulls: f32,
    /// How fast something loose shoves it.
    pub(crate) shoved: Way,
    /// It crouches, with no room to stand up.
    pub(crate) is_low: bool,
}

/// What a character does this tick.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Steps {
    /// How fast it goes by itself: across and up.
    pub(crate) speed: Way,
    /// How fast it wanted to.
    pub(crate) wants: Way,
    /// Through water, not on its feet.
    pub(crate) swims: bool,
    /// Through the air, not on its feet.
    pub(crate) flies: bool,
    /// It crouches.
    pub(crate) low: bool,
    /// It jumped.
    pub(crate) jumped: bool,
    /// It leaves what it stood on, by a jump or thrown.
    pub(crate) leaves: bool,
}

impl Character3 {
    /// What it does in a tick `seconds` long, `asks` being asked of it where it
    /// `finds` itself.
    fn steps(&mut self, asks: &Asks, finds: &Finds, seconds: f32) -> Steps {
        let mut now = self.going.unwrap_or_default();
        let thrown = std::mem::take(&mut now.thrown);
        let grounded = finds.on.is_some() && !thrown;
        let age = |v: f32| (v + seconds).min(LONG_AGO);
        now.since_ground = if grounded { 0.0 } else { age(now.since_ground) };
        now.since_press = if asks.jump.pressed {
            0.0
        } else {
            age(now.since_press)
        };
        let under = finds.deep / self.high;
        now.climbs &= asks.across != Way::ZERO;
        now.swims = now.climbs || under > SWIMS[usize::from(now.swims)];
        now.swims &= !self.flies;
        now.low = finds.is_low || asks.crouch && !now.swims && !self.flies;
        // What shoves it takes it along, as fast as that goes.
        let (way, hard) = finds.shoved.direction();
        let lack = hard - Way::of(now.pushed).dot(way);
        if lack > 0.0 {
            now.pushed = (Way::of(now.pushed) + way * lack).three();
        }
        let pushed = Way::of(now.pushed);
        let moving = Way::of(now.moving);
        let led = now.led.take().map(Way::of);
        if let Some(led) = led.filter(|led| led.y.abs() > RISES) {
            // Up a ladder or over a wall: nothing pulls it down meanwhile.
            now.moving = led.three();
            (now.drift, now.pushed) = ([0.0; 3], [0.0; 3]);
            (now.rising, now.since_press) = (false, LONG_AGO);
            self.going = Some(now);
            return Steps {
                speed: led,
                wants: Way::ZERO,
                swims: false,
                flies: true,
                low: now.low,
                leaves: true,
                jumped: false,
            };
        }
        if self.flies {
            let level = v3(asks.looks.x, 0.0, asks.looks.z);
            let side = asks.across - level * (asks.ahead / level.length().max(1.0e-6));
            let mut wants = asks.looks * asks.ahead + side;
            wants.y += f32::from(u8::from(asks.jump.held)) - f32::from(u8::from(asks.crouch));
            let (way, far) = wants.direction();
            let wants = way * (far.min(1.0) * self.run_speed);
            let time = if far > 0.0 {
                self.speed_up
            } else {
                self.slow_down
            };
            let speed = toward(moving, wants, self.change(time, seconds));
            now.moving = speed.three();
            now.drift = [0.0; 3];
            now.pushed = toward(pushed, Way::ZERO, PUSH_FADE * seconds).three();
            (now.rising, now.since_press) = (false, LONG_AGO);
            self.going = Some(now);
            return Steps {
                speed: speed + pushed,
                wants,
                swims: false,
                flies: true,
                low: now.low,
                leaves: true,
                jumped: false,
            };
        }
        if now.swims {
            // Along the way it looks under water; on top, only diving does, not a
            // wave going over it.
            now.dived = if now.dived {
                under > FLOATS + 0.1
            } else {
                asks.crouch || under > SUNK
            };
            let dives = now.dived || asks.ahead * asks.looks.y < -DIVES;
            now.dived = dives;
            let level = v3(asks.looks.x, 0.0, asks.looks.z).length();
            let mut wants = asks.across * self.swims;
            if dives {
                let side = asks.across
                    - v3(asks.looks.x, 0.0, asks.looks.z) * (asks.ahead / level.max(1.0e-6));
                wants = (asks.looks * asks.ahead + side) * self.swims;
            }
            if asks.jump.held || now.climbs {
                wants.y = self.swims;
            } else if asks.crouch {
                wants.y = -self.swims;
            } else if !dives || asks.ahead == 0.0 {
                // Up to where it floats, slowly from far down.
                let most = if now.dived { 1.0 } else { self.swims.max(1.0) };
                wants.y = ((under - FLOATS) * self.high * 4.0).clamp(-most, most);
            }
            let speed = toward(moving, wants, STROKES * seconds);
            // Out of the water it goes with a leap.
            let leaps = asks.jump.held && !now.climbs && under < FLOATS && moving.y > 0.0;
            now.rising = leaps;
            now.moving = speed.three();
            if leaps {
                now.moving[1] = self.jump_speed();
                now.since_press = LONG_AGO;
            }
            now.drift = [0.0; 3];
            now.pushed = toward(pushed, Way::ZERO, PUSH_FADE * seconds).three();
            self.going = Some(now);
            return Steps {
                speed: Way::of(now.moving) + pushed,
                wants,
                swims: !leaps,
                flies: false,
                low: now.low,
                leaves: leaps,
                jumped: leaps,
            };
        }
        // Across: up to speed, or down to a stop, over the times set.
        let wading = 1.0 - WADES * (under / SWIMS[0]).clamp(0.0, 1.0);
        let fast = if now.low && grounded {
            self.creeps.min(self.run_speed)
        } else if asks.sprints {
            self.sprints
        } else {
            self.run_speed
        };
        let wants = asks.across * (fast * wading * asks.laden);
        let time = if asks.across == Way::ZERO {
            self.slow_down
        } else {
            self.speed_up
        };
        let mut change = self.change(time, seconds);
        let grip = finds.on.map_or(1.0, |on| on.surface.grip);
        if grip < SLIPPERY {
            // Even one that starts and stops at once takes a while here.
            let quickest = self.run_speed * seconds / 0.1;
            change = change.min(quickest) * (grip / SLIPPERY).max(0.02);
        }
        let level = toward(v3(moving.x, 0.0, moving.z), wants, change);
        // An animation that moves its body says where it goes, and which way it
        // faces.
        let (level, wants) = led.map_or((level, wants), |led| (v3(led.x, 0.0, led.z), Way::ZERO));
        // What it was pushed by fades, whatever it does itself.
        now.pushed = toward(pushed, Way::ZERO, PUSH_FADE * seconds).three();
        let mut up = if grounded && !now.rising {
            0.0
        } else {
            moving.y
        };
        let mut jumped = false;
        if grounded {
            now.drift = [0.0; 3];
        }
        if now.since_press <= self.early_press && now.since_ground <= self.grace {
            now.drift = [finds.carries.x, 0.0, finds.carries.z];
            up = self.jump_speed() + finds.carries.y.max(0.0);
            (now.since_press, now.since_ground) = (LONG_AGO, LONG_AGO);
            now.rising = true;
            jumped = true;
        }
        if now.rising && (up <= 0.0 || !asks.jump.held) {
            if self.lower_jump && up > 0.0 {
                up *= 0.5;
            }
            now.rising = false;
        }
        up = (up - self.gravity() * finds.pulls * seconds).max(-self.fastest_fall);
        now.moving = [level.x, up, level.z];
        self.going = Some(now);
        Steps {
            speed: Way::of(now.moving) + Way::of(now.drift) + pushed,
            wants,
            swims: false,
            flies: false,
            low: now.low,
            leaves: jumped || thrown,
            jumped,
        }
    }
}

/// What a character's move came to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Came {
    /// It stands on something.
    pub(crate) ground: bool,
    /// Its head met something.
    pub(crate) head: bool,
    /// Something was in its way, that doesn't give.
    pub(crate) wall: bool,
    /// There's something to climb onto ahead, out of the water.
    pub(crate) climbs: bool,
    /// How fast what it stood on went, for one that walked off it.
    pub(crate) carries: Way,
}

impl World {
    /// The way the game's camera looks in a 3D level: straight ahead without
    /// one.
    fn looks3(&self) -> Way {
        let camera = self.camera3().and_then(|id| self.place3(id));
        camera.map_or(v3(0.0, 0.0, 1.0), |place| Way::of(place.turn.0[2]))
    }

    /// The camera the game's seen through in a 3D level.
    pub fn camera3(&self) -> Option<EntityId> {
        let all = self.having(crate::kinds::Kind::Camera3);
        let is_on = |id: &EntityId| {
            let camera = self.in3d(*id).and_then(|is| is.camera.as_ref());
            camera.is_some_and(|c| !c.off) && !self.hidden(*id)
        };
        all.into_iter().find(is_on)
    }

    /// How much the camera `id` sees from top to bottom in degrees, zoomed as
    /// it is.
    pub fn sees3(&self, id: EntityId) -> Option<f32> {
        let angle = f64::from(self.in3d(id)?.camera.as_ref()?.angle);
        let zoom = self.zoom();
        if zoom == 1.0 {
            return Some(angle as f32);
        }
        // Closer by as many times as it's zoomed.
        let half = physics::maths::sine_and_cosine(angle.to_radians() / 2.0);
        let half = angle_of(half.0 as f32 / zoom, half.1 as f32);
        Some((2.0 * half).to_degrees() as f32)
    }

    /// Has the game seen through the camera `id`, and no other: or not, as `on`
    /// says.
    pub fn see_through3(&mut self, id: EntityId, on: bool) {
        for camera in self.having(crate::kinds::Kind::Camera3) {
            let off = if camera == id { !on } else { on };
            let is = self.in3d(camera).and_then(|is| is.camera.as_ref());
            if is.is_some_and(|c| c.off != off && (off || camera == id))
                && let Some(entity) = self.get_mut(camera)
                && let Some(is) = entity.in3d.as_deref_mut()
                && let Some(camera) = &mut is.camera
            {
                camera.off = off;
            }
        }
    }

    /// Runs every character of a 3D level that's on for a tick `seconds` long,
    /// on the input `frame`: the characters moved, and what each did.
    pub fn run_characters3(
        &mut self,
        frame: &Frame,
        seconds: f32,
    ) -> (Vec<EntityId>, Vec<(EntityId, Did)>) {
        let all = self.having(crate::kinds::Kind::Character3);
        let (mut moved, mut did) = (Vec::new(), Vec::new());
        if all.is_empty() {
            return (moved, did);
        }
        let seen = self.looks3();
        let mut bodies = self.lend_bodies3();
        for id in all {
            if !self.runs(id) || self.hidden(id) {
                continue;
            }
            let is = self.in3d(id).and_then(|is| is.character.as_deref());
            let Some((mut c, place)) = is
                .filter(|c| c.on && !c.going.is_some_and(|goes| goes.limp))
                .cloned()
                .zip(self.place3(id))
            else {
                continue;
            };
            // What it carries slows it, by how much of what it could push it is.
            let load = self.carried_by(id).and_then(|what| bodies.weight(what));
            let laden = 1.0 - SLOWED * (load.unwrap_or(0.0) / c.pushes.max(0.01)).min(1.0);
            let [x, y] = frame.get(&c.moves).axis;
            let long = (x * x + y * y).sqrt().max(1.0);
            let (x, y) = (x / long, y / long);
            let was = c.going.unwrap_or_default();
            let up = Way::of(was.up).unit_or(Way::UP);
            let Some((up, pulls)) = bodies.stand_up(id, c.any_way, up, seconds) else {
                continue;
            };
            // From here on up is y, whichever way it stands.
            let frame3 = upright(Way::UP, up).table();
            let own = |v: Way| frame3.back(v);
            let looks = own(seen);
            // Looking straight down, ahead is the camera's own up.
            let (ahead, _) = v3(looks.x, 0.0, looks.z).direction();
            let ahead = ahead.unit_or(v3(0.0, 0.0, 1.0));
            let right = Way::UP.cross(ahead);
            let asks = Asks {
                across: right * x + ahead * y,
                looks,
                ahead: y,
                jump: frame.get(&c.jump),
                crouch: frame.get(&c.crouch).held,
                sprints: frame.get(&c.sprint).held,
                laden,
            };
            let mut to = place;
            let mut goes = was;
            goes.up = up.three();
            goes.turned(own);
            c.going = Some(goes);
            let steps = |finds: &Finds| {
                let deep = finds.deep / place.size;
                let own = Finds {
                    deep,
                    pulls,
                    carries: own(finds.carries),
                    shoved: own(finds.shoved),
                    ..*finds
                };
                let mut steps = c.steps(&asks, &own, seconds);
                steps.speed = frame3.turn(steps.speed);
                steps.wants = frame3.turn(steps.wants);
                steps
            };
            let Some((at, turned, steps, came)) = bodies.walk(id, steps, seconds) else {
                continue;
            };
            to.at = at;
            let mut now = c.going.unwrap_or_default();
            if came.ground && now.moving[1] < 0.0 || came.head && now.moving[1] > 0.0 {
                now.moving[1] = 0.0;
                now.rising = false;
            }
            if was.ground && !came.ground && !steps.leaves && !steps.swims {
                // Walked off what carried it.
                let carries = own(came.carries);
                now.drift = [carries.x, 0.0, carries.z];
            }
            (now.ground, now.wall) = (came.ground, came.wall);
            now.climbs = came.climbs;
            now.turned(|v| frame3.turn(v));
            c.going = Some(now);
            if steps.jumped {
                did.push((id, Did::Jumped));
            }
            let falls = !was.ground && !was.swims && !steps.flies;
            if came.ground && falls && self.has_run3(&was) {
                did.push((id, Did::Landed));
            }
            if came.wall && !was.wall {
                did.push((id, Did::HitWall));
            }
            let faces = own(Way::of(place.turn.0[2])).three();
            let mut yaw = angle_of(faces[0], faces[2]).to_degrees() as f32 + turned;
            let across = own(steps.wants);
            let across = v3(across.x, 0.0, across.z);
            if c.turns && across.length() > 0.05 {
                let to = angle_of(across.x, across.z).to_degrees() as f32;
                let by = (to - yaw + 540.0).rem_euclid(360.0) - 180.0;
                yaw += by.clamp(-TURNS * seconds, TURNS * seconds);
            }
            let tips = up != Way::UP || was.up != UP;
            if tips || turned != 0.0 || c.turns && across != Way::ZERO {
                to.turn = Turn3::from_degrees([0.0, yaw, 0.0]);
            }
            if up != Way::UP {
                to.turn = Turn3(frame3.ways.map(Way::three)).then(&to.turn);
            }
            if let Some(entity) = self.state_mut(id).and_then(|e| e.in3d.as_deref_mut()) {
                entity.character = Some(Box::new(c));
            }
            if to != place {
                self.put3(id, &to);
            }
            bodies.walked(id, self.place3(id).unwrap_or(to));
            bodies.bring_below(self, id);
            moved.push(id);
        }
        self.take_bodies3(bodies);
        (moved, did)
    }

    /// Whether `was` is from a tick it's been moved in: one just put in the
    /// level doesn't land.
    fn has_run3(&self, was: &Goes3) -> bool {
        was.since_ground < LONG_AGO || was.moving != [0.0; 3]
    }
}

/// A camera that goes round what it's in, turned by the player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Round3 {
    /// How high over that thing's place it looks at, in metres.
    #[serde(with = "crate::short")]
    pub high: f32,
    /// How far off it is: 0 sees with its eyes.
    #[serde(with = "crate::short")]
    pub far: f32,
    /// The input action that turns it, by name: a stick.
    pub look: String,
    /// How fast that turns it all the way over, in degrees a second.
    #[serde(with = "crate::short")]
    pub speed: f32,
    /// The mouse turns it too.
    pub mouse: bool,
    /// How far a hundred points of the mouse turn it, in degrees.
    #[serde(with = "crate::short")]
    pub mouse_speed: f32,
    /// Up is down.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub upside_down: bool,
    /// How far down and how far up it looks, in degrees: under 0 is down.
    #[serde(with = "crate::short")]
    pub between: [f32; 2],
    /// It comes nearer rather than being inside or behind something solid.
    pub keeps_clear: bool,
    /// How it's turned while the game runs: none before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<Looks3>,
}

/// How a camera that goes round is turned while the game runs.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Looks3 {
    /// How far round, in degrees.
    pub round: f32,
    /// How far down it looks, in degrees.
    pub down: f32,
    /// How far off it is.
    pub far: f32,
    /// How high it looks at, in the world.
    pub high: f32,
    /// How it's tipped, in degrees, going round one that doesn't stand upright.
    #[serde(skip_serializing_if = "is_level")]
    pub tipped: V3,
}

fn is_level(tipped: &V3) -> bool {
    *tipped == [0.0; 3]
}

impl Looks3 {
    /// How the camera's turned.
    fn turn(&self) -> Turn3 {
        let turn = Turn3::from_degrees([self.down, self.round, 0.0]);
        if is_level(&self.tipped) {
            turn
        } else {
            Turn3::from_degrees(self.tipped).then(&turn)
        }
    }
}

impl Default for Round3 {
    fn default() -> Self {
        Self {
            high: 1.5,
            far: 4.5,
            look: "Look".to_string(),
            speed: 180.0,
            mouse: true,
            mouse_speed: 15.0,
            upside_down: false,
            between: [-75.0, 45.0],
            keeps_clear: true,
            now: None,
        }
    }
}

/// A height no camera's at: it goes straight to where it should be.
const FAR_OFF: f32 = -1.0e7;
/// How much room a camera keeps round itself, in metres.
const ROOM: f32 = 0.2;
/// How fast it goes back out once there's room, in metres a second.
const GOES_OUT: f32 = 6.0;
/// How quickly it follows up and down, a second, and how far behind it's ever
/// left, in metres: stairs don't shake it.
const FOLLOWS: [f32; 2] = [12.0, 0.4];

/// Why a camera can't go round as it is, if it can't.
pub fn round3_problem(is: &Round3) -> Option<String> {
    let [low, high] = is.between;
    if !(0.0..=1000.0).contains(&is.far) || !(-1000.0..=1000.0).contains(&is.high) {
        return Some("a camera goes round up to 1,000 metres off".into());
    }
    if !(0.0..=10_000.0).contains(&is.speed) || !(0.0..=10_000.0).contains(&is.mouse_speed) {
        return Some("a camera turns at up to 10,000 degrees a second".into());
    }
    let now = is.now.unwrap_or_default();
    let numbers = [now.round, now.down, now.far, now.high];
    if !numbers.iter().chain(&now.tipped).all(|v| v.is_finite()) {
        return Some("where a camera is as it goes round is ordinary numbers".into());
    }
    if !(-89.0..=89.0).contains(&low) || !(-89.0..=89.0).contains(&high) || low > high {
        return Some("a camera looks from 89 degrees down to 89 up, the lowest first".into());
    }
    None
}

impl World {
    /// Whether the game's camera goes round what it's in.
    pub(crate) fn camera_goes_round3(&self) -> bool {
        let camera = self.camera3().and_then(|id| self.in3d(id)?.camera.as_ref());
        camera.is_some_and(|c| c.round.is_some())
    }

    /// Whether the game's camera is turned with the mouse.
    pub fn wants_mouse3(&self) -> bool {
        let round = self
            .camera3()
            .and_then(|id| self.in3d(id)?.camera.as_ref()?.round.as_ref());
        round.is_some_and(|r| r.mouse)
    }

    /// Turns the camera as the player looks round, before characters move by
    /// where it looks.
    pub fn look_round3(&mut self, frame: &Frame, seconds: f32) {
        let Some(id) = self.camera3() else {
            return;
        };
        let round = self
            .in3d(id)
            .and_then(|is| is.camera.as_ref()?.round.as_ref());
        let Some((mut round, place)) = round.cloned().zip(self.place3(id)) else {
            return;
        };
        let mut now = round.now.unwrap_or_else(|| {
            let [down, about, _] = place.turn.degrees();
            Looks3 {
                round: about,
                down,
                far: round.far,
                high: FAR_OFF,
                tipped: [0.0; 3],
            }
        });
        let [x, y] = frame.get(&round.look).axis;
        let (mut across, mut up) = (x * round.speed * seconds, y * round.speed * seconds);
        if round.mouse {
            across += frame.mouse[0] * round.mouse_speed * 0.01;
            up -= frame.mouse[1] * round.mouse_speed * 0.01;
        }
        if round.upside_down {
            up = -up;
        }
        now.round = (now.round + across).rem_euclid(360.0);
        now.down = (now.down - up).clamp(-round.between[1], -round.between[0]);
        round.now = Some(now);
        let to = Place3 {
            turn: now.turn(),
            ..place
        };
        self.keep_round3(id, round, &to);
    }

    /// Puts the camera round what it's in, once everything's moved: whether it
    /// has gone anywhere.
    pub fn follow_round3(&mut self, seconds: f32) -> Option<EntityId> {
        let id = self.camera3()?;
        let round = self.in3d(id)?.camera.as_ref()?.round.clone();
        let mut round = round?;
        let mut now = round.now?;
        let whose = self.get(id)?.parent()?;
        let (about, place) = self.place3(whose).zip(self.place3(id))?;
        let whose_is = self.in3d(whose).and_then(|is| is.character.as_deref());
        let lower = whose_is.map_or(0.0, Character3::lower_by);
        let up = whose_is.and_then(|c| c.going).map_or(UP, |goes| goes.up);
        let tipped = Turn3::from_degrees(now.tipped);
        let was = if is_level(&now.tipped) {
            UP
        } else {
            tipped.0[1]
        };
        if up == UP {
            if was != UP {
                // Upright again it looks where it did.
                [now.down, now.round, _] = now.turn().degrees();
                now.tipped = [0.0; 3];
            }
        } else if up != was {
            let turn = upright(Way::of(was), Way::of(up)).table();
            now.tipped = Turn3(turn.ways.map(Way::three)).then(&tipped).degrees();
        }
        // Crouching, it's lower by as much, and no lower than a hand's breadth.
        let looks = (round.high - lower).max(round.high.min(0.2));
        let high = about.at[1] + looks * about.size;
        let behind = high - now.high;
        now.high = if behind.abs() > 5.0 {
            high
        } else {
            let [quick, most] = FOLLOWS;
            let left = behind * (1.0 - (quick * seconds).min(1.0));
            high - left.clamp(-most, most)
        };
        let turn = now.turn();
        let from = if up == UP {
            [about.at[0], now.high, about.at[2]]
        } else {
            crate::in3d::along(about.at, up, looks * about.size)
        };
        let back = turn.0[2].map(|v| -v);
        let far = if round.keeps_clear {
            self.room_to3(whose, from, back, round.far)
        } else {
            round.far
        };
        now.far = far.min(now.far + GOES_OUT * seconds);
        round.now = Some(now);
        let to = Place3 {
            at: crate::in3d::along(from, back, now.far),
            turn,
            ..place
        };
        self.keep_round3(id, round, &to);
        Some(id)
    }

    /// How far a camera can go from `from` along `way`, `far` at most, before
    /// something solid that isn't `whose`.
    fn room_to3(&mut self, whose: EntityId, from: V3, way: V3, far: f32) -> f32 {
        if far <= 0.0 {
            return 0.0;
        }
        let bodies = self.lend_bodies3();
        let room = bodies.room_to(whose, from, way, far, ROOM);
        self.take_bodies3(bodies);
        room
    }

    /// Notes how the camera `id` goes round, and puts it at `to`.
    fn keep_round3(&mut self, id: EntityId, round: Round3, to: &Place3) {
        let camera = self
            .state_mut(id)
            .and_then(|e| e.in3d.as_deref_mut()?.camera.as_mut());
        if let Some(camera) = camera {
            camera.round = Some(round);
        }
        if self.place3(id).is_some_and(|now| now != *to) {
            self.put3(id, to);
        }
    }
}

/// How fast `goes` is going across, for its card.
pub fn pace(goes: &Goes3) -> f32 {
    length([goes.moving[0], 0.0, goes.moving[2]])
}

#[cfg(test)]
#[path = "character3_tests.rs"]
mod tests;
