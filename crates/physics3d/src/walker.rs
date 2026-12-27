//! Someone on their feet: how a hero, a villager or anything that walks is
//! moved by rules, asking only the space ([`Space::sweep`], [`Space::beside`]).
//!
//! A pill is what moves, so nothing catches, and a flat round sole under it is
//! what stands, so it stands as well on an edge as on a floor. One move goes in
//! this order: out of what it's into, up if it rises, across, then down.

use crate::asking::{Among, Beside, Met};
use crate::body::{Body, Key, Kind, Part, Surface};
use crate::maths::{HALF_TURN, M3, Place, Turn, V3, least, most, v3};
use crate::shapes::{Shape, Unfit};
use crate::solids::Barrel;
use crate::space::Space;
use std::sync::Arc;

/// How far it keeps from what it moves along, in units.
const SKIN: f32 = 0.01;
/// How wide the sole is, of the pill.
const SOLE: f32 = 0.95;
/// How many times one move may turn along what it meets.
const TURNS: usize = 6;
/// The farthest it's put out of what it's into in one move, in units.
const FARTHEST_OUT: f32 = 0.3;
/// How deep it's still in something, once it's been put out of everything it
/// can be, when it's squeezed.
const SQUEEZED: f32 = 0.025;

/// How something that walks is made.
#[derive(Debug, Clone)]
pub struct Walker {
    round: f32,
    high: f32,
    /// How far up the steepest slope it stands on faces: 1 is level.
    steepest: f32,
    step: f32,
    pill: Shape,
    /// How it stands: up is y at first.
    turn: Turn,
    /// The sole, and a narrower one for where it only grazes an edge.
    soles: [Shape; 2],
}

/// What it stands on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct On {
    /// Whose it is: none for something wedged between steep things.
    pub key: Option<Key>,
    /// The way out of it.
    pub out: V3,
    /// Where.
    pub at: Place,
    /// What it's like to touch.
    pub surface: Surface,
}

/// What one move is to do.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Goes {
    /// Across, by itself: how far, and which way. What goes up in it counts for
    /// nothing.
    pub by: V3,
    /// How far up it goes, or down under 0.
    pub rises: f32,
    /// What it stood on.
    pub on: Option<On>,
    /// How far what it stood on carries it meanwhile.
    pub carried: V3,
}

/// What a move came to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Walked {
    /// Where its feet are now.
    pub feet: Place,
    /// What it stands on, if it does.
    pub on: Option<On>,
    /// What it walked into, each with the way out of it.
    pub met: Vec<(Key, V3)>,
    /// Its head met something as it rose.
    pub head: bool,
    /// How far up it was put, or down, to follow stairs and slopes.
    pub stepped: f32,
    /// It's into something there's no way out of.
    pub squeezed: bool,
}

/// A floor under it.
#[derive(Debug, Clone, Copy)]
struct Floor {
    /// Where its feet are on it.
    high: f64,
    on: On,
    /// It's no steeper than it can stand on.
    is_level: bool,
}

impl Walker {
    /// One `high` from its feet to its head and `wide` across, that stands on
    /// slopes up to `steepest` degrees and walks up steps up to `step` high.
    pub fn new(high: f32, wide: f32, steepest: f32, step: f32) -> Result<Self, Unfit> {
        let round = 0.5 * wide;
        if !(round >= 0.02 && high >= wide && high.is_finite()) {
            return Err(Unfit::new(
                "Something that walks is 4 cm wide or more, and at least as high as it's wide.",
            ));
        }
        if !(0.0..89.0).contains(&steepest) || !(0.0..=high).contains(&step) {
            return Err(Unfit::new(
                "It stands on slopes under 89 degrees, and steps are no higher than itself.",
            ));
        }
        let half = 0.5 * high - round;
        let pill = Shape::Pill { half, round };
        let sole = |wide: f32| Barrel::new(0.01, round * wide).map(|s| Shape::Other(Arc::new(s)));
        let (_, steep) = physics::maths::sine_and_cosine(f64::from(steepest) * HALF_TURN / 180.0);
        Ok(Self {
            round,
            high,
            // A hair more, so the very slope it's told of counts.
            steepest: steep as f32 - 1.0e-3,
            step,
            pill,
            turn: Turn::NONE,
            soles: [sole(SOLE)?, sole(SOLE - 0.1)?],
        })
    }

    /// Its shape, whose middle is half its height over its feet.
    pub fn shape(&self) -> &Shape {
        &self.pill
    }

    /// Has it stand with its head the way `up` is from now on.
    pub fn stands(&mut self, up: V3) {
        self.turn = upright(V3::UP, up);
    }

    /// The way its head is.
    pub fn up(&self) -> V3 {
        self.turn.turn(V3::UP)
    }

    /// Where its middle is, its feet at `feet`.
    pub fn middle(&self, feet: Place) -> Place {
        feet.moved(self.up() * (0.5 * self.high))
    }

    /// The space as it sees it, its feet at `feet`.
    fn seen<'a>(&self, space: &'a Space, feet: Place) -> Seen<'a> {
        let turned = (self.turn != Turn::NONE).then(|| (feet, self.turn.table()));
        Seen { space, turned }
    }

    /// Where its middle is as it sees the space.
    fn mid(&self, feet: Place) -> Place {
        feet.moved(V3::UP * (0.5 * self.high))
    }

    fn sweep(&self, seen: &Seen<'_>, feet: Place, by: V3, among: &Among<'_>) -> Option<Met> {
        seen.sweep(&self.pill, self.mid(feet), by, among)
    }

    fn is_level(&self, out: V3) -> bool {
        out.y >= self.steepest
    }

    /// Out of whatever it's into at `feet`, and whether something still holds it.
    fn out(&self, seen: &Seen<'_>, mut feet: Place, among: &Among<'_>) -> (Place, bool) {
        let mut left = FARTHEST_OUT;
        for n in 0..5 {
            let mut worst: Option<(f32, V3)> = None;
            let mut hear = |beside: &Beside| {
                let deep = -beside.nearest();
                if deep > 0.5 * SKIN && worst.is_none_or(|(d, _)| deep > d) {
                    worst = Some((deep, beside.out));
                }
            };
            seen.beside(&self.pill, self.mid(feet), among, &mut hear);
            let Some((deep, out)) = worst else {
                return (feet, false);
            };
            if n == 4 {
                return (feet, deep > SQUEEZED);
            }
            let by = least(deep, left);
            left -= by;
            feet = feet.moved(out * by);
        }
        (feet, false)
    }

    /// What's under it from where it is to `down` under that.
    fn floor(&self, seen: &Seen<'_>, feet: Place, down: f32, among: &Among<'_>) -> Option<Floor> {
        let by = |far: f32| V3::UP * -far;
        let rests = |met: &Met, far: f32| feet.y - f64::from(far * met.share);
        // The sole starts where the pill's as wide as it is: nothing's there.
        let up = self.round;
        let from = feet.moved(V3::UP * (up + 0.01));
        let find = |sole: &Shape| seen.sweep(sole, from, by(up + down), among);
        let [wide, narrow] = &self.soles;
        let sole = find(wide).and_then(|m| match self.is_level(m.out) {
            true => Some(m),
            false => find(narrow),
        });
        let pill = self.sweep(seen, feet.moved(V3::UP * SKIN), by(down + SKIN), among);
        let pill = pill.map(|m| (rests(&m, down + SKIN) + f64::from(SKIN), m));
        // Where what the sole's on would be under its middle.
        let sole = sole.map(|m| {
            let off = feet.seen_from(m.at);
            let slants = (m.out.x * off.x + m.out.z * off.z) / most(m.out.y, 0.05);
            let is_level = self.is_level(m.out);
            let high = if is_level {
                m.at.y - f64::from(slants)
            } else {
                m.at.y
            };
            (high, m)
        });
        let told = |m: &Met| On {
            key: Some(m.key),
            out: m.out,
            at: m.at,
            surface: m.surface,
        };
        match (pill, sole) {
            (Some((high, m)), None) => Some(Floor {
                high,
                on: told(&m),
                is_level: self.is_level(m.out),
            }),
            (None, Some((high, m))) => (high >= feet.y - f64::from(down)).then(|| Floor {
                high,
                on: told(&m),
                is_level: self.is_level(m.out),
            }),
            (Some((rests, p)), Some((stands, s))) => {
                let (p_level, s_level) = (self.is_level(p.out), self.is_level(s.out));
                // On an edge the sole holds it where the pill would slip down.
                if s_level && stands >= rests {
                    return Some(Floor {
                        high: stands,
                        on: told(&s),
                        is_level: true,
                    });
                }
                // Beside something steep the pill's held up a little over what
                // the sole stands on.
                let near = (rests - stands) as f32 <= 0.75 * self.round;
                let on = if s_level && near { &s } else { &p };
                Some(Floor {
                    high: rests,
                    on: told(on),
                    is_level: p_level || s_level && near,
                })
            }
            (None, None) => None,
        }
    }

    /// Up onto a step that's in the way of `by`: where that puts its feet, and
    /// how much of `by` it went.
    fn onto(
        &self,
        seen: &Seen<'_>,
        feet: Place,
        by: V3,
        step: f32,
        among: &Among<'_>,
    ) -> Option<(Place, f32, On)> {
        let long = by.length();
        let way = by * (1.0 / most(long, 1.0e-9));
        // Far enough that its sole is on it.
        let least_far = (1.0 - SOLE) * self.round + 1.5 * SKIN;
        let far = most(long, least_far);
        let room = |by: V3, from: Place| match self.sweep(seen, from, by, among) {
            Some(met) => most(met.share - SKIN / by.length(), 0.0),
            None => 1.0,
        };
        let up = V3::UP * (step + 2.0 * SKIN);
        let raised = feet.moved(up * room(up, feet));
        let there = raised.moved(way * (far * room(way * far, raised)));
        let went = there.seen_from(raised).length();
        if went < least(least_far, far) * 0.99 {
            return None;
        }
        let down = (raised.y - feet.y) as f32;
        let floor = self.floor(seen, there, down, among)?;
        let rises = (floor.high - feet.y) as f32;
        let fits = floor.is_level && rises > 0.0 && rises <= step + SKIN;
        let to = Place {
            y: floor.high,
            ..there
        };
        fits.then_some((to, least(went / most(long, 1.0e-9), 1.0), floor.on))
    }

    /// Goes across by `by` from `feet`, along what it meets: up walkable slopes,
    /// onto steps while it's `on` its feet, and along walls.
    fn across(
        &self,
        seen: &Seen<'_>,
        mut feet: Place,
        by: V3,
        on: Option<V3>,
        among: &Among<'_>,
        met: &mut Vec<(Key, V3)>,
    ) -> Place {
        let step = if on.is_some() { self.step } else { 0.0 };
        let mut left = v3(by.x, 0.0, by.z);
        let mut ground = on;
        let mut walls: Vec<V3> = Vec::new();
        for _ in 0..TURNS {
            let long = left.length();
            if long < 1.0e-5 {
                break;
            }
            // Along the ground, as far across as asked whatever its slope.
            let rises = ground.map_or(0.0, |out| {
                -(left.x * out.x + left.z * out.z) / most(out.y, 0.1)
            });
            let go = v3(left.x, rises, left.z);
            // A little over the ground, so it's never what's in the way.
            let from = feet.moved(V3::UP * SKIN);
            let Some(hit) = self.sweep(seen, from, go, among) else {
                feet = feet.moved(go);
                break;
            };
            let far = go.length();
            let share = most(hit.share - SKIN / most(far, SKIN), 0.0);
            feet = feet.moved(go * share);
            left = left * (1.0 - share);
            if self.is_level(hit.out) && ground.is_none_or(|g| g.dot(hit.out) < 0.999_9) {
                // Up it, or down.
                ground = Some(hit.out);
                continue;
            }
            if step > 0.0
                && let Some((to, went, on)) = self.onto(seen, feet, left, step, among)
            {
                (feet, ground) = (to, Some(on.out));
                left = left * (1.0 - went);
                walls.clear();
                continue;
            }
            // Along the wall, however it leans.
            let out = v3(hit.out.x, 0.0, hit.out.z);
            let (out, flat) = out.direction();
            if flat < 1.0e-3 {
                // Straight over or under it: only the slope was in the way.
                ground = None;
                if hit.out.y < 0.0 {
                    break;
                }
                continue;
            }
            met.push((hit.key, hit.out));
            left -= out * least(left.dot(out), 0.0);
            // Back into another it's just met: into the corner it goes.
            if walls.iter().any(|wall| left.dot(*wall) < -1.0e-4 * long) {
                break;
            }
            walls.push(out);
        }
        feet
    }

    /// Falls by `down` from `feet`, along whatever is too steep to stand on.
    fn down(&self, seen: &Seen<'_>, mut feet: Place, down: f32, among: &Among<'_>) -> Place {
        let mut left = V3::UP * -down;
        let mut steep: Vec<V3> = Vec::new();
        for _ in 0..TURNS {
            let long = left.length();
            if long < 1.0e-5 {
                break;
            }
            let Some(hit) = self.sweep(seen, feet, left, among) else {
                return feet.moved(left);
            };
            let share = most(hit.share - 0.5 * SKIN / most(long, SKIN), 0.0);
            feet = feet.moved(left * share);
            left = left * (1.0 - share);
            left -= hit.out * left.dot(hit.out);
            if let Some(other) = steep.iter().find(|o| left.dot(**o) < 0.0) {
                // Down where the two meet.
                let (along, _) = other.cross(hit.out).direction();
                left = along * left.dot(along);
            }
            if left.y > -1.0e-3 * down || steep.iter().any(|o| left.dot(*o) < -1.0e-3 * long) {
                break;
            }
            steep.push(hit.out);
        }
        feet
    }

    /// What it's into at `feet`, deeper than `deep`: each and how deep.
    pub fn into(
        &self,
        space: &Space,
        feet: Place,
        deep: f32,
        among: &Among<'_>,
    ) -> Vec<(Key, f32)> {
        let mut all: Vec<(Key, f32)> = Vec::new();
        let mut hear = |beside: &Beside| {
            let is = -beside.nearest();
            match all.iter_mut().find(|(key, _)| *key == beside.key) {
                Some((_, most)) if is > *most => *most = is,
                None if is > deep => all.push((beside.key, is)),
                _ => {}
            }
        };
        let table = self.turn.table();
        space.beside(&self.pill, &table, self.middle(feet), among, &mut hear);
        all
    }

    /// Whether there's room for it at `feet`.
    pub fn fits(&self, space: &Space, feet: Place, among: &Among<'_>) -> bool {
        self.into(space, feet, 2.0 * SKIN, among).is_empty()
    }

    /// Moves it from `feet` as `goes` says. It keeps to the ground under it
    /// while it's on it and doesn't rise.
    pub fn go(&self, space: &Space, feet: Place, goes: &Goes, among: &Among<'_>) -> Walked {
        let Goes {
            by,
            rises,
            on,
            carried,
        } = *goes;
        let seen = &self.seen(space, feet);
        let on = on.map(|on| seen.back(on.out));
        let (by, carried) = (seen.back(by), seen.back(carried));
        let mut done = Walked::default();
        let (start, squeezed) = self.out(seen, seen.place(feet), among);
        done.squeezed = squeezed;
        let mut now = start;
        if rises > 0.0 {
            let up = V3::UP * rises;
            match self.sweep(seen, now, up, among) {
                Some(met) => {
                    done.head = true;
                    now = now.moved(up * most(met.share - SKIN / rises, 0.0));
                }
                None => now = now.moved(up),
            }
        }
        let stays = on.filter(|_| rises <= 0.0);
        let along = v3(carried.x, 0.0, carried.z);
        if along != V3::ZERO {
            now = self.across(seen, now, along, stays, among, &mut Vec::new());
        }
        now = self.across(seen, now, by, stays, among, &mut done.met);
        if rises <= 0.0 {
            let far = v3(by.x, 0.0, by.z).length();
            // As far down as a step, and as the steepest slope goes in this move.
            let falls = -rises;
            let reach = if stays.is_some() {
                most(falls, self.step + far)
            } else {
                falls
            };
            let floor = self.floor(seen, now, reach + SKIN, among);
            match floor.filter(|f| f.is_level) {
                Some(floor) => {
                    now.y = floor.high;
                    done.on = Some(floor.on);
                }
                None => {
                    let fell = self.down(seen, now, falls, among);
                    // Held where it can't get down any farther: wedged, it
                    // stands.
                    if falls > 1.0e-4
                        && (now.y - fell.y) < 0.02 * f64::from(falls)
                        && let Some(floor) = floor
                    {
                        done.on = Some(On {
                            key: None,
                            out: V3::UP,
                            ..floor.on
                        });
                    }
                    now = fell;
                }
            }
        }
        done.stepped = (now.y - start.y) as f32;
        if done.on.is_some() && carried.y != 0.0 {
            // Up with a lift as far as there's room.
            let up = V3::UP * carried.y;
            let mut among = *among;
            let under: Vec<Key> = done.on.iter().filter_map(|on| on.key).collect();
            let all: Vec<Key> = among.but.iter().copied().chain(under).collect();
            among.but = &all;
            match self.sweep(seen, now, up, &among) {
                Some(met) if carried.y > 0.0 => {
                    done.head = true;
                    now = now.moved(up * met.share);
                }
                _ => now = now.moved(up),
            }
        }
        done.feet = now;
        seen.told(done)
    }

    /// Whether there's something to stand on in its way `by` from `feet`, up to
    /// `reach` over them, that it could climb onto.
    pub fn bank(&self, space: &Space, feet: Place, by: V3, reach: f32, among: &Among<'_>) -> bool {
        let seen = &self.seen(space, feet);
        let by = seen.back(by);
        self.onto(seen, seen.place(feet), v3(by.x, 0.0, by.z), reach, among)
            .is_some()
    }

    /// Moves it from `feet` by `by` through water or air, any way, along what
    /// it meets; out of the water onto a step where there's one in its way.
    pub fn float(&self, space: &Space, feet: Place, by: V3, among: &Among<'_>) -> Walked {
        let mut done = Walked::default();
        let seen = &self.seen(space, feet);
        let start = seen.place(feet);
        let (mut now, squeezed) = self.out(seen, start, among);
        done.squeezed = squeezed;
        let mut left = seen.back(by);
        let mut sides: Vec<V3> = Vec::new();
        for _ in 0..TURNS {
            let long = left.length();
            if long < 1.0e-5 {
                break;
            }
            let Some(hit) = self.sweep(seen, now, left, among) else {
                now = now.moved(left);
                break;
            };
            let share = most(hit.share - SKIN / most(long, SKIN), 0.0);
            now = now.moved(left * share);
            left = left * (1.0 - share);
            let ahead = v3(left.x, 0.0, left.z);
            if !self.is_level(hit.out)
                && hit.out.y > -0.1
                && let Some((to, _, on)) = self.onto(seen, now, ahead, self.step, among)
            {
                done.on = Some(on);
                now = to;
                break;
            }
            if self.is_level(hit.out) {
                done.on = Some(On {
                    key: Some(hit.key),
                    out: hit.out,
                    at: hit.at,
                    surface: hit.surface,
                });
            }
            done.met.push((hit.key, hit.out));
            left -= hit.out * left.dot(hit.out);
            if let Some(other) = sides.iter().find(|o| left.dot(**o) < 0.0) {
                let (along, _) = other.cross(hit.out).direction();
                left = along * left.dot(along);
            }
            if sides.iter().any(|o| left.dot(*o) < -1.0e-3 * long) {
                break;
            }
            sides.push(hit.out);
        }
        done.stepped = (now.y - start.y) as f32;
        done.feet = now;
        seen.told(done)
    }
}

/// The space as one that walks sees it: up is y to it, whichever way it stands.
#[derive(Debug)]
struct Seen<'a> {
    space: &'a Space,
    /// Where it's seen from and how that's turned: none for as it is.
    turned: Option<(Place, M3)>,
}

impl Seen<'_> {
    /// The world's way `v` as it's seen.
    fn back(&self, v: V3) -> V3 {
        self.turned.as_ref().map_or(v, |(_, table)| table.back(v))
    }

    /// The world's place `at` as it's seen.
    fn place(&self, at: Place) -> Place {
        let turned = self.turned.as_ref();
        turned.map_or(at, |(from, table)| {
            Place::at(table.back(at.seen_from(*from)))
        })
    }

    fn sweep(&self, shape: &Shape, from: Place, by: V3, among: &Among<'_>) -> Option<Met> {
        let Some((base, table)) = &self.turned else {
            return self.space.sweep(shape, &M3::NONE, from, by, among);
        };
        let at = base.moved(table.turn(from.near()));
        let mut met = self.space.sweep(shape, table, at, table.turn(by), among)?;
        (met.at, met.out) = (self.place(met.at), table.back(met.out));
        Some(met)
    }

    fn beside(&self, shape: &Shape, at: Place, among: &Among<'_>, hear: &mut dyn FnMut(&Beside)) {
        let Some((base, table)) = &self.turned else {
            return self.space.beside(shape, &M3::NONE, at, among, hear);
        };
        let at = base.moved(table.turn(at.near()));
        // Only which way out and how deep is asked of it.
        self.space.beside(shape, table, at, among, &mut |beside| {
            let mut beside = *beside;
            beside.out = table.back(beside.out);
            hear(&beside);
        });
    }

    /// What a move came to, told as the world has it.
    fn told(&self, mut done: Walked) -> Walked {
        let Some((base, table)) = &self.turned else {
            return done;
        };
        done.feet = base.moved(table.turn(done.feet.near()));
        if let Some(on) = &mut done.on {
            (on.at, on.out) = (base.moved(table.turn(on.at.near())), table.turn(on.out));
        }
        for (_, out) in &mut done.met {
            *out = table.turn(*out);
        }
        done
    }
}

/// The shortest turn that takes the way `from` to the way `to`.
pub fn upright(from: V3, to: V3) -> Turn {
    let across = from.cross(to);
    let (axis, long) = across.direction();
    let along = from.dot(to);
    if long < 1.0e-6 {
        return if along > 0.0 {
            Turn::NONE
        } else {
            Turn::about(from.beside(), HALF_TURN as f32)
        };
    }
    Turn::about(axis, physics::maths::angle_of(long, along) as f32)
}

/// How fast it may seem to go before it's been put somewhere else instead, in
/// units a second.
const JUMPS: f32 = 100.0;
/// How much shorter than itself it stands among bodies, at its head and at its
/// feet, so it never rests on what it only stands on.
const SHORTER: f32 = 0.005;
/// The least pull its pushes are counted in.
const LEAST_PULL: f32 = 10.0;
/// The grip its pushes are counted in, that of most things.
const GRIP: f32 = 0.6;

/// How something that walks is among bodies this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stands<'a> {
    /// Where its feet were.
    pub was: Place,
    /// What its move came to.
    pub walked: &'a Walked,
    /// How fast it wanted to go across.
    pub wants: V3,
    /// The heaviest thing it can push along level ground.
    pub pushes: f32,
    /// How hard gravity pulls.
    pub pull: f32,
    /// Nothing loose moves it while it stands.
    pub firm: bool,
}

/// Among bodies: what's loose meets something of its shape and weight, that
/// can't be turned, lifted or pressed down.
impl Walker {
    /// The body that stands in for it, of `weight`, its feet at `feet`.
    pub fn body(&self, feet: Place, weight: f32) -> (Body, Vec<Part>) {
        let body = Body {
            place: self.middle(feet),
            turn: self.turn,
            weight: Some(weight),
            gravity: 0.0,
            // Any other way than y can't be locked: it's put back each tick.
            locks: [false, self.turn == Turn::NONE, false],
            turn_locks: [true; 3],
            ..Body::default()
        };
        let half = most(0.5 * self.high - self.round - SHORTER, 0.0);
        let mut part = Part::new(Shape::Pill {
            half,
            round: self.round,
        });
        // It slides along what it pushes, or its sides would lift it.
        (part.surface.grip, part.surface.wins) = (0.0, true);
        (body, vec![part])
    }

    /// Has `key`, its stand-in, be where it went, pushing on what's ahead of it
    /// and weighing on what it's on through the next step, `seconds` long.
    pub fn stand(&self, space: &mut Space, key: Key, stands: &Stands<'_>, seconds: f32) {
        let Stands {
            was,
            walked,
            wants,
            pushes,
            pull,
            firm,
        } = *stands;
        let Some(weight) = space.state(key).map(|s| s.weight) else {
            return;
        };
        let went = walked.feet.seen_from(was) * (1.0 / seconds);
        let up = self.up();
        let went = if went.length() > JUMPS {
            V3::ZERO
        } else {
            went - up * went.dot(up)
        };
        let holds = firm && wants == V3::ZERO;
        if space.made(key).is_some_and(|b| b.held != holds) {
            space.hold(key, holds);
        }
        // Where it stands still it may sleep, and what it leans on.
        let middle = self.middle(walked.feet);
        let stood = space.state(key).map(|s| s.place.seen_from(middle).length());
        if went != V3::ZERO || wants != V3::ZERO || stood.is_none_or(|by| by > 0.5 * SKIN) {
            space.place(key, middle, self.turn);
            space.set_moving(key, went, V3::ZERO);
        }
        let is_loose = |key: Key| space.made(key).is_some_and(|b| b.kind == Kind::Falls);
        let on = walked.on.and_then(|on| Some((on.key?, on.at)));
        let on = on.filter(|(key, _)| is_loose(*key));
        let ahead = walked.met.iter().map(|(key, _)| *key);
        let ahead = ahead.filter(|key| is_loose(*key) && on.is_none_or(|(on, _)| on != *key));
        let ahead: f32 = ahead.filter_map(|key| Some(space.state(key)?.weight)).sum();
        let strength = pushes * most(pull, LEAST_PULL) * GRIP;
        let mut back = V3::ZERO;
        if ahead > 0.0 {
            // Weaker the nearer that goes to its own speed, and no harder than
            // speeds the two of them up at once.
            let gain = strength / most(wants.length(), 1.0);
            let gain = least(gain, 0.5 * (weight + ahead) / seconds);
            let (way, hard) = ((wants - went) * gain).direction();
            back = way * least(hard, strength);
            space.push(key, back, None);
        }
        if let Some((on, at)) = on {
            space.push(on, up * (-pull * weight) - back, Some(at));
        }
    }
}

#[cfg(test)]
#[path = "walker_tests.rs"]
mod tests;
