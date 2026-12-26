use super::*;
use crate::colliders::{Collider, NEW_BOX};

const PER_UNIT: f32 = 16.0;

#[test]
fn a_trace_turns_and_mirrors_with_its_entity_and_meets_what_s_first() {
    let mut world = World::default();
    let eye = world.spawn("Eye", Transform::at([0.0, 0.0]));
    world.get_mut(eye).unwrap().trace = Some(Box::default());
    let mut wall = |at: [f32; 2]| {
        let id = world.spawn("Wall", Transform::at(at));
        world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
        id
    };
    let (right, left) = (wall([2.0, 0.0]), wall([-2.5, 0.0]));
    let hit = world.traced(eye, PER_UNIT).unwrap();
    assert_eq!(hit.entity, right);
    assert!((hit.distance - 1.5).abs() < 1e-3);
    world.place_mut(eye).unwrap().flip_x = true;
    assert_eq!(world.traced(eye, PER_UNIT).unwrap().entity, left);
    world.place_mut(eye).unwrap().rotation = std::f32::consts::FRAC_PI_2;
    assert_eq!(world.traced(eye, PER_UNIT), None);
    world.place_mut(eye).unwrap().rotation = 0.0;
    world.get_mut(eye).unwrap().trace.as_mut().unwrap().off = true;
    assert_eq!(world.traced(eye, PER_UNIT), None);
}

#[test]
fn a_wide_trace_meets_what_a_thin_one_passes() {
    let mut world = World::default();
    let eye = world.spawn("Eye", Transform::at([0.0, 0.0]));
    world.get_mut(eye).unwrap().trace = Some(Box::default());
    let wall = world.spawn("Wall", Transform::at([2.0, 0.8]));
    world.get_mut(wall).unwrap().collider = Some(Collider::solid(NEW_BOX));
    assert_eq!(world.traced(eye, PER_UNIT), None);
    world.get_mut(eye).unwrap().trace.as_mut().unwrap().reach = 0.4;
    assert_eq!(world.traced(eye, PER_UNIT).unwrap().entity, wall);
}

#[test]
fn a_trace_is_saved_short_and_read_back() {
    let mut world = World::default();
    let eye = world.spawn("Eye", Transform::at([0.0, 0.0]));
    let made = Trace {
        from: [0.1, 0.2],
        to: [-3.3, 0.7],
        reach: 0.3,
        layers: 0b101,
        zones: true,
        off: true,
    };
    world.get_mut(eye).unwrap().trace = Some(Box::new(made.clone()));
    let text = crate::level::write(&world);
    assert!(text.contains("to = [-3.3, 0.7]"), "{text}");
    assert!(text.contains("layers = [1, 3]"), "{text}");
    let back = crate::level::read(&text).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(entity.trace.as_deref(), Some(&made));
    let bad = text.replace("layers = [1, 3]", "layers = [1, 30]");
    assert!(
        crate::level::read(&bad)
            .unwrap_err()
            .to_string()
            .contains("no layer 30")
    );
}
