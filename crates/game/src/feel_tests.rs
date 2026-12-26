//! How the physics feels, held by numbers: how long a fall takes, how soon a
//! pile lies still, how a slope holds. Each is a promise a player would
//! notice broken, at every tick rate a project may choose where it matters.

use crate::bodies::Happened;
use crate::body::Body;
use crate::character::Character;
use crate::colliders::{Collider, NEW_BOX, Shape, Surface};
use crate::input::{Actions, Devices};
use crate::materials::{Material, Materials};
use crate::tiles::TileMap;
use crate::world::{EntityId, Transform, World};

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;
const RATES: [f32; 5] = [30.0, 50.0, 60.0, 120.0, 240.0];
const BALL: Shape = Shape::Circle {
    radius: 0.5,
    offset: [0.0, 0.0],
};
/// A crate held by its middle.
const CRATE: Shape = Shape::Box {
    size: [1.0, 1.0],
    offset: [0.0, 0.0],
};

fn world() -> World {
    let mut world = World::default();
    world.set_full_movement(true);
    world.set_materials(Materials::new(&Material::ready_made()));
    world
}

fn solid(shape: Shape, made_of: &str) -> Collider {
    Collider {
        turns: true,
        surface: Some(Box::new(Surface {
            material: made_of.to_string(),
            ..Surface::default()
        })),
        ..Collider::solid(shape)
    }
}

/// Still ground whose top goes through the middle, leaning by `degrees`.
fn floor(world: &mut World, made_of: &str, degrees: f32) {
    let id = world.spawn("Floor", Transform::at([0.0, 0.0]));
    world.place_mut(id).unwrap().rotation = degrees.to_radians();
    let entity = world.get_mut(id).unwrap();
    let shape = Shape::Box {
        size: [400.0, 2.0],
        offset: [0.0, -1.0],
    };
    entity.collider = Some(solid(shape, made_of));
}

fn thing(world: &mut World, at: [f32; 2], shape: Shape, made_of: &str) -> EntityId {
    let id = world.spawn("Thing", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(solid(shape, made_of));
    entity.body = Some(Box::default());
    id
}

/// Someone who runs and jumps, as a new Character does.
fn hero(world: &mut World, at: [f32; 2]) -> EntityId {
    let id = world.spawn("Hero", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.character = Some(Box::<Character>::default());
    id
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

fn body(world: &mut World, id: EntityId) -> &mut Body {
    world.get_mut(id).unwrap().body.as_mut().unwrap()
}

/// `seconds` of play, `keys` held.
fn play(world: &mut World, seconds: f32, tick: f32, keys: &[&str]) -> Vec<Happened> {
    let mut devices = Devices::default();
    keys.iter().for_each(|key| devices.set(key, true));
    let mut all = Vec::new();
    for _ in 0..(seconds / tick).round() as u32 {
        all.extend(world.step_bodies(tick, PER_UNIT).1);
        let frame = devices.sample(&Actions::default());
        world.run_characters(&frame, tick, PER_UNIT, 0.0);
    }
    all
}

/// Ticks until `done`, or none in ten seconds.
fn until(world: &mut World, tick: f32, mut done: impl FnMut(&World) -> bool) -> Option<f32> {
    let most = (10.0 / tick) as u32;
    let n = (1..=most).find(|_| {
        play(world, tick, tick, &[]);
        done(world)
    })?;
    Some(n as f32 * tick)
}

#[test]
fn a_crate_and_a_hero_fall_side_by_side() {
    for rate in RATES {
        let tick = 1.0 / rate;
        let mut world = world();
        floor(&mut world, "", 0.0);
        let one = thing(&mut world, [3.0, 3.0], NEW_BOX, "Wood");
        let hero = hero(&mut world, [-3.0, 3.0]);
        let mut landed = [None; 2];
        for n in 1..=(2.0 / tick) as u32 {
            play(&mut world, tick, tick, &[]);
            for (id, landed) in [one, hero].into_iter().zip(&mut landed) {
                if landed.is_none() && place(&world, id)[1] < 0.15 {
                    *landed = Some(n as f32 * tick);
                }
            }
        }
        let [one, hero] = landed.map(Option::unwrap);
        println!("feel | fall of 3 at {rate} ticks | crate {one:.3} hero {hero:.3} s");
        assert!((one - 0.338).abs() < tick + 0.01, "at {rate}: {one}");
        assert!((one - hero).abs() < 0.04, "at {rate}: {one} and {hero}");
    }
}

#[test]
fn whats_dropped_soon_lies_still() {
    for rate in RATES {
        let tick = 1.0 / rate;
        let mut world = world();
        floor(&mut world, "Wood", 0.0);
        let one = thing(&mut world, [0.0, 3.0], NEW_BOX, "Wood");
        world.place_mut(one).unwrap().rotation = 20.0_f32.to_radians();
        let asleep = |w: &World| w.get(one).unwrap().body.as_ref().unwrap().asleep;
        let took = until(&mut world, tick, asleep).expect("it sleeps");
        println!("feel | a tilted crate dropped 3 sleeps at {rate} ticks | {took:.2} s");
        assert!(took < 1.7, "at {rate}: {took} s");
    }
}

#[test]
fn a_stack_of_ten_stands_still_for_a_minute() {
    let mut world = world();
    floor(&mut world, "Wood", 0.0);
    let stack: Vec<_> = (0..10)
        .map(|n| thing(&mut world, [0.0, n as f32 * 1.02], NEW_BOX, "Wood"))
        .collect();
    play(&mut world, 2.0, TICK, &[]);
    let was: Vec<_> = stack.iter().map(|id| place(&world, *id)).collect();
    assert!(stack.iter().all(|id| body(&mut world, *id).asleep));
    let heard = play(&mut world, 60.0, TICK, &[]);
    assert!(heard.is_empty(), "{heard:?}");
    let now: Vec<_> = stack.iter().map(|id| place(&world, *id)).collect();
    assert_eq!(was, now);
}

#[test]
fn a_ball_bounces_as_high_as_its_material_and_stops() {
    for (made_of, bounce) in [("Rubber", 0.75_f32), ("Wood", 0.15)] {
        for rate in RATES {
            let tick = 1.0 / rate;
            let mut world = world();
            floor(&mut world, made_of, 0.0);
            let ball = thing(&mut world, [0.0, 5.5], BALL, made_of);
            let (mut last, mut hit, mut highest) = (5.0, false, 0.0_f32);
            for _ in 0..(3.0 / tick) as u32 {
                play(&mut world, tick, tick, &[]);
                let y = place(&world, ball)[1] - 0.5;
                if hit && y < last {
                    break;
                }
                hit |= y > last;
                highest = if hit { highest.max(y) } else { 0.0 };
                last = y;
            }
            let said = 5.0 * bounce * bounce;
            println!("feel | {made_of} dropped 5 at {rate} ticks | {highest:.2} of {said:.2}");
            assert!((highest - said).abs() < 0.2, "{made_of} {rate}: {highest}");
        }
    }
}

#[test]
fn a_slope_holds_until_its_grip_gives() {
    for (made_of, grip) in [("Wood", 0.55_f32), ("Metal", 0.4), ("Ice", 0.03)] {
        let gives = grip.atan().to_degrees();
        for (lean, holds) in [(gives - 1.5, true), (gives + 2.0, false)] {
            let mut world = world();
            floor(&mut world, made_of, lean);
            let one = thing(&mut world, [0.0, 0.01], NEW_BOX, made_of);
            world.place_mut(one).unwrap().rotation = lean.to_radians();
            play(&mut world, 1.0, TICK, &[]);
            let was = place(&world, one);
            play(&mut world, if holds { 60.0 } else { 2.0 }, TICK, &[]);
            let now = place(&world, one);
            let went = (now[0] - was[0]).hypot(now[1] - was[1]);
            println!("feel | {made_of} on {lean:.1} degrees | slid {went:.3}");
            assert_eq!(went < 0.01, holds, "{made_of} at {lean}: {went}");
        }
    }
}

#[test]
fn it_slides_as_far_as_its_grip_says() {
    for rate in RATES {
        for (made_of, grip) in [("Wood", 0.55_f32), ("Metal", 0.4)] {
            let mut world = world();
            floor(&mut world, made_of, 0.0);
            let long = Shape::Box {
                size: [2.0, 0.5],
                offset: [0.0, 0.25],
            };
            let one = thing(&mut world, [0.0, 0.0], long, made_of);
            play(&mut world, 0.2, 1.0 / rate, &[]);
            body(&mut world, one).moving = [10.0, 0.0];
            play(&mut world, 3.0, 1.0 / rate, &[]);
            let (went, said) = (place(&world, one)[0], 100.0 / (2.0 * grip * 50.0));
            println!("feel | {made_of} slid from 10 at {rate} | {went:.2} of {said:.2}");
            assert!(
                (went - said).abs() < said * 0.06,
                "{made_of} {rate}: {went}"
            );
        }
    }
}

#[test]
fn a_hundred_tiles_are_as_smooth_as_one_floor() {
    let roll = |tiled: bool, shape: Shape| {
        let mut world = world();
        if tiled {
            let id = world.spawn("Ground", Transform::at([0.0, 0.0]));
            let mut map = TileMap::new("tiles", [16, 16]);
            (-5..160).for_each(|x| {
                map.set((x, -1), Some(["Grass", "Stone"][x.rem_euclid(2) as usize]));
            });
            let entity = world.get_mut(id).unwrap();
            entity.tiles = Some(Box::new(map));
            entity.collider = Some(Collider::solid(Shape::Tiles));
        } else {
            floor(&mut world, "", 0.0);
        }
        let one = thing(&mut world, [0.0, 0.5], shape, "Ice");
        play(&mut world, 0.2, TICK, &[]);
        body(&mut world, one).moving = [40.0, 0.0];
        let mut highest = 0.0_f32;
        for _ in 0..300 {
            play(&mut world, TICK, TICK, &[]);
            highest = highest.max(place(&world, one)[1] - 0.5);
        }
        (place(&world, one)[0], highest)
    };
    for shape in [BALL, CRATE] {
        let (one, tiled) = (roll(false, shape.clone()), roll(true, shape));
        println!(
            "feel | over 100 tiles | {:.2} of {:.2}, up {:.4}",
            tiled.0, one.0, tiled.1
        );
        assert!((tiled.0 - one.0).abs() < one.0 * 0.02, "{one:?} {tiled:?}");
        assert!(tiled.1 < 0.01, "it hopped {}", tiled.1);
    }
}

#[test]
fn heavier_is_harder_to_push() {
    let pushed = |made_of: &str| {
        let mut world = world();
        floor(&mut world, "", 0.0);
        let hero = hero(&mut world, [0.0, 0.0]);
        let one = thing(&mut world, [1.2, 0.0], NEW_BOX, made_of);
        play(&mut world, 1.0, TICK, &["D"]);
        let _ = hero;
        place(&world, one)[0] - 1.2
    };
    let far = ["", "Wood", "Metal"].map(pushed);
    println!(
        "feel | pushed for a second | plain {:.2} wood {:.2} metal {:.2}",
        far[0], far[1], far[2]
    );
    assert!(far[1] > far[0] && far[0] > far[2], "{far:?}");
}

#[test]
fn a_light_load_keeps_up_and_a_heavy_one_sags() {
    let trails = |weight: f32| {
        let mut world = world();
        floor(&mut world, "", 0.0);
        let hero = hero(&mut world, [0.0, 0.0]);
        let load = thing(&mut world, [1.5, 0.0], NEW_BOX, "");
        body(&mut world, load).weight = Some(weight);
        play(&mut world, 0.2, TICK, &[]);
        world.carry(hero, load, [0.0, 1.5]).unwrap();
        play(&mut world, 0.5, TICK, &[]);
        play(&mut world, 0.7, TICK, &["D"]);
        let (him, it) = (place(&world, hero), place(&world, load));
        [him[0] - it[0], him[1] + 1.5 - it[1]]
    };
    let (light, heavy) = (trails(0.5), trails(12.0));
    println!("feel | carried trails, sags | light {light:.2?} heavy {heavy:.2?}");
    assert!(light[0].abs() < 0.1 && light[1].abs() < 0.02, "{light:?}");
    assert!((0.04..0.3).contains(&heavy[1]), "{heavy:?}");
}

#[test]
fn nothing_gains_speed_by_itself() {
    let mut world = world();
    floor(&mut world, "", 0.0);
    for (x, lean) in [(-8.0, -1.2), (8.0, 1.2_f32)] {
        let id = world.spawn("Wall", Transform::at([x, 0.0]));
        world.place_mut(id).unwrap().rotation = lean;
        let entity = world.get_mut(id).unwrap();
        let shape = Shape::Box {
            size: [30.0, 1.0],
            offset: [0.0, 0.0],
        };
        entity.collider = Some(solid(shape, "Rubber"));
    }
    let all: Vec<_> = (0..30)
        .map(|n| {
            let at = [(n % 6) as f32 * 1.1 - 3.0, 4.0 + (n / 6) as f32 * 1.3];
            let shape = if n % 2 == 0 { BALL } else { CRATE };
            thing(&mut world, at, shape, "Rubber")
        })
        .collect();
    let energy = |world: &World| -> f32 {
        let one = |id: &EntityId| {
            let body = world.get(*id).unwrap().body.as_ref().unwrap();
            let ([x, y], w) = (body.moving, body.spinning);
            let disc = world.get(*id).unwrap().collider.as_ref().unwrap().shape == BALL;
            // Its weight, and how hard it is to turn for each of that.
            let (heavy, hard) = if disc {
                (0.785, 0.125)
            } else {
                (1.0, 1.0 / 6.0)
            };
            let going = (x * x + y * y + w * w * hard) / 2.0;
            heavy * (going + 50.0 * place(world, *id)[1])
        };
        all.iter().map(one).sum()
    };
    // The most in each quarter of a second: a hit takes a tick or two to give
    // back what it held.
    let mut before = energy(&world);
    for quarter in 0..40 {
        let mut most = 0.0_f32;
        for _ in 0..15 {
            play(&mut world, TICK, TICK, &[]);
            most = most.max(energy(&world));
        }
        assert!(most < before * 1.01, "{quarter}: {most} from {before}");
        before = most;
    }
}

#[test]
fn two_put_in_each_other_part_gently() {
    let mut world = world();
    floor(&mut world, "", 0.0);
    let one = thing(&mut world, [0.0, 0.0], NEW_BOX, "");
    let two = thing(&mut world, [0.5, 0.0], NEW_BOX, "");
    let mut fastest = 0.0_f32;
    let part = until(&mut world, TICK, |world| {
        for id in [one, two] {
            let [x, y] = world.get(id).unwrap().body.as_ref().unwrap().moving;
            fastest = fastest.max(x.hypot(y));
        }
        place(world, two)[0] - place(world, one)[0] > 0.97
    });
    println!("feel | half in each other | apart in {part:?} s, never over {fastest:.2}");
    assert!(part.is_some_and(|s| s < 1.0) && fastest < 5.0);
}

#[test]
fn put_somewhere_else_it_keeps_its_speed() {
    let mut world = world();
    let one = thing(&mut world, [0.0, 0.0], BALL, "");
    body(&mut world, one).gravity = 0.0;
    body(&mut world, one).moving = [12.0, 5.0];
    for n in 0..100 {
        world.place_mut(one).unwrap().position = [(n % 2) as f32 * 40.0, 3.0];
        play(&mut world, 0.1, TICK, &[]);
    }
    let [x, y] = body(&mut world, one).moving;
    assert!((x.hypot(y) - 13.0).abs() < 0.013, "{x} {y}");
}

#[test]
fn the_same_throw_ends_the_same_every_time() {
    let thrown = || {
        let mut world = world();
        floor(&mut world, "Wood", 0.0);
        for n in 0..6 {
            thing(
                &mut world,
                [8.0 + (n / 3) as f32, (n % 3) as f32],
                NEW_BOX,
                "Wood",
            );
        }
        let ball = thing(&mut world, [0.0, 1.0], BALL, "Metal");
        body(&mut world, ball).moving = [25.0, 6.0];
        play(&mut world, 3.0, TICK, &[]);
        world
            .iter()
            .map(|(id, _)| place(&world, id).map(f32::to_bits))
            .collect::<Vec<_>>()
    };
    let first = thrown();
    (0..20).for_each(|_| assert_eq!(thrown(), first));
}
