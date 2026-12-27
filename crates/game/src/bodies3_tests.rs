use super::*;
use crate::in3d::{In3d, Shape3, first_level};
use crate::world::Transform;

const TICK: f32 = 1.0 / 60.0;

fn put(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

/// Something solid, falling if `body`.
fn solid(at: [f32; 3], is: Is3, size: [f32; 3], body: bool) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        body: body.then(Body3::default),
        ..In3d::at(at)
    }
}

fn steps(world: &mut World, seconds: f32) -> Vec<Happened> {
    let mut all = Vec::new();
    for _ in 0..(seconds * 60.0).round() as u32 {
        all.extend(world.step_bodies(TICK, 16.0).1);
    }
    all
}

fn at(world: &World, id: EntityId) -> [f32; 3] {
    world.place3(id).unwrap().at
}

fn change(world: &mut World, id: EntityId, change: impl FnOnce(&mut In3d)) {
    change(world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap());
}

#[test]
fn every_shape_falls_on_the_floor_and_rests_on_it() {
    let mut world = first_level();
    let ids: Vec<EntityId> = Is3::ALL
        .into_iter()
        .enumerate()
        .map(|(n, is)| {
            let place = [2.5 * n as f32 - 5.0, 2.0, 0.0];
            put(&mut world, is.name(), solid(place, is, [1.0; 3], true))
        })
        .collect();
    let happened = steps(&mut world, 4.0);
    let floor = world.having(Kind::Collider3)[0];
    for id in ids {
        let [_, y, _] = at(&world, id);
        assert!(y.abs() < 0.02, "{}: {y}", world.get(id).unwrap().name);
        let touched =
            |h: &Happened| *h == Happened::Touched(id, floor) || *h == Happened::Touched(floor, id);
        assert!(happened.iter().any(touched));
        assert!(happened.contains(&Happened::Rested(id)));
        let going = world.in3d(id).unwrap().body.as_ref().unwrap().going;
        assert!(going.unwrap().asleep);
    }
    assert_eq!(at(&world, floor), [0.0, -0.5, 0.0], "it stood still");
}

#[test]
fn every_kind_of_solid_can_be_made_however_its_stretched() {
    for is in Is3::ALL {
        for size in [
            [1.0; 3],
            [2.0, 0.5, 3.0],
            [0.02, 5.0, 0.3],
            [400.0, 1.0, 0.0],
        ] {
            let solids = solids_of(is, size, 1.0).unwrap();
            let room: f32 = solids.iter().map(|(s, _)| s.solid().bulk().size).sum();
            let [w, h, d] = size.map(|s: f32| s.max(0.01));
            let share = room / (w * h * d) / is.share();
            assert!((share - 1.0).abs() < 0.02, "{is:?} {size:?}: {share}");
        }
    }
}

#[test]
fn whats_in_something_with_a_body_is_part_of_it() {
    let mut world = first_level();
    let table = put(
        &mut world,
        "Table",
        solid([0.0, 1.0, 0.0], Is3::Box, [2.0, 0.1, 1.0], true),
    );
    change(&mut world, table, |is| is.size = 2.0);
    let legs: Vec<EntityId> = [-0.9, 0.9]
        .map(|x| {
            let leg = put(
                &mut world,
                "Leg",
                solid([x, -0.5, 0.0], Is3::Box, [0.1, 0.5, 0.9], false),
            );
            world.set_parent(leg, Some(table)).unwrap();
            leg
        })
        .into();
    steps(&mut world, 2.0);
    let [_, y, _] = at(&world, table);
    assert!((y - 1.0).abs() < 0.02, "it stands on its legs: {y}");
    let [x, y, _] = at(&world, legs[0]);
    assert!((x + 1.8).abs() < 0.02 && y.abs() < 0.02, "{x} {y}");
    // Without one of them it falls over.
    world.despawn(legs[0]);
    steps(&mut world, 2.0);
    let turn = world.place3(table).unwrap().turn.degrees();
    assert!(turn[2] > 10.0, "{turn:?}");
}

#[test]
fn whats_changed_while_it_runs_is_told_to_the_physics() {
    let mut world = first_level();
    let one = put(
        &mut world,
        "Crate",
        solid([0.0, 0.0, 0.0], Is3::Box, [1.0; 3], true),
    );
    let on = put(
        &mut world,
        "On it",
        solid([0.0, 1.0, 0.0], Is3::Box, [1.0; 3], true),
    );
    steps(&mut world, 1.0);
    assert!((at(&world, on)[1] - 1.0).abs() < 0.01);
    change(&mut world, one, |is| {
        is.shape.as_mut().unwrap().size[1] = 2.0;
        is.position = [0.0, 0.0, 0.0];
    });
    change(&mut world, on, |is| is.position = [0.0, 2.5, 0.0]);
    steps(&mut world, 1.0);
    assert!(
        (at(&world, on)[1] - 2.0).abs() < 0.01,
        "{:?}",
        at(&world, on)
    );
    world.get_mut(one).unwrap().hidden = true;
    steps(&mut world, 1.0);
    assert!(at(&world, on)[1].abs() < 0.01, "{:?}", at(&world, on));
    // What stands still moves when it's put elsewhere, and holds nothing up.
    let floor = world.having(Kind::Collider3)[0];
    change(&mut world, floor, |is| is.position[1] = -10.5);
    steps(&mut world, 2.0);
    assert!((at(&world, on)[1] + 10.0).abs() < 0.02);
}

#[test]
fn it_sets_off_as_its_told_and_whats_moved_by_hand_pushes() {
    let mut world = first_level();
    let mut ball = solid([-5.0, 0.0, 3.0], Is3::Ball, [1.0; 3], true);
    ball.body.as_mut().unwrap().sets_off = [10.0, 0.0, 0.0];
    let ball = put(&mut world, "Ball", ball);
    let mut door = solid([0.0, 0.0, -3.0], Is3::Box, [0.2, 2.0, 2.0], true);
    door.body.as_mut().unwrap().moves = Moves::ByHand;
    let door = put(&mut world, "Door", door);
    let crate_ = put(
        &mut world,
        "Crate",
        solid([1.0, 0.0, -3.0], Is3::Box, [1.0; 3], true),
    );
    for n in 1..=60 {
        change(&mut world, door, |is| is.position[0] = n as f32 / 30.0);
        world.step_bodies(TICK, 16.0);
    }
    assert!(at(&world, ball)[0] > 2.0, "{:?}", at(&world, ball));
    assert!(at(&world, crate_)[0] > 2.5, "{:?}", at(&world, crate_));
    assert_eq!(at(&world, door)[0], 2.0);
}

#[test]
fn a_level_saved_while_it_runs_goes_on_the_same() {
    let mut world = first_level();
    let id = put(
        &mut world,
        "Crate",
        solid([0.0, 5.0, 0.0], Is3::Box, [1.0; 3], true),
    );
    steps(&mut world, 0.5);
    let mut other = world.clone();
    steps(&mut world, 0.3);
    steps(&mut other, 0.3);
    let (one, other) = (at(&world, id), at(&other, id));
    assert!((one[1] - other[1]).abs() < 1.0e-3, "{one:?} {other:?}");
}

#[test]
fn a_collider_and_a_body_are_kept_in_the_level_and_checked() {
    let mut world = World::default();
    let mut is = solid([1.0, 2.0, 3.0], Is3::Box, [1.0; 3], true);
    is.body = Some(Body3 {
        moves: Moves::ByHand,
        weight: Some(2.5),
        turn_locks: [true, false, true],
        sets_off: [1.0, 0.0, 0.0],
        ..Body3::default()
    });
    let id = put(&mut world, "Lift", is);
    let text = crate::level::write(&world);
    let back = crate::level::read(&text).unwrap();
    let (_, lift) = back.iter().next().unwrap();
    assert_eq!(lift.in3d, world.get(id).unwrap().in3d);
    for (from, to, word) in [
        ("grip = 0.6", "grip = 60.0", "grip"),
        ("weight = 2.5", "weight = -1.0", "weight"),
        ("\"by hand\"", "\"sideways\"", "sideways"),
    ] {
        assert!(text.contains(from), "{text}");
        let why = crate::level::read(&text.replace(from, to))
            .unwrap_err()
            .to_string();
        assert!(why.contains(word), "{why}");
    }
}

#[test]
fn the_sample_walls_ball_knocks_it_down_and_all_comes_to_rest() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../samples/wall/main.clevel"
    );
    let mut world = crate::level::read(&std::fs::read_to_string(file).unwrap()).unwrap();
    let bricks: Vec<(EntityId, [f32; 3])> = world
        .iter()
        .filter(|(_, e)| e.name.starts_with("Brick"))
        .map(|(id, _)| (id, at(&world, id)))
        .collect();
    assert_eq!(bricks.len(), 84);
    // The bricks lie still until they're struck.
    steps(&mut world, 0.3);
    let gone = |world: &World| {
        let far = |(id, was): &&(EntityId, [f32; 3])| {
            crate::in3d::length(crate::in3d::along(at(world, *id), *was, -1.0)) > 0.25
        };
        bricks.iter().filter(far).count()
    };
    assert_eq!(gone(&world), 0);
    steps(&mut world, 12.0);
    let gone = gone(&world);
    assert!((15..70).contains(&gone), "{gone} bricks moved");
    for id in world.having(Kind::Body3) {
        let entity = world.get(id).unwrap();
        let going = entity.in3d.as_ref().unwrap().body.as_ref().unwrap().going;
        assert!(
            going.unwrap().asleep,
            "{} goes on: {going:?} at {:?}",
            entity.name,
            at(&world, id)
        );
        assert!(at(&world, id)[1] > -0.05, "{} is in the floor", entity.name);
    }
}
