//! What holds two bodies together: pins, rods, ropes, springs, slides,
//! wheels, welds and pulls, all made of the same few rows: a point held to
//! a point, an angle held, a way along which nothing moves, limits, and
//! motors.

use crate::body::Key;
use crate::maths::{Place, Turn, V2, angle_of, least, most, within};
use crate::solver::{Quick, Soft, both_ways, two};

/// What a joint is called.
pub type JointKey = u64;

/// How a joint springs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// How many times a second it swings: more is stiffer.
    pub hertz: f32,
    /// How quickly it stops swinging: 0 never, 1 without going past.
    pub damping: f32,
}

/// What turns or moves a joint by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motor {
    /// How fast it goes: radians a second for one that turns, units a
    /// second for one that slides.
    pub speed: f32,
    /// The most it pushes or twists.
    pub strength: f32,
}

/// What a joint lets its bodies do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hold {
    /// Turn about one point.
    Pin {
        /// How far it turns, least and most, in radians from how it was
        /// joined.
        limits: Option<(f32, f32)>,
        /// Turned by itself.
        motor: Option<Motor>,
        /// Springs back to an angle.
        spring: Option<(Spring, f32)>,
    },
    /// Stay some way apart: a rod, a rope or a spring.
    Reach {
        /// The nearest they come.
        least: f32,
        /// The farthest they go.
        most: f32,
        /// Springs back to a length.
        spring: Option<(Spring, f32)>,
        /// Lengthens by itself, as a winch or a piston.
        motor: Option<Motor>,
    },
    /// Slide along a line of the first's, not turning.
    Slide {
        /// Which way, as the first sees it.
        way: V2,
        /// How far along, least and most.
        limits: Option<(f32, f32)>,
        /// Moved along by itself.
        motor: Option<Motor>,
        /// Springs back to a place along it.
        spring: Option<(Spring, f32)>,
    },
    /// The second a wheel of the first's: turns freely, and gives along a
    /// line.
    Wheel {
        /// Which way it gives, as the first sees it.
        way: V2,
        /// How far it gives, least and most.
        limits: Option<(f32, f32)>,
        /// How it springs back.
        spring: Option<Spring>,
        /// Turned by itself.
        motor: Option<Motor>,
    },
    /// Stay as they are to each other.
    Weld {
        /// Gives a little in place.
        gives: Option<Spring>,
        /// Gives a little in turning.
        turns: Option<Spring>,
    },
    /// The second's point pulled to the first's, and turned the same, no
    /// harder than so much.
    Pull {
        /// How it's pulled.
        spring: Spring,
        /// The most it pulls.
        strength: f32,
        /// The most it twists: 0 leaves it to turn.
        twist: f32,
    },
}

/// A joint as it's asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// The first body: none is the world itself.
    pub a: Option<Key>,
    /// The second.
    pub b: Key,
    /// Where on the first, from its own place, or where in the world.
    pub at_a: Place,
    /// Where on the second, from its own place.
    pub at_b: V2,
    /// How the second is turned as the first sees it when it's not turned
    /// at all: what angles are measured from.
    pub angle: f32,
    /// What it lets them do.
    pub hold: Hold,
    /// The two still meet each other.
    pub meet: bool,
    /// Breaks when it's pulled harder.
    pub breaks_at: Option<f32>,
    /// Breaks when it's twisted harder.
    pub breaks_twisted: Option<f32>,
}

/// How a joint is now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct JointNow {
    /// How hard it's pulled.
    pub pull: f32,
    /// How hard it's twisted.
    pub twist: f32,
    /// How far it's turned, in radians.
    pub angle: f32,
    /// How far along, or how long.
    pub along: f32,
    /// At one of its limits.
    pub at_limit: bool,
    /// How far its two ends are out of place.
    pub off: f32,
}

/// The pushes a joint gave, kept for the next step.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Given {
    pub(crate) point: V2,
    pub(crate) turn: f32,
    pub(crate) across: f32,
    pub(crate) spring: f32,
    pub(crate) motor: f32,
    pub(crate) low: f32,
    pub(crate) high: f32,
}

/// A joint as it's kept.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KeptJoint {
    /// Where each of its two was, for those that go by themselves: moved, it
    /// wakes the other.
    pub(crate) was: [Option<(Place, Turn)>; 2],
    pub(crate) made: Joint,
    pub(crate) given: Given,
    /// How far it's turned, whole turns counted.
    pub(crate) turned: f32,
    pub(crate) now: JointNow,
    /// Its ends haven't met yet, so they're brought together gently.
    pub(crate) closing: bool,
}

/// A joint ready for a tick's small steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ready {
    pub(crate) key: JointKey,
    pub(crate) a: u32,
    pub(crate) b: u32,
    /// From each middle to its end.
    pub(crate) ra: V2,
    pub(crate) rb: V2,
    /// From the first's middle to the second's.
    pub(crate) between: V2,
    /// The first's own way of its line, in the world.
    pub(crate) way: V2,
    /// How far it's turned as the tick begins.
    pub(crate) turned: f32,
    pub(crate) hold: Hold,
    pub(crate) soft: Soft,
    pub(crate) given: Given,
    pub(crate) fastest: f32,
    /// Which of its two walk: a joint takes them as they go, and never moves
    /// them.
    pub(crate) walks: [bool; 2],
}

/// How far the joint `made` has turned: the nearest whole turn to `was`.
pub(crate) fn turned_now(made: &Joint, a: Turn, b: Turn, was: f32) -> f32 {
    let now = b.seen_from(a).seen_from(Turn::by(made.angle));
    let angle = angle_of(now.s, now.c);
    let whole = 2.0 * std::f32::consts::PI;
    angle + ((was - angle) / whole).round() * whole
}

/// One push along `u`, landing on the second at `rb` and, back, on the
/// first at `ra`.
fn along(a: &mut Quick, b: &mut Quick, u: V2, ra: V2, rb: V2, by: f32) {
    let push = u * by;
    a.push(-push, ra);
    b.push(push, rb);
}

fn twisted(a: &mut Quick, b: &mut Quick, by: f32) {
    a.w -= a.turn_ease * by;
    b.w += b.turn_ease * by;
}

/// One pass of a small step.
#[derive(Clone, Copy)]
struct Pass {
    /// How long the small step is.
    h: f32,
    /// This is the pass that puts right what's out of place.
    putting_right: bool,
    /// How firmly it does.
    soft: Soft,
    /// The fastest it does.
    fastest: f32,
}

impl Pass {
    /// What a row that only pushes one way has given after it: `room` is how
    /// far from its limit it is, `speed` how fast that grows.
    fn limited(&self, given: f32, room: f32, speed: f32, ease: f32) -> f32 {
        let (bias, firm, gives) = if room > 0.0 {
            (room / self.h, 1.0, 0.0)
        } else if self.putting_right {
            let bias = most(self.soft.mends * room, -self.fastest);
            (bias, self.soft.firm, self.soft.gives)
        } else {
            (0.0, 1.0, 0.0)
        };
        most(given - ease * firm * (speed + bias) - gives * given, 0.0)
    }
}

/// What turns or moves a joint, and how far it may.
#[derive(Clone, Copy)]
struct Drive {
    spring: Option<(Spring, f32)>,
    motor: Option<Motor>,
    limits: Option<(f32, f32)>,
}

impl Drive {
    /// How fast the motor turning at `speed` goes from `at` in a step of `h`:
    /// no farther than its limit, so the two never push against each other.
    fn toward(&self, speed: f32, at: f32, h: f32) -> f32 {
        match self.limits {
            Some((_, high)) if speed > 0.0 => least(speed, most((high - at) / h, 0.0)),
            Some((low, _)) => most(speed, least((low - at) / h, 0.0)),
            None => speed,
        }
    }
}

/// A line pushes go along: which way, from each middle to its end, and
/// from the first's end to the second's.
#[derive(Clone, Copy)]
struct Rail {
    u: V2,
    ra: V2,
    rb: V2,
    apart: V2,
}

impl Rail {
    /// How fast the second's end leaves the first's along it.
    fn speed(&self, a: &Quick, b: &Quick) -> f32 {
        (b.at(self.rb) - a.at(self.ra)).dot(self.u)
    }

    /// How hard a push along it is to feel.
    fn mass(&self, a: &Quick, b: &Quick) -> f32 {
        over(a.gives(self.u, self.ra) + b.gives(self.u, self.rb))
    }

    fn push(&self, a: &mut Quick, b: &mut Quick, by: f32) {
        along(a, b, self.u, self.ra, self.rb, by);
    }
}

/// `alone`, which nothing moves, in place of `body` if it `walks`.
fn unmoved<'a>(body: &'a mut Quick, alone: &'a mut Quick, walks: bool) -> &'a mut Quick {
    if !walks {
        return body;
    }
    (alone.ease, alone.turn_ease) = (V2::ZERO, 0.0);
    alone
}

fn over(ease: f32) -> f32 {
    if ease > 1.0e-12 { 1.0 / ease } else { 0.0 }
}

impl Ready {
    /// Where its two ends are now: from each middle, and from the first's
    /// to the second's.
    fn ends(&self, a: &Quick, b: &Quick) -> (V2, V2, V2) {
        let (ra, rb) = (a.turned.turn(self.ra), b.turned.turn(self.rb));
        (ra, rb, self.between + b.went - a.went + rb - ra)
    }

    fn turned(&self, a: &Quick, b: &Quick) -> f32 {
        self.turned + b.spun - a.spun
    }

    /// Its line now, and the levers a push along it has.
    fn line(&self, a: &Quick, ra: V2, apart: V2) -> (V2, V2) {
        (a.turned.turn(self.way), ra + apart)
    }

    /// Last step's pushes given again.
    pub(crate) fn warm(&self, all: &mut [Quick]) {
        let Some((a, b)) = two(all, self.a, self.b) else {
            return;
        };
        let (mut alone_a, mut alone_b) = (*a, *b);
        let a = unmoved(a, &mut alone_a, self.walks[0]);
        let b = unmoved(b, &mut alone_b, self.walks[1]);
        let (ra, rb, apart) = self.ends(a, b);
        let g = &self.given;
        match self.hold {
            Hold::Pin { .. } | Hold::Weld { .. } | Hold::Pull { .. } => {
                a.push(-g.point, ra);
                b.push(g.point, rb);
                twisted(a, b, g.turn + g.spring + g.motor + g.low - g.high);
            }
            Hold::Reach { .. } => {
                let u = apart.direction().0;
                along(a, b, u, ra, rb, g.spring + g.motor + g.low - g.high);
            }
            Hold::Slide { .. } => {
                let (u, ra) = self.line(a, ra, apart);
                along(a, b, u, ra, rb, g.spring + g.motor + g.low - g.high);
                along(a, b, u.left(), ra, rb, g.across);
                twisted(a, b, g.turn);
            }
            Hold::Wheel { .. } => {
                let (u, ra) = self.line(a, ra, apart);
                along(a, b, u, ra, rb, g.spring + g.low - g.high);
                along(a, b, u.left(), ra, rb, g.across);
                twisted(a, b, g.motor);
            }
        }
    }

    /// One pass: `putting_right` for the one that puts right what's out of
    /// place.
    pub(crate) fn solve(&mut self, all: &mut [Quick], h: f32, putting_right: bool) {
        let Some((a, b)) = two(all, self.a, self.b) else {
            return;
        };
        let (mut alone_a, mut alone_b) = (*a, *b);
        let a = unmoved(a, &mut alone_a, self.walks[0]);
        let b = unmoved(b, &mut alone_b, self.walks[1]);
        let stiff = if putting_right {
            self.soft
        } else {
            Soft::STIFF
        };
        let pass = Pass {
            h,
            putting_right,
            soft: self.soft,
            fastest: self.fastest,
        };
        let (ra, rb, apart) = self.ends(a, b);
        let u = apart.direction().0;
        let mut rail = Rail { u, ra, rb, apart };
        match self.hold {
            Hold::Pin {
                limits,
                motor,
                spring,
            } => {
                let drive = Drive {
                    spring,
                    motor,
                    limits,
                };
                self.turning(a, b, drive, pass);
                self.point(a, b, rail, stiff, None);
            }
            Hold::Weld { gives, turns } => {
                self.unturned(a, b, turns, pass);
                let soft = gives.map_or(stiff, |s| Soft::new(s.hertz, s.damping, h));
                if gives.is_none() && !putting_right {
                    rail.apart = V2::ZERO;
                }
                self.point(a, b, rail, soft, None);
            }
            Hold::Pull {
                spring,
                strength,
                twist,
            } => {
                let soft = Soft::new(spring.hertz, spring.damping, h);
                if twist > 0.0 {
                    let angle = angle_near(self.turned(a, b));
                    let mass = over(a.turn_ease + b.turn_ease);
                    let was = self.given.turn;
                    let next = was
                        - mass * soft.firm * (b.w - a.w + soft.mends * angle)
                        - soft.gives * was;
                    self.given.turn = within(next, -h * twist, h * twist);
                    twisted(a, b, self.given.turn - was);
                }
                self.point(a, b, rail, soft, Some(h * strength));
            }
            Hold::Reach {
                least,
                most,
                spring,
                motor,
            } => {
                if most - least < 1.0e-4 && spring.is_none() {
                    self.rod(a, b, rail, most, stiff, pass);
                    return;
                }
                let limits = Some((least, most));
                let drive = Drive {
                    spring,
                    motor,
                    limits,
                };
                self.sliding(a, b, rail, drive, pass);
            }
            Hold::Slide {
                limits,
                motor,
                spring,
                ..
            } => {
                (rail.u, rail.ra) = self.line(a, ra, apart);
                let drive = Drive {
                    spring,
                    motor,
                    limits,
                };
                self.sliding(a, b, rail, drive, pass);
                self.unturned(a, b, None, pass);
                self.across(a, b, rail, stiff, pass);
            }
            Hold::Wheel {
                limits,
                spring,
                motor,
                ..
            } => {
                let turns = Drive {
                    spring: None,
                    motor,
                    limits: None,
                };
                self.turning(a, b, turns, pass);
                (rail.u, rail.ra) = self.line(a, ra, apart);
                let drive = Drive {
                    spring: spring.map(|s| (s, 0.0)),
                    motor: None,
                    limits,
                };
                self.sliding(a, b, rail, drive, pass);
                self.across(a, b, rail, stiff, pass);
            }
        }
    }

    /// Kept turned as they were to each other, giving as `gives` says.
    fn unturned(&mut self, a: &mut Quick, b: &mut Quick, gives: Option<Spring>, pass: Pass) {
        let soft = match gives {
            Some(s) => Soft::new(s.hertz, s.damping, pass.h),
            None if pass.putting_right => pass.soft,
            None => Soft::STIFF,
        };
        let mass = over(a.turn_ease + b.turn_ease);
        let bias = within(soft.mends * self.turned(a, b), -30.0, 30.0);
        let was = self.given.turn;
        self.given.turn = was - mass * soft.firm * (b.w - a.w + bias) - soft.gives * was;
        twisted(a, b, self.given.turn - was);
    }

    /// Held `length` apart, both ways at once.
    fn rod(
        &mut self,
        a: &mut Quick,
        b: &mut Quick,
        rail: Rail,
        length: f32,
        soft: Soft,
        pass: Pass,
    ) {
        let was = self.given.low - self.given.high;
        let off = rail.apart.dot(rail.u) - length;
        let bias = within(soft.mends * off, -pass.fastest, pass.fastest);
        let speed = rail.speed(a, b) + bias;
        let now = was - rail.mass(a, b) * soft.firm * speed - soft.gives * was;
        (self.given.low, self.given.high) = (most(now, 0.0), most(-now, 0.0));
        rail.push(a, b, now - was);
    }

    /// The second's end pushed to the first's, no harder than `most_push`.
    fn point(
        &mut self,
        a: &mut Quick,
        b: &mut Quick,
        rail: Rail,
        soft: Soft,
        most_push: Option<f32>,
    ) {
        let (ra, rb) = (rail.ra, rail.rb);
        let mut bias = rail.apart * soft.mends;
        if most_push.is_none() {
            let (way, fast) = bias.direction();
            if fast > self.fastest {
                bias = way * self.fastest;
            }
        }
        let speed = b.at(rb) - a.at(ra) + bias;
        let was = self.given.point;
        let mut now = was - both_ways(a, b, ra, rb, speed) * soft.firm - was * soft.gives;
        if let Some(limit) = most_push {
            let (way, hard) = now.direction();
            if hard > limit {
                now = way * limit;
            }
        }
        self.given.point = now;
        a.push(was - now, ra);
        b.push(now - was, rb);
    }

    /// The spring, motor and limits of something that turns.
    fn turning(&mut self, a: &mut Quick, b: &mut Quick, drive: Drive, pass: Pass) {
        let mass = over(a.turn_ease + b.turn_ease);
        let angle = self.turned(a, b);
        if let Some((spring, rest)) = drive.spring {
            let soft = Soft::new(spring.hertz, spring.damping, pass.h);
            let was = self.given.spring;
            let bias = soft.mends * (angle - rest);
            self.given.spring = was - mass * soft.firm * (b.w - a.w + bias) - soft.gives * was;
            twisted(a, b, self.given.spring - was);
        }
        if let Some(motor) = drive.motor {
            let was = self.given.motor;
            let limit = pass.h * motor.strength;
            let speed = b.w - a.w - drive.toward(motor.speed, angle, pass.h);
            self.given.motor = within(was - mass * speed, -limit, limit);
            twisted(a, b, self.given.motor - was);
        }
        if let Some((low, high)) = drive.limits {
            let pass = Pass {
                fastest: 8.0,
                ..pass
            };
            let was = self.given.low;
            self.given.low = pass.limited(was, angle - low, b.w - a.w, mass);
            twisted(a, b, self.given.low - was);
            let was = self.given.high;
            self.given.high = pass.limited(was, high - angle, a.w - b.w, mass);
            twisted(a, b, was - self.given.high);
        }
    }

    /// The spring, motor and limits of something that goes along `rail`.
    fn sliding(&mut self, a: &mut Quick, b: &mut Quick, rail: Rail, drive: Drive, pass: Pass) {
        let mass = rail.mass(a, b);
        let at = rail.apart.dot(rail.u);
        if let Some((spring, rest)) = drive.spring {
            let soft = Soft::new(spring.hertz, spring.damping, pass.h);
            let was = self.given.spring;
            let speed = rail.speed(a, b) + soft.mends * (at - rest);
            self.given.spring = was - mass * soft.firm * speed - soft.gives * was;
            rail.push(a, b, self.given.spring - was);
        }
        if let Some(motor) = drive.motor {
            let was = self.given.motor;
            let limit = pass.h * motor.strength;
            let speed = rail.speed(a, b) - drive.toward(motor.speed, at, pass.h);
            self.given.motor = within(was - mass * speed, -limit, limit);
            rail.push(a, b, self.given.motor - was);
        }
        if let Some((low, high)) = drive.limits {
            let was = self.given.low;
            self.given.low = pass.limited(was, at - low, rail.speed(a, b), mass);
            rail.push(a, b, self.given.low - was);
            let was = self.given.high;
            self.given.high = pass.limited(was, high - at, -rail.speed(a, b), mass);
            rail.push(a, b, was - self.given.high);
        }
    }

    /// Kept on `rail`: the line turns with the first, which its longer lever
    /// accounts for.
    fn across(&mut self, a: &mut Quick, b: &mut Quick, rail: Rail, soft: Soft, pass: Pass) {
        let side = Rail {
            u: rail.u.left(),
            ..rail
        };
        let off = side.apart.dot(side.u);
        let bias = within(soft.mends * off, -pass.fastest, pass.fastest);
        let was = self.given.across;
        let speed = side.speed(a, b) + bias;
        self.given.across = was - side.mass(a, b) * soft.firm * speed - soft.gives * was;
        side.push(a, b, self.given.across - was);
    }

    /// How it is after a tick's steps of `h` seconds.
    pub(crate) fn now(&self, all: &[Quick], h: f32) -> JointNow {
        let (Some(a), Some(b)) = (all.get(self.a as usize), all.get(self.b as usize)) else {
            return JointNow::default();
        };
        let (_, _, apart) = self.ends(a, b);
        let g = &self.given;
        let per = 1.0 / h;
        let limit = g.low - g.high;
        let at_limit = limit != 0.0;
        let mut now = JointNow {
            angle: self.turned(a, b),
            at_limit,
            ..JointNow::default()
        };
        match self.hold {
            Hold::Pin { .. } | Hold::Weld { .. } | Hold::Pull { .. } => {
                now.pull = g.point.length() * per;
                now.twist = (g.turn + limit).abs() * per;
                now.off = apart.length();
            }
            Hold::Reach { .. } => {
                now.pull = (g.spring + g.motor + limit).abs() * per;
                now.along = apart.length();
            }
            Hold::Slide { .. } | Hold::Wheel { .. } => {
                let u = a.turned.turn(self.way);
                now.along = apart.dot(u);
                let rail = g.spring + limit;
                now.pull = (g.across * g.across + rail * rail).sqrt() * per;
                now.twist = g.turn.abs() * per;
                now.off = apart.dot(u.left()).abs();
            }
        }
        now
    }
}

/// `angle` as the turn of less than half a turn that ends the same.
fn angle_near(angle: f32) -> f32 {
    let whole = 2.0 * std::f32::consts::PI;
    angle - (angle / whole).round() * whole
}
