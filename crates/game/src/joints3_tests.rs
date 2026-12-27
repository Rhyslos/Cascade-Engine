use super::*;
use crate::bodies::Happened;
use crate::in3d::{In3d, Is3, Shape3};
use crate::solid3::{Body3, Collider3};
use crate::world::Transform;

const TICK: f32 = 1.0 / 60.0;

fn put(world: &mut World, name: &str, size: V3, at: V3, loose: bool) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        body: loose.then(Body3::default),
        ..In3d::at(at)
    }));
    id
}

fn join(world: &mut World, id: EntityId, to: Option<EntityId>, is: Is, solid: Solid) {
    let joint = Joint {
        to,
        solid: Some(Box::new(solid)),
        ..Joint::new(is)
    };
    world.get_mut(id).unwrap().joint = Some(Box::new(joint));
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

#[test]
fn a_door_hangs_on_its_side_and_a_saved_one_knows_how_far_its_open() {
    let mut world = World::default();
    let frame = put(&mut world, "Frame", [0.2, 2.0, 0.2], [0.0, 0.0, 0.0], false);
    let door = put(&mut world, "Door", [1.0, 1.9, 0.05], [0.6, 0.05, 0.0], true);
    let hinge = Solid {
        at: [-0.5, 1.0, 0.0],
        ..Solid::default()
    };
    join(&mut world, door, Some(frame), Is::Pin, hinge);
    world.get_mut(door).unwrap().joint.as_mut().unwrap().limits = Some([-100.0, 0.0]);
    steps(&mut world, 0.5);
    assert!(near(at(&world, door), [0.6, 0.05, 0.0], 0.01));
    world.knock3(
        door,
        [0.0, 0.0, 0.2],
        Some([1.1, 1.0, 0.0]),
        crate::body_calls3::Hits::Once,
    );
    steps(&mut world, 1.0);
    let now = world.joint_now(door).unwrap();
    assert!(now.angle < -60.0, "{now:?}");
    let out = at(&world, door);
    assert!(out[2] > 0.3 && (out[1] - 0.05).abs() < 0.01, "{out:?}");
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let mut back = crate::level::read(&text).unwrap();
    let ids: Vec<EntityId> = back.iter().map(|(id, _)| id).collect();
    let there = ids[order.iter().position(|o| *o == door).unwrap()];
    steps(&mut world, 1.0);
    steps(&mut back, 1.0);
    let (one, other) = (
        world.joint_now(door).unwrap(),
        back.joint_now(there).unwrap(),
    );
    assert!((one.angle - other.angle).abs() < 1.0, "{one:?} {other:?}");
    // As set, it's written with nothing of the game's run.
    let set = crate::level::write(&world);
    assert!(
        set.contains("joint.solid") && !set.contains("held"),
        "{set}"
    );
}

#[test]
fn a_chain_of_balls_hangs_from_the_world_and_a_child_joins_its_parents_body() {
    let mut world = World::default();
    let mut above = None;
    let mut links = Vec::new();
    for n in 0..5 {
        let high = 9.5 - n as f32 * 0.5;
        let link = put(&mut world, "Link", [0.1, 0.5, 0.1], [0.0, high, 0.0], true);
        let top = Solid {
            at: [0.0, 0.5, 0.0],
            ..Solid::default()
        };
        join(&mut world, link, above, Is::Ball, top);
        above = Some(link);
        links.push(link);
    }
    // A lamp hung on the last one's child, that has no body of its own: where
    // it is, a tenth under the link.
    let hook = world.spawn("Hook", Transform::default());
    world.get_mut(hook).unwrap().in3d = Some(Box::new(In3d::at([0.0, 0.0, 0.0])));
    world.set_parent(hook, above).unwrap();
    let lamp = put(&mut world, "Lamp", [0.4; 3], [0.0, 7.0, 0.0], true);
    let top = Solid {
        at: [0.0, 0.4, 0.0],
        ..Solid::default()
    };
    join(&mut world, lamp, Some(hook), Is::Ball, top);
    steps(&mut world, 1.0);
    assert!(
        near(at(&world, lamp), [0.0, 7.0, 0.0], 0.02),
        "{:?}",
        at(&world, lamp)
    );
    world.knock3(lamp, [0.3, 0.0, 0.0], None, crate::body_calls3::Hits::Once);
    steps(&mut world, 0.4);
    assert!(at(&world, lamp)[0] > 0.5);
    let [there, own] = world.joint_ends3(lamp).unwrap().0;
    assert!(near(there, own, 0.02), "{there:?} {own:?}");
    // Its top link taken away, all of it falls.
    world.despawn(links[0]);
    steps(&mut world, 1.0);
    assert!(at(&world, lamp)[1] < 0.0);
}

#[test]
fn a_rope_breaks_when_its_pulled_too_hard_and_says_so_once() {
    let mut world = World::default();
    let weight = put(&mut world, "Weight", [1.0; 3], [0.0, 3.0, 0.0], true);
    let solid = Solid {
        at: [0.0, 1.0, 0.0],
        there: Some([0.0, 6.0, 0.0]),
        ..Solid::default()
    };
    join(&mut world, weight, None, Is::Rope, solid);
    world
        .get_mut(weight)
        .unwrap()
        .joint
        .as_mut()
        .unwrap()
        .breaks = Some(25.0);
    let happened = steps(&mut world, 1.0);
    let broke = |h: &&Happened| **h == Happened::Broke(weight);
    assert_eq!(happened.iter().filter(broke).count(), 0);
    let now = world.joint_now(weight).unwrap();
    assert!(
        (now.along - 2.0).abs() < 0.02 && (now.pull - 20.0).abs() < 1.0,
        "{now:?}"
    );
    world.set_gravity3([0.0, -40.0, 0.0]);
    let happened = steps(&mut world, 1.0);
    assert_eq!(happened.iter().filter(broke).count(), 1);
    assert!(world.get(weight).unwrap().joint.as_ref().unwrap().off);
    assert!(at(&world, weight)[1] < 2.0 && world.joint_now(weight).is_none());
}

#[test]
fn a_cart_on_four_wheels_goes_where_its_steered() {
    let mut world = World::default();
    put(
        &mut world,
        "Floor",
        [80.0, 1.0, 80.0],
        [0.0, -1.0, 0.0],
        false,
    );
    let cart = put(&mut world, "Cart", [1.2, 0.3, 2.4], [0.0, 0.5, 0.0], true);
    let mut wheels = Vec::new();
    for (x, z) in [(-0.8, 0.9), (0.8, 0.9), (-0.8, -0.9), (0.8, -0.9)] {
        let wheel = put(&mut world, "Wheel", [0.8, 0.2, 0.8], [x, 0.4, z], true);
        let is = world.get_mut(wheel).unwrap().in3d.as_deref_mut().unwrap();
        // A cylinder lying on its side: its own up is its axle.
        is.turn = [0.0, 0.0, 90.0];
        is.position[0] = x + 0.1;
        is.shape.as_mut().unwrap().is = Is3::Cylinder;
        is.collider.as_mut().unwrap().grip = 1.0;
        let axle = Solid {
            at: [0.0, 0.1, 0.0],
            ..Solid::default()
        };
        join(&mut world, wheel, Some(cart), Is::Wheel, axle);
        wheels.push(wheel);
    }
    steps(&mut world, 1.0);
    let still = at(&world, cart);
    assert!(near(still, [0.0, 0.45, 0.0], 0.1), "{still:?}");
    for wheel in &wheels {
        // Its own up is to the left, so forwards is the other way round.
        let joint = world.get_mut(*wheel).unwrap().joint.as_mut().unwrap();
        joint.motor = Some([-700.0, 5.0]);
    }
    steps(&mut world, 3.0);
    let there = at(&world, cart);
    assert!(there[2] > 6.0 && there[0].abs() < 0.4, "{there:?}");
    for wheel in &wheels[..2] {
        let joint = world.get_mut(*wheel).unwrap().joint.as_mut().unwrap();
        joint.solid.as_mut().unwrap().steers = 20.0;
    }
    steps(&mut world, 2.0);
    let ahead = world.place3(cart).unwrap().turn.0[2];
    assert!(ahead[0] > 0.3, "to the right: {ahead:?}");
}

/// How far apart the two ends of each joint are in the sample workshop.
fn apart_in(world: &World) -> Vec<(String, f32)> {
    let joined = world.having(Kind::Joint).into_iter();
    let ends = joined.map(|id| {
        let entity = world.get(id).unwrap();
        let ([a, b], _) = world.joint_ends3(id).unwrap();
        let off = match entity.joint.as_ref().unwrap().is {
            // These have their ends apart.
            Is::Slider | Is::Wheel => 0.0,
            _ => length(along(a, b, -1.0)),
        };
        (entity.name.clone(), off)
    });
    ends.collect()
}

#[test]
fn the_sample_workshop_holds_together_and_the_limp_come_to_rest() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../samples/workshop/main.clevel"
    );
    let mut world = crate::level::read(&std::fs::read_to_string(file).unwrap()).unwrap();
    let named = |world: &World, name: &str| {
        let found = world.iter().find(|(_, e)| e.name == name);
        found.unwrap_or_else(|| panic!("{name}")).0
    };
    let cart = named(&world, "Cart");
    for second in 0..20 {
        steps(&mut world, 1.0);
        for (name, off) in apart_in(&world) {
            assert!(off < 0.06, "{second}: {name} is {off} apart");
        }
        if second == 3 {
            assert!(at(&world, cart)[0] > -10.0, "{:?}", at(&world, cart));
        }
    }
    let middle = at(&world, named(&world, "Plank6"));
    assert!(middle[1] > 0.6 && middle[1] < 1.5, "{middle:?}");
    for who in ["Ada", "Bo", "Cy"] {
        let hips = named(&world, &format!("{who}Hips"));
        assert!(at(&world, hips)[1] > 0.0 && at(&world, hips)[1] < 2.6);
        assert!(world.is_resting3(hips), "{who} still moves");
    }
    let sails = world.joint_now(named(&world, "Sails")).unwrap();
    assert!((sails.angle - 1000.0).abs() < 60.0, "{sails:?}");
}
