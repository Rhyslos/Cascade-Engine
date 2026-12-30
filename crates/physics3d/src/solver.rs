//! One tick's pushes worked out: many small steps, in each of which every
//! contact in turn puts right how fast its two bodies come together, soft while
//! they're being pushed apart and firm after they've moved. Sliding and
//! twisting share one limit, as an even plate's do.
//!
//! One source works out one contact at a time or four ([`Lanes`]), the same to
//! the last bit. Contacts done together share nothing that moves.

use crate::lanes::{F4, Lanes, W3, of_table};
use crate::maths::{HALF_TURN, S3, Turn, V3, least, most, within};
use crate::spinning;
use crate::touching::{MARGIN, MOST_POINTS};

/// How a body goes while a tick is worked out: each three numbers and a spare.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(align(64))]
pub(crate) struct Quick {
    pub(crate) v: [f32; 4],
    /// How it spins. What spins unevenly ([`Heft::tumbles`]) has it as it's seen
    /// by itself as it lay when the tick began: how hard it is to turn is as it
    /// was then, and what's long and thin would gain from being pushed as if it
    /// still lay so.
    pub(crate) w: [f32; 4],
    /// How far its middle has gone since the tick began, and turned.
    pub(crate) went: [f32; 4],
    pub(crate) turned: [f32; 4],
}

/// Three numbers and a spare.
pub(crate) fn four(v: V3) -> [f32; 4] {
    [v.x, v.y, v.z, 0.0]
}

/// The first three.
#[inline(always)]
pub(crate) fn three([x, y, z, _]: [f32; 4]) -> V3 {
    V3 { x, y, z }
}

impl Default for Quick {
    fn default() -> Self {
        Self {
            v: [0.0; 4],
            w: [0.0; 4],
            went: [0.0; 4],
            turned: [0.0, 0.0, 0.0, 1.0],
        }
    }
}

impl Quick {
    /// How far it's turned since the tick began.
    #[inline(always)]
    pub(crate) fn turn(&self) -> Turn {
        Turn {
            v: three(self.turned),
            w: self.turned[3],
        }
    }

    /// How it spins in the world.
    #[inline(always)]
    pub(crate) fn spin(&self, heft: &Heft) -> V3 {
        match heft.tumbles {
            Some(_) => self.turn().turn(three(self.w)),
            None => three(self.w),
        }
    }

    /// Set spinning so in the world.
    #[inline(always)]
    pub(crate) fn set_spin(&mut self, heft: &Heft, w: V3) {
        self.w = four(match heft.tumbles {
            Some(_) => self.turn().back(w),
            None => w,
        });
    }

    /// How fast the point `r` from its middle goes.
    #[inline(always)]
    pub(crate) fn at(&self, r: V3) -> V3 {
        three(self.v) + three(self.w).cross(r)
    }

    /// Pushed `p` at `r` from its middle, once.
    #[inline(always)]
    pub(crate) fn push(&mut self, body: &Heft, p: V3, r: V3) {
        self.v = four(three(self.v) + p.each_by(body.ease));
        self.w = four(three(self.w) + body.turn_ease.of(r.cross(p)));
    }
}

/// How easily a body is moved and turned, through a tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Heft {
    /// Along each axis: 0 for not at all.
    pub(crate) ease: V3,
    /// Turned, as it lay when the tick began.
    pub(crate) turn_ease: S3,
    /// How its own three ways lay then, and how hard it is to turn about each
    /// and one over that: only for what spins unevenly by itself.
    pub(crate) tumbles: Option<(Turn, V3, V3)>,
}

impl Heft {
    /// Something long and thin made a little harder to spin about its length, as
    /// it's joined to others: what spins too easily never rests on a joint.
    pub(crate) fn steadied(&mut self) {
        let Some((ways, hard, _)) = self.tumbles else {
            return;
        };
        let greatest = most(hard.x, most(hard.y, hard.z));
        let at_least = |v: f32| most(v, 0.05 * greatest);
        let hard = V3::of(hard.three().map(at_least));
        let ease = V3::of(hard.three().map(|v| 1.0 / v));
        self.turn_ease = S3::turned(&ways.table(), ease);
        self.tumbles = Some((ways, hard, ease));
    }

    /// Whether nothing moves it.
    pub(crate) fn is_stiff(&self) -> bool {
        self.ease == V3::ZERO && self.turn_ease == S3::default()
    }

    /// How easily it's moved, unturned, the way it's easiest.
    fn loosest(&self) -> f32 {
        most(self.ease.x, most(self.ease.y, self.ease.z))
    }

    /// How easily a push at `r` could move it that way, whichever that is: as
    /// much as any does, however small or big it is.
    fn loosest_at(&self, r: V3) -> f32 {
        let [x, y, z, ..] = self.turn_ease.0;
        // About any line but the one from its middle to there.
        let turns = (x + y + z) * r.length_squared() - r.dot(self.turn_ease.of(r));
        self.loosest() + most(turns, 0.0)
    }

    /// Whether a push along `n` moves it unturned at all, and not only a hair as
    /// something locked does along a way a hair off.
    fn is_free_along(&self, n: V3) -> bool {
        n.dot(n.each_by(self.ease)) > 1.0e-3 * self.loosest()
    }

    /// How easily a push along `n`, one unit long, at `r` moves it that way.
    pub(crate) fn gives(&self, n: V3, r: V3) -> f32 {
        let turn = r.cross(n);
        n.dot(n.each_by(self.ease)) + turn.dot(self.turn_ease.of(turn))
    }
}

/// How springy something is, made ready for steps `h` long.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Soft {
    /// How much of what's off is put right a second.
    pub(crate) mends: f32,
    /// How firmly.
    pub(crate) firm: f32,
    /// How much of the last push is given up.
    pub(crate) gives: f32,
}

impl Soft {
    /// Firm: what's off isn't put right at all.
    pub(crate) const FIRM: Soft = Soft {
        mends: 0.0,
        firm: 1.0,
        gives: 0.0,
    };

    /// `hertz` swings a second, damped.
    pub(crate) fn new(hertz: f32, damping: f32, h: f32) -> Self {
        if hertz <= 0.0 {
            return Self::FIRM;
        }
        let swing = 2.0 * HALF_TURN as f32 * hertz;
        let a1 = 2.0 * damping + h * swing;
        let a2 = h * swing * a1;
        let a3 = 1.0 / (1.0 + a2);
        Self {
            mends: swing / a1,
            firm: a2 * a3,
            gives: a3,
        }
    }
}

impl Soft {
    /// The same for something that's `heavy` times as hard to move as a push
    /// alone feels, other things holding it too: it swings as often as told all
    /// the same.
    pub(crate) fn for_heavy(self, heavy: f32) -> Self {
        // What it gives up over what it does, less for something heavier.
        let gives = self.gives / (most(heavy, 1.0) * most(self.firm, 1.0e-12));
        let firm = 1.0 / (1.0 + gives);
        Self {
            firm,
            gives: gives * firm,
            ..self
        }
    }
}

/// How far an even square plate's grip acts from its middle, for how far its
/// corners are.
const PLATE: f32 = 0.541;

/// A point of a contact.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Held<L> {
    /// Where the push lands from each middle, across the way: `r × way`.
    turn_a: W3<L>,
    turn_b: W3<L>,
    /// How far along the way each one's core is, for how the gap changes as it
    /// turns.
    deep_a: L,
    deep_b: L,
    /// The gap as the tick began, and now.
    was: L,
    gap: L,
    ease: L,
    /// The push apart.
    pub(crate) push: L,
    /// How far it is from the middle of them all.
    lever: L,
    /// The greatest push of the tick, and all of them together.
    pub(crate) greatest: L,
    pub(crate) total: L,
}

/// Contacts, as many as `L` is wide.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Block<L> {
    pub(crate) a: [u32; 4],
    pub(crate) b: [u32; 4],
    /// Which touch each is from, past the end for none.
    pub(crate) from: [u32; 4],
    /// The most points any of them has.
    count: u32,
    /// Whether any is hard to roll.
    any_rolls: bool,
    way: W3<L>,
    /// The two ways across it.
    along: [W3<L>; 2],
    ease_a: W3<L>,
    ease_b: W3<L>,
    turn_ease_a: [L; 6],
    turn_ease_b: [L; 6],
    mends: L,
    firm: L,
    gives: L,
    grip: L,
    /// The fastest one push may send either on, however hard it's pressed.
    strongest: L,
    /// How fast one surface slides past the other by itself.
    belt: [L; 2],
    /// The middle of the points, from each middle.
    mid_a: W3<L>,
    mid_b: W3<L>,
    /// What undoes how easily it slides, both ways across at once.
    slides: [L; 3],
    /// The pushes along, and the twist.
    slide: [L; 2],
    twists: L,
    twist: L,
    /// What undoes how easily the two roll over each other, how hard that is,
    /// and the push against it.
    rolls: [L; 6],
    roll_grip: L,
    roll: W3<L>,
    /// How a push at one point moves another: 1-0, 2-0, 2-1, 3-0, 3-1, 3-2.
    crosses: [L; 6],
    pub(crate) points: [Held<L>; MOST_POINTS],
}

/// Two bodies touching, before it's made ready.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Contact {
    pub(crate) a: u32,
    pub(crate) b: u32,
    pub(crate) from: u32,
    pub(crate) way: V3,
    pub(crate) soft: Soft,
    pub(crate) grip: f32,
    /// The fastest one push may send either on.
    pub(crate) strongest: f32,
    pub(crate) bounce: f32,
    /// How fast the second's surface slides past the first's by itself.
    pub(crate) belt: V3,
    /// How far out it's hard to roll, and how big what rolls is.
    pub(crate) rolls: f32,
    pub(crate) round: f32,
    /// How far each one's surface is outside its core.
    pub(crate) round_a: f32,
    pub(crate) round_b: f32,
    /// The points: from each middle, and the gap.
    pub(crate) points: [(V3, V3, f32); MOST_POINTS],
    pub(crate) count: usize,
    /// Last tick's pushes.
    pub(crate) had: Pushes,
    /// It's only now being landed on: it's gone over more than once.
    pub(crate) lands: bool,
}

/// What a touch pushed with, kept from tick to tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Pushes {
    pub(crate) out: [f32; MOST_POINTS],
    /// Along, as a way in the world, as the two ways across may be others next
    /// tick.
    pub(crate) along: V3,
    pub(crate) twist: f32,
    pub(crate) roll: V3,
}

impl Pushes {
    /// For steps `by` times as long.
    pub(crate) fn times(&mut self, by: f32) {
        self.out = self.out.map(|p| p * by);
        self.along = self.along * by;
        self.twist *= by;
        self.roll = self.roll * by;
    }
}

impl Block<f32> {
    /// One contact made ready. None if neither can give.
    pub(crate) fn ready(c: &Contact, a: &Heft, b: &Heft) -> Option<Self> {
        let n = c.way;
        let t1 = n.beside();
        let t2 = n.cross(t1);
        let points = &c.points[..c.count];
        // The points count by how near they are.
        let (mut mid_a, mut mid_b, mut all) = (V3::ZERO, V3::ZERO, 0.0);
        for (ra, rb, gap) in points {
            let share = within(1.0 - gap / MARGIN, 0.05, 1.0);
            mid_a += *ra * share;
            mid_b += *rb * share;
            all += share;
        }
        let over = 1.0 / most(all, 1.0e-6);
        (mid_a, mid_b) = (mid_a * over, mid_b * over);
        let straight = n.dot(n.each_by(a.ease + b.ease));
        // Something locked gives a hair's breadth along a way a hair off:
        // that's no giving at all.
        let undone = |gives: f32, loosest: f32| {
            if gives > 1.0e-6 * loosest {
                1.0 / gives
            } else {
                0.0
            }
        };
        let mut held = [Held {
            was: 1.0,
            gap: 1.0,
            ..Held::none()
        }; MOST_POINTS];
        let mut crosses = [0.0; 6];
        let mut gives_any = false;
        for (i, (ra, rb, gap)) in points.iter().enumerate() {
            let (turn_a, turn_b) = (ra.cross(n), rb.cross(n));
            let (ia, ib) = (a.turn_ease.of(turn_a), b.turn_ease.of(turn_b));
            let gives = straight + turn_a.dot(ia) + turn_b.dot(ib);
            for j in 0..i {
                let (qa, qb, _) = &points[j];
                crosses[i * (i - 1) / 2 + j] = straight + qa.cross(n).dot(ia) + qb.cross(n).dot(ib);
            }
            let ease = undone(gives, a.loosest_at(*ra) + b.loosest_at(*rb));
            gives_any |= ease > 0.0;
            held[i] = Held {
                turn_a: W3::each(|_| turn_a),
                turn_b: W3::each(|_| turn_b),
                deep_a: ra.dot(n) - 0.5 * gap - c.round_a,
                deep_b: rb.dot(n) + 0.5 * gap + c.round_b,
                was: *gap,
                gap: *gap,
                ease,
                push: c.had.out[i],
                lever: (*ra - mid_a).length(),
                greatest: 0.0,
                total: 0.0,
            };
        }
        if !gives_any {
            return None;
        }
        if c.count == 1 {
            // A ball spun like a top comes to rest too.
            held[0].lever = 0.04 * c.round;
        }
        // How easily it slides, both ways across at once.
        let (a1, a2) = (mid_a.cross(t1), mid_a.cross(t2));
        let (b1, b2) = (mid_b.cross(t1), mid_b.cross(t2));
        let (ia1, ib1) = (a.turn_ease.of(a1), b.turn_ease.of(b1));
        let (ia2, ib2) = (a.turn_ease.of(a2), b.turn_ease.of(b2));
        let ease = a.ease + b.ease;
        let k11 = t1.dot(t1.each_by(ease)) + a1.dot(ia1) + b1.dot(ib1);
        let k12 = t1.dot(t2.each_by(ease)) + a2.dot(ia1) + b2.dot(ib1);
        let k22 = t2.dot(t2.each_by(ease)) + a2.dot(ia2) + b2.dot(ib2);
        let whole = k11 * k22 - k12 * k12;
        let slides = if whole > 1.0e-6 * k11 * k22 {
            let by = 1.0 / whole;
            [k22 * by, -k12 * by, k11 * by]
        } else {
            let loosest = a.loosest_at(mid_a) + b.loosest_at(mid_b);
            [undone(k11, loosest), 0.0, undone(k22, loosest)]
        };
        let both = a.turn_ease.with(&b.turn_ease);
        let twists = undone(n.dot(both.of(n)), both.0[0] + both.0[1] + both.0[2]);
        let has_rolls = c.rolls > 0.0 && c.round > 0.0;
        let stiff = [0, 1, 2].map(|i| both.0[i] <= 0.0);
        let had = &c.had;
        Some(Self {
            a: [c.a; 4],
            b: [c.b; 4],
            from: [c.from; 4],
            count: c.count as u32,
            any_rolls: has_rolls,
            way: W3::each(|_| n),
            along: [W3::each(|_| t1), W3::each(|_| t2)],
            ease_a: W3::each(|_| a.ease),
            ease_b: W3::each(|_| b.ease),
            turn_ease_a: a.turn_ease.0,
            turn_ease_b: b.turn_ease.0,
            mends: c.soft.mends,
            firm: c.soft.firm,
            gives: c.soft.gives,
            grip: c.grip,
            strongest: c.strongest,
            belt: [c.belt.dot(t1), c.belt.dot(t2)],
            mid_a: W3::each(|_| mid_a),
            mid_b: W3::each(|_| mid_b),
            slides,
            slide: [had.along.dot(t1), had.along.dot(t2)],
            twists,
            twist: had.twist,
            rolls: if has_rolls {
                both.undone_but(stiff).0
            } else {
                [0.0; 6]
            },
            roll_grip: c.rolls * c.round,
            roll: W3::each(|_| if has_rolls { had.roll } else { V3::ZERO }),
            crosses,
            points: held,
        })
    }

    /// Nothing: a contact of nobody's.
    fn nobody() -> Self {
        Self {
            a: [0; 4],
            b: [0; 4],
            from: [u32::MAX; 4],
            count: 0,
            any_rolls: false,
            way: W3::zero(),
            along: [W3::zero(); 2],
            ease_a: W3::zero(),
            ease_b: W3::zero(),
            turn_ease_a: [0.0; 6],
            turn_ease_b: [0.0; 6],
            mends: 0.0,
            firm: 1.0,
            gives: 0.0,
            grip: 0.0,
            strongest: 0.0,
            belt: [0.0; 2],
            mid_a: W3::zero(),
            mid_b: W3::zero(),
            slides: [0.0; 3],
            slide: [0.0; 2],
            twists: 0.0,
            twist: 0.0,
            rolls: [0.0; 6],
            roll_grip: 0.0,
            roll: W3::zero(),
            crosses: [0.0; 6],
            points: [Held {
                was: 1.0,
                gap: 1.0,
                ..Held::none()
            }; MOST_POINTS],
        }
    }
}

impl Held<f32> {
    fn none() -> Self {
        Self {
            turn_a: W3::zero(),
            turn_b: W3::zero(),
            deep_a: 0.0,
            deep_b: 0.0,
            was: 0.0,
            gap: 0.0,
            ease: 0.0,
            push: 0.0,
            lever: 0.0,
            greatest: 0.0,
            total: 0.0,
        }
    }
}

impl<L: Lanes> Block<L> {
    /// Four side by side, or as many as it's wide.
    fn gather(four: [&Block<f32>; 4]) -> Self {
        macro_rules! number {
            ($($of:tt)+) => { L::each(|n| four[n].$($of)+) };
        }
        macro_rules! way {
            ($($of:tt)+) => { W3 { x: number!($($of)+.x), y: number!($($of)+.y), z: number!($($of)+.z) } };
        }
        macro_rules! six {
            ($of:ident) => {
                [
                    number!($of[0]),
                    number!($of[1]),
                    number!($of[2]),
                    number!($of[3]),
                    number!($of[4]),
                    number!($of[5]),
                ]
            };
        }
        macro_rules! names {
            ($of:ident) => {
                [
                    four[0].$of[0],
                    four[1].$of[0],
                    four[2].$of[0],
                    four[3].$of[0],
                ]
            };
        }
        macro_rules! point {
            ($i:literal) => {
                Held {
                    turn_a: way!(points[$i].turn_a),
                    turn_b: way!(points[$i].turn_b),
                    deep_a: number!(points[$i].deep_a),
                    deep_b: number!(points[$i].deep_b),
                    was: number!(points[$i].was),
                    gap: number!(points[$i].gap),
                    ease: number!(points[$i].ease),
                    push: number!(points[$i].push),
                    lever: number!(points[$i].lever),
                    greatest: number!(points[$i].greatest),
                    total: number!(points[$i].total),
                }
            };
        }
        Self {
            a: names!(a),
            b: names!(b),
            from: names!(from),
            count: four.iter().fold(0, |n, b| n.max(b.count)),
            any_rolls: four.iter().any(|b| b.any_rolls),
            way: way!(way),
            along: [way!(along[0]), way!(along[1])],
            ease_a: way!(ease_a),
            ease_b: way!(ease_b),
            turn_ease_a: six!(turn_ease_a),
            turn_ease_b: six!(turn_ease_b),
            mends: number!(mends),
            firm: number!(firm),
            gives: number!(gives),
            grip: number!(grip),
            strongest: number!(strongest),
            belt: [number!(belt[0]), number!(belt[1])],
            mid_a: way!(mid_a),
            mid_b: way!(mid_b),
            slides: [number!(slides[0]), number!(slides[1]), number!(slides[2])],
            slide: [number!(slide[0]), number!(slide[1])],
            twists: number!(twists),
            twist: number!(twist),
            rolls: six!(rolls),
            roll_grip: number!(roll_grip),
            roll: way!(roll),
            crosses: six!(crosses),
            points: [point!(0), point!(1), point!(2), point!(3)],
        }
    }

    /// What the contact at `lane` pushed with, its greatest and its whole push
    /// at each point.
    pub(crate) fn pushes(&self, lane: usize) -> (Pushes, [(f32, f32); MOST_POINTS]) {
        let [t1, t2] = self.along.map(|w| w.at(lane));
        let along = t1 * self.slide[0].at(lane) + t2 * self.slide[1].at(lane);
        (
            Pushes {
                out: self.points.map(|p| p.push.at(lane)),
                along,
                twist: self.twist.at(lane),
                roll: self.roll.at(lane),
            },
            self.points.map(|p| (p.greatest.at(lane), p.total.at(lane))),
        )
    }
}

/// How several bodies go.
#[derive(Clone, Copy)]
struct Going<L> {
    v: W3<L>,
    w: W3<L>,
}

impl<L: Lanes> Going<L> {
    #[inline(always)]
    fn of(all: &[Quick], which: &[u32; 4]) -> Self {
        let [x, y, z, _] = L::rows(|n| all[which[n] as usize].v);
        let v = W3 { x, y, z };
        let [x, y, z, _] = L::rows(|n| all[which[n] as usize].w);
        Self {
            v,
            w: W3 { x, y, z },
        }
    }

    #[inline(always)]
    fn keep(self, all: &mut [Quick], which: &[u32; 4]) {
        let none = L::all(0.0);
        let W3 { x, y, z } = self.v;
        L::columns([x, y, z, none], |n, v| all[which[n] as usize].v = v);
        let W3 { x, y, z } = self.w;
        L::columns([x, y, z, none], |n, w| all[which[n] as usize].w = w);
    }
}

/// Last tick's pushes given again.
pub(crate) fn warm<L: Lanes>(all: &mut [Quick], blocks: &[Block<L>]) {
    for c in blocks {
        let (mut a, mut b) = (Going::<L>::of(all, &c.a), Going::<L>::of(all, &c.b));
        let mut out = L::all(0.0);
        let (mut turn_a, mut turn_b) = (W3::zero(), W3::zero());
        for p in &c.points[..c.count as usize] {
            out = out + p.push;
            turn_a = turn_a.plus(p.turn_a.by(p.push));
            turn_b = turn_b.plus(p.turn_b.by(p.push));
        }
        let along = c.along[0].by(c.slide[0]).plus(c.along[1].by(c.slide[1]));
        let push = c.way.by(out).plus(along);
        let twist = c.way.by(c.twist).plus(c.roll);
        turn_a = turn_a.plus(c.mid_a.cross(along)).plus(twist);
        turn_b = turn_b.plus(c.mid_b.cross(along)).plus(twist);
        a.v = a.v.minus(push.each_by(c.ease_a));
        b.v = b.v.plus(push.each_by(c.ease_b));
        a.w = a.w.minus(of_table(&c.turn_ease_a, turn_a));
        b.w = b.w.plus(of_table(&c.turn_ease_b, turn_b));
        a.keep(all, &c.a);
        b.keep(all, &c.b);
    }
}

/// How far apart the points are now, from how both have moved and turned since
/// the tick began.
#[inline(always)]
fn look_again<L: Lanes>(all: &[Quick], c: &mut Block<L>) {
    let moved = |which: &[u32; 4]| {
        let [x, y, z, _] = L::rows(|n| all[which[n] as usize].went);
        let went = W3 { x, y, z };
        let [x, y, z, w] = L::rows(|n| all[which[n] as usize].turned);
        (went, W3 { x, y, z }, w)
    };
    let (went_a, ta, wa) = moved(&c.a);
    let (went_b, tb, wb) = moved(&c.b);
    let n = c.way;
    let nearer = n.dot(went_b.minus(went_a));
    let two = L::all(2.0);
    // The whole of what a turn does along the way, not only its first part: for
    // a point `r` out it's `across · (r × n) + along (r · n)`.
    let turn = |t: W3<L>, w: L| {
        let lean = t.dot(n);
        let across = t.by(w).plus(t.cross(n).by(lean)).by(two);
        (across, two * (lean * lean - t.dot(t)))
    };
    let (across_a, along_a) = turn(ta, wa);
    let (across_b, along_b) = turn(tb, wb);
    for p in &mut c.points[..c.count as usize] {
        p.gap = p.was + nearer + across_b.dot(p.turn_b) + along_b * p.deep_b
            - across_a.dot(p.turn_a)
            - along_a * p.deep_a;
    }
}

/// Every contact gone over once: pushed `apart` no faster than `fastest`, or
/// only stopped from coming nearer.
pub(crate) fn solve<L: Lanes>(
    all: &mut [Quick],
    blocks: &mut [Block<L>],
    per_step: f32,
    apart: bool,
    fastest: f32,
) {
    let none = L::all(0.0);
    let one = L::all(1.0);
    let ahead = L::all(per_step);
    let most_apart = L::all(-fastest);
    let plate = L::all(PLATE);
    for c in blocks {
        if !apart {
            look_again(all, c);
        }
        let (mut a, mut b) = (Going::<L>::of(all, &c.a), Going::<L>::of(all, &c.b));
        let count = c.count as usize;
        let n = c.way;
        let (mut out, mut lever) = (none, none);
        for p in &c.points[..count] {
            out = out + p.push;
            lever = lever + p.push * p.lever;
        }
        if c.any_rolls {
            let speed = b.w.minus(a.w);
            // What's along the way is twisting, not rolling.
            let speed = speed.minus(n.by(speed.dot(n)));
            let had = c.roll;
            let now = had.minus(of_table(&c.rolls, speed));
            let long = (now.dot(now) + L::all(1.0e-30)).root();
            let now = now.by((c.roll_grip * out).over(long).least(one));
            c.roll = now;
            let twist = now.minus(had);
            a.w = a.w.minus(of_table(&c.turn_ease_a, twist));
            b.w = b.w.plus(of_table(&c.turn_ease_b, twist));
        }
        // Sliding and twisting, under one limit.
        let slip =
            b.v.plus(b.w.cross(c.mid_b))
                .minus(a.v)
                .minus(a.w.cross(c.mid_a));
        let (v1, v2) = (
            slip.dot(c.along[0]) + c.belt[0],
            slip.dot(c.along[1]) + c.belt[1],
        );
        let [k11, k12, k22] = c.slides;
        let x1 = c.slide[0] - (k11 * v1 + k12 * v2);
        let x2 = c.slide[1] - (k12 * v1 + k22 * v2);
        let twist = c.twist - c.twists * n.dot(b.w.minus(a.w));
        let reach = plate * lever;
        let as_slide = twist * out.over(reach + L::all(1.0e-20));
        let long = (x1 * x1 + x2 * x2 + as_slide * as_slide + L::all(1.0e-30)).root();
        let share = (c.grip * out).over(long).least(one);
        let most_twist = c.grip * reach;
        let (x1, x2) = (x1 * share, x2 * share);
        let twist = (twist * share).most(-most_twist).least(most_twist);
        let along = c.along[0]
            .by(x1 - c.slide[0])
            .plus(c.along[1].by(x2 - c.slide[1]));
        let turn = n.by(twist - c.twist);
        c.slide = [x1, x2];
        c.twist = twist;
        a.v = a.v.minus(along.each_by(c.ease_a));
        b.v = b.v.plus(along.each_by(c.ease_b));
        a.w =
            a.w.minus(of_table(&c.turn_ease_a, c.mid_a.cross(along).plus(turn)));
        b.w =
            b.w.plus(of_table(&c.turn_ease_b, c.mid_b.cross(along).plus(turn)));
        // Apart, last: not sinking in has the final word.
        let closing = n.dot(b.v.minus(a.v));
        let mut speeds = [none; MOST_POINTS];
        for (speed, p) in speeds.iter_mut().zip(&c.points[..count]) {
            *speed = closing + p.turn_b.dot(b.w) - p.turn_a.dot(a.w);
        }
        let mut more = [none; MOST_POINTS];
        for i in 0..count {
            let mut speed = speeds[i];
            for (j, push) in more[..i].iter().enumerate() {
                speed = speed + c.crosses[i * (i - 1) / 2 + j] * *push;
            }
            let p = &mut c.points[i];
            let gap = p.gap * ahead;
            let push = if apart {
                let bias = p.gap.where_over(gap, (c.mends * p.gap).most(most_apart));
                let firm = p.gap.where_over(one, c.firm);
                let gives = p.gap.where_over(none, c.gives);
                -(p.ease * firm * (speed + bias)) - gives * p.push
            } else {
                -(p.ease * (speed + p.gap.where_over(gap, none)))
            };
            let now = (p.push + push).most(none).least(p.ease * c.strongest);
            more[i] = now - p.push;
            p.push = now;
            p.greatest = p.greatest.most(now);
        }
        let mut out = none;
        let (mut turn_a, mut turn_b) = (W3::zero(), W3::zero());
        for (p, more) in c.points[..count].iter().zip(more) {
            out = out + more;
            turn_a = turn_a.plus(p.turn_a.by(more));
            turn_b = turn_b.plus(p.turn_b.by(more));
        }
        let push = n.by(out);
        a.v = a.v.minus(push.each_by(c.ease_a));
        b.v = b.v.plus(push.each_by(c.ease_b));
        a.w = a.w.minus(of_table(&c.turn_ease_a, turn_a));
        b.w = b.w.plus(of_table(&c.turn_ease_b, turn_b));
        a.keep(all, &c.a);
        b.keep(all, &c.b);
    }
}

/// This small step's pushes added to the tick's.
pub(crate) fn count<L: Lanes>(blocks: &mut [Block<L>]) {
    for c in blocks {
        for p in &mut c.points[..c.count as usize] {
            p.total = p.total + p.push;
        }
    }
}

/// Everything moved as fast as it goes for `h` seconds, no faster than
/// `fastest` nor spinning more than `most_spin`, and its spin carried on.
pub(crate) fn go(all: &mut [Quick], hefts: &[Heft], h: f32, fastest: f32, most_spin: f32) {
    for (q, heft) in all.iter_mut().zip(hefts).skip(1) {
        let v = three(q.v).at_most(fastest);
        let w = three(q.w).at_most(most_spin);
        (q.v, q.w) = (four(v), four(w));
        q.went = four(three(q.went) + v * h);
        if w == V3::ZERO {
            continue;
        }
        let turned = if let Some((ways, hard, ease)) = heft.tumbles {
            let was = q.turn();
            let (turn, w) = spinning::carried(was.then(ways), was.turn(w), hard, ease, h);
            let turned = turn.then(ways.undone()).tidied();
            q.w = four(turned.back(w));
            turned
        } else {
            q.turn().turned(w * h)
        };
        q.turned = [turned.v.x, turned.v.y, turned.v.z, turned.w];
    }
}

/// How many times what's being landed on is gone over besides.
pub(crate) const MORE: usize = 3;
/// How many times a knock is passed on to what's touched.
const PASSES: usize = 10;
/// How many colours there are before the rest go one after another.
const COLOURS: usize = 48;

/// What has come to something bouncy faster than `least_speed` sent back, and
/// the knock passed on to whatever that touches.
pub(crate) fn knock(
    all: &mut [Quick],
    hefts: &[Heft],
    contacts: &[Contact],
    told: &mut [f32],
    least_speed: f32,
) {
    if contacts.iter().all(|c| c.bounce <= 0.0) {
        return;
    }
    for _ in 0..PASSES {
        let mut any = false;
        for (c, told) in contacts.iter().zip(told.iter_mut()) {
            if c.bounce <= 0.0 {
                continue;
            }
            let points = &c.points[..c.count];
            let (ha, hb) = (&hefts[c.a as usize], &hefts[c.b as usize]);
            let speed = |all: &[Quick], (ra, rb, _): &(V3, V3, f32)| {
                (all[c.b as usize].at(*rb) - all[c.a as usize].at(*ra)).dot(c.way)
            };
            let came = points
                .iter()
                .fold(0.0f32, |least_yet, p| least(least_yet, speed(all, p)));
            if came >= -least_speed {
                continue;
            }
            any = true;
            // Locked along the way, it could only turn out of it: pushed at one
            // point it goes in at another, harder and harder.
            if !ha.is_free_along(c.way) && !hb.is_free_along(c.way) {
                continue;
            }
            // All its points at once, so what lands flat doesn't start to turn.
            let mut aims = [0.0; MOST_POINTS];
            let mut came_in = [0.0; MOST_POINTS];
            for ((aim, p), came) in aims.iter_mut().zip(points).zip(&mut came_in) {
                let is = speed(all, p);
                *came = is;
                *aim = if is < 0.0 { -is * c.bounce } else { is };
            }
            let mut given = [0.0; MOST_POINTS];
            for _ in 0..8 {
                for (i, p) in points.iter().enumerate() {
                    let gives = ha.gives(c.way, p.0) + hb.gives(c.way, p.1);
                    let now = most(given[i] + (aims[i] - speed(all, p)) / gives, 0.0);
                    let push = c.way * (now - given[i]);
                    given[i] = now;
                    if c.a != 0 {
                        all[c.a as usize].push(ha, -push, p.0);
                    }
                    if c.b != 0 {
                        all[c.b as usize].push(hb, push, p.1);
                    }
                }
            }
            // Nothing goes off with more than it came with, as something locked
            // struck at several corners could: only so much of it is given.
            let (mut before, mut more) = (0.0, 0.0);
            for (i, p) in points.iter().enumerate() {
                before += given[i] * came_in[i];
                more += 0.5 * given[i] * (speed(all, p) - came_in[i]);
            }
            if before + more > 1.0e-3 * more {
                let share = 1.0 - within(-before / more, 0.0, 1.0);
                for (given, p) in given.iter_mut().zip(points) {
                    let back = c.way * (*given * share);
                    *given *= 1.0 - share;
                    if c.a != 0 {
                        all[c.a as usize].push(ha, back, p.0);
                    }
                    if c.b != 0 {
                        all[c.b as usize].push(hb, -back, p.1);
                    }
                }
            }
            *told += given.iter().sum::<f32>();
        }
        if !any {
            return;
        }
    }
}

/// Every contact of a tick, ready: those four at a time, and those one by one.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ready {
    pub(crate) fours: Vec<Block<F4>>,
    pub(crate) ones: Vec<Block<f32>>,
    /// How many of each are being landed on, and come first.
    landing: (usize, usize),
    used: Vec<u64>,
    /// Each made ready alone, and which of them are of each colour.
    alone: Vec<Block<f32>>,
    colours: Vec<Vec<u32>>,
}

impl Ready {
    /// Made anew from `contacts` in their order, all one by one if
    /// `one_by_one`: those worked out together share nothing that moves.
    pub(crate) fn gather(&mut self, contacts: &[Contact], hefts: &[Heft], one_by_one: bool) {
        self.fours.clear();
        self.ones.clear();
        let nobody = Block::nobody();
        for lands in [true, false] {
            self.alone.clear();
            self.used.clear();
            self.used.resize(hefts.len(), 0);
            for of in &mut self.colours {
                of.clear();
            }
            for c in contacts.iter().filter(|c| c.lands == lands) {
                let (ha, hb) = (&hefts[c.a as usize], &hefts[c.b as usize]);
                let Some(ready) = Block::ready(c, ha, hb) else {
                    continue;
                };
                // What nothing moves can be shared.
                let of = |which: u32, heft: &Heft| {
                    if heft.is_stiff() {
                        0
                    } else {
                        self.used[which as usize]
                    }
                };
                let taken = of(c.a, ha) | of(c.b, hb);
                let colour = least(taken.trailing_ones() as f32, COLOURS as f32) as usize;
                if colour < COLOURS {
                    self.used[c.a as usize] |= 1 << colour;
                    self.used[c.b as usize] |= 1 << colour;
                }
                while self.colours.len() <= colour {
                    self.colours.push(Vec::new());
                }
                self.colours[colour].push(self.alone.len() as u32);
                self.alone.push(ready);
            }
            for (n, of) in self.colours.iter().enumerate() {
                if one_by_one || n == COLOURS {
                    let alone = &self.alone;
                    self.ones.extend(of.iter().map(|n| alone[*n as usize]));
                } else {
                    for some in of.chunks(F4::WIDE) {
                        let one = |n: usize| {
                            some.get(n)
                                .map_or(&nobody, |which| &self.alone[*which as usize])
                        };
                        let four = [one(0), one(1), one(2), one(3)];
                        self.fours.push(Block::gather(four));
                    }
                }
            }
            if lands {
                self.landing = (self.fours.len(), self.ones.len());
            }
        }
    }

    /// Last tick's pushes given again.
    pub(crate) fn warm(&self, all: &mut [Quick]) {
        warm(all, &self.fours);
        warm(all, &self.ones);
    }

    /// All gone over once, what's landing more than that.
    pub(crate) fn solve(&mut self, all: &mut [Quick], h: f32, apart: bool, fastest: f32) {
        let per_step = 1.0 / h;
        let (fours, ones) = self.landing;
        if fours + ones > 0 {
            for _ in 0..MORE {
                solve(all, &mut self.fours[..fours], per_step, apart, fastest);
                solve(all, &mut self.ones[..ones], per_step, apart, fastest);
            }
        }
        solve(all, &mut self.fours, per_step, apart, fastest);
        solve(all, &mut self.ones, per_step, apart, fastest);
    }

    /// This small step's pushes added to the tick's.
    pub(crate) fn count(&mut self) {
        count(&mut self.fours);
        count(&mut self.ones);
    }

    /// What each touch pushed with, its greatest and its whole push at each
    /// point.
    pub(crate) fn tell(&self, mut hear: impl FnMut(u32, Pushes, [(f32, f32); MOST_POINTS])) {
        for block in &self.fours {
            for lane in 0..F4::WIDE {
                if block.from[lane] != u32::MAX {
                    let (pushes, points) = block.pushes(lane);
                    hear(block.from[lane], pushes, points);
                }
            }
        }
        for block in &self.ones {
            let (pushes, points) = block.pushes(0);
            hear(block.from[0], pushes, points);
        }
    }
}
