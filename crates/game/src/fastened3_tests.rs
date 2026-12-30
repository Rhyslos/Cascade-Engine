use crate::in3d::{In3d, Is3, Shape3, V3};
use crate::moves3::tests::hero;
use crate::solid3::{Body3, Collider3};
use crate::world::{EntityId, Transform, World};

const TICK: f32 = 1.0 / 60.0;

fn add(world: &mut World, is: In3d) -> EntityId {
    let id = world.spawn("Sword", Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn near(a: V3, b: V3) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-4)
}

fn at(world: &World, id: EntityId) -> V3 {
    world.place3(id).unwrap().at
}

#[test]
fn a_sword_goes_where_the_arm_goes_and_turns_as_it_does() {
    // His arm is 3 up, and 10 to the right as he waves.
    let (mut world, id) = hero("Idle");
    let sword = add(&mut world, In3d::at([40.0, 0.0, 0.0]));
    let gem = add(&mut world, In3d::at([0.0, 0.0, 1.0]));
    world.set_parent(gem, Some(sword)).unwrap();
    let own = ([0.0, 0.0, 0.5], [0.0, 0.0, 0.0]);
    world.fasten3(id, sword, "Arm", own).unwrap();
    assert!(
        near(at(&world, sword), [5.0, 3.0, 0.5]),
        "{:?}",
        at(&world, sword)
    );
    world.play3(id, Some("Wave"), Some(0.0), false).unwrap();
    world.step_tried3(TICK);
    assert!(near(at(&world, sword), [15.0, 3.0, 0.5]));
    assert!(near(at(&world, gem), [15.0, 3.0, 1.5]), "and all under it");
    // The hips turned about up, the sword goes round with them.
    world.turn_bone3(id, "Arm", Some([0.0, 90.0, 0.0])).unwrap();
    world.step_tried3(TICK);
    assert!(
        near(at(&world, sword), [15.5, 3.0, 0.0]),
        "{:?}",
        at(&world, sword)
    );
    // Put somewhere in the world, it's there, and moves on from it.
    let mut place = world.place3(sword).unwrap();
    place.at = [15.0, 4.0, 0.0];
    world.put3(sword, &place);
    assert!(near(at(&world, sword), [15.0, 4.0, 0.0]));
    // Let go of, it stays there on its own.
    assert!(world.unfasten3(sword));
    assert!(!world.unfasten3(sword));
    world.turn_bone3(id, "Arm", None).unwrap();
    world.step_tried3(TICK);
    assert!(near(at(&world, sword), [15.0, 4.0, 0.0]));
    assert_eq!(world.get(sword).unwrap().parent(), None);
}

#[test]
fn whats_in_a_hand_is_in_nobodys_way_and_falls_again_once_its_let_go() {
    let (mut world, id) = hero("Idle");
    let crate_ = In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        body: Some(Body3::default()),
        ..In3d::at([40.0, 9.0, 0.0])
    };
    let sword = add(&mut world, crate_);
    world.step_bodies3(TICK);
    let ray = |world: &mut World| {
        let hit = world.line_all3([5.0, 9.0, 0.0], [5.0, 1.0, 0.0], &[][..]);
        hit.iter().any(|hit| hit.id == sword)
    };
    let none = ([0.0; 3], [0.0; 3]);
    world.fasten3(id, sword, "Arm", none).unwrap();
    for _ in 0..30 {
        world.step_tried3(TICK);
        world.step_bodies3(TICK);
    }
    assert!(
        near(at(&world, sword), [5.0, 3.0, 0.0]),
        "{:?}",
        at(&world, sword)
    );
    assert!(!ray(&mut world));
    world.unfasten3(sword);
    for _ in 0..30 {
        world.step_tried3(TICK);
        world.step_bodies3(TICK);
    }
    let now = at(&world, sword);
    assert!(now[1] < 1.5, "it falls: {now:?}");
}

#[test]
fn whats_in_a_hand_is_still_in_nobodys_way_in_a_saved_game() {
    let (mut world, id) = hero("Idle");
    let sword = add(
        &mut world,
        In3d {
            shape: Some(Shape3 {
                is: Is3::Box,
                ..Shape3::default()
            }),
            collider: Some(Collider3::default()),
            body: Some(Body3::default()),
            ..In3d::at([40.0, 9.0, 0.0])
        },
    );
    let none = ([0.0; 3], [0.0; 3]);
    world.fasten3(id, sword, "Arm", none).unwrap();
    world.step_tried3(TICK);
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut again, ids) = crate::level::read_numbered(&text).unwrap();
    again.set_shells(&world.shells().clone());
    let there = |id: EntityId| ids[order.iter().position(|o| *o == id).unwrap()];
    for _ in 0..3 {
        again.step_bodies3(TICK);
        assert!(
            again
                .bodies3
                .get()
                .is_none_or(|b| b.key_of(there(sword)).is_none())
        );
        again.step_tried3(TICK);
        let (now, was) = (at(&again, there(sword)), at(&world, sword));
        assert!(near(now, was), "{now:?} {was:?}");
    }
}

#[test]
fn mistakes_are_said_and_its_kept_with_the_level() {
    let (mut world, id) = hero("Idle");
    let sword = add(&mut world, In3d::at([0.0; 3]));
    let none = ([0.0; 3], [0.0; 3]);
    let why = world.fasten3(id, sword, "Tail", none).unwrap_err();
    assert!(why.contains("no bone called Tail"), "{why}");
    let why = world.fasten3(sword, id, "Arm", none).unwrap_err();
    assert!(why.contains("Sword has no model with bones"), "{why}");
    let why = world.fasten3(id, id, "Arm", none).unwrap_err();
    assert!(why.contains("itself"), "{why}");
    world.fasten3(id, sword, "Arm", none).unwrap();
    let text = toml::to_string(world.in3d(sword).unwrap()).unwrap();
    assert!(text.contains("on_bone = \"Arm\""), "{text}");
    let again = crate::level::read(&crate::level::write(&world)).unwrap();
    let on: Vec<&str> = again
        .iter()
        .filter_map(|(id, _)| Some(again.in3d(id)?.bone.as_str()))
        .collect();
    assert!(on.contains(&"Arm"), "a level opened again: {on:?}");
    let copy = world.clone();
    assert_eq!(copy.place3(sword), world.place3(sword));
    // Put under something else, it's on no bone.
    let mut moved = world.clone();
    let other = add(&mut moved, In3d::at([0.0; 3]));
    moved.set_parent(sword, Some(other)).unwrap();
    assert_eq!(moved.in3d(sword).unwrap().bone, "");
    // With the model gone it stays under it, at its foot.
    world.despawn(id);
    world.follow_bones3();
    assert!(world.hooks3.is_empty());
}
