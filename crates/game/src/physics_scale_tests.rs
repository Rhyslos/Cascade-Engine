//! The physics at the sizes it's built towards, timed: run by hand, on a
//! quiet computer, at a stage's end. Each prints a line for docs/scale.md.

use crate::areas::{What, ZoneArea};
use crate::body::Body;
use crate::character::Character;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::input::{Actions, Devices};
use crate::joints::{Is, Joint};
use crate::strands::{Strand, Strands};
use crate::world::{EntityId, Transform, World};
use crate::zones::{Zone, ZoneShape};
use std::time::Instant;

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn thing(world: &mut World, at: [f32; 2], shape: Shape, falls: bool) -> EntityId {
    let id = world.spawn("Thing", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider {
        turns: falls,
        ..Collider::solid(shape)
    });
    entity.body = falls.then(Box::<Body>::default);
    id
}

fn floor(world: &mut World) {
    let size = [2_000.0, 1.0];
    let offset = [0.0, -0.5];
    thing(world, [0.0, 0.0], Shape::Box { size, offset }, false);
}

fn step(world: &mut World) {
    world.step_bodies(TICK, PER_UNIT);
    let done = world.break_due(TICK, PER_UNIT);
    for id in done.broken.iter().chain(&done.faded) {
        world.despawn(*id);
    }
}

/// The middle time of `count` goes at `each`, in milliseconds, said as
/// `what`, and held to `budget`.
fn timed(what: &str, budget: f64, count: usize, mut each: impl FnMut(usize)) {
    let mut times: Vec<f64> = (0..count)
        .map(|n| {
            let start = Instant::now();
            each(n);
            start.elapsed().as_secs_f64() * 1_000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    let ms = times[count / 2];
    println!("scale | {what} | {ms:.3} ms (budget {budget} ms)");
    assert!(
        ms < budget,
        "{what}: {ms:.3} ms, over its budget of {budget}"
    );
}

/// `count` crates in a heap, never asleep.
fn heap(world: &mut World, count: usize) -> Vec<EntityId> {
    (0..count)
        .map(|n| {
            let (row, across) = (n / 40, n % 40);
            let x = across as f32 * 1.1 - 22.0 + (row % 2) as f32 * 0.4;
            let id = thing(world, [x, row as f32 * 1.3 + 0.5], NEW_BOX, true);
            world.get_mut(id).unwrap().body.as_mut().unwrap().sleeps = false;
            id
        })
        .collect()
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_crates_awake() {
    let mut world = World::default();
    floor(&mut world);
    heap(&mut world, 1_000);
    (0..120).for_each(|_| step(&mut world));
    timed("1,000 crates awake in a heap, a tick", 3.0, 121, |_| {
        step(&mut world);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_10000_crates_asleep() {
    let mut world = World::default();
    world.set_full_movement(true);
    for far in -2..=2 {
        let size = [1_000.0, 1.0];
        let offset = [0.0, -0.5];
        let at = [far as f32 * 1_000.0, 0.0];
        thing(&mut world, at, Shape::Box { size, offset }, false);
    }
    for n in 0..10_000 {
        let at = [(n / 4) as f32 * 1.5 - 1_850.0, (n % 4) as f32];
        thing(&mut world, at, NEW_BOX, true);
    }
    let hero = thing(&mut world, [-1_900.0, 0.0], NEW_BOX, false);
    world.get_mut(hero).unwrap().character = Some(Box::<Character>::default());
    (0..240).for_each(|_| step(&mut world));
    let asleep = world
        .iter()
        .filter(|(_, e)| e.body.as_ref().is_some_and(|b| b.asleep));
    assert_eq!(asleep.count(), 10_000);
    timed("10,000 crates asleep, a tick", 0.1, 121, |_| {
        step(&mut world)
    });
    // Someone walking about beside them.
    let mut devices = Devices::default();
    devices.set("A", true);
    timed("the same, with a hero walking", 0.2, 121, |_| {
        step(&mut world);
        let frame = devices.sample(&Actions::default());
        world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_things_made_and_taken_away() {
    let mut world = World::default();
    floor(&mut world);
    for n in 0..5_000 {
        let at = [(n / 5) as f32 * 1.5 - 900.0, (n % 5) as f32];
        thing(&mut world, at, NEW_BOX, true);
    }
    (0..240).for_each(|_| step(&mut world));
    timed(
        "50 things made and taken away among 5,000, a tick",
        1.0,
        121,
        |n| {
            let made: Vec<EntityId> = (0..50)
                .map(|m| thing(&mut world, [m as f32 * 2.0 - 1_100.0, 5.0], NEW_BOX, true))
                .collect();
            for id in &made {
                world.knock(*id, [0.1, n as f32 * 0.01], None, PER_UNIT);
            }
            step(&mut world);
            made.into_iter().for_each(|id| world.despawn(id));
        },
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_asking_what_touches_500_of_1000() {
    let mut world = World::default();
    floor(&mut world);
    let crates = heap(&mut world, 1_000);
    (0..120).for_each(|_| step(&mut world));
    let mut found = 0;
    timed(
        "asking 500 of 1,000 crates what they touch and how hard",
        1.0,
        61,
        |_| {
            for id in &crates[..500] {
                found += world.touching(*id).len() + world.contacts(*id).len();
            }
        },
    );
    assert!(found > 0);
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_500_joints() {
    let mut world = World::default();
    for chain in 0..25 {
        let mut last = None;
        for n in 0..20 {
            let shape = Shape::Pill {
                size: [0.2, 0.6],
                offset: [0.0, 0.0],
            };
            let link = thing(
                &mut world,
                [chain as f32 * 2.0, n as f32 * -0.5],
                shape,
                true,
            );
            let entity = world.get_mut(link).unwrap();
            entity.body.as_mut().unwrap().sleeps = false;
            entity.joint = Some(Box::new(Joint {
                to: last,
                at: [0.0, 0.25],
                ..Joint::new(Is::Pin)
            }));
            last = Some(link);
        }
    }
    timed("25 chains of 20 links swinging, a tick", 1.0, 121, |n| {
        if n % 30 == 0 {
            for id in world.having(crate::kinds::Kind::Joint) {
                world.knock(id, [0.3, 0.0], None, PER_UNIT);
            }
        }
        step(&mut world);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_300_things_afloat() {
    let mut world = World::default();
    let pool = world.spawn("Pool", Transform::default());
    world.get_mut(pool).unwrap().zone = Some(Zone {
        shape: ZoneShape::Box {
            size: [700.0, 20.0],
            offset: [0.0, -10.0],
        },
        area: Some(Box::new(ZoneArea::new(What::Water))),
        ..Zone::default()
    });
    for n in 0..300 {
        let id = thing(&mut world, [n as f32 * 2.0 - 300.0, 0.0], NEW_BOX, true);
        world.get_mut(id).unwrap().body.as_mut().unwrap().sleeps = false;
    }
    timed("300 crates afloat, a tick", 1.0, 121, |_| step(&mut world));
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_20_people_limp() {
    let skeleton = crate::limp::tests::person();
    let mut world = World::default();
    floor(&mut world);
    for n in 0..20 {
        let id = world.spawn("Person", Transform::at([n as f32 * 1.2, 1.0]));
        world.get_mut(id).unwrap().skeleton = Some(Box::new(crate::skeletons::OnEntity {
            file: "person".to_string(),
            ..Default::default()
        }));
        world.go_limp(
            id,
            &skeleton,
            crate::limp::Which::All,
            (0.0, None),
            0.0,
            PER_UNIT,
        );
    }
    let of = |_: &str| Some(&skeleton);
    timed("20 people falling limp, a tick", 1.5, 61, |_| {
        world.hold_limbs(&of, 0.0, PER_UNIT);
        step(&mut world);
        world.follow_limbs(&of, 0.0, TICK, PER_UNIT);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_200_tufts_of_grass_in_view() {
    let mut world = World::default();
    for n in 0..200 {
        let id = world.spawn("Grass", Transform::at([n as f32 * 0.2 - 20.0, 0.0]));
        world.get_mut(id).unwrap().strand = Some(Box::new(Strand::grass()));
    }
    let mut strands = Strands::default();
    let seen = [[-40.0, -20.0], [40.0, 20.0]];
    timed("200 tufts of grass, 1,400 blades, a frame", 1.0, 121, |n| {
        strands.step(&world, n as f64 / 60.0, &seen, false);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_40_things_shattered_at_once() {
    let mut world = World::default();
    floor(&mut world);
    let all: Vec<EntityId> = (0..40)
        .map(|n| thing(&mut world, [n as f32 * 2.0, 0.0], NEW_BOX, true))
        .collect();
    step(&mut world);
    let mut all = all.into_iter();
    timed("something shattered into 12 bits", 0.5, 40, |_| {
        let id = all.next().unwrap();
        assert!(world.shatter(id, 12, None, PER_UNIT).len() > 8);
        world.despawn(id);
    });
    timed("a tick with 480 bits lying about", 2.5, 61, |_| {
        step(&mut world)
    });
}
