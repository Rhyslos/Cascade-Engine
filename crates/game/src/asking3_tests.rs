use super::*;
use crate::in3d::{In3d, Is3, Shape3};
use crate::solid3::{Body3, Collider3};
use crate::world::Transform;

fn add(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::at([0.0; 2]));
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn solid(is: Is3, size: V3, at: V3) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        ..In3d::at(at)
    }
}

fn loose(size: V3, at: V3) -> In3d {
    In3d {
        body: Some(Body3::default()),
        ..solid(Is3::Box, size, at)
    }
}

/// A floor with its top at 0, a wall 4 ahead and a crate before it.
fn room() -> (World, [EntityId; 3]) {
    let mut world = World::default();
    let floor = add(
        &mut world,
        "Floor",
        solid(Is3::Box, [40.0, 1.0, 40.0], [0.0, -1.0, 0.0]),
    );
    let wall = add(
        &mut world,
        "Wall",
        solid(Is3::Box, [6.0, 3.0, 0.5], [0.0, 0.0, 4.25]),
    );
    let crated = add(&mut world, "Crate", loose([1.0; 3], [0.0, 0.0, 2.0]));
    (world, [floor, wall, crated])
}

fn near(a: V3, b: V3, by: f32) -> bool {
    length(along(a, b, -1.0)) <= by
}

#[test]
fn lines_and_sweeps_meet_what_they_should() {
    let (mut world, [_, wall, crated]) = room();
    let (from, to) = ([0.0, 0.5, 0.0], [0.0, 0.5, 9.0]);
    let hit = world.sweep3(&Asked3::Point, from, to, &[]).unwrap();
    assert_eq!(hit.id, crated);
    assert!((hit.distance - 1.5).abs() < 0.002, "{hit:?}");
    assert!(near(hit.point, [0.0, 0.5, 1.5], 0.002) && near(hit.normal, [0.0, 0.0, -1.0], 0.01));
    let past = world.sweep3(&Asked3::Point, from, to, &[crated]).unwrap();
    assert_eq!(past.id, wall);
    let all = world.line_all3(from, to, &[]);
    assert_eq!(all.iter().map(|h| h.id).collect::<Vec<_>>(), [crated, wall]);
    // A ball meets the crate its size sooner.
    let ball = world.sweep3(&Asked3::Ball(0.4), from, to, &[]).unwrap();
    assert!((ball.distance - 1.1).abs() < 0.003, "{ball:?}");
    assert!(
        world
            .sweep3(&Asked3::Point, from, [0.0, 9.0, 0.0], &[])
            .is_none()
    );
}

#[test]
fn whats_inside_the_nearest_and_room_are_told() {
    let (mut world, [floor, wall, crated]) = room();
    let inside = world.within_shape3(&Asked3::Ball(1.0), [0.0, 0.5, 2.0], &[]);
    assert_eq!(inside, [floor, crated]);
    let turned = Turn3::from_degrees([0.0, 45.0, 0.0]);
    let inside = world.within_shape3(&Asked3::Box([0.5, 0.5, 5.0], turned), [3.2, 1.0, 3.9], &[]);
    assert_eq!(inside, [wall]);
    let hit = world.nearest3([0.0, 0.5, 0.0], 5.0, &[floor]).unwrap();
    assert!(
        hit.id == crated && near(hit.point, [0.0, 0.5, 1.5], 0.003),
        "{hit:?}"
    );
    let far = world.apart3(wall, crated).unwrap();
    assert!((far - 1.5).abs() < 0.002, "{far}");
    // Where the crate is there's room beside it or on it.
    let size = [0.8, 1.8, 0.8];
    let free = world.free_place3([0.0, 0.0, 2.0], size, 4.0, &[]).unwrap();
    let middle = along(free, [0.0, 0.9, 0.0], 1.0);
    let boxed = Asked3::Box([0.78, 1.78, 0.78], Turn3::NONE);
    assert!(
        world.within_shape3(&boxed, middle, &[]).is_empty(),
        "{free:?}"
    );
    assert!(length(along(free, [0.0, 0.0, 2.0], -1.0)) < 1.5, "{free:?}");
    assert!(
        world
            .free_place3([0.0, -0.5, 0.0], size, 0.1, &[])
            .is_none()
    );
}

#[test]
fn a_throw_goes_as_its_path_says() {
    let (mut world, [_, _, crated]) = room();
    let (from, speed) = ([-6.0, 1.0, -3.0], [5.0, 6.0, 1.0]);
    let passes = [crated];
    let thrown = Thrown3 {
        lasts: 5.0,
        seconds: 1.0 / 60.0,
        gravity: 1.0,
        round: 0.25,
        of: Of3::from(&passes),
    };
    let path = world.throw_path3(from, speed, &thrown);
    let ball = add(
        &mut world,
        "Ball",
        In3d {
            body: Some(Body3 {
                sets_off: speed,
                ..Body3::default()
            }),
            ..solid(Is3::Ball, [0.5; 3], along(from, [0.0, -0.25, 0.0], 1.0))
        },
    );
    for (n, at) in path.iter().enumerate().skip(1).take(path.len() - 3) {
        world.step_bodies3(1.0 / 60.0);
        let is = along(world.place3(ball).unwrap().at, [0.0, 0.25, 0.0], 1.0);
        assert!(near(is, *at, 0.12), "{n}: {is:?} {at:?}");
    }
    let end = path[path.len() - 1];
    assert!((end[1] - 0.25).abs() < 0.01, "on the floor: {end:?}");
}

#[test]
fn a_blast_throws_what_it_sees_and_a_wall_shelters() {
    let (mut world, _) = room();
    let behind = add(&mut world, "Behind", loose([0.6; 3], [0.0, 0.0, 5.5]));
    let hero = add(
        &mut world,
        "Hero",
        In3d {
            character: Some(Box::default()),
            ..In3d::at([2.5, 0.0, 1.0])
        },
    );
    let mut open = world.clone();
    let pushed = world.blast3([0.0, 0.2, 0.0], 8.0, 12.0, true);
    assert!(
        pushed.contains(&hero) && !pushed.contains(&behind),
        "{pushed:?}"
    );
    assert_eq!(pushed.len(), 2, "the crate and the hero");
    let all = open.blast3([0.0, 0.2, 0.0], 8.0, 12.0, false);
    assert!(all.contains(&behind), "{all:?}");
    for _ in 0..30 {
        world.step_bodies3(1.0 / 60.0);
    }
    let crated = world.place3(pushed[0]).unwrap().at;
    assert!(crated[2] > 2.3, "thrown towards the wall: {crated:?}");
}

#[test]
fn a_level_with_nothing_loose_can_be_asked_without_being_made_again() {
    let mut world = World::default();
    let floor = add(
        &mut world,
        "Floor",
        solid(Is3::Box, [4.0, 1.0, 4.0], [0.0, -1.0, 0.0]),
    );
    let down = |world: &mut World| {
        let hit = world.sweep3(&Asked3::Point, [0.0, 3.0, 0.0], [0.0, -3.0, 0.0], &[]);
        hit.map(|h| h.id)
    };
    assert_eq!(down(&mut world), Some(floor));
    world.step_bodies3(1.0 / 60.0);
    assert!(world.bodies3.is_there(), "kept for the next question");
    for _ in 0..200 {
        world.step_bodies3(1.0 / 60.0);
    }
    assert!(!world.bodies3.is_there());
    assert_eq!(down(&mut world), Some(floor));
}
