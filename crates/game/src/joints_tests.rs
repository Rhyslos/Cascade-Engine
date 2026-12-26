use super::*;
use crate::bodies::Happened;
use crate::body::Moves;
use crate::colliders::{Collider, NEW_BOX, Shape};

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn body(world: &mut World, at: [f32; 2], shape: Shape) -> EntityId {
    let id = world.spawn("Thing", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider {
        turns: true,
        ..Collider::solid(shape)
    });
    entity.body = Some(Box::default());
    id
}

fn boxed(size: [f32; 2]) -> Shape {
    Shape::Box {
        size,
        offset: [0.0, 0.0],
    }
}

fn join(world: &mut World, id: EntityId, joint: Joint) {
    world.get_mut(id).unwrap().joint = Some(Box::new(joint));
}

fn run(world: &mut World, ticks: u32) -> Vec<Happened> {
    let mut all = Vec::new();
    for _ in 0..ticks {
        all.extend(world.step_bodies(TICK, PER_UNIT).1);
    }
    all
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

fn apart(world: &World, id: EntityId) -> f32 {
    let [a, b] = world.joint_ends(id).unwrap();
    crate::world::length([a[0] - b[0], a[1] - b[1]])
}

#[test]
fn a_door_swings_about_its_hinge_as_far_as_it_goes() {
    let mut world = World::default();
    // Lying to the right of its hinge, it falls until it's at its limit.
    let door = body(&mut world, [0.0, 0.0], boxed([2.0, 0.2]));
    let hinge = Joint {
        at: [-1.0, 0.0],
        limits: Some([-60.0, 0.0]),
        ..Joint::new(Is::Pin)
    };
    join(&mut world, door, hinge);
    run(&mut world, 240);
    let now = world.joint_now(door).unwrap();
    assert!((now.angle + 60.0).abs() < 1.0 && now.at_limit, "{now:?}");
    let [x, y] = from(&world.world_transform(door).unwrap(), [-1.0, 0.0]);
    assert!(
        (x + 1.0).abs() < 0.01 && y.abs() < 0.01,
        "the hinge stays: {x} {y}"
    );
}

#[test]
fn each_kind_holds_what_it_says() {
    let hangs = |is: Is, change: &dyn Fn(&mut Joint)| {
        let mut world = World::default();
        let beam = world.spawn("Beam", Transform::at([0.0, 0.0]));
        world.get_mut(beam).unwrap().collider = Some(Collider::solid(boxed([4.0, 0.2])));
        let load = body(&mut world, [0.0, -2.0], boxed([0.5, 0.5]));
        let mut joint = Joint {
            to: Some(beam),
            ..Joint::new(is)
        };
        change(&mut joint);
        join(&mut world, load, joint);
        run(&mut world, 300);
        (place(&world, load), apart(&world, load), world)
    };
    let (_, long, _) = hangs(Is::Rod, &|_| {});
    assert!((long - 2.0).abs() < 0.01, "a rod: {long}");
    let (_, long, _) = hangs(Is::Rope, &|j| j.limits = Some([0.0, 3.0]));
    assert!((long - 3.0).abs() < 0.02, "a rope: {long}");
    let (_, long, _) = hangs(Is::Elastic, &|j| j.springs = Some([2.0, 0.7]));
    // Pulled by 50 and swinging twice a second, it hangs 50 / (4π)² lower.
    let lower = 50.0 / (4.0 * std::f32::consts::PI).powi(2);
    assert!((long - 2.0 - lower).abs() < 0.02, "a spring: {long}");
    let slides = |j: &mut Joint| {
        j.way = 90.0;
        j.limits = Some([-1.5, 1.0]);
    };
    let (at, _, _) = hangs(Is::Slider, &slides);
    assert!(
        (at[1] + 3.5).abs() < 0.02 && at[0].abs() < 0.01,
        "a slider: {at:?}"
    );
    let (at, _, _) = hangs(Is::Weld, &|_| {});
    assert!((at[1] + 2.0).abs() < 0.01, "a weld: {at:?}");
    let (at, _, _) = hangs(Is::Pull, &|j| j.strength = 5.0);
    assert!(at[1] < -20.0, "too weak a pull lets it fall: {at:?}");
}

#[test]
fn a_chain_of_thirty_holds_a_hundred_times_a_link_s_weight() {
    let mut world = World::default();
    let mut last: Option<EntityId> = None;
    for n in 0..30 {
        let link = body(&mut world, [0.0, -0.5 * n as f32], boxed([0.15, 0.5]));
        world.get_mut(link).unwrap().body.as_mut().unwrap().weight = Some(0.1);
        let joint = Joint {
            to: last,
            at: [0.0, 0.25],
            ..Joint::new(Is::Pin)
        };
        join(&mut world, link, joint);
        last = Some(link);
    }
    let load = body(&mut world, [0.0, -15.5], boxed([1.0, 1.0]));
    world.get_mut(load).unwrap().body.as_mut().unwrap().weight = Some(10.0);
    let joint = Joint {
        to: last,
        at: [0.0, 0.5],
        ..Joint::new(Is::Pin)
    };
    join(&mut world, load, joint);
    run(&mut world, 600);
    let y = place(&world, load)[1];
    assert!((y + 15.5).abs() < 0.8, "it stretched to {y}");
}

#[test]
fn a_cart_drives_on_its_wheels_and_stays_whole_put_elsewhere() {
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::at([0.0, -0.5]));
    world.get_mut(ground).unwrap().collider = Some(Collider::solid(boxed([200.0, 1.0])));
    let cart = body(&mut world, [0.0, 1.0], boxed([3.0, 0.5]));
    let wheels = [-1.0, 1.0].map(|x| {
        let id = world.spawn_child(cart, "Wheel", Transform::at([x, -0.5]));
        let radius = 0.4;
        let offset = [0.0, 0.0];
        let entity = world.get_mut(id).unwrap();
        entity.collider = Some(Collider::solid(Shape::Circle { radius, offset }));
        entity.body = Some(Box::default());
        let joint = Joint {
            to: Some(cart),
            motor: Some([-720.0, 200.0]),
            ..Joint::new(Is::Wheel)
        };
        join(&mut world, id, joint);
        id
    });
    run(&mut world, 180);
    let [x, y] = place(&world, cart);
    assert!(x > 5.0 && y > 0.6, "it drives: {x} {y}");
    let turned = world.joint_now(wheels[0]).unwrap().angle;
    assert!(turned < -720.0, "whole turns are counted: {turned}");
    *world.place_mut(cart).unwrap() = Transform::at([-50.0, 3.0]);
    run(&mut world, 60);
    for wheel in wheels {
        let [wx, _] = place(&world, wheel);
        assert!(
            (wx - place(&world, cart)[0]).abs() < 1.6,
            "the wheels came along"
        );
    }
}

#[test]
fn a_joint_breaks_when_pulled_too_hard_says_so_and_joins_again() {
    let mut world = World::default();
    let load = body(&mut world, [0.0, 0.0], NEW_BOX);
    let joint = Joint {
        breaks: Some(30.0),
        ..Joint::new(Is::Pin)
    };
    join(&mut world, load, joint);
    let heard = run(&mut world, 60);
    let broke = heard
        .iter()
        .filter(|h| **h == Happened::Broke(load))
        .count();
    assert_eq!(broke, 1, "50 pulls it, more than 30");
    assert!(world.get(load).unwrap().joint.as_ref().unwrap().off);
    assert!(place(&world, load)[1] < -5.0, "it falls");
    let at = place(&world, load);
    let joint = world.get_mut(load).unwrap().joint.as_mut().unwrap();
    joint.breaks = None;
    world.set_joint_on(load, true);
    world.set_speed(load, Some([0.0, 0.0]), Some(0.0), PER_UNIT);
    run(&mut world, 60);
    let now = place(&world, load);
    assert!(
        (now[1] - at[1]).abs() < 0.2,
        "held where it was joined again: {at:?} {now:?}"
    );
}

#[test]
fn joints_go_on_in_a_saved_game_past_half_a_turn() {
    let mut world = World::default();
    let arm = body(&mut world, [0.0, 0.0], boxed([2.0, 0.2]));
    let joint = Joint {
        at: [-1.0, 0.0],
        motor: Some([300.0, 1.0e5]),
        limits: Some([-2_000.0, 1_000.0]),
        ..Joint::new(Is::Pin)
    };
    join(&mut world, arm, joint);
    run(&mut world, 60);
    let before = world.joint_now(arm).unwrap().angle;
    assert!((before - 300.0).abs() < 15.0, "{before}");
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut back, ids) = crate::level::read_numbered(&text).unwrap();
    let arm = ids[order.iter().position(|id| *id == arm).unwrap()];
    run(&mut back, 1);
    let after = back.joint_now(arm).unwrap().angle;
    assert!(
        (after - before - 5.0).abs() < 2.0,
        "{before} and then {after}"
    );
    let hinge = from(&back.world_transform(arm).unwrap(), [-1.0, 0.0]);
    assert!(
        (hinge[0] + 1.0).abs() < 0.02 && hinge[1].abs() < 0.02,
        "{hinge:?}"
    );
    // A level's own file has no such running state.
    assert!(!crate::level::write(&world).contains("held"));
    run(&mut back, 240);
    let now = back.joint_now(arm).unwrap();
    assert!((now.angle - 1_000.0).abs() < 5.0 && now.at_limit, "{now:?}");
}

#[test]
fn one_joined_to_something_with_no_body_goes_where_it_goes() {
    let mut world = World::default();
    let hook = world.spawn("Hook", Transform::at([0.0, 0.0]));
    let load = body(&mut world, [0.0, -1.0], boxed([0.5, 0.5]));
    let joint = Joint {
        to: Some(hook),
        ..Joint::new(Is::Rope)
    };
    join(&mut world, load, joint);
    for n in 0..240 {
        let x = (n as f32 * 0.05).min(6.0);
        *world.place_mut(hook).unwrap() = Transform::at([x, 0.0]);
        world.step_bodies(TICK, PER_UNIT);
    }
    let [x, y] = place(&world, load);
    assert!((x - 6.0).abs() < 1.05 && y > -1.05, "{x} {y}");
    // The hook gone, it's let go.
    world.despawn(hook);
    run(&mut world, 60);
    assert!(place(&world, load)[1] < -10.0);
}

#[test]
fn two_joined_pass_through_each_other_unless_they_still_meet() {
    for meet in [false, true] {
        let mut world = World::default();
        let one = body(&mut world, [0.0, 0.0], boxed([1.0, 1.0]));
        world.get_mut(one).unwrap().body.as_mut().unwrap().moves = Moves::Still;
        let two = body(&mut world, [0.0, 3.0], boxed([1.0, 1.0]));
        let joint = Joint {
            to: Some(one),
            meet,
            ..Joint::new(Is::Rope)
        };
        join(&mut world, two, joint);
        run(&mut world, 240);
        let y = place(&world, two)[1];
        assert_eq!(y > 0.9, meet, "{y}");
    }
}

#[test]
fn a_body_switched_off_and_on_is_joined_as_before() {
    let mut world = World::default();
    let load = body(&mut world, [0.0, 0.0], boxed([0.5, 0.5]));
    join(&mut world, load, Joint::new(Is::Rope));
    run(&mut world, 120);
    let there = place(&world, load);
    world.get_mut(load).unwrap().body.as_mut().unwrap().on = false;
    let heard = run(&mut world, 5);
    assert!(!heard.contains(&Happened::Broke(load)), "it didn't break");
    world.get_mut(load).unwrap().body.as_mut().unwrap().on = true;
    run(&mut world, 120);
    let now = place(&world, load);
    assert!((now[1] - there[1]).abs() < 0.05, "{there:?} {now:?}");
}

#[test]
fn one_whose_other_is_gone_can_be_joined_to_something_else_at_once() {
    let mut world = World::default();
    let still = |world: &mut World, at: [f32; 2]| {
        let id = world.spawn("Ledge", Transform::at(at));
        world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
        id
    };
    let (first, next) = (still(&mut world, [0.0, 5.0]), still(&mut world, [1.0, 5.0]));
    let one = body(&mut world, [0.0, 0.0], boxed([0.5, 0.5]));
    let rope = |to| Joint {
        to: Some(to),
        ..Joint::new(Is::Rope)
    };
    join(&mut world, one, rope(first));
    run(&mut world, 30);
    world.despawn(first);
    join(&mut world, one, rope(next));
    let happened = run(&mut world, 60);
    assert!(!happened.contains(&Happened::Broke(one)), "it never broke");
    assert!(!world.get(one).unwrap().joint.as_ref().unwrap().off);
    assert!(place(&world, one)[1] > -1.0, "it hangs by the next");
}

#[test]
fn what_a_joint_and_a_bone_turn_by_is_the_engine_s_own_sines() {
    for degrees in -720..=720 {
        let degrees = degrees as f32 * 0.5;
        let (sin, cos) = crate::world::turn(degrees.to_radians());
        let joint = Joint {
            way: degrees,
            ..Joint::new(Is::Slider)
        };
        let held = Held {
            there: [0.0, 0.0],
            angle: 0.0,
            long: 1.0,
            turned: 0.0,
        };
        let rows::Hold::Slide { way, .. } = rows_of(&joint, &held) else {
            panic!("a slider slides");
        };
        assert_eq!([way.x, way.y], [cos, sin], "{degrees}");
        let bone = crate::skeletons::turned([1.0, 0.0], degrees);
        assert_eq!(bone, [cos, sin], "{degrees}");
    }
}

#[test]
fn one_joined_again_is_held_where_they_stand_and_hasn_t_turned() {
    let mut world = World::default();
    let post = body(&mut world, [0.0, 0.0], boxed([0.2, 0.2]));
    world.get_mut(post).unwrap().body.as_mut().unwrap().moves = Moves::Still;
    let door = body(&mut world, [1.0, 0.0], boxed([1.0, 0.2]));
    let hinge = Joint {
        to: Some(post),
        at: [-0.5, 0.0],
        there: Some([0.5, 0.0]),
        motor: Some([900.0, 1.0e5]),
        ..Joint::new(Is::Pin)
    };
    join(&mut world, door, hinge.clone());
    run(&mut world, 120);
    assert!(world.joint_now(door).unwrap().angle > 1_500.0);
    // Joined to the same again within a tick, it starts afresh.
    let limits = Some([-20.0, 20.0]);
    join(&mut world, door, Joint { limits, ..hinge });
    run(&mut world, 1);
    let angle = world.joint_now(door).unwrap().angle;
    assert!(angle.abs() < 25.0, "{angle}");
    // Let go, it falls away; switched on, it's held there and not flung back.
    world.set_joint_on(door, false);
    run(&mut world, 45);
    let at = place(&world, door);
    assert!(at[1] < -3.0, "{at:?}");
    world.set_joint_on(door, true);
    run(&mut world, 60);
    let now = place(&world, door);
    assert!((now[1] - at[1]).abs() < 1.1, "{at:?} {now:?}");
}

#[test]
fn one_whose_other_is_gone_isn_t_held_by_the_world_once_saved() {
    let mut world = World::default();
    let post = body(&mut world, [5.0, 5.0], boxed([0.2, 0.2]));
    world.get_mut(post).unwrap().body.as_mut().unwrap().moves = Moves::Still;
    let lamp = body(&mut world, [5.0, 4.0], boxed([0.5, 0.5]));
    let joint = Joint {
        to: Some(post),
        ..Joint::new(Is::Rope)
    };
    join(&mut world, lamp, joint);
    run(&mut world, 10);
    world.despawn(post);
    run(&mut world, 1);
    let (played, _) = crate::level::write_played(&world, 0.0).unwrap();
    for text in [played, crate::level::write(&world)] {
        let mut back = crate::level::read(&text).unwrap();
        let lamp = back.having(Kind::Joint)[0];
        let from = place(&back, lamp);
        run(&mut back, 60);
        let to = place(&back, lamp);
        assert!(
            (to[0] - from[0]).abs() < 0.01 && to[1] < from[1] - 10.0,
            "{to:?}"
        );
    }
}
