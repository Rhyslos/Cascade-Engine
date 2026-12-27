use super::*;
use crate::bodies::Happened;
use crate::character3::Character3;
use crate::in3d::{In3d, Is3, Shape3};
use crate::solid3::{Body3, Collider3};
use crate::world::Transform;

const TICK: f32 = 1.0 / 60.0;

fn add(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn block(world: &mut World, name: &str, size: V3, at: V3, loose: bool) -> EntityId {
    let is = In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3 {
            heavy: 0.3,
            ..Collider3::default()
        }),
        body: loose.then(Body3::default),
        ..In3d::at(at)
    };
    add(world, name, is)
}

/// A floor, someone on it and a crate of a tenth of a tonne before him.
fn yard() -> (World, EntityId, EntityId) {
    let mut world = World::default();
    block(
        &mut world,
        "Floor",
        [40.0, 1.0, 40.0],
        [0.0, -1.0, 0.0],
        false,
    );
    let is = In3d {
        character: Some(Box::<Character3>::default()),
        ..In3d::at([0.0; 3])
    };
    let hero = add(&mut world, "Hero", is);
    let load = block(&mut world, "Load", [0.5; 3], [0.0, 0.0, 1.0], true);
    (world, hero, load)
}

fn steps(world: &mut World, seconds: f32) -> Vec<Happened> {
    let mut all = Vec::new();
    for _ in 0..(seconds / TICK).round() as u32 {
        all.extend(world.step_bodies(TICK, 16.0).1);
    }
    all
}

fn at(world: &World, id: EntityId) -> V3 {
    world.place3(id).unwrap().at
}

fn near(a: V3, b: V3, by: f32) -> bool {
    length(along(a, b, -1.0)) <= by
}

fn go(world: &mut World, id: EntityId, by: V3, ticks: u32) -> Vec<Happened> {
    let mut all = Vec::new();
    for _ in 0..ticks {
        let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
        is.position = along(is.position, by, 1.0);
        all.extend(steps(world, TICK));
    }
    all
}

#[test]
fn whats_carried_goes_and_turns_along_and_a_saved_game_keeps_it() {
    let (mut world, hero, load) = yard();
    steps(&mut world, 0.3);
    world.carry3(hero, load, [0.0, 1.2, 0.8]).unwrap();
    steps(&mut world, 1.0);
    let held = at(&world, load);
    assert!(near(held, [0.0, 0.95, 0.8], 0.03), "{held:?}");
    let is = world.get_mut(hero).unwrap().in3d.as_deref_mut().unwrap();
    is.turn = [0.0, 90.0, 0.0];
    steps(&mut world, 1.0);
    let place = world.place3(load).unwrap();
    assert!(near(place.at, [0.8, 0.95, 0.0], 0.03), "{place:?}");
    assert!(near(place.turn.0[2], [1.0, 0.0, 0.0], 0.03), "{place:?}");
    go(&mut world, hero, [0.05, 0.0, 0.0], 60);
    steps(&mut world, 0.5);
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let mut back = crate::level::read(&text).unwrap();
    let ids: Vec<EntityId> = back.iter().map(|(id, _)| id).collect();
    let now = |id: EntityId| ids[order.iter().position(|o| *o == id).unwrap()];
    steps(&mut back, 1.0);
    assert_eq!(back.carried_by(now(hero)), Some(now(load)));
    assert!(near(at(&back, now(load)), [3.8, 0.95, 0.0], 0.05));
    assert!(world.drop_held(load));
    steps(&mut world, 1.0);
    assert!(at(&world, load)[1].abs() < 0.02);
}

#[test]
fn a_wall_stops_whats_carried_and_left_behind_its_let_go_of() {
    let (mut world, hero, load) = yard();
    // A beam he passes under and it doesn't.
    block(&mut world, "Beam", [6.0, 2.0, 0.3], [0.0, 1.9, 3.0], false);
    world.carry3(hero, load, [0.0, 2.4, 0.0]).unwrap();
    steps(&mut world, 1.0);
    let heard = go(&mut world, hero, [0.0, 0.0, 0.05], 120);
    let slipped = Happened::Dropped {
        by: hero,
        what: load,
    };
    assert_eq!(heard.iter().filter(|h| **h == slipped).count(), 1);
    assert!(world.carried_by(hero).is_none());
    assert!(at(&world, load)[2] < 2.8, "{:?}", at(&world, load));
}

#[test]
fn dropped_inside_him_it_falls_through_and_meets_him_once_apart() {
    let (mut world, hero, load) = yard();
    world.carry3(hero, load, [0.0, 1.0, 0.0]).unwrap();
    steps(&mut world, 1.0);
    world.drop_held(load);
    steps(&mut world, 1.0);
    assert!(
        near(at(&world, load), [0.0; 3], 0.05),
        "{:?}",
        at(&world, load)
    );
    assert!(world.never_meet(hero, load));
    go(&mut world, hero, [0.0, 0.0, -0.05], 40);
    steps(&mut world, TICK);
    assert!(!world.never_meet(hero, load), "apart, they meet again");
    // Another it's told never to meet goes through it for good.
    let other = block(&mut world, "Other", [0.4; 3], [0.0, 2.0, 0.0], true);
    world.set_never_meet(other, load, true);
    steps(&mut world, 1.0);
    assert!(at(&world, other)[1].abs() < 0.02);
}

#[test]
fn whats_pulled_follows_by_the_place_its_held_and_is_free_after() {
    let (mut world, _, load) = yard();
    for _ in 0..90 {
        assert!(world.pull_to3(load, [2.0, 2.0, 1.0], Some([0.25, 0.5, 0.25])));
        steps(&mut world, TICK);
    }
    let place = world.place3(load).unwrap();
    let corner = place.point([0.25, 0.5, 0.25]);
    assert!(near(corner, [2.0, 2.0, 1.0], 0.08), "{corner:?}");
    steps(&mut world, 1.5);
    assert!(at(&world, load)[1] < 0.3);
    let floor = world.iter().find(|(_, e)| e.name == "Floor").unwrap().0;
    assert!(!world.pull_to3(floor, [0.0; 3], None));
    assert!(world.carry3(load, floor, [0.0; 3]).is_err());
}
