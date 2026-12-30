//! Limp, in a 3D level: the parts of a model's skeleton given over to the
//! physics, all of them or only some, each a body joined to the one it's on, from
//! the pose and the speed it had. Stiff, they pull back towards the animation, as
//! someone staggering does; getting up, they go back to it over a moment.

use crate::bodies3::turn_of;
use crate::fastened3::rows_turn;
use crate::in3d::{In3d, Is3, Known3, Place3, Turn3, V3, along, dot, length};
use crate::joints::{Is, Joint};
use crate::joints3::{Held3, Solid};
use crate::kinds::Kind;
use crate::limbs3::{Bends, Part3};
use crate::limp::Which;
use crate::moves3::{Moves3, after, back, root_spin, spin};
use crate::reaching3::{across, unit};
use crate::solid3::{Body3, Collider3, Going3, HEAVY};
use crate::world::{EntityId, Transform, World};
use models::{Pose, Rows, Spin};
use physics3d::maths::{Turn, V3 as Way};
use physics3d::walker::upright;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How quickly a limb stops spinning by itself.
const SPIN_SLOWS: f32 = 1.5;
/// How hard a limb of someone as stiff as can be rubs in its joint, as a share of
/// its weight held out at its length.
const RUBS: f32 = 0.5;
/// How much harder it rubs once it has fallen, to come to rest.
const RUBS_THEN: f32 = 5.0;
/// How long someone limp has fallen by, in seconds.
const FALLEN: f32 = 1.5;
/// How soon a limb as stiff as can be is back where its animation has it, a
/// second: higher is sooner.
const STIFFEST: f32 = 30.0;
/// The fastest a limb spins back, in radians a second.
const BACK: f32 = 25.0;
/// How stiff someone staggering is.
const STAGGERS: f32 = 0.25;
/// How far under it someone getting up looks for ground, in metres.
const GROUND: f32 = 2.0;
/// What a cubic metre of a limb weighs, for one with no weight of its own.
const FLESH: f32 = 1.0;

/// What a limb of someone limp is solid as: it isn't drawn, as its model is.
#[derive(Debug, Clone, PartialEq)]
pub struct Limb3 {
    /// Its shape.
    pub is: Is3,
    /// How big.
    pub size: V3,
    /// Where the foot of it is, from its own place.
    pub at: V3,
    /// The limbs it's into as its model's made: it never meets them.
    pub never: Vec<EntityId>,
}

/// One limb of someone limp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Own {
    /// The bone it's called by.
    bone: String,
    /// Its body, while the game's going.
    #[serde(skip)]
    body: Option<EntityId>,
    /// Where it is in the level, and how it's turned.
    at: V3,
    turn: [V3; 3],
    /// How fast it goes and spins.
    moving: V3,
    spinning: V3,
    /// It's held where its animation has it, for what's on it to hang from.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    led: bool,
    /// How its bone lies on it.
    #[serde(skip)]
    bone_in: Spin,
    /// Where it was a tick ago and is now, in its model.
    #[serde(skip)]
    own: Option<[(V3, Spin); 2]>,
}

impl Own {
    fn place(&self) -> Place3 {
        Place3 {
            at: self.at,
            turn: Turn3(self.turn),
            size: 1.0,
        }
    }

    fn put(&mut self, place: &Place3) {
        (self.at, self.turn) = (place.at, place.turn.0);
    }
}

/// How a model's limp.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Limp3 {
    limbs: Vec<Own>,
    /// All of it is.
    whole: bool,
    /// How much it pulls back towards its animation, from 0 to 1.
    stiff: f32,
    /// How long until it goes back by itself, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    lasts: Option<f32>,
    /// Going back: how long is left, and how long it takes, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    rising: Option<[f32; 2]>,
    /// How long it's been, in seconds.
    been: f32,
    /// What it had switched on, that's off while it's all limp: its own collider,
    /// and that of what it's on.
    was_on: [bool; 2],
    /// How long the last tick was.
    #[serde(skip)]
    tick: f32,
    /// It lies still, and when it or any of its limbs last changed then: nothing's to
    /// be done for it till one does.
    #[serde(skip)]
    lies: Option<u64>,
}

impl Limp3 {
    /// Whether it's made of numbers.
    pub(crate) fn is_fine(&self) -> bool {
        let own = |limb: &Own| {
            let turn = limb.turn.iter().flatten();
            let mut all = turn
                .chain(&limb.at)
                .chain(&limb.moving)
                .chain(&limb.spinning);
            all.all(|v| v.is_finite())
        };
        self.limbs.iter().all(own)
    }

    /// How much its limbs have it, `ago` of the last tick ago: less and less as
    /// it gets up.
    fn share(&self, ago: f32) -> f32 {
        self.rising.map_or(1.0, |[left, over]| {
            let left = (left + ago * self.tick) / over.max(1.0e-3);
            let left = left.clamp(0.0, 1.0);
            left * left * (3.0 - 2.0 * left)
        })
    }

    /// Whether all of it is limp, and stays so for now.
    pub(crate) fn is_all(&self) -> bool {
        self.whole && self.rising.is_none()
    }

    /// Has the bones of `pose` be where its limbs have them, `late` seconds ago.
    pub(crate) fn pose(&self, moves: &Moves3, pose: &mut Pose, late: f32) {
        let ago = (late / self.tick.max(1.0e-6)).clamp(0.0, 1.0);
        let share = self.share(ago);
        let skeleton = &moves.skeleton;
        let mut has: Vec<Option<&Own>> = vec![None; skeleton.bones.len()];
        for limb in self.limbs.iter().filter(|limb| !limb.led) {
            if let Some(bone) = moves.bone(&limb.bone) {
                has[bone] = Some(limb);
            }
        }
        let mut places: Vec<Rows> = Vec::with_capacity(has.len());
        let mut is_first = self.whole;
        for (n, bone) in skeleton.bones.iter().enumerate() {
            let under = bone.on.and_then(|on| places.get(on));
            let under = *under.unwrap_or(&skeleton.root);
            if let Some((limb, [was, now])) = has[n].and_then(|l| Some((l, l.own?))) {
                let turn = models::turned(now.1, was.1, ago);
                let own = after(back(root_spin(&under)), after(turn, limb.bone_in));
                pose[n].turn = models::turned(pose[n].turn, own, share);
                // The first goes where its limb goes, and the rest are on it.
                if std::mem::take(&mut is_first) {
                    let at = along(now.0, along(was.0, now.0, -1.0), ago);
                    let from = along(at, under.map(|row| row[3]), -1.0);
                    for (way, now) in pose[n].at.iter_mut().enumerate() {
                        let way = under.map(|row| row[way]);
                        let own = dot(way, from) / dot(way, way).max(1.0e-12);
                        *now += (own - *now) * share;
                    }
                }
            }
            places.push(models::after(&under, &pose[n].rows()));
        }
    }
}

/// How something turned as `turn` lies on something turned as `on`.
fn seen_from(turn: &Turn3, on: &Turn3) -> Turn3 {
    on.undone().then(turn)
}

fn of_physics(turn: Turn) -> Turn3 {
    Turn3(turn.table().ways.map(Way::three))
}

/// The joint that holds `part` to `on`, the limb of the part it's on, as its
/// model's made and `size` times as big.
fn joint_of(part: &Part3, up: &Part3, on: EntityId, size: f32, rubs: f32) -> Joint {
    let there = up.rest.turn.back(along(part.rest.at, up.rest.at, -1.0));
    let there = there.map(|v| v * size);
    let (is, about, lies, limits, swings, stiff, motor) = match part.bends {
        Bends::Any {
            leans,
            twists,
            about,
        } => {
            let to = upright(Way::of(part.rest.turn.0[1]), Way::of(about));
            let lies = of_physics(to).then(&part.rest.turn);
            let limits = [-twists, twists];
            let about_y = crate::joints3::About::Y;
            (Is::Ball, about_y, lies, limits, Some(leans), rubs, None)
        }
        Bends::Folds(limits) => {
            let x = Way::of([1.0, 0.0, 0.0]);
            let lies = part.rest.turn.then(&of_physics(upright(Way::UP, x)));
            let motor = Some([0.0, rubs]);
            let about_x = crate::joints3::About::X;
            (Is::Pin, about_x, lies, limits, None, 0.0, motor)
        }
        Bends::Not => {
            let about_y = crate::joints3::About::Y;
            (Is::Weld, about_y, part.rest.turn, [0.0; 2], None, 0.0, None)
        }
    };
    let lay = turn_of(&seen_from(&lies, &up.rest.turn));
    Joint {
        to: Some(on),
        limits: (is != Is::Weld).then_some(limits),
        motor,
        solid: Some(Box::new(Solid {
            about,
            swings,
            stiff,
            held: Some(Held3 {
                there,
                lay: [lay.v.x, lay.v.y, lay.v.z, lay.w],
                long: 0.01,
                turned: 0.0,
            }),
            ..Solid::default()
        })),
        ..Joint::new(is)
    }
}

/// The turn from how `from` is turned to how `to` is, as the way it's about and
/// how far, in radians.
fn turn_between(from: &Turn3, to: &Turn3) -> V3 {
    let by = turn_of(&to.then(&from.undone()));
    by.as_way().three()
}

impl World {
    /// The model `id` shows, or the first it has on it, that has bones.
    pub(crate) fn limp_model3(&self, id: EntityId) -> Option<EntityId> {
        let mut left = vec![id];
        while let Some(id) = left.pop() {
            if self.moves3(id).is_some() {
                return Some(id);
            }
            left.extend(self.get(id)?.children().iter().rev());
        }
        None
    }

    fn limp_of3(&self, model: EntityId) -> Option<&Limp3> {
        let model = self.in3d(model)?.model.as_ref()?;
        model.playing.as_deref()?.limp.as_deref()
    }

    /// When the limp model `model` or any of its limbs last changed.
    fn last_changed3(&self, model: EntityId) -> Option<u64> {
        let limbs = self.limp_of3(model)?.limbs.iter();
        // What the physics wakes or moves, it changes.
        let limbs = limbs.filter_map(|limb| Some(self.stamps.of(limb.body?.slot())));
        Some(limbs.fold(self.stamp3(model)?, u64::max))
    }

    /// Whether the model `model` lies limp just as it did a tick ago.
    pub(crate) fn lies_still3(&self, model: EntityId) -> bool {
        let lies = self.limp_of3(model).and_then(|limp| limp.lies);
        lies.is_some() && lies == self.last_changed3(model)
    }

    /// Notes that the limp model `model` lies still, if from now on it does.
    fn lie_still3(&mut self, model: EntityId) {
        let is_asleep = |body: EntityId| {
            let going = self.in3d(body).and_then(|is| is.body.as_ref()?.going);
            going.is_some_and(|going| going.asleep)
        };
        let is_done = |limp: &Limp3| {
            let still = |limb: &Own| {
                let is_put = limb.own.is_some_and(|[was, now]| was == now);
                is_put && limb.body.is_some_and(is_asleep)
            };
            let falls = limp.is_all() && limp.stiff <= 0.0 && limp.lasts.is_none();
            falls && limp.been >= FALLEN && limp.limbs.iter().all(still)
        };
        if self.grips3.contains_key(&model) || !self.limp_of3(model).is_some_and(is_done) {
            return;
        }
        let since = self.last_changed3(model);
        let is = self.state_mut(model).and_then(|e| e.in3d.as_deref_mut());
        let playing = is.and_then(|is| is.model.as_mut()?.playing.as_deref_mut());
        // What it still reaches for or watches has yet to be let go of.
        let playing = playing.filter(|playing| playing.reaching.is_none());
        if let Some(limp) = playing.and_then(|playing| playing.limp.as_deref_mut()) {
            limp.lies = since;
        }
    }

    /// Whether all of the model `model` is limp, and stays so for now.
    pub(crate) fn is_all_limp3(&self, model: EntityId) -> bool {
        self.limp_of3(model).is_some_and(Limp3::is_all)
    }

    /// Whether any of `id`'s bones are limp, and not going back.
    pub fn is_limp3(&self, id: EntityId) -> bool {
        let limp = self.limp_model3(id).and_then(|id| self.limp_of3(id));
        limp.is_some_and(|limp| limp.rising.is_none())
    }

    /// The body of `id`'s bone called `bone`, while it's limp: that of the part
    /// it's in.
    pub fn limb3(&self, id: EntityId, bone: &str) -> Option<EntityId> {
        let model = self.limp_model3(id)?;
        let moves = self.moves3(model)?;
        let limp = self.limp_of3(model)?;
        let mut at = moves.bone(bone);
        while let Some(n) = at {
            let bone = &moves.skeleton.bones[n];
            let limb = limp.limbs.iter().find(|l| l.bone == bone.name && !l.led);
            if let Some(body) = limb.and_then(|limb| limb.body) {
                return self.lives(body).then_some(body);
            }
            at = bone.on;
        }
        None
    }

    /// What goes where the model `model` goes when it's all limp: the character
    /// it's on, or itself.
    fn goes_with3(&self, model: EntityId) -> EntityId {
        let mut on = Some(model);
        while let Some(id) = on {
            if self.is_character3(id) {
                return id;
            }
            on = self.get(id).and_then(|entity| entity.parent());
        }
        model
    }

    /// Switches the character `goes` is, and the colliders of it and of `model`,
    /// off while it's `limp`, and back as they `were`: how they were.
    fn give_over3(
        &mut self,
        (goes, model): (EntityId, EntityId),
        limp: bool,
        were: [bool; 2],
    ) -> [bool; 2] {
        let mut now = [false; 2];
        for (n, id) in [goes, model].into_iter().enumerate() {
            let Some(is) = self.get_mut(id).and_then(|e| e.in3d.as_deref_mut()) else {
                continue;
            };
            if n == 0
                && let Some(character) = is.character.as_deref_mut()
            {
                let goes = character.going.get_or_insert_default();
                (goes.limp, goes.moving, goes.ground) = (limp, [0.0; 3], false);
            }
            if let Some(collider) = is.collider.as_mut() {
                now[n] = !collider.off;
                collider.off = limp || !were[n];
            }
        }
        now
    }

    /// Has the bones `which` of `id` go limp, `stiff` from 0 to 1, for `lasts`
    /// seconds or until it's had get up.
    pub fn go_limp3(
        &mut self,
        id: EntityId,
        which: Which<'_>,
        stiff: f32,
        lasts: Option<f32>,
    ) -> Result<(), String> {
        let name = self.get(id).map_or("It".to_string(), |e| e.name.clone());
        let Some(model) = self.limp_model3(id) else {
            return Err(format!(
                "{name} has no model with bones, so it can't go limp."
            ));
        };
        let known = self.known3(model).cloned();
        let Some((moves, place)) = known
            .as_ref()
            .and_then(|known| known.moves.as_deref())
            .zip(self.place3(model))
        else {
            return Ok(());
        };
        let parts = known.as_ref().map_or(&[][..], Known3::parts);
        if parts.is_empty() {
            return Err(format!("{name}'s bones are too short to go limp."));
        }
        let part_of = |bone: &str| {
            let mut at = moves.bone(bone);
            while let Some(n) = at {
                if let Some(part) = parts.iter().position(|part| part.bone == n) {
                    return Some(part);
                }
                at = moves.skeleton.bones[n].on;
            }
            None
        };
        let is_on = |mut part: usize, of: usize| {
            while part != of {
                match parts[part].on {
                    Some(on) => part = on,
                    None => return false,
                }
            }
            true
        };
        let mut chosen = match which {
            Which::All => vec![true; parts.len()],
            Which::From(bone) | Which::About(bone) => {
                self.check_bone3(model, bone)?;
                let Some(from) = part_of(bone) else {
                    return Err(format!(
                        "{name}'s {bone} is under none of what goes limp: choose a bone nearer its hands, feet or head."
                    ));
                };
                let about = matches!(which, Which::About(_));
                let all = 0..parts.len();
                let up = |n: usize| about && parts[n].on.is_some() && is_on(from, n);
                all.map(|n| is_on(n, from) || up(n)).collect()
            }
        };
        let was = self.limp_of3(model).cloned();
        if let Some(was) = was.as_ref().filter(|was| was.rising.is_none()) {
            for limb in was.limbs.iter().filter(|limb| !limb.led) {
                if let Some(part) = part_of(&limb.bone) {
                    chosen[part] = true;
                }
            }
        }
        let whole = chosen.iter().all(|c| *c);
        let mut limp = Limp3 {
            whole,
            stiff: stiff.clamp(0.0, 1.0),
            lasts,
            ..Limp3::default()
        };
        if let Some(was) = was.as_ref().filter(|was| was.rising.is_none()) {
            // One who only had an arm limp falls from now on.
            limp.been = if whole && !was.whole { 0.0 } else { was.been };
            limp.was_on = was.was_on;
            // All limp already, a blow doesn't have it get up.
            if was.whole {
                (limp.stiff, limp.lasts) = (was.stiff, was.lasts);
            }
        }
        limp.limbs = self.limbs_now3(model, &place, (moves, parts), &chosen);
        let goes = self.goes_with3(model);
        if whole
            && was
                .as_ref()
                .is_none_or(|was| !was.whole || was.rising.is_some())
        {
            limp.was_on = self.give_over3((goes, model), true, [true; 2]);
        }
        self.drop_limbs3(model);
        if let Some(playing) = self.playing3(model) {
            playing.limp = Some(Box::new(limp));
        }
        self.give_limbs3(model);
        self.see_limbs3(model, true);
        Ok(())
    }

    /// Knocks the bone `bone` of `id` by `blow`, in tonnes and metres a second: it and
    /// those round it bend, and go back to its animation over `seconds`.
    pub fn stagger3(
        &mut self,
        id: EntityId,
        bone: &str,
        blow: V3,
        seconds: f32,
    ) -> Result<(), String> {
        let over = seconds.max(0.05);
        self.go_limp3(id, Which::About(bone), STAGGERS, Some(over))?;
        if let Some(limb) = self.limb3(id, bone) {
            self.knock3(limb, blow, None, crate::body_calls3::Hits::Once);
        }
        Ok(())
    }

    /// The limbs the `chosen` of `parts` are, and what they hang from, where the
    /// model `model` at `place` has them and going as fast as they do.
    fn limbs_now3(
        &self,
        model: EntityId,
        place: &Place3,
        (moves, parts): (&Moves3, &[Part3]),
        chosen: &[bool],
    ) -> Vec<Own> {
        let tick = if self.tick > 0.0 {
            self.tick
        } else {
            1.0 / 60.0
        };
        let skeleton = &moves.skeleton;
        let pose = |ago: f32| {
            let pose = self.pose3(model, ago);
            skeleton.places(&pose.unwrap_or_else(|| skeleton.rest()))
        };
        let (now, was) = (pose(0.0), pose(tick));
        let old = self.limp_of3(model);
        let going = self.sets_off3(model);
        let mut limbs = Vec::new();
        for (n, part) in parts.iter().enumerate() {
            let hangs = parts.iter().zip(chosen);
            let holds = !chosen[n] && hangs.into_iter().any(|(p, c)| *c && p.on == Some(n));
            if !chosen[n] && !holds {
                continue;
            }
            let bone = &skeleton.bones[part.bone].name;
            let old = old.and_then(|old| old.limbs.iter().find(|l| l.bone == *bone));
            let stands = |places: &[Rows]| self::stands(moves, part, places, place);
            let is = stands(&now);
            let by = stands(&was);
            let mut own = Own {
                bone: bone.clone(),
                body: None,
                at: is.at,
                turn: is.turn.0,
                moving: along(going, along(is.at, by.at, -1.0), 1.0 / tick),
                spinning: turn_between(&by.turn, &is.turn).map(|v| v / tick),
                led: holds,
                bone_in: bone_in(moves, part),
                own: None,
            };
            // One that's limp already goes on as it went.
            if let Some(old) = old.filter(|old| !old.led && old.body.is_some()) {
                (own.moving, own.spinning) = (old.moving, old.spinning);
                own.put(&old.place());
            }
            limbs.push(own);
        }
        limbs
    }

    /// How fast what the model `model` is on goes.
    fn sets_off3(&self, model: EntityId) -> V3 {
        let mut on = Some(model);
        while let Some(id) = on {
            let is = self.in3d(id);
            let character = is.and_then(|is| is.character.as_ref());
            if let Some(goes) = character.and_then(|c| c.going) {
                return [goes.moving, goes.drift, goes.pushed]
                    .into_iter()
                    .fold([0.0; 3], |all, by| along(all, by, 1.0));
            }
            let body = is.and_then(|is| is.body.as_ref());
            if let Some(going) = body.and_then(|body| body.going) {
                return going.moving;
            }
            on = self.get(id).and_then(|entity| entity.parent());
        }
        [0.0; 3]
    }

    /// Gives the limbs of the model `model` that have no bodies theirs.
    fn give_limbs3(&mut self, model: EntityId) {
        let Some(mut limp) = self.limp_of3(model).cloned() else {
            return;
        };
        let known = self.known3(model).cloned();
        let Some(moves) = known.as_ref().and_then(|known| known.moves.as_deref()) else {
            return;
        };
        let Some(place) = self.place3(model) else {
            return;
        };
        let parts = known.as_ref().map_or(&[][..], Known3::parts);
        let goes = self.goes_with3(model);
        let is = self.in3d(goes);
        let character = is.and_then(|is| is.character.as_deref());
        let layers = character.map(|c| c.layers);
        let layers = layers.or_else(|| Some(is?.collider.as_ref()?.layers));
        // As heavy as it is walking, all told.
        let room = |part: &Part3| part.size.iter().product::<f32>() * 0.8 * place.size.powi(3);
        let all: f32 = parts.iter().map(room).sum();
        let heavy = character.map_or(FLESH, |c| c.weight / all.max(1.0e-9));
        let heavy = heavy.clamp(HEAVY[0], HEAVY[1]);
        let stiff = known.as_ref().map_or(0.0, |known| known.is.limp.stiff);
        let name = self.get(goes).map_or(String::new(), |e| e.name.clone());
        let part = |bone: &str| {
            let bone = moves.bone(bone)?;
            parts.iter().position(|part| part.bone == bone)
        };
        let mut bodies: Vec<(usize, EntityId)> = Vec::new();
        for limb in &mut limp.limbs {
            let Some(n) = part(&limb.bone) else {
                continue;
            };
            let part = &parts[n];
            limb.bone_in = bone_in(moves, part);
            let up = part.on.and_then(|on| bodies.iter().find(|(n, _)| *n == on));
            let up = up.map(|(n, id)| (&parts[*n], *id)).filter(|_| !limb.led);
            let rubs = room(part) * heavy * 20.0 * part.size[1] * place.size * RUBS * stiff;
            let joint = up.map(|(up, on)| joint_of(part, up, on, place.size, rubs));
            let into = known.as_ref().map_or(&[][..], |known| known.overlapping(n));
            let never = bodies.iter().filter(|(n, _)| into.contains(n));
            // Nor who it's of, where some of them stands.
            let never = never.map(|(_, id)| *id).chain([goes, model]).collect();
            let id = self.spawn(&format!("{name}{}", limb.bone), Transform::default());
            let mut is = In3d {
                limb: Some(Box::new(Limb3 {
                    is: part.is,
                    size: part.size,
                    at: part.at,
                    never,
                })),
                collider: Some(Collider3 {
                    // What only holds the rest meets nothing.
                    layers: if limb.led { 0 } else { layers.unwrap_or(1) },
                    heavy,
                    ..Collider3::default()
                }),
                body: Some(Body3 {
                    moves: if limb.led {
                        crate::body::Moves::ByHand
                    } else {
                        crate::body::Moves::Falls
                    },
                    spin_slows: SPIN_SLOWS,
                    going: Some(Going3 {
                        moving: limb.moving,
                        spinning: limb.spinning,
                        ..Going3::default()
                    }),
                    ..Body3::default()
                }),
                ..In3d::default()
            };
            is.put(&Place3 {
                size: place.size,
                ..limb.place()
            });
            if let Some(entity) = self.get_mut(id) {
                entity.in3d = Some(Box::new(is));
                entity.joint = joint.map(Box::new);
            }
            self.kin.insert(id, goes);
            limb.body = Some(id);
            bodies.push((n, id));
        }
        if limp.whole && limp.been >= FALLEN {
            self.rub_limbs3(&limp);
        }
        if let Some(playing) = self.playing3(model) {
            playing.limp = Some(Box::new(limp));
        }
    }

    /// Takes the bodies of the model `model`'s limbs away.
    fn drop_limbs3(&mut self, model: EntityId) {
        let goes = self.goes_with3(model);
        let limbs = self.limp_of3(model).into_iter().flat_map(|l| &l.limbs);
        let bodies = limbs.filter_map(|limb| limb.body);
        // Not another's, that it was copied from.
        let bodies = bodies.filter(|id| self.kin.get(id) == Some(&goes));
        let bodies: Vec<EntityId> = bodies.collect();
        for id in bodies {
            self.kin.remove(&id);
            self.despawn(id);
        }
        let limp = self.playing3(model).and_then(|p| p.limp.as_mut());
        for limb in limp.into_iter().flat_map(|limp| &mut limp.limbs) {
            limb.body = None;
        }
    }

    /// The models that are limp, or getting up.
    fn limp_models3(&self) -> Vec<EntityId> {
        let mut all = self.having(Kind::Model3);
        all.retain(|id| self.limp_of3(*id).is_some());
        all
    }

    /// Takes away the limbs of models that are gone, or show something else now:
    /// whoever those were of walks again.
    fn lose_limbs3(&mut self) {
        let is_limb = |id: EntityId| self.in3d(id).is_some_and(|is| is.limb.is_some());
        let limbs = self.kin.iter().filter(|(limb, _)| is_limb(**limb));
        let limps = self.limp_models3();
        let limps = limps.iter().filter_map(|model| self.limp_of3(*model));
        let kept = limps.flat_map(|limp| limp.limbs.iter().filter_map(|limb| limb.body));
        let kept: Vec<EntityId> = kept.collect();
        // As many as there should be: none's lost.
        if limbs.clone().count() == kept.len() {
            return;
        }
        let mut lost: Vec<(EntityId, EntityId)> =
            limbs.map(|(limb, whose)| (*limb, *whose)).collect();
        let kept: BTreeSet<EntityId> = kept.into_iter().collect();
        lost.retain(|(limb, _)| !kept.contains(limb));
        for (limb, whose) in lost {
            self.kin.remove(&limb);
            self.despawn(limb);
            let character = self
                .get_mut(whose)
                .and_then(|e| e.in3d.as_deref_mut()?.character.as_mut());
            if let Some(goes) = character.and_then(|c| c.going.as_mut()) {
                goes.limp = false;
            }
        }
    }

    /// Before the physics steps: holds what's partly limp to its animation, and
    /// has stiff limbs pull towards it, for a tick of `seconds`.
    pub(crate) fn hold_limbs3(&mut self, seconds: f32) {
        self.lose_limbs3();
        for model in self.limp_models3() {
            if self.lies_still3(model) {
                continue;
            }
            let Some(limp) = self.limp_of3(model).filter(|l| l.rising.is_none()) else {
                continue;
            };
            let goes = self.goes_with3(model);
            let is_own = |limb: &Own| limb.body.is_some_and(|b| self.kin.get(&b) == Some(&goes));
            if !limp.limbs.iter().all(is_own) {
                // One of a saved game's, or a copy.
                self.give_limbs3(model);
            }
            let is_loose = |limp: &Limp3| limp.whole && limp.stiff <= 0.0 && limp.been >= FALLEN;
            if !self.runs(model) || self.limp_of3(model).is_some_and(is_loose) {
                continue;
            }
            let Some(limp) = self.limp_of3(model).cloned() else {
                continue;
            };
            if limp.been < FALLEN && limp.been + seconds >= FALLEN && limp.whole {
                self.rub_limbs3(&limp);
            }
            if limp.whole && limp.stiff <= 0.0 {
                continue;
            }
            let known = self.known3(model).cloned();
            let Some((known, place)) = known.zip(self.place3(model)) else {
                continue;
            };
            let Some(moves) = known.moves.as_deref() else {
                continue;
            };
            let animated = self.animated3(model, &known);
            let animated = moves.skeleton.places(&animated);
            let parts = known.parts();
            let part = |bone: &str| {
                let bone = moves.bone(bone);
                parts.iter().find(|part| Some(part.bone) == bone)
            };
            for limb in &limp.limbs {
                let Some((part, body)) = part(&limb.bone).zip(limb.body) else {
                    continue;
                };
                let wants = stands(moves, part, &animated, &place);
                if limb.led {
                    self.put3(
                        body,
                        &Place3 {
                            size: place.size,
                            ..wants
                        },
                    );
                    continue;
                }
                if limp.stiff <= 0.0 {
                    continue;
                }
                // Where it'd be on what it's on, as that is now.
                let up = part.on.map(|on| &parts[on]);
                let up = up.and_then(|up| {
                    let bone = &moves.skeleton.bones[up.bone].name;
                    let limb = limp.limbs.iter().find(|limb| limb.bone == *bone)?;
                    let made = stands(moves, up, &animated, &place);
                    Some((limb, made))
                });
                let Some((up, made)) = up else {
                    continue;
                };
                let to = up.place().turn.then(&seen_from(&wants.turn, &made.turn));
                let left = turn_between(&limb.place().turn, &to);
                let fast = 2.0 + limp.stiff * STIFFEST;
                let mut spins = left.map(|v| v * fast);
                let far = length(spins);
                if far > BACK {
                    spins = spins.map(|v| v * BACK / far);
                }
                let spins = along(spins, up.spinning, 1.0);
                let by = 1.0 - (-2.0 * fast * seconds).exp();
                let now = along(limb.spinning, along(spins, limb.spinning, -1.0), by);
                self.set_speed3(body, None, Some(now));
            }
        }
    }

    /// Has the limbs of `limp`, who has fallen, rub harder in their joints, for
    /// them to come to rest.
    fn rub_limbs3(&mut self, limp: &Limp3) {
        for body in limp.limbs.iter().filter_map(|limb| limb.body) {
            let joint = self.get_mut(body).and_then(|e| e.joint.as_mut());
            let Some(joint) = joint else {
                continue;
            };
            let by = RUBS_THEN;
            if let Some([_, strength]) = &mut joint.motor {
                *strength *= by;
            }
            if let Some(solid) = &mut joint.solid {
                solid.stiff *= by;
            }
        }
    }

    /// How the model `model` stands with nothing of it limp.
    fn animated3(&self, model: EntityId, known: &Known3) -> Pose {
        let playing = self.in3d(model).and_then(|is| is.model.as_ref());
        let playing = playing.and_then(|model| model.playing.as_deref());
        let grips = self.grips3.get(&model).map_or(&[][..], Vec::as_slice);
        playing.map_or_else(Pose::new, |playing| playing.standing(known, 0.0, grips))
    }

    /// After the physics steps: notes where limbs are, takes who they're of along,
    /// and brings those getting up back to their animation, over a tick of
    /// `seconds`.
    pub(crate) fn follow_limbs3(&mut self, seconds: f32) {
        for model in self.limp_models3() {
            if !self.runs(model) || self.lies_still3(model) {
                continue;
            }
            let Some(mut limp) = self.limp_of3(model).cloned() else {
                continue;
            };
            limp.been += seconds;
            limp.tick = seconds;
            if let Some([left, _]) = &mut limp.rising {
                *left -= seconds;
                let is_up = *left <= -seconds;
                if let Some(playing) = self.playing3(model) {
                    playing.limp = (!is_up).then_some(Box::new(limp));
                }
                continue;
            }
            for limb in &mut limp.limbs {
                let Some(body) = limb.body else {
                    continue;
                };
                let Some(place) = self.place3(body) else {
                    continue;
                };
                limb.put(&place);
                if let Some(going) = self.in3d(body).and_then(|is| is.body.as_ref()?.going) {
                    (limb.moving, limb.spinning) = (going.moving, going.spinning);
                }
            }
            let mut is_over = false;
            if let Some(left) = &mut limp.lasts {
                *left -= seconds;
                is_over = *left <= 0.0;
            }
            let goes = self.goes_with3(model);
            let first = limp.limbs.first().map(|limb| limb.at);
            if let Some((first, place)) = first.filter(|_| limp.whole).zip(self.place3(goes)) {
                // Under its hips, as low as its lowest limb.
                let up = place.turn.0[1];
                let lowest = limp.limbs.iter().map(|limb| dot(limb.at, up));
                let lowest = lowest.fold(f32::MAX, f32::min);
                let at = along(first, up, lowest.min(dot(first, up)) - dot(first, up));
                self.put3(goes, &Place3 { at, ..place });
            }
            if let Some(playing) = self.playing3(model) {
                playing.limp = Some(Box::new(limp));
            }
            if is_over {
                self.get_up3(model, 0.3, [None, None]);
            }
        }
    }

    /// Notes where the limbs of limp models are as those models see them, at a
    /// tick's end.
    pub(crate) fn see_all_limbs3(&mut self) {
        for model in self.limp_models3() {
            if self.runs(model) && !self.lies_still3(model) {
                self.see_limbs3(model, false);
                self.lie_still3(model);
            }
        }
    }

    /// The same of one, `afresh` for one that's just gone limp.
    fn see_limbs3(&mut self, model: EntityId, afresh: bool) {
        let Some(place) = self.place3(model) else {
            return;
        };
        let limp = self.playing3(model).and_then(|p| p.limp.as_mut());
        for limb in limp.into_iter().flat_map(|limp| &mut limp.limbs) {
            let own = place.inside(&limb.place());
            let now = (own.at, spin(own.turn.0));
            let was = limb.own.filter(|_| !afresh).map_or(now, |own| own[1]);
            limb.own = Some([was, now]);
        }
    }

    /// Has `id`'s limp bones go back to its animation over `over` seconds, on its
    /// feet where it lies: with the first of `animations` if it lies on its back,
    /// and the other on its front. Not if there's no room to stand: whether it
    /// does.
    pub fn get_up3(&mut self, id: EntityId, over: f32, animations: [Option<&str>; 2]) -> bool {
        let Some(model) = self.limp_model3(id) else {
            return false;
        };
        let Some(limp) = self.limp_of3(model).filter(|l| l.rising.is_none()).cloned() else {
            return false;
        };
        let mut plays = None;
        if limp.whole {
            let goes = self.goes_with3(model);
            let Some((to, on_back)) = self.stands_up_at3(model, goes, &limp) else {
                return false;
            };
            plays = Some(animations[usize::from(!on_back)]).flatten();
            self.put3(goes, &to);
            self.give_over3((goes, model), false, limp.was_on);
        }
        self.drop_limbs3(model);
        if let Some(limp) = self.playing3(model).and_then(|p| p.limp.as_mut()) {
            let over = over.max(0.01);
            limp.rising = Some([over, over]);
            limp.lasts = None;
        }
        self.see_limbs3(model, true);
        if let Some(name) = plays {
            // Its limbs fade into it: it needn't ease in too.
            let _ = self.play3(model, Some(name), Some(0.0), true);
        }
        true
    }

    /// Where `goes`, that the limp model `model` is on, stands as it gets up, and
    /// whether it lies on its back: none if there's no room.
    fn stands_up_at3(
        &mut self,
        model: EntityId,
        goes: EntityId,
        limp: &Limp3,
    ) -> Option<(Place3, bool)> {
        let known = self.known3(model).cloned()?;
        let moves = known.moves.as_deref()?;
        let place = self.place3(goes)?;
        let parts = known.parts();
        let up = place.turn.0[1];
        let limb = |part: &Part3| {
            let bone = &moves.skeleton.bones[part.bone].name;
            limp.limbs.iter().find(|limb| limb.bone == *bone)
        };
        let hips = parts.first()?;
        let first = limb(hips)?;
        // The way its front is now.
        let front = hips.rest.turn.back([0.0, 0.0, 1.0]);
        let front = first.place().turn.turn(front);
        let on_back = dot(front, up) > 0.0;
        let head = moves.limbs.head;
        let head = parts.iter().filter(|part| Some(part.bone) == head);
        let head = head.filter_map(limb).map(|limb| limb.at).next();
        let lies = head.map(|head| across(along(head, first.at, -1.0), up));
        let ahead = match lies.filter(|lies| length(*lies) > 0.2 * place.size) {
            // On its back its feet are ahead of it, on its front its head.
            Some(lies) if on_back => lies.map(|v| -v),
            Some(lies) => lies,
            None => across(front, up),
        };
        let ahead = unit(ahead, place.turn.0[2]);
        let turn = Turn3([crate::in3d::cross(up, ahead), up, ahead]);
        let from = along(first.at, up, 0.2);
        let bodies: Vec<EntityId> = limp.limbs.iter().filter_map(|limb| limb.body).collect();
        let mut but = bodies;
        but.push(goes);
        let to = along(from, up, -GROUND);
        let ground = self.line_all3(from, to, &but[..]).into_iter().next();
        let at = ground.map_or(place.at, |hit| hit.point);
        let character = self.in3d(goes).and_then(|is| is.character.as_deref());
        if let Some(character) = character {
            let (high, wide) = (character.high * place.size, character.wide * place.size);
            let half = [wide * 0.7, high * 0.7, wide * 0.7];
            let middle = along(at, up, high * 0.6);
            let asked = crate::asking3::Asked3::Box(half, turn);
            let meets = self.within_shape3(&asked, middle, &but[..]);
            if meets.iter().any(|id| !but.contains(id)) {
                return None;
            }
        }
        let to = Place3 {
            at,
            turn,
            size: place.size,
        };
        Some((to, on_back))
    }

    /// Has `id` stand as it's animated at once: what it had limp stayed in another
    /// level.
    pub(crate) fn stand_up3(&mut self, id: EntityId) {
        let Some(limp) = self.limp_of3(id).cloned() else {
            return;
        };
        if limp.whole && limp.rising.is_none() {
            let goes = self.goes_with3(id);
            self.give_over3((goes, id), false, limp.was_on);
        }
        if let Some(playing) = self.playing3(id) {
            playing.limp = None;
        }
    }
}

/// How the bone `part` is called by lies on the part.
fn bone_in(moves: &Moves3, part: &Part3) -> Spin {
    let rest = rows_turn(&moves.limbs.rest[part.bone]);
    spin(seen_from(&rest, &part.rest.turn).0)
}

/// Where `part` is in the level, its model at `place` having its bones at
/// `places`.
pub fn stands(moves: &Moves3, part: &Part3, places: &[Rows], place: &Place3) -> Place3 {
    let now = &places[part.bone];
    let rest = rows_turn(&moves.limbs.rest[part.bone]);
    let turned = rows_turn(now).then(&seen_from(&part.rest.turn, &rest));
    Place3 {
        at: place.point(now.map(|row| row[3])),
        turn: place.turn.then(&turned),
        size: 1.0,
    }
}

#[cfg(test)]
#[path = "limp3_tests.rs"]
mod tests;
