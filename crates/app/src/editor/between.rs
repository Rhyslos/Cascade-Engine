//! Drawing between ticks: on a screen that shows more frames than the game
//! has ticks, things are drawn on their way from where they were a tick ago
//! to where they are, for smoothness. What's drawn is up to a tick late, and
//! the game itself knows nothing of it.

use game::in3d::{Place3, along, dot, length};
use game::kinds::Kind;
use game::world::{EntityId, World};
use render::Sprite;
use rustc_hash::FxHashMap;

/// Going further than this in a tick, in units, is a move to another place:
/// it isn't drawn on its way.
const JUMP: f32 = 3.0;

/// Turning further than this in a tick, in radians, isn't drawn on its way
/// either: which way round it went can't be told.
const SPUN: f32 = 2.5;

/// In 3D, going further than this in a tick, in metres, is a move to another
/// place.
const JUMP_3D: f32 = 7.0;

/// Where things were a tick ago, and how they were turned.
#[derive(Debug, Default)]
pub(super) struct Between {
    was: FxHashMap<EntityId, ([f32; 2], f32)>,
    /// The same for shapes and cameras in a 3D level, by their slots.
    was3: Vec<Option<Was3>>,
    /// How many times that was noted.
    notes: u64,
    camera: Option<[f32; 2]>,
    /// How far back the camera is drawn.
    camera_by: [f32; 2],
    /// How much of the way back things are drawn: 1 just as a tick has run,
    /// 0 as the next is due.
    back: f32,
}

/// Where something of a 3D level was a tick ago.
#[derive(Debug, Clone, Copy)]
struct Was3 {
    id: EntityId,
    /// When it last changed then ([`World::stamp3`]).
    stamp: Option<u64>,
    /// Which time it was noted last.
    note: u64,
    place: Place3,
}

impl Between {
    /// Everything stays where it is.
    pub(super) fn clear(&mut self) {
        self.was.clear();
        self.was3.clear();
        self.camera = None;
        self.camera_by = [0.0; 2];
        self.back = 0.0;
    }

    /// Notes where those of `world` in `seen` are, and the camera's middle,
    /// just before a tick runs.
    pub(super) fn note(&mut self, world: &World, seen: &[EntityId], camera: [f32; 2]) {
        self.was.clear();
        self.was.extend(seen.iter().filter_map(|id| {
            let placed = world.world_transform(*id)?;
            Some((*id, (placed.position, placed.rotation)))
        }));
        self.camera = Some(camera);
        self.notes += 1;
        let note = self.notes;
        for kind in [Kind::Shape3, Kind::Model3, Kind::Line3, Kind::Camera3] {
            for id in world.having(kind) {
                let (slot, stamp) = (id.slot(), world.stamp3(id));
                if self.was3.len() <= slot {
                    self.was3.resize(slot + 1, None);
                }
                // Most things stand where they stood.
                let is_same = |was: &Was3| stamp.is_some() && was.id == id && was.stamp == stamp;
                if let Some(was) = self.was3[slot].as_mut().filter(|was| is_same(was)) {
                    was.note = note;
                    continue;
                }
                self.was3[slot] = world.place3(id).map(|place| Was3 {
                    id,
                    stamp,
                    note,
                    place,
                });
            }
        }
    }

    /// Where `id` of a 3D level was a tick ago.
    fn was3(&self, id: EntityId) -> Option<&Was3> {
        let was = self.was3.get(id.slot())?.as_ref();
        was.filter(|was| was.id == id && was.note == self.notes)
    }

    /// Whether `id` of a 3D level, last changed at `stamp`, is drawn where it is.
    pub(super) fn is_still3(&self, id: EntityId, stamp: u64) -> bool {
        let was = self.was3(id).filter(|_| self.back > 0.0);
        was.is_none_or(|was| was.stamp == Some(stamp))
    }

    /// Where `id` of a 3D level is drawn, on its way.
    pub(super) fn place3(&self, world: &World, id: EntityId) -> Option<Place3> {
        let was = self.was3(id);
        if let Some(was) = was.filter(|was| was.stamp.is_some() && was.stamp == world.stamp3(id)) {
            return Some(was.place);
        }
        Some(self.on_its_way3(id, world.place3(id)?))
    }

    /// Where `id` of a 3D level is drawn, on its way to `now`, where it is.
    pub(super) fn on_its_way3(&self, id: EntityId, now: Place3) -> Place3 {
        let was = self.was3(id).filter(|_| self.back > 0.0);
        let Some(was) = was.map(|was| was.place).filter(|was| *was != now) else {
            return now;
        };
        let by = along(was.at, now.at, -1.0);
        // The same way still, near enough, for each of its own ways.
        let cos = SPUN.cos();
        let turns = was.turn.0.iter().zip(now.turn.0);
        if length(by) > JUMP_3D || turns.into_iter().any(|(a, b)| dot(*a, b) < cos) {
            return now;
        }
        Place3 {
            at: along(now.at, by, self.back),
            turn: now.turn.towards(&was.turn, self.back),
            size: now.size,
        }
    }

    /// A frame is drawn `share` of the way from the last tick to the next,
    /// the camera's middle at `camera` as the game has it.
    pub(super) fn draw_at(&mut self, share: f64, camera: [f32; 2]) {
        self.back = (1.0 - share).clamp(0.0, 1.0) as f32;
        self.camera_by = self
            .camera
            .map_or([0.0; 2], |was| self.back_from(camera, was));
    }

    /// Moves what `shown` draws back to where it's drawn.
    pub(super) fn move_back(&self, world: &World, shown: &mut [(EntityId, Sprite)]) {
        if self.back == 0.0 {
            return;
        }
        // An entity's sprites come one after another: asked about once.
        let mut last = None;
        for (id, sprite) in shown {
            let way = match last {
                Some((same, way)) if same == *id => way,
                _ => self.way_back(world, *id),
            };
            last = Some((*id, way));
            let Some((by, turn, middle)) = way else {
                continue;
            };
            if turn != 0.0 {
                // Turned about its entity's place.
                let (sin, cos) = turn.sin_cos();
                let [x, y] = [0, 1].map(|n| sprite.position[n] - middle[n]);
                sprite.position = [middle[0] + x * cos - y * sin, middle[1] + x * sin + y * cos];
                sprite.rotation += turn;
            }
            sprite.position[0] += by[0];
            sprite.position[1] += by[1];
        }
    }

    /// How far back `id` is drawn from where it is in `world`.
    pub(super) fn shift(&self, world: &World, id: EntityId) -> [f32; 2] {
        self.way_back(world, id).map_or([0.0; 2], |(by, _, _)| by)
    }

    /// How far back `id` is drawn turned from how it is in `world`.
    pub(super) fn turn(&self, world: &World, id: EntityId) -> f32 {
        self.way_back(world, id).map_or(0.0, |(_, turn, _)| turn)
    }

    /// How far back `id` is drawn, and turned, and where it is in `world`:
    /// none for one that didn't move.
    fn way_back(&self, world: &World, id: EntityId) -> Option<([f32; 2], f32, [f32; 2])> {
        if self.back == 0.0 {
            return None;
        }
        let (was, turned) = self.was.get(&id)?;
        let now = world.world_transform(id)?;
        if now.position == *was && now.rotation == *turned {
            return None;
        }
        let by = self.back_from(now.position, *was);
        let around = std::f32::consts::TAU;
        let turn = turned - now.rotation;
        let turn = turn - (turn / around).round() * around;
        let jumped = by == [0.0; 2] && now.position != *was;
        let turn = if turn.abs() > SPUN || jumped {
            0.0
        } else {
            turn * self.back
        };
        Some((by, turn, now.position))
    }

    /// How far back the camera is drawn.
    pub(super) fn camera_by(&self) -> [f32; 2] {
        self.camera_by
    }

    /// How much of `tick` seconds things are drawn back.
    pub(super) fn late(&self, tick: f32) -> f32 {
        self.back * tick
    }

    fn back_from(&self, now: [f32; 2], was: [f32; 2]) -> [f32; 2] {
        let way = [was[0] - now[0], was[1] - now[1]];
        if way[0].hypot(way[1]) > JUMP {
            return [0.0; 2];
        }
        way.map(|v| v * self.back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::world::Transform;

    #[test]
    fn things_are_drawn_on_their_way_but_never_across_a_jump() {
        let mut world = World::default();
        let [walks, stands, jumps] =
            [1.0, 2.0, 3.0].map(|x| world.spawn("Thing", Transform::at([x, 0.0])));
        let later = world.spawn("Later", Transform::at([0.0, 0.0]));
        let mut between = Between::default();
        between.note(&world, &[walks, stands, jumps], [0.0, 0.0]);
        world.place_mut(walks).unwrap().position = [2.0, 0.0];
        world.place_mut(jumps).unwrap().position = [50.0, 0.0];
        world.place_mut(later).unwrap().position = [1.0, 0.0];
        let drawn = |share: f64, id| {
            let mut between = Between {
                was: between.was.clone(),
                ..Between::default()
            };
            between.draw_at(share, [0.0; 2]);
            between.shift(&world, id)[0]
        };
        assert_eq!(drawn(0.0, walks), -1.0, "where it was");
        assert_eq!(drawn(0.25, walks), -0.75);
        assert_eq!(drawn(1.0, walks), 0.0, "where it is");
        assert_eq!(drawn(0.0, stands), 0.0);
        assert_eq!(drawn(0.0, jumps), 0.0);
        assert_eq!(drawn(0.0, later), 0.0, "not seen a tick ago");
        between.draw_at(0.5, [1.0, 2.0]);
        assert_eq!(between.camera_by(), [-0.5, -1.0]);
        assert_eq!(between.late(0.1), 0.05);
        between.clear();
        assert_eq!(between.shift(&world, walks), [0.0; 2]);
    }

    #[test]
    fn in_3d_things_are_drawn_on_their_way_too() {
        use game::in3d::{In3d, Shape3, Turn3};
        let mut world = World::default();
        let id = world.spawn("Crate", Transform::default());
        world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
            shape: Some(Shape3::default()),
            ..In3d::at([1.0, 2.0, 3.0])
        }));
        let mut between = Between::default();
        between.note(&world, &[], [0.0; 2]);
        let put = |world: &mut World, at: [f32; 3], up: f32| {
            let place = Place3 {
                at,
                turn: Turn3::from_degrees([0.0, up, 0.0]),
                size: 1.0,
            };
            world.put3(id, &place);
        };
        put(&mut world, [2.0, 2.0, 3.0], 20.0);
        between.draw_at(0.25, [0.0; 2]);
        let drawn = between.place3(&world, id).unwrap();
        assert!((drawn.at[0] - 1.25).abs() < 1.0e-5, "{drawn:?}");
        assert!((drawn.turn.degrees()[1] - 5.0).abs() < 0.1, "{drawn:?}");
        put(&mut world, [30.0, 2.0, 3.0], 20.0);
        assert_eq!(between.place3(&world, id), world.place3(id), "it jumped");
    }

    #[test]
    fn what_turns_is_drawn_on_its_way_the_short_way_round() {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let mut world = World::default();
        let wheel = world.spawn("Wheel", Transform::at([1.0, 0.0]));
        world.place_mut(wheel).unwrap().rotation = TAU - 0.1;
        let mut between = Between::default();
        between.note(&world, &[wheel], [0.0, 0.0]);
        world.place_mut(wheel).unwrap().rotation = 0.1;
        between.draw_at(0.0, [0.0; 2]);
        assert!((between.turn(&world, wheel) + 0.2).abs() < 1e-5);
        // A picture off its middle goes round it.
        world.place_mut(wheel).unwrap().rotation = TAU - 0.1 + FRAC_PI_2;
        let mut sprite = Sprite::new(render::PictureId::nth(0), [1.0, 1.0]);
        sprite.rotation = FRAC_PI_2;
        let mut shown = [(wheel, sprite)];
        between.move_back(&world, &mut shown);
        let drawn = &shown[0].1;
        assert!((drawn.position[0] - 2.0).abs() < 1e-5 && drawn.position[1].abs() < 1e-5);
        assert!(drawn.rotation.abs() < 1e-5);
    }

    #[test]
    #[ignore = "the scale check, run at a stage's end"]
    fn scale_drawing_2000_things_between_ticks() {
        let mut world = World::default();
        let ids: Vec<EntityId> = (0..2_000)
            .map(|n| world.spawn("Thing", Transform::at([n as f32, 0.0])))
            .collect();
        let picture = render::PictureId::nth(0);
        let mut shown: Vec<(EntityId, Sprite)> = ids
            .iter()
            .map(|id| (*id, Sprite::new(picture, [0.0, 0.0])))
            .collect();
        let mut between = Between::default();
        let start = std::time::Instant::now();
        for _ in 0..100 {
            between.note(&world, &ids, [0.0, 0.0]);
            between.draw_at(0.5, [0.0, 0.0]);
            between.move_back(&world, &mut shown);
        }
        let ms = start.elapsed().as_secs_f64() * 10.0;
        println!("scale | 2,000 things drawn between ticks, a frame | {ms:.2} ms (budget 0.3 ms)");
        assert!(ms < 0.3, "{ms:.2} ms, over its budget of 0.3 ms");
    }
}
