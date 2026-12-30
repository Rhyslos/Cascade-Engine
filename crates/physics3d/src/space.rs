//! The space bodies are in: put in, changed, moved on a step at a time and
//! told about. A step goes through [`Space::step_part`]'s list, each part
//! handing the next what it made.

use crate::body::{Body, Kept, KeptPart, Key, Kind, Part};
use crate::forces::{Felt, Force, Sees, Who};
use crate::general::{self, Going};
use crate::ground::{Ground, MOST_TOUCHES, OnGround};
use crate::joins::{Still, mended};
use crate::joints::{self, Given, Joint, JointKey, JointNow, KeptJoint, Ready as ReadyJoint};
use crate::maths::{Bounds, M3, Place, S3, Turn, V3, least, most, v3, within};
use crate::ripples::Ripples;
use crate::shapes::{Shape, Unfit};
use crate::solver::{self, Contact, Heft, Pushes, Quick, Ready, Soft, four, three};
use crate::touching::{MARGIN, MOST_POINTS, SLOP, Touch, apart_along, touch_from};
use crate::tree::Tree;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

/// The numbers a space runs by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How fast things fall faster, units a second each second, and which
    /// way.
    pub gravity: V3,
    /// How many small steps a second, at least.
    pub steps_a_second: f32,
    /// How stiff what touches is, in swings a second.
    pub stiffness: f32,
    /// How damped.
    pub damping: f32,
    /// The fastest what overlaps is pushed apart, units a second.
    pub push_apart: f32,
    /// The fastest anything goes.
    pub fastest: f32,
    /// The fastest anything spins, radians a second.
    pub fastest_spin: f32,
    /// How stiff joints are, in swings a second.
    pub joint_stiffness: f32,
    /// How damped.
    pub joint_damping: f32,
    /// Slower than this counts as still.
    pub still: f32,
    /// How long something is still before it sleeps, in seconds.
    pub sleep_after: f32,
    /// A moved body asked farther than this in one step jumps there.
    pub jump: f32,
    /// Works contacts out one at a time instead of four: slower, and the
    /// same, for checking one against the other.
    pub one_by_one: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            gravity: v3(0.0, -20.0, 0.0),
            steps_a_second: 720.0,
            stiffness: 90.0,
            damping: 10.0,
            push_apart: 3.0,
            fastest: 400.0,
            fastest_spin: 200.0,
            joint_stiffness: 120.0,
            joint_damping: 5.0,
            still: 0.05,
            sleep_after: 0.5,
            jump: 3.0,
            one_by_one: false,
        }
    }
}

/// Something that hasn't gone farther than this for a while is as good as
/// still.
const LINGER: f32 = 0.03;
/// Something put in that's gone no farther than this lies where it was put, and
/// sleeps after so long.
const LIES: f32 = 0.015;
const LIES_AFTER: f32 = 0.09;
/// How much bigger than a part its box in the tree is, so it's seldom moved.
const ROOM: f32 = 0.1;
/// Farther from the middle of the world than this nothing's kept.
const FARTHEST: f64 = 1.0e6;
/// A pair that's moved less than this against each other, and turned less, still
/// touches where it did.
const AS_IT_WAS: f32 = 0.002;
const AS_IT_WAS_TURNED: f32 = 1.0e-6;
/// How near an old point a new one is to take its push, in units.
const SAME_POINT: f32 = 0.02;

/// Two parts, the lesser body first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Id {
    a: Key,
    b: Key,
    part_a: u32,
    part_b: u32,
    /// Which of their touches: things on ground of triangles have several.
    which: u32,
}

/// Where a pair touched when it was last looked at closely, as each one's own
/// ways lie.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    apart: V3,
    turned: Turn,
    way: V3,
    points: [(V3, V3); MOST_POINTS],
}

impl Look {
    fn of(touch: &Touch, a: &M3, b: &M3, apart: V3, turned: Turn) -> Self {
        let mut points = [(V3::ZERO, V3::ZERO); MOST_POINTS];
        for (own, p) in points.iter_mut().zip(touch.points()) {
            let half = touch.way * (0.5 * p.gap);
            *own = (a.back(p.at - half), b.back(p.at + half - apart));
        }
        Self {
            apart: a.back(apart),
            turned,
            way: a.back(touch.way),
            points,
        }
    }

    /// Whether the two have hardly moved since.
    fn is_as_it_was(&self, own_apart: V3, turned: Turn) -> bool {
        let alike = self.turned.v.dot(turned.v) + self.turned.w * turned.w;
        (own_apart - self.apart).length_squared() < AS_IT_WAS * AS_IT_WAS
            && alike.abs() > 1.0 - AS_IT_WAS_TURNED
    }

    /// The same points, carried along.
    fn carried(&self, was: &Touch, a: &M3, b: &M3, apart: V3) -> Touch {
        let way = a.turn(self.way);
        let mut touch = Touch::along(way).bent(was.bends);
        for (p, (own_a, own_b)) in was.points().iter().zip(self.points) {
            let (ra, rb) = (a.turn(own_a), b.turn(own_b) + apart);
            let mut p = *p;
            p.gap = way.dot(rb - ra);
            p.at = (ra + rb) * 0.5;
            touch.put(p);
        }
        touch
    }
}

/// Last tick's `pushes` where something touched as `was`, for the points of
/// `now` that are the same ones.
fn pushes_kept(was: &Touch, pushes: &Pushes, now: &Touch) -> Pushes {
    let mut kept = Pushes::default();
    if now.is_none() || was.is_none() || now.way.dot(was.way) <= 0.8 {
        return kept;
    }
    let old = was.points();
    let mut taken = [false; MOST_POINTS];
    for (p, push) in now.points().iter().zip(&mut kept.out) {
        let near = |i: usize| (old[i].at - p.at).length_squared();
        let named = (0..old.len()).find(|i| !taken[*i] && old[*i].name == p.name);
        let found = named.or_else(|| {
            (0..old.len())
                .filter(|i| !taken[*i] && near(*i) < SAME_POINT * SAME_POINT)
                .min_by(|i, j| near(*i).total_cmp(&near(*j)))
        });
        if let Some(i) = found {
            taken[i] = true;
            *push = pushes.out[i];
        }
    }
    // Along the touch as it is now.
    kept.along = pushes.along - now.way * now.way.dot(pushes.along);
    kept.twist = pushes.twist;
    kept.roll = pushes.roll;
    kept
}

/// Last tick's pushes for one of the touches of a thing on ground: those of the
/// one it `had` that pushed most nearly the same way, each `taken` once.
fn had_before(had: &[(Touch, Pushes)], taken: &mut [bool], now: &Touch) -> Pushes {
    if now.is_none() {
        return Pushes::default();
    }
    let like = |n: usize| had[n].0.way.dot(now.way);
    let best = (0..had.len())
        .filter(|n| !taken[*n] && !had[*n].0.is_none())
        .max_by(|a, b| like(*a).total_cmp(&like(*b)));
    let Some(best) = best.filter(|n| like(*n) > 0.95) else {
        return Pushes::default();
    };
    taken[best] = true;
    pushes_kept(&had[best].0, &had[best].1, now)
}

/// How many times as long as it takes to sleep a heap is still before one that
/// shivers in it counts for nothing, and how many times as fast as what's still
/// that one may go.
const LONG: f32 = 4.0;
const SHIVERS: f32 = 4.0;
/// How long what stays awake has been still.
const NEVER: f32 = -1.0;

/// The fastest one push of something moved by hand may send what it touches on,
/// in units a second: what two of them pinch isn't pressed harder and harder,
/// and doesn't shoot out as it slips.
const BY_HAND: f32 = 10.0;

/// How much harder it is to roll on a rim than on a round side: what rocks on
/// one comes to rest.
const ON_ITS_RIM: f32 = 6.0;

/// Two parts near each other.
#[derive(Debug, Clone)]
struct Near {
    id: Id,
    a: u32,
    b: u32,
    touch: Touch,
    looked: Option<Look>,
    pushes: Pushes,
    /// Whether they count as touching.
    holds: bool,
    /// One of them is ground of triangles, and which of its surfaces is
    /// touched.
    ground: Option<u16>,
    /// The last way found between them.
    way: Option<V3>,
    /// One of them has been taken out: it's let go of before the next step.
    is_gone: bool,
}

/// What a pair's touch was before it was looked at anew.
#[derive(Debug, Clone)]
struct Was {
    id: Id,
    touch: Touch,
    pushes: Pushes,
    /// How far the second goes on, as the first sees it, till they touch as
    /// they're told to.
    to_go: V3,
}

/// Bodies asleep together, and what was near them.
#[derive(Debug, Clone, Default)]
struct Group {
    bodies: Vec<u32>,
    near: Vec<Near>,
    /// The slots of all those pairs, each once.
    of_near: Vec<u32>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Pair {
    touches: u32,
    told: bool,
}

/// One body struck another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// The lesser of the two.
    pub a: Key,
    /// The other.
    pub b: Key,
    /// Which part of each.
    pub parts: (u32, u32),
    /// Where.
    pub at: Place,
    /// The way from the first to the second.
    pub way: V3,
    /// How fast they came together.
    pub speed: f32,
    /// How hard.
    pub knock: f32,
}

/// One body going along what it presses on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    /// The lesser of the two.
    pub a: Key,
    /// The other.
    pub b: Key,
    /// Which part of each.
    pub parts: (u32, u32),
    /// How fast, a belt's own speed counted in.
    pub speed: f32,
}

/// What happened in a step.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    /// Bodies that began to touch, the lesser first.
    pub began: Vec<(Key, Key)>,
    /// Those that touch no more.
    pub ended: Vec<(Key, Key)>,
    /// What struck what.
    pub hits: Vec<Hit>,
    /// What fell asleep.
    pub slept: Vec<Key>,
    /// What woke.
    pub woke: Vec<Key>,
    /// What went wrong and was left where it was.
    pub lost: Vec<Key>,
    /// The joints that broke, or lost a body they held.
    pub broke: Vec<JointKey>,
    /// What came into water.
    pub splashes: Vec<Splash>,
}

/// Something came into water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Splash {
    /// What.
    pub who: Key,
    /// Which force the water is.
    pub water: u64,
    /// Where, on its surface.
    pub at: Place,
    /// How fast it came down.
    pub speed: f32,
}

/// How a body is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    /// Where its own place is.
    pub place: Place,
    /// How it's turned.
    pub turn: Turn,
    /// Where its middle is.
    pub middle: Place,
    /// How fast that goes.
    pub moving: V3,
    /// How fast it spins about each axis.
    pub spinning: V3,
    /// Its weight.
    pub weight: f32,
    /// Whether it's awake.
    pub awake: bool,
}

/// Where a body touches another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meeting {
    /// The other.
    pub other: Key,
    /// Which part of each: this one's, the other's.
    pub parts: (u32, u32),
    /// The way out of the other and into this one.
    pub way: V3,
    /// Where.
    pub at: Place,
    /// How far apart they are there: under 0 they're into each other.
    pub gap: f32,
}

/// How much there is in a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// Bodies in all.
    pub bodies: usize,
    /// Those awake.
    pub awake: usize,
    /// Parts near each other, looked at every step.
    pub near: usize,
    /// Those touching, and at how many points.
    pub touching: usize,
    /// The points.
    pub points: usize,
    /// Joints in all.
    pub joints: usize,
}

/// Something pushed through a tick.
#[derive(Debug, Clone, Copy)]
struct Driven {
    index: usize,
    /// Its speed gained each small step.
    faster: V3,
    /// Its push and twist.
    push: V3,
    twist: V3,
    slows: f32,
    spin_slows: f32,
    held_back: Option<HeldBack>,
}

/// A body whose push changes as it goes: how much heavier each small step that
/// makes it, worked out ahead so it can't overshoot.
#[derive(Debug, Clone, Copy)]
struct HeldBack {
    weight: S3,
    hard: S3,
    eases: S3,
    turn_eases: S3,
    push: V3,
    twist: V3,
    firm: S3,
    firm_turns: S3,
}

/// Lists kept from step to step, so a settled scene makes no new ones.
#[derive(Debug, Clone, Default)]
struct Work {
    active: Vec<u32>,
    /// Where each slot's body is in `quick`: 0 for none that moves.
    index: Vec<u32>,
    quick: Vec<Quick>,
    hefts: Vec<Heft>,
    driven: Vec<Driven>,
    strong: Vec<Strong>,
    /// The slots of what isn't to fall asleep.
    restless: Vec<u32>,
    /// What leans on the bodies that carry the water it's in.
    leans: Vec<(Key, V3, Place)>,
    contacts: Vec<Contact>,
    joints: Vec<ReadyJoint>,
    knocks: Vec<f32>,
    ready: Ready,
    found: Vec<(Id, u32, u32)>,
    /// What comes to something bouncy and stops there this step.
    arrives: Vec<u32>,
    roots: Vec<u32>,
    rest: Vec<f32>,
    /// Of each group: how many are in it, how many have been still for long, and
    /// whether all the others go slowly.
    heaps: Vec<(u32, u32, bool)>,
}

/// Bodies, and everything about how they move.
#[derive(Debug, Clone, Default)]
pub struct Space {
    settings: Settings,
    slots: Vec<Option<Kept>>,
    free: Vec<u32>,
    names: BTreeMap<Key, u32>,
    /// What's awake or moved, in the order of its names.
    up: BTreeSet<(Key, u32)>,
    /// The boxes of what may move, and of what never does.
    loose: Tree,
    still: Tree,
    near: Vec<Near>,
    /// Which of those each slot's body is in, once it's asked: forgotten as any
    /// come, or are let go of.
    near_of: OnceLock<NearOf>,
    /// Some of them are of a body that's gone.
    strays: bool,
    in_order: bool,
    /// What was looked at anew in this step, in the order of their names.
    was: Vec<Was>,
    groups: Vec<Option<Group>>,
    /// Each slot with each group that has a near pair it's in.
    rooms: BTreeSet<(u32, u32)>,
    free_groups: Vec<u32>,
    pairs: BTreeMap<(Key, Key), Pair>,
    changed: BTreeSet<(Key, Key)>,
    woke: Vec<Key>,
    forces: BTreeMap<u64, Box<dyn Force>>,
    /// What's in which water, and when it last was.
    wet: BTreeMap<(u64, Key), f64>,
    joints: BTreeMap<JointKey, KeptJoint>,
    /// The joints of each body that has any.
    joints_of: BTreeMap<Key, BTreeSet<JointKey>>,
    /// Which bodies are joined, and by how many joints that keep them from
    /// meeting.
    joined: BTreeMap<(Key, Key), u32>,
    /// The joints of what goes by itself.
    led: BTreeSet<JointKey>,
    broke: Vec<JointKey>,
    /// How long it's gone on, in seconds.
    now: f64,
    /// How long the last small steps were.
    small: f32,
    report: Report,
    work: Work,
}

/// Which of many pairs each slot's body is in, in their order.
#[derive(Debug, Clone, Default)]
struct NearOf {
    /// Where each slot's begin in `which`, and where the last one's end.
    from: Vec<u32>,
    which: Vec<u32>,
}

impl NearOf {
    fn new(near: &[Near], slots: usize) -> Self {
        let mut from = vec![0; slots + 1];
        for n in near {
            from[n.a as usize + 1] += 1;
            from[n.b as usize + 1] += 1;
        }
        for slot in 0..slots {
            from[slot + 1] += from[slot];
        }
        let mut next = from.clone();
        let mut which = vec![0; 2 * near.len()];
        for (n, pair) in (0..).zip(near) {
            for slot in [pair.a, pair.b] {
                let next = &mut next[slot as usize];
                which[*next as usize] = n;
                *next += 1;
            }
        }
        Self { from, which }
    }

    fn of(&self, slot: u32) -> &[u32] {
        let ends = self.from.get(slot as usize..=slot as usize + 1);
        ends.map_or(&[], |ends| &self.which[ends[0] as usize..ends[1] as usize])
    }
}

fn holds_of(slot: u32, part: usize) -> u64 {
    u64::from(slot) << 32 | part as u64
}

fn slot_and_part(holds: u64) -> (u32, usize) {
    ((holds >> 32) as u32, (holds & 0xffff_ffff) as usize)
}

/// Putting bodies in, taking them out and changing them.
impl Space {
    /// An empty one.
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            in_order: true,
            small: 1.0 / 720.0,
            ..Self::default()
        }
    }

    /// The numbers it runs by.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Runs by other numbers from now on.
    pub fn set_settings(&mut self, settings: Settings) {
        if settings.gravity != self.settings.gravity {
            for slot in self.names.values().copied().collect::<Vec<_>>() {
                self.wake_slot(slot);
            }
        }
        self.settings = settings;
    }

    pub(crate) fn kept(&self, slot: u32) -> Option<&Kept> {
        self.slots.get(slot as usize)?.as_ref()
    }

    fn kept_mut(&mut self, slot: u32) -> Option<&mut Kept> {
        self.slots.get_mut(slot as usize)?.as_mut()
    }

    pub(crate) fn slot(&self, key: Key) -> Option<u32> {
        self.names.get(&key).copied()
    }

    /// Whether there's a body called `key`.
    pub fn has(&self, key: Key) -> bool {
        self.names.contains_key(&key)
    }

    /// Every body, in order.
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.names.keys().copied()
    }

    /// Puts a body in, in place of any of the same name. What's asleep where it
    /// stands wakes.
    pub fn put(&mut self, key: Key, body: Body, parts: Vec<Part>) -> Result<(), Unfit> {
        let mut kept = Kept::new(key, body, parts)?;
        self.take_out(key);
        let slot = self.free.pop().unwrap_or(self.slots.len() as u32);
        self.hang(slot, &mut kept);
        let around =
            (0..kept.parts.len()).fold(Bounds::NONE, |all, n| all.with(&kept.bounds_of(n)));
        let is_up = kept.made.kind == Kind::Falls;
        if slot as usize == self.slots.len() {
            self.slots.push(Some(kept));
        } else {
            self.slots[slot as usize] = Some(kept);
        }
        self.names.insert(key, slot);
        let joints = self.joints_of.get(&key).into_iter().flatten();
        self.led.extend(joints);
        self.forget_given(key);
        if is_up {
            self.up.insert((key, slot));
        } else {
            self.stir_round(&around.grown(MARGIN));
        }
        Ok(())
    }

    /// Its parts' boxes put in the tree.
    fn hang(&mut self, slot: u32, kept: &mut Kept) {
        let is_still = kept.made.kind == Kind::Still;
        for n in 0..kept.parts.len() {
            let now = kept.bounds_of(n);
            kept.parts[n].touches = now.grown(0.5 * MARGIN);
            let bounds = now.grown(if is_still { MARGIN } else { ROOM });
            let tree = if is_still {
                &mut self.still
            } else {
                &mut self.loose
            };
            let leaf = tree.put(bounds, holds_of(slot, n));
            (kept.parts[n].bounds, kept.parts[n].leaf) = (bounds, leaf);
        }
        kept.stirred = true;
    }

    /// What's loose near `area` looks for new neighbours, and wakes.
    fn stir_round(&mut self, area: &Bounds) {
        let mut found = Vec::new();
        self.loose.near(area, &mut |holds| {
            found.push(slot_and_part(holds).0);
            true
        });
        found.sort_unstable();
        found.dedup();
        for slot in found {
            self.wake_slot(slot);
            if let Some(kept) = self.kept_mut(slot) {
                kept.stirred = true;
            }
        }
    }

    /// Takes a body out, and wakes what touched it. Whether it was there.
    pub fn remove(&mut self, key: Key) -> bool {
        for joint in self.joints_of.get(&key).cloned().unwrap_or_default() {
            self.take_joint(joint);
            self.broke.push(joint);
        }
        self.take_out(key)
    }

    /// The same, its joints left for one put in its place.
    fn take_out(&mut self, key: Key) -> bool {
        let Some(slot) = self.slot(key) else {
            return false;
        };
        self.wake_round(slot);
        self.wake_slot(slot);
        let Some(kept) = self.slots[slot as usize].take() else {
            return false;
        };
        for part in &kept.parts {
            if kept.made.kind == Kind::Still {
                self.still.take(part.leaf);
            } else {
                self.loose.take(part.leaf);
            }
        }
        for n in self.near_index().of(slot).to_vec() {
            let near = &mut self.near[n as usize];
            if !std::mem::replace(&mut near.is_gone, true) && near.holds {
                let id = near.id;
                self.count(id, false);
            }
            self.strays = true;
        }
        // Sleepers near it, but not touching it, slept on.
        for group in self.rooms_of(slot).collect::<Vec<_>>() {
            if let Some(Some(parked)) = self.groups.get_mut(group as usize) {
                parked.near.retain(|n| n.a != slot && n.b != slot);
            }
        }
        self.names.remove(&key);
        self.up.remove(&(key, slot));
        self.free.push(slot);
        true
    }

    /// Which near pairs each slot's body is in, those of what's gone too.
    fn near_index(&self) -> &NearOf {
        (self.near_of).get_or_init(|| NearOf::new(&self.near, self.slots.len()))
    }

    /// Lets go of the near pairs of what's gone, all at once however many there
    /// are.
    fn tidy_near(&mut self) {
        if std::mem::take(&mut self.strays) {
            self.near.retain(|n| !n.is_gone);
            self.near_of.take();
        }
    }

    /// One touch more, or less, between two bodies.
    fn count(&mut self, id: Id, more: bool) {
        let pair = self.pairs.entry((id.a, id.b)).or_default();
        if more {
            pair.touches += 1;
        } else {
            pair.touches = pair.touches.saturating_sub(1);
        }
        self.changed.insert((id.a, id.b));
    }

    /// The groups asleep with a near pair the body in `slot` is in.
    fn rooms_of(&self, slot: u32) -> impl Iterator<Item = u32> + '_ {
        let own = self.rooms.range((slot, 0)..=(slot, u32::MAX));
        own.map(|(_, group)| *group)
    }

    /// The near pairs of those groups.
    fn parked_near(&self, slot: u32) -> impl Iterator<Item = &Near> + '_ {
        let groups = self.rooms_of(slot);
        let groups = groups.filter_map(|g| self.groups.get(g as usize)?.as_ref());
        groups.flat_map(|g| &g.near)
    }

    /// Wakes what touches the body in `slot`.
    fn wake_round(&mut self, slot: u32) {
        let mut round: Vec<u32> = Vec::new();
        let mut look = |n: &Near| {
            if n.holds && (n.a == slot || n.b == slot) {
                round.push(if n.a == slot { n.b } else { n.a });
            }
        };
        let near = self.near_index().of(slot).iter();
        let near = near.map(|n| &self.near[*n as usize]);
        near.filter(|n| !n.is_gone).for_each(&mut look);
        self.parked_near(slot).for_each(&mut look);
        round.sort_unstable();
        round.dedup();
        for slot in round {
            self.wake_slot(slot);
        }
    }

    /// Wakes the body in `slot` and all that slept with it.
    fn wake_slot(&mut self, slot: u32) {
        let Some(kept) = self.kept_mut(slot) else {
            return;
        };
        kept.rested = 0.0;
        let (at, turn) = (kept.at, kept.turn);
        kept.lingers = (at, turn, 0.0);
        kept.unmoved = false;
        if kept.awake || kept.made.kind != Kind::Falls {
            return;
        }
        let Some(group) = kept.group else {
            kept.awake = true;
            let key = kept.key;
            self.up.insert((key, slot));
            self.woke.push(key);
            return;
        };
        let Some(room) = self.groups.get_mut(group as usize).and_then(Option::take) else {
            return;
        };
        self.free_groups.push(group);
        for slot in room.of_near {
            self.rooms.remove(&(slot, group));
        }
        for slot in room.bodies {
            let Some(kept) = self.kept_mut(slot) else {
                continue;
            };
            kept.awake = true;
            kept.group = None;
            kept.rested = 0.0;
            let key = kept.key;
            self.up.insert((key, slot));
            self.woke.push(key);
        }
        self.near_of.take();
        self.near.extend(room.near);
        self.in_order = false;
    }

    /// Wakes a body.
    pub fn wake(&mut self, key: Key) {
        if let Some(slot) = self.slot(key) {
            self.wake_slot(slot);
        }
    }

    /// Puts a body where it's told, turned so, without anything in between.
    pub fn place(&mut self, key: Key, place: Place, turn: Turn) {
        let Some(slot) = self.slot(key).filter(|_| place.is_finite()) else {
            return;
        };
        self.wake_round(slot);
        self.wake_slot(slot);
        let Some(kept) = self.kept_mut(slot) else {
            return;
        };
        kept.turn = turn.tidied();
        kept.at = place.moved(kept.turn.turn(kept.middle));
        kept.glides = None;
        kept.lie();
        let is_still = kept.made.kind != Kind::Falls;
        self.rehang(slot, V3::ZERO);
        if is_still {
            let around = self.bounds(key).unwrap_or(Bounds::NONE);
            self.stir_round(&around.grown(MARGIN));
        }
    }

    /// Has a moved body be at `place`, turned so, after the next step, pushing
    /// what's in its way.
    pub fn glide(&mut self, key: Key, place: Place, turn: Turn) {
        let jump = self.settings.jump;
        let Some(slot) = self.slot(key).filter(|_| place.is_finite()) else {
            return;
        };
        let Some(kept) = self.kept_mut(slot).filter(|k| k.made.kind == Kind::Moved) else {
            return;
        };
        let turn = turn.tidied();
        let by = place.seen_from(kept.place());
        if by.length() > jump {
            self.place(key, place, turn);
            return;
        }
        let turned = turn.seen_from(kept.turn).as_way().length();
        if by == V3::ZERO && turned < 1.0e-6 && kept.glides.is_none() {
            return;
        }
        kept.glides = Some((place, turn));
        self.up.insert((key, slot));
        self.wake_round(slot);
    }

    /// The box round a body.
    pub fn bounds(&self, key: Key) -> Option<Bounds> {
        let kept = self.kept(self.slot(key)?)?;
        Some((0..kept.parts.len()).fold(Bounds::NONE, |all, n| all.with(&kept.bounds_of(n))))
    }

    /// Changes something of a loose body, which wakes.
    fn change(&mut self, key: Key, change: impl FnOnce(&mut Kept)) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        self.wake_slot(slot);
        if let Some(kept) = self.kept_mut(slot).filter(|k| k.made.kind == Kind::Falls) {
            change(kept);
        }
    }

    /// Sets how fast a body goes and spins.
    pub fn set_moving(&mut self, key: Key, moving: V3, spinning: V3) {
        if moving.is_finite() && spinning.is_finite() {
            self.change(key, |kept| {
                (kept.moving, kept.spinning) = (moving, spinning)
            });
        }
    }

    /// Knocks a body once: at its middle, or at a place on it.
    pub fn knock(&mut self, key: Key, knock: V3, at: Option<Place>) {
        if !knock.is_finite() {
            return;
        }
        self.change(key, |kept| {
            let heft = kept.heft();
            kept.moving += knock.each_by(heft.ease);
            if let Some(at) = at {
                let from = at.seen_from(kept.at);
                kept.spinning += heft.turn_ease.of(from.cross(knock));
            }
        });
    }

    /// Knocks a body round once.
    pub fn spin(&mut self, key: Key, knock: V3) {
        if knock.is_finite() {
            self.change(key, |kept| {
                kept.spinning += kept.heft().turn_ease.of(knock);
            });
        }
    }

    /// Pushes a body through the next step: at its middle, or at a place on it.
    pub fn push(&mut self, key: Key, push: V3, at: Option<Place>) {
        if !push.is_finite() || push == V3::ZERO {
            return;
        }
        self.change(key, |kept| {
            kept.pushed += push;
            if let Some(at) = at {
                kept.twisted += at.seen_from(kept.at).cross(push);
            }
        });
    }

    /// Twists a body through the next step.
    pub fn twist(&mut self, key: Key, twist: V3) {
        if twist.is_finite() && twist != V3::ZERO {
            self.change(key, |kept| kept.twisted += twist);
        }
    }

    /// Holds a body still as a solid thing, or lets it go on as it went.
    pub fn hold(&mut self, key: Key, held: bool) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        if self.kept(slot).is_none_or(|k| k.made.held == held) {
            return;
        }
        self.wake_round(slot);
        self.change(key, |kept| kept.made.held = held);
    }

    /// What a body was made to be, as it's been changed since.
    pub fn made(&self, key: Key) -> Option<&Body> {
        Some(&self.kept(self.slot(key)?)?.made)
    }

    /// Changes what a body is made to be, but for where it is, how it goes and
    /// its shape. It may be of another kind after.
    pub fn remake(&mut self, key: Key, change: impl FnOnce(&mut Body)) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        let Some(kept) = self.kept(slot) else {
            return;
        };
        let mut made = kept.made.clone();
        change(&mut made);
        let is_new = |other: &Key| !kept.made.never.contains(other);
        let parted: Vec<Key> = made.never.iter().copied().filter(is_new).collect();
        if made.kind != kept.made.kind {
            // Its boxes go in another tree and it's in another list: put in
            // again as it stands.
            let state = self.state(key);
            let parts = kept.parts.iter().map(|p| p.made.clone()).collect();
            if let Some(state) = state {
                made.place = state.place;
                made.turn = state.turn;
                if made.kind == Kind::Falls {
                    (made.moving, made.spinning) = (state.moving, state.spinning);
                }
                // What it was made of was fit, and is no less so now.
                let _ = self.put(key, made, parts);
            }
            return;
        }
        self.wake_round(slot);
        self.wake_slot(slot);
        let mut is_other = false;
        if let Some(kept) = self.kept_mut(slot) {
            let of = |kept: &Kept| {
                (
                    kept.weight,
                    kept.middle,
                    kept.made.locks,
                    kept.made.turn_locks,
                )
            };
            let was = of(kept);
            kept.made = made;
            kept.weigh();
            kept.stirred = true;
            is_other = of(kept) != was;
        }
        if is_other {
            self.forget_given(key);
        }
        for other in parted {
            self.part_pair(key, other);
        }
        self.rehang(slot, V3::ZERO);
        // What falls looks round for what it may meet now by itself.
        let around = self.kept(slot).filter(|k| k.made.kind != Kind::Falls);
        if let Some(around) = around.and_then(|k| self.bounds(k.key)) {
            self.stir_round(&around.grown(MARGIN));
        }
    }

    /// Has the part `part` of the still body `key` be another shape, in the same
    /// place, as ground is that's dug: only what's near it wakes. Whether it's
    /// there.
    pub fn reshape(&mut self, key: Key, part: usize, shape: Shape) -> bool {
        let Some(slot) = self.slot(key) else {
            return false;
        };
        let was = match self.kept(slot) {
            Some(kept) if part < kept.parts.len() && kept.made.kind == Kind::Still => {
                kept.bounds_of(part)
            }
            _ => return false,
        };
        self.stir_round(&was.grown(MARGIN));
        let Some(mut kept) = self.slots.get_mut(slot as usize).and_then(Option::take) else {
            return false;
        };
        kept.reshape(part, shape);
        let now = kept.bounds_of(part);
        let bounds = now.grown(MARGIN);
        self.still.shift(kept.parts[part].leaf, bounds);
        (kept.parts[part].bounds, kept.parts[part].touches) = (bounds, now.grown(0.5 * MARGIN));
        self.slots[slot as usize] = Some(kept);
        self.stir_round(&bounds);
        for near in &mut self.near {
            let own = [(near.a, near.id.part_a), (near.b, near.id.part_b)];
            if own.contains(&(slot, part as u32)) {
                (near.looked, near.way) = (None, None);
            }
        }
        true
    }

    /// Changes what a body's parts are like to touch.
    pub fn resurface(&mut self, key: Key, change: impl Fn(usize, &mut crate::body::Surface)) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        self.wake_round(slot);
        self.wake_slot(slot);
        if let Some(kept) = self.kept_mut(slot) {
            for (n, part) in kept.parts.iter_mut().enumerate() {
                change(n, &mut part.made.surface);
            }
        }
    }

    /// The boxes of the body in `slot` moved to where its parts are, with room
    /// for going `by`.
    fn rehang(&mut self, slot: u32, by: V3) {
        let Some(mut kept) = self.slots.get_mut(slot as usize).and_then(Option::take) else {
            return;
        };
        let is_still = kept.made.kind == Kind::Still;
        for n in 0..kept.parts.len() {
            let now = kept.bounds_of(n).swept(by);
            kept.parts[n].touches = now.grown(0.5 * MARGIN);
            if kept.parts[n].bounds.holds(&now.grown(MARGIN)) {
                continue;
            }
            let bounds = now.grown(if is_still { MARGIN } else { ROOM });
            let leaf = kept.parts[n].leaf;
            if is_still {
                self.still.shift(leaf, bounds);
            } else {
                self.loose.shift(leaf, bounds);
            }
            kept.parts[n].bounds = bounds;
            kept.stirred = true;
        }
        self.slots[slot as usize] = Some(kept);
    }

    /// Adds something that pushes things ([`Force`]), in place of any of the
    /// same name. What it reaches wakes.
    pub fn put_force(&mut self, name: u64, mut force: Box<dyn Force>) {
        // Changed, water goes on rippling as it was.
        let was = self.forces.get(&name).and_then(|was| was.ripples());
        if let Some((now, was)) = force.ripples_mut().zip(was) {
            now.go_on_from(was.clone());
        }
        self.take_force(name);
        self.wake_in(force.reaches());
        self.forces.insert(name, force);
    }

    /// Takes one away. Whether it was there.
    pub fn take_force(&mut self, name: u64) -> bool {
        let Some(force) = self.forces.remove(&name) else {
            return false;
        };
        self.wake_in(force.reaches());
        true
    }

    /// How far under water the place `at` is: none if it isn't.
    pub fn deep(&self, at: Place) -> Option<f32> {
        let is_dry = self.forces.values().any(|f| f.is_dry_from(at));
        let forces = self.forces.values();
        let forces = forces.filter(|f| !(is_dry && f.is_kept_out()));
        let depths = forces.filter_map(|f| f.deep(at, self.now));
        depths.reduce(most)
    }

    /// How high the surface of the force `name` is over or under the place `at`,
    /// and the way out of it there.
    pub fn surface(&self, name: u64, at: Place) -> Option<(f64, V3)> {
        self.forces.get(&name)?.surface(at, self.now, Sees::Whole)
    }

    /// The ripples on the water that's the force `name`.
    pub fn ripples(&self, name: u64) -> Option<&Ripples> {
        self.forces.get(&name)?.ripples()
    }

    /// Lifts the water at the place `at`, so far `round` it, by so much; under
    /// 0, it's pressed down. Whether there's any there.
    pub fn stir(&mut self, at: Place, round: f32, by: f32) -> bool {
        let now = self.now;
        let mut any = false;
        for force in self.forces.values_mut() {
            let is_by = |high: f64| (high - at.y).abs() <= f64::from(most(round, 0.5));
            let over = V3::UP * most(round, 0.5);
            let is_in = force.reaches().is_none_or(|b| {
                let at = at.near();
                b.meets(&Bounds::new(at - over, at + over))
            });
            let high = force.surface(at, now, Sees::Whole).map(|(high, _)| high);
            if is_in
                && high.is_some_and(is_by)
                && let Some(ripples) = force.ripples_mut()
            {
                ripples.lift(at, round, by);
                any = true;
            }
        }
        any
    }

    /// The water stirred by what goes through it, and what came into it told.
    fn stir_all(&mut self, seconds: f32) {
        let has = |force: &dyn Force| force.ripples().is_some();
        if !self.forces.values().any(|f| has(f.as_ref())) {
            return;
        }
        // What's in a ship's hold doesn't stir the sea.
        let mut dry: BTreeSet<Key> = BTreeSet::new();
        for room in self.forces.values().filter(|f| has(f.as_ref())) {
            let area = room.reaches().filter(|_| !room.is_kept_out());
            self.near_moving(&area.unwrap_or(Bounds::NONE), &mut |holds| {
                let kept = self.kept(slot_and_part(holds).0);
                dry.extend(
                    kept.filter(|k| room.keeps_out(&self.who(k)) > 0.5)
                        .map(|k| k.key),
                );
                true
            });
        }
        let mut forces = std::mem::take(&mut self.forces);
        let mut stirred: Vec<Bounds> = Vec::new();
        let mut splashes: Vec<Splash> = Vec::new();
        let mut wet: Vec<(u64, Key)> = Vec::new();
        for (name, force) in &mut forces {
            let Some(area) = force.reaches().filter(|_| has(force.as_ref())) else {
                continue;
            };
            let mut slots: BTreeSet<(Key, u32)> = BTreeSet::new();
            self.near_moving(&area, &mut |holds| {
                let (slot, _) = slot_and_part(holds);
                slots.extend(self.kept(slot).map(|k| (k.key, slot)));
                true
            });
            let kept = slots.iter().filter_map(|(_, slot)| self.kept(*slot));
            let bodies: Vec<(Who<'_>, f64)> = kept
                .filter_map(|k| {
                    let who = self.who(k);
                    let is_in = if force.is_kept_out() {
                        !dry.contains(&k.key)
                    } else {
                        force.keeps_out(&who) > 0.5
                    };
                    let (high, _) = force
                        .surface(k.at, self.now, Sees::Across(k.reach))
                        .filter(|_| is_in)?;
                    Some((who, high))
                })
                .collect();
            let is_new = force.ripples().is_some_and(Ripples::is_new);
            let current = force.current();
            let Some(ripples) = force.ripples_mut() else {
                continue;
            };
            let is_wet = ripples.step(seconds, current, &bodies);
            for ((who, high), _) in bodies.iter().zip(is_wet).filter(|(_, wet)| *wet) {
                wet.push((*name, who.key));
                if !is_new && !self.wet.contains_key(&(*name, who.key)) {
                    splashes.push(Splash {
                        who: who.key,
                        water: *name,
                        at: Place { y: *high, ..who.at },
                        speed: most(-who.moving.y, 0.0),
                    });
                }
            }
            let level = f64::from(area.high.y);
            stirred.extend(ripples.wakes(level));
        }
        self.forces = forces;
        // Bobbing out of it for a moment isn't leaving it.
        let now = self.now;
        self.wet.retain(|_, was| now - *was < DRIES);
        self.wet.extend(wet.into_iter().map(|of| (of, now)));
        self.report.splashes = splashes;
        for area in stirred {
            self.wake_in(Some(area));
        }
    }

    /// How things fall at the place `at`: a speed gained a second.
    pub fn pull(&self, at: Place) -> V3 {
        let world = self.settings.gravity;
        let felt = self.forces.values().map(|f| f.pulls(at, world));
        felt.fold(world, |all, by| all + by)
    }

    /// What the trees call `holds`: a body, and which of its parts.
    pub(crate) fn held(&self, holds: u64) -> (Option<&Kept>, usize) {
        let (slot, part) = slot_and_part(holds);
        let kept = self.kept(slot);
        (kept.filter(|k| part < k.parts.len()), part)
    }

    /// Every part whose box a box, `half` round `from`, meets on its way `by`:
    /// `look` is told each and answers how much of the way still counts.
    pub(crate) fn along(&self, from: V3, half: V3, by: V3, look: &mut impl FnMut(u64, f32) -> f32) {
        self.still.along(from, half, by, look);
        self.loose.along(from, half, by, look);
    }

    /// Every part whose box meets `area`.
    pub(crate) fn near_box(&self, area: &Bounds, hear: &mut impl FnMut(u64)) {
        let mut look = |holds: u64| {
            hear(holds);
            true
        };
        self.still.near(area, &mut look);
        self.loose.near(area, &mut look);
    }

    /// Every part of what may move whose box meets `area`, until `look` says
    /// no.
    pub(crate) fn near_moving(&self, area: &Bounds, look: &mut impl FnMut(u64) -> bool) {
        self.loose.near(area, look);
    }

    /// Wakes what's loose in `area`, or everywhere.
    fn wake_in(&mut self, area: Option<Bounds>) {
        let mut found: Vec<u32> = Vec::new();
        match area {
            Some(area) => self.loose.near(&area, &mut |holds| {
                found.push(slot_and_part(holds).0);
                true
            }),
            None => found.extend(self.names.values()),
        }
        found.sort_unstable();
        found.dedup();
        for slot in found {
            self.wake_slot(slot);
        }
    }
}

/// Asking what's become of them.
impl Space {
    /// How a body is now.
    pub fn state(&self, key: Key) -> Option<State> {
        let kept = self.kept(self.slot(key)?)?;
        Some(State {
            place: kept.place(),
            turn: kept.turn,
            middle: kept.at,
            moving: kept.moving,
            spinning: kept.spinning,
            weight: kept.weight,
            awake: kept.awake,
        })
    }

    /// Each part of a body: its shape, where its middle is and how it's turned.
    pub fn parts(&self, key: Key) -> impl Iterator<Item = (&Shape, Place, &M3)> {
        let kept = self.slot(key).and_then(|slot| self.kept(slot));
        kept.into_iter().flat_map(|kept| {
            let parts = kept.parts.iter();
            parts.map(|p| (&p.made.shape, kept.at.moved(p.from), &p.table))
        })
    }

    /// How long it's gone on, in seconds: what waves go by.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// Has it have gone on so long.
    pub fn set_now(&mut self, now: f64) {
        self.now = now;
    }

    /// Whether a moved body with a strength is held up by what's in its way.
    pub fn is_held_up(&self, key: Key) -> bool {
        let kept = self.slot(key).and_then(|slot| self.kept(slot));
        kept.is_some_and(|k| k.held_up >= HELD_UP)
    }

    /// How fast the place `at` goes, as part of a body.
    pub fn speed_at(&self, key: Key, at: Place) -> Option<V3> {
        let kept = self.kept(self.slot(key)?)?;
        Some(kept.speed_at(at.seen_from(kept.at)))
    }

    /// Every loose body that's awake.
    pub fn awake(&self) -> impl Iterator<Item = Key> + '_ {
        self.up
            .iter()
            .filter(|(_, slot)| self.kept(*slot).is_some_and(|k| k.awake))
            .map(|(key, _)| *key)
    }

    fn nears_of(&self, slot: u32) -> Vec<&Near> {
        let parked = self.kept(slot).and_then(|k| k.group);
        let group = parked.and_then(|g| self.groups.get(g as usize)?.as_ref());
        // Something still or moved may have sleepers of any group on it.
        let is_loose = self.kept(slot).is_some_and(|k| k.made.kind == Kind::Falls);
        let others = (!is_loose).then(|| self.parked_near(slot));
        let others = others.into_iter().flatten();
        let near = self.near_index().of(slot).iter();
        let near = near.map(|n| &self.near[*n as usize]);
        let near = near.filter(|n| !n.is_gone);
        let asleep = group.into_iter().flat_map(|g| &g.near).chain(others);
        near.chain(asleep.filter(|n| n.a == slot || n.b == slot))
            .collect()
    }

    /// Everything awake that goes along what it presses on, at least as fast as
    /// `least`.
    pub fn sliding(&self, least: f32) -> Vec<Slide> {
        let mut found = Vec::new();
        for near in self.near.iter().filter(|n| n.holds && !n.is_gone) {
            let presses = near.pushes.out.iter().any(|out| *out > 0.0);
            let (Some(a), Some(b)) = (self.kept(near.a), self.kept(near.b)) else {
                continue;
            };
            let Some(point) = near.touch.points().first().filter(|_| presses) else {
                continue;
            };
            let parts = (near.id.part_a, near.id.part_b);
            let from = a.at.moved(a.parts[parts.0 as usize].from);
            let at = from.moved(point.at);
            let goes = |kept: &Kept, part: u32| {
                let belt = kept.parts[part as usize].made.surface.along;
                kept.moving + kept.spinning.cross(at.seen_from(kept.at)) + kept.turn.turn(belt)
            };
            let speed = goes(b, parts.1) - goes(a, parts.0);
            let speed = (speed - near.touch.way * speed.dot(near.touch.way)).length();
            if speed >= least {
                found.push(Slide {
                    a: near.id.a,
                    b: near.id.b,
                    parts,
                    speed,
                });
            }
        }
        found
    }

    /// What a body touches.
    pub fn touching(&self, key: Key) -> Vec<Key> {
        let Some(slot) = self.slot(key) else {
            return Vec::new();
        };
        let mut found: Vec<Key> = self
            .nears_of(slot)
            .into_iter()
            .filter(|n| n.holds)
            .map(|n| if n.a == slot { n.id.b } else { n.id.a })
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Where a body touches others.
    pub fn meetings(&self, key: Key) -> Vec<Meeting> {
        let Some(slot) = self.slot(key) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for n in self.nears_of(slot).into_iter().filter(|n| n.holds) {
            let Some(a) = self.kept(n.a) else {
                continue;
            };
            let from = a.at.moved(a.parts[n.id.part_a as usize].from);
            let is_a = n.a == slot;
            for p in n.touch.points() {
                found.push(Meeting {
                    other: if is_a { n.id.b } else { n.id.a },
                    parts: if is_a {
                        (n.id.part_a, n.id.part_b)
                    } else {
                        (n.id.part_b, n.id.part_a)
                    },
                    way: if is_a { -n.touch.way } else { n.touch.way },
                    at: from.moved(p.at),
                    gap: p.gap,
                });
            }
        }
        found
    }

    /// How much there is.
    pub fn counts(&self) -> Counts {
        let near = self.near.iter().filter(|n| !n.is_gone);
        let touching = near.clone().filter(|n| !n.touch.is_none());
        Counts {
            bodies: self.names.len(),
            awake: self.awake().count(),
            near: near.count(),
            touching: touching.clone().count(),
            points: touching.map(|n| n.touch.points().len()).sum(),
            joints: self.joints.len(),
        }
    }

    /// One number that's the same only if everything about how things move
    /// is.
    pub fn fingerprint(&self) -> u64 {
        let mut all = 0xcbf2_9ce4_8422_2325_u64;
        let mut add = |bits: u64| {
            all = (all ^ bits).wrapping_mul(0x0100_0000_01b3);
            all ^= all >> 29;
        };
        // Both zeros count as the same.
        let small = |v: f32| u64::from((v + 0.0).to_bits());
        for (key, slot) in &self.names {
            let Some(kept) = self.kept(*slot).filter(|k| k.made.kind != Kind::Still) else {
                continue;
            };
            add(*key);
            for v in [kept.at.x, kept.at.y, kept.at.z] {
                add((v + 0.0).to_bits());
            }
            for v in [kept.turn.v, kept.moving, kept.spinning] {
                v.three().iter().for_each(|v| add(small(*v)));
            }
            add(small(kept.turn.w));
            add(small(kept.rested));
            add(u64::from(kept.awake));
        }
        for near in self
            .near
            .iter()
            .filter(|n| !n.is_gone && !n.touch.is_none())
        {
            add(near.id.a ^ near.id.b.rotate_left(32));
            near.pushes.out.iter().for_each(|v| add(small(*v)));
            let along = near.pushes.along.three();
            along.iter().for_each(|v| add(small(*v)));
        }
        for joint in self.joints.values() {
            joint.given.each(|v| add(small(v)));
            add(small(joint.now.angle));
        }
        all
    }
}

/// What holds bodies together.
impl Space {
    /// Joins two bodies, or one to the world, in place of any joint called the
    /// same: whether what it joins is there.
    pub fn put_joint(&mut self, key: JointKey, joint: Joint) -> bool {
        self.take_joint(key);
        // Joined again before the step, it's no longer broken.
        self.broke.retain(|broke| *broke != key);
        let there = self.has(joint.b) && joint.a.is_none_or(|a| self.has(a) && a != joint.b);
        if !there {
            return false;
        }
        let bodies = [joint.a, Some(joint.b)];
        for body in bodies.into_iter().flatten() {
            self.wake(body);
            self.joints_of.entry(body).or_default().insert(key);
        }
        if let (Some(a), false) = (joint.a, joint.meet) {
            *self.joined.entry(pair_of(a, joint.b)).or_default() += 1;
            self.part_pair(a, joint.b);
        }
        self.led.insert(key);
        let angle = self.turned_now(&joint, 0.0);
        let kept = KeptJoint {
            was: bodies.map(|k| self.goes_alone(k?)),
            given: Given::default(),
            closing: true,
            closes: false,
            now: JointNow {
                angle,
                ..JointNow::default()
            },
            made: joint,
        };
        self.joints.insert(key, kept);
        true
    }

    /// How far `joint` has turned as its bodies lie: the nearest whole turn to
    /// `was`.
    fn turned_now(&self, joint: &Joint, was: f32) -> f32 {
        let turn = |k: Option<Key>| {
            let kept = k.and_then(|k| self.kept(self.slot(k)?));
            kept.map_or(Turn::NONE, |k| k.turn)
        };
        let a = turn(joint.a).then(joint.turn_a);
        let b = turn(Some(joint.b)).then(joint.turn_b);
        joints::turned_about_up(b.seen_from(a), was)
    }

    /// Where `key` is, for one nothing pushes: moved by hand.
    fn goes_alone(&self, key: Key) -> Option<(Place, Turn)> {
        let kept = self.kept(self.slot(key)?)?;
        (kept.made.kind == Kind::Moved).then_some((kept.at, kept.turn))
    }

    /// Wakes what's joined to something that went somewhere by itself.
    fn wake_joined(&mut self) {
        let mut wakes = Vec::new();
        let mut led = std::mem::take(&mut self.led);
        led.retain(|key| {
            let Some(joint) = self.joints.get(key) else {
                return false;
            };
            let two = [joint.made.a, Some(joint.made.b)];
            let now = two.map(|k| self.goes_alone(k?));
            if now != joint.was {
                wakes.push((*key, now, two));
            }
            now != [None, None]
        });
        self.led = led;
        for (key, now, two) in wakes {
            if let Some(joint) = self.joints.get_mut(&key) {
                joint.was = now;
            }
            for body in two.into_iter().flatten() {
                self.wake(body);
            }
        }
    }

    /// Whatever `a` and `b` touch each other with, forgotten.
    fn part_pair(&mut self, a: Key, b: Key) {
        let pair = pair_of(a, b);
        self.tidy_near();
        self.near_of.take();
        let mut near = std::mem::take(&mut self.near);
        near.retain(|n| {
            let is_it = (n.id.a, n.id.b) == pair;
            if is_it && n.holds {
                self.count(n.id, false);
            }
            !is_it
        });
        self.near = near;
    }

    /// Changes what a joint does, keeping what it joins.
    pub fn change_joint(&mut self, key: JointKey, change: impl FnOnce(&mut Joint)) {
        let Some(joint) = self.joints.get_mut(&key) else {
            return;
        };
        let was = joint.made.clone();
        change(&mut joint.made);
        (joint.made.a, joint.made.b, joint.made.meet) = (was.a, was.b, was.meet);
        if std::mem::discriminant(&joint.made.hold) != std::mem::discriminant(&was.hold) {
            joint.given = Given::default();
        }
        if joint.made != was {
            for body in [was.a, Some(was.b)].into_iter().flatten() {
                self.wake(body);
            }
        }
    }

    /// The joints of `key` begin their pushes anew: it's another body than those
    /// were for.
    fn forget_given(&mut self, key: Key) {
        for joint in self.joints_of.get(&key).into_iter().flatten() {
            if let Some(joint) = self.joints.get_mut(joint) {
                joint.given = Given::default();
            }
        }
    }

    /// Takes a joint away, what it held waking: whether there was one.
    pub fn take_joint(&mut self, key: JointKey) -> bool {
        let Some(joint) = self.joints.remove(&key) else {
            return false;
        };
        for body in [joint.made.a, Some(joint.made.b)].into_iter().flatten() {
            if let Some(joints) = self.joints_of.get_mut(&body) {
                joints.remove(&key);
                if joints.is_empty() {
                    self.joints_of.remove(&body);
                }
            }
            self.wake(body);
            if let Some(kept) = self.slot(body).and_then(|s| self.kept_mut(s)) {
                kept.stirred = true;
            }
        }
        if let (Some(a), false) = (joint.made.a, joint.made.meet) {
            let pair = pair_of(a, joint.made.b);
            if let Some(count) = self.joined.get_mut(&pair) {
                *count -= 1;
                if *count == 0 {
                    self.joined.remove(&pair);
                }
            }
        }
        true
    }

    /// The joint called `key` as it was asked for.
    pub fn joint(&self, key: JointKey) -> Option<&Joint> {
        self.joints.get(&key).map(|j| &j.made)
    }

    /// Has the joint called `key` have turned `turned` already, whole turns
    /// counted: as one joined again had.
    pub fn recall_joint(&mut self, key: JointKey, turned: f32) {
        let Some(joint) = self.joints.get(&key) else {
            return;
        };
        let angle = self.turned_now(&joint.made, turned);
        if let Some(joint) = self.joints.get_mut(&key) {
            joint.now.angle = angle;
        }
    }

    /// How the joint called `key` is.
    pub fn joint_now(&self, key: JointKey) -> Option<JointNow> {
        self.joints.get(&key).map(|j| j.now)
    }

    /// Where the joint's two ends are in the world.
    pub fn joint_ends(&self, key: JointKey) -> Option<(Place, Place)> {
        let joint = &self.joints.get(&key)?.made;
        let on = |body: Key, at: V3| {
            let kept = self.kept(self.slot(body)?)?;
            Some(kept.place().moved(kept.turn.turn(at)))
        };
        let a = match joint.a {
            Some(a) => on(a, joint.at_a.near())?,
            None => joint.at_a,
        };
        Some((a, on(joint.b, joint.at_b)?))
    }

    /// Every joint of what's up, made ready for the small steps.
    fn gather_joints(&self, work: &mut Work, small: f32) {
        work.joints.clear();
        for (key, joint) in &self.joints {
            let made = &joint.made;
            let of = |key: Key| {
                let slot = self.slot(key)?;
                Some((self.kept(slot)?, work.index[slot as usize]))
            };
            let Some((b, index_b)) = of(made.b) else {
                continue;
            };
            let a = made.a.and_then(of);
            let index_a = a.map_or(0, |(_, index)| index);
            let moves = |index: u32| index > 0 && !work.hefts[index as usize].is_stiff();
            if !moves(index_a) && !moves(index_b) {
                continue;
            }
            let rb = b.turn.turn(made.at_b - b.middle);
            let (at_a, ra, turn_a) = match a {
                Some((a, _)) => (
                    a.at,
                    a.turn.turn(made.at_a.near() - a.middle),
                    a.turn.then(made.turn_a),
                ),
                None => (made.at_a, V3::ZERO, made.turn_a),
            };
            let hertz = least(self.settings.joint_stiffness, 0.25 / small);
            let turn_b = b.turn.then(made.turn_b);
            work.joints.push(ReadyJoint {
                key: *key,
                a: index_a,
                b: index_b,
                ra,
                rb,
                between: b.at.seen_from(at_a),
                turn_a,
                turn_b,
                hold: made.hold,
                soft: Soft::new(hertz, self.settings.joint_damping, small),
                given: joint.given,
                fastest: if joint.closing { CLOSES } else { MENDS },
                strongest: strongest(&work.hefts, [index_a, index_b]),
                turned: joint.now.angle,
                pulled: V3::ZERO,
                twisted: V3::ZERO,
                at_limit: false,
                stands: Default::default(),
            });
        }
        for joint in &mut work.joints {
            joint.look(&work.quick, &work.hefts);
        }
    }

    /// Each joint's pushes kept for the next tick, and those that broke taken
    /// out.
    fn put_back_joints(&mut self, work: &Work, seconds: f32, small: f32) {
        for ready in &work.joints {
            let now = ready.now(&work.quick, &work.hefts, (seconds, small));
            let Some(joint) = self.joints.get_mut(&ready.key) else {
                continue;
            };
            // Still being brought together, nobody sleeps.
            joint.closes = joint.closing && joint.now.off - now.off > 1.0e-4;
            (joint.given, joint.now) = (ready.given, now);
            joint.closing &= now.off > 0.02;
            let over = |most: Option<f32>, is: f32| most.is_some_and(|most| is > most);
            let made = &joint.made;
            if over(made.breaks_at, now.pull) || over(made.breaks_twisted, now.twist) {
                self.take_joint(ready.key);
                self.broke.push(ready.key);
            }
        }
    }
}

/// The fastest a joint's ends are brought together, before they've met and
/// after, in units a second.
const CLOSES: f32 = 3.0;
const MENDS: f32 = 30.0;

/// The most a joint of two bodies is given in one small step: far more than any
/// it holds need.
fn strongest(hefts: &[Heft], two: [u32; 2]) -> f32 {
    let [a, b] = two.map(|n| {
        let ease = hefts[n as usize].ease;
        let ease = most(ease.x, most(ease.y, ease.z));
        if ease > 0.0 { 1.0 / ease } else { 1.0 }
    });
    1000.0 * least(a, b) + 100.0 * most(a, b)
}

/// Two bodies' names, the lesser first.
fn pair_of(a: Key, b: Key) -> (Key, Key) {
    if a < b { (a, b) } else { (b, a) }
}

/// How long something's out of water before it splashes into it again, in
/// seconds.
const DRIES: f64 = 0.5;
/// How fast a moved body that fell behind goes at least to catch up, units and
/// radians a second.
const CATCHES_UP: f32 = 1.0;
/// Nearer than this to where it's asked, it's there.
const ARRIVED: f32 = 1.0e-4;
/// How long something hardly gets anywhere before it's held up, in seconds.
const HELD_UP: f32 = 0.1;

/// What a moved body with a strength is pushed by, in small steps: held to its
/// way and never sent back along it, as a machine is, but pushed on only so
/// hard.
#[derive(Debug, Clone, Copy)]
struct Strong {
    index: usize,
    weight: f32,
    /// Which way it's to go and spin, and how fast.
    goes: (V3, f32),
    spins: (V3, f32),
    /// The most it's pushed and twisted in one.
    most: f32,
    most_turn: f32,
    /// How much it's been in this one.
    given: [f32; 2],
}

impl Strong {
    /// Pushes it towards how it's to go, no harder than it may.
    fn solve(&mut self, q: &mut Quick, heft: &Heft) {
        let on =
            |now: V3, (way, wanted): (V3, f32), heavy: f32, most_push: f32, given: &mut f32| {
                let had = now.dot(way);
                let to = within(*given + (wanted - had) * heavy, 0.0, most_push);
                let got = had + (to - *given) / heavy;
                *given = to;
                way * within(got, 0.0, wanted)
            };
        let [push, twist] = &mut self.given;
        let v = on(three(q.v), self.goes, self.weight, self.most, push);
        let ease = self.spins.0.dot(heft.turn_ease.of(self.spins.0));
        let hard = if ease > 0.0 { 1.0 / ease } else { 1.0 };
        let w = on(q.spin(heft), self.spins, hard, self.most_turn, twist);
        q.v = four(v);
        q.set_spin(heft, w);
    }
}

/// One step.
impl Space {
    /// Moves everything on by `seconds`: what happened.
    pub fn step(&mut self, seconds: f32) -> &Report {
        self.report = Report::default();
        self.tidy_near();
        self.near_of.take();
        if !(seconds > 0.0 && seconds.is_finite()) {
            return &self.report;
        }
        // Never longer than a sixtieth at once.
        let parts = within((seconds * 60.0 - 0.01).ceil(), 1.0, 600.0) as u32;
        for part in 0..parts {
            self.step_part(seconds / parts as f32, parts - part);
        }
        for slot in self.ups() {
            if let Some(kept) = self.kept_mut(slot) {
                (kept.pushed, kept.twisted) = (V3::ZERO, V3::ZERO);
            }
        }
        for (key, push, at) in std::mem::take(&mut self.work.leans) {
            let kept = self.slot(key).and_then(|slot| self.kept_mut(slot));
            if let Some(kept) = kept.filter(|kept| kept.awake) {
                kept.pushed += push;
                kept.twisted += at.seen_from(kept.at).cross(push);
            }
        }
        self.stir_all(seconds);
        self.tell();
        self.report.broke = std::mem::take(&mut self.broke);
        &self.report
    }

    fn ups(&self) -> Vec<u32> {
        self.up.iter().map(|(_, slot)| *slot).collect()
    }

    /// Moves everything on by `seconds`, with `left` parts of the step to go,
    /// this one counted. Anything new a step does goes in between two of these.
    fn step_part(&mut self, seconds: f32, left: u32) {
        let settings = self.settings;
        let steps = most((settings.steps_a_second * seconds - 0.01).ceil(), 1.0);
        let small = seconds / steps;
        // Pushes kept are for steps as long as the last ones.
        if (small - self.small).abs() > 1.0e-6 * small {
            let by = small / self.small;
            let parked = self.groups.iter_mut().flatten().flat_map(|g| &mut g.near);
            for near in self.near.iter_mut().chain(parked) {
                near.pushes.times(by);
            }
            self.joints.values_mut().for_each(|j| j.given.times(by));
            self.small = small;
        }
        let mut work = std::mem::take(&mut self.work);
        self.wake_joined();
        self.set_going(seconds, left);
        self.find_near(&mut work);
        self.look_closer(seconds);
        work.active.clear();
        work.active.extend(self.up.iter().map(|(_, slot)| *slot));
        self.gather_bodies(&mut work, small);
        self.gather_contacts(&mut work, small);
        self.gather_joints(&mut work, small);
        solver::knock(
            &mut work.quick,
            &work.hefts,
            &work.contacts,
            &mut work.knocks,
            self.least_bounce(),
        );
        work.ready
            .gather(&work.contacts, &work.hefts, settings.one_by_one);
        for _ in 0..steps as u32 {
            pull(&mut work, small);
            for joint in &work.joints {
                joint.warm(&mut work.quick, &work.hefts);
            }
            work.ready.warm(&mut work.quick);
            for strong in &mut work.strong {
                strong.given = [0.0; 2];
                strong.solve(&mut work.quick[strong.index], &work.hefts[strong.index]);
            }
            for joint in &mut work.joints {
                joint.solve(&mut work.quick, &work.hefts, small, true);
            }
            work.ready
                .solve(&mut work.quick, small, true, settings.push_apart);
            let (fastest, spin) = (settings.fastest, settings.fastest_spin);
            solver::go(&mut work.quick, &work.hefts, small, fastest, spin);
            for strong in &mut work.strong {
                strong.solve(&mut work.quick[strong.index], &work.hefts[strong.index]);
            }
            for joint in &mut work.joints {
                joint.look(&work.quick, &work.hefts);
                joint.solve(&mut work.quick, &work.hefts, small, false);
                joint.count();
            }
            work.ready
                .solve(&mut work.quick, small, false, settings.push_apart);
            work.ready.count();
        }
        self.now += f64::from(seconds);
        self.put_back_pushes(&work);
        self.put_back_joints(&work, seconds, small);
        self.put_back_bodies(&mut work, seconds, left);
        self.fall_asleep_where_still(&mut work, seconds);
        self.work = work;
    }

    /// Slower than this, nothing bounces: a little more than what resting
    /// things gain from gravity each tick, so they lie still.
    fn least_bounce(&self) -> f32 {
        most(0.5, self.settings.gravity.length() / 30.0)
    }

    /// What's moved by hand given the speed that takes it where it's asked
    /// over the `left` parts to go, and every box made to hold where its part
    /// may get to in the next `seconds`.
    fn set_going(&mut self, seconds: f32, left: u32) {
        let gravity = self.settings.gravity;
        for slot in self.ups() {
            let Some(kept) = self.kept_mut(slot) else {
                continue;
            };
            if kept.made.kind == Kind::Moved {
                let Some((place, turn)) = kept.glides else {
                    continue;
                };
                let to = place.moved(turn.turn(kept.middle));
                let over = 1.0 / (seconds * left as f32);
                let moving = to.seen_from(kept.at) * over;
                let by = turn.then(kept.turn.undone());
                let spinning = by.as_way() * over;
                if kept.strength().is_some() {
                    // What fell behind doesn't dart after where it's asked.
                    let (fastest, spins) =
                        kept.asked.map_or((f32::INFINITY, f32::INFINITY), |was| {
                            let went = place.seen_from(was.0).length();
                            let turned = turn.seen_from(was.1).as_way().length();
                            let of = |by: f32| most(CATCHES_UP, 2.0 * by * over);
                            (of(went), of(turned))
                        });
                    kept.wants = (moving.at_most(fastest), spinning.at_most(spins));
                    let by = kept.wants.0 * seconds;
                    self.rehang(slot, by);
                    continue;
                }
                (kept.moving, kept.spinning) = (moving, spinning);
            } else if kept.made.held {
                continue;
            }
            let by = kept.may_go(gravity, seconds);
            self.rehang(slot, by);
        }
    }

    /// Whether two parts could ever touch.
    fn may_meet(&self, a: &Kept, part_a: usize, b: &Kept, part_b: usize) -> bool {
        if a.key == b.key || !(a.made.kind == Kind::Falls || b.made.kind == Kind::Falls) {
            return false;
        }
        let (ma, mb) = (&a.made, &b.made);
        (ma.family == 0 || ma.family != mb.family)
            && a.parts[part_a].made.layers & b.parts[part_b].made.layers != 0
            && ma.never_tags & mb.tags == 0
            && mb.never_tags & ma.tags == 0
            && (self.joined.is_empty() || !self.joined.contains_key(&pair_of(a.key, b.key)))
            && !ma.never.contains(&b.key)
            && !mb.never.contains(&a.key)
    }

    /// Pairs of parts newly near each other.
    fn find_near(&mut self, work: &mut Work) {
        work.found.clear();
        let mut stirred = self.ups();
        stirred.retain(|slot| self.kept(*slot).is_some_and(|k| k.stirred));
        // Of two that both look round, the lesser finds the other.
        let looks = |k: &Kept| k.stirred && k.made.kind == Kind::Falls && k.awake;
        for slot in &stirred {
            let Some(kept) = self.kept(*slot) else {
                continue;
            };
            for (n, part) in kept.parts.iter().enumerate() {
                let mut look = |holds: u64| {
                    let (other_slot, m) = slot_and_part(holds);
                    if let Some(other) = self.kept(other_slot)
                        && m < other.parts.len()
                        && !(looks(other) && other.key < kept.key)
                        && self.may_meet(kept, n, other, m)
                    {
                        let found = if kept.key < other.key {
                            let id = Id {
                                a: kept.key,
                                b: other.key,
                                part_a: n as u32,
                                part_b: m as u32,
                                which: 0,
                            };
                            (id, *slot, other_slot)
                        } else {
                            let id = Id {
                                a: other.key,
                                b: kept.key,
                                part_a: m as u32,
                                part_b: n as u32,
                                which: 0,
                            };
                            (id, other_slot, *slot)
                        };
                        work.found.push(found);
                    }
                    true
                };
                self.loose.near(&part.bounds, &mut look);
                if kept.made.kind == Kind::Falls {
                    self.still.near(&part.bounds, &mut look);
                }
            }
        }
        for slot in stirred {
            if let Some(kept) = self.kept_mut(slot) {
                kept.stirred = false;
            }
        }
        self.put_in_order();
        if work.found.is_empty() {
            return;
        }
        work.found.sort_unstable();
        work.found.dedup();
        let had = self.near.len();
        for (id, a, b) in &work.found {
            if self.near[..had].binary_search_by_key(id, |n| n.id).is_err() {
                let ground = |slot: u32, part: u32| {
                    let part = self.kept(slot).map(|k| &k.parts[part as usize]);
                    part.is_some_and(|p| matches!(p.made.shape, Shape::Ground(_)))
                };
                let ground = ground(*a, id.part_a) || ground(*b, id.part_b);
                self.near.push(Near {
                    id: *id,
                    a: *a,
                    b: *b,
                    touch: Touch::NONE,
                    looked: None,
                    pushes: Pushes::default(),
                    holds: false,
                    way: None,
                    is_gone: false,
                    ground: ground.then_some(0),
                });
                self.in_order = false;
            }
        }
        self.put_in_order();
    }

    /// The near pairs in the order of their names, each once.
    fn put_in_order(&mut self) {
        if self.in_order {
            return;
        }
        let mut near = std::mem::take(&mut self.near);
        // Of two the same, the one that's touching first.
        near.sort_by(|a, b| a.id.cmp(&b.id).then(b.holds.cmp(&a.holds)));
        let mut last = None;
        near.retain(|n| {
            let is = |slot: u32, key: Key| self.kept(slot).is_some_and(|k| k.key == key);
            let keep = last != Some(n.id) && is(n.a, n.id.a) && is(n.b, n.id.b);
            if keep {
                last = Some(n.id);
            } else if n.holds {
                self.count(n.id, false);
            }
            keep
        });
        self.near = near;
        self.in_order = true;
    }

    /// Where each near pair touches now, and what that wakes.
    fn look_closer(&mut self, seconds: f32) {
        self.was.clear();
        loop {
            let mut near = std::mem::take(&mut self.near);
            let mut wakes: Vec<u32> = Vec::new();
            self.look_at_ground(&mut near, seconds, &mut wakes);
            near.retain_mut(|n| {
                // Those on ground are looked at by then: what's left of them is
                // the first of each, near or not, and those that touch.
                let keep = match n.ground {
                    Some(_) if n.id.which > 0 => !n.touch.is_none(),
                    Some(_) => self.is_near(n),
                    None => self.look_at(n, seconds, &mut wakes),
                };
                if !keep && n.holds {
                    self.count(n.id, false);
                }
                keep
            });
            self.near = near;
            self.put_in_order();
            self.mend_joins(&mut wakes);
            if wakes.is_empty() {
                return;
            }
            wakes.sort_unstable();
            wakes.dedup();
            let had = self.near.len();
            for slot in wakes {
                self.wake_slot(slot);
            }
            if self.near.len() == had {
                return;
            }
            self.put_in_order();
        }
    }

    /// Whether a pair is still near, or asleep.
    fn is_near(&self, n: &Near) -> bool {
        let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
            return false;
        };
        let (i, j) = (n.id.part_a as usize, n.id.part_b as usize);
        !(a.is_active() || b.is_active())
            || a.parts[i].bounds.meets(&b.parts[j].bounds) && self.may_meet(a, i, b, j)
    }

    /// Where every pair with ground of triangles touches: more of them are put
    /// in where something's pushed more ways than before.
    fn look_at_ground(&mut self, near: &mut Vec<Near>, seconds: f32, wakes: &mut Vec<u32>) {
        let mut more: Vec<Near> = Vec::new();
        let mut found: Vec<OnGround> = Vec::new();
        let mut from = 0;
        while from < near.len() {
            let first = near[from].id;
            let is_one = |n: &&Near| Id { which: 0, ..n.id } == Id { which: 0, ..first };
            let to = from + near[from..].iter().take_while(is_one).count();
            let all = &mut near[from..to];
            from = to;
            if all[0].ground.is_none() || !self.ground_touches(all, seconds, &mut found) {
                continue;
            }
            let had: Vec<(Touch, Pushes)> = all.iter().map(|n| (n.touch, n.pushes)).collect();
            let mut taken = [false; MOST_TOUCHES + 1];
            for (which, n) in all.iter_mut().enumerate() {
                let none = (Touch::NONE, 0, V3::ZERO);
                let (touch, surface, _) = found.get(which).copied().unwrap_or(none);
                n.ground = Some(surface);
                n.pushes = had_before(&had, &mut taken, &touch);
                n.touch = touch;
            }
            for (which, (touch, surface, _)) in found.iter().enumerate().skip(all.len()) {
                let id = Id {
                    which: which as u32,
                    ..first
                };
                more.push(Near {
                    id,
                    touch: *touch,
                    pushes: had_before(&had, &mut taken, touch),
                    ground: Some(*surface),
                    looked: None,
                    holds: false,
                    ..all[0].clone()
                });
            }
            let is_ahead = found.iter().any(|(.., to_go)| *to_go != V3::ZERO);
            let turned = self.how_turned(&all[0]).filter(|_| !is_ahead);
            for n in all.iter_mut() {
                n.looked = turned.and_then(|t| self.look_of(n, t));
                self.tell_touch(n, wakes);
            }
            // Those that aren't there yet, for the joins with what's beside it.
            for (which, (touch, _, to_go)) in found.iter().enumerate() {
                if *to_go != V3::ZERO {
                    self.was.push(Was {
                        id: Id {
                            which: which as u32,
                            ..first
                        },
                        touch: *touch,
                        pushes: Pushes::default(),
                        to_go: *to_go,
                    });
                }
            }
        }
        for mut n in more {
            let turned = self.how_turned(&n);
            n.looked = turned.and_then(|t| self.look_of(&n, t));
            self.tell_touch(&mut n, wakes);
            near.push(n);
            self.in_order = false;
        }
    }

    /// Where a pair with ground touches, in `found`: `all` of its touches are
    /// told as they were. False if they're as they should be already.
    fn ground_touches(
        &mut self,
        all: &mut [Near],
        seconds: f32,
        found: &mut Vec<OnGround>,
    ) -> bool {
        let n = &all[0];
        let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
            return false;
        };
        if !a.is_active() && !b.is_active() || !self.is_near(n) {
            return false;
        }
        let (pa, pb) = (
            &a.parts[n.id.part_a as usize],
            &b.parts[n.id.part_b as usize],
        );
        found.clear();
        if !pa.touches.meets(&pb.touches) {
            return true;
        }
        let apart = b.at.seen_from(a.at) + pb.from - pa.from;
        if let Some(turned) = self.how_turned(n)
            && all.iter().all(|n| {
                let look = n.looked.as_ref();
                look.is_some_and(|l| l.is_as_it_was(pa.table.back(apart), turned))
            })
        {
            for n in all.iter() {
                let look = n.looked.as_ref();
                let touch = look.map(|l| l.carried(&n.touch, &pa.table, &pb.table, apart));
                found.push((touch.unwrap_or(n.touch), n.ground.unwrap_or(0), V3::ZERO));
            }
            return true;
        }
        let gravity = self.settings.gravity;
        let by = b.may_go(gravity, seconds) - a.may_go(gravity, seconds);
        // Told as the ground sees it, whichever of the two that is.
        let (ground, other, apart, by, is_a) = match (&pa.made.shape, &pb.made.shape) {
            (Shape::Ground(ground), _) => (ground, pb, apart, by, true),
            (_, Shape::Ground(ground)) => (ground, pa, -apart, -by, false),
            _ => return false,
        };
        let table = if is_a { &pa.table } else { &pb.table };
        ground.touches(
            &other.made.shape,
            &table.flipped().then(&other.table),
            table.back(apart),
            table.back(by),
            found,
        );
        for (touch, _, to_go) in found.iter_mut() {
            (*touch, *to_go) = (touch.stood(table), table.turn(*to_go));
            if !is_a {
                (*touch, *to_go) = (touch.turned_round(apart), -*to_go);
            }
        }
        true
    }

    /// Every touch of something loose with one of several still parts looked at
    /// again as if those were one ([`crate::joins`]).
    fn mend_joins(&mut self, wakes: &mut Vec<u32>) {
        // The loose part's slot and number, the still one's, and the pair's.
        let mut all: Vec<([u32; 4], usize)> = Vec::new();
        for (n, near) in self.near.iter().enumerate() {
            let (Some(a), Some(b)) = (self.kept(near.a), self.kept(near.b)) else {
                continue;
            };
            let (own, other) = ([near.a, near.id.part_a], [near.b, near.id.part_b]);
            let of = |own: [u32; 2], other: [u32; 2]| ([own[0], own[1], other[0], other[1]], n);
            if a.is_loose() && a.is_active() && !b.is_loose() {
                all.push(of(own, other));
            } else if b.is_loose() && b.is_active() && !a.is_loose() {
                all.push(of(other, own));
            }
        }
        all.sort_unstable();
        self.was.sort_by_key(|w| w.id);
        let mut made: Vec<(usize, Touch, V3)> = Vec::new();
        for these in all.chunk_by(|(p, _), (q, _)| p[..2] == q[..2]) {
            let is_one = these.iter().all(|(p, _)| p[2..] == these[0].0[2..]);
            if is_one || these.iter().all(|(_, n)| self.near[*n].touch.is_none()) {
                continue;
            }
            let [slot, part, ..] = these[0].0;
            let Some(own) = self.kept(slot) else {
                continue;
            };
            let own_part = &own.parts[part as usize];
            let mut stills: Vec<Still<'_>> = Vec::with_capacity(these.len());
            let mut last = None;
            let mut mes = Vec::with_capacity(these.len());
            for (p, _) in these {
                if last != Some(&p[2..])
                    && let Some(other) = self.kept(p[2])
                {
                    let part = &other.parts[p[3] as usize];
                    stills.push(Still {
                        shape: &part.made.shape,
                        table: &part.table,
                        at: other.at.seen_from(own.at) + part.from - own_part.from,
                    });
                }
                last = Some(&p[2..]);
                mes.push(stills.len().saturating_sub(1));
            }
            for ((_, n), me) in these.iter().zip(mes) {
                let near = &self.near[*n];
                if near.touch.is_none() {
                    continue;
                }
                let is_a = near.a == slot;
                let was = self.was.binary_search_by_key(&near.id, |w| w.id).ok();
                let to_go = was.map_or(V3::ZERO, |w| self.was[w].to_go);
                // Where they'll meet, if that's not yet: out of the still one and
                // from the loose one's middle.
                let there = near.touch.after(to_go);
                let mut there_stills = std::borrow::Cow::Borrowed(&stills);
                if to_go != V3::ZERO {
                    let by = if is_a { to_go } else { -to_go };
                    there_stills.to_mut().iter_mut().for_each(|s| s.at += by);
                }
                let still_at = there_stills[me].at;
                let seen = if is_a {
                    there.flipped()
                } else {
                    there.seen_from(-still_at)
                };
                let solid = own_part.made.shape.solid();
                let Some(now) = mended(solid, &own_part.table, &seen, &there_stills, me) else {
                    continue;
                };
                let now = if is_a {
                    now.flipped()
                } else {
                    now.seen_from(still_at)
                };
                made.push((*n, now.before(to_go), to_go));
            }
        }
        for (n, now, to_go) in made {
            let mut near = self.near[n].clone();
            let was = self.was.binary_search_by_key(&near.id, |w| w.id).ok();
            let (touch, pushes) = match was {
                Some(w) => (self.was[w].touch, self.was[w].pushes),
                None => (near.touch, near.pushes),
            };
            near.pushes = pushes_kept(&touch, &pushes, &now);
            near.touch = now;
            let turned = self.how_turned(&near).filter(|_| to_go == V3::ZERO);
            near.looked = turned.and_then(|t| self.look_of(&near, t));
            self.tell_touch(&mut near, wakes);
            self.near[n] = near;
        }
    }

    /// How the second of a pair is turned as the first sees it: none if either
    /// is moved by hand.
    fn how_turned(&self, n: &Near) -> Option<Turn> {
        let (a, b) = (self.kept(n.a)?, self.kept(n.b)?);
        if a.made.kind == Kind::Moved || b.made.kind == Kind::Moved {
            return None;
        }
        let of = |k: &Kept, part: u32| k.turn.then(k.parts[part as usize].made.turn);
        Some(of(b, n.id.part_b).seen_from(of(a, n.id.part_a)))
    }

    /// Where a pair that touches does, as each one's own ways lie, for as long
    /// as it stays so.
    fn look_of(&self, n: &Near, turned: Turn) -> Option<Look> {
        if n.touch.is_none() || n.touch.nearest() >= SLOP {
            return None;
        }
        let (a, b) = (self.kept(n.a)?, self.kept(n.b)?);
        let (pa, pb) = (
            &a.parts[n.id.part_a as usize],
            &b.parts[n.id.part_b as usize],
        );
        let apart = b.at.seen_from(a.at) + pb.from - pa.from;
        Some(Look::of(&n.touch, &pa.table, &pb.table, apart, turned))
    }

    /// Where one near pair touches: whether it's still near.
    fn look_at(&mut self, n: &mut Near, seconds: f32, wakes: &mut Vec<u32>) -> bool {
        let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
            return false;
        };
        let (on_a, on_b) = (a.is_active(), b.is_active());
        if !on_a && !on_b {
            return true;
        }
        let (i, j) = (n.id.part_a as usize, n.id.part_b as usize);
        let (pa, pb) = (&a.parts[i], &b.parts[j]);
        if !pa.bounds.meets(&pb.bounds) || !self.may_meet(a, i, b, j) {
            return false;
        }
        // Near, but not so near that they touch.
        if !pa.touches.meets(&pb.touches) {
            n.touch = Touch::NONE;
            n.looked = None;
            self.tell_touch(n, wakes);
            return true;
        }
        let apart = b.at.seen_from(a.at) + pb.from - pa.from;
        let turned = self.how_turned(n);
        if let (Some(look), Some(turned)) = (&n.looked, turned)
            && look.is_as_it_was(pa.table.back(apart), turned)
        {
            n.touch = look.carried(&n.touch, &pa.table, &pb.table, apart);
            self.tell_touch(n, wakes);
            return true;
        }
        let (sa, sb) = (pa.made.shape.solid(), pb.made.shape.solid());
        let gravity = self.settings.gravity;
        let by = b.may_go(gravity, seconds) - a.may_go(gravity, seconds);
        // Kept apart the same way as before, all through the step.
        if n.touch.is_none()
            && let Some(way) = n.way
            && apart_along(sa, &pa.table, sb, &pb.table, apart, way) + least(by.dot(way), 0.0)
                > MARGIN
        {
            self.tell_touch(n, wakes);
            return true;
        }
        let known = n.way.filter(|_| sa.has_corners() && sb.has_corners());
        let mut way = known.unwrap_or(apart);
        let touches = |apart: V3, first: V3| {
            let (a, b) = (&pa.made.shape, &pb.made.shape);
            touch_from(a, &pa.table, b, &pb.table, apart, first)
        };
        let mut now = touches(apart, way);
        let mut ahead = V3::ZERO;
        if now.is_none() && by.length_squared() > 0.25 * MARGIN * MARGIN {
            // What'll meet within the step touches where it'll meet, so
            // nothing's well in before it's noticed.
            let part = general::cast_from(sa, &pa.table, sb, &pb.table, apart, by, &mut way);
            n.way = Some(way);
            if let Some(part) = part {
                ahead = by * part;
                let there = apart + ahead;
                let first = if known.is_some() { way } else { there };
                now = touches(there, first).before(ahead);
            }
        }
        if !now.is_none() {
            n.way = Some(now.way);
        }
        // Last step's pushes, for the points that are the same ones.
        let was = Was {
            id: n.id,
            touch: n.touch,
            pushes: n.pushes,
            to_go: ahead,
        };
        let is_by_still = a.is_loose() != b.is_loose() && !now.is_none();
        n.pushes = pushes_kept(&n.touch, &n.pushes, &now);
        n.looked = turned
            .filter(|_| !now.is_none() && now.nearest() < SLOP)
            .map(|turned| Look::of(&now, &pa.table, &pb.table, apart, turned));
        n.touch = now;
        if is_by_still {
            self.was.push(was);
        }
        self.tell_touch(n, wakes);
        true
    }

    /// Whether a pair holds, told if it's new or over, and what sleeps and is
    /// touched by something going wakes.
    fn tell_touch(&mut self, n: &mut Near, wakes: &mut Vec<u32>) {
        let nearest = n.touch.nearest();
        let holds = nearest <= if n.holds { MARGIN } else { SLOP };
        if holds != n.holds {
            n.holds = holds;
            self.count(n.id, holds);
        }
        if n.touch.is_none() {
            return;
        }
        let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
            return;
        };
        for (own, slot, other) in [(a, n.a, b), (b, n.b, a)] {
            let sleeps = own.made.kind == Kind::Falls && !own.awake && !own.made.held;
            if !sleeps || !other.is_active() {
                continue;
            }
            let goes = other.moving.length() > self.settings.still
                || other.spinning.length() * other.reach > self.settings.still;
            if goes || holds {
                wakes.push(slot);
            }
        }
    }

    /// Every body that moves made ready for the small steps, and what pushes it.
    fn gather_bodies(&self, work: &mut Work, small: f32) {
        work.index.clear();
        work.index.resize(self.slots.len(), 0);
        work.quick.clear();
        work.quick.push(Quick::default());
        work.hefts.clear();
        work.hefts.push(Heft::default());
        work.driven.clear();
        work.strong.clear();
        work.restless.clear();
        work.leans.clear();
        let gravity = self.settings.gravity;
        for slot in &work.active {
            let Some(kept) = self.kept(*slot).filter(|k| k.is_active()) else {
                continue;
            };
            let index = work.quick.len();
            work.index[*slot as usize] = index as u32;
            let (v, w) = kept.goes();
            let v = v.at_most(self.settings.fastest);
            let w = w.at_most(self.settings.fastest_spin);
            work.quick.push(Quick {
                v: four(v),
                w: four(w),
                ..Quick::default()
            });
            let mut heft = kept.heft();
            if self.joints_of.contains_key(&kept.key) {
                heft.steadied();
            }
            if kept.made.kind == Kind::Falls {
                let felt = self.felt(kept, &mut work.leans);
                if felt.restless {
                    work.restless.push(*slot);
                }
                let driven = driven(kept, index, gravity, &felt, &mut heft, small);
                work.driven.push(driven);
            } else if let Some(strength) = kept.strength() {
                work.strong.push(Strong {
                    index,
                    weight: kept.weight,
                    goes: kept.wants.0.direction(),
                    spins: kept.wants.1.direction(),
                    most: small * strength,
                    most_turn: small * strength * kept.reach,
                    given: [0.0; 2],
                });
            }
            work.hefts.push(heft);
        }
    }

    /// What every force together does to a body, and what leans on another for
    /// that: which, how hard and where.
    fn felt(&self, kept: &Kept, leans: &mut Vec<(Key, V3, Place)>) -> Felt {
        let mut all = Felt::default();
        if self.forces.is_empty() {
            return all;
        }
        let who = self.who(kept);
        let bounds = who.bounds();
        let near = |f: &dyn Force| f.reaches().is_none_or(|r| r.meets(&bounds));
        let kept_out = self.keeps_out(&who);
        for force in self.forces.values().filter(|f| near(f.as_ref())) {
            if kept_out > 0.0 && force.is_kept_out() {
                if kept_out < 1.0 {
                    all = all.with(&force.felt(&who).times(1.0 - kept_out));
                }
                continue;
            }
            let felt = force.felt(&who);
            // What a tank's water holds up, whatever carries that does.
            if let Some(on) = force.stands_on().filter(|on| *on != who.key)
                && felt.push != V3::ZERO
            {
                leans.push((on, -felt.push, who.at));
            }
            all = all.with(&felt);
        }
        all
    }

    /// How much of `who` is in rooms that keep other water out, 0 to 1.
    fn keeps_out(&self, who: &Who<'_>) -> f32 {
        let all = self.forces.values().map(|f| f.keeps_out(who));
        least(all.fold(0.0, |all, one| all + one), 1.0)
    }

    /// `kept` as what pushes it sees it.
    fn who<'a>(&self, kept: &'a Kept) -> Who<'a> {
        Who {
            key: kept.key,
            weight: kept.weight,
            at: kept.at,
            moving: kept.moving,
            spinning: kept.spinning,
            hard: S3::turned(&kept.turn.then(kept.ways).table(), kept.hard),
            reach: kept.reach,
            gravity: kept.made.gravity,
            pull: self.settings.gravity * kept.made.gravity,
            now: self.now,
            parts: &kept.parts,
            hollows: &kept.hollows,
        }
    }

    /// Every touch made ready to be pushed on.
    fn gather_contacts(&self, work: &mut Work, small: f32) {
        let settings = self.settings;
        let hertz = least(settings.stiffness, 0.25 / small);
        let soft = Soft::new(hertz, settings.damping, small);
        let firm = Soft::new(2.0 * hertz, settings.damping, small);
        let least_bounce = self.least_bounce();
        work.arrives.clear();
        work.contacts.clear();
        for (from, n) in self.near.iter().enumerate() {
            if n.touch.is_none() {
                continue;
            }
            let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
                continue;
            };
            if !(a.is_loose() && a.is_active() || b.is_loose() && b.is_active()) {
                continue;
            }
            let (ia, ib) = (work.index[n.a as usize], work.index[n.b as usize]);
            let (pa, pb) = (
                &a.parts[n.id.part_a as usize],
                &b.parts[n.id.part_b as usize],
            );
            let of = |p: &'_ KeptPart| match (&p.made.shape, n.ground) {
                (Shape::Ground(ground), Some(which)) => ground.surface(which).copied(),
                _ => None,
            };
            let sa = &of(pa).unwrap_or(pa.made.surface);
            let sb = &of(pb).unwrap_or(pb.made.surface);
            let (grip, bounce, rolls) = sa.meets(sb);
            let between = b.at.seen_from(a.at);
            let mut points = [(V3::ZERO, V3::ZERO, 0.0); MOST_POINTS];
            let mut fastest = 0.0;
            let way = n.touch.way;
            for (held, p) in points.iter_mut().zip(n.touch.points()) {
                let ra = pa.from + p.at;
                let rb = ra - between;
                *held = (ra, rb, p.gap);
                let came = (b.speed_at(rb) - a.speed_at(ra)).dot(way);
                fastest = least(fastest, came);
            }
            let comes = fastest < -least_bounce;
            // What's bounced off is come to first, and bounced off next step.
            if bounce > 0.0 && comes && n.touch.nearest() > SLOP {
                work.arrives.push(from as u32);
                continue;
            }
            let count = n.touch.points().len();
            // On its rim a barrel rolls too, though the rest of its end is near.
            let on = n.touch.points().iter().filter(|p| p.gap < SLOP).count();
            let [round_a, round_b] = n.touch.bends;
            let (round_a, round_b) = (
                pa.made.shape.solid().round() + round_a,
                pb.made.shape.solid().round() + round_b,
            );
            let is_stiff = work.hefts[ia as usize].is_stiff() || work.hefts[ib as usize].is_stiff();
            let is_by_hand = [a, b]
                .iter()
                .any(|k| k.made.kind == Kind::Moved && !k.is_loose());
            let belt = |k: &Kept, along: V3| k.turn.turn(along);
            work.contacts.push(Contact {
                a: ia,
                b: ib,
                from: from as u32,
                way,
                soft: if is_stiff { firm } else { soft },
                grip,
                strongest: if is_by_hand { BY_HAND } else { f32::MAX },
                bounce,
                belt: belt(b, sb.along) - belt(a, sa.along),
                rolls: match on {
                    0..=2 if count > 2 => ON_ITS_RIM * rolls,
                    0..=2 => rolls,
                    _ => 0.0,
                },
                round: most(pa.made.shape.solid().rolls(), pb.made.shape.solid().rolls()),
                round_a,
                round_b,
                points,
                count,
                had: n.pushes,
                lands: comes && n.pushes.out == [0.0; MOST_POINTS],
            });
        }
        work.knocks.clear();
        work.knocks.resize(work.contacts.len(), 0.0);
    }

    /// Each touch's pushes kept for the next tick, and what struck told.
    fn put_back_pushes(&mut self, work: &Work) {
        let least = self.least_bounce();
        let mut knocks: Vec<f32> = vec![0.0; self.near.len()];
        for (c, knock) in work.contacts.iter().zip(&work.knocks) {
            knocks[c.from as usize] = *knock;
        }
        let mut began = Vec::new();
        let mut hits: BTreeMap<(Key, Key), Hit> = BTreeMap::new();
        let (near, slots) = (&mut self.near, &self.slots);
        work.ready.tell(|from, pushes, points| {
            let Some(n) = near.get_mut(from as usize) else {
                return;
            };
            n.pushes = pushes;
            let knocked = knocks[from as usize];
            if !n.holds && (knocked > 0.0 || points.iter().any(|(most, _)| *most > 0.0)) {
                n.holds = true;
                began.push(n.id);
            }
            let kept = |slot: u32| slots.get(slot as usize).and_then(Option::as_ref);
            let (Some(a), Some(b)) = (kept(n.a), kept(n.b)) else {
                return;
            };
            let from_a = a.parts[n.id.part_a as usize].from;
            let between = b.at.seen_from(a.at);
            let mut worst: Option<(f32, V3)> = None;
            let mut knock = knocked;
            for (p, (greatest, total)) in n.touch.points().iter().zip(points) {
                knock += total;
                let ra = from_a + p.at;
                // As they went before the tick: neither has been put back yet.
                let came = (b.speed_at(ra - between) - a.speed_at(ra)).dot(n.touch.way);
                if (greatest > 0.0 || knocked > 0.0)
                    && came < -least
                    && worst.is_none_or(|(w, _)| came < w)
                {
                    worst = Some((came, ra));
                }
            }
            let Some((came, ra)) = worst else {
                return;
            };
            let hit = Hit {
                a: a.key,
                b: b.key,
                parts: (n.id.part_a, n.id.part_b),
                at: a.at.moved(ra),
                way: n.touch.way,
                speed: -came,
                knock,
            };
            hits.entry((a.key, b.key))
                .and_modify(|had| {
                    let whole = had.knock + knock;
                    if hit.speed > had.speed {
                        *had = hit;
                    }
                    had.knock = whole;
                })
                .or_insert(hit);
        });
        for id in began {
            self.count(id, true);
        }
        self.report.hits.extend(hits.into_values());
    }

    /// Where everything went, taken from the small steps.
    fn put_back_bodies(&mut self, work: &mut Work, seconds: f32, left: u32) {
        let (fastest, fastest_spin) = (self.settings.fastest, self.settings.fastest_spin);
        for slot in &work.active {
            let index = work.index[*slot as usize] as usize;
            let Some(q) = work.quick.get(index).copied().filter(|_| index > 0) else {
                continue;
            };
            let Some(kept) = self.kept_mut(*slot) else {
                continue;
            };
            let spin = q.spin(&work.hefts[index]);
            let (v, w, went) = (three(q.v), spin, three(q.went));
            let to = kept.at.moved(went);
            let far = [to.x, to.y, to.z].iter().any(|v| v.abs() > FARTHEST);
            if far || !to.is_finite() || !v.is_finite() || !w.is_finite() {
                (kept.moving, kept.spinning) = (V3::ZERO, V3::ZERO);
                (kept.went, kept.turned) = (V3::ZERO, Turn::NONE);
                let key = kept.key;
                self.report.lost.push(key);
                continue;
            }
            (kept.went, kept.turned) = (went, q.turn());
            if kept.made.kind == Kind::Falls || kept.strength().is_some() {
                (kept.moving, kept.spinning) = (v.at_most(fastest), w.at_most(fastest_spin));
            }
        }
        // The fast ones are looked at before any has moved.
        let mut short: Vec<(u32, f32)> = Vec::new();
        for slot in &work.active {
            if let Some(kept) = self.kept(*slot)
                && kept.is_loose()
                && kept.awake
                && let Some(part) = self.meets_on_the_way(kept)
            {
                short.push((*slot, part));
            }
        }
        self.stop_at_bouncy(work, &mut short);
        short.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        short.dedup_by_key(|(slot, _)| *slot);
        let gravity = self.settings.gravity;
        for (slot, part) in short {
            if let Some(kept) = self.kept_mut(slot) {
                kept.went = kept.went * part;
                let was = kept.turned;
                kept.turned = Turn::NONE.turned(was.as_way() * part);
                // Its spin's held back with it: left as it was, something long
                // and thin would spin about the way it no longer lies.
                kept.spinning = kept.turned.turn(was.back(kept.spinning));
                // It fell for only that part of the time.
                let late = gravity * (kept.made.gravity * seconds * (1.0 - part));
                let pulls = V3::of(kept.made.locks.map(|l| if l { 0.0 } else { 1.0 }));
                kept.moving -= late.each_by(pulls);
            }
        }
        for slot in work.active.clone() {
            if work.index[slot as usize] == 0 {
                continue;
            }
            let Some(kept) = self.kept_mut(slot) else {
                continue;
            };
            let mut glides = kept.glides.filter(|_| left == 1);
            if kept.strength().is_some() {
                kept.keep_to_its_way(seconds);
                glides = glides.filter(|(place, turn)| {
                    let to = place.moved(turn.turn(kept.middle));
                    let short = to.seen_from(kept.at.moved(kept.went)).length();
                    let turned = turn.seen_from(kept.turned.then(kept.turn));
                    short < ARRIVED && turned.as_way().length() < ARRIVED
                });
            }
            if let Some((place, turn)) = glides {
                kept.turn = turn;
                kept.at = place.moved(turn.turn(kept.middle));
            } else {
                kept.at = kept.at.moved(kept.went);
                kept.turn = kept.turned.then(kept.turn).tidied();
            }
            kept.lie();
            self.rehang(slot, V3::ZERO);
        }
        if left == 1 {
            self.settle_moved(&work.active);
        }
    }

    /// What's moved by hand stops, unless it's asked on again.
    fn settle_moved(&mut self, active: &[u32]) {
        for slot in active {
            let Some(kept) = self.kept_mut(*slot).filter(|k| k.made.kind == Kind::Moved) else {
                continue;
            };
            let was = kept.glides.take();
            kept.asked = was;
            if was.is_none() {
                kept.held_up = 0.0;
                (kept.moving, kept.spinning) = (V3::ZERO, V3::ZERO);
                (kept.went, kept.turned) = (V3::ZERO, Turn::NONE);
                let key = kept.key;
                self.up.remove(&(key, *slot));
            }
        }
    }

    /// How much of its way a fast body goes before it meets something it
    /// would have skipped past: nothing if it wouldn't have.
    fn meets_on_the_way(&self, kept: &Kept) -> Option<f32> {
        let turns = kept.turned.as_way();
        let swings = turns.length() * kept.reach;
        if kept.went.length() + swings < 0.5 * kept.thin {
            return None;
        }
        // Turning so little that no end of it goes far, it's as good as going
        // straight.
        let is_turning = swings > 0.25 * kept.thin;
        // What touches already may swing in this far before it's stopped.
        let into = least(4.0 * SLOP, 0.25 * kept.thin);
        let mut first: Option<f32> = None;
        for (n, part) in kept.parts.iter().enumerate() {
            let own = kept.bounds_of(n);
            let (mut from, mut half) = ((own.low + own.high) * 0.5, (own.high - own.low) * 0.5);
            if is_turning {
                let far = kept.reach + SLOP;
                (from, half) = (kept.at.near(), v3(far, far, far));
            }
            let solid = part.made.shape.solid();
            let mut look = |holds: u64, wanted: f32| {
                let (slot, m) = slot_and_part(holds);
                let Some(other) = self.kept(slot) else {
                    return wanted;
                };
                let stands = other.made.kind != Kind::Falls || other.made.held;
                if !(stands || kept.made.fast) || !self.may_meet(kept, n, other, m) {
                    return wanted;
                }
                let theirs = &other.parts[m];
                let apart = other.at.seen_from(kept.at) + theirs.from - part.from;
                let by = (if other.is_active() {
                    other.went
                } else {
                    V3::ZERO
                }) - kept.went;
                let shape = theirs.made.shape.solid();
                let (ours, their_table) = (&part.table, &theirs.table);
                let going = Going {
                    by: -by,
                    turns,
                    from: part.from,
                    table: *ours,
                    reach: kept.reach,
                };
                let met = if is_turning {
                    let apart = apart + part.from;
                    if let Shape::Ground(ground) = &theirs.made.shape {
                        let own = |v: V3| their_table.back(v);
                        let going = Going {
                            by: own(going.by),
                            turns: own(turns),
                            from: own(part.from),
                            table: their_table.flipped().then(ours),
                            ..going
                        };
                        ground.meets_turning(solid, &going, own(-apart), into)
                    } else {
                        general::cast_turning(solid, &going, shape, their_table, apart, into)
                    }
                } else if let Shape::Ground(ground) = &theirs.made.shape {
                    let turn = their_table.flipped().then(ours);
                    let own = |v: V3| their_table.back(-v);
                    ground.meets(solid, &turn, own(apart), own(by))
                } else {
                    // What it touches already it's pushed off by touching.
                    let near = general::far_apart(solid, ours, shape, their_table, apart).0;
                    if near <= SLOP {
                        return wanted;
                    }
                    general::cast(solid, ours, shape, their_table, apart, by)
                };
                if let Some(met) = met {
                    // A hair past it, so it's touched next step.
                    let far = most(by.length() + if is_turning { swings } else { 0.0 }, 1.0e-6);
                    let into = met + 0.5 * SLOP / far;
                    if into < 1.0 && first.is_none_or(|f| into < f) {
                        first = Some(into);
                    }
                }
                least(wanted, first.unwrap_or(1.0))
            };
            self.still.along(from, half, kept.went, &mut look);
            self.loose.along(from, half, kept.went, &mut look);
        }
        first
    }

    /// What comes to something bouncy stops there for the rest of the step,
    /// its speed kept, and bounces in the next.
    fn stop_at_bouncy(&self, work: &Work, short: &mut Vec<(u32, f32)>) {
        for from in &work.arrives {
            let Some(n) = self.near.get(*from as usize) else {
                continue;
            };
            let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
                continue;
            };
            let (pa, pb) = (
                &a.parts[n.id.part_a as usize],
                &b.parts[n.id.part_b as usize],
            );
            let went = |k: &Kept| if k.is_active() { k.went } else { V3::ZERO };
            let apart = b.at.seen_from(a.at) + pb.from - pa.from;
            let by = went(b) - went(a);
            let (sa, sb) = (pa.made.shape.solid(), pb.made.shape.solid());
            let on_ground = |ground: &Ground, table: &M3, other: &KeptPart, apart: V3, by: V3| {
                let turn = table.flipped().then(&other.table);
                let solid = other.made.shape.solid();
                ground.meets(solid, &turn, table.back(apart), table.back(by))
            };
            let met = match (&pa.made.shape, &pb.made.shape) {
                (Shape::Ground(ground), _) => on_ground(ground, &pa.table, pb, apart, by),
                (_, Shape::Ground(ground)) => on_ground(ground, &pb.table, pa, -apart, -by),
                _ => general::cast(sa, &pa.table, sb, &pb.table, apart, by),
            };
            if let Some(met) = met {
                for (slot, kept) in [(n.a, a), (n.b, b)] {
                    if kept.is_loose() && kept.is_active() {
                        short.push((slot, met));
                    }
                }
            }
        }
    }

    /// Groups of touching bodies, each asleep once all of it's been still
    /// long enough.
    fn fall_asleep_where_still(&mut self, work: &mut Work, seconds: f32) {
        let settings = self.settings;
        let count = work.active.len();
        work.roots.clear();
        work.roots.extend(0..count as u32);
        work.rest.clear();
        let place = &mut work.index;
        place.clear();
        place.resize(self.slots.len(), u32::MAX);
        for (n, slot) in work.active.iter().enumerate() {
            let Some(kept) = self
                .kept_mut(*slot)
                .filter(|k| k.made.kind == Kind::Falls && k.is_active())
            else {
                work.rest.push(f32::INFINITY);
                continue;
            };
            place[*slot as usize] = n as u32;
            let rest = rested(kept, &settings, seconds);
            let sleeps = kept.made.sleeps && !work.restless.contains(slot);
            work.rest.push(if sleeps { rest } else { NEVER });
        }
        let is_rested = |r: &f32| *r >= settings.sleep_after && r.is_finite();
        if !work.rest.iter().any(is_rested) {
            return;
        }
        fn root(roots: &mut [u32], mut n: u32) -> u32 {
            while roots[n as usize] != n {
                roots[n as usize] = roots[roots[n as usize] as usize];
                n = roots[n as usize];
            }
            n
        }
        for near in self.near.iter().filter(|n| !n.touch.is_none()) {
            let (a, b) = (place[near.a as usize], place[near.b as usize]);
            if a != u32::MAX && b != u32::MAX {
                let (a, b) = (root(&mut work.roots, a), root(&mut work.roots, b));
                let (low, high) = (a.min(b), a.max(b));
                work.roots[high as usize] = low;
            }
            // What stands on something moved by hand stays awake while that's
            // going.
            for (own, other) in [(a, near.b), (b, near.a)] {
                let goes = self
                    .kept(other)
                    .is_some_and(|k| k.made.kind == Kind::Moved && k.moving != V3::ZERO);
                if own != u32::MAX && goes {
                    work.rest[own as usize] = NEVER;
                }
            }
        }
        for ready in &work.joints {
            let Some(joint) = self.joints.get(&ready.key) else {
                continue;
            };
            let of = |key: Option<Key>| self.slot(key?);
            let (a, b) = (of(joint.made.a), of(Some(joint.made.b)));
            let at = |slot: Option<u32>| slot.map_or(u32::MAX, |s| place[s as usize]);
            let (n, m) = (at(a), at(b));
            if n != u32::MAX && m != u32::MAX {
                let (n, m) = (root(&mut work.roots, n), root(&mut work.roots, m));
                work.roots[n.max(m) as usize] = n.min(m);
            }
            // What's joined to something moved by hand is up while that's going,
            // and what's still coming together is too.
            for (own, other) in [(n, b), (m, a)] {
                let other = other.and_then(|slot| self.kept(slot));
                let goes =
                    other.is_some_and(|k| k.made.kind == Kind::Moved && k.moving != V3::ZERO);
                if own != u32::MAX && (goes || joint.closes) {
                    work.rest[own as usize] = NEVER;
                }
            }
        }
        // Before they're made each group's least.
        work.heaps.clear();
        work.heaps.resize(count, (0, 0, true));
        for (n, slot) in work.active.iter().enumerate() {
            let rest = work.rest[n];
            let top = root(&mut work.roots, n as u32) as usize;
            let heap = &mut work.heaps[top];
            let is_long = rest >= LONG * settings.sleep_after;
            let goes = self.kept(*slot).map_or(0.0, speed_of);
            heap.0 += 1;
            heap.1 += u32::from(is_long);
            heap.2 &= rest != NEVER && (rest > 0.0 || goes < SHIVERS * settings.still);
        }
        for n in 0..count as u32 {
            let top = root(&mut work.roots, n) as usize;
            work.rest[top] = least(work.rest[top], work.rest[n as usize]);
        }
        for (n, (all, long, slowly)) in work.heaps.iter().enumerate() {
            // One that shivers doesn't keep a whole heap awake.
            if *slowly && *all >= 5 && 10 * (all - long) <= *all + 5 {
                work.rest[n] = most(work.rest[n], settings.sleep_after);
            }
        }
        let mut sleeping: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (n, slot) in work.active.iter().enumerate() {
            let top = root(&mut work.roots, n as u32);
            if place[*slot as usize] != u32::MAX && work.rest[top as usize] >= settings.sleep_after
            {
                sleeping.entry(top).or_default().push(*slot);
            }
        }
        for bodies in sleeping.into_values() {
            self.fall_asleep(bodies);
        }
        self.park_near();
    }

    /// `bodies` put to sleep as one group.
    fn fall_asleep(&mut self, bodies: Vec<u32>) {
        let group = self.free_groups.pop().unwrap_or(self.groups.len() as u32);
        for slot in &bodies {
            if let Some(kept) = self.kept_mut(*slot) {
                kept.awake = false;
                kept.group = Some(group);
                (kept.moving, kept.spinning) = (V3::ZERO, V3::ZERO);
                (kept.went, kept.turned) = (V3::ZERO, Turn::NONE);
                let key = kept.key;
                self.up.remove(&(key, *slot));
                self.report.slept.push(key);
            }
        }
        let made = Group {
            bodies,
            near: Vec::new(),
            of_near: Vec::new(),
        };
        if group as usize == self.groups.len() {
            self.groups.push(Some(made));
        } else {
            self.groups[group as usize] = Some(made);
        }
    }

    /// What's near sleepers only goes with them, out of every step's way.
    fn park_near(&mut self) {
        let mut near = std::mem::take(&mut self.near);
        let mut parked: BTreeMap<u32, Vec<Near>> = BTreeMap::new();
        near.retain(|n| {
            // Held still counts as up: let go, it goes on touching what it did.
            let is_up = |k: &Kept| k.is_active() || (k.awake && k.made.kind == Kind::Falls);
            let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
                return false;
            };
            let Some(group) = a.group.or(b.group).filter(|_| !is_up(a) && !is_up(b)) else {
                return true;
            };
            parked.entry(group).or_default().push(n.clone());
            false
        });
        self.near = near;
        for (group, near) in parked {
            if let Some(Some(room)) = self.groups.get_mut(group as usize) {
                let mut slots: Vec<u32> = near.iter().flat_map(|n| [n.a, n.b]).collect();
                slots.sort_unstable();
                slots.dedup();
                slots.retain(|slot| self.rooms.insert((*slot, group)));
                room.of_near.extend(slots);
                room.near.extend(near);
            }
        }
    }

    /// What began and ended told, once each.
    fn tell(&mut self) {
        for pair in std::mem::take(&mut self.changed) {
            let Some(kept) = self.pairs.get_mut(&pair) else {
                continue;
            };
            let now = kept.touches > 0;
            if now && !kept.told {
                self.report.began.push(pair);
            } else if !now && kept.told {
                self.report.ended.push(pair);
            }
            kept.told = now;
            if !now {
                self.pairs.remove(&pair);
            }
        }
        // Woken again within the step isn't sleeping, nor asleep again waking.
        let mut slept = std::mem::take(&mut self.report.slept);
        let mut told: BTreeSet<Key> = BTreeSet::new();
        slept.retain(|key| {
            let sleeps = self.state(*key).is_some_and(|state| !state.awake);
            sleeps && told.insert(*key)
        });
        self.report.slept = slept;
        let slept: BTreeSet<Key> = self.report.slept.iter().copied().collect();
        let mut woke = std::mem::take(&mut self.woke);
        woke.sort_unstable();
        woke.dedup();
        woke.retain(|k| !slept.contains(k));
        self.report.woke = woke;
    }
}

/// How fast any point of `kept` may be going.
fn speed_of(kept: &Kept) -> f32 {
    most(kept.moving.length(), kept.spinning.length() * kept.reach)
}

/// How long `kept` has been still, this tick counted.
fn rested(kept: &mut Kept, settings: &Settings, seconds: f32) -> f32 {
    let speed = speed_of(kept);
    if kept.made.sleeps && speed < settings.still {
        kept.rested += seconds;
    } else {
        kept.rested = 0.0;
    }
    let (at, turn, long) = kept.lingers;
    let went = kept.at.seen_from(at).length();
    // A level opens with most things lying where they were left.
    kept.unmoved &= went < LIES;
    if kept.unmoved && kept.rested > LIES_AFTER && speed < 0.2 * settings.still {
        kept.rested = most(kept.rested, settings.sleep_after);
    }
    // Something shivering on the spot is as good as still, however hard.
    let turned = 2.0 * kept.turn.seen_from(turn).v.length() * kept.reach;
    if went + turned > LINGER {
        kept.lingers = (kept.at, kept.turn, 0.0);
    } else {
        kept.lingers.2 = long + seconds;
        if kept.made.sleeps && long > 3.0 * settings.sleep_after {
            kept.rested = most(kept.rested, settings.sleep_after);
        }
    }
    kept.rested
}

/// How a body is pushed through a tick's small steps; `heft` made heavier if
/// something makes it so.
fn driven(
    kept: &Kept,
    index: usize,
    gravity: V3,
    felt: &Felt,
    heft: &mut Heft,
    small: f32,
) -> Driven {
    let made = &kept.made;
    let more = 1.0 + most(felt.heavier, 0.0) / kept.weight;
    let pull = if felt.no_gravity {
        V3::ZERO
    } else {
        gravity * made.gravity
    };
    if more > 1.0 {
        let less = 1.0 / more;
        heft.ease = heft.ease * less;
        heft.turn_ease = S3(heft.turn_ease.0.map(|v| v * less));
        if let Some((_, hard, ease)) = &mut heft.tumbles {
            (*hard, *ease) = (*hard * more, *ease * less);
        }
    }
    let locks = made.locks;
    let pulls = V3::of(locks.map(|l| if l { 0.0 } else { 1.0 / more }));
    let mut driven = Driven {
        index,
        faster: pull.each_by(pulls) * small,
        push: kept.pushed + made.push + felt.push,
        twist: kept.twisted + made.twist + felt.twist,
        slows: most(made.slows, 0.0),
        spin_slows: most(made.spin_slows, 0.0),
        held_back: None,
    };
    let none = S3::default();
    let changes = [felt.slows, felt.spin_slows, felt.firm, felt.firm_turns];
    if changes == [none; 4] {
        return driven;
    }
    let heavy = kept.weight * more;
    let weight = S3([heavy, heavy, heavy, 0.0, 0.0, 0.0]);
    let table = kept.turn.then(kept.ways).table();
    let hard = S3::turned(&table, kept.hard * more);
    let by = |of: &S3| S3(of.0.map(|v| v * small));
    driven.held_back = Some(HeldBack {
        weight,
        hard,
        eases: weight.with(&by(&felt.slows)).undone_but(locks),
        turn_eases: hard.with(&by(&felt.spin_slows)).undone_but(made.turn_locks),
        push: driven.push + felt.slows.of(kept.moving),
        twist: driven.twist + felt.spin_slows.of(kept.spinning),
        firm: felt.firm,
        firm_turns: felt.firm_turns,
    });
    driven
}

/// Everything pulled and pushed for one small step.
fn pull(work: &mut Work, small: f32) {
    for d in &work.driven {
        let q = &mut work.quick[d.index];
        let heft = &work.hefts[d.index];
        let (mut v, mut w) = (three(q.v) + d.faster, three(q.w));
        if let Some(back) = &d.held_back {
            // As if the whole small step went at the speed it ends with, so what
            // slows it never turns it round.
            let push = back.push - back.firm.of(three(q.went));
            v = back.eases.of(back.weight.of(v) + push * small);
            let turned = three(q.turned) * 2.0;
            let twist = back.twist - back.firm_turns.of(turned);
            w = back.turn_eases.of(back.hard.of(w) + twist * small);
        } else {
            v += d.push.each_by(heft.ease) * small;
            w += heft.turn_ease.of(d.twist) * small;
        }
        if d.slows > 0.0 {
            v = v * (1.0 / (1.0 + small * d.slows));
        }
        if d.spin_slows > 0.0 {
            w = w * (1.0 / (1.0 + small * d.spin_slows));
        }
        (q.v, q.w) = (four(v), four(w));
    }
}

#[cfg(test)]
#[path = "scenes_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "feel_tests.rs"]
mod feel;

#[cfg(test)]
#[path = "soak_tests.rs"]
mod soak_tests;
