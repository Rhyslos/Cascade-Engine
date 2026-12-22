use super::*;
use crate::colliders::{Collider, Shape};
use crate::world::{Transform, World};

/// A world with a projectile at 0, 0 facing right, a box (a thing) at 3, and a
/// wall (a line of ground standing up) at 6.
fn range() -> (World, EntityId, EntityId, EntityId) {
    let mut world = World::default();
    let projectile = world.spawn("Projectile", Transform::at([0.0, 0.0]));
    world.get_mut(projectile).unwrap().projectile = Some(Box::new(Projectile {
        speed: 60.0,
        range: 0.0,
        ..Projectile::default()
    }));
    let thing = world.spawn("Crate", Transform::at([3.0, -0.5]));
    world.get_mut(thing).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [1.0, 1.0],
        offset: [0.0, 0.5],
    }));
    let wall = world.spawn("Wall", Transform::at([6.0, 0.0]));
    world.get_mut(wall).unwrap().collider = Some(Collider::solid(Shape::Line {
        points: vec![[0.0, -2.0], [0.0, 2.0]],
    }));
    (world, projectile, thing, wall)
}

/// A tick at 60 a second.
const TICK: f32 = 1.0 / 60.0;

#[test]
fn a_projectile_flies_the_way_it_faces_at_its_speed() {
    let (mut world, projectile, _, _) = range();
    world.parts_mut(projectile).unwrap().1.position = [0.0, 5.0];
    fly(&mut world, TICK, 16.0);
    let at = world.local(projectile).unwrap().position;
    assert!(
        (at[0] - 1.0).abs() < 1e-4 && (at[1] - 5.0).abs() < 1e-4,
        "{at:?}"
    );
    // Mirrored, it flies left; turned a quarter, up.
    world.parts_mut(projectile).unwrap().1.flip_x = true;
    fly(&mut world, TICK, 16.0);
    assert!((world.local(projectile).unwrap().position[0] - 0.0).abs() < 1e-4);
    let (_, place) = world.parts_mut(projectile).unwrap();
    place.flip_x = false;
    place.rotation = std::f32::consts::FRAC_PI_2;
    fly(&mut world, TICK, 16.0);
    assert!((world.local(projectile).unwrap().position[1] - 6.0).abs() < 1e-4);
}

#[test]
fn a_projectile_stops_on_the_first_thing_it_hits_and_says_so() {
    let (mut world, projectile, thing, _) = range();
    let mut hits = Vec::new();
    for _ in 0..10 {
        for (id, flight) in fly(&mut world, TICK, 16.0) {
            assert_eq!(id, projectile);
            hits.extend(flight.hits.clone());
            if flight.done {
                let at = world.local(projectile).unwrap().position;
                assert!(
                    (at[0] - 2.5).abs() < 0.05,
                    "stopped at the crate's side: {at:?}"
                );
                assert_eq!(hits, [thing]);
                return;
            }
        }
    }
    panic!("it never hit the crate");
}

#[test]
fn a_projectile_passes_through_things_told_once_and_a_wall_stops_it() {
    let (mut world, projectile, thing, wall) = range();
    world
        .get_mut(projectile)
        .unwrap()
        .projectile
        .as_mut()
        .unwrap()
        .stops_on_things = false;
    let mut hits = Vec::new();
    let mut done = false;
    for _ in 0..20 {
        for (_, flight) in fly(&mut world, TICK, 16.0) {
            hits.extend(flight.hits.clone());
            done |= flight.done;
        }
        if done {
            break;
        }
    }
    assert!(done);
    assert_eq!(hits, [thing, wall]);
    assert!((world.local(projectile).unwrap().position[0] - 6.0).abs() < 0.05);
}

#[test]
fn a_projectile_through_walls_goes_its_range_and_is_done() {
    let (mut world, projectile, _, _) = range();
    {
        let s = world
            .get_mut(projectile)
            .unwrap()
            .projectile
            .as_mut()
            .unwrap();
        s.stops_on_walls = false;
        s.stops_on_things = false;
        s.range = 8.0;
    }
    let mut ticks = 0;
    loop {
        ticks += 1;
        let done = fly(&mut world, TICK, 16.0).iter().any(|(_, f)| f.done);
        if done || ticks > 100 {
            break;
        }
    }
    assert_eq!(ticks, 8, "a unit a tick, 8 units");
    assert!((world.local(projectile).unwrap().position[0] - 8.0).abs() < 1e-3);
}

#[test]
fn a_projectile_ignores_what_it_starts_inside() {
    let (mut world, projectile, thing, _) = range();
    // Made inside the crate, as a gun inside its own collider would.
    world.parts_mut(projectile).unwrap().1.position = [3.0, 0.0];
    let hits: Vec<EntityId> = (0..3)
        .flat_map(|_| fly(&mut world, TICK, 16.0))
        .flat_map(|(_, f)| f.hits)
        .collect();
    assert!(!hits.contains(&thing), "{hits:?}");
}

#[test]
fn nonsense_speeds_move_nothing() {
    let (mut world, projectile, _, _) = range();
    for speed in [f32::NAN, f32::INFINITY, -5.0] {
        let (entity, place) = world.parts_mut(projectile).unwrap();
        place.position = [0.0, 10.0];
        entity.projectile.as_deref_mut().unwrap().speed = speed;
        fly(&mut world, TICK, 16.0);
        let at = world.local(projectile).unwrap().position;
        assert!(at[0].is_finite() && at[0] <= 0.0 + 1e-6, "{speed}: {at:?}");
    }
}

#[test]
fn a_projectile_passes_what_isnt_on_the_layers_it_hits() {
    let (mut world, projectile, thing, wall) = range();
    // The crate is on layer 2, a teammate; the bullet hits layer 3 alone.
    world
        .get_mut(thing)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 0b10;
    world
        .get_mut(wall)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 0b100;
    world
        .get_mut(projectile)
        .unwrap()
        .projectile
        .as_mut()
        .unwrap()
        .layers = 0b100;
    let mut hits = Vec::new();
    for _ in 0..10 {
        for (_, flight) in fly(&mut world, TICK, 16.0) {
            hits.extend(flight.hits);
        }
    }
    assert_eq!(hits, [wall], "the crate is passed, the wall met");
}

#[test]
fn a_projectile_can_pass_up_through_one_way_platforms() {
    let mut world = World::default();
    let shot = world.spawn("Shot", Transform::at([0.0, 0.0]));
    world.parts_mut(shot).unwrap().1.rotation = std::f32::consts::FRAC_PI_2;
    world.get_mut(shot).unwrap().projectile = Some(Box::new(Projectile {
        speed: 60.0,
        range: 0.0,
        one_way: OneWay::FromAbove,
        ..Projectile::default()
    }));
    let girder = world.spawn("Girder", Transform::at([0.0, 3.0]));
    let mut collider = Collider::solid(Shape::Box {
        size: [4.0, 0.5],
        offset: [0.0, 0.0],
    });
    collider.one_way = true;
    world.get_mut(girder).unwrap().collider = Some(collider);
    for _ in 0..10 {
        let flights = fly(&mut world, TICK, 16.0);
        assert!(
            flights.iter().all(|(_, f)| f.hits.is_empty()),
            "{flights:?}"
        );
    }
    assert!(world.local(shot).unwrap().position[1] > 5.0);
    // Met as solid, as made, the same girder stops it.
    let (entity, place) = world.parts_mut(shot).unwrap();
    place.position = [0.0, 0.0];
    entity.projectile = Some(Box::new(Projectile {
        speed: 60.0,
        range: 0.0,
        ..Projectile::default()
    }));
    let mut hits = Vec::new();
    for _ in 0..10 {
        for (_, flight) in fly(&mut world, TICK, 16.0) {
            hits.extend(flight.hits);
        }
    }
    assert_eq!(hits, [girder]);
}

#[test]
fn a_projectile_hits_whatever_walks_onto_it() {
    for start in 0..50 {
        let mut world = World::default();
        let bullet = world.spawn("Bullet", Transform::at([0.0, 0.5]));
        world.get_mut(bullet).unwrap().projectile = Some(Box::default());
        let walker = world.spawn("Walker", Transform::at([5.0 + start as f32 * 0.006, 0.0]));
        world.get_mut(walker).unwrap().collider = Some(Collider::solid(crate::colliders::NEW_BOX));
        let mut hits = Vec::new();
        for _ in 0..60 {
            hits.extend(
                fly(&mut world, TICK, 16.0)
                    .into_iter()
                    .flat_map(|(_, f)| f.hits),
            );
            world.place_mut(walker).unwrap().position[0] -= 6.0 * TICK;
        }
        assert_eq!(hits, [walker], "starting {start}");
    }
}
