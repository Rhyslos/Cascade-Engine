//! What a 3D model's skeleton is made of when it goes limp: which bones go as
//! one, how big each part is, from the skin on its bones, and how it bends on the
//! one it's on. Worked out from the skeleton and its bones' names.

use crate::in3d::{Is3, Known3, Place3, Turn3, V3, along, cross, dot, length};
use crate::moves3::Moves3;
use crate::reaching3::{across, unit};
use models::{Model, Rows, Skeleton};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The most corners of its skin looked at.
const MOST_SKIN: usize = 6_000;
/// A part is at least this long, in heights of the model, or its bones go with
/// the part they're on.
const LONG: f32 = 0.085;
/// What's past a bone is at least this far off, or it goes with what it's on.
const PAST: f32 = 0.035;
/// How near to where the other side's own would be one is, for how far its
/// farthest is from its hips.
const AS_NEAR: f32 = 0.06;
/// How thick a part with no skin is, for its length.
const THICK: f32 = 0.18;
/// The thinnest a part is, in heights of the model.
const THINNEST: f32 = 0.012;
/// What's this much wider one way than the other is a box, not a pill.
const FLAT: f32 = 1.5;
/// How far an elbow or a knee bends from straight, in degrees.
const FOLDS: f32 = 140.0;
/// Bones that go with what they're on, whatever their length.
const SMALL: [&str; 17] = [
    "clav", "collar", "thumb", "index", "middle", "ring", "pinky", "finger", "toe", "twist",
    "roll", "eye", "jaw", "neck", "_end", "nub", "hair",
];

/// Bones that are parts of their own, however short.
const ENDS: [&str; 4] = ["head", "hand", "foot", "paw"];

/// How stiff someone's joints are as they fall, unless its model says.
pub const STIFF: f32 = 0.1;
/// The farthest a limb leans, twists or folds, in degrees.
pub const MOST_BENT: f32 = 175.0;
/// The thickest and longest a limb is, in metres.
const BIGGEST: f32 = 100.0;

/// How a model goes limp, where it isn't as it's found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LimpIs {
    /// Its limbs, by their bones' names: one that isn't here is as it's found.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub limbs: BTreeMap<String, LimbIs>,
    /// How hard its joints are to turn, from 0 to 1.
    #[serde(with = "crate::short")]
    pub stiff: f32,
}

impl Default for LimpIs {
    fn default() -> Self {
        Self {
            limbs: BTreeMap::new(),
            stiff: STIFF,
        }
    }
}

/// How one limb is, where it isn't as it's found.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LimbIs {
    /// Whether it's a limb of its own, or goes with the one it's on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<bool>,
    /// How it bends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bends: Option<Bends>,
    /// How thick it is, in metres of the model.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub thick: Option<f32>,
    /// How long it is.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub long: Option<f32>,
}

impl LimpIs {
    /// Whether it's all as it's found.
    pub fn is_as_made(&self) -> bool {
        *self == Self::default()
    }

    /// Every number brought to one it can have, and what says nothing left out.
    pub fn tidy(&mut self) {
        let share = |v: f32, or: f32| if v.is_finite() { v } else { or };
        self.stiff = share(self.stiff, STIFF).clamp(0.0, 1.0);
        for limb in self.limbs.values_mut() {
            for size in [&mut limb.thick, &mut limb.long] {
                *size = size.map(|v| share(v, 0.1).clamp(0.001, BIGGEST));
            }
            let angle = |v: f32| share(v, 0.0).clamp(0.0, MOST_BENT);
            match &mut limb.bends {
                Some(Bends::Any {
                    leans,
                    twists,
                    about,
                }) => {
                    (*leans, *twists) = (angle(*leans), angle(*twists));
                    *about = unit(about.map(|v| share(v, 0.0)), [0.0, 1.0, 0.0]);
                }
                Some(Bends::Folds([back, on])) => {
                    let turn = |v: f32| share(v, 0.0).clamp(-MOST_BENT, MOST_BENT);
                    (*back, *on) = (turn(*back).min(0.0), turn(*on).max(0.0));
                }
                Some(Bends::Not) | None => {}
            }
        }
        self.limbs.retain(|_, limb| *limb != LimbIs::default());
    }
}

/// How a part bends on the one it's on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bends {
    /// Any way, as a shoulder does: how far it leans from the way it's made for,
    /// and how far it twists either way, in degrees.
    Any {
        /// How far it leans.
        leans: f32,
        /// How far it twists.
        twists: f32,
        /// The middle of where it may lean, in the model, one unit long.
        about: V3,
    },
    /// One way, as a knee does: how far back and on from how it's made, in
    /// degrees.
    Folds([f32; 2]),
    /// Not at all.
    Not,
}

/// A part of a limp model.
#[derive(Debug, Clone, PartialEq)]
pub struct Part3 {
    /// The bone it's called by, the first of it.
    pub bone: usize,
    /// The part it's on, of those before it.
    pub on: Option<usize>,
    /// Where it is in the model at rest: at its bone, up along it, and turning to
    /// its right as an elbow or a knee does.
    pub rest: Place3,
    /// What it's solid as.
    pub is: Is3,
    /// How big that is.
    pub size: V3,
    /// Where the foot of that is, from the part's place.
    pub at: V3,
    /// How it bends.
    pub bends: Bends,
}

/// Some of the corners of `model`'s skin, each by the bone it's mostly on and
/// where it is at rest.
pub(crate) fn skin_of(model: &Model, skeleton: &Skeleton, rest: &[Rows]) -> Vec<(u16, V3)> {
    let hooks: Vec<Rows> = skeleton.hung(rest).collect();
    let all: usize = model.parts.iter().map(|part| part.hung.len()).sum();
    let every = all.div_ceil(MOST_SKIN).max(1);
    let corners = model.parts.iter().flat_map(|part| &part.hung);
    let corners = corners.step_by(every).filter_map(|hung| {
        let most = (0..4).max_by_key(|n| hung.shares[*n])?;
        let hook = usize::from(hung.hooks[most]);
        let bone = skeleton.hooks.get(hook)?.bone?;
        let at = models::put(hooks.get(hook)?, hung.at);
        Some((u16::try_from(bone).ok()?, at))
    });
    corners.collect()
}

fn at(rows: &Rows) -> V3 {
    rows.map(|row| row[3])
}

fn far(a: V3, b: V3) -> f32 {
    length(along(a, b, -1.0))
}

/// Which bones start a part, and which part each bone is of.
struct Cut {
    starts: Vec<usize>,
    of: Vec<Option<usize>>,
}

/// Cuts `moves`' skeleton into parts, `high` being how high it is.
fn cut(moves: &Moves3, is: &LimpIs, high: f32) -> Cut {
    let bones = &moves.skeleton.bones;
    let rest = &moves.limbs.rest;
    let count = bones.len();
    // How far what's on each bone, its skin too, goes from it.
    let mut past = vec![0.0_f32; count];
    let mut has_skin = vec![false; count];
    for (bone, skin) in &moves.limbs.skin {
        let bone = usize::from(*bone);
        past[bone] = past[bone].max(far(*skin, at(&rest[bone])));
        has_skin[bone] = true;
    }
    let mut kids = vec![0; count];
    // How long each bone is itself: how far the longest of what's on it is.
    let mut long = vec![(0.0_f32, 0.0_f32); count];
    for n in (0..count).rev() {
        if let Some(on) = bones[n].on {
            let from = far(at(&rest[n]), at(&rest[on]));
            past[on] = past[on].max(past[n] + from);
            if past[n] + from >= long[on].0 {
                long[on] = (past[n] + from, from);
            }
            has_skin[on] |= has_skin[n];
            kids[on] += 1;
        }
    }
    let any_skin = has_skin.contains(&true);
    let name = |n: usize| bones[n].name.to_ascii_lowercase();
    let is_small = |n: usize| {
        let name = name(n);
        let is_shoulder = name.contains("shoulder") && {
            // The bone of that name an arm's on, not the arm itself.
            let next = (0..count).filter(|k| bones[*k].on == Some(n));
            next.into_iter().any(|k| self::is_arm(&bones[k].name))
        };
        is_shoulder || SMALL.iter().any(|small| name.contains(small))
    };
    let mut starts: Vec<usize> = Vec::new();
    let mut of: Vec<Option<usize>> = vec![None; count];
    for n in 0..count {
        let up = bones[n].on.and_then(|on| of[on]);
        let is_there = !any_skin || has_skin[n];
        let begins = match up {
            // The first that anything's on: hips, not what only holds them.
            None => is_there && (kids[n] != 1 || !holds_only(moves, n)),
            Some(up) => {
                let from = far(at(&rest[n]), at(&rest[starts[up]]));
                let is_far = from >= LONG * high && past[n] >= PAST * high;
                let is_end = ENDS.iter().any(|end| name(n).contains(end));
                let is_long = long[n].1 >= LONG * high;
                let is_head = moves.limbs.head == Some(n);
                is_there && (is_head || !is_small(n) && (is_far || is_long || is_end))
            }
        };
        let said = is.limbs.get(&bones[n].name).and_then(|limb| limb.own);
        // The first is there whatever's said: the rest are on it.
        let begins = said.filter(|_| up.is_some()).unwrap_or(begins);
        of[n] = if begins {
            starts.push(n);
            Some(starts.len() - 1)
        } else {
            up
        };
    }
    Cut { starts, of }
}

fn is_arm(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("arm") || name.contains("elbow")
}

/// Whether the bone `n`, with one other on it, has no skin and is only there for
/// that one.
fn holds_only(moves: &Moves3, n: usize) -> bool {
    !moves.limbs.skin.iter().any(|(b, _)| usize::from(*b) == n)
}

/// How many of `values` out of a hundred are under what's given back.
fn under(values: &mut [f32], share: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_unstable_by(f32::total_cmp);
    values[((values.len() - 1) as f32 * share).round() as usize]
}

impl Known3 {
    /// The parts it goes limp in, each after the one it's on: none for a model with
    /// no bones, or with nothing long enough.
    pub fn parts(&self) -> &[Part3] {
        self.worked.parts.get_or_init(|| {
            let moves = self.moves.as_deref();
            moves.map_or(Vec::new(), |moves| parts_of(moves, &self.is.limp))
        })
    }

    /// Which parts before the part `n` are into it as the model's made.
    pub(crate) fn overlapping(&self, n: usize) -> &[usize] {
        let all = self.worked.into.get_or_init(|| {
            let parts = self.parts();
            let found = |n: usize| {
                let before = 0..n;
                before.filter(move |m| parts[*m].is_into(&parts[n]))
            };
            (0..parts.len()).map(|n| found(n).collect()).collect()
        });
        all.get(n).map_or(&[], Vec::as_slice)
    }

    /// The part called by the bone `bone` as it's found, whatever's said of it.
    pub fn found(&self, bone: usize) -> Option<Part3> {
        let moves = self.moves.as_deref()?;
        // Which are parts of their own is as it's said.
        let own = |limb: &LimbIs| LimbIs {
            own: limb.own,
            ..LimbIs::default()
        };
        let limbs = self.is.limp.limbs.iter();
        let is = LimpIs {
            limbs: limbs
                .map(|(name, limb)| (name.clone(), own(limb)))
                .collect(),
            ..LimpIs::default()
        };
        let mut parts = parts_of(moves, &is).into_iter();
        parts.find(|part| part.bone == bone)
    }

    /// The part `n`'s own on the other side, of [`Self::parts`]: none for one down
    /// the middle, or with nothing like it there.
    pub fn other_side(&self, n: usize) -> Option<usize> {
        let parts = self.parts();
        let part = parts.get(n)?;
        let [x, y, z] = part.rest.at;
        let farthest = parts.iter().map(|p| far(p.rest.at, parts[0].rest.at));
        let near = AS_NEAR * farthest.fold(0.0, f32::max);
        if x.abs() <= near {
            return None;
        }
        let off = |p: &Part3| far(p.rest.at, [-x, y, z]);
        let others = parts.iter().enumerate().filter(|(_, p)| off(p) <= near);
        let nearest = others.min_by(|a, b| off(a.1).total_cmp(&off(b.1)));
        nearest.map(|(n, _)| n)
    }
}

impl LimbIs {
    /// The same for the limb on the other side.
    pub fn mirrored(&self) -> Self {
        let mut other = self.clone();
        if let Some(Bends::Any { about, .. }) = &mut other.bends {
            // Taking none away leaves no minus in front of it.
            about[0] = 0.0 - about[0];
        }
        other
    }
}

/// The parts `moves` goes limp in as `is` has it.
fn parts_of(moves: &Moves3, is: &LimpIs) -> Vec<Part3> {
    let rest = &moves.limbs.rest;
    let heights = rest
        .iter()
        .map(at)
        .chain(moves.limbs.skin.iter().map(|s| s.1));
    let mut low = [f32::MAX; 3];
    let mut top = [f32::MIN; 3];
    for place in heights {
        for n in 0..3 {
            (low[n], top[n]) = (low[n].min(place[n]), top[n].max(place[n]));
        }
    }
    let high = (0..3).map(|n| top[n] - low[n]).fold(0.0, f32::max);
    if high <= 1.0e-6 {
        return Vec::new();
    }
    let Cut { starts, of } = cut(moves, is, high);
    let bones = &moves.skeleton.bones;
    let on = |n: usize| bones[starts[n]].on.and_then(|on| of[on]);
    let kids = |n: usize| (0..starts.len()).filter(move |k| on(*k) == Some(n));
    let joint = |n: usize| at(&rest[starts[n]]);
    // How much there is past each part.
    let mut past = vec![0.0_f32; starts.len()];
    for n in (0..starts.len()).rev() {
        if let Some(up) = on(n) {
            past[up] = past[up].max(past[n] + far(joint(n), joint(up)));
        }
    }
    let feet = moves.limbs.feet_as(&moves.skeleton, &Default::default());
    let is_foot = |n: usize| {
        let bones = (0..bones.len()).filter(|b| of[*b] == Some(n));
        bones.into_iter().any(|b| feet.contains(&b))
    };
    let head = moves.limbs.head.and_then(|head| of[head]);
    let mut parts = Vec::new();
    for n in 0..starts.len() {
        let place = joint(n);
        let skin = moves.limbs.skin.iter();
        let skin = skin.filter(|(b, _)| of[usize::from(*b)] == Some(n));
        let skin: Vec<V3> = skin.map(|(_, at)| *at).collect();
        let next = kids(n).max_by(|a, b| past[*a].total_cmp(&past[*b]));
        // A trunk goes to the head, or to more of itself, not to an arm or a leg.
        let is_head = |n: usize| Some(n) == head;
        let has_more = |n: usize| kids(n).count() > 1;
        let is_trunk =
            has_more(n) || on(n).is_none() || !is_head(n) && leads_to(n, &kids, &is_head);
        let along_it = kids(n).find(|k| leads_to(*k, &kids, &is_head));
        let along_it = along_it.or_else(|| kids(n).find(|k| leads_to(*k, &kids, &has_more)));
        let to = match along_it.or(next.filter(|_| !is_trunk)) {
            Some(k) => joint(k),
            None => match middle(&skin) {
                Some(middle) => along(middle, along(middle, place, -1.0), 1.0),
                // With no skin to go by, the same way as what it's on.
                None => {
                    let up = on(n).map(|up| along(place, joint(up), -1.0));
                    let way = unit(up.unwrap_or_default(), [0.0, 1.0, 0.0]);
                    along(place, way, LONG * high)
                }
            },
        };
        let up = unit(along(to, place, -1.0), [0.0, 1.0, 0.0]);
        let limb = where_on_limb(n, &on, &kids);
        let is_tail = bones[starts[n]].name.to_ascii_lowercase().contains("tail");
        let is_leg = leads_to(n, &kids, &is_foot);
        // Knees fold back and elbows ahead.
        let folds = if is_leg {
            [0.0, 0.0, -1.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let was = on(n).map(|up_part| unit(along(place, joint(up_part), -1.0), up));
        let bent = was.map_or(0.0, |was| dot(was, up).clamp(-1.0, 1.0).acos().to_degrees());
        let to = match was.filter(|_| limb == 2 && bent > 8.0) {
            // Made a little bent, it folds on that way.
            Some(was) => across(up, was),
            None => folds,
        };
        let mut right = cross(up, to);
        if length(right) < 0.2 {
            right = across([1.0, 0.0, 0.0], up);
        }
        let right = unit(right, [1.0, 0.0, 0.0]);
        let turn = Turn3([right, up, cross(right, up)]);
        let rest = Place3 {
            at: place,
            turn,
            size: 1.0,
        };
        let long = next.map_or(0.0, |k| far(joint(k), place));
        let said = is.limbs.get(&bones[starts[n]].name);
        let (shape, size, at) = body_of(&rest, &skin, long, high, is_trunk);
        let (size, at) = said.map_or((size, at), |said| sized(said, size, at));
        let bends = match limb {
            _ if Some(n) == head => Bends::Any {
                leans: 45.0,
                twists: 50.0,
                about: up,
            },
            _ if is_trunk => Bends::Any {
                leans: 25.0,
                twists: 20.0,
                about: up,
            },
            1 if is_leg => Bends::Any {
                leans: 60.0,
                twists: 20.0,
                about: unit(along(up, [0.0, 0.0, 1.0], 0.7), up),
            },
            1 if !is_tail => Bends::Any {
                leans: 80.0,
                twists: 45.0,
                about: unit(
                    along(along(up, [0.0, 0.0, 1.0], 0.5), [0.0, -1.0, 0.0], 0.3),
                    up,
                ),
            },
            2 if after_it(n, &kids) <= 2 && !is_tail => {
                let bent = if bent > 8.0 { bent } else { 0.0 };
                Bends::Folds([-bent - 3.0, FOLDS - bent])
            }
            _ => Bends::Any {
                leans: 35.0,
                twists: 15.0,
                about: up,
            },
        };
        parts.push(Part3 {
            bone: starts[n],
            on: on(n),
            rest,
            is: shape,
            size,
            at,
            bends: said.and_then(|said| said.bends).unwrap_or(bends),
        });
    }
    parts
}

/// How many parts there are in a row after `n`: a tail has more than a leg.
fn after_it<I: Iterator<Item = usize>>(n: usize, kids: &impl Fn(usize) -> I) -> usize {
    let mut at = n;
    let mut count = 0;
    while let Some(next) = kids(at).next() {
        (at, count) = (next, count + 1);
    }
    count
}

/// Whether the part `n`, or one at the end of it, is what `is_it` says.
fn leads_to<I: Iterator<Item = usize>>(
    n: usize,
    kids: &impl Fn(usize) -> I,
    is_it: &dyn Fn(usize) -> bool,
) -> bool {
    let mut left = vec![n];
    let mut count = 0;
    while let Some(at) = left.pop() {
        if is_it(at) {
            return true;
        }
        left.extend(kids(at));
        count += 1;
        if count > 200 {
            break;
        }
    }
    false
}

/// How far along a limb the part `n` is, 1 being what's on a trunk: 0 for a trunk.
fn where_on_limb<I: Iterator<Item = usize>>(
    n: usize,
    on: &impl Fn(usize) -> Option<usize>,
    kids: &impl Fn(usize) -> I,
) -> usize {
    let mut at = n;
    let mut along = 0;
    while let Some(up) = on(at) {
        along += 1;
        if kids(up).count() > 1 {
            return along;
        }
        at = up;
    }
    along
}

fn middle(skin: &[V3]) -> Option<V3> {
    let sum = skin.iter().fold([0.0; 3], |sum, at| along(sum, *at, 1.0));
    (!skin.is_empty()).then(|| sum.map(|v| v / skin.len() as f32))
}

/// What a part at `rest` with this `skin` is solid as, how big, and where its foot
/// is, `long` being how far the next is.
fn body_of(rest: &Place3, skin: &[V3], long: f32, high: f32, is_trunk: bool) -> (Is3, V3, V3) {
    let least = THINNEST * high;
    if skin.len() < 6 {
        let long = long.max(LONG * high);
        let wide = (long * THICK).max(least);
        return (
            Is3::Pill,
            [2.0 * wide, long.max(2.0 * wide), 2.0 * wide],
            [0.0; 3],
        );
    }
    let own: Vec<V3> = skin.iter().map(|at| rest.into_own(*at)).collect();
    let range = |n: usize| {
        let mut all: Vec<f32> = own.iter().map(|at| at[n]).collect();
        [under(&mut all, 0.04), under(&mut all, 0.96)]
    };
    let [x, mut y, z] = [0, 1, 2].map(range);
    let [wide, deep] = [x, z].map(|[low, high]| (high - low).max(2.0 * least));
    if long > 0.0 && !is_trunk {
        // It ends where the next begins, but for the round of it.
        y[1] = y[1].min(long + 0.25 * wide.min(deep)).max(0.6 * long);
        y[0] = y[0].max(-0.25 * wide.min(deep));
    }
    let tall = (y[1] - y[0]).max(2.0 * least);
    let foot = [(x[0] + x[1]) / 2.0, y[0], (z[0] + z[1]) / 2.0];
    let is_flat = wide.max(deep) > FLAT * wide.min(deep) || wide.min(deep) > tall;
    if is_trunk || is_flat {
        return (Is3::Box, [wide * 0.9, tall, deep * 0.9], foot);
    }
    let round = (wide + deep) / 2.0 * 0.95;
    let tall = tall.max(round);
    (Is3::Pill, [round, tall, round], foot)
}

/// How big a limb of this `size` with its foot `at` is, and where that is then, as
/// it's `said` to be.
fn sized(said: &LimbIs, mut size: V3, mut at: V3) -> (V3, V3) {
    if let Some(thick) = said.thick {
        let by = thick / size[0].max(size[2]).max(1.0e-6);
        (size[0], size[2]) = (size[0] * by, size[2] * by);
    }
    if let Some(long) = said.long {
        // It stays where its bone begins.
        at[1] *= long / size[1].max(1.0e-6);
        size[1] = long;
    }
    (size, at)
}

impl Part3 {
    /// The line down its middle at rest, and how thick it is round that.
    pub(crate) fn core(&self) -> ([V3; 2], f32) {
        let thick = self.size[0].min(self.size[2]).min(self.size[1]) / 2.0;
        let [x, y, z] = self.at;
        let ends = [y + thick, y + self.size[1] - thick];
        (ends.map(|y| self.rest.point([x, y, z])), thick)
    }

    /// Whether it's into `other` as the model's made.
    pub(crate) fn is_into(&self, other: &Self) -> bool {
        let ((a, thick_a), (b, thick_b)) = (self.core(), other.core());
        let apart = (0..=8).flat_map(|n| (0..=8).map(move |m| (n, m)));
        let along =
            |ends: [V3; 2], n: i32| along(ends[0], along(ends[1], ends[0], -1.0), n as f32 / 8.0);
        let apart = apart.map(|(n, m)| far(along(a, n), along(b, m)));
        apart.fold(f32::MAX, f32::min) < 1.15 * (thick_a + thick_b)
    }
}

#[cfg(test)]
#[path = "limbs3_tests.rs"]
mod tests;
