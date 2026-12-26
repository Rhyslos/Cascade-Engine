//! Contacts worked out four at a time: the same sums in the same order as
//! one at a time ([`crate::solver`]), so the same to the last bit, on
//! four pairs that share nothing that moves.

use crate::four::F4;
use crate::maths::V2;
use crate::solver::{COLOURS, Contact, Held, Quick, Room};

/// Four pairs of numbers across and up.
#[derive(Debug, Clone, Copy, Default)]
struct W4 {
    x: F4,
    y: F4,
}

impl W4 {
    #[inline(always)]
    fn dot(self, o: W4) -> F4 {
        self.x * o.x + self.y * o.y
    }

    #[inline(always)]
    fn cross(self, o: W4) -> F4 {
        self.x * o.y - self.y * o.x
    }

    #[inline(always)]
    fn by(self, by: F4) -> W4 {
        W4 {
            x: self.x * by,
            y: self.y * by,
        }
    }

    #[inline(always)]
    fn minus(self, o: W4) -> W4 {
        W4 {
            x: self.x - o.x,
            y: self.y - o.y,
        }
    }

    #[inline(always)]
    fn plus(self, o: W4) -> W4 {
        W4 {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
}

/// One of the points of four contacts.
#[derive(Debug, Clone, Copy, Default)]
struct Points {
    ra: W4,
    rb: W4,
    core_a: W4,
    core_b: W4,
    gap: F4,
    normal_ease: F4,
    along_ease: F4,
    normal: F4,
    along: F4,
    greatest: F4,
    total: F4,
}

/// Four contacts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Four {
    a: [u32; 4],
    b: [u32; 4],
    /// Which contact each is, past the end for none.
    from: [u32; 4],
    way: W4,
    ease_a: W4,
    ease_b: W4,
    turn_a: F4,
    turn_b: F4,
    mends: F4,
    firm: F4,
    gives: F4,
    grip: F4,
    belt: F4,
    rolls: F4,
    roll_ease: F4,
    roll: F4,
    /// Any of them is hard to roll.
    any_rolls: bool,
    points: [Points; 2],
}

const NONE: u32 = u32::MAX;

/// How four bodies go.
#[derive(Clone, Copy)]
struct Going {
    v: W4,
    w: F4,
}

impl Going {
    #[inline(always)]
    fn of(all: &[Quick], which: [u32; 4]) -> Self {
        let q = which.map(|n| {
            let q = &all[n as usize];
            [q.v.x, q.v.y, q.w]
        });
        let row = |n: usize| F4::new([q[0][n], q[1][n], q[2][n], q[3][n]]);
        Self {
            v: W4 {
                x: row(0),
                y: row(1),
            },
            w: row(2),
        }
    }

    #[inline(always)]
    fn keep(&self, all: &mut [Quick], which: [u32; 4]) {
        let (x, y, w) = (self.v.x.each(), self.v.y.each(), self.w.each());
        for (i, n) in which.into_iter().enumerate() {
            let q = &mut all[n as usize];
            q.v = V2 { x: x[i], y: y[i] };
            q.w = w[i];
        }
    }

    #[inline(always)]
    fn at(&self, r: W4) -> W4 {
        W4 {
            x: self.v.x + -self.w * r.y,
            y: self.v.y + self.w * r.x,
        }
    }

    #[inline(always)]
    fn push(&mut self, p: W4, r: W4, ease: W4, turn: F4) {
        self.v.x += p.x * ease.x;
        self.v.y += p.y * ease.y;
        self.w += turn * r.cross(p);
    }
}

/// How far four bodies have gone and turned.
#[derive(Clone, Copy)]
struct Gone {
    went: W4,
    c: F4,
    s: F4,
}

impl Gone {
    #[inline(always)]
    fn of(all: &[Quick], which: [u32; 4]) -> Self {
        let q = which.map(|n| {
            let q = &all[n as usize];
            [q.went.x, q.went.y, q.turned.c, q.turned.s]
        });
        let row = |n: usize| F4::new([q[0][n], q[1][n], q[2][n], q[3][n]]);
        Self {
            went: W4 {
                x: row(0),
                y: row(1),
            },
            c: row(2),
            s: row(3),
        }
    }

    #[inline(always)]
    fn turn(&self, v: W4) -> W4 {
        W4 {
            x: self.c * v.x - self.s * v.y,
            y: self.s * v.x + self.c * v.y,
        }
    }
}

fn negative(v: W4) -> W4 {
    W4 { x: -v.x, y: -v.y }
}

/// `contacts`, in their colours' order, put in fours: how many of them are
/// of what's being landed on, which go first.
pub(crate) fn gather(
    contacts: &[Contact],
    all: &[Quick],
    room: &Room,
    fours: &mut Vec<Four>,
) -> usize {
    fours.clear();
    let contact = |n: u32| contacts.get(n as usize);
    let body = |c: Option<&Contact>, first: bool| {
        c.and_then(|c| all.get(if first { c.a } else { c.b } as usize))
    };
    let made = |from: [u32; 4]| {
        let c = from.map(contact);
        let (a, b) = (c.map(|c| body(c, true)), c.map(|c| body(c, false)));
        let of = |f: fn(&Contact) -> f32| F4::new(c.map(|c| c.map_or(0.0, f)));
        let ease = |q: [Option<&Quick>; 4]| W4 {
            x: F4::new(q.map(|q| q.map_or(0.0, |q| q.ease.x))),
            y: F4::new(q.map(|q| q.map_or(0.0, |q| q.ease.y))),
        };
        let turn = |q: [Option<&Quick>; 4]| F4::new(q.map(|q| q.map_or(0.0, |q| q.turn_ease)));
        let points = [0, 1].map(|n: usize| {
            let p = c.map(|c| c.filter(|c| c.count as usize > n).map(|c| &c.points[n]));
            let of = |f: fn(&Held) -> f32| F4::new(p.map(|p| p.map_or(0.0, f)));
            let both = |x: fn(&Held) -> f32, y: fn(&Held) -> f32| W4 { x: of(x), y: of(y) };
            Points {
                ra: both(|p| p.ra.x, |p| p.ra.y),
                rb: both(|p| p.rb.x, |p| p.rb.y),
                core_a: both(|p| p.core_a.x, |p| p.core_a.y),
                core_b: both(|p| p.core_b.x, |p| p.core_b.y),
                gap: of(|p| p.gap),
                normal_ease: of(|p| p.normal_ease),
                along_ease: of(|p| p.along_ease),
                normal: of(|p| p.normal),
                along: of(|p| p.along),
                greatest: of(|p| p.greatest),
                total: of(|p| p.total),
            }
        });
        Four {
            a: c.map(|c| c.map_or(0, |c| c.a)),
            b: c.map(|c| c.map_or(0, |c| c.b)),
            from,
            way: W4 {
                x: of(|c| c.way.x),
                y: of(|c| c.way.y),
            },
            ease_a: ease(a),
            ease_b: ease(b),
            turn_a: turn(a),
            turn_b: turn(b),
            mends: of(|c| c.soft.mends),
            firm: of(|c| c.soft.firm),
            gives: of(|c| c.soft.gives),
            grip: of(|c| c.grip),
            belt: of(|c| c.belt),
            rolls: of(|c| c.rolls),
            roll_ease: of(|c| c.roll_ease),
            roll: of(|c| c.roll),
            any_rolls: c.iter().flatten().any(|c| c.roll_ease > 0.0),
            points,
        }
    };
    let mut landing = 0;
    let mut from = 0;
    for (part, starts) in room.starts.iter().enumerate() {
        for colour in 0..=COLOURS {
            let these = from + starts[colour]..from + starts[colour + 1];
            // Those left over may share bodies, so each goes alone.
            let lanes = if colour < COLOURS { 4 } else { 1 };
            let mut n = these.start;
            while n < these.end {
                let last = (n + lanes).min(these.end);
                let which = |lane: usize| {
                    if n + lane < last {
                        (n + lane) as u32
                    } else {
                        NONE
                    }
                };
                fours.push(made([which(0), which(1), which(2), which(3)]));
                n += lanes;
            }
        }
        from += starts[COLOURS + 1];
        if part == 0 {
            landing = fours.len();
        }
    }
    landing
}

/// What the fours gave put back in `contacts`.
pub(crate) fn scatter(fours: &[Four], contacts: &mut [Contact]) {
    for four in fours {
        let roll = four.roll.each();
        let points = four
            .points
            .map(|p| [p.normal, p.along, p.greatest, p.total].map(F4::each));
        for lane in 0..4 {
            let Some(c) = contacts.get_mut(four.from[lane] as usize) else {
                continue;
            };
            c.roll = roll[lane];
            for (p, from) in c.points.iter_mut().zip(&points) {
                (p.normal, p.along) = (from[0][lane], from[1][lane]);
                (p.greatest, p.total) = (from[2][lane], from[3][lane]);
            }
        }
    }
}

/// Last step's pushes given again.
pub(crate) fn warm(all: &mut [Quick], fours: &[Four]) {
    for f in fours {
        let (mut a, mut b) = (Going::of(all, f.a), Going::of(all, f.b));
        let along = W4 {
            x: -f.way.y,
            y: f.way.x,
        };
        for p in &f.points {
            let push = f.way.by(p.normal).plus(along.by(p.along));
            a.push(negative(push), p.ra, f.ease_a, f.turn_a);
            b.push(push, p.rb, f.ease_b, f.turn_b);
        }
        a.w -= f.turn_a * f.roll;
        b.w += f.turn_b * f.roll;
        a.keep(all, f.a);
        b.keep(all, f.b);
    }
}

/// One pass, as [`crate::solver::solve`]; `counted` adds what each point
/// gave to its total.
pub(crate) fn solve(
    all: &mut [Quick],
    fours: &mut [Four],
    per_step: f32,
    apart: bool,
    fastest: f32,
) {
    let (per_step, fastest) = (F4::all(per_step), F4::all(-fastest));
    let one = F4::all(1.0);
    for f in fours {
        let (mut a, mut b) = (Going::of(all, f.a), Going::of(all, f.b));
        let (gone_a, gone_b) = (Gone::of(all, f.a), Gone::of(all, f.b));
        let way = f.way;
        let along = W4 {
            x: -way.y,
            y: way.x,
        };
        if f.any_rolls {
            let pressed = f.points[0].normal + f.points[1].normal;
            let limit = f.rolls * pressed;
            let was = f.roll;
            let next = (-limit).most((was - f.roll_ease * (b.w - a.w)).least(limit));
            f.roll = f.roll_ease.where_over(next, was);
            let by = f.roll - was;
            a.w -= f.turn_a * by;
            b.w += f.turn_b * by;
        }
        for p in &mut f.points {
            let speed = b.at(p.rb).minus(a.at(p.ra));
            let limit = f.grip * p.normal;
            let was = p.along;
            let next = was - p.along_ease * (speed.dot(along) + f.belt);
            p.along = (-limit).most(next.least(limit));
            let push = along.by(p.along - was);
            a.push(negative(push), p.ra, f.ease_a, f.turn_a);
            b.push(push, p.rb, f.ease_b, f.turn_b);
        }
        let moved = gone_b.went.minus(gone_a.went);
        for p in &mut f.points {
            let turned = gone_b
                .turn(p.core_b)
                .minus(p.core_b)
                .minus(gone_a.turn(p.core_a).minus(p.core_a));
            let gap = p.gap + moved.plus(turned).dot(way);
            let (bias, firm, gives) = if apart {
                (
                    gap.where_over(gap * per_step, (f.mends * gap).most(fastest)),
                    gap.where_over(one, f.firm),
                    gap.where_over(F4::all(0.0), f.gives),
                )
            } else {
                (
                    gap.where_over(gap * per_step, F4::all(0.0)),
                    one,
                    F4::all(0.0),
                )
            };
            let speed = b.at(p.rb).minus(a.at(p.ra)).dot(way);
            let was = p.normal;
            let next = was - p.normal_ease * firm * (speed + bias) - gives * was;
            p.normal = next.most(F4::all(0.0));
            let by = p.normal - was;
            p.greatest = p.greatest.most(p.normal);
            let push = way.by(by);
            a.push(negative(push), p.ra, f.ease_a, f.turn_a);
            b.push(push, p.rb, f.ease_b, f.turn_b);
        }
        a.keep(all, f.a);
        b.keep(all, f.b);
    }
}

/// What each point pushes now added to all it's pushed in the tick.
pub(crate) fn count(fours: &mut [Four]) {
    for f in fours {
        for p in &mut f.points {
            p.total += p.normal;
        }
    }
}
