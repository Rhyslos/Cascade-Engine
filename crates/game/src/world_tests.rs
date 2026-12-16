use crate::world::*;

fn close(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5
}

#[test]
fn a_child_moves_with_its_parent() {
    let mut world = World::default();
    let body = world.spawn("Body", Transform::at([2.0, 1.0]));
    let hat = world.spawn_child(body, "Hat", Transform::at([0.0, 1.0]));
    assert!(close(
        world.world_transform(hat).unwrap().position,
        [2.0, 2.0]
    ));
    world.parts_mut(body).unwrap().1.position = [5.0, 0.0];
    assert!(close(
        world.world_transform(hat).unwrap().position,
        [5.0, 1.0]
    ));
}

#[test]
fn a_child_turns_with_its_parent() {
    let mut world = World::default();
    let arm = world.spawn("Arm", Transform::at([0.0, 0.0]));
    let hand = world.spawn_child(arm, "Hand", Transform::at([1.0, 0.0]));
    world.parts_mut(arm).unwrap().1.rotation = std::f32::consts::FRAC_PI_2;
    let seen = world.world_transform(hand).unwrap();
    assert!(close(seen.position, [0.0, 1.0]));
    assert!((seen.rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
}

#[test]
fn a_child_flips_with_its_parent() {
    let mut world = World::default();
    let knight = world.spawn("Knight", Transform::at([0.0, 0.0]));
    let sword = world.spawn_child(
        knight,
        "Sword",
        Transform {
            rotation: 0.3,
            ..Transform::at([1.0, 0.5])
        },
    );
    world.parts_mut(knight).unwrap().1.flip_x = true;
    let seen = world.world_transform(sword).unwrap();
    assert!(
        close(seen.position, [-1.0, 0.5]),
        "the sword goes to the other hand"
    );
    assert!(seen.flip_x);
    assert!(
        (seen.rotation + 0.3).abs() < 1e-6,
        "and tilts the mirrored way"
    );
}

#[test]
fn a_child_grows_with_its_parent() {
    let mut world = World::default();
    let giant = world.spawn(
        "Giant",
        Transform {
            scale: 2.0,
            ..Transform::default()
        },
    );
    let hat = world.spawn_child(giant, "Hat", Transform::at([0.0, 1.0]));
    let seen = world.world_transform(hat).unwrap();
    assert!(close(seen.position, [0.0, 2.0]));
    assert_eq!(seen.scale, 2.0);
}

#[test]
fn grandchildren_follow_too() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([1.0, 0.0]));
    let b = world.spawn_child(a, "B", Transform::at([1.0, 0.0]));
    let c = world.spawn_child(b, "C", Transform::at([1.0, 0.0]));
    assert!(close(
        world.world_transform(c).unwrap().position,
        [3.0, 0.0]
    ));
}

#[test]
fn an_entity_cant_be_its_own_grandparent() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::default());
    let b = world.spawn_child(a, "B", Transform::default());
    assert_eq!(world.set_parent(a, Some(b)), Err(ParentError::Loop));
    assert_eq!(world.set_parent(a, Some(a)), Err(ParentError::Loop));
    assert_eq!(world.get(a).unwrap().parent(), None);
}

#[test]
fn moving_a_child_to_another_parent() {
    let mut world = World::default();
    let left = world.spawn("Left", Transform::at([-5.0, 0.0]));
    let right = world.spawn("Right", Transform::at([5.0, 0.0]));
    let ball = world.spawn_child(left, "Ball", Transform::default());
    world.set_parent(ball, Some(right)).unwrap();
    assert!(world.get(left).unwrap().children().is_empty());
    assert_eq!(world.get(right).unwrap().children(), [ball]);
    assert!(close(
        world.world_transform(ball).unwrap().position,
        [5.0, 0.0]
    ));
    world.set_parent(ball, None).unwrap();
    assert!(close(
        world.world_transform(ball).unwrap().position,
        [0.0, 0.0]
    ));
}

#[test]
fn removing_an_entity_removes_its_children_and_its_number_finds_nothing() {
    let mut world = World::default();
    let keep = world.spawn("Keep", Transform::default());
    let body = world.spawn_child(keep, "Body", Transform::default());
    let hat = world.spawn_child(body, "Hat", Transform::default());
    world.despawn(body);
    assert!(world.get(body).is_none() && world.get(hat).is_none());
    assert!(world.get(keep).unwrap().children().is_empty());
    assert_eq!(world.len(), 1);
    // The slots are reused, but the old numbers still find nothing.
    let new = world.spawn("New", Transform::default());
    assert!(world.get(body).is_none() && world.get(hat).is_none());
    assert_eq!(world.get(new).unwrap().name, "New");
    assert_eq!(world.iter().count(), 2);
}

#[test]
fn a_missing_entity_is_refused_not_a_crash() {
    let mut world = World::default();
    let gone = world.spawn("Gone", Transform::default());
    world.despawn(gone);
    world.despawn(gone);
    let here = world.spawn("Here", Transform::default());
    assert_ne!(here, gone);
    assert_eq!(
        world.set_parent(here, Some(gone)),
        Err(ParentError::Missing)
    );
    assert_eq!(world.world_transform(gone), None);
    assert!(world.get(here).unwrap().parent().is_none());
}

#[test]
fn a_slot_reused_after_a_removal_starts_at_its_new_place() {
    let mut world = World::default();
    let old = world.spawn("Old", Transform::at([4.0, 4.0]));
    *world.place_mut(old).unwrap() = Transform {
        rotation: 1.0,
        scale: 2.0,
        flip_x: true,
        ..Transform::at([9.0, 9.0])
    };
    world.despawn(old);
    assert_eq!(world.local(old), None, "a removed entity has no place");
    assert!(world.place_mut(old).is_none());
    assert!(world.parts_mut(old).is_none());
    let new = world.spawn("New", Transform::at([1.0, -1.0]));
    assert_eq!(new.slot(), old.slot(), "the slot is reused");
    assert_eq!(world.local(new), Some(Transform::at([1.0, -1.0])));
    assert_eq!(world.world_transform(new), Some(Transform::at([1.0, -1.0])));
}

#[test]
fn every_entity_s_place_walked_is_the_place_asked_for() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([1.0, 0.0]));
    let b = world.spawn_child(a, "B", Transform::at([0.0, 2.0]));
    let c = world.spawn("C", Transform::at([3.0, 3.0]));
    world.despawn(c);
    world.spawn_child(b, "D", Transform::at([5.0, 0.0]));
    world.parts_mut(a).unwrap().1.rotation = 0.5;
    let walked: Vec<_> = world.iter_placed().collect();
    assert_eq!(walked.len(), world.len());
    let ids: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
    for ((id, place, entity), listed) in walked.into_iter().zip(ids) {
        assert_eq!(id, listed, "the same order as every entity");
        assert_eq!(Some(*place), world.local(id));
        assert_eq!(entity.name, world.get(id).unwrap().name);
    }
}

#[test]
fn a_copy_of_a_world_keeps_every_place() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([1.0, 2.0]));
    let b = world.spawn_child(a, "B", Transform::at([0.0, 1.0]));
    world.place_mut(b).unwrap().rotation = 0.75;
    let copy = world.clone();
    for id in [a, b] {
        assert_eq!(copy.local(id), world.local(id));
        assert_eq!(copy.world_transform(id), world.world_transform(id));
    }
    world.place_mut(a).unwrap().position = [50.0, 0.0];
    assert_eq!(
        copy.local(a).unwrap().position,
        [1.0, 2.0],
        "the copy is its own"
    );
}

#[test]
fn changing_parts_and_place_together_changes_both() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::default());
    let (entity, place) = world.parts_mut(a).unwrap();
    entity.name = "Renamed".to_string();
    place.position = [2.0, 3.0];
    assert_eq!(world.get(a).unwrap().name, "Renamed");
    assert_eq!(world.local(a).unwrap().position, [2.0, 3.0]);
}

#[test]
fn while_held_only_what_keeps_running_runs() {
    let mut world = World::default();
    let a = world.spawn("A", Transform::at([0.0, 0.0]));
    let b = world.spawn("B", Transform::at([0.0, 0.0]));
    let child = world.spawn_child(b, "Child", Transform::at([0.0, 0.0]));
    world.get_mut(b).unwrap().keeps_running = true;
    assert!(world.runs(a) && world.runs(b) && world.runs(child));
    world.held = true;
    assert!(!world.runs(a));
    assert!(world.runs(b) && world.runs(child));
    let gone = world.spawn("Gone", Transform::at([0.0, 0.0]));
    world.despawn(gone);
    assert!(!world.runs(gone));
}

#[test]
fn the_level_s_own_code_is_put_on_an_entity_of_its_own_as_it_plays() {
    let mut world = World::default();
    assert_eq!(world.hold_level_code(), None, "no code, no entity");
    assert_eq!(world.len(), 0);
    world
        .level_code
        .push(crate::code::Component::new("DayNight"));
    let id = world.hold_level_code().unwrap();
    let holder = world.get(id).unwrap();
    assert_eq!(holder.name, LEVEL_CODE);
    assert_eq!(holder.code[0].module, "DayNight");
    assert!(world.level_code.is_empty());
    assert_eq!(world.hold_level_code(), None, "put on once");
}
