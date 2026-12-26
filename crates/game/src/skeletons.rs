//! Skeletons: a tree of bones with pictures hung on them, each a file of
//! its own (`soldier.cskeleton`, TOML) made on the editor's Skeleton page
//! and put on an entity by its Skeleton component. Turning a bone turns
//! everything below it in the tree, pictures and all: a gun arm turns at
//! its shoulder, and the hand on it goes along.
//!
//! Everything in a skeleton is in the game's pixels, with up as up: a
//! bone's joint is where it starts, on its parent (the first bones' on the
//! entity's place), and it points along its turn, anticlockwise from its
//! parent's way. A bone's picture is pinned to its joint by one of the
//! picture's own pixels (its pin, from the picture's top left, down as
//! down). In the skeleton's own pose every picture stands as it's drawn;
//! turning a bone from there turns its picture by as much. Bones are drawn
//! in the file's order, the last in front.
//!
//! A bone may reach for another (its `reach`): it and its parent turn so
//! its end holds a grip on the other bone, its elbow (its joint) bending
//! the way set. Two arms hold a gun wherever game code points it.
//!
//! A skeleton's clips (`BoneClip`, a walk, a reload) are whole poses at
//! moments, each bone turning smoothly from one pose to the next.

use physics::maths::angle_of;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A skeleton file's extension.
pub const EXTENSION: &str = "cskeleton";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a skeleton file may have.
pub const MAX_BYTES: usize = 1 << 20;
/// The most bones a skeleton may have.
pub const MOST_BONES: usize = 200;
/// The furthest a joint, pin or length may be, in the game's pixels.
pub const FURTHEST: f32 = 10_000.0;
/// The most clips a skeleton may have.
pub const MOST_CLIPS: usize = 100;
/// The most poses a clip may have.
pub const MOST_POSES: usize = 500;
/// The longest a clip may be, in seconds.
pub const LONGEST: f32 = 600.0;
/// The shortest a clip may be, in seconds.
pub const SHORTEST: f32 = 0.05;

/// Why a skeleton file can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkeletonError(pub String);

impl std::fmt::Display for SkeletonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SkeletonError {}

/// One bone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bone {
    /// Its name: game code names it `Bone.Soldier.Gun`.
    pub name: String,
    /// The bone it hangs from, by name: none for one on the entity itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Where it starts, in its parent's pixels: across its parent's way,
    /// then up from it (on the entity: right and up from its place).
    #[serde(default)]
    pub joint: [f32; 2],
    /// How long it is, in pixels: where its children usually start, and
    /// what's drawn of it on the Skeleton page.
    #[serde(default = "standard_length")]
    pub length: f32,
    /// Which way it points, in degrees anticlockwise from its parent's way
    /// (from right, on the entity).
    #[serde(default)]
    pub turn: f32,
    /// The picture hung on it, by its key: none if empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// The piece of the picture shown: the whole picture if none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<String>,
    /// The picture's pixel that sits on the joint, from its top left
    /// (across, then down).
    #[serde(default)]
    pub pin: [f32; 2],
    /// What it reaches for: none if it only turns as set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Reach>,
    /// How far it bends from how it's made while it's limp, least and most, in
    /// degrees: as much as most do if none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bends: Option<[f32; 2]>,
    /// How thick it is while it's limp, in pixels: by its length if none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thick: Option<f32>,
    /// How much it jiggles as it's moved, as a tail or hair does: 0 not at
    /// all, 1 loosely.
    #[serde(default, skip_serializing_if = "is_still")]
    pub jiggles: f32,
}

fn is_still(jiggles: &f32) -> bool {
    *jiggles == 0.0
}

/// Which way an elbow bends: up is anticlockwise of the line from the
/// shoulder to the grip, down clockwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bend {
    /// Anticlockwise of the line from the shoulder to the grip.
    Up,
    /// Clockwise of it.
    #[default]
    Down,
}

/// A bone reaching for another: it and its parent turn so its end holds
/// the grip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reach {
    /// The bone held, by name.
    pub bone: String,
    /// Where on it, in its pixels: along its way from its joint, then
    /// across (up of it).
    #[serde(default)]
    pub grip: [f32; 2],
    /// Which way the elbow bends.
    #[serde(default)]
    pub bend: Bend,
}

fn standard_length() -> f32 {
    16.0
}

impl Bone {
    /// A bone called `name` hanging from `parent`, at its parent's end.
    pub fn new(name: &str, parent: Option<&Bone>) -> Self {
        Self {
            name: name.to_string(),
            parent: parent.map(|p| p.name.clone()),
            joint: parent.map_or([0.0, 0.0], |p| [p.length, 0.0]),
            length: standard_length(),
            turn: if parent.is_some() { 0.0 } else { 90.0 },
            picture: String::new(),
            piece: None,
            pin: [0.0, 0.0],
            reach: None,
            bends: None,
            thick: None,
            jiggles: 0.0,
        }
    }
}

/// A skeleton: its bones, in the order they're drawn, and its clips.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skeleton {
    /// Its bones, the first drawn first.
    pub bones: Vec<Bone>,
    /// Its clips, in the order they were made.
    pub clips: Vec<BoneClip>,
}

/// A skeleton's clip: whole poses at moments, each bone turning smoothly
/// from one pose to the next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoneClip {
    /// Its name: game code names it `BoneClip.Soldier.Walk`.
    pub name: String,
    /// How long it is, in seconds.
    pub length: f32,
    /// Whether it starts again at its end, or stays on its last pose.
    #[serde(default, rename = "loop")]
    pub looping: bool,
    /// Its poses, in time order.
    #[serde(default, rename = "pose")]
    pub poses: Vec<Pose>,
}

/// A clip's pose: every bone's turn at a moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    /// When, in seconds from the clip's start.
    pub at: f32,
    /// Each bone's turn, by name, from its parent's way.
    #[serde(default)]
    pub turns: std::collections::BTreeMap<String, f32>,
}

/// The way from turn `a` to turn `b` the short way round, in degrees.
fn turn_between(a: f32, b: f32) -> f32 {
    (b - a + 180.0).rem_euclid(360.0) - 180.0
}

impl BoneClip {
    /// A clip called `name`, a second long and looping, with no poses.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            length: 1.0,
            looping: true,
            poses: Vec::new(),
        }
    }

    /// The moment `time` seconds after it started: round again if it
    /// loops, its end if not.
    pub fn moment(&self, time: f64) -> f32 {
        let length = f64::from(self.length.max(SHORTEST));
        let time = time.max(0.0);
        if self.looping {
            time.rem_euclid(length) as f32
        } else {
            time.min(length) as f32
        }
    }

    /// Whether it's played once and `time` seconds after it started is
    /// past its end.
    pub fn ended(&self, time: f64) -> bool {
        !self.looping && time >= f64::from(self.length)
    }

    /// Each bone's turn at `moment`, by name: between the poses either
    /// side of it, a bone turning the short way round. Looping, the last
    /// pose turns on to the first; played once, the first pose stands
    /// before it and the last after. A bone a pose leaves out keeps the
    /// other pose's turn.
    pub fn turns_at(&self, moment: f32) -> HashMap<String, f32> {
        let poses = &self.poses;
        let (Some(first), Some(last)) = (poses.first(), poses.last()) else {
            return HashMap::new();
        };
        let next_at = poses.iter().position(|p| p.at > moment);
        let (from, to, from_at, to_at) = match next_at {
            Some(0) if self.looping => (last, first, last.at - self.length, first.at),
            Some(0) => (first, first, first.at, first.at),
            Some(n) => (&poses[n - 1], &poses[n], poses[n - 1].at, poses[n].at),
            None if self.looping => (last, first, last.at, first.at + self.length),
            None => (last, last, last.at, last.at),
        };
        let share = if to_at - from_at > f32::EPSILON {
            ((moment - from_at) / (to_at - from_at)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut turns: HashMap<String, f32> = HashMap::new();
        for (name, a) in &from.turns {
            let b = to.turns.get(name).copied().unwrap_or(*a);
            turns.insert(name.clone(), a + turn_between(*a, b) * share);
        }
        for (name, b) in &to.turns {
            turns.entry(name.clone()).or_insert(*b);
        }
        turns
    }

    /// As [`BoneClip::turns_at`], written into `out`, one turn a bone of
    /// `skeleton` in its list's order: bones the clip doesn't turn are left
    /// as they are. No names are copied or hashed, so posing many entities
    /// a frame costs only the arithmetic.
    pub fn turns_into(&self, moment: f32, skeleton: &Skeleton, out: &mut [f32]) {
        let poses = &self.poses;
        let (Some(first), Some(last)) = (poses.first(), poses.last()) else {
            return;
        };
        let next_at = poses.iter().position(|p| p.at > moment);
        let (from, to, from_at, to_at) = match next_at {
            Some(0) if self.looping => (last, first, last.at - self.length, first.at),
            Some(0) => (first, first, first.at, first.at),
            Some(n) => (&poses[n - 1], &poses[n], poses[n - 1].at, poses[n].at),
            None if self.looping => (last, first, last.at, first.at + self.length),
            None => (last, last, last.at, last.at),
        };
        let share = if to_at - from_at > f32::EPSILON {
            ((moment - from_at) / (to_at - from_at)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        for (name, a) in &from.turns {
            if let Some(bone) = skeleton.find(name) {
                let b = to.turns.get(name).copied().unwrap_or(*a);
                out[bone] = a + turn_between(*a, b) * share;
            }
        }
        for (name, b) in &to.turns {
            if !from.turns.contains_key(name)
                && let Some(bone) = skeleton.find(name)
            {
                out[bone] = *b;
            }
        }
    }

    /// Puts `pose` in its place in time, in place of one at the same
    /// moment (within a thousandth of a second).
    pub fn key(&mut self, pose: Pose) {
        self.poses.retain(|p| (p.at - pose.at).abs() > 0.001);
        let place = self.poses.partition_point(|p| p.at < pose.at);
        self.poses.insert(place, pose);
    }
}

/// A bone placed: where it starts and ends and which way it points, in
/// the entity's pixels (up as up), before the entity is moved, turned or
/// mirrored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// Its joint.
    pub start: [f32; 2],
    /// Its end.
    pub end: [f32; 2],
    /// Its way, in degrees anticlockwise from right.
    pub angle: f32,
}

/// A point turned `degrees` anticlockwise.
pub fn turned(point: [f32; 2], degrees: f32) -> [f32; 2] {
    let (sin, cos) = crate::world::turn(degrees.to_radians());
    [
        point[0] * cos - point[1] * sin,
        point[0] * sin + point[1] * cos,
    ]
}

impl Skeleton {
    /// Renames the pieces its bones show of the picture `picture` (by key)
    /// as `renames` says (old name to new): whether any changed.
    pub fn rename_pieces(
        &mut self,
        picture: &str,
        renames: &std::collections::BTreeMap<String, String>,
    ) -> bool {
        let mut changed = false;
        for bone in self.bones.iter_mut().filter(|b| b.picture == picture) {
            if let Some(now) = bone.piece.as_deref().and_then(|p| renames.get(p)) {
                bone.piece = Some(now.clone());
                changed = true;
            }
        }
        changed
    }

    /// Where the bone called `name` is in the list.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    /// Every bone placed, in the list's order, with `turns` (by name) in
    /// place of the file's own: a bone's turn, from game code. A bone whose
    /// parent is missing hangs on the entity. Then each bone that reaches
    /// turns, with its parent, to hold its grip, in the list's order.
    pub fn pose(&self, turns: &HashMap<String, f32>) -> Vec<Placed> {
        self.pose_by_bone(self.turns_by_bone(turns))
    }

    /// Each bone's parent, by its place in the list: none for a bone
    /// hanging on the entity, or whose parent is missing.
    pub fn parents(&self) -> Vec<Option<usize>> {
        self.bones
            .iter()
            .map(|b| b.parent.as_deref().and_then(|name| self.find(name)))
            .collect()
    }

    /// Each bone's turn in the list's order: `turns`' (by name) where it
    /// has one, the file's otherwise.
    pub fn turns_by_bone(&self, turns: &HashMap<String, f32>) -> Vec<f32> {
        self.bones
            .iter()
            .map(|b| turns.get(&b.name).copied().unwrap_or(b.turn))
            .collect()
    }

    /// As [`Skeleton::pose`], with each bone's turn given in the list's
    /// order: bones found by their place, never by name, so posing costs
    /// only the arithmetic.
    pub fn pose_by_bone(&self, mut turns: Vec<f32>) -> Vec<Placed> {
        turns.resize(self.bones.len(), 0.0);
        let parents = self.parents();
        let mut placed = self.placed_with(&parents, &turns);
        if self.bones.iter().all(|b| b.reach.is_none()) {
            return placed;
        }
        for at in 0..self.bones.len() {
            if let Some(reached) = self.reaching(at, &placed, &parents) {
                for (bone, turn) in reached {
                    turns[bone] = turn;
                }
                placed = self.placed_with(&parents, &turns);
            }
        }
        placed
    }

    /// Where the grip of the bone at `at` is, placed so, if it reaches
    /// for a bone that's there.
    pub fn grip(&self, at: usize, placed: &[Placed]) -> Option<[f32; 2]> {
        let reach = self.bones.get(at)?.reach.as_ref()?;
        let held = placed.get(self.find(&reach.bone)?)?;
        let off = turned(reach.grip, held.angle);
        Some([held.start[0] + off[0], held.start[1] + off[1]])
    }

    /// The turns that make the bone at `at` hold its grip: its own and
    /// its parent's, from their parents' ways. None if it reaches for
    /// nothing there, or for a bone that hangs below the ones that turn.
    fn reaching(
        &self,
        at: usize,
        placed: &[Placed],
        parents: &[Option<usize>],
    ) -> Option<Vec<(usize, f32)>> {
        let bone = &self.bones[at];
        let reach = bone.reach.as_ref()?;
        let held = self.find(&reach.bone)?;
        let parent = parents[at];
        if self.is_below(held, parent.unwrap_or(at)) {
            return None;
        }
        let grip = self.grip(at, placed)?;
        let hand = placed[at];
        let Some(upper) = parent else {
            // No parent: the bone only points at the grip.
            let way = angle_to(hand.start, grip)?;
            let from = hand.angle - turn_of(at, &hand, placed, parents);
            return Some(vec![(at, way - from)]);
        };
        let shoulder = placed[upper];
        let parent_way = shoulder.angle - turn_of(upper, &shoulder, placed, parents);
        // The elbow sits at the hand's joint: its distance from the
        // shoulder and its angle off the upper bone's way stay as they are.
        let a = (bone.joint[0].powi(2) + bone.joint[1].powi(2)).sqrt();
        let off = angle_of(bone.joint[1], bone.joint[0]).to_degrees();
        let b = bone.length;
        let to = [grip[0] - shoulder.start[0], grip[1] - shoulder.start[1]];
        let d = (to[0].powi(2) + to[1].powi(2))
            .sqrt()
            .clamp((a - b).abs(), a + b);
        let toward = angle_to(shoulder.start, grip).unwrap_or(shoulder.angle);
        let elbow_way = if a > f32::EPSILON && d > f32::EPSILON {
            let cos = ((a * a + d * d - b * b) / (2.0 * a * d)).clamp(-1.0, 1.0);
            let bend = angle_of((1.0 - cos * cos).max(0.0).sqrt(), cos).to_degrees();
            match reach.bend {
                Bend::Up => toward + bend,
                Bend::Down => toward - bend,
            }
        } else {
            toward
        };
        let upper_angle = elbow_way - off;
        let elbow_at = turned([a, 0.0], elbow_way);
        let elbow = [
            shoulder.start[0] + elbow_at[0],
            shoulder.start[1] + elbow_at[1],
        ];
        let hand_angle = angle_to(elbow, grip).unwrap_or(upper_angle);
        Some(vec![
            (upper, upper_angle - parent_way),
            (at, hand_angle - upper_angle),
        ])
    }

    /// The furthest any bone can reach from the entity, in any pose, in
    /// pixels: each bone's joint as far as its parent's can be, plus the
    /// furthest the bone itself reaches from its joint, `extent` (its
    /// length, or its picture's furthest corner from its pin). However the
    /// bones turn, by clip, code or reaching, nothing goes past it.
    pub fn furthest(&self, extent: impl Fn(&Bone) -> f32) -> f32 {
        let mut joints: Vec<Option<f32>> = vec![None; self.bones.len()];
        let mut most: f32 = 0.0;
        for at in 0..self.bones.len() {
            let joint = self.joint_reach(at, &mut joints, 0);
            most = most.max(joint + extent(&self.bones[at]).max(self.bones[at].length));
        }
        most
    }

    /// How far the joint of the bone at `at` can be from the entity.
    fn joint_reach(&self, at: usize, joints: &mut [Option<f32>], depth: usize) -> f32 {
        if let Some(done) = joints[at] {
            return done;
        }
        let bone = &self.bones[at];
        let parent = bone
            .parent
            .as_deref()
            .and_then(|name| self.find(name))
            .filter(|_| depth < self.bones.len());
        let from = parent.map_or(0.0, |p| self.joint_reach(p, joints, depth + 1));
        let reach = from + (bone.joint[0].powi(2) + bone.joint[1].powi(2)).sqrt();
        joints[at] = Some(reach);
        reach
    }

    /// Every bone placed with `turns` (one a bone, in the list's order),
    /// hanging on `parents`.
    fn placed_with(&self, parents: &[Option<usize>], turns: &[f32]) -> Vec<Placed> {
        let mut placed: Vec<Option<Placed>> = vec![None; self.bones.len()];
        for at in 0..self.bones.len() {
            self.place(at, parents, turns, &mut placed, 0);
        }
        placed
            .into_iter()
            .map(|p| {
                p.unwrap_or(Placed {
                    start: [0.0, 0.0],
                    end: [0.0, 0.0],
                    angle: 0.0,
                })
            })
            .collect()
    }

    fn place(
        &self,
        at: usize,
        parents: &[Option<usize>],
        turns: &[f32],
        placed: &mut [Option<Placed>],
        depth: usize,
    ) -> Placed {
        if let Some(done) = placed[at] {
            return done;
        }
        let bone = &self.bones[at];
        let parent = parents[at].filter(|_| depth < self.bones.len());
        let (origin, way) = match parent {
            Some(p) => {
                let up = self.place(p, parents, turns, placed, depth + 1);
                (up.start, up.angle)
            }
            None => ([0.0, 0.0], 0.0),
        };
        let offset = turned(bone.joint, way);
        let start = [origin[0] + offset[0], origin[1] + offset[1]];
        let angle = way + turns[at];
        let reach = turned([bone.length, 0.0], angle);
        let done = Placed {
            start,
            end: [start[0] + reach[0], start[1] + reach[1]],
            angle,
        };
        placed[at] = Some(done);
        done
    }

    /// Every bone placed as the file has it, with no turns from game code
    /// and no reaching: the skeleton's own pose, in which every picture
    /// stands as drawn.
    pub fn rest(&self) -> Vec<Placed> {
        let turns: Vec<f32> = self.bones.iter().map(|b| b.turn).collect();
        self.placed_with(&self.parents(), &turns)
    }

    /// Whether `bone` is `under` or hangs below it, however far down.
    pub fn is_below(&self, bone: usize, under: usize) -> bool {
        let mut at = Some(bone);
        for _ in 0..=self.bones.len() {
            let Some(now) = at else {
                return false;
            };
            if now == under {
                return true;
            }
            at = self.bones[now].parent.as_deref().and_then(|n| self.find(n));
        }
        false
    }

    /// Where the clip called `name` is in the list.
    pub fn find_clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }

    /// A name for a new clip, `Animation` or `Animation2` and so on, not yet used.
    pub fn free_clip_name(&self) -> String {
        (1..)
            .map(|n| {
                if n == 1 {
                    "Animation".to_string()
                } else {
                    format!("Animation{n}")
                }
            })
            .find(|name| self.find_clip(name).is_none())
            .unwrap_or_default()
    }

    /// Every bone's turn as placed now: the file's, with `turns` over it.
    pub fn turns_now(
        &self,
        turns: &HashMap<String, f32>,
    ) -> std::collections::BTreeMap<String, f32> {
        self.bones
            .iter()
            .map(|b| {
                (
                    b.name.clone(),
                    turns.get(&b.name).copied().unwrap_or(b.turn),
                )
            })
            .collect()
    }

    /// A name for a new bone, `Bone` or `Bone2` and so on, not yet used.
    pub fn free_name(&self, wanted: &str) -> String {
        let wanted = if wanted.is_empty() { "Bone" } else { wanted };
        crate::names::free(wanted, |name| self.find(name).is_some())
    }
}

/// The way from `from` to `to`, in degrees anticlockwise from right:
/// none if they're the same point.
fn angle_to(from: [f32; 2], to: [f32; 2]) -> Option<f32> {
    let (x, y) = (to[0] - from[0], to[1] - from[1]);
    (x.abs() > f32::EPSILON || y.abs() > f32::EPSILON).then(|| angle_of(y, x).to_degrees())
}

/// The turn the bone at `bone` was placed with (placed as `at`): its
/// angle less its parent's way.
fn turn_of(bone: usize, at: &Placed, placed: &[Placed], parents: &[Option<usize>]) -> f32 {
    let way = parents[bone]
        .and_then(|p| placed.get(p))
        .map_or(0.0, |p| p.angle);
    at.angle - way
}

/// Where a bone's picture's feet (its bottom middle) are, in the entity's
/// pixels: the picture `size` pixels big, pinned to the bone's joint by
/// `pin`, and turned `turn` degrees from how it's drawn (how far its bone
/// has turned from the skeleton's own pose).
pub fn picture_feet(placed: &Placed, pin: [f32; 2], size: [f32; 2], turn: f32) -> [f32; 2] {
    let to_feet = [size[0] / 2.0 - pin[0], -(size[1] - pin[1])];
    let along = turned(to_feet, turn);
    [placed.start[0] + along[0], placed.start[1] + along[1]]
}

#[derive(Serialize, Deserialize)]
struct File {
    format: u32,
    #[serde(default, rename = "bone")]
    bones: Vec<Bone>,
    #[serde(default, rename = "clip", skip_serializing_if = "Vec::is_empty")]
    clips: Vec<BoneClip>,
}

/// A skeleton's text, as its file holds it.
pub fn write(skeleton: &Skeleton) -> String {
    toml::to_string(&File {
        format: FORMAT,
        bones: skeleton.bones.clone(),
        clips: skeleton.clips.clone(),
    })
    .unwrap_or_default()
}

/// A skeleton file's text read, or why it can't be: damaged, newer, too
/// big, a bone with a name game code can't use or one used twice, a
/// parent that isn't there or that hangs below the bone itself, or numbers
/// that aren't real or are too far.
pub fn read(text: &str) -> Result<Skeleton, SkeletonError> {
    let fail = |why: String| Err(SkeletonError(why));
    if text.len() > MAX_BYTES {
        return fail("it's bigger than 1 MB".to_string());
    }
    let file: File = toml::from_str(text)
        .map_err(|e| SkeletonError(format!("it's damaged: {}", e.message())))?;
    if file.format > FORMAT {
        return fail("it was made by a newer Cascade Engine".to_string());
    }
    if file.bones.len() > MOST_BONES {
        return fail(format!("it has more than {MOST_BONES} bones"));
    }
    if file.clips.len() > MOST_CLIPS {
        return fail(format!("it has more than {MOST_CLIPS} animations"));
    }
    let skeleton = Skeleton {
        bones: file.bones,
        clips: file.clips,
    };
    for (at, clip) in skeleton.clips.iter().enumerate() {
        let name = clip.name.as_str();
        if !crate::bridge::usable_action(name) {
            return fail(format!(
                "the animation `{name}` has a name game code can't use: letters and digits, starting with a letter"
            ));
        }
        if skeleton.find_clip(name) != Some(at) {
            return fail(format!("two animations are called `{name}`"));
        }
        if !clip.length.is_finite() || !(SHORTEST..=LONGEST).contains(&clip.length) {
            return fail(format!(
                "the animation `{name}` is {} seconds long: it can be {SHORTEST} to {LONGEST}",
                clip.length
            ));
        }
        if clip.poses.len() > MOST_POSES {
            return fail(format!(
                "the animation `{name}` has more than {MOST_POSES} poses"
            ));
        }
        let mut before = f32::NEG_INFINITY;
        for pose in &clip.poses {
            if !pose.at.is_finite() || pose.at < 0.0 || pose.at > clip.length {
                return fail(format!(
                    "the animation `{name}` has a pose at {} seconds, outside its length",
                    pose.at
                ));
            }
            if pose.at <= before {
                return fail(format!(
                    "the animation `{name}` has its poses out of time order"
                ));
            }
            before = pose.at;
            if pose.turns.values().any(|t| !t.is_finite()) {
                return fail(format!(
                    "the animation `{name}` has a turn that's not a number"
                ));
            }
        }
    }
    for (at, bone) in skeleton.bones.iter().enumerate() {
        let name = bone.name.as_str();
        if !crate::bridge::usable_action(name) {
            return fail(format!(
                "the bone `{name}` has a name game code can't use: letters and digits, starting with a letter"
            ));
        }
        if skeleton.find(name) != Some(at) {
            return fail(format!("two bones are called `{name}`"));
        }
        let numbers = [
            bone.joint[0],
            bone.joint[1],
            bone.length,
            bone.pin[0],
            bone.pin[1],
        ];
        if numbers.iter().any(|n| !n.is_finite() || n.abs() > FURTHEST)
            || bone.length < 0.0
            || !bone.turn.is_finite()
        {
            return fail(format!(
                "the bone `{name}` has a number that's too far or not a number"
            ));
        }
        let loose = bone.bends.iter().flatten().chain(&bone.thick);
        if !loose
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= FURTHEST)
            || !(0.0..=1.0).contains(&bone.jiggles)
        {
            return fail(format!(
                "the bone `{name}` jiggles from 0 to 1, and bends and is as thick as a number says"
            ));
        }
        if let Some(reach) = &bone.reach {
            let held = &reach.bone;
            let Some(found) = skeleton.find(held) else {
                return fail(format!(
                    "the bone `{name}` reaches for `{held}`, which isn't there"
                ));
            };
            if !reach
                .grip
                .iter()
                .all(|n| n.is_finite() && n.abs() <= FURTHEST)
            {
                return fail(format!(
                    "the bone `{name}` has a grip that's too far or not a number"
                ));
            }
            let turning = bone
                .parent
                .as_deref()
                .and_then(|p| skeleton.find(p))
                .unwrap_or(at);
            if skeleton.is_below(found, turning) {
                return fail(format!(
                    "the bone `{name}` reaches for `{held}`, which hangs below the arm that reaches: it would chase itself"
                ));
            }
        }
        if let Some(parent) = &bone.parent {
            let Some(up) = skeleton.find(parent) else {
                return fail(format!(
                    "the bone `{name}` hangs from `{parent}`, which isn't there"
                ));
            };
            if skeleton.is_below(up, at) {
                return fail(format!(
                    "the bone `{name}` hangs below itself, through `{parent}`"
                ));
            }
        }
    }
    Ok(skeleton)
}

/// A skeleton on an entity: which file, the clip it plays, and the turns
/// and pieces game code gave its bones, by name, in place of the file's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OnEntity {
    /// The skeleton file's key.
    pub file: String,
    /// The skeleton's clip it plays, by name: none for the file's pose.
    pub clip: Option<String>,
    /// The game's time the clip started at, in seconds: 0 as placed.
    pub started: f64,
    /// Bones turned by game code.
    pub turns: HashMap<String, f32>,
    /// The pieces of their pictures bones show, set by game code: none
    /// for the whole picture.
    pub pieces: HashMap<String, Option<String>>,
    /// Its limp bones, if any are (`limp.rs`).
    pub limp: Option<Box<crate::limp::Limp>>,
    /// How its bones that jiggle swing, by name (`jiggle.rs`).
    pub swings: std::collections::BTreeMap<String, crate::jiggle::Swing>,
}

impl OnEntity {
    /// Its bones' turns at the game's time `time`, by name, in place of
    /// the file's: its clip's, then game code's over them, so a bone code
    /// turns stays where code put it while the clip moves the rest.
    pub fn turns_at(&self, skeleton: &Skeleton, time: f64) -> HashMap<String, f32> {
        let mut turns = self
            .playing(skeleton)
            .map(|clip| clip.turns_at(clip.moment(time - self.started)))
            .unwrap_or_default();
        turns.extend(self.turns.iter().map(|(n, t)| (n.clone(), *t)));
        for (name, swing) in &self.swings {
            let bone = skeleton.find(name).map_or(0.0, |n| skeleton.bones[n].turn);
            *turns.entry(name.clone()).or_insert(bone) += swing.off;
        }
        if let Some(limp) = &self.limp {
            for name in limp.turns.keys() {
                let bone = skeleton.find(name).map_or(0.0, |n| skeleton.bones[n].turn);
                let now = turns.get(name).copied().unwrap_or(bone);
                turns.insert(name.clone(), limp.turn(name, now));
            }
        }
        turns
    }

    /// As [`OnEntity::turns_at`], one turn a bone of `skeleton` in its
    /// list's order (the file's where neither the clip nor code turns it),
    /// for [`Skeleton::pose_by_bone`].
    pub fn turns_by_bone(&self, skeleton: &Skeleton, time: f64) -> Vec<f32> {
        let mut turns: Vec<f32> = skeleton.bones.iter().map(|b| b.turn).collect();
        if let Some(clip) = self.playing(skeleton) {
            clip.turns_into(clip.moment(time - self.started), skeleton, &mut turns);
        }
        for (name, turn) in &self.turns {
            if let Some(bone) = skeleton.find(name) {
                turns[bone] = *turn;
            }
        }
        for (name, swing) in &self.swings {
            if let Some(bone) = skeleton.find(name) {
                turns[bone] += swing.off;
            }
        }
        if let Some(limp) = &self.limp {
            for (turn, bone) in turns.iter_mut().zip(&skeleton.bones) {
                *turn = limp.turn(&bone.name, *turn);
            }
        }
        turns
    }

    /// The clip it plays, if `skeleton` has it.
    pub fn playing<'a>(&self, skeleton: &'a Skeleton) -> Option<&'a BoneClip> {
        skeleton
            .clips
            .get(skeleton.find_clip(self.clip.as_deref()?)?)
    }

    /// The piece of its picture `bone` shows on this entity: game code's,
    /// or the file's.
    pub fn piece<'a>(&'a self, bone: &'a Bone) -> Option<&'a str> {
        match self.pieces.get(&bone.name) {
            Some(set) => set.as_deref(),
            None => bone.piece.as_deref(),
        }
    }
}
