use super::*;
use crate::body::Moves;
use crate::character::Character;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::input::{Actions, Devices};
use crate::joints::{Is, Joint};
use crate::random::Random;

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn put(world: &mut World, at: [f32; 2], shape: Shape, falls: bool) -> EntityId {
    let id = world.spawn("Thing", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider {
        turns: falls,
        ..Collider::solid(shape)
    });
    entity.body = falls.then(Box::default);
    id
}

/// A busy level: a floor, crates, a lift, someone running about, and code
/// that knocks, makes, takes away and moves things.
struct Busy {
    world: World,
    crates: Vec<EntityId>,
    lift: EntityId,
    random: Random,
    devices: Devices,
}

impl Busy {
    fn new() -> Self {
        let mut world = World::default();
        world.set_full_movement(true);
        let size = [60.0, 1.0];
        let offset = [0.0, -0.5];
        put(&mut world, [0.0, 0.0], Shape::Box { size, offset }, false);
        let crates: Vec<EntityId> = (0..30)
            .map(|n| {
                let at = [(n % 6) as f32 * 1.1 - 3.0, 0.5 + (n / 6) as f32 * 1.3];
                put(&mut world, at, NEW_BOX, true)
            })
            .collect();
        let lift = put(&mut world, [6.0, 0.0], NEW_BOX, true);
        let body = world.get_mut(lift).unwrap().body.as_mut().unwrap();
        body.moves = Moves::ByHand;
        let mut last = None;
        for n in 0..6 {
            let link = put(&mut world, [-1.0 + n as f32 * 0.6, 9.0], NEW_BOX, true);
            let is = if n == 5 { Is::Elastic } else { Is::Pin };
            let joint = Joint {
                to: last,
                at: [-0.3, 0.0],
                breaks: (n == 3).then_some(4_000.0),
                ..Joint::new(is)
            };
            world.get_mut(link).unwrap().joint = Some(Box::new(joint));
            last = Some(link);
        }
        // A pool under them, and every third of them a vase.
        let pool = world.spawn("Pool", Transform::at([0.0, 0.0]));
        world.get_mut(pool).unwrap().zone = Some(crate::zones::Zone {
            shape: crate::zones::ZoneShape::Box {
                size: [6.0, 3.0],
                offset: [0.0, 1.0],
            },
            area: Some(Box::new(crate::areas::ZoneArea {
                varies: 0.5,
                ..crate::areas::ZoneArea::new(crate::areas::What::Water)
            })),
            ..Default::default()
        });
        for id in crates.iter().step_by(3) {
            world.get_mut(*id).unwrap().breaks = Some(Box::new(crate::breaking::Breaks {
                hard: 4.0,
                lasts: 1.0,
                ..Default::default()
            }));
        }
        let hero = put(&mut world, [-8.0, 0.0], NEW_BOX, false);
        world.get_mut(hero).unwrap().character = Some(Box::<Character>::default());
        Self {
            world,
            crates,
            lift,
            random: Random::new(4),
            devices: Devices::default(),
        }
    }

    fn tick(&mut self, tick: u64) {
        self.world.step_bodies(TICK, PER_UNIT);
        let done = self.world.break_due(TICK, PER_UNIT);
        for id in done.broken.iter().chain(&done.faded) {
            self.world.despawn(*id);
        }
        self.crates.retain(|id| self.world.get(*id).is_some());
        self.devices.set("D", tick % 200 < 130);
        self.devices.set("A", tick % 200 >= 130);
        self.devices.set("Space", tick % 50 < 10);
        let frame = self.devices.sample(&Actions::default());
        self.world.run_characters(&frame, TICK, PER_UNIT, 0.0);
        let pick = (self.random.float() * self.crates.len() as f64) as usize;
        let one = self.crates[pick];
        let world = &mut self.world;
        match (self.random.float() * 24.0) as u32 {
            0 => {
                world.knock(one, [6.0, 9.0], Some([0.0, 1.0]), PER_UNIT);
            }
            1 => {
                world.despawn(one);
                self.crates.swap_remove(pick);
            }
            2 => self.crates.push(put(world, [0.0, 7.0], NEW_BOX, true)),
            3 => *world.place_mut(one).unwrap() = Transform::at([2.0, 6.0]),
            10 => {
                let hero = world.having(crate::kinds::Kind::Character)[0];
                let _ = world.carry(hero, one, [0.0, 1.2]);
            }
            11 => {
                world.drop_held(one);
            }
            12 => {
                world.pull_to(one, [0.0, 8.0], [0.2, 0.2]);
            }
            4 => world.get_mut(one).unwrap().body.as_mut().unwrap().gravity = -0.3,
            5 => {
                world.set_speed(one, Some([-5.0, 5.0]), Some(3.0), PER_UNIT);
            }
            6 => world.set_never_meet(one, self.crates[0], tick.is_multiple_of(2)),
            7 => {
                world.push_body(one, [40.0, 80.0], None, PER_UNIT);
            }
            _ => {}
        }
        let up = (tick as f32 / 40.0).sin() * 2.0 + 2.0;
        world.glide_body(self.lift, [6.0, up], None, PER_UNIT);
    }
}

#[test]
fn going_on_from_any_second_comes_out_the_same_to_the_last_bit() {
    let mut busy = Busy::new();
    let mut recorder = Recorder::new(10, 60);
    let mut prints = std::collections::BTreeMap::new();
    let mut places = std::collections::BTreeMap::new();
    for tick in 1..=900 {
        busy.tick(tick);
        recorder.note(&mut busy.world, tick);
        prints.insert(tick, busy.world.physics_print());
        let all: Vec<_> = busy
            .world
            .iter()
            .map(|(id, _)| busy.world.local(id))
            .collect();
        places.insert(tick, all);
    }
    let (first, last) = recorder.kept().unwrap();
    assert_eq!((first, last), (301, 900), "the last ten seconds");
    for tick in (first..=last).step_by(37).chain([last]) {
        let world = recorder.at(tick, None).unwrap();
        assert_eq!(world.physics_print(), prints[&tick], "tick {tick}");
        let all: Vec<_> = world.iter().map(|(id, _)| world.local(id)).collect();
        assert_eq!(all, places[&tick], "tick {tick}");
    }
    // Stepped on from one already made again, it's the same too.
    let mut from = None;
    for tick in 420..480 {
        let world = recorder.at(tick, from.take()).unwrap();
        assert_eq!(world.physics_print(), prints[&tick], "tick {tick}");
        from = Some((tick, world));
    }
    assert!(
        recorder.at(first - 60, None).is_none(),
        "longer ago is gone"
    );
}

#[test]
fn being_written_down_changes_nothing() {
    let (mut plain, mut kept) = (Busy::new(), Busy::new());
    let mut recorder = Recorder::new(2, 60);
    for tick in 1..=300 {
        plain.tick(tick);
        kept.tick(tick);
        recorder.note(&mut kept.world, tick);
    }
    assert_eq!(plain.world.physics_print(), kept.world.physics_print());
}

#[test]
fn a_gap_or_another_world_starts_it_afresh() {
    let mut busy = Busy::new();
    let mut recorder = Recorder::new(5, 60);
    for tick in 1..=100 {
        busy.tick(tick);
        recorder.note(&mut busy.world, tick);
    }
    assert_eq!(recorder.kept(), Some((1, 100)));
    busy.tick(103);
    recorder.note(&mut busy.world, 103);
    assert_eq!(recorder.kept(), Some((103, 103)));
    recorder.note(&mut Busy::new().world, 104);
    assert_eq!(recorder.kept(), Some((104, 104)));
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_keeping_1000_crates_awake() {
    let mut world = World::default();
    let size = [400.0, 1.0];
    let offset = [0.0, -0.5];
    put(&mut world, [0.0, 0.0], Shape::Box { size, offset }, false);
    for n in 0..1_000 {
        let at = [(n % 50) as f32 * 1.05 - 26.0, 0.5 + (n / 50) as f32 * 1.2];
        put(&mut world, at, NEW_BOX, true);
    }
    let mut recorder = Recorder::new(10, 60);
    let (mut most, mut all) = (0.0_f64, 0.0);
    for tick in 1..=240 {
        world.step_bodies(TICK, PER_UNIT);
        let began = std::time::Instant::now();
        recorder.note(&mut world, tick);
        let took = began.elapsed().as_secs_f64() * 1e3;
        most = most.max(took);
        all += took;
    }
    println!(
        "keeping: {:.3} ms a tick, {most:.2} ms at a mark",
        all / 240.0
    );
}

#[test]
fn a_3d_level_s_last_seconds_stand_as_they_did_and_go_on_from_there() {
    use crate::in3d::{In3d, Shape3};
    use crate::solid3::{Body3, Collider3};
    let mut world = World::default();
    let mut add = |name: &str, at: [f32; 3], size: [f32; 3], falls: bool| {
        let id = world.spawn(name, Transform::default());
        world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
            shape: Some(Shape3 {
                size,
                ..Shape3::default()
            }),
            collider: Some(Collider3::default()),
            body: falls.then(Body3::default),
            ..In3d::at(at)
        }));
        id
    };
    add("Floor", [0.0, -1.0, 0.0], [40.0, 1.0, 40.0], false);
    let mut crates = Vec::new();
    for n in 0..12 {
        let at = [0.3 * (n % 3) as f32, 0.6 + 1.1 * n as f32, 0.0];
        crates.push(add("Crate", at, [1.0; 3], true));
    }
    world.get_mut(crates[11]).unwrap().breaks = Some(Box::new(crate::breaking::Breaks {
        hard: 3.0,
        lasts: 2.0,
        ..Default::default()
    }));
    let of = |world: &World| -> Vec<(EntityId, Option<In3d>)> {
        let all = world.iter();
        all.map(|(id, e)| (id, e.in3d.as_deref().cloned()))
            .collect()
    };
    let mut recorder = Recorder::new(4, 60);
    let mut stood = Vec::new();
    for tick in 0..400_u64 {
        world.step_bodies(TICK, PER_UNIT);
        let done = world.break_due(TICK, PER_UNIT);
        for id in done.broken.iter().chain(&done.faded) {
            world.despawn(*id);
        }
        if tick % 60 == 30 {
            let hits = crate::body_calls3::Hits::Once;
            world.knock3(crates[2], [2.0, 6.0, 1.0], None, hits);
            crates[0] = crates[3];
        }
        recorder.note(&mut world, tick);
        stood.push(of(&world));
    }
    let (first, last) = recorder.kept().unwrap();
    assert_eq!(last, 399);
    for tick in [first, 200, 299, 333, last] {
        let back = recorder.at(tick, None).unwrap();
        assert_eq!(of(&back), stood[tick as usize], "{tick}");
    }
    // A tick on from one shown, and the physics by itself from there.
    let shown = recorder.at(300, None).unwrap();
    let mut back = recorder.at(301, Some((300, shown))).unwrap();
    assert_eq!(of(&back), stood[301]);
    back.step_alone(&|_| None, 0.0, TICK, PER_UNIT);
    let high = |all: &[(EntityId, Option<In3d>)]| {
        all.iter()
            .filter_map(|(_, is)| Some(is.as_ref()?.position[1]))
            .sum::<f32>()
    };
    assert!((high(&of(&back)) - high(&stood[302])).abs() < 0.05);
    assert!(back.body_counts().bodies > 10);
}
