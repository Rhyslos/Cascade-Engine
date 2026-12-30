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
            for rounded in [0.0, 0.1] {
                let own = Shape3 {
                    is,
                    size: size.map(|s: f32| s.max(0.01)),
                    rounded,
                    ..Shape3::default()
                };
                let solids = solids_of(&own, 1.0).unwrap();
                let room: f32 = solids.iter().map(|(s, _)| s.solid().bulk().size).sum();
                let share = room / own.room();
                // A box's rounding counts for nothing in what it weighs.
                // One squashed is wrapped round with fewer corners.
                let near = match is {
                    Is3::Box if rounded > 0.0 => 0.4,
                    Is3::Cylinder | Is3::Pill if size[0] != size[2] => 0.15,
                    _ => 0.03,
                };
                assert!((share - 1.0).abs() < near, "{is:?} {size:?}: {share}");
            }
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

#[test]
fn the_sample_playground_stands_until_its_played_with() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../samples/playground/main.clevel"
    );
    let mut world = crate::level::read(&std::fs::read_to_string(file).unwrap()).unwrap();
    let was: Vec<(EntityId, String, [f32; 3])> = world
        .having(Kind::Body3)
        .into_iter()
        .map(|id| (id, world.get(id).unwrap().name.clone(), at(&world, id)))
        .collect();
    steps(&mut world, 15.0);
    let moved = |world: &World, id: EntityId, from: [f32; 3]| {
        crate::in3d::length(crate::in3d::along(at(world, id), from, -1.0))
    };
    // What stands: all but what hangs, floats, rolls to its place or dances.
    let stands = ["Brick", "Tile", "Tin", "Crate", "Stack", "Roof", "Door"];
    let stands = |name: &str| stands.iter().any(|s| name.starts_with(s));
    for (id, name, from) in was.iter().filter(|(_, name, _)| stands(name)) {
        let far = moved(&world, *id, *from);
        assert!(far < 0.06, "{name} went {far}");
        let is = world.in3d(*id).unwrap().body.as_ref().unwrap().going;
        assert!(is.is_some_and(|going| going.asleep), "{name} goes on");
    }
    let plank = |name: &str| was.iter().find(|(_, n, _)| n == name).unwrap().0;
    let low = at(&world, plank("Plank7"))[1];
    assert!((0.8..2.3).contains(&low), "the bridge hangs: {low}");
    let mut ball = solid([0.0, 1.6, 2.0], Is3::Ball, [0.3; 3], true);
    ball.collider.as_mut().unwrap().heavy = 25.0;
    ball.body.as_mut().unwrap().sets_off = [0.0, 1.0, 30.0];
    put(&mut world, "Ball", ball);
    steps(&mut world, 3.0);
    let bricks = was.iter().filter(|(_, name, _)| name.starts_with("Brick"));
    let hit = bricks.filter(|(id, _, from)| moved(&world, *id, *from) > 0.2);
    assert!((1..40).contains(&hit.count()));
}

#[test]
fn what_never_meets_goes_through() {
    let mut world = first_level();
    let shelf = |x: f32, layers: u16, never: &[&str]| {
        let mut is = solid([x, 1.0, 0.0], Is3::Box, [1.5, 0.2, 1.5], false);
        let collider = is.collider.as_mut().unwrap();
        collider.layers = layers;
        collider.never = never.iter().map(|t| (*t).to_string()).collect();
        is
    };
    put(&mut world, "Same", shelf(-4.0, 0b10, &[]));
    put(&mut world, "Other", shelf(0.0, 0b100, &[]));
    put(&mut world, "Sieve", shelf(4.0, 0b10, &["Sand"]));
    let mut balls = Vec::new();
    for (n, x) in [-4.0, 0.0, 4.0, 4.6].into_iter().enumerate() {
        let mut ball = solid([x, 2.0, 0.0], Is3::Ball, [0.4; 3], true);
        ball.collider.as_mut().unwrap().layers = 0b11;
        let ball = put(&mut world, "Ball", ball);
        if n == 2 {
            world.get_mut(ball).unwrap().tags.push("Sand".into());
        }
        balls.push(ball);
    }
    steps(&mut world, 2.0);
    let on = balls.iter().map(|b| at(&world, *b)[1] > 1.0);
    assert_eq!(on.collect::<Vec<_>>(), [true, false, false, true]);
    // Given the tag, or taken off the layer, it falls through at once.
    world.get_mut(balls[3]).unwrap().tags.push("Sand".into());
    change(&mut world, balls[0], |is| assert!(is.set_layers(1)));
    steps(&mut world, 1.0);
    assert!(balls.iter().all(|b| at(&world, *b)[1] < 0.3));
}

#[test]
fn a_level_may_have_many_tags_that_things_never_meet() {
    let mut world = first_level();
    let mut balls = Vec::new();
    for n in 0..60 {
        let at = [3.0 * n as f32, 1.0, 40.0];
        let mut shelf = solid(at, Is3::Box, [1.5, 0.2, 1.5], false);
        shelf.collider.as_mut().unwrap().never = vec![format!("Sand{n}")];
        put(&mut world, "Sieve", shelf);
        let above = [at[0], 1.5, at[2]];
        let ball = put(&mut world, "Ball", solid(above, Is3::Ball, [0.4; 3], true));
        world.get_mut(ball).unwrap().tags.push(format!("Sand{n}"));
        balls.push(ball);
    }
    steps(&mut world, 1.0);
    let held = balls.iter().filter(|ball| at(&world, **ball)[1] > 1.0);
    assert_eq!(held.count(), 0);
}

#[test]
fn whats_off_isnt_there_and_whats_frozen_goes_on_where_it_was() {
    let mut world = first_level();
    let crate_ = |x: f32| solid([x, 3.0, 0.0], Is3::Box, [0.5; 3], true);
    let falls = put(&mut world, "Falls", crate_(0.0));
    let mut off = crate_(2.0);
    off.body.as_mut().unwrap().off = true;
    let off = put(&mut world, "Off", off);
    steps(&mut world, 0.25);
    let was = at(&world, falls)[1];
    let hold = |world: &mut World, on: bool| {
        change(world, falls, |is| {
            let body = is.body.as_mut().unwrap();
            body.going.as_mut().unwrap().frozen = on;
        });
    };
    hold(&mut world, true);
    steps(&mut world, 1.0);
    assert_eq!(at(&world, falls)[1], was, "held where it was");
    assert_eq!(at(&world, off)[1], 3.0, "as if it had no body");
    hold(&mut world, false);
    world.step_bodies(TICK, 16.0);
    let fell = was - at(&world, falls)[1];
    assert!(fell > 0.07, "it goes on as fast as it was: {fell}");
    // The game held, only what keeps running goes on.
    world.held = true;
    let was = at(&world, falls)[1];
    steps(&mut world, 0.2);
    assert_eq!(at(&world, falls)[1], was);
    world.held = false;
    let floor = world.having(Kind::Collider3)[0];
    change(&mut world, floor, |is| {
        is.collider.as_mut().unwrap().off = true
    });
    steps(&mut world, 1.5);
    assert!(at(&world, falls)[1] < -2.0, "no floor to land on");
}

#[test]
fn a_belt_carries_things_and_a_rocket_rises() {
    let mut world = first_level();
    let mut belt = solid([0.0, 0.0, 0.0], Is3::Box, [2.0, 0.3, 8.0], false);
    belt.collider.as_mut().unwrap().along = [0.0, 0.0, 2.0];
    put(&mut world, "Belt", belt);
    let on = solid([0.0, 0.3, -3.0], Is3::Box, [0.5; 3], true);
    let on = put(&mut world, "On it", on);
    let mut rocket = solid([5.0, 0.0, 0.0], Is3::Box, [1.0; 3], true);
    rocket.body.as_mut().unwrap().push = [0.0, 25.0, 0.0];
    let rocket = put(&mut world, "Rocket", rocket);
    steps(&mut world, 2.0);
    let went = at(&world, on)[2] + 3.0;
    assert!((went - 4.0).abs() < 0.3, "{went}");
    let rose = at(&world, rocket)[1];
    assert!((rose - 10.0).abs() < 0.5, "{rose}");
}

#[test]
fn a_saved_pile_stands_and_whats_falling_goes_on_as_it_was() {
    let mut world = first_level();
    let pile: Vec<EntityId> = (0..8)
        .map(|n| {
            let place = [0.05 * (n % 2) as f32, n as f32, 0.0];
            put(&mut world, "Crate", solid(place, Is3::Box, [1.0; 3], true))
        })
        .collect();
    steps(&mut world, 1.0);
    let late = solid([6.0, 9.0, 0.0], Is3::Ball, [0.5; 3], true);
    let late = put(&mut world, "Late", late);
    world.set_gravity3([0.0, -15.0, 0.0]);
    steps(&mut world, 0.5);
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let mut back = crate::level::read(&text).unwrap();
    let ids: Vec<EntityId> = back.iter().map(|(id, _)| id).collect();
    let there = |id: EntityId| ids[order.iter().position(|o| *o == id).unwrap()];
    assert_eq!(back.gravity3(), [0.0, -15.0, 0.0]);
    let falls = |world: &World, id| {
        world
            .in3d(id)
            .unwrap()
            .body
            .as_ref()
            .unwrap()
            .going
            .unwrap()
    };
    assert_eq!(falls(&back, there(late)).born, falls(&world, late).born);
    let stood: Vec<_> = pile.iter().map(|id| at(&world, *id)).collect();
    steps(&mut world, 0.4);
    steps(&mut back, 0.4);
    let (one, other) = (at(&world, late), at(&back, there(late)));
    assert!((one[1] - other[1]).abs() < 1.0e-3, "{one:?} {other:?}");
    for (id, stood) in pile.iter().zip(stood) {
        let now = at(&back, there(*id));
        let off = crate::in3d::length(crate::in3d::along(now, stood, -1.0));
        assert!(off < 0.002, "{off}");
    }
}

#[test]
fn one_arriving_from_another_level_stands_where_its_stand_in_stood() {
    let mut town = first_level();
    let ball = solid([3.0, 2.0, 1.0], Is3::Ball, [0.5; 3], true);
    let ball = put(&mut town, "Ball", ball);
    steps(&mut town, 0.2);
    let mut house = first_level();
    let mark = put(&mut house, "Ball", In3d::at([-2.0, 4.0, 0.0]));
    let here = house.arrive(&town, ball)[&ball];
    assert_eq!((here, at(&house, here)), (mark, [-2.0, 4.0, 0.0]));
    steps(&mut house, 3.0);
    assert!(at(&house, here)[1].abs() < 0.02, "it falls there");
}

#[test]
fn a_bowl_of_a_drawn_shape_holds_a_ball_and_a_pill_lies_down() {
    use crate::in3d::Is3;
    let mut world = World::default();
    let solid = |is, size, at, loose: bool| In3d {
        shape: Some(Shape3 {
            is,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        body: loose.then(Body3::default),
        ..In3d::at(at)
    };
    let mut add = |name: &str, is: In3d| {
        let id = world.spawn(name, Transform::default());
        world.get_mut(id).unwrap().in3d = Some(Box::new(is));
        id
    };
    add(
        "Floor",
        solid(Is3::Box, [30.0, 1.0, 30.0], [0.0, -1.0, 0.0], false),
    );
    // Walls in the shape of a C, open ahead.
    let mut walls = solid(Is3::Drawn, [6.0, 1.0, 6.0], [0.0; 3], false);
    walls.shape.as_mut().unwrap().draw(&[
        [-3.0, -3.0],
        [3.0, -3.0],
        [3.0, 3.0],
        [2.0, 3.0],
        [2.0, -2.0],
        [-2.0, -2.0],
        [-2.0, 3.0],
        [-3.0, 3.0],
    ]);
    add("Walls", walls);
    let ball = add("Ball", solid(Is3::Ball, [0.5; 3], [0.0, 0.0, 0.0], true));
    let pill = add(
        "Pill",
        solid(Is3::Pill, [0.5, 2.0, 0.5], [0.0, 0.0, 6.0], true),
    );
    // The same walls, turned over and loose, fall and lie flat.
    let mut frame = solid(Is3::Drawn, [2.0, 0.5, 2.0], [8.0, 1.0, 0.0], true);
    frame.turn = [20.0, 0.0, 10.0];
    let frame = add("Frame", frame);
    let one = |world: &World, id| world.place3(id).unwrap();
    world.step_bodies3(TICK);
    world.set_speed3(ball, Some([4.0, 0.0, -3.0]), None);
    world.set_speed3(pill, Some([0.3, 0.0, 0.0]), None);
    for _ in 0..600 {
        world.step_bodies3(TICK);
    }
    // Its middle: its place has rolled round it.
    let at = one(&world, ball).point([0.0, 0.25, 0.0]);
    assert!(
        at[0].abs() < 1.76 && at[2] > -1.76 && at[1].abs() < 0.3,
        "{at:?}"
    );
    let up = one(&world, pill).turn.0[1];
    assert!(up[1].abs() < 0.05, "it lies: {up:?}");
    let place = one(&world, frame);
    assert!(
        place.at[1].abs() < 0.02 && place.turn.0[1][1] > 0.999,
        "{place:?}"
    );
}

#[test]
fn every_piece_of_wide_ground_is_in_its_place() {
    use crate::hills::{Brush, Ground3};
    let mut ground = Ground3::flat([11, 7], 1.0);
    ground.roll(6.0, 20.0, 5);
    ground.brush([3.0, 4.0], 3.0, Brush::Hole(true));
    let earths = [Collider3::default(), Collider3::default()];
    let all = all_hills(&ground, &earths, 1.5);
    assert_eq!(all.len(), 77);
    for (n, (piece, at)) in all.iter().enumerate() {
        let own = hills(&ground, &earths, n, 1.5);
        assert!(format!("{piece:?}") == format!("{own:?}"), "{n}");
        assert_eq!(*at, V3::ZERO);
    }
    assert!(all_hills(&Ground3::flat([1, 1], 1.0), &earths, 1.0).len() == 1);
}
