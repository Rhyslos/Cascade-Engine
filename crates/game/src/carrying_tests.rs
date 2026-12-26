use super::*;
use crate::bodies::Happened;
use crate::character::Character;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::input::{Actions, Devices};
use crate::world::Transform;

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn wall(world: &mut World, at: [f32; 2], size: [f32; 2]) {
    let id = world.spawn("Wall", Transform::at(at));
    world.get_mut(id).unwrap().collider = Some(Collider::solid(Shape::Box {
        size,
        offset: [0.0, 0.0],
    }));
}

fn crate_of(world: &mut World, at: [f32; 2], weight: f32) -> EntityId {
    let id = world.spawn("Crate", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider {
        turns: true,
        ..Collider::solid(NEW_BOX)
    });
    entity.body = Some(Box::new(crate::body::Body {
        weight: Some(weight),
        ..Default::default()
    }));
    id
}

/// Someone on a floor, with full movement.
fn hero(world: &mut World) -> EntityId {
    world.set_full_movement(true);
    wall(world, [0.0, -0.5], [60.0, 1.0]);
    let id = world.spawn("Hero", Transform::at([0.0, 0.0]));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.character = Some(Box::<Character>::default());
    id
}

fn run(world: &mut World, ticks: u32, keys: &[&str]) -> Vec<Happened> {
    let mut devices = Devices::default();
    for key in keys {
        devices.set(key, true);
    }
    let mut all = Vec::new();
    for _ in 0..ticks {
        all.extend(world.step_bodies(TICK, PER_UNIT).1);
        let frame = devices.sample(&Actions::default());
        world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    }
    all
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

#[test]
fn something_carried_never_lifts_nor_pushes_who_carries_it() {
    for weight in [0.2, 1.0, 30.0] {
        let mut world = World::default();
        let hero = hero(&mut world);
        let load = crate_of(&mut world, [1.5, 0.0], weight);
        run(&mut world, 20, &[]);
        world.carry(hero, load, [0.0, 1.1]).unwrap();
        run(&mut world, 60, &[]);
        let ([x, y], [cx, cy]) = (place(&world, hero), place(&world, load));
        assert!(x.abs() < 0.01 && y.abs() < 0.02, "he stays: {x} {y}");
        assert!(
            (cx - x).abs() < 0.05 && (cy - y - 1.1).abs() < 0.15,
            "{weight}: {cx} {cy}"
        );
        // As fast with it as without, and into a wall with it: he's never
        // pushed through, and nor is it.
        wall(&mut world, [8.0, 3.0], [1.0, 8.0]);
        run(&mut world, 180, &["D"]);
        let ([x, y], [cx, _]) = (place(&world, hero), place(&world, load));
        assert!((6.9..=7.01).contains(&x) && y.abs() < 0.02, "{x} {y}");
        assert!((6.8..=7.05).contains(&cx), "{cx}");
        assert_eq!(world.carried_by(hero), Some(load));
        // Nor under a low roof, holding it over his head.
        wall(&mut world, [0.0, 2.0], [10.0, 0.4]);
        run(&mut world, 180, &["A"]);
        assert!(place(&world, hero)[1].abs() < 0.02);
    }
}

#[test]
fn what_s_left_behind_a_wall_is_let_go_of_and_said() {
    let mut world = World::default();
    let hero = hero(&mut world);
    let load = crate_of(&mut world, [0.0, 1.2], 1.0);
    world.carry(hero, load, [0.0, 1.2]).unwrap();
    run(&mut world, 30, &[]);
    // A beam he passes under and it doesn't.
    wall(&mut world, [4.0, 3.2], [1.0, 4.0]);
    let heard = run(&mut world, 240, &["D"]);
    let slipped = Happened::Dropped {
        by: hero,
        what: load,
    };
    assert_eq!(heard.iter().filter(|h| **h == slipped).count(), 1);
    assert!(world.carried_by(hero).is_none());
    assert!(place(&world, load)[0] < 3.6 && place(&world, load)[1] < 0.05);
}

#[test]
fn what_s_dropped_in_him_meets_him_again_once_they_re_apart() {
    let mut world = World::default();
    let hero = hero(&mut world);
    let load = crate_of(&mut world, [0.0, 1.2], 1.0);
    world.carry(hero, load, [0.0, 0.2]).unwrap();
    run(&mut world, 60, &[]);
    assert!(world.drop_held(load));
    run(&mut world, 60, &[]);
    let [x, y] = place(&world, load);
    assert!(
        x.abs() < 0.1 && y.abs() < 0.05,
        "it fell through him: {x} {y}"
    );
    assert!(world.never_meet(hero, load));
    run(&mut world, 40, &["D"]);
    assert!(!world.never_meet(hero, load), "apart, they meet again");
    let before = place(&world, load)[0];
    run(&mut world, 120, &["A"]);
    let after = place(&world, load)[0];
    assert!(after < before - 1.0, "he pushes it: {before} {after}");
}

#[test]
fn a_toss_goes_as_its_arc_says() {
    let mut world = World::default();
    let hero = hero(&mut world);
    let load = crate_of(&mut world, [0.0, 1.2], 3.0);
    world.carry(hero, load, [0.0, 1.2]).unwrap();
    run(&mut world, 60, &[]);
    let from = place(&world, load);
    world.drop_held(load);
    world.set_speed(load, Some([8.0, 10.0]), None, PER_UNIT);
    run(&mut world, 24, &[]);
    let t = 24.0 * TICK;
    let [x, y] = place(&world, load);
    let falls = 10.0 * t - 25.0 * t * t;
    assert!(
        (x - from[0] - 8.0 * t).abs() < 0.1 && (y - from[1] - falls).abs() < 0.15,
        "{x} {y}"
    );
}

#[test]
fn a_body_is_pulled_to_the_mouse_only_while_it_s_asked() {
    let mut world = World::default();
    wall(&mut world, [0.0, -0.5], [60.0, 1.0]);
    let load = crate_of(&mut world, [0.0, 0.0], 5.0);
    for _ in 0..90 {
        assert!(world.pull_to(load, [3.0, 4.0], [0.0, 1.0]));
        world.step_bodies(TICK, PER_UNIT);
    }
    let placed = world.world_transform(load).unwrap();
    let [x, y] = from(&placed, [0.0, 1.0]);
    assert!((x - 3.0).abs() < 0.1 && (y - 4.0).abs() < 0.2, "{x} {y}");
    run(&mut world, 60, &[]);
    assert!(place(&world, load)[1] < 0.6, "let go, it falls");
}

#[test]
fn a_game_saved_goes_on_carrying() {
    let mut world = World::default();
    let hero = hero(&mut world);
    let load = crate_of(&mut world, [0.0, 1.2], 1.0);
    world.carry(hero, load, [0.5, 1.2]).unwrap();
    run(&mut world, 60, &[]);
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut back, ids) = crate::level::read_numbered(&text).unwrap();
    back.set_full_movement(true);
    let now = |id: EntityId| ids[order.iter().position(|o| *o == id).unwrap()];
    assert_eq!(back.carried_by(now(hero)), Some(now(load)));
    run(&mut back, 60, &[]);
    assert!((place(&back, now(load))[1] - 1.2).abs() < 0.15);
    let still = crate_of(&mut back, [9.0, 0.0], 1.0);
    back.get_mut(still).unwrap().body = None;
    assert!(back.carry(now(hero), still, [0.0, 1.0]).is_err());
    assert!(back.carry(now(load), now(hero), [0.0, 1.0]).is_err());
}

#[test]
fn a_game_saved_keeps_who_holds_on_and_what_s_let_go_of_inside_them() {
    let mut world = World::default();
    let me = hero(&mut world);
    let load = crate_of(&mut world, [0.0, 0.2], 1.0);
    world.carry(me, load, [0.0, 0.2]).unwrap();
    run(&mut world, 10, &[]);
    world.drop_held(load);
    let lift = world.spawn("Lift", Transform::at([6.0, 3.0]));
    let rider = world.spawn("Rider", Transform::at([6.0, 1.0]));
    world.get_mut(rider).unwrap().collider = Some(Collider::solid(crate::colliders::NEW_BOX));
    assert!(world.hold_on(rider, lift));
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut back, ids) = crate::level::read_numbered(&text).unwrap();
    back.set_full_movement(true);
    let now = |id: EntityId| ids[order.iter().position(|o| *o == id).unwrap()];
    back.step_bodies(TICK, 16.0);
    assert!(back.holds.apart(now(me), now(load)), "in each other still");
    back.place_mut(now(lift)).unwrap().position = [6.5, 3.5];
    back.move_by(now(rider), [0.0, 0.0], 16.0);
    let [x, y] = place(&back, now(rider));
    assert!((x - 6.5).abs() < 0.01 && (y - 1.5).abs() < 0.01, "{x} {y}");
    // Only a saved game keeps them.
    let (level, _) = crate::level::write_numbered(&world);
    assert!(!level.contains("leaving") && !level.contains("holding_on"));
}
