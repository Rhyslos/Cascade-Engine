use super::*;
use game::colliders::{Collider, NEW_BOX, Shape};
use game::world::{EntityId, Transform};

fn put(world: &mut World, name: &str, at: [f32; 2], falls: bool) -> EntityId {
    let id = world.spawn(name, Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider {
        turns: falls,
        ..Collider::solid(if falls {
            NEW_BOX
        } else {
            Shape::Box {
                size: [40.0, 1.0],
                offset: [0.0, -0.5],
            }
        })
    });
    entity.body = falls.then(Box::default);
    id
}

#[test]
fn what_s_picked_settles_and_the_rest_stays_where_it_is() {
    let mut world = World::default();
    put(&mut world, "Ground", [0.0, 0.0], false);
    let one = put(&mut world, "One", [0.0, 3.0], true);
    let other = put(&mut world, "Other", [5.0, 3.0], true);
    let (moved, rested) = settle(&mut world, &[one], 16.0);
    assert_eq!((moved, rested), (1, true));
    assert!(world.local(one).unwrap().position[1].abs() < 0.02);
    assert_eq!(world.local(other).unwrap().position, [5.0, 3.0]);
    let (moved, rested) = settle(&mut world, &[], 16.0);
    assert_eq!((moved, rested), (1, true), "all of them, with none picked");
    let body = world.get(one).unwrap().body.as_deref().unwrap();
    assert!(
        !body.frozen && body.moving == [0.0, 0.0],
        "only its place changed"
    );
}

#[test]
fn things_are_grouped_by_their_layers() {
    let mut world = World::default();
    put(&mut world, "Ground", [0.0, 0.0], false);
    for _ in 0..5 {
        put(&mut world, "Crate", [0.0, 3.0], true);
    }
    let ghost = put(&mut world, "Ghost", [0.0, 3.0], true);
    world
        .get_mut(ghost)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 4;
    let groups = groups_of(&world);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].said(), "Ground, Crate and 4 more");
    assert_eq!(groups[1].said(), "Ghost");
}

#[test]
fn what_s_below_what_s_picked_settles_with_it() {
    let mut world = World::default();
    put(&mut world, "Ground", [0.0, 0.0], false);
    let other = put(&mut world, "Other", [9.0, 3.0], true);
    // A bridge's top has no body, only its planks.
    let top = world.spawn("Bridge", Transform::at([0.0, 4.0]));
    let plank = put(&mut world, "Plank", [0.0, 0.0], true);
    world.set_parent(plank, Some(top)).unwrap();
    let (moved, rested) = settle(&mut world, &[top], 16.0);
    assert_eq!((moved, rested), (1, true));
    assert!(world.world_transform(plank).unwrap().position[1].abs() < 0.02);
    assert_eq!(world.local(other).unwrap().position, [9.0, 3.0]);
}

#[test]
fn bodies_settle_in_a_3d_level_and_the_rest_stays() {
    use game::in3d::{In3d, Shape3};
    use game::solid3::{Body3, Collider3};
    let mut world = World::default();
    let mut add = |name: &str, at: [f32; 3], size: [f32; 3], body: bool| {
        let id = world.spawn(name, game::world::Transform::default());
        world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
            turn: if body { [20.0, 0.0, 30.0] } else { [0.0; 3] },
            shape: Some(Shape3 {
                size,
                ..Shape3::default()
            }),
            collider: Some(Collider3::default()),
            body: body.then(Body3::default),
            ..In3d::at(at)
        }));
        id
    };
    add("Floor", [0.0, -1.0, 0.0], [20.0, 1.0, 20.0], false);
    let one = add("One", [0.0, 3.0, 0.0], [1.0; 3], true);
    let other = add("Other", [4.0, 3.0, 0.0], [1.0; 3], true);
    assert_eq!(settle(&mut world, &[one], 16.0), (1, true));
    let low = |world: &World, id| world.box3(id).unwrap()[0][1];
    assert!(low(&world, one).abs() < 0.02, "{}", low(&world, one));
    assert!(low(&world, other) > 2.0, "not picked");
    // Kept as it lies, not as it went.
    let body = world.in3d(one).unwrap().body.clone().unwrap();
    assert!(body.going.is_none());
}
