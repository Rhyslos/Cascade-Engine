use super::*;
use crate::in3d::{Camera3, In3d, Is3, Shape3};
use crate::solid3::Collider3;
use crate::world::Transform;

fn add(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::at([0.0; 2]));
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn a_box(size: V3, at: V3) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        ..In3d::at(at)
    }
}

#[test]
fn the_mouse_points_at_whats_first_under_it() {
    let mut world = World::default();
    let camera = In3d {
        camera: Some(Camera3 {
            angle: 90.0,
            ..Camera3::default()
        }),
        ..In3d::at([0.0, 1.0, -10.0])
    };
    let camera = add(&mut world, "Camera", camera);
    let middle = add(&mut world, "Middle", a_box([1.0; 3], [0.0, 0.5, 0.0]));
    let right = add(&mut world, "Right", a_box([1.0; 3], [5.0, 5.5, 0.0]));
    let hit = world.pointed3([0.0, 0.0]).unwrap();
    assert!(hit.id == middle && (hit.point[2] + 0.5).abs() < 0.001);
    // A 90 degree camera sees as far up and across as ahead.
    assert_eq!(world.pointed3([0.5, 0.5]).unwrap().id, right);
    assert!(world.pointed3([-0.5, 0.5]).is_none());
    // Who the camera goes round is looked past.
    world.set_parent(camera, Some(middle)).unwrap();
    let is = world.get_mut(camera).unwrap().in3d.as_deref_mut().unwrap();
    is.position[1] = 0.5;
    let behind = add(&mut world, "Behind", a_box([4.0; 3], [0.0, 0.0, 6.0]));
    let at = world.place3(camera).unwrap().at;
    assert_eq!(at, [0.0, 1.0, -10.0]);
    assert_eq!(world.pointed3([0.0, 0.0]).unwrap().id, behind);
}

#[test]
fn a_trace_turns_with_its_entity_and_says_whats_in_its_way() {
    let mut world = World::default();
    let eye = In3d {
        trace: Some(Box::default()),
        ..a_box([0.5; 3], [0.0; 3])
    };
    let eye = add(&mut world, "Eye", eye);
    let wall = add(&mut world, "Wall", a_box([1.0, 2.0, 1.0], [2.0, 0.0, 0.0]));
    assert!(world.traced3(eye).is_none());
    let turn = |world: &mut World, change: fn(&mut In3d)| {
        change(world.get_mut(eye).unwrap().in3d.as_deref_mut().unwrap());
    };
    turn(&mut world, |is| is.turn = [0.0, 90.0, 0.0]);
    let hit = world.traced3(eye).unwrap();
    assert!(
        hit.id == wall && (hit.distance - 1.5).abs() < 0.001,
        "{hit:?}"
    );
    turn(&mut world, |is| is.trace.as_mut().unwrap().layers = 2);
    assert!(world.traced3(eye).is_none());
    let is = world.in3d(eye).unwrap().clone();
    let back = crate::level::read(&crate::level::write(&world)).unwrap();
    assert_eq!(back.in3d(eye), Some(&is));
    let wrong = Trace3 {
        reach: -1.0,
        ..Trace3::default()
    };
    assert!(trace3_problem(&wrong).is_some());
}
