//! The space bodies are in: putting them there, changing them, and
//! stepping it all.

use crate::body::{Body, Kept, KeptBit, Key, Kind, Part, bits_of};
use crate::fours::{self, Four};
use crate::joints::{Given, Joint, JointKey, JointNow, KeptJoint, Ready, turned_now};
use crate::maths::{Bounds, Place, Turn, V2, least, most, v2, within};
use crate::reaching::{Path, apart, cast, first_touch};
use crate::shapes::{Bit, SLOP, Unfit};
use crate::solver::{self, Contact, Held, Quick, Room, Soft};
use crate::touching::{MARGIN, Point, Touch, touch};
use crate::tree::Tree;
use std::collections::{BTreeMap, BTreeSet};

/// The numbers a space runs by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How fast things fall faster, units a second each second, and which
    /// way.
    pub gravity: V2,
    /// How many small steps a second, at least.
    pub steps_a_second: f32,
    /// How stiff what touches is, in swings a second.
    pub stiffness: f32,
    /// How damped.
    pub damping: f32,
    /// How stiff joints are.
    pub joint_stiffness: f32,
    /// How damped joints are.
    pub joint_damping: f32,
    /// The fastest what overlaps is pushed apart, units a second.
    pub push_apart: f32,
    /// The fastest anything goes.
    pub fastest: f32,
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
            gravity: v2(0.0, -50.0),
            steps_a_second: 720.0,
            stiffness: 120.0,
            damping: 5.0,
            joint_stiffness: 120.0,
            joint_damping: 5.0,
            push_apart: 3.0,
            fastest: 400.0,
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

/// What's gone no farther than this since it was put in lies as it was put:
/// it sleeps after `LIES_AFTER` seconds, not `sleep_after`.
const LIES: f32 = 0.015;
const LIES_AFTER: f32 = 0.09;

/// How far a bit's box is grown, so most steps find no new neighbours.
const ROOM: f32 = 0.1;

/// The fastest a joint's ends are brought back together once they've met.
const JOINT_FASTEST: f32 = 60.0;

/// Farther than this from the middle of the world, a body is brought back.
const FARTHEST: f64 = 1.0e6;

/// Which bits touch: the lesser body's first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Id {
    a: Key,
    b: Key,
    bit_a: u32,
    bit_b: u32,
}

/// Two bits near each other.
#[derive(Debug, Clone, PartialEq)]
struct Near {
    id: Id,
    a: u32,
    b: u32,
    /// As the first sees it.
    touch: Touch,
    /// The push apart and along at each of its points.
    forces: [(f32, f32); 2],
    roll: f32,
    /// Counted as touching.
    holds: bool,
}

/// Bodies asleep together, and what's near them.
#[derive(Debug, Clone, Default, PartialEq)]
struct Group {
    bodies: Vec<u32>,
    near: Vec<Near>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Pair {
    touches: u32,
    told: bool,
}

/// Two bodies that hit each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// The one with the lesser key.
    pub a: Key,
    /// The other.
    pub b: Key,
    /// Which part of each.
    pub parts: (u32, u32),
    /// Where.
    pub at: Place,
    /// The way from the first to the second.
    pub way: V2,
    /// How fast they came together.
    pub speed: f32,
    /// How strong the knock was: how much weight it stopped, times how
    /// fast.
    pub knock: f32,
}

/// What happened in a step.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// The pairs that began to touch.
    pub began: Vec<(Key, Key)>,
    /// The pairs that no longer do.
    pub ended: Vec<(Key, Key)>,
    /// The hardest hit of each pair that came together fast enough to
    /// bounce.
    pub hits: Vec<Hit>,
    /// What fell asleep.
    pub slept: Vec<Key>,
    /// What woke.
    pub woke: Vec<Key>,
    /// The joints that broke, or lost a body they held.
    pub broke: Vec<JointKey>,
    /// What went wrong and was put back where it was, stopped.
    pub lost: Vec<Key>,
}

impl Report {
    fn clear(&mut self) {
        let Self {
            began,
            ended,
            hits,
            slept,
            woke,
            broke,
            lost,
        } = self;
        began.clear();
        ended.clear();
        hits.clear();
        slept.clear();
        woke.clear();
        broke.clear();
        lost.clear();
    }
}

/// How a body is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct State {
    /// Where its own place is.
    pub place: Place,
    /// Where its middle is.
    pub middle: Place,
    /// How it's turned.
    pub turn: Turn,
    /// How fast its middle goes.
    pub moving: V2,
    /// How fast it spins.
    pub spinning: f32,
    /// Awake.
    pub awake: bool,
    /// Its weight.
    pub weight: f32,
    /// How hard it is to turn.
    pub turning: f32,
}

/// Where a body touches another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meeting {
    /// The other.
    pub other: Key,
    /// Which part of its own, and of the other's.
    pub parts: (u32, u32),
    /// Where.
    pub at: Place,
    /// The way out of the other.
    pub out: V2,
    /// How hard the other pushes it, out and along.
    pub push: (f32, f32),
    /// How far apart they are there: under 0 when they overlap.
    pub gap: f32,
}

/// Something going along what it presses on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    /// The one.
    pub a: Key,
    /// The other.
    pub b: Key,
    /// Which part of each.
    pub parts: (u32, u32),
    /// How fast it goes along, in units a second.
    pub speed: f32,
}

/// How much there is, for showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// Bodies in all.
    pub bodies: usize,
    /// Those awake.
    pub awake: usize,
    /// Pairs of bits near each other and thought about.
    pub near: usize,
    /// Groups asleep.
    pub asleep: usize,
    /// Joints.
    pub joints: usize,
}

/// Bodies, and everything about how they move. A copy goes on exactly as
/// the one it was copied from.
#[derive(Debug, Clone, Default)]
pub struct Space {
    pub(crate) settings: Settings,
    pub(crate) slots: Vec<Option<Kept>>,
    free: Vec<u32>,
    pub(crate) names: BTreeMap<Key, u32>,
    pub(crate) still: Tree,
    pub(crate) loose: Tree,
    /// What's thought about each step, in the order of the keys.
    up: BTreeSet<(Key, u32)>,
    near: Vec<Near>,
    in_order: bool,
    /// The pairs there are, the greater first, to find those named before a
    /// body.
    backs: BTreeSet<(Key, Key)>,
    groups: Vec<Option<Group>>,
    free_groups: Vec<u32>,
    pairs: BTreeMap<(Key, Key), Pair>,
    /// Pairs whose touching may have changed since it was last told.
    changed: BTreeSet<(Key, Key)>,
    /// Something in `near` may be of a body that's gone.
    strays: bool,
    /// Groups put to sleep by hand, in order, whose near pairs are still in
    /// `near`.
    unparked: Vec<u32>,
    pub(crate) joints: BTreeMap<JointKey, KeptJoint>,
    /// The joints of each body that has any.
    joints_of: BTreeMap<Key, BTreeSet<JointKey>>,
    /// Those that may hold something that goes by itself: each is looked at to
    /// see whether it went.
    led: BTreeSet<JointKey>,
    /// Those worked out in the last step, some more than once.
    worked: Vec<JointKey>,
    /// Which bodies are joined, and by how many joints that keep them from
    /// meeting.
    joined: BTreeMap<(Key, Key), u32>,
    /// How long the last step's small steps were.
    small: f32,
    woke: Vec<Key>,
    broke: Vec<JointKey>,
    report: Report,
    work: Work,
}

/// Lists filled anew each step, kept so a settled scene makes no new ones.
#[derive(Debug, Clone, Default)]
struct Work {
    active: Vec<u32>,
    quick: Vec<Quick>,
    /// Which of `quick` each slot is.
    index: Vec<u32>,
    /// Near pairs that'll meet something bouncy in this step.
    arrives: Vec<u32>,
    /// Which bodies touch what, for finding joins.
    held: Vec<(u32, u32)>,
    contacts: Vec<Contact>,
    room: Room,
    fours: Vec<Four>,
    /// How many of the contacts, or fours, are being landed on.
    landing: usize,
    joints: Vec<Ready>,
    found: Vec<(Id, u32, u32)>,
    roots: Vec<u32>,
    rest: Vec<f32>,
}

/// The bits touching between the two bodies of `pair`, of `near` in order.
fn nears_between(near: &[Near], pair: (Key, Key)) -> impl Iterator<Item = &Near> {
    let from = near.partition_point(|n| (n.id.a, n.id.b) < pair);
    near[from..]
        .iter()
        .take_while(move |n| (n.id.a, n.id.b) == pair)
        .filter(|n| n.holds)
}

fn pair_of(a: Key, b: Key) -> (Key, Key) {
    if a < b { (a, b) } else { (b, a) }
}

fn holds_of(slot: u32, bit: usize) -> u64 {
    u64::from(slot) << 32 | bit as u64
}

pub(crate) fn slot_and_bit(holds: u64) -> (u32, usize) {
    ((holds >> 32) as u32, (holds & 0xffff_ffff) as usize)
}

impl Space {
    /// An empty space.
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            small: 1.0 / settings.steps_a_second,
            ..Self::default()
        }
    }

    /// The numbers it runs by.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Runs by other numbers from now on; everything wakes if gravity is
    /// another.
    pub fn set_settings(&mut self, settings: Settings) {
        let falls = self.settings.gravity != settings.gravity;
        self.settings = settings;
        if falls {
            let all: Vec<u32> = self.names.values().copied().collect();
            for slot in all {
                self.wake_slot(slot);
            }
        }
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

    /// Every body's key, in order.
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.names.keys().copied()
    }

    /// Puts a body in, made of `parts`, in place of any called the same.
    pub fn put(&mut self, key: Key, body: Body, parts: Vec<Part>) -> Result<(), Unfit> {
        let bits = made_bits(&parts, body.kind == Kind::Falls)?;
        if !body.place.is_finite() || !body.moving.is_finite() || !body.spinning.is_finite() {
            return Err(Unfit::new(
                "A body's place and speed must be ordinary numbers.",
            ));
        }
        self.take_out(key, false);
        self.tidy_near();
        let slot = self.free.pop().unwrap_or(self.slots.len() as u32);
        let mut kept = Kept {
            key,
            at: body.place,
            turn: body.turn.tidied(),
            middle: V2::ZERO,
            moving: body.moving,
            spinning: body.spinning,
            weight: 1.0,
            turning: 0.0,
            ease: V2::ZERO,
            turn_ease: 0.0,
            reach: 0.0,
            thin: 0.0,
            round: false,
            pushed: V2::ZERO,
            twisted: 0.0,
            awake: true,
            rested: 0.0,
            unmoved: true,
            lingers: (body.place, Turn::NONE, 0.0),
            group: None,
            went: V2::ZERO,
            spun: 0.0,
            glides: None,
            passes: Vec::new(),
            stands_on: None,
            stirred: true,
            made: body,
            parts,
            bits,
        };
        kept.weigh();
        kept.lingers = (kept.at, kept.turn, 0.0);
        self.hang(slot, &mut kept);
        if kept.made.kind == Kind::Falls || kept.made.kind == Kind::Walks {
            self.up.insert((key, slot));
        }
        if slot as usize == self.slots.len() {
            self.slots.push(Some(kept));
        } else if let Some(room) = self.slots.get_mut(slot as usize) {
            *room = Some(kept);
        }
        self.names.insert(key, slot);
        self.led
            .extend(self.joints_of.get(&key).into_iter().flatten());
        self.wake_round(slot);
        self.stir_round(slot);
        Ok(())
    }

    /// Its bits' boxes put in the tree.
    fn hang(&mut self, slot: u32, kept: &mut Kept) {
        let boxes: Vec<Bounds> = kept.bits.iter().map(|b| kept.bounds_of(&b.bit)).collect();
        let is_still = kept.made.kind == Kind::Still;
        for (n, (bit, bounds)) in kept.bits.iter_mut().zip(boxes).enumerate() {
            bit.bounds = if is_still {
                bounds.grown(SLOP)
            } else {
                bounds.grown(ROOM)
            };
            let tree = if is_still {
                &mut self.still
            } else {
                &mut self.loose
            };
            bit.leaf = tree.put(bit.bounds, holds_of(slot, n));
        }
    }

    /// Takes the body called `key` out: whether there was one.
    pub fn remove(&mut self, key: Key) -> bool {
        self.take_out(key, true)
    }

    fn take_out(&mut self, key: Key, for_good: bool) -> bool {
        let Some(slot) = self.slot(key) else {
            return false;
        };
        self.wake_slot(slot);
        self.wake_round(slot);
        self.let_go(key);
        let Some(kept) = self.slots.get_mut(slot as usize).and_then(Option::take) else {
            return false;
        };
        for bit in &kept.bits {
            if kept.made.kind == Kind::Still {
                self.still.take(bit.leaf);
            } else {
                self.loose.take(bit.leaf);
            }
        }
        self.names.remove(&key);
        self.up.remove(&(key, slot));
        self.free.push(slot);
        if for_good {
            for joint in self.joints_of.get(&key).cloned().unwrap_or_default() {
                self.take_joint(joint);
                self.broke.push(joint);
            }
        }
        true
    }

    /// Whatever touches the body called `key` no longer does. Its near pairs
    /// go when they're next tidied.
    fn let_go(&mut self, key: Key) {
        self.strays = true;
        for other in self.touching(key) {
            let pair = pair_of(key, other);
            let Some(kept) = self.pairs.get_mut(&pair) else {
                continue;
            };
            kept.touches = 0;
            if kept.told {
                self.changed.insert(pair);
            } else {
                self.changed.remove(&pair);
                self.pairs.remove(&pair);
                self.backs.remove(&(pair.1, pair.0));
            }
        }
    }

    /// Whether both bodies of `n` are still there.
    fn is_whole(&self, n: &Near) -> bool {
        let is = |slot: u32, key: Key| self.kept(slot).is_some_and(|k| k.key == key);
        is(n.a, n.id.a) && is(n.b, n.id.b)
    }

    /// The near pairs of bodies that are gone let go of, and those of what was
    /// put to sleep by hand put with it: all at once, however many there are.
    fn tidy_near(&mut self) {
        if std::mem::take(&mut self.strays) {
            let mut near = std::mem::take(&mut self.near);
            near.retain(|n| self.is_whole(n));
            self.near = near;
        }
        if !self.unparked.is_empty() {
            let groups = std::mem::take(&mut self.unparked);
            self.park_near(&groups, true);
        }
    }

    /// One more or one fewer place two bodies touch.
    fn count(&mut self, id: Id, more: bool) {
        let pair = pair_of(id.a, id.b);
        let kept = self.pairs.entry(pair).or_insert_with(|| {
            self.backs.insert((pair.1, pair.0));
            Pair::default()
        });
        if more {
            kept.touches += 1;
        } else {
            kept.touches = kept.touches.saturating_sub(1);
        }
        if (kept.touches > 0) != kept.told {
            self.changed.insert(pair);
        } else {
            self.changed.remove(&pair);
            if kept.touches == 0 {
                self.pairs.remove(&pair);
                self.backs.remove(&(pair.1, pair.0));
            }
        }
    }

    /// The slots of what falls and is near `area`, in order, put in `found`.
    pub(crate) fn loose_slots(&self, area: &Bounds, found: &mut Vec<u32>) {
        self.loose.near(area, &mut |holds| {
            found.push(slot_and_bit(holds).0);
            true
        });
        found.sort_unstable();
        found.dedup();
    }

    /// What's near `area` and sleeps, woken: what held it there may be gone.
    pub fn wake_near(&mut self, area: &Bounds) {
        self.wake_in(area);
    }

    /// What's within `area` and sleeps, woken.
    fn wake_in(&mut self, area: &Bounds) {
        let mut found: Vec<u32> = Vec::new();
        self.loose_slots(area, &mut found);
        for slot in found {
            self.wake_slot(slot);
        }
    }

    /// What's right round `slot` woken.
    fn wake_round(&mut self, slot: u32) {
        let boxes: Vec<Bounds> = match self.kept(slot) {
            Some(kept) => kept.bits.iter().map(|b| b.bounds).collect(),
            None => return,
        };
        for area in boxes {
            self.wake_in(&area);
        }
    }

    /// Wakes what's in `slot`, and all that sleeps with it.
    fn wake_slot(&mut self, slot: u32) {
        let Some(kept) = self.kept(slot) else {
            return;
        };
        if kept.awake || kept.made.kind != Kind::Falls {
            return;
        }
        let group = kept
            .group
            .and_then(|g| {
                self.free_groups.push(g);
                self.groups.get_mut(g as usize)?.take()
            })
            .unwrap_or_else(|| Group {
                bodies: vec![slot],
                near: Vec::new(),
            });
        for slot in group.bodies {
            let Some(kept) = self.kept_mut(slot) else {
                continue;
            };
            kept.awake = true;
            kept.rested = 0.0;
            kept.group = None;
            kept.stirred = true;
            let key = kept.key;
            self.up.insert((key, slot));
            self.woke.push(key);
        }
        self.near.extend(group.near);
        self.in_order = false;
    }

    /// Wakes the body called `key`.
    pub fn wake(&mut self, key: Key) {
        if let Some(slot) = self.slot(key) {
            self.wake_slot(slot);
            if let Some(kept) = self.kept_mut(slot) {
                kept.rested = 0.0;
            }
        }
    }

    /// Puts the body called `key` to sleep at once, by itself, until
    /// something wakes it.
    pub fn sleep(&mut self, key: Key) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        if let Some(kept) = self.kept_mut(slot)
            && kept.made.kind == Kind::Falls
            && kept.awake
        {
            let group = self.fall_asleep(vec![slot]);
            self.unparked.push(group);
        }
    }

    /// Jumps to `place`, turned `turn`: everything it touched lets go, and
    /// its speed stays.
    pub fn place(&mut self, key: Key, place: Place, turn: Turn) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        if !place.is_finite() {
            return;
        }
        self.tidy_near();
        self.wake_slot(slot);
        self.wake_round(slot);
        for near in self.near.iter_mut().filter(|n| n.a == slot || n.b == slot) {
            near.forces = [(0.0, 0.0); 2];
            near.roll = 0.0;
        }
        if let Some(kept) = self.kept_mut(slot) {
            kept.turn = turn.tidied();
            kept.at = place.moved(kept.turn.turn(kept.middle));
            kept.passes.clear();
            kept.glides = None;
            kept.went = V2::ZERO;
            kept.spun = 0.0;
            kept.rested = 0.0;
        }
        self.rehang(slot, true, V2::ZERO);
        self.wake_round(slot);
    }

    /// A moved body to be at `place`, turned `turn`, once the next step is
    /// done, pushing what's in its way; one asked too far jumps.
    pub fn glide(&mut self, key: Key, place: Place, turn: Turn) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        let jump = self.settings.jump;
        let Some(kept) = self.kept(slot) else {
            return;
        };
        if kept.made.kind != Kind::Moved || !place.is_finite() {
            return;
        }
        let from = kept.place();
        if place.seen_from(from).length() > jump {
            self.place(key, place, turn);
            return;
        }
        if from == place && kept.turn == turn {
            return;
        }
        if let Some(kept) = self.kept_mut(slot) {
            kept.glides = Some((place, turn.tidied()));
        }
        self.up.insert((key, slot));
    }

    /// Stands something that walks at `place`, turned `turn`, going at
    /// `moving`, on the body `on`, whose weight on it whoever stands it gives
    /// it as a push: nothing round it wakes until it presses on it.
    pub fn stand(&mut self, key: Key, place: Place, turn: Turn, moving: V2, on: Option<Key>) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        if let Some(kept) = self.kept_mut(slot)
            && kept.made.kind == Kind::Walks
            && place.is_finite()
            && moving.is_finite()
        {
            kept.turn = turn.tidied();
            kept.at = place.moved(kept.turn.turn(kept.middle));
            kept.moving = moving;
            kept.spinning = 0.0;
            kept.stands_on = on;
            // With room for the step to come, so it's put in the tree once.
            self.rehang(slot, false, moving * (1.0 / 60.0));
        }
    }

    /// The box round a body where it is.
    pub fn bounds(&self, key: Key) -> Option<Bounds> {
        let kept = self.kept(self.slot(key)?)?;
        let mut boxes = kept.bits.iter().map(|b| kept.bounds_of(&b.bit));
        let first = boxes.next()?;
        Some(boxes.fold(first, |all, b| all.with(&b)))
    }

    /// Sets how fast a body goes and spins.
    pub fn set_moving(&mut self, key: Key, moving: V2, spinning: f32) {
        self.change(key, |kept| {
            if moving.is_finite() && spinning.is_finite() {
                kept.moving = moving;
                kept.spinning = spinning;
            }
        });
    }

    /// A knock: `knock` over its weight is how much faster it goes. Landing
    /// at `at` in the world, it may spin; its middle, if nowhere.
    pub fn knock(&mut self, key: Key, knock: V2, at: Option<Place>) {
        self.change(key, |kept| {
            if !knock.is_finite() {
                return;
            }
            kept.moving.x += knock.x * kept.ease.x;
            kept.moving.y += knock.y * kept.ease.y;
            if let Some(at) = at.filter(|at| at.is_finite()) {
                kept.spinning += kept.turn_ease * at.seen_from(kept.at).cross(knock);
            }
        });
    }

    /// Spun faster by `knock` over how hard it is to turn.
    pub fn spin(&mut self, key: Key, knock: f32) {
        self.change(key, |kept| {
            if knock.is_finite() {
                kept.spinning += kept.turn_ease * knock;
            }
        });
    }

    /// Pushed all through the next step, at `at` in the world or at its
    /// middle. A push of nothing, or on something asleep that `wakes` says
    /// not to wake, does nothing.
    pub fn push(&mut self, key: Key, push: V2, at: Option<Place>, wakes: bool) {
        let asleep = self
            .slot(key)
            .and_then(|s| self.kept(s))
            .is_none_or(|k| !k.awake);
        if !push.is_finite() || push == V2::ZERO || (asleep && !wakes) {
            return;
        }
        self.change(key, |kept| {
            kept.pushed += push;
            if let Some(at) = at.filter(|at| at.is_finite()) {
                kept.twisted += at.seen_from(kept.at).cross(push);
            }
        });
    }

    /// Twisted all through the next step.
    pub fn twist(&mut self, key: Key, twist: f32) {
        if twist.is_finite() && twist != 0.0 {
            self.change(key, |kept| kept.twisted += twist);
        }
    }

    /// Pushed and twisted all through the next step by where it is, as wind
    /// and water do: only what's awake, and it's not kept from falling asleep.
    pub fn bear(&mut self, key: Key, push: V2, twist: f32) {
        let kept = self.slot(key).and_then(|slot| self.kept_mut(slot));
        if let Some(kept) = kept.filter(|k| k.awake)
            && push.is_finite()
            && twist.is_finite()
        {
            kept.pushed += push;
            kept.twisted += twist;
        }
    }

    fn change(&mut self, key: Key, change: impl FnOnce(&mut Kept)) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        self.wake_slot(slot);
        if let Some(kept) = self.kept_mut(slot) {
            change(kept);
            kept.rested = 0.0;
        }
    }

    /// Holds a body where it is, or lets it go on just as it was going.
    pub fn hold(&mut self, key: Key, held: bool) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        if self.kept(slot).is_some_and(|k| k.made.held != held) {
            self.tidy_near();
        }
        if let Some(kept) = self.kept_mut(slot)
            && kept.made.held != held
        {
            kept.made.held = held;
            kept.ease_out();
        }
    }

    /// What the body called `key` was last told to be.
    pub fn made(&self, key: Key) -> Option<&Body> {
        self.kept(self.slot(key)?).map(|k| &k.made)
    }

    /// Changes what a body is told to be, but for where it is, how fast it
    /// goes and its kind, waking it and what's round it.
    pub fn remake(&mut self, key: Key, change: impl FnOnce(&mut Body)) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        self.wake_slot(slot);
        if let Some(kept) = self.kept_mut(slot) {
            let was = kept.made.clone();
            change(&mut kept.made);
            kept.made.kind = was.kind;
            if kept.made == was {
                return;
            }
            kept.weigh();
            kept.rested = 0.0;
            // It may meet what it passed through until now.
            kept.stirred = true;
        }
        self.wake_round(slot);
        self.stir_round(slot);
    }

    /// Changes the surfaces of a body's parts, whatever sleeps on it woken.
    pub fn resurface(&mut self, key: Key, change: impl Fn(usize, &mut Part)) {
        let Some(slot) = self.slot(key) else {
            return;
        };
        self.wake_slot(slot);
        if let Some(kept) = self.kept_mut(slot) {
            for (n, part) in kept.parts.iter_mut().enumerate() {
                let shape = part.shape.clone();
                change(n, part);
                part.shape = shape;
            }
            kept.weigh();
        }
        self.wake_round(slot);
    }

    /// Its bits' boxes put right in the tree: all of them grown anew, if
    /// `all`, or those it's left or may as it goes `by_next`.
    fn rehang(&mut self, slot: u32, all: bool, by_next: V2) {
        let Some(kept) = self.slots.get_mut(slot as usize).and_then(Option::as_mut) else {
            return;
        };
        let place = kept.place();
        let (by, turn) = (v2(place.x as f32, place.y as f32), kept.turn);
        let is_still = kept.made.kind == Kind::Still;
        let mut stirred = false;
        for bit in &mut kept.bits {
            let now = bit.bit.bounds(by, turn).swept(by_next);
            if !all && bit.bounds.holds(&now) {
                continue;
            }
            bit.bounds = if is_still {
                now.grown(SLOP)
            } else {
                now.grown(ROOM)
            };
            if is_still {
                self.still.shift(bit.leaf, bit.bounds);
            } else {
                self.loose.shift(bit.leaf, bit.bounds);
            }
            stirred = true;
        }
        kept.stirred |= stirred;
        if stirred && is_still {
            // Nothing that stands still looks for neighbours: they look
            // for it.
            self.stir_round(slot);
        }
    }

    /// What's round `slot` looks for new neighbours.
    fn stir_round(&mut self, slot: u32) {
        let boxes: Vec<Bounds> = match self.kept(slot) {
            Some(kept) => kept.bits.iter().map(|b| b.bounds).collect(),
            None => return,
        };
        let mut found: Vec<u32> = Vec::new();
        for area in boxes {
            self.loose.near(&area, &mut |holds| {
                found.push(slot_and_bit(holds).0);
                true
            });
        }
        found.sort_unstable();
        found.dedup();
        for slot in found {
            if let Some(kept) = self.kept_mut(slot) {
                kept.stirred = true;
            }
        }
    }

    /// How the body called `key` is.
    pub fn state(&self, key: Key) -> Option<State> {
        let kept = self.kept(self.slot(key)?)?;
        Some(State {
            place: kept.place(),
            middle: kept.at,
            turn: kept.turn,
            moving: kept.moving,
            spinning: kept.spinning,
            awake: kept.awake && kept.made.kind == Kind::Falls,
            weight: kept.weight,
            turning: kept.turning,
        })
    }

    /// How fast the place `at` in the world goes, as a part of the body called
    /// `key`.
    pub fn speed_at(&self, key: Key, at: Place) -> Option<V2> {
        let kept = self.kept(self.slot(key)?)?;
        Some(kept.speed_at(at.seen_from(kept.at)))
    }

    /// The keys of what's awake and falls, in order.
    pub fn awake(&self) -> impl Iterator<Item = Key> + '_ {
        self.up
            .iter()
            .filter(|(_, slot)| self.kept(*slot).is_some_and(|k| k.made.kind == Kind::Falls))
            .map(|(key, _)| *key)
    }

    /// The keys of what's awake, falls and isn't held still, in order.
    pub fn falling(&self) -> impl Iterator<Item = Key> + '_ {
        self.up
            .iter()
            .filter(|(_, slot)| {
                self.kept(*slot)
                    .is_some_and(|k| k.made.kind == Kind::Falls && k.is_active())
            })
            .map(|(key, _)| *key)
    }

    /// The keys of all that's thought about each step, in order: what's awake,
    /// what walks, and what's moved by hand and still going.
    pub fn on_the_move(&self) -> impl Iterator<Item = Key> + '_ {
        self.up.iter().map(|(key, _)| *key)
    }

    /// Everything awake that goes along what it presses on, at least as fast
    /// as `least`.
    pub fn sliding(&self, least: f32) -> Vec<Slide> {
        let mut found = Vec::new();
        for near in self.near.iter().filter(|n| n.holds) {
            let (Some(a), Some(b)) = (self.kept(near.a), self.kept(near.b)) else {
                continue;
            };
            let Some(point) = near.touch.points().first() else {
                continue;
            };
            if near.forces.iter().all(|(out, _)| *out <= 0.0) {
                continue;
            }
            let bits = (
                &a.bits[near.id.bit_a as usize],
                &b.bits[near.id.bit_b as usize],
            );
            let way = a.turn.turn(near.touch.way);
            let along = way.left();
            let from_a = a.turn.turn(point.on_a - a.middle) + way * bits.0.bit.radius;
            let from_b = a.at.moved(from_a).seen_from(b.at);
            let goes = |kept: &Kept, from: V2| kept.moving + from.left() * kept.spinning;
            let surface = |kept: &Kept, part: u32| kept.parts[part as usize].surface.along;
            let belt = surface(a, bits.0.part) + surface(b, bits.1.part);
            let speed = ((goes(b, from_b) - goes(a, from_a)).dot(along) + belt).abs();
            if speed >= least {
                found.push(Slide {
                    a: a.key,
                    b: b.key,
                    parts: (bits.0.part, bits.1.part),
                    speed,
                });
            }
        }
        found
    }

    /// Everything the body called `key` touches, where and how hard.
    pub fn meetings(&self, key: Key) -> Vec<Meeting> {
        let mut found = Vec::new();
        let Some(slot) = self.slot(key) else {
            return found;
        };
        let per = 1.0 / self.small;
        for near in self.nears_of(key) {
            let (Some(a), Some(b)) = (self.kept(near.a), self.kept(near.b)) else {
                continue;
            };
            let is_a = near.a == slot;
            let way = a.turn.turn(near.touch.way);
            let parts = (
                a.bits[near.id.bit_a as usize].part,
                b.bits[near.id.bit_b as usize].part,
            );
            let from = a.place();
            let round = |k: &Kept, bit: u32| k.bits[bit as usize].bit.radius;
            let off = (round(a, near.id.bit_a) - round(b, near.id.bit_b)) * 0.5;
            for (p, (out, along)) in near.touch.points().iter().zip(near.forces) {
                found.push(Meeting {
                    other: if is_a { b.key } else { a.key },
                    parts: if is_a { parts } else { (parts.1, parts.0) },
                    at: from.moved(a.turn.turn((p.on_a + p.on_b) * 0.5 + near.touch.way * off)),
                    out: if is_a { -way } else { way },
                    push: (out * per, along * per),
                    gap: p.gap,
                });
            }
        }
        found
    }

    /// Each two bits touching, of the body called `key` and each other, in
    /// order: looked for by who it touches, not among all there are.
    fn nears_of(&self, key: Key) -> Vec<&Near> {
        let mut found = Vec::new();
        for other in self.touching(key) {
            let (a, b) = pair_of(key, other);
            if self.in_order {
                found.extend(nears_between(&self.near, (a, b)));
            } else {
                let theirs = |n: &&Near| (n.id.a, n.id.b) == (a, b) && n.holds;
                found.extend(self.near.iter().filter(theirs));
            }
            let mut groups = [a, b].map(|k| self.kept(self.slot(k)?)?.group);
            if groups[0] == groups[1] {
                groups[1] = None;
            }
            for group in groups.into_iter().flatten() {
                if let Some(Some(group)) = self.groups.get(group as usize) {
                    found.extend(nears_between(&group.near, (a, b)));
                }
            }
        }
        found
    }

    /// Looks at what touches as everything stands, and counts it as told: for
    /// a game going on, whose touches began before it was saved. Each two.
    pub fn recall_touching(&mut self) -> Vec<(Key, Key)> {
        self.tidy_near();
        let mut work = std::mem::take(&mut self.work);
        self.find_near(&mut work);
        self.work = work;
        self.look_closer(1.0e-6);
        self.changed.clear();
        self.pairs.retain(|_, pair| {
            pair.told = pair.touches > 0;
            pair.told
        });
        self.pairs.keys().copied().collect()
    }

    /// Whether the two bodies touch.
    pub fn touch(&self, a: Key, b: Key) -> bool {
        self.pairs
            .get(&pair_of(a, b))
            .is_some_and(|p| p.touches > 0)
    }

    /// What touches the body called `key`, in order.
    pub fn touching(&self, key: Key) -> Vec<Key> {
        let after = self.pairs.range((key, 0)..=(key, Key::MAX));
        let mut found: Vec<Key> = after
            .filter(|(_, p)| p.touches > 0)
            .map(|(k, _)| k.1)
            .collect();
        let before = self.backs.range((key, 0)..=(key, Key::MAX));
        found.extend(before.map(|(_, other)| *other).filter(|other| {
            self.pairs
                .get(&(*other, key))
                .is_some_and(|p| p.touches > 0)
        }));
        found.sort_unstable();
        found
    }

    /// Lets a body drop through the one-way parts it touches from their
    /// solid side: whether there were any.
    pub fn drop_through(&mut self, key: Key) -> bool {
        let Some(slot) = self.slot(key) else {
            return false;
        };
        self.wake_slot(slot);
        let mut passes = Vec::new();
        for near in self.near.iter().filter(|n| !n.touch.is_none()) {
            let (other, bit) = if near.a == slot {
                (near.b, near.id.bit_b)
            } else if near.b == slot {
                (near.a, near.id.bit_a)
            } else {
                continue;
            };
            if let Some(kept) = self.kept(other) {
                let part = kept.bits[bit as usize].part;
                if kept.parts[part as usize].one_way.is_some() {
                    passes.push((kept.key, part));
                }
            }
        }
        let any = !passes.is_empty();
        if let Some(kept) = self.kept_mut(slot) {
            for pass in passes {
                if !kept.passes.contains(&pass) {
                    kept.passes.push(pass);
                }
            }
        }
        any
    }

    /// Joins two bodies, or one to the world, in place of any joint called
    /// the same: whether what it joins is there.
    pub fn put_joint(&mut self, key: JointKey, joint: Joint) -> bool {
        self.take_joint(key);
        // Joined again before the step, it's no longer broken.
        self.broke.retain(|broke| *broke != key);
        let there = self.has(joint.b) && joint.a.is_none_or(|a| self.has(a) && a != joint.b);
        if !there {
            return false;
        }
        for body in [joint.a, Some(joint.b)].into_iter().flatten() {
            self.wake(body);
        }
        if let (Some(a), false) = (joint.a, joint.meet) {
            *self.joined.entry(pair_of(a, joint.b)).or_default() += 1;
            self.part_pair(a, joint.b);
        }
        for body in [joint.a, Some(joint.b)].into_iter().flatten() {
            self.joints_of.entry(body).or_default().insert(key);
        }
        self.led.insert(key);
        let turn = |k: Option<Key>| {
            k.and_then(|k| self.kept(self.slot(k)?))
                .map_or(Turn::NONE, |k| k.turn)
        };
        let turned = turned_now(&joint, turn(joint.a), turn(Some(joint.b)), 0.0);
        self.joints.insert(
            key,
            KeptJoint {
                was: [joint.a, Some(joint.b)].map(|k| self.goes_alone(k?)),
                given: Given::default(),
                turned,
                closing: true,
                now: JointNow {
                    angle: turned,
                    ..JointNow::default()
                },
                made: joint,
            },
        );
        true
    }

    /// Where `key` is, for one nothing pushes: moved by hand, or walking.
    fn goes_alone(&self, key: Key) -> Option<(Place, Turn)> {
        let kept = self.kept(self.slot(key)?)?;
        let alone = matches!(kept.made.kind, Kind::Moved | Kind::Walks);
        alone.then_some((kept.at, kept.turn))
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

    /// Changes what a joint does, keeping how it's joined.
    pub fn change_joint(&mut self, key: JointKey, change: impl FnOnce(&mut Joint)) {
        let Some(joint) = self.joints.get_mut(&key) else {
            return;
        };
        let was = joint.made.clone();
        change(&mut joint.made);
        (joint.made.a, joint.made.b, joint.made.meet) = (was.a, was.b, was.meet);
        if joint.made != was {
            let bodies = [was.a, Some(was.b)];
            for body in bodies.into_iter().flatten() {
                self.wake(body);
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
        let turn = |k: Option<Key>| {
            k.and_then(|k| self.kept(self.slot(k)?))
                .map_or(Turn::NONE, |k| k.turn)
        };
        let (a, b) = (turn(joint.made.a), turn(Some(joint.made.b)));
        let turned = turned_now(&joint.made, a, b, turned);
        if let Some(joint) = self.joints.get_mut(&key) {
            (joint.turned, joint.now.angle) = (turned, turned);
        }
    }

    /// How the joint called `key` is.
    pub fn joint_now(&self, key: JointKey) -> Option<JointNow> {
        self.joints.get(&key).map(|j| j.now)
    }

    /// The joints that weren't asleep in the last step, some of them more than
    /// once.
    pub fn worked_joints(&self) -> &[JointKey] {
        &self.worked
    }

    /// Where the joint's two ends are in the world.
    pub fn joint_ends(&self, key: JointKey) -> Option<(Place, Place)> {
        let joint = &self.joints.get(&key)?.made;
        let on = |body: Key, at: V2| {
            let kept = self.kept(self.slot(body)?)?;
            Some(kept.place().moved(kept.turn.turn(at)))
        };
        let a = match joint.a {
            Some(a) => on(a, v2(joint.at_a.x as f32, joint.at_a.y as f32))?,
            None => joint.at_a,
        };
        Some((a, on(joint.b, joint.at_b)?))
    }

    /// How much there is.
    pub fn counts(&self) -> Counts {
        Counts {
            bodies: self.names.len(),
            awake: self.awake().count(),
            near: self.near.iter().filter(|n| self.is_whole(n)).count(),
            asleep: self.groups.iter().flatten().count(),
            joints: self.joints.len(),
        }
    }

    /// Whether a bit of one and a bit of the other can ever meet.
    fn may_meet(&self, a: &Kept, part_a: u32, b: &Kept, part_b: u32) -> bool {
        if a.key == b.key || (a.made.family != 0 && a.made.family == b.made.family) {
            return false;
        }
        let moved = |k: &Kept| k.made.kind == Kind::Moved;
        let falls = |k: &Kept| matches!(k.made.kind, Kind::Falls | Kind::Walks);
        if !(falls(a) || falls(b) || (moved(a) && moved(b))) {
            return false;
        }
        let layers = |k: &Kept, part: u32| k.parts[part as usize].layers;
        if layers(a, part_a) & layers(b, part_b) == 0 {
            return false;
        }
        if a.made.tags & b.made.never_tags != 0 || b.made.tags & a.made.never_tags != 0 {
            return false;
        }
        !(a.made.never.contains(&b.key)
            || b.made.never.contains(&a.key)
            || (!self.joined.is_empty() && self.joined.contains_key(&pair_of(a.key, b.key))))
    }

    /// Moves everything on by `seconds`, and says what happened. More than a
    /// sixtieth of a second is gone through in parts, so what touches is
    /// looked for often enough.
    pub fn step(&mut self, seconds: f32) -> &Report {
        self.report.clear();
        self.worked.clear();
        if !(seconds > 0.0 && seconds.is_finite()) {
            return &self.report;
        }
        self.tidy_near();
        let parts = within((seconds * 60.0 - 0.01).ceil(), 1.0, 600.0) as u32;
        for part in 0..parts {
            self.step_part(seconds / parts as f32, parts - part);
        }
        let ups: Vec<u32> = self.up.iter().map(|(_, slot)| *slot).collect();
        for slot in ups {
            if let Some(kept) = self.kept_mut(slot) {
                kept.pushed = V2::ZERO;
                kept.twisted = 0.0;
            }
        }
        self.tell();
        &self.report
    }

    /// Moves everything on by `seconds`, with `left` parts of the step to
    /// go, this one counted.
    fn step_part(&mut self, seconds: f32, left: u32) {
        let settings = self.settings;
        let steps = most((settings.steps_a_second * seconds - 0.01).ceil(), 1.0);
        let small = seconds / steps;
        // Pushes kept are for steps as long as the last ones.
        if (small - self.small).abs() > 1.0e-6 * small {
            self.rescale(small / self.small);
            self.small = small;
        }
        let mut work = std::mem::take(&mut self.work);
        self.set_going(seconds, left);
        self.wake_joined();
        self.find_near(&mut work);
        self.look_closer(seconds);
        work.active.clear();
        work.active.extend(self.up.iter().map(|(_, slot)| *slot));
        self.ready(&mut work, small);
        solver::knock(&mut work.quick, &mut work.contacts, self.least_bounce());
        if !settings.one_by_one {
            work.landing = fours::gather(&work.contacts, &work.quick, &work.room, &mut work.fours);
        }
        for _ in 0..steps as u32 {
            self.pull(&mut work, small);
            for joint in &work.joints {
                joint.warm(&mut work.quick);
            }
            if self.settings.one_by_one {
                solver::warm(&mut work.quick, &work.contacts);
            } else {
                fours::warm(&mut work.quick, &work.fours);
            }
            self.pass(&mut work, small, true);
            solver::go(&mut work.quick, small, settings.fastest);
            self.pass(&mut work, small, false);
            if self.settings.one_by_one {
                solver::count(&mut work.contacts);
            } else {
                fours::count(&mut work.fours);
            }
        }
        if !self.settings.one_by_one {
            fours::scatter(&work.fours, &mut work.contacts);
        }
        self.put_back(&mut work, small, seconds, left);
        self.tell_hits(&work);
        self.fall_asleep_where_still(&mut work, seconds);
        self.work = work;
    }

    /// Slower than this, nothing bounces: a little more than what resting
    /// things gain from gravity each tick, so they lie still.
    fn least_bounce(&self) -> f32 {
        most(1.0, self.settings.gravity.length() / 30.0)
    }

    fn rescale(&mut self, by: f32) {
        let parked = self.groups.iter_mut().flatten().flat_map(|g| &mut g.near);
        for near in self.near.iter_mut().chain(parked) {
            for (out, along) in &mut near.forces {
                *out *= by;
                *along *= by;
            }
            near.roll *= by;
        }
        for joint in self.joints.values_mut() {
            let g = &mut joint.given;
            g.point = g.point * by;
            for given in [
                &mut g.turn,
                &mut g.across,
                &mut g.spring,
                &mut g.motor,
                &mut g.low,
                &mut g.high,
            ] {
                *given *= by;
            }
        }
    }

    /// What's moved by hand given the speed that takes it where it's asked
    /// over the `left` parts to go, and every box made to hold where its bit
    /// may get to in the next `seconds`.
    fn set_going(&mut self, seconds: f32, left: u32) {
        let ups: Vec<u32> = self.up.iter().map(|(_, slot)| *slot).collect();
        for slot in ups {
            let gravity = self.settings.gravity;
            let Some(kept) = self.kept_mut(slot) else {
                continue;
            };
            if kept.made.kind == Kind::Falls && kept.made.held {
                continue;
            }
            if kept.made.kind == Kind::Moved {
                let Some((place, turn)) = kept.glides else {
                    continue;
                };
                let to = place.moved(turn.turn(kept.middle));
                let by = turn.seen_from(kept.turn);
                let over = 1.0 / (seconds * left as f32);
                kept.moving = to.seen_from(kept.at) * over;
                kept.spinning = crate::maths::angle_of(by.s, by.c) * over;
            }
            let by = kept.may_go(gravity, seconds);
            self.rehang(slot, false, by);
        }
    }

    /// Pairs of bits newly near each other.
    fn find_near(&mut self, work: &mut Work) {
        work.found.clear();
        let stirred: Vec<u32> = self
            .up
            .iter()
            .map(|(_, slot)| *slot)
            .filter(|slot| self.kept(*slot).is_some_and(|k| k.stirred))
            .collect();
        // Of two that both look round, the lesser finds the other.
        let looks =
            |k: &Kept| k.made.kind == Kind::Walks || (k.made.kind == Kind::Falls && k.awake);
        for slot in &stirred {
            let Some(kept) = self.kept(*slot) else {
                continue;
            };
            for (n, bit) in kept.bits.iter().enumerate() {
                let mut look = |holds: u64| {
                    let (other_slot, other_n) = slot_and_bit(holds);
                    if let Some(other) = self.kept(other_slot)
                        && let Some(other_bit) = other.bits.get(other_n)
                        && !(other.stirred && looks(other) && other.key < kept.key)
                        && self.may_meet(kept, bit.part, other, other_bit.part)
                    {
                        let (n, m) = (n as u32, other_n as u32);
                        work.found.push(if kept.key < other.key {
                            let id = Id {
                                a: kept.key,
                                b: other.key,
                                bit_a: n,
                                bit_b: m,
                            };
                            (id, *slot, other_slot)
                        } else {
                            let id = Id {
                                a: other.key,
                                b: kept.key,
                                bit_a: m,
                                bit_b: n,
                            };
                            (id, other_slot, *slot)
                        });
                    }
                    true
                };
                self.loose.near(&bit.bounds, &mut look);
                if kept.made.kind != Kind::Moved {
                    self.still.near(&bit.bounds, &mut look);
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
            let is_new = self.near[..had].binary_search_by_key(id, |n| n.id).is_err();
            if is_new {
                self.near.push(Near {
                    id: *id,
                    a: *a,
                    b: *b,
                    touch: Touch::NONE,
                    forces: [(0.0, 0.0); 2],
                    roll: 0.0,
                    holds: false,
                });
                self.in_order = false;
            }
        }
        self.put_in_order();
    }

    /// The near pairs in the order of their names, each once, and only
    /// those whose bodies are still who they were.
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
        loop {
            let mut near = std::mem::take(&mut self.near);
            let mut wakes: Vec<u32> = Vec::new();
            near.retain_mut(|n| {
                let keep = self.look_at(n, seconds, &mut wakes);
                if !keep && n.holds {
                    self.count(n.id, false);
                }
                keep
            });
            self.near = near;
            self.let_pass();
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

    /// Where one near pair touches: whether it's still near.
    fn look_at(&mut self, n: &mut Near, seconds: f32, wakes: &mut Vec<u32>) -> bool {
        let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
            return false;
        };
        let (on_a, on_b) = (a.is_active(), b.is_active());
        if !on_a && !on_b {
            return true;
        }
        let (Some(bit_a), Some(bit_b)) = (
            a.bits.get(n.id.bit_a as usize),
            b.bits.get(n.id.bit_b as usize),
        ) else {
            return false;
        };
        if !bit_a.bounds.meets(&bit_b.bounds) || !self.may_meet(a, bit_a.part, b, bit_b.part) {
            return false;
        }
        let (place_a, place_b) = (a.place(), b.place());
        let turn = b.turn.seen_from(a.turn);
        let from = a.turn.back(place_b.seen_from(place_a));
        let seen = bit_b.bit.placed(from, turn);
        let mut now = touch(&bit_a.bit, &seen, MARGIN);
        if now.is_none() {
            // What'll meet within the step touches where it'll meet, so
            // nothing's well in before it's noticed.
            let gravity = self.settings.gravity;
            let by = a
                .turn
                .back(b.may_go(gravity, seconds) - a.may_go(gravity, seconds));
            if by.length_squared() > 0.25 * MARGIN * MARGIN
                && let Some(met) = cast(&bit_a.bit, &seen, by)
            {
                let to_go = by * met.part;
                now = touch(&bit_a.bit, &seen.placed(to_go, Turn::NONE), MARGIN).seen_before(to_go);
            }
        }
        // One-way parts let through whatever came from their other side.
        // Something loose lies on what stands firm, whatever its own parts.
        let one_way = |k: &Kept, bit: &KeptBit, on: &Kept| {
            let lies = k.is_loose() && matches!(on.made.kind, Kind::Still | Kind::Moved);
            k.parts[bit.part as usize].one_way.filter(|_| !lies)
        };
        let (way_a, way_b) = (one_way(a, bit_a, b), one_way(b, bit_b, a));
        let mut passes = None;
        if way_a.is_some() || way_b.is_some() {
            let (platform, on, bit) = if way_a.is_some() {
                (a, b, bit_a)
            } else {
                (b, a, bit_b)
            };
            let which = (platform.key, bit.part);
            if on.passes.contains(&which) {
                now = Touch::NONE;
            } else if !now.is_none() && n.touch.is_none() {
                let up = platform
                    .turn
                    .turn(way_a.or(way_b).unwrap_or(V2::ZERO))
                    .direction()
                    .0;
                let out = a.turn.turn(now.way) * if way_a.is_some() { 1.0 } else { -1.0 };
                let deepest = now
                    .points()
                    .iter()
                    .fold(f32::INFINITY, |d, p| least(d, p.gap));
                // How much nearer it came in the last step.
                let came = (platform.went - on.went).dot(up);
                let speed = (on.moving - platform.moving).dot(up);
                let from_front = deepest + most(came, 0.0) > -2.0 * SLOP;
                // Loose, it lies on what's under it that doesn't come up.
                let lies = platform.is_loose() && out.dot(up) < -0.25;
                let meets = lies && on.moving.dot(up) <= 1.0;
                if !meets && (out.dot(up) < 0.25 || !from_front || speed > 1.0) {
                    passes = Some((if way_a.is_some() { n.b } else { n.a }, which));
                    now = Touch::NONE;
                }
            }
        }
        // Last step's pushes, for the points that are the same ones.
        let mut forces = [(0.0, 0.0); 2];
        let alike = now.way.dot(n.touch.way) > 0.8;
        let mut taken = [false; 2];
        for (force, p) in forces.iter_mut().zip(now.points()) {
            let named = n.touch.points().iter().position(|was| was.name == p.name);
            // Seen from the other's side now, or past a corner: the one that
            // was nearest here.
            let found = named.or_else(|| {
                let near = |was: &Point| (was.on_a - p.on_a).length_squared();
                let all = n.touch.points().iter().enumerate();
                all.filter(|(i, was)| !taken[*i] && alike && near(was) < 0.01)
                    .min_by(|x, y| near(x.1).total_cmp(&near(y.1)))
                    .map(|(i, _)| i)
            });
            if let Some(i) = found {
                taken[i] = true;
                *force = n.forces[i];
            }
        }
        n.forces = forces;
        if now.is_none() {
            n.roll = 0.0;
        }
        let nearest = now
            .points()
            .iter()
            .fold(f32::INFINITY, |d, p| least(d, p.gap));
        if n.holds != (nearest <= if n.holds { MARGIN } else { SLOP }) {
            n.holds = !n.holds;
            let (id, holds) = (n.id, n.holds);
            n.touch = now;
            self.wake_touched(n, wakes);
            self.count(id, holds);
        } else {
            n.touch = now;
            self.wake_touched(n, wakes);
        }
        if let Some((slot, which)) = passes
            && let Some(kept) = self.kept_mut(slot)
        {
            kept.passes.push(which);
        }
        true
    }

    /// What sleeps and is touched by something going wakes.
    fn wake_touched(&self, n: &Near, wakes: &mut Vec<u32>) {
        if n.touch.is_none() {
            return;
        }
        let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
            return;
        };
        for (sleeper, other, slot) in [(a, b, n.a), (b, a, n.b)] {
            let sleeps = sleeper.made.kind == Kind::Falls && !sleeper.awake;
            if !sleeps || !other.is_active() || sleeper.made.held {
                continue;
            }
            // Something walking wakes what it presses on, not what it stands
            // by.
            let gentle = other.made.kind == Kind::Walks && {
                let way = a.turn.turn(n.touch.way) * if slot == n.b { 1.0 } else { -1.0 };
                other.moving.dot(way) < 0.1
            };
            if !gentle {
                wakes.push(slot);
            }
        }
    }

    /// What bodies pass through forgotten once they're clear of it.
    fn let_pass(&mut self) {
        let passing: Vec<u32> = self
            .up
            .iter()
            .map(|(_, slot)| *slot)
            .filter(|slot| self.kept(*slot).is_some_and(|k| !k.passes.is_empty()))
            .collect();
        for slot in passing {
            let Some(kept) = self.kept(slot) else {
                continue;
            };
            let mut passes = kept.passes.clone();
            passes.retain(|(key, part)| {
                let Some(other) = self.slot(*key).and_then(|s| self.kept(s)) else {
                    return false;
                };
                let from = other.place().seen_from(kept.place());
                other.bits.iter().filter(|b| b.part == *part).any(|b| {
                    let seen = b
                        .bit
                        .placed(kept.turn.back(from), other.turn.seen_from(kept.turn));
                    kept.bits.iter().any(|own| {
                        own.bounds.meets(&b.bounds) && apart(&own.bit, &seen).far < MARGIN
                    })
                })
            });
            if let Some(kept) = self.kept_mut(slot) {
                kept.passes = passes;
            }
        }
    }

    /// Touches that are only the join between two things beside each other,
    /// which would trip what goes over it, by their place in `near`.
    fn joins(&self, work: &mut Work) -> BTreeSet<u32> {
        let mut found = BTreeSet::new();
        work.held.clear();
        for (n, near) in self.near.iter().enumerate() {
            if near.touch.is_none() {
                continue;
            }
            // Only what stands firm: loose things side by side shift, and
            // each holds its own.
            for (slot, other) in [(near.a, near.b), (near.b, near.a)] {
                let loose = |slot| self.kept(slot).is_some_and(Kept::is_loose);
                if loose(slot) && !loose(other) {
                    work.held.push((slot, n as u32));
                }
            }
        }
        work.held.sort_unstable();
        for all in work.held.chunk_by(|a, b| a.0 == b.0) {
            if all.len() < 2 {
                continue;
            }
            for (slot, n) in all {
                let far = |n: u32| {
                    let points = self.near.get(n as usize).map(|n| n.touch);
                    points.map_or(0.0, |t| {
                        t.points()
                            .iter()
                            .fold(f32::INFINITY, |d, p| least(d, p.gap))
                    })
                };
                // Of two that are each other's, the nearer stays.
                let is_join = all.iter().any(|(_, m)| {
                    n != m
                        && self.is_join(*slot, *n, *m)
                        && ((far(*n), *n) > (far(*m), *m) || !self.is_join(*slot, *m, *n))
                });
                if is_join {
                    found.insert(*n);
                }
            }
        }
        found
    }

    /// Whether the body in `slot` touches, at the pair `n`, only the end of
    /// something level with what it's held by at the pair `m`.
    fn is_join(&self, slot: u32, n: u32, m: u32) -> bool {
        let (Some(end), Some(floor)) = (self.near.get(n as usize), self.near.get(m as usize))
        else {
            return false;
        };
        // The way out of what's touched, and the pair's first body's place.
        let out = |near: &Near| {
            let a = self.kept(near.a)?;
            let way = a.turn.turn(near.touch.way);
            Some((if near.a == slot { -way } else { way }, a))
        };
        let (Some((end_out, end_a)), Some((up, floor_a))) = (out(end), out(floor)) else {
            return false;
        };
        if end_out.dot(up) > 0.999_99 || end_out.dot(up) < -0.5 {
            return false;
        }
        let Some(on) = floor.touch.points().first() else {
            return false;
        };
        let level = floor_a.place().moved(floor_a.turn.turn(on.on_a));
        let is_level = |at: Place| at.seen_from(level).dot(up) < 3.0 * SLOP;
        let place = end_a.place();
        if !end.touch.points().iter().all(|p| {
            let at = place.moved(end_a.turn.turn(p.on_a));
            p.gap > -4.0 * SLOP && is_level(at) && at.seen_from(level).dot(up) > -4.0 * SLOP
        }) {
            return false;
        }
        // Nothing of what it's the end of is higher than the floor.
        let (other, bit) = if end.a == slot {
            (end.b, end.id.bit_b)
        } else {
            (end.a, end.id.bit_a)
        };
        self.kept(other).is_some_and(|k| {
            let place = k.place();
            let bit = &k.bits[bit as usize].bit;
            bit.radius <= SLOP
                && bit
                    .corners()
                    .iter()
                    .all(|p| is_level(place.moved(k.turn.turn(*p))))
        })
    }

    /// Everything the small steps need, laid out for them.
    fn ready(&mut self, work: &mut Work, small: f32) {
        let joins = self.joins(work);
        work.arrives.clear();
        let settings = self.settings;
        work.index.clear();
        work.index.resize(self.slots.len(), 0);
        work.quick.clear();
        work.quick.push(Quick::default());
        for slot in &work.active {
            let Some(kept) = self.kept(*slot).filter(|k| k.is_active()) else {
                continue;
            };
            work.index[*slot as usize] = work.quick.len() as u32;
            work.quick.push(Quick {
                v: kept.moving,
                w: kept.spinning,
                went: V2::ZERO,
                turned: Turn::NONE,
                spun: 0.0,
                ease: kept.ease,
                turn_ease: kept.turn_ease,
            });
        }
        let hertz = least(settings.stiffness, 0.25 / small);
        let soft = Soft::new(hertz, settings.damping, small);
        let firm = Soft::new(2.0 * hertz, settings.damping, small);
        work.contacts.clear();
        for (from, n) in self.near.iter().enumerate() {
            if n.touch.is_none() || joins.contains(&(from as u32)) {
                continue;
            }
            let (Some(a), Some(b)) = (self.kept(n.a), self.kept(n.b)) else {
                continue;
            };
            if !(a.is_loose() && a.is_active() || b.is_loose() && b.is_active()) {
                continue;
            }
            if a.stands_on == Some(b.key) || b.stands_on == Some(a.key) {
                continue;
            }
            let (ia, ib) = (work.index[n.a as usize], work.index[n.b as usize]);
            let (qa, qb) = (work.quick[ia as usize], work.quick[ib as usize]);
            let (Some(bit_a), Some(bit_b)) = (
                a.bits.get(n.id.bit_a as usize),
                b.bits.get(n.id.bit_b as usize),
            ) else {
                continue;
            };
            let (sa, sb) = (
                a.parts[bit_a.part as usize].surface,
                b.parts[bit_b.part as usize].surface,
            );
            let (grip, bounce) = match (sa.wins, sb.wins) {
                (true, false) => (sa.grip, sa.bounce),
                (false, true) => (sb.grip, sb.bounce),
                _ => (
                    (most(sa.grip, 0.0) * most(sb.grip, 0.0)).sqrt(),
                    most(sa.bounce, sb.bounce),
                ),
            };
            let way = a.turn.turn(n.touch.way);
            let along = way.left();
            let is_stiff = |q: &Quick| q.ease == V2::ZERO && q.turn_ease == 0.0;
            let mut contact = Contact {
                a: ia,
                b: ib,
                from: from as u32,
                count: n.touch.points().len() as u32,
                way,
                soft: if is_stiff(&qa) || is_stiff(&qb) {
                    firm
                } else {
                    soft
                },
                grip,
                bounce: within(bounce, 0.0, 1.0),
                belt: sa.along + sb.along,
                rolls: 0.0,
                roll_ease: 0.0,
                roll: n.roll,
                points: [Held::default(); 2],
                lands: false,
            };
            let round = if contact.count == 1 {
                most(bit_a.bit.radius, bit_b.bit.radius)
            } else {
                0.0
            };
            let rolls = most(sa.rolls, sb.rolls);
            let turns = qa.turn_ease + qb.turn_ease;
            if rolls > 0.0 && round > 0.0 && turns > 0.0 {
                contact.rolls = rolls * round;
                contact.roll_ease = 1.0 / turns;
            } else {
                contact.roll = 0.0;
            }
            // Something locked gives a hair's breadth along a way that's a
            // hair off: that's no giving at all.
            let gives = |q: &Quick| most(q.ease.x, q.ease.y) + q.turn_ease;
            let least_gives = (gives(&qa) + gives(&qb)) * 1.0e-6;
            let between = b.at.seen_from(a.at);
            for ((held, p), force) in contact
                .points
                .iter_mut()
                .zip(n.touch.points())
                .zip(n.forces)
            {
                let core_a = a.turn.turn(p.on_a - a.middle);
                let core_b = a.turn.turn(p.on_b - a.middle) - between;
                // Halfway between the two surfaces.
                let edge_a = core_a + way * bit_a.bit.radius;
                let edge_b = core_b - way * bit_b.bit.radius;
                let middle = (edge_a + edge_b + between) * 0.5;
                let (ra, rb) = (middle, middle - between);
                let over = |gives: f32| {
                    if gives > least_gives {
                        1.0 / gives
                    } else {
                        0.0
                    }
                };
                *held = Held {
                    ra,
                    rb,
                    core_a,
                    core_b,
                    gap: p.gap,
                    normal_ease: over(qa.gives(way, ra) + qb.gives(way, rb)),
                    along_ease: over(qa.gives(along, ra) + qb.gives(along, rb)),
                    normal: force.0,
                    along: force.1,
                    greatest: 0.0,
                    total: 0.0,
                    came: (qb.at(rb) - qa.at(ra)).dot(way),
                };
            }
            // Neither can give: they press on each other as they did.
            let points = &contact.points[..contact.count as usize];
            if points.iter().all(|p| p.normal_ease == 0.0) {
                continue;
            }
            // What's bounced off is come to first, and bounced off next step.
            let least_bounce = self.least_bounce();
            let comes = contact.points[..contact.count as usize]
                .iter()
                .any(|p| p.came < -least_bounce);
            let nearest = n
                .touch
                .points()
                .iter()
                .fold(f32::INFINITY, |d, p| least(d, p.gap));
            if contact.bounce > 0.0 && comes && nearest > SLOP {
                work.arrives.push(from as u32);
                continue;
            }
            contact.lands = comes && n.forces.iter().all(|f| f.0 == 0.0);
            work.contacts.push(contact);
        }
        work.landing = solver::coloured(&mut work.contacts, &work.quick, &mut work.room);
        self.ready_joints(work, small);
    }

    fn ready_joints(&self, work: &mut Work, small: f32) {
        let settings = self.settings;
        work.joints.clear();
        if self.joints.is_empty() {
            return;
        }
        // Those of what's awake, in order: by what's awake, if that's fewer.
        let mut up: Vec<(&JointKey, &KeptJoint)> = Vec::new();
        if work.active.len() < self.joints.len() {
            let keys = work.active.iter().filter_map(|s| Some(self.kept(*s)?.key));
            let mut joints: Vec<JointKey> = keys
                .filter_map(|key| self.joints_of.get(&key))
                .flatten()
                .copied()
                .collect();
            joints.sort_unstable();
            joints.dedup();
            up.extend(joints.iter().filter_map(|k| self.joints.get_key_value(k)));
        } else {
            up.extend(&self.joints);
        }
        for (key, joint) in up {
            let made = &joint.made;
            let Some(b) = self.slot(made.b) else {
                continue;
            };
            let a = made.a.and_then(|a| self.slot(a));
            if made.a.is_some() && a.is_none() {
                continue;
            }
            let ia = a.map_or(0, |a| work.index[a as usize]);
            let ib = work.index[b as usize];
            if ia == ib {
                continue;
            }
            let Some(kept_b) = self.kept(b) else {
                continue;
            };
            let (at_a, turn_a, ra) = match a.and_then(|a| self.kept(a)) {
                Some(kept) => {
                    let end = v2(made.at_a.x as f32, made.at_a.y as f32);
                    (kept.at, kept.turn, kept.turn.turn(end - kept.middle))
                }
                None => (made.at_a, Turn::NONE, V2::ZERO),
            };
            let hertz = least(settings.joint_stiffness, 0.25 / small);
            let way = match made.hold {
                crate::joints::Hold::Slide { way, .. } | crate::joints::Hold::Wheel { way, .. } => {
                    turn_a.turn(way.direction().0)
                }
                _ => V2::ZERO,
            };
            work.joints.push(Ready {
                key: *key,
                a: ia,
                b: ib,
                ra,
                rb: kept_b.turn.turn(made.at_b - kept_b.middle),
                between: kept_b.at.seen_from(at_a),
                way,
                turned: turned_now(made, turn_a, kept_b.turn, joint.turned),
                hold: made.hold,
                soft: Soft::new(hertz, settings.joint_damping, small),
                given: joint.given,
                fastest: if joint.closing {
                    settings.push_apart
                } else {
                    JOINT_FASTEST
                },
                walks: [a, Some(b)].map(|k| {
                    let kept = k.and_then(|k| self.kept(k));
                    kept.is_some_and(|k| k.made.kind == Kind::Walks)
                }),
            });
        }
    }

    /// Gravity, steady pushes and slowing down, for one small step.
    fn pull(&self, work: &mut Work, small: f32) {
        let gravity = self.settings.gravity;
        for slot in &work.active {
            let index = work.index[*slot as usize] as usize;
            let Some(kept) = self.kept(*slot).filter(|k| index > 0 && k.is_loose()) else {
                continue;
            };
            let q = &mut work.quick[index];
            let made = &kept.made;
            let push = kept.pushed + made.push;
            if made.kind == Kind::Falls {
                let share = small * made.gravity;
                q.v.x += if q.ease.x > 0.0 {
                    gravity.x * share
                } else {
                    0.0
                };
                q.v.y += if q.ease.y > 0.0 {
                    gravity.y * share
                } else {
                    0.0
                };
            }
            q.v.x += small * push.x * q.ease.x;
            q.v.y += small * push.y * q.ease.y;
            q.w += small * (kept.twisted + made.twist) * q.turn_ease;
            if made.slows > 0.0 {
                q.v = q.v * (1.0 / (1.0 + small * made.slows));
            }
            if made.drag > 0.0 {
                let slower = |speed: f32, by: f32| {
                    if speed > by {
                        (speed - by) / speed
                    } else {
                        0.0
                    }
                };
                let by = made.drag * small;
                q.v = q.v * slower(q.v.length(), by);
                q.w *= slower(q.w.abs() * kept.reach, 1.5 * by);
            }
            if made.spin_slows > 0.0 {
                q.w *= 1.0 / (1.0 + small * made.spin_slows);
            }
        }
    }

    fn pass(&self, work: &mut Work, small: f32, apart: bool) {
        for joint in &mut work.joints {
            joint.solve(&mut work.quick, small, apart);
        }
        let fastest = self.settings.push_apart;
        let (quick, per_step) = (&mut work.quick, 1.0 / small);
        if self.settings.one_by_one {
            for _ in 0..if work.landing > 0 { solver::MORE } else { 0 } {
                let landing = &mut work.contacts[..work.landing];
                solver::solve(quick, landing, per_step, apart, fastest);
            }
            solver::solve(quick, &mut work.contacts, per_step, apart, fastest);
        } else {
            for _ in 0..if work.landing > 0 { solver::MORE } else { 0 } {
                let landing = &mut work.fours[..work.landing];
                fours::solve(quick, landing, per_step, apart, fastest);
            }
            fours::solve(quick, &mut work.fours, per_step, apart, fastest);
        }
    }

    /// Where everything went, taken from the small steps.
    fn put_back(&mut self, work: &mut Work, small: f32, seconds: f32, left: u32) {
        for contact in &work.contacts {
            let Some(near) = self.near.get_mut(contact.from as usize) else {
                continue;
            };
            let mut pressed = false;
            for (force, p) in near.forces.iter_mut().zip(&contact.points) {
                *force = (p.normal, p.along);
                pressed |= p.greatest > 0.0;
            }
            near.roll = contact.roll;
            if pressed && !near.holds {
                near.holds = true;
                let id = near.id;
                self.count(id, true);
            }
        }
        let mut broke: Vec<JointKey> = Vec::new();
        self.worked.extend(work.joints.iter().map(|j| j.key));
        for ready in &work.joints {
            let now = ready.now(&work.quick, small);
            if let Some(joint) = self.joints.get_mut(&ready.key) {
                joint.given = ready.given;
                joint.turned = now.angle;
                joint.now = now;
                joint.closing &= now.off > 0.02;
                let over = |most: Option<f32>, is: f32| most.is_some_and(|m| is > m);
                if over(joint.made.breaks_at, now.pull)
                    || over(joint.made.breaks_twisted, now.twist)
                {
                    broke.push(ready.key);
                }
            }
        }
        for slot in &work.active {
            let index = work.index[*slot as usize] as usize;
            let Some(q) = work.quick.get(index).copied().filter(|_| index > 0) else {
                continue;
            };
            let Some(kept) = self.kept_mut(*slot) else {
                continue;
            };
            let to = kept.at.moved(q.went);
            let is_well = to.is_finite()
                && to.x.abs() < FARTHEST
                && to.y.abs() < FARTHEST
                && q.v.is_finite()
                && q.w.is_finite();
            if !is_well {
                (kept.moving, kept.spinning) = (V2::ZERO, 0.0);
                (kept.went, kept.spun) = (V2::ZERO, 0.0);
                let key = kept.key;
                self.report.lost.push(key);
                continue;
            }
            if kept.made.kind == Kind::Moved {
                if let Some((place, turn)) = kept.glides {
                    (kept.went, kept.spun) = (q.went, q.spun);
                    if left > 1 {
                        kept.at = to;
                        kept.turn = kept.turn.turned(q.spun);
                    } else {
                        kept.turn = turn;
                        kept.at = place.moved(turn.turn(kept.middle));
                    }
                }
                continue;
            }
            (kept.moving, kept.spinning) = (q.v, q.w);
            (kept.went, kept.spun) = (q.went, q.spun);
        }
        // The fast ones are looked at before any has moved.
        let mut short: Vec<(u32, f32)> = Vec::new();
        for slot in &work.active {
            if let Some(kept) = self.kept(*slot)
                && kept.made.kind == Kind::Falls
                && kept.is_active()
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
                kept.spun *= part;
                // It fell for only that part of the time.
                let late = gravity * (kept.made.gravity * seconds * (1.0 - part));
                kept.moving.x -= if kept.ease.x > 0.0 { late.x } else { 0.0 };
                kept.moving.y -= if kept.ease.y > 0.0 { late.y } else { 0.0 };
            }
        }
        for slot in work.active.clone() {
            let index = work.index[slot as usize] as usize;
            let Some(kept) = self.kept_mut(slot) else {
                continue;
            };
            if index == 0 {
                continue;
            }
            if kept.made.kind != Kind::Moved {
                kept.at = kept.at.moved(kept.went);
                kept.turn = kept.turn.turned(kept.spun);
            }
            self.rehang(slot, false, V2::ZERO);
        }
        self.settle_moved(&work.active, left);
        for joint in broke {
            self.take_joint(joint);
            self.broke.push(joint);
        }
    }

    /// What comes to something bouncy stops there for the rest of the step,
    /// its speed kept, and bounces in the next.
    fn stop_at_bouncy(&self, work: &Work, short: &mut Vec<(u32, f32)>) {
        for from in &work.arrives {
            let Some(near) = self.near.get(*from as usize) else {
                continue;
            };
            let (Some(a), Some(b)) = (self.kept(near.a), self.kept(near.b)) else {
                continue;
            };
            let (bit_a, bit_b) = (
                &a.bits[near.id.bit_a as usize].bit,
                &b.bits[near.id.bit_b as usize].bit,
            );
            // What's moved by hand is already where it's going.
            let gone = |k: &Kept| {
                if k.made.kind == Kind::Moved {
                    k.went
                } else {
                    V2::ZERO
                }
            };
            let went = |k: &Kept| if k.is_active() { k.went } else { V2::ZERO };
            let between = b.place().seen_from(a.place()) - gone(b) + gone(a);
            let seen = bit_b.placed(a.turn.back(between), b.turn.seen_from(a.turn));
            if let Some(met) = cast(bit_a, &seen, a.turn.back(went(b) - went(a))) {
                for (slot, kept) in [(near.a, a), (near.b, b)] {
                    if kept.is_loose() && kept.is_active() {
                        short.push((slot, met.part));
                    }
                }
            }
        }
    }

    /// What's moved by hand stops, unless it's asked on again.
    fn settle_moved(&mut self, active: &[u32], left: u32) {
        if left > 1 {
            return;
        }
        for slot in active {
            let Some(kept) = self.kept_mut(*slot) else {
                continue;
            };
            if kept.made.kind != Kind::Moved {
                continue;
            }
            if kept.glides.take().is_none() {
                (kept.moving, kept.spinning) = (V2::ZERO, 0.0);
                (kept.went, kept.spun) = (V2::ZERO, 0.0);
                let key = kept.key;
                self.up.remove(&(key, *slot));
            }
        }
    }

    /// How much of its way a fast body goes before it meets something it
    /// would have skipped past: nothing if it wouldn't have.
    fn meets_on_the_way(&self, kept: &Kept) -> Option<f32> {
        let far = kept.went.length()
            + if kept.round {
                0.0
            } else {
                kept.spun.abs() * kept.reach
            };
        if far <= 0.5 * kept.thin {
            return None;
        }
        let mut first = 1.0;
        for own in &kept.bits {
            let area = kept
                .bounds_of(&own.bit)
                .swept(kept.went)
                .grown(if kept.round {
                    SLOP
                } else {
                    kept.spun.abs() * kept.reach + SLOP
                });
            let mut look = |holds: u64| {
                let (slot, n) = slot_and_bit(holds);
                let Some(other) = self.kept(slot) else {
                    return true;
                };
                let Some(bit) = other.bits.get(n) else {
                    return true;
                };
                let is_wall = match other.made.kind {
                    Kind::Still | Kind::Moved => true,
                    Kind::Falls => other.made.held || (kept.made.fast && !other.made.fast),
                    Kind::Walks => kept.made.fast,
                };
                // One solid only from above is met only on the way down.
                let up = other.parts[bit.part as usize].one_way;
                let rises =
                    up.is_some_and(|up| (kept.went - other.went).dot(other.turn.turn(up)) >= 0.0);
                if is_wall
                    && !rises
                    && self.may_meet(kept, own.part, other, bit.part)
                    && !kept.passes.contains(&(other.key, bit.part))
                    && let Some(part) = skips(kept, &own.bit, other, &bit.bit)
                    && part < first
                {
                    first = part;
                }
                true
            };
            self.still.near(&area, &mut look);
            self.loose.near(&area, &mut look);
        }
        (first < 1.0).then_some(first)
    }

    /// The hits hard enough to tell of, the hardest of each pair.
    fn tell_hits(&mut self, work: &Work) {
        let least = self.least_bounce();
        let mut hits: BTreeMap<(Key, Key), Hit> = BTreeMap::new();
        for c in &work.contacts {
            let Some(near) = self.near.get(c.from as usize) else {
                continue;
            };
            let points = &c.points[..c.count as usize];
            let mut worst: Option<&Held> = None;
            let mut knock = 0.0;
            for p in points {
                knock += p.total;
                if p.greatest > 0.0 && p.came < -least && worst.is_none_or(|w| p.came < w.came) {
                    worst = Some(p);
                }
            }
            let Some(p) = worst else {
                continue;
            };
            let (Some(a), Some(b)) = (self.kept(near.a), self.kept(near.b)) else {
                continue;
            };
            let hit = Hit {
                a: a.key,
                b: b.key,
                parts: (
                    a.bits[near.id.bit_a as usize].part,
                    b.bits[near.id.bit_b as usize].part,
                ),
                at: a.at.moved(p.ra),
                way: c.way,
                speed: -p.came,
                knock,
            };
            let kept = hits.entry((a.key, b.key)).or_insert(hit);
            let whole = if *kept == hit {
                knock
            } else {
                kept.knock + knock
            };
            if hit.speed > kept.speed {
                *kept = hit;
            }
            kept.knock = whole;
        }
        self.report.hits.extend(hits.into_values());
    }

    /// Groups of touching bodies, each asleep once all of it's been still
    /// long enough.
    fn fall_asleep_where_still(&mut self, work: &mut Work, seconds: f32) {
        let settings = self.settings;
        let count = work.active.len();
        work.roots.clear();
        work.roots.extend(0..count as u32);
        work.rest.clear();
        let mut place: Vec<u32> = std::mem::take(&mut work.index);
        place.clear();
        place.resize(self.slots.len(), u32::MAX);
        for (n, slot) in work.active.iter().enumerate() {
            let rested = match self.kept_mut(*slot) {
                Some(kept) if kept.made.kind == Kind::Falls && kept.is_active() => {
                    let speed = most(kept.moving.length(), kept.spinning.abs() * kept.reach);
                    if kept.made.sleeps && speed < settings.still {
                        kept.rested += seconds;
                    } else {
                        kept.rested = 0.0;
                    }
                    let (at, turn, long) = kept.lingers;
                    // A level opens with most things lying where they were left.
                    let went = kept.at.seen_from(at).length();
                    kept.unmoved &= went < LIES;
                    if kept.unmoved && kept.rested > LIES_AFTER && speed < 0.2 * settings.still {
                        kept.rested = most(kept.rested, settings.sleep_after);
                    }
                    // Something shivering on the spot is as good as still.
                    let turned = kept.turn.seen_from(turn).s.abs() * kept.reach;
                    if kept.at.seen_from(at).length() + turned > LINGER
                        || speed > 10.0 * settings.still
                    {
                        kept.lingers = (kept.at, kept.turn, 0.0);
                    } else {
                        kept.lingers.2 = long + seconds;
                        if kept.made.sleeps && long > 4.0 * settings.sleep_after {
                            kept.rested = most(kept.rested, settings.sleep_after);
                        }
                    }
                    place[*slot as usize] = n as u32;
                    kept.rested
                }
                _ => f32::INFINITY,
            };
            work.rest.push(rested);
        }
        if !work
            .rest
            .iter()
            .any(|r| *r >= settings.sleep_after && r.is_finite())
        {
            work.index = place;
            return;
        }
        fn root(roots: &mut [u32], mut n: u32) -> u32 {
            while roots[n as usize] != n {
                roots[n as usize] = roots[roots[n as usize] as usize];
                n = roots[n as usize];
            }
            n
        }
        let mut join = |a: u32, b: u32| {
            if a == u32::MAX || b == u32::MAX {
                return;
            }
            let (a, b) = (root(&mut work.roots, a), root(&mut work.roots, b));
            if a < b {
                work.roots[b as usize] = a;
            } else {
                work.roots[a as usize] = b;
            }
        };
        for near in self.near.iter().filter(|n| !n.touch.is_none()) {
            join(place[near.a as usize], place[near.b as usize]);
        }
        for ready in &work.joints {
            let Some(joint) = self.joints.get(&ready.key) else {
                continue;
            };
            let of = |k: Option<Key>| {
                k.and_then(|k| self.slot(k))
                    .map_or(u32::MAX, |s| place[s as usize])
            };
            join(of(joint.made.a), of(Some(joint.made.b)));
        }
        // What stands on, or is joined to, something moved by hand stays
        // awake while that's going.
        let mut rest = std::mem::take(&mut work.rest);
        for near in self.near.iter().filter(|n| !n.touch.is_none()) {
            for (own, other) in [(near.a, near.b), (near.b, near.a)] {
                let at = place[own as usize];
                let goes = self
                    .kept(other)
                    .is_some_and(|k| k.made.kind == Kind::Moved && k.moving != V2::ZERO);
                if at != u32::MAX && goes {
                    rest[at as usize] = 0.0;
                }
            }
        }
        for n in 0..count as u32 {
            let top = root(&mut work.roots, n) as usize;
            rest[top] = least(rest[top], rest[n as usize]);
        }
        let mut sleeping: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (n, slot) in work.active.iter().enumerate() {
            let top = root(&mut work.roots, n as u32);
            if place[*slot as usize] != u32::MAX && rest[top as usize] >= settings.sleep_after {
                sleeping.entry(top).or_default().push(*slot);
            }
        }
        work.rest = rest;
        work.index = place;
        let groups: Vec<u32> = sleeping
            .into_values()
            .map(|bodies| self.fall_asleep(bodies))
            .collect();
        self.park_near(&groups, false);
    }

    /// `bodies` put to sleep as one group.
    fn fall_asleep(&mut self, bodies: Vec<u32>) -> u32 {
        let group = self.free_groups.pop().unwrap_or(self.groups.len() as u32);
        for slot in &bodies {
            if let Some(kept) = self.kept_mut(*slot) {
                kept.awake = false;
                kept.group = Some(group);
                (kept.moving, kept.spinning) = (V2::ZERO, 0.0);
                (kept.went, kept.spun) = (V2::ZERO, 0.0);
                let key = kept.key;
                self.up.remove(&(key, *slot));
                self.report.slept.push(key);
            }
        }
        let made = Group {
            bodies,
            near: Vec::new(),
        };
        if group as usize == self.groups.len() {
            self.groups.push(Some(made));
        } else if let Some(room) = self.groups.get_mut(group as usize) {
            *room = Some(made);
        }
        group
    }

    /// What's near those in `groups`, just asleep, and as still goes with
    /// them: what's near two of them with the later, if they slept `in_turn`.
    fn park_near(&mut self, groups: &[u32], in_turn: bool) {
        if groups.is_empty() {
            return;
        }
        let when = groups.iter().enumerate();
        let new: BTreeMap<u32, usize> = when
            .map(|(n, group)| (*group, if in_turn { n } else { 0 }))
            .collect();
        self.put_in_order();
        let mut near = std::mem::take(&mut self.near);
        let mut parked: BTreeMap<u32, Vec<Near>> = BTreeMap::new();
        let group_of = |slot: u32| {
            let kept = self.kept(slot).filter(|k| !k.awake)?;
            let group = kept.group?;
            Some((*new.get(&group)?, group))
        };
        // Held still counts as up: let go, it goes on touching what it did.
        let is_up = |slot: u32| {
            self.kept(slot)
                .is_some_and(|k| k.is_active() || (k.awake && k.made.kind == Kind::Falls))
        };
        near.retain(|n| {
            let group = match (group_of(n.a), group_of(n.b)) {
                (Some(a), Some(b)) if b.0 > a.0 => b.1,
                (Some((_, group)), _) | (None, Some((_, group))) => group,
                (None, None) => return true,
            };
            if is_up(n.a) || is_up(n.b) {
                return true;
            }
            parked.entry(group).or_default().push(n.clone());
            false
        });
        self.near = near;
        for (group, near) in parked {
            if let Some(Some(room)) = self.groups.get_mut(group as usize) {
                room.near = near;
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
                self.backs.remove(&(pair.1, pair.0));
            }
        }
        // Asleep again within the step isn't waking.
        let slept: BTreeSet<Key> = self.report.slept.iter().copied().collect();
        let mut woke = std::mem::take(&mut self.woke);
        woke.sort_unstable();
        woke.dedup();
        woke.retain(|k| !slept.contains(k));
        self.report.woke = woke;
        self.report.broke.append(&mut self.broke);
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
            let Some(kept) = self.kept(*slot) else {
                continue;
            };
            if kept.made.kind == Kind::Still {
                continue;
            }
            add(*key);
            add((kept.at.x + 0.0).to_bits());
            add((kept.at.y + 0.0).to_bits());
            for v in [
                kept.turn.c,
                kept.turn.s,
                kept.moving.x,
                kept.moving.y,
                kept.spinning,
                kept.rested,
            ] {
                add(small(v));
            }
            add(u64::from(kept.awake));
        }
        let near = self.near.iter().filter(|n| !n.touch.is_none());
        for near in near.filter(|n| self.is_whole(n)) {
            add(near.id.a ^ near.id.b.rotate_left(32));
            for (out, along) in near.forces {
                add(small(out));
                add(small(along));
            }
        }
        for joint in self.joints.values() {
            let g = &joint.given;
            for v in [
                g.point.x, g.point.y, g.turn, g.across, g.spring, g.motor, g.low, g.high,
            ] {
                add(small(v));
            }
        }
        all
    }
}

/// The parts' bits, each knowing whose it is.
fn made_bits(parts: &[Part], falls: bool) -> Result<Vec<KeptBit>, Unfit> {
    let mut all = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        all.extend(bits_of(part, falls)?.into_iter().map(|bit| KeptBit {
            bit,
            part: n as u32,
            leaf: 0,
            bounds: Bounds::new(V2::ZERO, V2::ZERO),
        }));
    }
    Ok(all)
}

/// How much of its way `own`, of the body `kept`, goes before it meets
/// `bit` of `other`, if its middle would go past it.
fn skips(kept: &Kept, own: &Bit, other: &Kept, bit: &Bit) -> Option<f32> {
    // All seen from where the body's middle starts, and the other one
    // standing still.
    let mut wall = bit.placed(other.place().seen_from(kept.at), other.turn);
    let moved = other.made.kind == Kind::Moved || (other.is_active() && other.is_loose());
    let by = kept.went - if moved { other.went } else { V2::ZERO };
    if other.made.kind == Kind::Moved {
        // It's been moved already.
        wall = wall.placed(-other.went, Turn::NONE);
    }
    let path = Path {
        from: V2::ZERO,
        by,
        turn: kept.turn,
        spin: kept.spun,
        middle: kept.middle,
    };
    let start = path.at(own, 0.0);
    let middle = start.middle();
    if let Some(joins) = wall.line.take() {
        let front = (middle - wall.points[0]).dot(wall.outs[0]);
        if !joins.both_sides && (front < 0.0 || by.dot(wall.outs[0]) >= 0.0) {
            return None;
        }
    }
    // Only if the very middle of it would be past, so sliding along the
    // ground never catches on it.
    let core = Bit::round(own.middle(), 0.25 * own.thinness());
    let core_part = first_touch(&wall, &core, &path)?;
    Some(first_touch(&wall, own, &path).unwrap_or(core_part))
}
