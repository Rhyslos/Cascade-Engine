//! What holds two bodies together: balls, hinges, rods, ropes, springs, slides,
//! wheels, welds and pulls, all made of the same few rows: a point held to a
//! point, a turn held, one way along or about which something's held, limits,
//! springs and motors.
//!
//! A joint has three ways of its own, carried by each of the two bodies. Its
//! main way is up, y: what a hinge turns about, what a slide goes along, what a
//! wheel gives along (its axle is x), and the middle of where a ball swings.

use crate::body::Key;
use crate::maths::{M3, Place, S3, Turn, V3, least, most, within};
use crate::solver::{Heft, Quick, Soft, four, three};
use physics::maths::angle_of;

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
    /// How fast it goes: radians a second for one that turns, units a second
    /// for one that slides.
    pub speed: f32,
    /// The most it pushes or twists.
    pub strength: f32,
}

/// What a joint lets its bodies do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hold {
    /// Turn any way about one point.
    Ball {
        /// How far the second's main way may lean from the first's, in radians.
        swings: Option<f32>,
        /// How far it may turn about its main way, least and most.
        twists: Option<(f32, f32)>,
        /// The most it's held back from turning at all, as by muscles.
        stiff: f32,
    },
    /// Turn about the main way alone.
    Hinge {
        /// How far it turns, least and most, in radians from how it was joined.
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
    /// Slide along the main way, not turning.
    Slide {
        /// How far along, least and most.
        limits: Option<(f32, f32)>,
        /// Moved along by itself.
        motor: Option<Motor>,
        /// Springs back to a place along it.
        spring: Option<(Spring, f32)>,
    },
    /// The second a wheel of the first's: turns about its axle, and gives along
    /// the main way.
    Wheel {
        /// How far it gives, least and most.
        limits: Option<(f32, f32)>,
        /// How it springs back.
        spring: Option<Spring>,
        /// Turned by itself.
        motor: Option<Motor>,
        /// How far it's steered about the main way, in radians.
        steers: f32,
    },
    /// Stay as they are to each other.
    Weld {
        /// Gives a little in place.
        gives: Option<Spring>,
        /// Gives a little in turning.
        turns: Option<Spring>,
    },
    /// The second's point pulled to the first's, and turned the same, no harder
    /// than so much.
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
    pub at_b: V3,
    /// How the joint's own ways lie on the first, or in the world.
    pub turn_a: Turn,
    /// How they lie on the second.
    pub turn_b: Turn,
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
    /// How hard it's pulled, over the last tick.
    pub pull: f32,
    /// How hard it's twisted, but by its own motor or spring.
    pub twist: f32,
    /// How far it's turned about its main way, or a wheel about its axle, in
    /// radians.
    pub angle: f32,
    /// How far its main way leans, in radians.
    pub leans: f32,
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
    pub(crate) point: V3,
    pub(crate) turn: V3,
    pub(crate) across: [f32; 2],
    pub(crate) straight: [f32; 2],
    pub(crate) spring: f32,
    pub(crate) motor: f32,
    pub(crate) low: f32,
    pub(crate) high: f32,
    pub(crate) lean: f32,
}

impl Given {
    /// For steps `by` times as long.
    pub(crate) fn times(&mut self, by: f32) {
        self.point = self.point * by;
        self.turn = self.turn * by;
        self.across = self.across.map(|v| v * by);
        self.straight = self.straight.map(|v| v * by);
        for given in [
            &mut self.spring,
            &mut self.motor,
            &mut self.low,
            &mut self.high,
            &mut self.lean,
        ] {
            *given *= by;
        }
    }

    /// Every number of it.
    pub(crate) fn each(&self, mut hear: impl FnMut(f32)) {
        self.point.three().into_iter().for_each(&mut hear);
        self.turn.three().into_iter().for_each(&mut hear);
        self.across.into_iter().for_each(&mut hear);
        self.straight.into_iter().for_each(&mut hear);
        let rest = [self.spring, self.motor, self.low, self.high, self.lean];
        rest.into_iter().for_each(&mut hear);
    }
}

/// A joint as it's kept.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KeptJoint {
    pub(crate) made: Joint,
    pub(crate) given: Given,
    pub(crate) now: JointNow,
    /// Where each of its two was, for those that go by themselves: moved, it
    /// wakes the other.
    pub(crate) was: [Option<(Place, Turn)>; 2],
    /// Its ends haven't met yet, so they're brought together gently.
    pub(crate) closing: bool,
    /// They came nearer in the last step.
    pub(crate) closes: bool,
}

/// A joint ready for a tick's small steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ready {
    pub(crate) key: JointKey,
    pub(crate) a: u32,
    pub(crate) b: u32,
    /// From each middle to its end, as the tick begins.
    pub(crate) ra: V3,
    pub(crate) rb: V3,
    /// From the first's middle to the second's.
    pub(crate) between: V3,
    /// How the joint's ways lie on each.
    pub(crate) turn_a: Turn,
    pub(crate) turn_b: Turn,
    pub(crate) hold: Hold,
    pub(crate) soft: Soft,
    pub(crate) given: Given,
    /// The fastest what's out of place is put right.
    pub(crate) fastest: f32,
    /// The most it's ever given in one small step: something locked can't go
    /// where it's asked however hard it's pushed.
    pub(crate) strongest: f32,
    /// How far it's turned, whole turns counted.
    pub(crate) turned: f32,
    /// All it has pulled and twisted this tick.
    pub(crate) pulled: V3,
    pub(crate) twisted: V3,
    pub(crate) at_limit: bool,
    /// How it stands in this small step.
    pub(crate) stands: Stands,
}

/// How a joint and its two bodies stand: the same until they've moved.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Stands {
    ease_a: V3,
    ease_b: V3,
    turn_a: S3,
    turn_b: S3,
    /// From each middle to its end, and from the first's end to the second's.
    ra: V3,
    rb: V3,
    apart: V3,
    /// The joint's ways on each.
    qa: Turn,
    qb: Turn,
    fa: M3,
    fb: M3,
    /// What undoes how easily its two ends part.
    holds: S3,
    /// How far a ball leans, and how far a ball or a hinge is turned.
    leans: About,
    turns: About,
    /// How far a hinge is off its line, and how hard it is to turn that way
    /// about each of the two ways across it.
    off: V3,
    hard: [f32; 2],
}

/// A way something's turned about, how far, and how hard it is to turn so.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct About {
    u: V3,
    angle: f32,
    hard: f32,
}

/// How far something turned as `q` about up is turned: the nearest whole turn to
/// `was`.
pub(crate) fn turned_about_up(q: Turn, was: f32) -> f32 {
    whole_turns(half_turned(q), was)
}

/// The same, less than a whole turn.
fn half_turned(q: Turn) -> f32 {
    2.0 * angle_of(q.v.y, q.w)
}

fn whole_turns(angle: f32, was: f32) -> f32 {
    let whole = 2.0 * std::f32::consts::PI;
    angle + ((was - angle) / whole).round() * whole
}

/// One pass of a small step.
#[derive(Clone, Copy)]
struct Pass {
    /// How long the small step is.
    h: f32,
    /// This is the pass that puts right what's out of place.
    putting_right: bool,
    /// How firmly it does, and in this pass.
    soft: Soft,
    stiff: Soft,
    /// The fastest it does.
    fastest: f32,
    strongest: f32,
}

impl Pass {
    /// What a row that only pushes one way has given after it: `room` is how far
    /// from its limit it is, `speed` how fast that grows.
    fn limited(&self, given: f32, room: f32, speed: f32, ease: f32) -> f32 {
        let (bias, firm, gives) = if room > 0.0 {
            (room / self.h, 1.0, 0.0)
        } else if self.putting_right {
            let bias = most(self.soft.mends * room, -self.fastest);
            (bias, self.soft.firm, self.soft.gives)
        } else {
            (0.0, 1.0, 0.0)
        };
        let now = given - ease * firm * (speed + bias) - gives * given;
        within(now, 0.0, self.strongest)
    }

    fn soft_of(&self, spring: Option<Spring>) -> Soft {
        spring.map_or(self.stiff, |s| Soft::new(s.hertz, s.damping, self.h))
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
    /// How fast the motor turning at `speed` goes from `at` in a step of `h`: no
    /// farther than its limit, so the two never push against each other.
    fn toward(&self, speed: f32, at: f32, h: f32) -> f32 {
        match self.limits {
            Some((_, high)) if speed > 0.0 => least(speed, most((high - at) / h, 0.0)),
            Some((low, _)) => most(speed, least((low - at) / h, 0.0)),
            None => speed,
        }
    }
}

fn over(ease: f32) -> f32 {
    if ease > 1.0e-30 { 1.0 / ease } else { 0.0 }
}

/// What undoes `table`, leaving out the axes it's nothing on.
fn undone(table: &S3) -> S3 {
    let [x, y, z, ..] = table.0;
    let big = most(x, most(y, z));
    table.undone_but([x, y, z].map(|v| v <= 1.0e-6 * big))
}

/// `v`, no longer than `long`.
fn no_longer(v: V3, long: f32) -> V3 {
    let (way, far) = v.direction();
    if far > long { way * long } else { v }
}

/// The two bodies as they go, and how the joint stands between them.
#[derive(Clone, Copy)]
struct Two {
    va: V3,
    wa: V3,
    vb: V3,
    wb: V3,
    is: Stands,
}

/// One way pushes go along: which, and from each middle to where they land.
#[derive(Clone, Copy)]
struct Rail {
    u: V3,
    ra: V3,
    rb: V3,
}

/// How easily `heft` is turned now, `q` being how far it's gone.
fn turn_ease(heft: &Heft, q: &Quick) -> S3 {
    match heft.tumbles {
        Some((ways, _, ease)) => S3::turned(&q.turn().then(ways).table(), ease),
        None => heft.turn_ease,
    }
}

impl Stands {
    fn of(ready: &Ready, all: &[Quick], hefts: &[Heft]) -> Self {
        let (a, b) = (&all[ready.a as usize], &all[ready.b as usize]);
        let (ha, hb) = (&hefts[ready.a as usize], &hefts[ready.b as usize]);
        let (ta, tb) = (a.turn(), b.turn());
        let (ra, rb) = (ta.turn(ready.ra), tb.turn(ready.rb));
        let (qa, qb) = (ta.then(ready.turn_a), tb.then(ready.turn_b));
        let mut is = Self {
            ease_a: ha.ease,
            ease_b: hb.ease,
            turn_a: turn_ease(ha, a),
            turn_b: turn_ease(hb, b),
            ra,
            rb,
            apart: ready.between + three(b.went) - three(a.went) + rb - ra,
            qa,
            qb,
            fa: qa.table(),
            fb: qb.table(),
            ..Self::default()
        };
        if !matches!(ready.hold, Hold::Reach { .. }) {
            is.holds = undone(&is.gives());
        }
        match ready.hold {
            Hold::Ball { .. } => {
                let (u, angle) = is.lean();
                let about = (is.fa.ways[1] + is.fb.ways[1]).direction().0;
                let turned = turned_about_up(is.seen(), 0.0);
                is.leans = is.about(u, angle);
                is.turns = is.about(about, turned);
            }
            Hold::Hinge { .. } => {
                let [x, up, z] = is.fa.ways;
                is.turns = is.about(up, half_turned(is.seen()));
                is.off = is.off_line(up, is.fb.ways[1]);
                is.hard = [x, z].map(|u| is.hard_about(u));
            }
            _ => {}
        }
        is
    }

    fn about(&self, u: V3, angle: f32) -> About {
        let hard = self.hard_about(u);
        About { u, angle, hard }
    }

    fn turns(&self) -> S3 {
        self.turn_a.with(&self.turn_b)
    }

    /// How hard a twist about `u` is to feel.
    fn hard_about(&self, u: V3) -> f32 {
        over(u.dot(self.turns().of(u)))
    }

    /// How much harder turning about `u` is with the two ends held together, each
    /// swinging about them, than about their own middles.
    fn heavier_about(&self, u: V3) -> f32 {
        let one = |r: V3, turn: &S3, ease: V3, other: V3| {
            let alone = over(u.dot(turn.of(u)));
            let [mine, theirs] = [ease, other].map(|e| (e.x + e.y + e.z) / 3.0);
            let out = r.cross(u).length_squared();
            // How heavy the ends feel to it: all of it, held by the world.
            (alone, alone + out * over(mine + theirs))
        };
        let (a, held_a) = one(self.ra, &self.turn_a, self.ease_a, self.ease_b);
        let (b, held_b) = one(self.rb, &self.turn_b, self.ease_b, self.ease_a);
        let both = |a: f32, b: f32| {
            if a <= 0.0 || b <= 0.0 {
                a + b
            } else {
                a * b / (a + b)
            }
        };
        both(held_a, held_b) * over(both(a, b))
    }

    /// How easily a push at the two ends parts them.
    fn gives(&self) -> S3 {
        let ease = self.ease_a + self.ease_b;
        let each = [
            V3::of([1.0, 0.0, 0.0]),
            V3::of([0.0, 1.0, 0.0]),
            V3::of([0.0, 0.0, 1.0]),
        ];
        let [x, y, z] = each.map(|p| {
            let a = self.turn_a.of(self.ra.cross(p)).cross(self.ra);
            let b = self.turn_b.of(self.rb.cross(p)).cross(self.rb);
            p.each_by(ease) + a + b
        });
        S3([x.x, y.y, z.z, x.y, x.z, y.z])
    }

    /// The line `u`, which the first carries: a push along it lands on the first
    /// where the second's end is.
    fn rail(&self, u: V3) -> Rail {
        Rail {
            u,
            ra: self.ra + self.apart,
            rb: self.rb,
        }
    }

    fn hard_along(&self, rail: Rail) -> f32 {
        let (a, b) = (rail.ra.cross(rail.u), rail.rb.cross(rail.u));
        let straight = rail.u.dot(rail.u.each_by(self.ease_a + self.ease_b));
        over(straight + a.dot(self.turn_a.of(a)) + b.dot(self.turn_b.of(b)))
    }

    /// How the second's ways lie as the first sees them.
    fn seen(&self) -> Turn {
        let q = self.qb.seen_from(self.qa);
        if q.w < 0.0 {
            Turn { v: -q.v, w: -q.w }
        } else {
            q
        }
    }

    /// The way about which the second's main way leans, and how far: no way if
    /// it doesn't.
    fn lean(&self) -> (V3, f32) {
        let (a, b) = (self.fa.ways[1], self.fb.ways[1]);
        let (way, sine) = a.cross(b).direction();
        (way, angle_of(sine, a.dot(b)))
    }

    /// How far `is`, a way of the second's, is off `along`, the short way back.
    fn off_line(&self, along: V3, is: V3) -> V3 {
        let (way, sine) = along.cross(is).direction();
        way * angle_of(sine, along.dot(is))
    }
}

impl Two {
    fn of(ready: &Ready, all: &[Quick], hefts: &[Heft]) -> Self {
        let (a, b) = (&all[ready.a as usize], &all[ready.b as usize]);
        let (ha, hb) = (&hefts[ready.a as usize], &hefts[ready.b as usize]);
        Self {
            va: three(a.v),
            wa: a.spin(ha),
            vb: three(b.v),
            wb: b.spin(hb),
            is: ready.stands,
        }
    }

    fn keep(&self, ready: &Ready, all: &mut [Quick], hefts: &[Heft]) {
        for (n, v, w) in [(ready.a, self.va, self.wa), (ready.b, self.vb, self.wb)] {
            // The first of all is what nothing moves.
            if n != 0 {
                let q = &mut all[n as usize];
                q.v = four(v);
                q.set_spin(&hefts[n as usize], w);
            }
        }
    }

    fn push(&mut self, p: V3, ra: V3, rb: V3) {
        self.va -= p.each_by(self.is.ease_a);
        self.wa -= self.is.turn_a.of(ra.cross(p));
        self.vb += p.each_by(self.is.ease_b);
        self.wb += self.is.turn_b.of(rb.cross(p));
    }

    fn twist(&mut self, t: V3) {
        self.wa -= self.is.turn_a.of(t);
        self.wb += self.is.turn_b.of(t);
    }

    /// How fast the second turns as the first sees it.
    fn spin(&self) -> V3 {
        self.wb - self.wa
    }

    /// How fast the second's end leaves the first's.
    fn parting(&self) -> V3 {
        self.vb + self.wb.cross(self.is.rb) - self.va - self.wa.cross(self.is.ra)
    }

    fn speed_along(&self, rail: Rail) -> f32 {
        let speed = self.vb + self.wb.cross(rail.rb) - self.va - self.wa.cross(rail.ra);
        speed.dot(rail.u)
    }

    fn push_along(&mut self, rail: Rail, by: f32) {
        self.push(rail.u * by, rail.ra, rail.rb);
    }
}

/// How a wheel steered `by` lies on the first: its axle, and two ways across it.
fn axle(fa: &M3, by: f32) -> [V3; 3] {
    let up = fa.ways[1];
    let axle = if by == 0.0 {
        fa.ways[0]
    } else {
        Turn::about(up, by).turn(fa.ways[0])
    };
    [axle, up, axle.cross(up)]
}

impl Ready {
    /// Notes how it stands now, as the small step's moves have left its bodies.
    pub(crate) fn look(&mut self, all: &[Quick], hefts: &[Heft]) {
        self.stands = Stands::of(self, all, hefts);
    }

    /// Last step's pushes given again.
    pub(crate) fn warm(&self, all: &mut [Quick], hefts: &[Heft]) {
        let mut two = Two::of(self, all, hefts);
        let g = &self.given;
        let line = g.spring + g.motor + g.low - g.high;
        match self.hold {
            Hold::Ball { .. } => {
                let (way, about) = (two.is.leans.u, two.is.turns.u);
                two.twist(g.turn - way * g.lean + about * (g.low - g.high));
                two.push(g.point, two.is.ra, two.is.rb);
            }
            Hold::Weld { .. } | Hold::Pull { .. } => {
                two.twist(g.turn);
                two.push(g.point, two.is.ra, two.is.rb);
            }
            Hold::Hinge { .. } => {
                let [x, up, z] = two.is.fa.ways;
                two.twist(up * line + x * g.straight[0] + z * g.straight[1]);
                two.push(g.point, two.is.ra, two.is.rb);
            }
            Hold::Reach { .. } => {
                let rail = Rail {
                    u: two.is.apart.direction().0,
                    ra: two.is.ra,
                    rb: two.is.rb,
                };
                two.push_along(rail, line);
            }
            Hold::Slide { .. } => {
                let [x, up, z] = two.is.fa.ways;
                let push = up * line + x * g.across[0] + z * g.across[1];
                let rail = two.is.rail(up);
                two.twist(g.turn);
                two.push(push, rail.ra, rail.rb);
            }
            Hold::Wheel { steers, .. } => {
                let [x, up, z] = two.is.fa.ways;
                let [about, one, other] = axle(&two.is.fa, steers);
                let push = up * (line - g.motor) + x * g.across[0] + z * g.across[1];
                let rail = two.is.rail(up);
                two.twist(about * g.motor + one * g.straight[0] + other * g.straight[1]);
                two.push(push, rail.ra, rail.rb);
            }
        }
        two.keep(self, all, hefts);
    }

    /// One pass: `putting_right` for the one that puts right what's out of
    /// place.
    pub(crate) fn solve(&mut self, all: &mut [Quick], hefts: &[Heft], h: f32, putting_right: bool) {
        let mut two = Two::of(self, all, hefts);
        let pass = Pass {
            h,
            putting_right,
            soft: self.soft,
            stiff: if putting_right { self.soft } else { Soft::FIRM },
            fastest: self.fastest,
            strongest: self.strongest,
        };
        match self.hold {
            Hold::Ball {
                swings,
                twists,
                stiff,
            } => {
                self.held_back(&mut two, h * stiff);
                self.leaning(&mut two, swings, twists, pass);
                self.point(&mut two, pass.stiff, None);
            }
            Hold::Hinge {
                limits,
                motor,
                spring,
            } => {
                let drive = Drive {
                    spring,
                    motor,
                    limits,
                };
                let About { u, angle, hard } = two.is.turns;
                self.turned = whole_turns(angle, self.turned);
                self.turning(&mut two, (u, hard), drive, pass);
                let [x, _, z] = two.is.fa.ways;
                let (off, hard) = (two.is.off, two.is.hard);
                self.straight(&mut two, [x, z], (off, hard), pass);
                self.point(&mut two, pass.stiff, None);
            }
            Hold::Weld { gives, turns } => {
                self.unturned(&mut two, pass.soft_of(turns), None);
                if gives.is_none() && !putting_right {
                    two.is.apart = V3::ZERO;
                }
                self.point(&mut two, pass.soft_of(gives), None);
            }
            Hold::Pull {
                spring,
                strength,
                twist,
            } => {
                let soft = Soft::new(spring.hertz, spring.damping, h);
                if twist > 0.0 {
                    self.unturned(&mut two, soft, Some(h * twist));
                }
                self.point(&mut two, soft, Some(h * strength));
            }
            Hold::Reach {
                least,
                most,
                spring,
                motor,
            } => {
                let rail = Rail {
                    u: two.is.apart.direction().0,
                    ra: two.is.ra,
                    rb: two.is.rb,
                };
                if most - least < 1.0e-4 && spring.is_none() && motor.is_none() {
                    self.rod(&mut two, rail, most, pass);
                } else {
                    let drive = Drive {
                        spring,
                        motor,
                        limits: Some((least, most)),
                    };
                    self.sliding(&mut two, rail, drive, pass);
                }
            }
            Hold::Slide {
                limits,
                motor,
                spring,
            } => {
                let drive = Drive {
                    spring,
                    motor,
                    limits,
                };
                let rail = two.is.rail(two.is.fa.ways[1]);
                self.sliding(&mut two, rail, drive, pass);
                self.unturned(&mut two, pass.stiff, None);
                self.across(&mut two, pass);
            }
            Hold::Wheel {
                limits,
                spring,
                motor,
                steers,
            } => {
                let turns = Drive {
                    spring: None,
                    motor,
                    limits: None,
                };
                let ways = axle(&two.is.fa, steers);
                let hard = two.is.hard_about(ways[0]);
                self.turning(&mut two, (ways[0], hard), turns, pass);
                let gives = Drive {
                    spring: spring.map(|s| (s, 0.0)),
                    motor: None,
                    limits,
                };
                let rail = two.is.rail(two.is.fa.ways[1]);
                self.sliding(&mut two, rail, gives, pass);
                let [along, x, z] = ways;
                let off = two.is.off_line(along, two.is.fb.ways[0]);
                let hard = [x, z].map(|u| two.is.hard_about(u));
                self.straight(&mut two, [x, z], (off, hard), pass);
                self.across(&mut two, pass);
            }
        }
        two.keep(self, all, hefts);
    }

    /// The second's end pushed to the first's, no harder than `most_push`.
    fn point(&mut self, two: &mut Two, soft: Soft, most_push: Option<f32>) {
        let mut bias = two.is.apart * soft.mends;
        if most_push.is_none() {
            bias = no_longer(bias, self.fastest);
        }
        let speed = two.parting() + bias;
        let was = self.given.point;
        let mut now = was - two.is.holds.of(speed) * soft.firm - was * soft.gives;
        now = no_longer(now, most_push.unwrap_or(self.strongest));
        self.given.point = now;
        two.push(now - was, two.is.ra, two.is.rb);
    }

    /// Kept turned as they were to each other, twisted no harder than
    /// `most_twist`.
    fn unturned(&mut self, two: &mut Two, soft: Soft, most_twist: Option<f32>) {
        let off = two.is.qb.then(two.is.qa.undone()).as_way();
        let speed = two.spin() + no_longer(off * soft.mends, 30.0);
        let was = self.given.turn;
        let mut now = was - undone(&two.is.turns()).of(speed) * soft.firm - was * soft.gives;
        now = no_longer(now, most_twist.unwrap_or(self.strongest));
        self.given.turn = now;
        two.twist(now - was);
    }

    /// Held back from turning at all, twisted no harder than `most_twist`.
    fn held_back(&mut self, two: &mut Two, most_twist: f32) {
        if most_twist <= 0.0 {
            return;
        }
        let was = self.given.turn;
        let now = was - undone(&two.is.turns()).of(two.spin());
        self.given.turn = no_longer(now, most_twist);
        two.twist(self.given.turn - was);
    }

    /// A ball's limits: how far it leans, and how far it turns about its main
    /// way.
    fn leaning(
        &mut self,
        two: &mut Two,
        swings: Option<f32>,
        twists: Option<(f32, f32)>,
        pass: Pass,
    ) {
        let pass = Pass {
            fastest: 8.0,
            ..pass
        };
        if let Some(swings) = swings {
            let (way, leans, hard) = (two.is.leans.u, two.is.leans.angle, two.is.leans.hard);
            if way == V3::ZERO {
                self.given.lean = 0.0;
            } else {
                let was = self.given.lean;
                let speed = -two.spin().dot(way);
                self.given.lean = pass.limited(was, swings - leans, speed, hard);
                two.twist(way * (was - self.given.lean));
            }
        }
        if let Some((low, high)) = twists {
            self.limited_about(two, two.is.turns, (low, high), pass);
        }
    }

    /// Turned no farther than between two angles.
    fn limited_about(
        &mut self,
        two: &mut Two,
        About { u, angle, hard }: About,
        (low, high): (f32, f32),
        pass: Pass,
    ) {
        let was = self.given.low;
        self.given.low = pass.limited(was, angle - low, two.spin().dot(u), hard);
        two.twist(u * (self.given.low - was));
        let was = self.given.high;
        self.given.high = pass.limited(was, high - angle, -two.spin().dot(u), hard);
        two.twist(u * (was - self.given.high));
    }

    /// The spring, motor and limits of something that turns about `u`, as `hard`
    /// to turn so as that.
    fn turning(&mut self, two: &mut Two, (u, hard): (V3, f32), drive: Drive, pass: Pass) {
        let angle = self.turned;
        if let Some((spring, rest)) = drive.spring {
            let soft = Soft::new(spring.hertz, spring.damping, pass.h);
            let soft = soft.for_heavy(two.is.heavier_about(u));
            let was = self.given.spring;
            let speed = two.spin().dot(u) + soft.mends * (angle - rest);
            self.given.spring = was - hard * soft.firm * speed - soft.gives * was;
            two.twist(u * (self.given.spring - was));
        }
        if let Some(motor) = drive.motor {
            let was = self.given.motor;
            let limit = pass.h * motor.strength;
            let speed = two.spin().dot(u) - drive.toward(motor.speed, angle, pass.h);
            self.given.motor = within(was - hard * speed, -limit, limit);
            two.twist(u * (self.given.motor - was));
        }
        if let Some(limits) = drive.limits {
            let pass = Pass {
                fastest: 8.0,
                ..pass
            };
            self.limited_about(two, About { u, angle, hard }, limits, pass);
        }
    }

    /// Kept turning about one line alone, that it's `off` by now: `ways` are the
    /// two across it, as `hard` to turn about as that.
    fn straight(&mut self, two: &mut Two, ways: [V3; 2], (off, hard): (V3, [f32; 2]), pass: Pass) {
        let soft = pass.stiff;
        let bias = no_longer(off * soft.mends, 30.0);
        for (n, u) in ways.into_iter().enumerate() {
            let was = self.given.straight[n];
            let speed = two.spin().dot(u) + bias.dot(u);
            let now = was - hard[n] * soft.firm * speed - soft.gives * was;
            let now = within(now, -self.strongest, self.strongest);
            self.given.straight[n] = now;
            two.twist(u * (now - was));
        }
    }

    /// Held `length` apart, both ways at once.
    fn rod(&mut self, two: &mut Two, rail: Rail, length: f32, pass: Pass) {
        let soft = pass.stiff;
        let was = self.given.low - self.given.high;
        let off = two.is.apart.dot(rail.u) - length;
        let bias = within(soft.mends * off, -pass.fastest, pass.fastest);
        let speed = two.speed_along(rail) + bias;
        let now = was - two.is.hard_along(rail) * soft.firm * speed - soft.gives * was;
        let now = within(now, -self.strongest, self.strongest);
        (self.given.low, self.given.high) = (most(now, 0.0), most(-now, 0.0));
        two.push_along(rail, now - was);
    }

    /// The spring, motor and limits of something that goes along `rail`.
    fn sliding(&mut self, two: &mut Two, rail: Rail, drive: Drive, pass: Pass) {
        let hard = two.is.hard_along(rail);
        let at = two.is.apart.dot(rail.u);
        if let Some((spring, rest)) = drive.spring {
            let soft = Soft::new(spring.hertz, spring.damping, pass.h);
            let was = self.given.spring;
            let speed = two.speed_along(rail) + soft.mends * (at - rest);
            self.given.spring = was - hard * soft.firm * speed - soft.gives * was;
            two.push_along(rail, self.given.spring - was);
        }
        if let Some(motor) = drive.motor {
            let was = self.given.motor;
            let limit = pass.h * motor.strength;
            let speed = two.speed_along(rail) - drive.toward(motor.speed, at, pass.h);
            self.given.motor = within(was - hard * speed, -limit, limit);
            two.push_along(rail, self.given.motor - was);
        }
        if let Some((low, high)) = drive.limits {
            let was = self.given.low;
            self.given.low = pass.limited(was, at - low, two.speed_along(rail), hard);
            two.push_along(rail, self.given.low - was);
            let was = self.given.high;
            self.given.high = pass.limited(was, high - at, -two.speed_along(rail), hard);
            two.push_along(rail, was - self.given.high);
        }
    }

    /// Kept on the first's main way.
    fn across(&mut self, two: &mut Two, pass: Pass) {
        let soft = pass.stiff;
        let [x, _, z] = two.is.fa.ways;
        for (n, u) in [x, z].into_iter().enumerate() {
            let rail = two.is.rail(u);
            let bias = within(
                soft.mends * two.is.apart.dot(u),
                -pass.fastest,
                pass.fastest,
            );
            let was = self.given.across[n];
            let speed = two.speed_along(rail) + bias;
            let now = was - two.is.hard_along(rail) * soft.firm * speed - soft.gives * was;
            let now = within(now, -self.strongest, self.strongest);
            self.given.across[n] = now;
            two.push_along(rail, now - was);
        }
    }

    /// This small step's pushes added to the tick's.
    pub(crate) fn count(&mut self) {
        let g = &self.given;
        let limit = g.low - g.high;
        let turns = matches!(self.hold, Hold::Ball { .. } | Hold::Hinge { .. });
        let rail = if turns { 0.0 } else { g.spring + limit };
        // Only how hard they are altogether matters: each has a way of its own.
        self.pulled += g.point + V3::of([rail, g.across[0], g.across[1]]);
        if matches!(self.hold, Hold::Reach { .. }) {
            self.pulled += V3::of([g.motor, 0.0, 0.0]);
        }
        self.twisted += g.turn + V3::of([g.straight[0], g.straight[1], 0.0]);
        if turns {
            self.twisted += V3::of([0.0, 0.0, limit.abs() + g.lean]);
        }
        self.at_limit |= limit != 0.0 || g.lean != 0.0;
    }

    /// How it is after a tick `seconds` long, the small steps' pushes counted
    /// over `h` each.
    pub(crate) fn now(&self, all: &[Quick], hefts: &[Heft], (seconds, h): (f32, f32)) -> JointNow {
        let two = Two::of(self, all, hefts);
        let per = 1.0 / most(seconds, h);
        let mut now = JointNow {
            pull: self.pulled.length() * per,
            twist: self.twisted.length() * per,
            at_limit: self.at_limit,
            angle: self.turned,
            ..JointNow::default()
        };
        match self.hold {
            Hold::Ball { .. } => {
                now.angle = turned_about_up(two.is.seen(), 0.0);
                now.leans = two.is.lean().1;
                now.off = two.is.apart.length();
            }
            Hold::Hinge { .. } => {
                now.angle = turned_about_up(two.is.seen(), self.turned);
                now.off = two.is.apart.length();
            }
            Hold::Weld { .. } | Hold::Pull { .. } => now.off = two.is.apart.length(),
            Hold::Reach { .. } => now.along = two.is.apart.length(),
            Hold::Slide { .. } | Hold::Wheel { .. } => {
                let up = two.is.fa.ways[1];
                now.along = two.is.apart.dot(up);
                now.off = (two.is.apart - up * now.along).length();
                if let Hold::Wheel { steers, .. } = self.hold {
                    let [about, up, _] = axle(&two.is.fa, steers);
                    let [_, own, _] = two.is.fb.ways;
                    let angle = angle_of(up.cross(own).dot(about), up.dot(own));
                    now.angle = whole_turns(angle, self.turned);
                }
            }
        }
        now
    }
}

#[cfg(test)]
#[path = "joints_tests.rs"]
mod tests;
