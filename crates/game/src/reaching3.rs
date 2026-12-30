//! What a model's limbs reach for, as the last layers of how it stands: feet that
//! follow the ground, a head that watches something, and hands that hold on. Its
//! limbs are found by its bones' names, and its page may say otherwise.

use crate::fastened3::hook;
use crate::in3d::{In3d, Known3, Place3, Turn3, V3, along, cross, dot, length};
use crate::kinds::Kind;
use crate::moves3::{after, back, root_spin, spin};
use crate::world::{EntityId, World};
use models::{Pose, Rows, Skeleton, Spin};
use serde::{Deserialize, Serialize};

/// A turn that turns nothing.
const NO_TURN: Spin = [0.0, 0.0, 0.0, 1.0];
/// How far a head turns to a side to watch something, in degrees.
const SIDEWAYS: f32 = 70.0;
/// How far it turns up and down.
const UP_AND_DOWN: f32 = 45.0;
/// What's this far round, in degrees, is behind it: it looks ahead again.
const BEHIND: f32 = 115.0;
/// How much of a look is the neck's, the rest being the head's.
const OF_NECK: f32 = 0.4;
/// How soon a head follows what it watches, a second: higher is sooner.
const FOLLOWS: f32 = 10.0;
/// How long a limb takes to reach out, and to go back, in seconds.
const REACHES: f32 = 0.2;
/// How soon a foot is on ground that changes under it, a second.
const TREADS: f32 = 18.0;
/// How soon the hips are as low as the feet need them, a second.
const SINKS: f32 = 12.0;
/// How far up or down a foot looks for ground, in legs.
const LOOKS_FOR_GROUND: f32 = 0.5;
/// The steepest a foot lies on, in degrees.
const STEEPEST: f32 = 40.0;
/// How far a limb is stretched at most, of its bones end to end.
const STRETCH: f32 = 0.9995;
/// A bone this near the one it's on, in heights of the model, only twists it.
const TWISTS: f32 = 0.02;

/// Which bones of a model reach, and whether its feet follow the ground.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Reaches {
    /// Its feet follow slopes and steps while its character stands or walks.
    pub feet: bool,
    /// The bone that's its left foot: empty for the one found.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub left_foot: String,
    /// The bone that's its right foot: empty for the one found.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub right_foot: String,
    /// The bone that's its head: empty for the one found.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub head: String,
}

impl Default for Reaches {
    fn default() -> Self {
        Self {
            feet: true,
            left_foot: String::new(),
            right_foot: String::new(),
            head: String::new(),
        }
    }
}

impl Reaches {
    /// Whether it says nothing of its own.
    pub fn is_as_made(&self) -> bool {
        *self == Self::default()
    }
}

/// What a skeleton's limbs are found to be, and where its bones are at rest.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Limbs {
    /// Its feet, the left ones first.
    pub feet: Vec<usize>,
    /// Its head.
    pub head: Option<usize>,
    /// Where each bone is with nothing done to it.
    pub rest: Vec<Rows>,
    /// Some of its skin's corners, each by the bone it's on and where it is then.
    pub skin: Vec<(u16, V3)>,
}

impl Limbs {
    /// Those of `skeleton`, by its bones' names.
    pub fn of(skeleton: &Skeleton) -> Self {
        let name = |n: usize| skeleton.bones[n].name.to_ascii_lowercase();
        let all = 0..skeleton.bones.len();
        let is_head = |n: &usize| name(*n).contains("head");
        let head = all.clone().find(is_head);
        let neck = all.rev().find(|n| name(*n).contains("neck"));
        Self {
            feet: crate::animation_is::feet_of(skeleton),
            head: head.or(neck),
            rest: skeleton.places(&skeleton.rest()),
            skin: Vec::new(),
        }
    }

    /// The feet as `is` has them, for a model of `skeleton`.
    pub fn feet_as(&self, skeleton: &Skeleton, is: &Reaches) -> Vec<usize> {
        let mut feet = self.feet.clone();
        for (at, name) in [&is.left_foot, &is.right_foot].into_iter().enumerate() {
            let own = skeleton.bones.iter().position(|bone| bone.name == *name);
            match (feet.get_mut(at), own) {
                (Some(foot), Some(own)) => *foot = own,
                (None, Some(own)) => feet.push(own),
                _ => {}
            }
        }
        feet
    }

    /// The head as `is` has it, for a model of `skeleton`.
    pub fn head_as(&self, skeleton: &Skeleton, is: &Reaches) -> Option<usize> {
        let own = skeleton.bones.iter().position(|bone| bone.name == is.head);
        own.or(self.head)
    }
}

/// Something to be held by a hand, on something fastened to a bone.
#[derive(Debug, Clone, PartialEq)]
pub struct Grip3 {
    /// The bone that holds it.
    pub by: String,
    /// The bone it goes with.
    pub on: String,
    /// Where it is from that, as things fastened to it are.
    pub place: Place3,
}

/// A limb: the two bones that bend, and what's at their end.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Limb {
    upper: usize,
    lower: usize,
    end: usize,
}

fn at(rows: &Rows) -> V3 {
    rows.map(|row| row[3])
}

/// The bone above the bone `n` that's a way off from it, twists between left out.
fn above(skeleton: &Skeleton, rest: &[Rows], n: usize, near: f32) -> Option<usize> {
    let mut up = skeleton.bones[n].on;
    while let Some(on) = up {
        if length(along(at(&rest[n]), at(&rest[on]), -1.0)) > near {
            return Some(on);
        }
        up = skeleton.bones[on].on;
    }
    None
}

impl Limb {
    /// The one the bone `end` is at the end of.
    fn of(skeleton: &Skeleton, rest: &[Rows], end: usize) -> Option<Self> {
        let heights = rest.iter().map(|place| place[1][3]);
        let (low, high) = heights.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        let near = TWISTS * (high - low).max(1.0e-6);
        let lower = above(skeleton, rest, end, near)?;
        let upper = above(skeleton, rest, lower, near)?;
        Some(Self { upper, lower, end })
    }

    /// How long its two bones are, at `places`.
    fn longs(&self, places: &[Rows]) -> [f32; 2] {
        let [a, b, c] = [self.upper, self.lower, self.end].map(|n| at(&places[n]));
        [length(along(b, a, -1.0)), length(along(c, b, -1.0))]
    }
}

/// How a limb's end is turned where it reaches.
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    /// As it goes with the limb.
    With,
    /// So, in the model.
    As(Spin),
}

/// `v` turned by `by`.
pub(crate) fn turned(by: Spin, v: V3) -> V3 {
    let [x, y, z, w] = by;
    let axis = [x, y, z];
    let once = cross(axis, v);
    let twice = cross(axis, once);
    along(along(v, once, 2.0 * w), twice, 2.0)
}

/// `v` one unit long, or `or` for one with no length.
pub(crate) fn unit(v: V3, or: V3) -> V3 {
    let long = length(v);
    if long > 1.0e-6 {
        v.map(|n| n / long)
    } else {
        or
    }
}

/// `v` without what of it goes along `way`, which is one unit long.
pub(crate) fn across(v: V3, way: V3) -> V3 {
    along(v, way, -dot(v, way))
}

/// The shortest turn from the way `a` to the way `b`, each one unit long.
pub(crate) fn swing(a: V3, b: V3) -> Spin {
    let alike = dot(a, b);
    if alike < -0.9999 {
        // Right round, about anything square to it.
        let side = if a[0].abs() < 0.8 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let [x, y, z] = unit(cross(a, side), [0.0, 1.0, 0.0]);
        return [x, y, z, 0.0];
    }
    let [x, y, z] = cross(a, b);
    let made = [x, y, z, 1.0 + alike];
    models::turned(made, made, 0.0)
}

/// `share` of the turn `by`.
fn some(by: Spin, share: f32) -> Spin {
    models::turned(NO_TURN, by, share)
}

/// Turns the bone `n` of `pose` by `by` as the model sees it, all that's on it
/// with it.
pub(crate) fn turn_by(skeleton: &Skeleton, pose: &mut Pose, n: usize, by: Spin) {
    let mut under = root_spin(&skeleton.root);
    let mut on = Vec::new();
    let mut up = skeleton.bones.get(n).and_then(|bone| bone.on);
    while let Some(at) = up {
        on.push(at);
        up = skeleton.bones[at].on;
    }
    for at in on.into_iter().rev() {
        under = after(under, pose[at].turn);
    }
    let own = after(after(back(under), by), under);
    let now = after(own, pose[n].turn);
    pose[n].turn = models::turned(now, now, 0.0);
}

/// Has the end of `limb` be `share` of the way to the place `to`, both of its
/// bones turned for it: it bends the way it does already, or `bends` for one
/// that's straight. `places` is where the bones are in `pose`.
fn reach(
    (skeleton, pose, places): (&Skeleton, &mut Pose, &[Rows]),
    limb: Limb,
    (to, end, share): (V3, End, f32),
    bends: V3,
) {
    let [a, b, c] = [limb.upper, limb.lower, limb.end].map(|n| at(&places[n]));
    let [first, second] = limb.longs(places);
    if first < 1.0e-6 || second < 1.0e-6 || share <= 0.0 {
        return;
    }
    let to = along(c, along(to, c, -1.0), share);
    let way = unit(along(to, a, -1.0), [0.0, -1.0, 0.0]);
    let least = (first - second).abs() + 1.0e-4 * first;
    let far = length(along(to, a, -1.0)).clamp(least, (first + second) * STRETCH);
    // All of it to where that is, then bent.
    let was = unit(along(c, a, -1.0), way);
    let swung = swing(was, way);
    let knee = turned(swung, along(b, a, -1.0));
    let mut out = across(knee, way);
    let straight = 0.05 * first - length(out);
    if straight > 0.0 {
        let aside = across(bends, way);
        let any = cross(way, [1.0, 0.0, 0.0]);
        out = along(out, unit(aside, unit(any, [0.0, 0.0, 1.0])), straight);
    }
    let out = unit(out, [0.0, 0.0, 1.0]);
    let on = (first * first - second * second + far * far) / (2.0 * far);
    let off = (first * first - on * on).max(0.0).sqrt();
    let bent = along(way.map(|v| v * on), out, off);
    let upper = after(swing(unit(knee, way), unit(bent, way)), swung);
    let shin = turned(upper, along(c, b, -1.0));
    let left = along(way.map(|v| v * far), bent, -1.0);
    let lower = swing(unit(shin, way), unit(left, way));
    turn_by(skeleton, pose, limb.upper, upper);
    turn_by(skeleton, pose, limb.lower, lower);
    if let End::As(wanted) = end {
        let now = after(after(lower, upper), root_spin(&places[limb.end]));
        let by = after(wanted, back(now));
        turn_by(skeleton, pose, limb.end, some(by, share));
    }
}

/// Where something was a tick ago and is now, for between ticks.
type Both = [f32; 2];

fn between(both: Both, ago: f32) -> f32 {
    both[1] + (both[0] - both[1]) * ago
}

fn between3(was: V3, now: V3, ago: f32) -> V3 {
    along(now, along(was, now, -1.0), ago)
}

/// `share` after `seconds` more of going to 1, or to 0 for one that `leaves`.
fn eased(share: f32, leaves: bool, seconds: f32) -> f32 {
    let by = seconds / REACHES;
    (if leaves { share - by } else { share + by }).clamp(0.0, 1.0)
}

/// How much of `share` is seen: it starts and ends gently.
fn seen(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

/// A bone code has reach for a place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reach {
    bone: String,
    /// Where in the level.
    at: V3,
    /// How the end's turned in the level, in degrees, from how it is at rest.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    turn: Option<V3>,
    /// The same as the model sees it.
    #[serde(skip)]
    turn_in: Option<Spin>,
    share: f32,
    #[serde(skip)]
    was: f32,
    leaves: bool,
    /// Where that is in the model, a tick ago and now.
    #[serde(skip)]
    own: Option<[V3; 2]>,
}

/// What a head watches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Watch {
    /// Where in the level.
    at: V3,
    leaves: bool,
    share: f32,
    #[serde(skip)]
    was: f32,
    /// How far to its right and up it looks, in degrees, a tick ago and now.
    #[serde(skip)]
    angles: Option<[[f32; 2]; 2]>,
}

/// A foot on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Foot {
    /// How high the ground under it is along its model's up, in the level.
    ground: f32,
    /// Where the foot was over it.
    over: V3,
    /// How much higher than its model's place that is, in the model.
    high: Both,
    /// Which way the ground faces there, in the model.
    faces: [V3; 2],
}

/// Something a hand holds.
#[derive(Debug, Clone, PartialEq)]
struct Hold {
    grip: Grip3,
    share: Both,
    leaves: bool,
}

/// What a model's limbs reach for now.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Reaching3 {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    reaches: Vec<Reach>,
    #[serde(skip_serializing_if = "Option::is_none")]
    watch: Option<Watch>,
    #[serde(skip)]
    holds: Vec<Hold>,
    #[serde(skip)]
    feet: Vec<Foot>,
    /// How much lower the hips are than the animation has them, in the model.
    #[serde(skip)]
    hips: Both,
    /// How much the feet follow the ground.
    #[serde(skip)]
    stands: Both,
    /// How long the last tick was: 0 before the first.
    #[serde(skip)]
    seconds: f32,
}

impl Reaching3 {
    /// Whether there's nothing of it to keep in a saved game.
    pub(crate) fn is_passing(&self) -> bool {
        self.reaches.is_empty() && self.watch.is_none()
    }

    /// What share of the last tick ago `late` seconds ago is.
    pub(crate) fn ago(&self, late: f32) -> f32 {
        (late / self.seconds.max(1.0e-6)).clamp(0.0, 1.0)
    }

    /// Whether nothing of it's seen, and nothing's to come.
    fn is_done(&self) -> bool {
        self.is_passing() && self.holds.is_empty() && self.stands == [0.0; 2]
    }
}

/// The bone all of `limbs` are on, if there's one.
fn hips_of(skeleton: &Skeleton, limbs: &[Limb]) -> Option<usize> {
    let ups = |limb: &Limb| {
        let mut ups = Vec::new();
        let mut up = skeleton.bones[limb.upper].on;
        while let Some(at) = up {
            ups.push(at);
            up = skeleton.bones[at].on;
        }
        ups
    };
    let mut all = limbs.iter().map(ups);
    let first = all.next()?;
    let others: Vec<Vec<usize>> = all.collect();
    let is_shared = |n: &usize| others.iter().all(|ups| ups.contains(n));
    first.into_iter().find(is_shared)
}

/// Moves the bone `n` of `pose` by `by`, as the model sees it, `places` being
/// where the bones are.
fn move_bone(skeleton: &Skeleton, pose: &mut Pose, places: &[Rows], n: usize, by: V3) {
    let on = skeleton.bones[n].on.and_then(|on| places.get(on));
    let on = on.unwrap_or(&skeleton.root);
    let way = |n: usize| on.map(|row| row[n]);
    for (n, own) in pose[n].at.iter_mut().enumerate() {
        let way = way(n);
        *own += dot(way, by) / dot(way, way).max(1.0e-12);
    }
}

/// The feet of a model that follow the ground, and the hips they're under.
fn legs(known: &Known3) -> Option<(Vec<Limb>, Option<usize>)> {
    let moves = known.moves.as_deref()?;
    let feet = moves.limbs.feet_as(&moves.skeleton, &known.is.reaches);
    let limb = |foot: &usize| Limb::of(&moves.skeleton, &moves.limbs.rest, *foot);
    let legs: Vec<Limb> = feet.iter().map(limb).collect::<Option<_>>()?;
    let hips = hips_of(&moves.skeleton, &legs);
    Some((legs, hips))
}

/// How a foot at `place` lies on ground that `faces` so: less the higher it is
/// over how it stands at `rest`, `leg` being how long its leg is.
fn foot_on(place: &Rows, rest: &Rows, faces: V3, leg: f32) -> Spin {
    let up = [0.0, 1.0, 0.0];
    let lifted = (place[1][3] - rest[1][3]) / (0.25 * leg).max(1.0e-6);
    let lies = 1.0 - lifted.clamp(0.0, 1.0);
    let steep = dot(up, faces).clamp(-1.0, 1.0).acos().to_degrees();
    let lies = lies * (STEEPEST / steep.max(1.0e-3)).min(1.0);
    after(some(swing(up, faces), lies), root_spin(place))
}

/// The way a head that looks so far to its right and up faces, in degrees.
fn way_of([right, up]: [f32; 2]) -> V3 {
    let (s, c) = right.to_radians().sin_cos();
    let (high, level) = up.to_radians().sin_cos();
    [s * level, high, c * level]
}

/// Has what's `known` of a model, standing in `pose`, reach for what it does
/// `ago` of the last tick ago: `grips` is what's there to hold, for a model
/// nothing's gone on for yet.
pub(crate) fn reach_out(
    known: &Known3,
    pose: &mut Pose,
    reaching: Option<&Reaching3>,
    grips: &[Grip3],
    ago: f32,
) {
    let Some(moves) = known.moves.as_deref() else {
        return;
    };
    let skeleton = &moves.skeleton;
    let rest = &moves.limbs.rest;
    let feet = reaching.filter(|r| r.stands != [0.0; 2] && !r.feet.is_empty());
    if let Some((r, (legs, hips))) = feet.zip(legs(known)) {
        let mut places = skeleton.places(pose);
        let share = seen(between(r.stands, ago));
        let lower = between(r.hips, ago) * share;
        if let Some(hips) = hips.filter(|_| lower > 0.0) {
            move_bone(skeleton, pose, &places, hips, [0.0, -lower, 0.0]);
        }
        for (leg, foot) in legs.iter().zip(&r.feet) {
            let stood = places[leg.end];
            let mut to = at(&stood);
            to[1] += between(foot.high, ago) * share;
            let faces = between3(foot.faces[0], foot.faces[1], ago);
            let long: f32 = leg.longs(rest).iter().sum();
            let faces = unit(faces, [0.0, 1.0, 0.0]);
            let lies = foot_on(&stood, &rest[leg.end], faces, long);
            let lies = models::turned(root_spin(&stood), lies, share);
            if hips.is_some() {
                for n in [leg.upper, leg.lower, leg.end] {
                    places[n][1][3] -= lower;
                }
            }
            let ahead = [0.0, 0.0, 1.0];
            reach(
                (skeleton, pose, &places),
                *leg,
                (to, End::As(lies), 1.0),
                ahead,
            );
        }
    }
    let watch = reaching.and_then(|r| r.watch.as_ref());
    if let Some((watch, angles)) = watch.and_then(|w| Some((w, w.angles?))) {
        let share = seen(between([watch.was, watch.share], ago));
        let looks = [0, 1].map(|n| between([angles[0][n], angles[1][n]], ago));
        if let Some(head) = moves.limbs.head_as(skeleton, &known.is.reaches) {
            look(skeleton, pose, rest, head, (way_of(looks), share));
        }
    }
    for own in reaching.into_iter().flat_map(|r| &r.reaches) {
        let limb = moves.bone(&own.bone);
        let limb = limb.and_then(|end| Limb::of(skeleton, rest, end));
        let Some((limb, [was, now])) = limb.zip(own.own) else {
            continue;
        };
        let share = seen(between([own.was, own.share], ago));
        let places = skeleton.places(pose);
        let turn = own.turn_in.map_or(End::With, |turn| {
            End::As(after(turn, root_spin(&rest[limb.end])))
        });
        let to = between3(was, now, ago);
        reach((skeleton, pose, &places), limb, (to, turn, share), BACK);
    }
    // Last, as what's held goes with the hand it's in.
    let began = reaching.filter(|r| r.seconds > 0.0);
    let holds = began.into_iter().flat_map(|r| &r.holds);
    let mut hold = |grip: &Grip3, share: f32| {
        let bones = moves.bone(&grip.by).zip(moves.bone(&grip.on));
        let Some((by, on)) = bones.filter(|(by, on)| by != on) else {
            return;
        };
        if let Some(limb) = Limb::of(skeleton, rest, by) {
            let places = skeleton.places(pose);
            let to = hook(&places[on], &rest[on]).then(&grip.place);
            let turn = End::As(after(spin(to.turn.0), root_spin(&rest[by])));
            reach((skeleton, pose, &places), limb, (to.at, turn, share), BACK);
        }
    };
    for held in holds {
        hold(&held.grip, seen(between(held.share, ago)));
    }
    if began.is_none() {
        grips.iter().for_each(|grip| hold(grip, 1.0));
    }
}

/// The way elbows bend from straight.
const BACK: V3 = [0.0, -0.4, -1.0];

/// Turns the bone `head`, and the neck it's on, so that it faces `way`, by a
/// share.
fn look(skeleton: &Skeleton, pose: &mut Pose, rest: &[Rows], head: usize, (way, share): (V3, f32)) {
    let places = skeleton.places(pose);
    // How far it has turned from how it's made, where that's straight ahead.
    let now = after(root_spin(&places[head]), back(root_spin(&rest[head])));
    let wanted = spin(Turn3::facing(way).0);
    let by = some(after(wanted, back(now)), share);
    let neck = skeleton.bones[head].on;
    let is_neck = |n: &usize| {
        let name = skeleton.bones[*n].name.to_ascii_lowercase();
        name.contains("neck")
    };
    let mut left = by;
    if let Some(neck) = neck.filter(is_neck) {
        let of_neck = some(by, OF_NECK);
        turn_by(skeleton, pose, neck, of_neck);
        left = after(by, back(of_neck));
    }
    turn_by(skeleton, pose, head, left);
}

/// How far a foot looks up and down for ground, and where from.
struct Looks {
    place: Place3,
    up: V3,
    /// How high its model's place is along that.
    base: f32,
}

impl World {
    /// Whether the model `id` stands on the ground, as its character has it: none
    /// if it isn't one's.
    fn stands3(&self, id: EntityId) -> Option<bool> {
        let mut on = Some(id);
        while let Some(at) = on {
            if let Some(character) = self.in3d(at).and_then(|is| is.character.as_ref()) {
                let going = character.going;
                return Some(going.is_some_and(|goes| goes.ground && !goes.swims));
            }
            on = self.get(at).and_then(|entity| entity.parent());
        }
        None
    }

    /// The ground under or over `foot`, a place in the level, `leg` being how long
    /// a leg is: how high it is along the model's up, and the way it faces.
    fn ground_under3(
        &mut self,
        id: EntityId,
        foot: V3,
        leg: f32,
        looks: &Looks,
    ) -> Option<(f32, V3)> {
        let up = looks.up;
        let level = along(foot, up, looks.base - dot(foot, up));
        let far = LOOKS_FOR_GROUND * leg;
        let (from, to) = (along(level, up, far), along(level, up, -far));
        let found = self.line_all3(from, to, &[id][..]);
        let hit = found.into_iter().find(|hit| {
            let is_character = self.in3d(hit.id).is_some_and(|is| is.character.is_some());
            hit.distance > 0.0 && !is_character && !self.is_family(id, hit.id)
        })?;
        Some((dot(hit.point, up), hit.normal))
    }

    /// Has the feet of the model `id` follow the ground under them for `seconds`
    /// more, `pose` being how it stands without that.
    fn tread3(&mut self, id: EntityId, known: &Known3, reaching: &mut Reaching3, seconds: f32) {
        reaching.stands[0] = reaching.stands[1];
        reaching.hips[0] = reaching.hips[1];
        let stands = known.is.reaches.feet.then(|| self.stands3(id)).flatten();
        let Some(stands) = stands else {
            reaching.stands = [0.0; 2];
            return;
        };
        let model = self.in3d(id).and_then(|is| is.model.as_ref());
        let playing = model.and_then(|model| model.playing.as_deref());
        // One that climbs or rolls puts its own feet.
        let led = playing.is_some_and(|p| {
            let own = known.own(p.animation());
            own.is_some_and(|own| own.is.moves_body)
        });
        reaching.stands[1] = eased(reaching.stands[1], !stands || led, seconds);
        if reaching.stands == [0.0; 2] {
            reaching.feet.clear();
            reaching.hips = [0.0; 2];
            return;
        }
        let pose = playing.map(|playing| playing.moved(known, 0.0));
        let found = pose.zip(legs(known)).zip(self.place3(id));
        let Some(((pose, (legs, _)), place)) = found else {
            return;
        };
        let Some(moves) = known.moves.as_deref() else {
            return;
        };
        let places = moves.skeleton.places(&pose);
        let up = place.turn.0[1];
        let looks = Looks {
            place,
            up,
            base: dot(place.at, up),
        };
        let size = place.size.max(1.0e-6);
        let was = std::mem::take(&mut reaching.feet);
        let mut lower: f32 = 0.0;
        for (n, leg) in legs.iter().enumerate() {
            let long: f32 = leg.longs(&moves.limbs.rest).iter().sum();
            let own = at(&places[leg.end]);
            let foot = looks.place.point(own);
            // Over a hole or a ledge it's as level ground has it.
            let under = self.ground_under3(id, foot, long * size, &looks);
            let (ground, normal) = under.unwrap_or((looks.base, up));
            let faces = looks.place.turn.back(normal);
            let was = was.get(n).filter(|was| {
                let far = LOOKS_FOR_GROUND * long * size;
                (was.ground - looks.base).abs() <= far
            });
            let foot = match was {
                Some(was) => {
                    let by = 1.0 - (-TREADS * seconds).exp();
                    // A slope goes up and down under it as it goes along: only a
                    // step is come up to little by little.
                    let steep = dot(normal, up).max(0.3);
                    let along_it = across(along(foot, was.over, -1.0), up);
                    let was_there = was.ground - dot(normal, along_it) / steep;
                    let ground = was_there + (ground - was_there) * by;
                    let now = along(was.faces[1], along(faces, was.faces[1], -1.0), by);
                    Foot {
                        ground,
                        over: foot,
                        high: [was.high[1], (ground - looks.base) / size],
                        faces: [was.faces[1], unit(now, [0.0, 1.0, 0.0])],
                    }
                }
                None => Foot {
                    ground,
                    over: foot,
                    high: [(ground - looks.base) / size; 2],
                    faces: [faces; 2],
                },
            };
            lower = lower.max(needs(*leg, &places, foot.high[1]));
            reaching.feet.push(foot);
        }
        let by = 1.0 - (-SINKS * seconds).exp();
        reaching.hips[1] += (lower - reaching.hips[1]) * by;
    }

    /// Has the head of the model `id` go on watching what it does for `seconds`
    /// more.
    fn watch3(&self, id: EntityId, known: &Known3, reaching: &mut Reaching3, seconds: f32) {
        let moves = known.moves.as_deref();
        let head = moves.and_then(|moves| {
            let head = moves.limbs.head_as(&moves.skeleton, &known.is.reaches)?;
            Some(at(&moves.limbs.rest[head]))
        });
        let place = self.place3(id);
        let Some(((watch, head), place)) = reaching.watch.as_mut().zip(head).zip(place) else {
            return;
        };
        let way = along(place.into_own(watch.at), head, -1.0);
        let right = way[0].atan2(way[2]).to_degrees();
        let up = way[1].atan2(way[0].hypot(way[2])).to_degrees();
        let is_behind = right.abs() > BEHIND;
        watch.was = watch.share;
        watch.share = eased(watch.share, watch.leaves || is_behind, seconds);
        let to = [
            right.clamp(-SIDEWAYS, SIDEWAYS),
            up.clamp(-UP_AND_DOWN, UP_AND_DOWN),
        ];
        let was = watch.angles.filter(|_| watch.was > 0.0);
        let was = was.map_or(to, |angles| angles[1]);
        let by = 1.0 - (-FOLLOWS * seconds).exp();
        // One that's behind isn't followed round.
        let by = if is_behind { 0.0 } else { by };
        let now = [0, 1].map(|n| was[n] + (to[n] - was[n]) * by);
        watch.angles = Some([was, now]);
        if watch.leaves && watch.share <= 0.0 && watch.was <= 0.0 {
            reaching.watch = None;
        }
    }

    /// Has all that models reach for go on by `seconds`, once everything's where
    /// it is this tick, and what's fastened to them follow.
    pub(crate) fn reach3(&mut self, seconds: f32) {
        self.find_grips3();
        for id in self.having(Kind::Model3) {
            let model = self.in3d(id).and_then(|is| is.model.as_ref());
            let Some(plays) = model.map(|m| m.playing.is_some()) else {
                continue;
            };
            // One that only stands has feet too, if it's a character's.
            if !self.runs(id) || !plays && self.stands3(id).is_none() || self.lies_still3(id) {
                continue;
            }
            let Some(known) = self.known3(id).filter(|k| k.moves.is_some()).cloned() else {
                continue;
            };
            let grips = self.grips3.get(&id).cloned().unwrap_or_default();
            let Some(playing) = self.playing3(id) else {
                continue;
            };
            let is_first = !std::mem::replace(&mut playing.is_settled, true);
            let mut reaching = playing.reaching.take().unwrap_or_default();
            self.tread3(id, &known, &mut reaching, seconds);
            self.watch3(id, &known, &mut reaching, seconds);
            for hold in &mut reaching.holds {
                let now = grips.iter().find(|grip| grip.by == hold.grip.by);
                hold.leaves = now.is_none();
                if let Some(now) = now {
                    hold.grip.clone_from(now);
                }
                let share = hold.share[1];
                hold.share = [share, eased(share, hold.leaves, seconds)];
            }
            reaching.holds.retain(|hold| hold.share != [0.0; 2]);
            for grip in grips {
                if !reaching.holds.iter().any(|hold| hold.grip.by == grip.by) {
                    // What it starts with it has in hand already.
                    let share = if is_first {
                        [1.0; 2]
                    } else {
                        [0.0, eased(0.0, false, seconds)]
                    };
                    let leaves = false;
                    reaching.holds.push(Hold {
                        grip,
                        share,
                        leaves,
                    });
                }
            }
            let place = self.place3(id).unwrap_or(In3d::default().place());
            for own in &mut reaching.reaches {
                let to = place.into_own(own.at);
                own.own = Some([own.own.map_or(to, |was| was[1]), to]);
                own.was = own.share;
                own.share = eased(own.share, own.leaves, seconds);
                own.turn_in = own.turn.map(|turn| {
                    let turn = Turn3::from_degrees(turn);
                    spin(place.turn.undone().then(&turn).0)
                });
            }
            let is_seen = |own: &Reach| !own.leaves || own.share > 0.0 || own.was > 0.0;
            reaching.reaches.retain(is_seen);
            reaching.seconds = seconds;
            if let Some(playing) = self.playing3(id).filter(|_| !reaching.is_done()) {
                playing.reaching = Some(reaching);
            }
        }
        self.see_all_limbs3();
        self.sway3(seconds);
        self.hang3();
    }

    /// Has the head of the model `id` watch the place `at`, as far as it turns:
    /// none has it look ahead again.
    pub fn watch_place3(&mut self, id: EntityId, at: Option<V3>) -> Result<(), String> {
        let known = self.known3(id);
        if let Some(moves) = known.and_then(|known| known.moves.as_deref()) {
            let is = known.map(|known| known.is.reaches.clone());
            let head = moves
                .limbs
                .head_as(&moves.skeleton, &is.unwrap_or_default());
            if head.is_none() && at.is_some() {
                let name = self.get(id).map_or("It", |e| e.name.as_str());
                return Err(format!(
                    "{name}'s model has no head that's found by its name: choose which bone is on its page, under Reaching."
                ));
            }
        } else if known.is_some() || self.in3d(id).is_none_or(|is| is.model.is_none()) {
            return Err(crate::moves3::cant(self, id, "it has no head to turn"));
        }
        let Some(playing) = self.playing3(id) else {
            return Ok(());
        };
        let reaching = playing.reaching.get_or_insert_default();
        match (at, &mut reaching.watch) {
            (Some(at), Some(watch)) => (watch.at, watch.leaves) = (at, false),
            (Some(at), none) => {
                *none = Some(Watch {
                    at,
                    leaves: false,
                    share: 0.0,
                    was: 0.0,
                    angles: None,
                });
            }
            (None, Some(watch)) => watch.leaves = true,
            (None, None) => {}
        }
        Ok(())
    }

    /// Has the bone `bone` of the model `id`, at the end of an arm or a leg, reach
    /// for the place `at` and be turned so there, both in the level: none for as it
    /// goes with the limb.
    pub fn reach_for3(
        &mut self,
        id: EntityId,
        bone: &str,
        at: V3,
        turn: Option<V3>,
    ) -> Result<(), String> {
        self.check_bone3(id, bone)?;
        let has = self.moves3(id).is_some_and(|moves| {
            let end = moves.bone(bone);
            let limb = end.and_then(|end| Limb::of(&moves.skeleton, &moves.limbs.rest, end));
            limb.is_some()
        });
        if !has {
            let name = self.get(id).map_or("It", |e| e.name.as_str());
            return Err(format!(
                "{name}'s {bone} can't reach for anything: it takes a bone with two over it that bend, such as a hand or a foot."
            ));
        }
        let Some(playing) = self.playing3(id) else {
            return Ok(());
        };
        let reaching = playing.reaching.get_or_insert_default();
        let mut all = reaching.reaches.iter_mut();
        if let Some(own) = all.find(|own| own.bone == bone) {
            (own.at, own.turn, own.leaves) = (at, turn, false);
        } else {
            reaching.reaches.push(Reach {
                bone: bone.to_string(),
                at,
                turn,
                turn_in: None,
                share: 0.0,
                was: 0.0,
                leaves: false,
                own: None,
            });
        }
        Ok(())
    }

    /// Has the bone `bone` of the model `id` go back to how it's played.
    pub fn stop_reaching3(&mut self, id: EntityId, bone: &str) -> Result<(), String> {
        self.check_bone3(id, bone)?;
        let reaching = self.playing3(id).and_then(|p| p.reaching.as_mut());
        let own = reaching.into_iter().flat_map(|r| &mut r.reaches);
        own.filter(|own| own.bone == bone)
            .for_each(|own| own.leaves = true);
        Ok(())
    }

    /// The bones that can hold `id`, on something fastened to a bone, by their
    /// names: the ends of the limbs of the model that has it.
    pub fn hands_for3(&self, id: EntityId) -> Vec<String> {
        let mut on = Some(id);
        while let Some(at) = on {
            let up = self.get(at).and_then(|entity| entity.parent());
            let bone = self.in3d(at).map(|is| is.bone.as_str());
            if let Some(bone) = bone.filter(|bone| !bone.is_empty()) {
                let moves = up.and_then(|up| self.moves3(up));
                let ends = moves.into_iter().flat_map(|moves| {
                    let (skeleton, rest) = (&moves.skeleton, &moves.limbs.rest);
                    let ends = 0..skeleton.bones.len();
                    let ends = ends.filter(|n| Limb::of(skeleton, rest, *n).is_some());
                    ends.map(|n| skeleton.bones[n].name.clone())
                });
                return ends.filter(|name| name != bone).collect();
            }
            on = up;
        }
        Vec::new()
    }

    /// Finds all that hands hold: what's on something fastened to a model's bone
    /// that says which of its bones holds it.
    pub(crate) fn find_grips3(&mut self) {
        self.grips3.clear();
        for id in self.having(Kind::OnBone3) {
            let model = self.get(id).and_then(|entity| entity.parent());
            let Some((model, is)) = model.zip(self.in3d(id)) else {
                continue;
            };
            let on = is.bone.clone();
            let mut found = Vec::new();
            let mut left = vec![(id, is.place())];
            while let Some((id, place)) = left.pop() {
                let Some(is) = self.in3d(id) else {
                    continue;
                };
                if !is.held_by.is_empty() {
                    found.push(Grip3 {
                        by: is.held_by.clone(),
                        on: on.clone(),
                        place,
                    });
                }
                let under = self.get(id).into_iter().flat_map(|e| e.children());
                let under = under.filter_map(|id| Some((*id, self.in3d(*id)?.place())));
                left.extend(under.map(|(id, own)| (id, place.then(&own))));
            }
            if !found.is_empty() {
                self.grips3.entry(model).or_default().extend(found);
            }
        }
    }
}

/// How much lower the hips must be for `leg` to reach ground that's `high` over
/// its model's place.
fn needs(leg: Limb, places: &[Rows], high: f32) -> f32 {
    let (hip, mut foot) = (at(&places[leg.upper]), at(&places[leg.end]));
    foot[1] += high;
    let far = leg.longs(places).iter().sum::<f32>() * STRETCH;
    let aside = (foot[0] - hip[0]).hypot(foot[2] - hip[2]);
    let tall = (far * far - aside * aside).max(0.0).sqrt();
    (hip[1] - foot[1] - tall).max(0.0)
}

#[cfg(test)]
#[path = "reaching3_tests.rs"]
pub(crate) mod tests;
