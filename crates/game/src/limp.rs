//! Limp: a skeleton's bones given over to the physics, all of them or only
//! some, each a body joined to its parent's, from the pose and speed they
//! had. Stiff, they pull back towards the animation, as someone staggering
//! does; getting up, they go back to it over a moment.

use crate::body::Body;
use crate::colliders::{Collider, Shape};
use crate::joints::{Is, Joint};
use crate::kinds::Kind;
use crate::skeletons::{Placed, Skeleton};
use crate::world::{EntityId, Transform, World};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The shortest and thinnest a limb is, in pixels.
const LEAST: f32 = 3.0;
/// How thick a limb is for its length, when its bone doesn't say.
pub const THICK: f32 = 0.35;
/// How far a limb bends either way from how its bone's made, in degrees, when
/// its bone doesn't say.
pub const BENDS: f32 = 50.0;
/// How quickly a limb stops spinning by itself.
const SPIN_SLOWS: f32 = 5.0;
/// How long someone limp has fallen by, in seconds: what still hangs from them
/// then rubs in its joints, or it'd swing on and on and keep them awake.
const FALLEN: f32 = 2.0;
/// How hard a limb rubs in its joint, as a share of its weight held out at its
/// length.
const RUBS: f32 = 0.08;
/// How often a second a limb as stiff as can be springs back.
const STIFFEST: f32 = 9.0;
/// How far below it someone getting up looks for ground, in units.
const GROUND: f32 = 3.0;

/// The bones of an entity that are limp.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Limp {
    /// Each limp bone's limb, by the bone's name.
    pub limbs: BTreeMap<String, EntityId>,
    /// All of them are: their entity goes where they go.
    pub whole: bool,
    /// How much they pull back towards the animation, from 0 to 1.
    pub stiff: f32,
    /// How the limbs have the bones turned, in degrees from their parents'
    /// ways.
    pub turns: HashMap<String, f32>,
    /// How long until they go back by themselves, in seconds.
    pub lasts: Option<f32>,
    /// Those loosened for good, which stay so once the rest have gone back.
    pub loose: BTreeSet<String>,
    /// Going back: how long is left and how long it takes, in seconds, and
    /// where its entity comes from and goes.
    pub rising: Option<Rising>,
    /// How long they've been limp, in seconds, since the game was opened.
    pub been: f32,
    /// Where its entity stood when it was last turned as its limbs are, for
    /// one whose limbs all slept by then.
    pub lay: Option<Transform>,
    /// Its collider and its character were on.
    pub was_on: [bool; 2],
}

/// Someone getting up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rising {
    /// Seconds left.
    pub left: f32,
    /// Seconds in all.
    pub over: f32,
    /// Where its entity was, for one all limp.
    pub from: Option<[f32; 2]>,
    /// Where it'll stand.
    pub to: Option<[f32; 2]>,
}

/// Which bones go limp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Which<'a> {
    /// All of them.
    All,
    /// One, and those that hang from it.
    From(&'a str),
    /// One, those that hang from it, and those it hangs from but for the
    /// first: what a blow there takes.
    About(&'a str),
}

/// How the game's skeletons are found, by their files' keys.
pub(crate) type Skeletons<'a> = &'a dyn Fn(&str) -> Option<&'a Skeleton>;

/// `degrees` brought within half a turn of nought.
pub(crate) fn near_nought(degrees: f32) -> f32 {
    degrees - (degrees / 360.0).round() * 360.0
}

impl Limp {
    /// How much the limbs have the bones, from 0 to 1: less and less as they
    /// go back.
    fn share(&self) -> f32 {
        self.rising.map_or(1.0, |r| {
            let left = (r.left / r.over.max(1.0e-3)).clamp(0.0, 1.0);
            left * left * (3.0 - 2.0 * left)
        })
    }

    /// The turn of the bone called `name`, which the animation has at `turn`.
    pub(crate) fn turn(&self, name: &str, turn: f32) -> f32 {
        match self.turns.get(name) {
            Some(own) => turn + near_nought(own - turn) * self.share(),
            None => turn,
        }
    }
}

/// How a bone stands in the world.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stands {
    pub(crate) start: [f32; 2],
    /// Which way it points, in degrees.
    pub(crate) angle: f32,
    /// How long it is, in units.
    pub(crate) long: f32,
}

/// `bone`, posed so on something standing at `placed`, in the world.
pub(crate) fn stands(placed: &Transform, per_unit: f32, bone: &Placed) -> Stands {
    let at = |p: [f32; 2]| {
        let p = p.map(|v| v / per_unit.max(f32::EPSILON));
        placed.then(&Transform::at(p)).position
    };
    let (start, end) = (at(bone.start), at(bone.end));
    let angle = if placed.flip_x {
        180.0 - bone.angle
    } else {
        bone.angle
    };
    Stands {
        start,
        angle: angle + placed.rotation.to_degrees(),
        long: crate::world::length([end[0] - start[0], end[1] - start[1]]),
    }
}

/// `angle` in the world, in degrees, as something standing at `placed` has it.
fn own_angle(placed: &Transform, angle: f32) -> f32 {
    let turned = angle - placed.rotation.to_degrees();
    if placed.flip_x {
        180.0 - turned
    } else {
        turned
    }
}

impl World {
    /// Whether any of `id`'s bones are limp, and not going back.
    pub fn is_limp(&self, id: EntityId) -> bool {
        self.limp_of(id).is_some_and(|l| l.rising.is_none())
    }

    fn limp_of(&self, id: EntityId) -> Option<&Limp> {
        self.get(id)?.skeleton.as_deref()?.limp.as_deref()
    }

    /// The body of `id`'s bone called `bone`, while it's limp.
    pub fn limb(&self, id: EntityId, bone: &str) -> Option<EntityId> {
        let limb = *self.limp_of(id)?.limbs.get(bone)?;
        self.lives(limb).then_some(limb)
    }

    /// Takes `id`'s limbs away, keeping how they had its bones turned.
    pub(crate) fn drop_limbs(&mut self, id: EntityId) {
        let limbs: Vec<EntityId> = self
            .limp_of(id)
            .map(|l| l.limbs.values().copied().collect())
            .unwrap_or_default();
        for limb in limbs {
            self.kin.remove(&limb);
            self.despawn(limb);
        }
    }

    /// Has `id` stand as it's animated, at once: what it had limp stayed in
    /// another level.
    pub(crate) fn stand_up(&mut self, id: EntityId) {
        let Some(entity) = self.get_mut(id) else {
            return;
        };
        let on = entity.skeleton.as_deref_mut();
        let Some(limp) = on.and_then(|on| on.limp.take()) else {
            return;
        };
        if limp.whole {
            let [collides, walks] = limp.was_on;
            if let Some(collider) = entity.collider.as_mut() {
                collider.on = collides;
            }
            if let Some(character) = entity.character.as_deref_mut() {
                character.on = walks;
            }
        }
    }

    /// Has the bones `which` of `id`, which wears `skeleton`, go limp at the
    /// game's `time`, `stiff` from 0 to 1, for `lasts` seconds or until it's
    /// had get up: whether it has such bones.
    #[allow(clippy::too_many_arguments)]
    pub fn go_limp(
        &mut self,
        id: EntityId,
        skeleton: &Skeleton,
        which: Which,
        (mut stiff, mut lasts): (f32, Option<f32>),
        time: f64,
        per_unit: f32,
    ) -> bool {
        match self.limp_of(id).filter(|l| l.whole && which != Which::All) {
            // Getting up, they're on their feet at once, for only some of
            // them to go limp.
            Some(limp) if limp.rising.is_some() => {
                let mut limp = limp.clone();
                limp.rising = limp.rising.map(|r| Rising { left: 0.0, ..r });
                self.rise(id, limp);
            }
            // All limp already, a blow doesn't have them get up.
            Some(limp) => (stiff, lasts) = (limp.stiff, limp.lasts),
            None => {}
        }
        let Some(placed) = self.world_transform(id) else {
            return false;
        };
        let Some(on) = self.get(id).and_then(|e| e.skeleton.as_deref()) else {
            return false;
        };
        let parents = skeleton.parents();
        if let Which::From(name) | Which::About(name) = which
            && skeleton.find(name).is_none()
        {
            return false;
        }
        let is_in = |bone: usize| match which {
            Which::All => true,
            Which::From(name) | Which::About(name) => {
                let Some(from) = skeleton.find(name) else {
                    return false;
                };
                let about = matches!(which, Which::About(_)) && parents[bone].is_some();
                skeleton.is_below(bone, from) || (about && skeleton.is_below(from, bone))
            }
        };
        let mut chosen: Vec<bool> = (0..skeleton.bones.len()).map(is_in).collect();
        let was = on.limp.as_deref().cloned();
        let mut loose = BTreeSet::new();
        if let Some(was) = &was {
            if !was.whole && which != Which::All {
                loose = match was.lasts {
                    Some(_) => was.loose.clone(),
                    None => was.limbs.keys().cloned().collect(),
                };
                if let (None, Some(_)) = (lasts, was.lasts) {
                    let bones = skeleton.bones.iter().zip(&chosen);
                    loose.extend(bones.filter(|(_, c)| **c).map(|(b, _)| b.name.clone()));
                    (stiff, lasts) = (was.stiff, was.lasts);
                }
                if lasts.is_none() {
                    loose.clear();
                }
            }
            // What's limp already stays so.
            for (n, bone) in skeleton.bones.iter().enumerate() {
                chosen[n] |= was.limbs.contains_key(&bone.name);
            }
        }
        if !chosen.contains(&true) {
            return false;
        }
        let whole = matches!(which, Which::All) || was.as_ref().is_some_and(|w| w.whole);
        let pose = skeleton.pose_by_bone(on.turns_by_bone(skeleton, time));
        let speeds: HashMap<String, ([f32; 2], f32)> = was
            .iter()
            .flat_map(|w| &w.limbs)
            .filter_map(|(name, limb)| Some((name.clone(), self.speed_of(*limb)?)))
            .collect();
        let going = self.sets_off(id);
        self.drop_limbs(id);
        let mut limp = Limp {
            whole,
            stiff: stiff.clamp(0.0, 1.0),
            lasts,
            loose,
            was_on: was.as_ref().map_or_else(
                || {
                    let entity = self.get(id);
                    [
                        entity
                            .and_then(|e| e.collider.as_ref())
                            .is_some_and(|c| c.on),
                        entity
                            .and_then(|e| e.character.as_deref())
                            .is_some_and(|c| c.on),
                    ]
                },
                |w| w.was_on,
            ),
            ..Limp::default()
        };
        let mut limbs: Vec<Option<EntityId>> = vec![None; chosen.len()];
        let name = self.get(id).map_or(String::new(), |e| e.name.clone());
        let layers = self
            .get(id)
            .and_then(|e| e.collider.as_ref())
            .map_or(crate::colliders::FIRST_LAYER, |c| c.layers);
        // Parents before what hangs from them.
        let mut order: Vec<usize> = (0..chosen.len()).collect();
        let depth = |mut n: usize| {
            let mut deep = 0;
            while let Some(up) = parents[n].filter(|_| deep < chosen.len()) {
                (n, deep) = (up, deep + 1);
            }
            deep
        };
        order.sort_by_key(|n| (depth(*n), *n));
        let made = skeleton.rest();
        let (mut first, mut first_bone) = (None, None);
        for n in order {
            if !chosen[n] {
                continue;
            }
            let bone = &skeleton.bones[n];
            let at = stands(&placed, per_unit, &pose[n]);
            let pixels = placed.scale.abs() / per_unit.max(f32::EPSILON);
            let long = at.long.max(LEAST * pixels);
            let thick = bone.thick.unwrap_or(bone.length * THICK).max(LEAST) * pixels;
            let limb = self.spawn(
                &format!("{name}{}", bone.name),
                Transform {
                    position: at.start,
                    rotation: at.angle.to_radians(),
                    ..Transform::default()
                },
            );
            let up = parents[n].and_then(|up| limbs[up]);
            let joint = match (up, whole, first) {
                (Some(up), ..) => self.pinned(up, at.start),
                (None, false, _) => self.pinned(id, at.start),
                (None, true, Some(first)) => self.pinned(first, at.start),
                (None, true, None) => None,
            };
            let [low, high] = bone.bends.unwrap_or([-BENDS, BENDS]);
            // From how it's made, as limits are from how it stands now.
            let from = |n: Option<usize>| n.map_or((0.0, 0.0), |n| (pose[n].angle, made[n].angle));
            let (by, was_by) = from(parents[n].or(first_bone.filter(|_| whole)));
            let bent = near_nought((pose[n].angle - by) - (made[n].angle - was_by));
            let limits = [low.min(high) - bent, high.max(low) - bent];
            let limits = if placed.flip_x {
                [-limits[1], -limits[0]]
            } else {
                limits
            };
            let (moving, spinning) = speeds.get(&bone.name).copied().unwrap_or(going);
            let stiff = if limp.loose.contains(&bone.name) {
                0.0
            } else {
                stiff
            };
            if let Some(entity) = self.get_mut(limb) {
                entity.collider = Some(Collider {
                    turns: true,
                    layers,
                    ..Collider::solid(Shape::Pill {
                        size: [long + thick * 0.5, thick],
                        offset: [long / 2.0, 0.0],
                    })
                });
                entity.body = Some(Box::new(Body {
                    moving,
                    spinning,
                    spin_slows: SPIN_SLOWS,
                    ..Body::default()
                }));
                entity.joint = joint.map(|joint| {
                    Box::new(Joint {
                        limits: Some([limits[0].min(0.0), limits[1].max(0.0)]),
                        springs: (stiff > 0.0).then_some([1.0 + stiff * STIFFEST, 0.8]),
                        ..joint
                    })
                });
            }
            self.kin.insert(limb, id);
            limbs[n] = Some(limb);
            first = first.or(Some(limb));
            first_bone = first_bone.or(Some(n));
            limp.limbs.insert(bone.name.clone(), limb);
        }
        let limbs_of = limp.limbs.clone();
        for (name, _) in limbs_of {
            let at = skeleton.find(&name).unwrap_or(0);
            let up = parents[at].map_or(0.0, |p| pose[p].angle);
            limp.turns.insert(name, pose[at].angle - up);
        }
        if let Some(entity) = self.get_mut(id) {
            if whole {
                if let Some(collider) = entity.collider.as_mut() {
                    collider.on = false;
                }
                if let Some(character) = entity.character.as_deref_mut() {
                    character.on = false;
                    character.stop();
                }
                if let Some(body) = entity.body.as_deref_mut() {
                    (body.moving, body.spinning) = ([0.0, 0.0], 0.0);
                }
            }
            if let Some(on) = entity.skeleton.as_deref_mut() {
                on.limp = Some(Box::new(limp));
            }
        }
        true
    }

    /// How fast `id` would go on, and spin: for a character that runs, with
    /// what pushes it, even since its last move.
    fn sets_off(&self, id: EntityId) -> ([f32; 2], f32) {
        let entity = self
            .get(id)
            .filter(|e| e.body.is_none() && e.walk.is_none());
        let character = entity.and_then(|e| e.character.as_deref());
        let Some(c) = character.filter(|c| c.on) else {
            return self.speed_of(id).unwrap_or_default();
        };
        let carried = self.feet.get(&id).map_or([0.0, 0.0], |f| f.carried);
        let own = c.going();
        ([0, 1].map(|n| own[n] + carried[n]), 0.0)
    }

    /// A pin that joins something standing at `at` to `to` there.
    fn pinned(&self, to: EntityId, at: [f32; 2]) -> Option<Joint> {
        let there = self.world_transform(to)?.into_local(at);
        Some(Joint {
            to: Some(to),
            there: Some(there),
            ..Joint::new(Is::Pin)
        })
    }

    /// Has `id`'s limp bones go back to its animation over `over` seconds, on
    /// its feet where it lies: whether it was limp.
    pub fn get_up(&mut self, id: EntityId, over: f32, per_unit: f32) -> bool {
        let Some(limp) = self.limp_of(id).filter(|l| l.rising.is_none()).cloned() else {
            return false;
        };
        let from = self.world_transform(id).map(|t| t.position);
        let lies = {
            // Under the middle of its limbs.
            let places: Vec<[f32; 2]> = limp
                .limbs
                .values()
                .filter_map(|l| self.middle_of(*l, per_unit))
                .collect();
            let count = places.len().max(1) as f32;
            let sum = places
                .iter()
                .fold([0.0, 0.0], |sum, p| [sum[0] + p[0], sum[1] + p[1]]);
            (!places.is_empty()).then(|| sum.map(|v| v / count))
        };
        self.drop_limbs(id);
        let to = lies.filter(|_| limp.whole).map(|at| {
            let looking = crate::asking::Looking {
                caster: Some(id),
                ..crate::asking::Looking::default()
            };
            let point = crate::asking::Asked::Point([at[0], at[1] + 0.2]);
            let met = self.sweep_all(&point, [0.0, -GROUND], &looking, per_unit);
            met.first()
                .map_or(at, |hit| [at[0], at[1] + 0.2 - hit.distance])
        });
        let rising = Rising {
            left: over.max(0.01),
            over: over.max(0.01),
            from: from.filter(|_| limp.whole),
            to,
        };
        let on = self.get_mut(id).and_then(|e| e.skeleton.as_deref_mut());
        if let Some(limp) = on.and_then(|on| on.limp.as_deref_mut()) {
            limp.limbs.clear();
            limp.lasts = None;
            limp.rising = Some(rising);
        }
        true
    }

    /// Before the physics steps: holds what's partly limp to its animation,
    /// and has stiff limbs pull towards it.
    pub(crate) fn hold_limbs(&mut self, skeletons: Skeletons, time: f64, per_unit: f32) {
        for id in self.having(Kind::Limp) {
            let Some((on, placed)) = self
                .get(id)
                .and_then(|e| e.skeleton.as_deref())
                .zip(self.world_transform(id))
            else {
                continue;
            };
            let (Some(limp), Some(skeleton)) = (on.limp.as_deref(), skeletons(&on.file)) else {
                continue;
            };
            if limp.rising.is_some() {
                continue;
            }
            if limp.whole && limp.stiff <= 0.0 {
                if limp.been >= FALLEN {
                    self.rub_limbs(limp.limbs.values().copied().collect());
                }
                continue;
            }
            let animated = crate::skeletons::OnEntity {
                limp: None,
                ..on.clone()
            };
            let parents = skeleton.parents();
            let pose = skeleton.pose_by_bone(animated.turns_by_bone(skeleton, time));
            let limbs = limp.limbs.clone();
            let (whole, stiff) = (limp.whole, limp.stiff);
            for (name, limb) in &limbs {
                let Some(n) = skeleton.find(name) else {
                    continue;
                };
                let held_by = parents[n].filter(|p| limbs.contains_key(&skeleton.bones[*p].name));
                let own = stands(&placed, per_unit, &pose[n]);
                let up = held_by.map(|p| stands(&placed, per_unit, &pose[p]).angle);
                let there = (held_by.is_none() && !whole).then(|| placed.into_local(own.start));
                let Some(joint) = self.get(*limb).and_then(|e| e.joint.as_deref()) else {
                    continue;
                };
                let mut now = joint.clone();
                if let (Some(there), Some(held)) = (there, now.held.as_mut()) {
                    held.there = there;
                }
                if stiff > 0.0
                    && let Some(held) = now.held
                {
                    // Where the animation has it, from how it was joined.
                    let wanted = own.angle - up.unwrap_or(0.0) - held.angle.to_degrees();
                    let turned = held.turned.to_degrees();
                    now.rest = turned + near_nought(wanted - turned);
                }
                if now != *joint
                    && let Some(kept) = self.get_mut(*limb).and_then(|e| e.joint.as_mut())
                {
                    **kept = now;
                }
            }
        }
    }

    /// Has `limbs`, those awake, rub in their joints if they don't yet.
    fn rub_limbs(&mut self, limbs: Vec<EntityId>) {
        let pull = crate::world::length(self.gravity());
        for limb in limbs {
            let Some(entity) = self.get(limb) else {
                continue;
            };
            let swings =
                !self.sleeps(limb) && entity.joint.as_ref().is_some_and(|j| j.motor.is_none());
            let long = match entity.collider.as_ref().map(|c| &c.shape) {
                Some(Shape::Pill { size, .. }) if swings => size[0],
                _ => continue,
            };
            let weight = self.weight_of(limb).map_or(0.0, |(weight, _)| weight);
            if let Some(joint) = self.get_mut(limb).and_then(|e| e.joint.as_mut()) {
                joint.motor = Some([0.0, weight * pull * long * RUBS]);
            }
        }
    }

    /// After the physics steps: turns the bones as their limbs are, takes
    /// their entities along, and brings those getting up back to their
    /// animation, over a tick of `seconds`. Whose bones moved.
    pub(crate) fn follow_limbs(
        &mut self,
        skeletons: Skeletons,
        time: f64,
        seconds: f32,
        per_unit: f32,
    ) -> Vec<EntityId> {
        // Limbs whose entity's gone go too.
        let lost: Vec<EntityId> = (self.kin.iter())
            .filter(|(limb, id)| !self.lives(**id) || !self.lives(**limb))
            .map(|(limb, _)| *limb)
            .collect();
        for limb in lost {
            self.kin.remove(&limb);
            if self.lives(limb) {
                self.despawn(limb);
            }
        }
        let mut moved = Vec::new();
        for id in self.having(Kind::Limp) {
            if !self.runs(id) || self.lies_still(id) {
                continue;
            }
            let Some(mut limp) = self.limp_of(id).cloned() else {
                continue;
            };
            moved.push(id);
            limp.been += seconds;
            if let Some(mut rising) = limp.rising {
                rising.left -= seconds;
                limp.rising = Some(rising);
                self.rise(id, limp);
                continue;
            }
            if let Some(left) = &mut limp.lasts {
                *left -= seconds;
                if *left <= 0.0 {
                    if !limp.whole && !limp.loose.is_empty() {
                        self.keep_loose(id, skeletons, time, per_unit);
                        continue;
                    }
                    self.get_up(id, 0.3, per_unit);
                    continue;
                }
            }
            self.follow_own_limbs(id, limp, skeletons, time, per_unit);
        }
        moved
    }

    /// Has only those of `id`'s bones loosened for good stay limp.
    fn keep_loose(&mut self, id: EntityId, skeletons: Skeletons, time: f64, per_unit: f32) {
        let on = self.get_mut(id).and_then(|e| e.skeleton.as_deref_mut());
        let Some((skeleton, limp)) =
            on.and_then(|on| Some((skeletons(&on.file)?, on.limp.as_deref_mut()?)))
        else {
            return;
        };
        let loose = std::mem::take(&mut limp.loose);
        limp.lasts = None;
        limp.turns.retain(|bone, _| loose.contains(bone));
        let kept = std::mem::take(&mut limp.limbs);
        let (stay, go) = kept.into_iter().partition(|(bone, _)| loose.contains(bone));
        limp.limbs = stay;
        let go: BTreeMap<String, EntityId> = go;
        for limb in go.into_values() {
            self.kin.remove(&limb);
            self.despawn(limb);
        }
        // Joined anew to the bones that are the animation's again.
        if let Some(bone) = loose.first() {
            self.go_limp(id, skeleton, Which::From(bone), (0.0, None), time, per_unit);
        }
    }

    /// Whether all of `id` is limp and asleep, and it's already as its limbs
    /// lie.
    fn lies_still(&self, id: EntityId) -> bool {
        self.limp_of(id).is_some_and(|l| {
            l.whole
                && l.rising.is_none()
                && l.lasts.is_none()
                && l.lay.is_some()
                && l.lay == self.world_transform(id)
                && l.limbs.values().all(|limb| self.sleeps(*limb))
        })
    }

    /// Whether `id` has a body that's asleep.
    fn sleeps(&self, id: EntityId) -> bool {
        let body = self.get(id).and_then(|e| e.body.as_deref());
        body.is_some_and(|b| b.asleep)
    }

    /// Has the physics go on by itself for a tick of `seconds` at the game's
    /// `time`, with whoever's limp and what breaks: no one walks, and no game
    /// code runs.
    pub fn step_alone<'a>(
        &mut self,
        skeletons: &'a dyn Fn(&str) -> Option<&'a Skeleton>,
        time: f64,
        seconds: f32,
        per_unit: f32,
    ) {
        self.hold_limbs(skeletons, time, per_unit);
        self.step_bodies(seconds, per_unit);
        self.follow_limbs(skeletons, time, seconds, per_unit);
        let broke = self.break_due(seconds, per_unit);
        for id in broke.broken.into_iter().chain(broke.faded) {
            self.despawn(id);
        }
    }

    /// `id`, getting up, a moment on.
    fn rise(&mut self, id: EntityId, limp: Limp) {
        let done = limp.rising.is_none_or(|r| r.left <= 0.0);
        if let Some(Rising {
            from: Some(from),
            to: Some(to),
            ..
        }) = limp.rising
        {
            let share = if done { 0.0 } else { limp.share() };
            let at = [0, 1].map(|n| to[n] + (from[n] - to[n]) * share);
            if let Some(placed) = self.world_transform(id) {
                self.stand_at(
                    id,
                    &Transform {
                        position: at,
                        ..placed
                    },
                );
            }
        }
        let [collides, walks] = limp.was_on;
        if let Some(entity) = self.get_mut(id) {
            if done && limp.whole {
                if let Some(collider) = entity.collider.as_mut() {
                    collider.on = collides;
                }
                if let Some(character) = entity.character.as_deref_mut() {
                    character.on = walks;
                }
            }
            if let Some(on) = entity.skeleton.as_deref_mut() {
                on.limp = (!done).then(|| Box::new(limp));
            }
        }
    }

    /// Turns `id`'s bones as its limbs are, and takes it where they go.
    fn follow_own_limbs(
        &mut self,
        id: EntityId,
        mut limp: Limp,
        skeletons: Skeletons,
        time: f64,
        per_unit: f32,
    ) {
        let Some((entity, placed)) = self.get(id).zip(self.world_transform(id)) else {
            return;
        };
        let Some(on) = entity.skeleton.as_deref() else {
            return;
        };
        let Some(skeleton) = skeletons(&on.file) else {
            return;
        };
        limp.limbs.retain(|_, limb| self.lives(*limb));
        let animated = crate::skeletons::OnEntity {
            limp: None,
            ..on.clone()
        };
        let mut turns = animated.turns_by_bone(skeleton, time);
        let pose = skeleton.pose_by_bone(turns.clone());
        let parents = skeleton.parents();
        // Each bone's own way, by its limb if it has one.
        let angle = |n: usize| {
            let limb = limp.limbs.get(&skeleton.bones[n].name)?;
            let turned = self.world_transform(*limb)?.rotation.to_degrees();
            Some(own_angle(&placed, turned))
        };
        for (n, turn) in turns.iter_mut().enumerate() {
            let Some(own) = angle(n) else {
                continue;
            };
            let up = parents[n].map_or(0.0, |p| angle(p).unwrap_or(pose[p].angle));
            *turn = near_nought(own - up);
            limp.turns.insert(skeleton.bones[n].name.clone(), *turn);
        }
        if limp.whole {
            // Its first bone starts where its limb does.
            let root = (0..turns.len()).find(|n| {
                parents[*n].is_none() && limp.limbs.contains_key(&skeleton.bones[*n].name)
            });
            let root = root.and_then(|n| {
                let limb = limp.limbs.get(&skeleton.bones[n].name)?;
                Some((n, self.world_transform(*limb)?.position))
            });
            if let Some((n, at)) = root {
                let now = stands(&placed, per_unit, &skeleton.pose_by_bone(turns.clone())[n]);
                let to = [0, 1].map(|x| placed.position[x] + at[x] - now.start[x]);
                self.stand_at(
                    id,
                    &Transform {
                        position: to,
                        ..placed
                    },
                );
            }
        }
        let all_sleep = limp.limbs.values().all(|limb| self.sleeps(*limb));
        limp.lay = self.world_transform(id).filter(|_| all_sleep);
        if let Some(on) = self.get_mut(id).and_then(|e| e.skeleton.as_deref_mut()) {
            on.limp = (!limp.limbs.is_empty()).then(|| Box::new(limp));
        }
    }
}

#[cfg(test)]
#[path = "limp_tests.rs"]
pub(crate) mod tests;
