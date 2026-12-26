//! Bones that jiggle: a tail, hair or a feather that lags behind and swings
//! as what it hangs from moves. Worked out for each by itself, without the
//! physics: a spring towards how the animation has it.

use crate::kinds::Kind;
use crate::limp::{Skeletons, near_nought, stands};
use crate::world::{EntityId, World, length};
use std::collections::BTreeMap;

/// The farthest a bone swings from its animation, in degrees.
const FARTHEST: f32 = 80.0;
/// How quickly it stops swinging: 1 would stop it without a swing.
const STOPS: f32 = 0.25;
/// Moved faster than this, in units a second, it was put elsewhere.
const JUMPS: f32 = 60.0;

/// How a bone that jiggles swings now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Swing {
    /// How far it is from its animation, in degrees.
    pub off: f32,
    /// How fast that changes, in degrees a second.
    speed: f32,
    /// Where its joint was, how fast it went, and the same for its angle.
    at: [f32; 2],
    going: [f32; 2],
    angle: f32,
    turning: f32,
    /// How many ticks it's been watched, up to two.
    seen: u8,
}

impl Swing {
    /// A tick of `seconds` on: its joint at `at`, its bone `long` units long
    /// and at `angle` in degrees, both in the world, jiggling by `share`.
    fn go(&mut self, at: [f32; 2], angle: f32, long: f32, share: f32, seconds: f32) {
        let going = [0, 1].map(|n| (at[n] - self.at[n]) / seconds);
        let turning = near_nought(angle - self.angle) / seconds;
        if self.seen == 0 || length(going) > JUMPS {
            *self = Self {
                at,
                angle,
                seen: 1,
                ..Self::default()
            };
            return;
        }
        if self.seen > 1 {
            let gains = [0, 1].map(|n| (going[n] - self.going[n]) / seconds);
            let (sin, cos) = (angle + self.off).to_radians().sin_cos();
            // Its joint pulled one way swings it the other.
            let pulled = -(gains[1] * cos - gains[0] * sin) / long.max(0.1);
            let hertz = 8.0 - 6.5 * share.clamp(0.0, 1.0);
            let often = std::f32::consts::TAU * hertz;
            let push = pulled.to_degrees() - (turning - self.turning) / seconds;
            let push = push.clamp(-30_000.0, 30_000.0);
            // Worked out from where it'll be, so it never swings wider by
            // itself.
            let speed = (self.speed + seconds * (push - often * often * self.off))
                / (1.0 + 2.0 * STOPS * often * seconds + often * often * seconds * seconds);
            self.off += speed * seconds;
            self.speed = speed;
            if self.off.abs() > FARTHEST {
                self.off = self.off.clamp(-FARTHEST, FARTHEST);
                self.speed = 0.0;
            }
        }
        (self.at, self.going, self.angle, self.turning) = (at, going, angle, turning);
        self.seen = 2;
    }
}

impl World {
    /// Swings every bone that jiggles on by a tick: whose bones moved.
    pub(crate) fn jiggle(
        &mut self,
        skeletons: Skeletons,
        time: f64,
        seconds: f32,
        per_unit: f32,
    ) -> Vec<EntityId> {
        let mut moved = Vec::new();
        for id in self.having(Kind::Skeleton) {
            let Some(on) = self.get(id).and_then(|e| e.skeleton.as_deref()) else {
                continue;
            };
            let Some(skeleton) = skeletons(&on.file) else {
                continue;
            };
            if !skeleton.bones.iter().any(|b| b.jiggles > 0.0) || !self.runs(id) {
                continue;
            }
            let Some(placed) = self.world_transform(id) else {
                continue;
            };
            let pose = skeleton.pose_by_bone(on.turns_by_bone(skeleton, time));
            let was = &on.swings;
            let mut swings = BTreeMap::new();
            for (n, bone) in skeleton.bones.iter().enumerate() {
                if bone.jiggles <= 0.0 {
                    continue;
                }
                let mut swing = was.get(&bone.name).copied().unwrap_or_default();
                let now = stands(&placed, per_unit, &pose[n]);
                let own = if placed.flip_x { -swing.off } else { swing.off };
                // Where the animation has it, without its own swing.
                let mut flipped = swing;
                flipped.off = own;
                if placed.flip_x {
                    flipped.speed = -swing.speed;
                }
                flipped.go(now.start, now.angle - own, now.long, bone.jiggles, seconds);
                if placed.flip_x {
                    (flipped.off, flipped.speed) = (-flipped.off, -flipped.speed);
                }
                swing = flipped;
                swings.insert(bone.name.clone(), swing);
            }
            let changes = swings
                .iter()
                .any(|(name, s)| was.get(name).is_none_or(|w| (w.off - s.off).abs() > 0.01));
            if changes {
                moved.push(id);
            }
            let entity = if changes {
                self.get_mut(id)
            } else {
                self.state_mut(id)
            };
            if let Some(on) = entity.and_then(|e| e.skeleton.as_deref_mut()) {
                on.swings = swings;
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skeletons::{Bone, OnEntity, Skeleton};
    use crate::world::Transform;

    #[test]
    fn a_tail_lags_behind_swings_and_comes_to_rest() {
        for flip_x in [false, true] {
            let tail = Bone {
                turn: 180.0,
                jiggles: 0.8,
                ..Bone::new("Tail", None)
            };
            let skeleton = Skeleton {
                bones: vec![tail],
                clips: Vec::new(),
            };
            let mut world = World::default();
            let start = Transform {
                flip_x,
                ..Transform::default()
            };
            let id = world.spawn("Cat", start);
            world.get_mut(id).unwrap().skeleton = Some(Box::new(OnEntity {
                file: "cat".to_string(),
                ..OnEntity::default()
            }));
            let of = |_: &str| Some(&skeleton);
            let off = |world: &World| {
                let on = world.get(id).unwrap().skeleton.as_deref().unwrap();
                on.swings.get("Tail").map_or(0.0, |s| s.off)
            };
            let mut most = 0.0_f32;
            // It hops: up at once, and then stands.
            for n in 0..240 {
                if n < 12 {
                    world.place_mut(id).unwrap().position[1] += 0.1;
                }
                world.jiggle(&of, 0.0, 1.0 / 60.0, 16.0);
                // A tail out behind drops as its owner goes up.
                let down = if n < 6 { off(&world) } else { 0.0 };
                assert!(down >= -0.01, "{down}");
                most = most.max(off(&world).abs());
            }
            assert!((8.0..=FARTHEST).contains(&most), "{most}");
            assert!(off(&world).abs() < 0.5, "it's still: {}", off(&world));
            // Put elsewhere, it isn't flung about.
            world.place_mut(id).unwrap().position = [500.0, 9.0];
            world.jiggle(&of, 0.0, 1.0 / 60.0, 16.0);
            world.jiggle(&of, 0.0, 1.0 / 60.0, 16.0);
            assert!(off(&world).abs() < 0.5);
        }
    }
}
