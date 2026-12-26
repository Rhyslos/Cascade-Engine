//! One tick's pushes worked out: many small steps, each moving everything
//! and pushing it apart as gently as it can be without sinking in.

use crate::maths::{Turn, V2, least, most, spun, within};

/// How a push gives: like a spring worked out from where it'll be, so it
/// never blows up however stiff.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Soft {
    /// How much of what's off is put right a second.
    pub(crate) mends: f32,
    /// How much of a stiff push it gives.
    pub(crate) firm: f32,
    /// How much it gives way to the push already there.
    pub(crate) gives: f32,
}

impl Soft {
    pub(crate) const STIFF: Soft = Soft {
        mends: 0.0,
        firm: 1.0,
        gives: 0.0,
    };

    /// As a spring of `hertz` swings a second, `damping` times damped, over
    /// steps of `h` seconds.
    pub(crate) fn new(hertz: f32, damping: f32, h: f32) -> Self {
        if hertz <= 0.0 {
            return Self::STIFF;
        }
        let w = 2.0 * std::f32::consts::PI * hertz;
        let a = 2.0 * damping + h * w;
        let b = h * w * a;
        let c = 1.0 / (1.0 + b);
        Self {
            mends: w / a,
            firm: b * c,
            gives: c,
        }
    }
}

/// What the small steps need of a body: the first of them is everything
/// that stands still.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Quick {
    pub(crate) v: V2,
    pub(crate) w: f32,
    /// How far it's gone and turned since the tick began.
    pub(crate) went: V2,
    pub(crate) turned: Turn,
    pub(crate) spun: f32,
    pub(crate) ease: V2,
    pub(crate) turn_ease: f32,
}

impl Quick {
    /// Given the push `p` at `r` from its middle.
    pub(crate) fn push(&mut self, p: V2, r: V2) {
        self.v.x += p.x * self.ease.x;
        self.v.y += p.y * self.ease.y;
        self.w += self.turn_ease * r.cross(p);
    }

    /// How fast the point `r` from its middle goes.
    pub(crate) fn at(&self, r: V2) -> V2 {
        self.v + spun(self.w, r)
    }

    /// How easily a push along `n` at `r` moves it along `n`.
    pub(crate) fn gives(&self, n: V2, r: V2) -> f32 {
        let turn = r.cross(n);
        n.x * n.x * self.ease.x + n.y * n.y * self.ease.y + turn * turn * self.turn_ease
    }
}

/// Two of `all` to change at once.
pub(crate) fn two(all: &mut [Quick], a: u32, b: u32) -> Option<(&mut Quick, &mut Quick)> {
    let (a, b) = (a as usize, b as usize);
    match a.cmp(&b) {
        std::cmp::Ordering::Less => {
            let (low, high) = all.split_at_mut_checked(b)?;
            Some((low.get_mut(a)?, high.first_mut()?))
        }
        std::cmp::Ordering::Greater => {
            let (low, high) = all.split_at_mut_checked(a)?;
            Some((high.first_mut()?, low.get_mut(b)?))
        }
        std::cmp::Ordering::Equal => None,
    }
}

/// A point two bodies touch at, ready to be pushed on.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Held {
    /// Where the push lands, from each middle.
    pub(crate) ra: V2,
    pub(crate) rb: V2,
    /// Where on each one's corners and sides it is, from its middle, for
    /// how far apart they come as they turn.
    pub(crate) core_a: V2,
    pub(crate) core_b: V2,
    /// How far apart they were.
    pub(crate) gap: f32,
    pub(crate) normal_ease: f32,
    pub(crate) along_ease: f32,
    /// The push apart, and along.
    pub(crate) normal: f32,
    pub(crate) along: f32,
    /// The greatest push apart of the tick, and all of them together.
    pub(crate) greatest: f32,
    pub(crate) total: f32,
    /// How fast they came together before the tick.
    pub(crate) came: f32,
}

/// Two bodies touching, ready to be pushed apart.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Contact {
    pub(crate) a: u32,
    pub(crate) b: u32,
    /// Which touch it's from.
    pub(crate) from: u32,
    pub(crate) count: u32,
    pub(crate) way: V2,
    pub(crate) soft: Soft,
    pub(crate) grip: f32,
    pub(crate) bounce: f32,
    /// How fast one surface slides past the other by itself.
    pub(crate) belt: f32,
    /// How far out it's hard to roll.
    pub(crate) rolls: f32,
    pub(crate) roll_ease: f32,
    pub(crate) roll: f32,
    pub(crate) points: [Held; 2],
    /// It's only now being landed on, with nothing from the last tick to go
    /// by: it's gone over more than once.
    pub(crate) lands: bool,
}

/// How many more times what's being landed on is gone over each step.
pub(crate) const MORE: usize = 3;

/// Last step's pushes given again, which is most of what this one needs.
pub(crate) fn warm(all: &mut [Quick], contacts: &[Contact]) {
    for c in contacts {
        let Some((a, b)) = two(all, c.a, c.b) else {
            continue;
        };
        let along = c.way.left();
        for p in &c.points[..c.count as usize] {
            let push = c.way * p.normal + along * p.along;
            a.push(-push, p.ra);
            b.push(push, p.rb);
        }
        a.w -= a.turn_ease * c.roll;
        b.w += b.turn_ease * c.roll;
    }
}

/// One pass over the contacts: `apart` for the pass that pushes out what
/// overlaps too, at most as fast as `fastest`.
pub(crate) fn solve(
    all: &mut [Quick],
    contacts: &mut [Contact],
    per_step: f32,
    apart: bool,
    fastest: f32,
) {
    for c in contacts {
        let Some((a, b)) = two(all, c.a, c.b) else {
            continue;
        };
        let (way, along) = (c.way, c.way.left());
        let count = c.count as usize;
        if c.roll_ease > 0.0 {
            let pressed: f32 = c.points[..count].iter().map(|p| p.normal).sum();
            let limit = c.rolls * pressed;
            let was = c.roll;
            c.roll = within(was - c.roll_ease * (b.w - a.w), -limit, limit);
            let by = c.roll - was;
            a.w -= a.turn_ease * by;
            b.w += b.turn_ease * by;
        }
        for p in &mut c.points[..count] {
            let speed = b.at(p.rb) - a.at(p.ra);
            let limit = c.grip * p.normal;
            let was = p.along;
            p.along = within(
                was - p.along_ease * (speed.dot(along) + c.belt),
                -limit,
                limit,
            );
            let push = along * (p.along - was);
            a.push(-push, p.ra);
            b.push(push, p.rb);
        }
        let moved = b.went - a.went;
        for p in &mut c.points[..count] {
            let turned =
                (b.turned.turn(p.core_b) - p.core_b) - (a.turned.turn(p.core_a) - p.core_a);
            let gap = p.gap + (moved + turned).dot(way);
            let (bias, firm, gives) = if gap > 0.0 {
                (gap * per_step, 1.0, 0.0)
            } else if apart {
                (
                    most(c.soft.mends * gap, -fastest),
                    c.soft.firm,
                    c.soft.gives,
                )
            } else {
                (0.0, 1.0, 0.0)
            };
            let speed = (b.at(p.rb) - a.at(p.ra)).dot(way);
            let was = p.normal;
            p.normal = most(
                was - p.normal_ease * firm * (speed + bias) - gives * was,
                0.0,
            );
            let by = p.normal - was;
            p.greatest = most(p.greatest, p.normal);
            let push = way * by;
            a.push(-push, p.ra);
            b.push(push, p.rb);
        }
    }
}

/// What each point pushes now added to all it's pushed in the tick.
pub(crate) fn count(contacts: &mut [Contact]) {
    for contact in contacts {
        for p in &mut contact.points[..contact.count as usize] {
            p.total += p.normal;
        }
    }
}

/// How many times a knock is passed on to what's touched.
const PASSES: usize = 10;

/// What has come to something bouncy faster than `least_speed` sent back,
/// and the knock passed on to whatever that touches.
pub(crate) fn knock(all: &mut [Quick], contacts: &mut [Contact], least_speed: f32) {
    if contacts.iter().all(|c| c.bounce <= 0.0) {
        return;
    }
    for _ in 0..PASSES {
        let mut any = false;
        for c in contacts.iter_mut().filter(|c| c.bounce > 0.0) {
            let Some((a, b)) = two(all, c.a, c.b) else {
                continue;
            };
            any |= knock_one(a, b, c, least_speed);
        }
        if !any {
            return;
        }
    }
}

/// One contact's knock: whether there was any.
fn knock_one(a: &mut Quick, b: &mut Quick, c: &mut Contact, least_speed: f32) -> bool {
    let way = c.way;
    let speed = |a: &Quick, b: &Quick, p: &Held| (b.at(p.rb) - a.at(p.ra)).dot(way);
    let ps = c.points;
    let (first, second) = (speed(a, b, &ps[0]), speed(a, b, &ps[1]));
    let two_points = c.count > 1;
    let comes = |v: f32| v < -least_speed;
    if !comes(first) && !(two_points && comes(second)) {
        return false;
    }
    let aim = |v: f32| if v < 0.0 { -v * (1.0 + c.bounce) } else { 0.0 };
    let mut pushes = [0.0; 2];
    let mut done = false;
    if two_points {
        // Both at once, so a box landing flat doesn't start to turn.
        let ease = |p: &Held, q: &Held| {
            let turn = |r: V2, s: V2| r.cross(way) * s.cross(way);
            way.x * way.x * (a.ease.x + b.ease.x)
                + way.y * way.y * (a.ease.y + b.ease.y)
                + turn(p.ra, q.ra) * a.turn_ease
                + turn(p.rb, q.rb) * b.turn_ease
        };
        let (k11, k22) = (ease(&ps[0], &ps[0]), ease(&ps[1], &ps[1]));
        let k12 = ease(&ps[0], &ps[1]);
        let whole = k11 * k22 - k12 * k12;
        if whole > 1.0e-3 * k11 * k22 {
            let (x, y) = (aim(first), aim(second));
            let push = [(k22 * x - k12 * y) / whole, (k11 * y - k12 * x) / whole];
            if push[0] >= 0.0 && push[1] >= 0.0 {
                pushes = push;
                done = true;
            }
        }
    }
    if !done {
        let worst = usize::from(two_points && second < first);
        pushes[worst] =
            aim(least(first, if two_points { second } else { first })) * ps[worst].normal_ease;
    }
    for (p, push) in c.points.iter_mut().zip(pushes) {
        if push > 0.0 {
            p.total += push;
            p.greatest = most(p.greatest, push);
            a.push(-(way * push), p.ra);
            b.push(way * push, p.rb);
        }
    }
    true
}

/// Everything moved as fast as it goes for `h` seconds, no faster than
/// `fastest` nor turning more than an eighth of a turn.
pub(crate) fn go(all: &mut [Quick], h: f32, fastest: f32) {
    let most_spin = std::f32::consts::FRAC_PI_4 / h;
    for q in all.iter_mut().skip(1) {
        let speed = q.v.length_squared();
        if speed > fastest * fastest {
            q.v = q.v * (fastest / speed.sqrt());
        }
        q.w = within(q.w, -most_spin, most_spin);
        q.went += q.v * h;
        if q.w != 0.0 {
            let by = q.w * h;
            q.turned = q.turned.turned(by);
            q.spun += by;
        }
    }
}

/// The contacts put in an order where neighbours share no body, so each
/// is worked out from what the last ones left without waiting: `room` is
/// kept from tick to tick. What's being landed on goes first, and how many
/// that is is given back.
pub(crate) fn coloured(contacts: &mut Vec<Contact>, bodies: &[Quick], room: &mut Room) -> usize {
    room.sorted.clear();
    room.sorted
        .extend(contacts.iter().filter(|c| c.lands).copied());
    let landing = room.sorted.len();
    room.sorted
        .extend(contacts.iter().filter(|c| !c.lands).copied());
    std::mem::swap(contacts, &mut room.sorted);
    let mut from = 0;
    for (n, to) in [landing, contacts.len()].into_iter().enumerate() {
        if let Some(these) = contacts.get_mut(from..to) {
            room.starts[n] = in_colours(these, bodies, room);
        }
        from = to;
    }
    landing
}

/// `contacts` sorted by colour, and where each colour starts.
fn in_colours(contacts: &mut [Contact], bodies: &[Quick], room: &mut Room) -> Starts {
    room.used.clear();
    room.used.resize(bodies.len(), 0);
    room.colours.clear();
    let mut starts = [0; COLOURS + 2];
    for c in contacts.iter() {
        // What nothing moves can be shared.
        let is_stiff = |n: u32| {
            let q = &bodies[n as usize];
            q.ease == V2::ZERO && q.turn_ease == 0.0
        };
        let taken = |n: u32| {
            if is_stiff(n) {
                0
            } else {
                room.used[n as usize]
            }
        };
        let free = !(taken(c.a) | taken(c.b));
        let colour = (free.trailing_zeros() as usize).min(COLOURS);
        if colour < COLOURS {
            for n in [c.a, c.b] {
                room.used[n as usize] |= 1 << colour;
            }
        }
        room.colours.push(colour as u8);
        starts[colour + 1] += 1;
    }
    for n in 0..=COLOURS {
        starts[n + 1] += starts[n];
    }
    let mut next = starts;
    room.sorted.clear();
    room.sorted.resize(contacts.len(), Contact::default());
    for (c, colour) in contacts.iter().zip(&room.colours) {
        let at = &mut next[usize::from(*colour)];
        room.sorted[*at] = *c;
        *at += 1;
    }
    contacts.copy_from_slice(&room.sorted);
    starts
}

/// Where each colour's contacts start, the last being those left over.
pub(crate) type Starts = [usize; COLOURS + 2];

/// How many colours there are before the rest go one after another.
pub(crate) const COLOURS: usize = 24;

/// Lists kept from tick to tick, so a settled scene makes no new ones.
#[derive(Debug, Clone, Default)]
pub(crate) struct Room {
    used: Vec<u32>,
    colours: Vec<u8>,
    sorted: Vec<Contact>,
    /// Where the colours start, of what's being landed on and of the rest.
    pub(crate) starts: [Starts; 2],
}

/// The push that puts `speed` right for a point held both ways, the two
/// bodies easy to move as `a` and `b` are at `ra` and `rb`.
pub(crate) fn both_ways(a: &Quick, b: &Quick, ra: V2, rb: V2, speed: V2) -> V2 {
    let (ia, ib) = (a.turn_ease, b.turn_ease);
    let xx = a.ease.x + b.ease.x + ra.y * ra.y * ia + rb.y * rb.y * ib;
    let yy = a.ease.y + b.ease.y + ra.x * ra.x * ia + rb.x * rb.x * ib;
    let xy = -ra.x * ra.y * ia - rb.x * rb.y * ib;
    let whole = xx * yy - xy * xy;
    if whole > 1.0e-7 * xx * yy {
        let by = 1.0 / whole;
        return V2 {
            x: by * (yy * speed.x - xy * speed.y),
            y: by * (xx * speed.y - xy * speed.x),
        };
    }
    // Locked one way: only the other can be put right.
    V2 {
        x: if xx > 0.0 { speed.x / xx } else { 0.0 },
        y: if yy > 0.0 { speed.y / yy } else { 0.0 },
    }
}
