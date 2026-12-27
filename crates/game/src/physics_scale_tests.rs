//! The physics at the sizes it's built towards, timed: run by hand, on a
//! quiet computer, at a stage's end. Each prints a line for docs/scale.md.

use crate::areas::{What, ZoneArea};
use crate::body::Body;
use crate::character::Character;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::input::{Actions, Devices};
use crate::joints::{Is, Joint};
use crate::strands::{Strand, Strands};
use crate::tiles::{Tile, TileMap};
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
    let grass = world.spawn("Grass", Transform::default());
    world.get_mut(grass).unwrap().strand = Some(Box::new(Strand::grass()));
    let mut strands = Strands::default();
    let seen = [[-20.0, -20.0], [20.0, 20.0]];
    timed(
        "the same, a tuft of grass among them, a frame",
        0.5,
        121,
        |n| {
            strands.step(&world, n as f64 / 60.0, &seen, false);
        },
    );
    timed("the same, with a hero walking", 0.2, 121, |_| {
        step(&mut world);
        let frame = devices.sample(&Actions::default());
        world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    });
    let one = thing(&mut world, [-1_880.0, 9.0], NEW_BOX, true);
    let body = world.get_mut(one).unwrap().body.as_mut().unwrap();
    body.frozen = true;
    timed("the same, with one held still by code", 0.1, 121, |_| {
        step(&mut world);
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

/// A tile map of 1,000 by 100 cells, all solid, its top at 0, whose tiles
/// break at `strength`.
fn ground(world: &mut World, strength: f32) -> EntityId {
    let mut map = TileMap::new("tiles", [16, 16]);
    map.tiles = std::sync::Arc::new(vec![Tile {
        name: "Brick".to_string(),
        strength,
        ..crate::body_ground::tests::plain_tile()
    }]);
    map.paint_area((-500, -100), (499, -1), Some("Brick"));
    let id = world.spawn("Map", Transform::default());
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    id
}

fn area(world: &mut World, at: [f32; 2], does: What) {
    let id = world.spawn("Area", Transform::at(at));
    let size = [8.0, 6.0];
    let offset = [0.0, 0.0];
    world.get_mut(id).unwrap().zone = Some(Zone {
        shape: ZoneShape::Box { size, offset },
        area: Some(Box::new(ZoneArea::new(does))),
        ..Zone::default()
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_characters_among_bodies_and_areas() {
    let mut world = World::default();
    world.set_full_movement(true);
    ground(&mut world, 0.0);
    for n in 0..1_000 {
        let (size, offset) = ([0.6, 1.8], [0.0, 0.9]);
        let at = [n as f32 * 0.9 - 450.0, 0.0];
        let id = thing(&mut world, at, Shape::Box { size, offset }, false);
        world.get_mut(id).unwrap().character = Some(Box::<Character>::default());
    }
    for n in 0..100 {
        let x = n as f32 * 9.0 - 449.5;
        thing(&mut world, [x, 3.0], NEW_BOX, true);
        area(&mut world, [x, 50.0], What::Wind);
    }
    let mut devices = Devices::default();
    devices.set("A", true);
    let mut tick = |world: &mut World| {
        step(world);
        let frame = devices.sample(&Actions::default());
        world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    };
    (0..30).for_each(|_| tick(&mut world));
    let what = "1,000 characters walking among 100 crates and 100 areas, a tick";
    timed(what, 12.0, 61, |_| tick(&mut world));
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_500_crates_in_200_areas() {
    let mut world = World::default();
    floor(&mut world);
    for n in 0..200 {
        let does = if n % 2 == 0 { What::Water } else { What::Wind };
        area(&mut world, [n as f32 * 10.0 - 1_000.0, 2.0], does);
    }
    for n in 0..500 {
        let id = thing(&mut world, [n as f32 * 4.0 - 1_000.0, 2.0], NEW_BOX, true);
        world.get_mut(id).unwrap().body.as_mut().unwrap().sleeps = false;
    }
    (0..60).for_each(|_| step(&mut world));
    timed("500 crates in 200 areas, a tick", 2.5, 61, |_| {
        step(&mut world);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_sweeps_on_a_slant() {
    use crate::asking::{Asked, Looking};
    let mut world = World::default();
    ground(&mut world, 0.0);
    heap(&mut world, 1_000);
    (0..120).for_each(|_| step(&mut world));
    let looking = Looking::default();
    timed(
        "100 lines 30 units long through 1,000 crates",
        6.0,
        31,
        |_| {
            for n in 0..100 {
                let from = Asked::Point([n as f32 - 50.0, 20.0]);
                world.sweep_all(&from, [25.0, -15.0], &looking, PER_UNIT);
            }
        },
    );
    timed(
        "a line 250 units long through a big tile map",
        0.5,
        31,
        |_| {
            let from = Asked::Point([-100.0, 60.0]);
            world.sweep_all(&from, [200.0, -160.0], &looking, PER_UNIT);
        },
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_digging_and_blasting_a_big_tile_map() {
    let mut world = World::default();
    let map = ground(&mut world, 5.0);
    for n in 0..2_000 {
        let (size, offset) = ([0.4, 0.4], [0.0, 0.2]);
        let at = [n as f32 * 0.5 - 499.0, 0.0];
        thing(&mut world, at, Shape::Box { size, offset }, true);
    }
    (0..120).for_each(|_| step(&mut world));
    let what = "a tile dug each tick from 100,000, with 2,000 crates lying on them";
    timed(what, 2.5, 121, |n| {
        let map = world.get_mut(map).unwrap().tiles.as_deref_mut();
        map.unwrap().paint((n as i32 * 3 - 200, -1), None);
        step(&mut world);
    });
    timed("a blast that breaks 60 tiles of 100,000", 6.0, 5, |n| {
        let at = [n as f32 * 30.0 + 200.0, 0.5];
        world.blast(at, 6.0, 100.0, true, PER_UNIT);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_body_of_500_children() {
    let mut world = World::default();
    floor(&mut world);
    let (size, offset) = ([40.0, 1.0], [0.0, 0.0]);
    let whole = thing(&mut world, [0.0, 0.5], Shape::Box { size, offset }, true);
    let children: Vec<EntityId> = (0..500)
        .map(|n| {
            let at = Transform::at([n as f32 * 0.05 - 12.0, 1.0]);
            let id = world.spawn_child(whole, "Child", at);
            let size = [0.04, 0.4];
            world.get_mut(id).unwrap().collider = Some(Collider {
                turns: true,
                ..Collider::solid(Shape::Box { size, offset })
            });
            id
        })
        .collect();
    step(&mut world);
    timed("a body whose 500 children all move, a tick", 3.0, 31, |n| {
        for id in &children {
            world.place_mut(*id).unwrap().position[1] = 1.0 + (n % 2) as f32 * 0.01;
        }
        step(&mut world);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_crates_with_code_that_hears_nothing() {
    let mut world = World::default();
    floor(&mut world);
    let crates = heap(&mut world, 1_000);
    let code = "module Crate { }\nend\n";
    let mut bridge = crate::bridge::Bridge::cas(code, "crate.cas", 1, &[]).unwrap();
    crates.iter().for_each(|id| bridge.put_on(*id, "Crate"));
    let frame = crate::input::Frame::default();
    bridge.tick(&mut world, &frame, 0).unwrap();
    let what = "1,000 crates landing, with code on each that hears nothing, a tick";
    timed(what, 4.0, 60, |n| {
        bridge.tick(&mut world, &frame, n as u64 + 1).unwrap();
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_level_opened_with_10000_bodies_on_tiles() {
    let mut world = World::default();
    ground(&mut world, 0.0);
    for n in 0..10_000 {
        let at = [(n / 10) as f32 * 0.99 - 495.0, (n % 10) as f32];
        let shape = Shape::Box {
            size: [0.9, 1.0],
            offset: [0.0, 0.5],
        };
        thing(&mut world, at, shape, true);
    }
    let held = world.clone();
    let what = "a level opened with 10,000 bodies on tiles, its first tick";
    timed(what, 250.0, 1, |_| step(&mut world));
    let what = "10,000 bodies coming to rest, the whole second after it";
    timed(what, 750.0, 1, |_| (0..60).for_each(|_| step(&mut world)));
    let mut world = held;
    world.held = true;
    timed("10,000 bodies held, a tick", 5.0, 31, |_| step(&mut world));
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_saved_game_going_on_with_5000_asleep() {
    let mut world = World::default();
    floor(&mut world);
    for n in 0..5_000 {
        let at = [(n / 5) as f32 * 1.5 - 900.0, (n % 5) as f32 + 0.5];
        thing(&mut world, at, NEW_BOX, true);
    }
    (0..240).for_each(|_| step(&mut world));
    let mut opened = world.clone();
    opened.goes_on = true;
    let what = "a saved game going on with 5,000 asleep, its first tick";
    timed(what, 60.0, 1, |_| step(&mut opened));
    assert_eq!(opened.body_counts().awake, 0);
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_2000_bodies_taken_away_at_once() {
    let mut world = World::default();
    floor(&mut world);
    let crates = heap(&mut world, 2_000);
    // One that stays, or there'd be no physics left to tell.
    thing(&mut world, [100.0, 0.5], NEW_BOX, true);
    (0..60).for_each(|_| step(&mut world));
    timed("2,000 awake bodies taken away at once", 10.0, 1, |_| {
        crates.iter().for_each(|id| world.despawn(*id));
        step(&mut world);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_300_bodies_put_to_rest() {
    let mut world = World::default();
    floor(&mut world);
    let crates = heap(&mut world, 1_000);
    (0..60).for_each(|_| step(&mut world));
    timed("300 of 1,000 crates put to rest", 0.5, 3, |n| {
        for id in &crates[n * 300..(n + 1) * 300] {
            world.rest_body(*id, true, PER_UNIT);
        }
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_blast_that_breaks_300_tiles() {
    let mut world = World::default();
    ground(&mut world, 5.0);
    thing(&mut world, [0.0, 3.0], NEW_BOX, true);
    step(&mut world);
    timed("a blast that breaks some 300 tiles", 5.0, 1, |_| {
        world.blast([0.0, 0.5], 14.5, 200.0, true, PER_UNIT);
    });
    timed("a tick after it", 3.0, 61, |_| step(&mut world));
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_100_people_lying_limp() {
    let skeleton = crate::limp::tests::person();
    let mut world = World::default();
    floor(&mut world);
    for n in 0..100 {
        let id = world.spawn("Person", Transform::at([n as f32 * 1.2, 1.0]));
        world.get_mut(id).unwrap().skeleton = Some(Box::new(crate::skeletons::OnEntity {
            file: "person".to_string(),
            ..Default::default()
        }));
        let which = crate::limp::Which::All;
        world.go_limp(id, &skeleton, which, (0.0, None), 0.0, PER_UNIT);
    }
    let of = |_: &str| Some(&skeleton);
    let mut tick = |_| {
        world.hold_limbs(&of, 0.0, PER_UNIT);
        step(&mut world);
        world.follow_limbs(&of, 0.0, TICK, PER_UNIT);
    };
    timed("100 people falling limp, a tick", 5.0, 61, &mut tick);
    (0..300).for_each(&mut tick);
    timed("the same, once they lie still", 0.1, 61, &mut tick);
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_2000_joints_asleep() {
    let mut world = World::default();
    floor(&mut world);
    for chain in 0..500 {
        let mut last = None;
        for n in 0..5 {
            let at = [chain as f32 * 3.8 - 990.0 + n as f32 * 0.6, 0.3];
            let (size, offset) = ([0.5, 0.5], [0.0, 0.0]);
            let link = thing(&mut world, at, Shape::Box { size, offset }, true);
            world.get_mut(link).unwrap().joint = last.map(|to| {
                Box::new(Joint {
                    to: Some(to),
                    at: [-0.3, 0.0],
                    ..Joint::new(Is::Pin)
                })
            });
            last = Some(link);
        }
    }
    (0..240).for_each(|_| step(&mut world));
    assert_eq!(world.body_counts().awake, 0);
    timed("2,000 joints asleep, a tick", 0.05, 121, |_| {
        step(&mut world)
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_the_last_seconds_kept() {
    let mut world = World::default();
    floor(&mut world);
    heap(&mut world, 1_000);
    for n in 0..3_000 {
        let at = [(n / 5) as f32 * 1.5 + 50.0, (n % 5) as f32 + 0.5];
        thing(&mut world, at, NEW_BOX, true);
    }
    // A tick apart, so every one keeps a copy of all there is.
    let mut recorder = crate::recorder::Recorder::new(10, 1);
    let mut tick = 0;
    timed("4,000 bodies kept, as each second", 5.0, 31, |_| {
        tick += 1;
        recorder.note(&mut world, tick);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_things_going_past_grass_and_water() {
    let mut world = World::default();
    for n in 0..20 {
        let pool = world.spawn("Pool", Transform::at([n as f32 * 4.0 - 40.0, 0.0]));
        let (size, offset) = ([3.8, 3.0], [0.0, 0.0]);
        world.get_mut(pool).unwrap().zone = Some(Zone {
            shape: ZoneShape::Box { size, offset },
            area: Some(Box::new(ZoneArea::new(What::Water))),
            ..Zone::default()
        });
    }
    for n in 0..1_000 {
        let at = [n as f32 * 0.08 - 40.0, 4.0 + (n % 7) as f32 * 1.5];
        let (size, offset) = ([0.4, 0.4], [0.0, 0.0]);
        let id = thing(&mut world, at, Shape::Box { size, offset }, true);
        world.get_mut(id).unwrap().body.as_mut().unwrap().sleeps = false;
    }
    for n in 0..200 {
        let id = world.spawn("Grass", Transform::at([n as f32 * 0.4 - 40.0, 0.0]));
        world.get_mut(id).unwrap().strand = Some(Box::new(Strand::grass()));
    }
    (0..20).for_each(|_| step(&mut world));
    let seen = [[-40.0, -20.0], [40.0, 20.0]];
    let mut ripples = crate::ripples::Ripples::default();
    timed("20 pools, 1,000 things going past, a frame", 0.5, 61, |n| {
        ripples.step(&world, n as f64 / 60.0, &seen, false);
    });
    let mut strands = Strands::default();
    timed(
        "200 tufts, 1,000 things going past, a frame",
        2.0,
        61,
        |n| {
            strands.step(&world, n as f64 / 60.0, &seen, false);
        },
    );
}
