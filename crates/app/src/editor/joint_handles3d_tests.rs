use super::*;
use game::in3d::{In3d, Shape3};
use game::joints3::Solid;
use game::world::Transform;

/// A door a metre wide and two high, joined at its left side, and an editor's
/// steps.
fn door(is: Is, solid: Solid) -> (World, EntityId) {
    let mut world = World::default();
    let id = world.spawn("Door", Transform::default());
    let entity = world.get_mut(id).unwrap();
    entity.in3d = Some(Box::new(In3d {
        shape: Some(Shape3 {
            size: [1.0, 2.0, 0.1],
            ..Shape3::default()
        }),
        ..In3d::at([2.0, 0.0, 0.0])
    }));
    entity.joint = Some(Box::new(Joint {
        solid: Some(Box::new(solid)),
        ..Joint::new(is)
    }));
    (world, id)
}

const STEPS: Steps3 = Steps3 {
    step: 0.25,
    turns: 15.0,
};

fn near(a: V3, b: V3) -> bool {
    length(along(a, b, -1.0)) < 1.0e-3
}

/// Drags `grip` of the joint of `id` to `to`: what was said.
fn dragged(world: &mut World, id: EntityId, grip: JointGrip, to: V3) -> String {
    let shown = Joint3::of(world, id).unwrap();
    let was = world.get(id).unwrap().joint.as_deref().unwrap().clone();
    drag(world, id, (&shown, &was), grip, to, STEPS)
}

#[test]
fn a_hinges_limits_are_dragged_round_it_and_never_past_each_other() {
    let hinge = Solid {
        at: [-0.5, 1.0, 0.0],
        ..Solid::default()
    };
    let (mut world, id) = door(Is::Pin, hinge);
    let set = |world: &mut World, limits| {
        world.get_mut(id).unwrap().joint.as_mut().unwrap().limits = Some(limits);
    };
    set(&mut world, [-90.0, 90.0]);
    let shown = Joint3::of(&world, id).unwrap();
    // Its middle's to the right of it, so that's where 0 is, a metre out.
    let grips = shown.grips();
    let at = |grip| grips.iter().find(|(g, _)| *g == grip).unwrap().1;
    assert!(near(at(JointGrip::Own), [1.5, 1.0, 0.0]));
    let high = at(JointGrip::Limit(1));
    assert!(near(high, [1.5, 1.0, -1.0]), "{high:?}");
    // The flat it's followed on is level.
    let (_, out) = shown.flat(JointGrip::Limit(1), [0.0, 0.0, 1.0]).unwrap();
    assert!(near(out, [0.0, 1.0, 0.0]));
    let (sin, cos) = 47.0_f32.to_radians().sin_cos();
    let said = dragged(&mut world, id, JointGrip::Limit(1), [1.5 + cos, 1.0, -sin]);
    assert_eq!(said, "No more than 45°");
    let limits = |world: &World| world.get(id).unwrap().joint.as_ref().unwrap().limits;
    assert_eq!(limits(&world), Some([-90.0, 45.0]));
    dragged(&mut world, id, JointGrip::Limit(0), [1.5 + 0.1, 1.0, -1.0]);
    assert_eq!(limits(&world), Some([45.0, 45.0]), "stopped by the other");
    // Past half way round it goes on, not back to the other side.
    set(&mut world, [0.0, 170.0]);
    let (sin, cos) = 195.0_f32.to_radians().sin_cos();
    dragged(&mut world, id, JointGrip::Limit(1), [1.5 + cos, 1.0, -sin]);
    assert_eq!(limits(&world), Some([0.0, 195.0]));
}

#[test]
fn a_ball_swings_as_far_as_its_ring_is_dragged() {
    let ball = Solid {
        at: [0.0, 2.0, 0.0],
        swings: Some(90.0),
        ..Solid::default()
    };
    let (mut world, id) = door(Is::Ball, ball);
    let shown = Joint3::of(&world, id).unwrap();
    let (grip, at) = *shown.grips().last().unwrap();
    assert_eq!(grip, JointGrip::Swing);
    assert!((at[1] - 2.0).abs() < 1e-4, "level with it: {at:?}");
    let off = along(at, [2.0, 2.0, 0.0], -1.0).map(|v| 0.5 * v);
    let said = dragged(
        &mut world,
        id,
        grip,
        along([2.0, 2.0, 0.0], along(off, [0.0, 0.5, 0.0], 1.0), 1.0),
    );
    assert_eq!(said, "Leans up to 45°");
    let solid = world.get(id).unwrap().joint.as_ref().unwrap().solid.clone();
    assert_eq!(solid.unwrap().swings, Some(45.0));
}

#[test]
fn ends_are_moved_as_each_side_sees_them_and_a_slide_goes_along() {
    let (mut world, id) = door(Is::Slider, Solid::default());
    world.get_mut(id).unwrap().joint.as_mut().unwrap().limits = Some([0.0, 1.0]);
    let said = dragged(&mut world, id, JointGrip::Limit(1), [2.7, 3.1, 0.0]);
    assert_eq!(said, "No more than 3 m");
    dragged(&mut world, id, JointGrip::Own, [2.5, 1.1, 0.0]);
    let solid = |world: &World| {
        let joint = world.get(id).unwrap().joint.as_ref().unwrap();
        joint.solid.as_deref().unwrap().clone()
    };
    assert_eq!(solid(&world).at, [0.5, 1.0, 0.0]);
    // A rope to something turned a quarter round.
    let post = world.spawn("Post", Transform::default());
    world.get_mut(post).unwrap().in3d = Some(Box::new(In3d {
        turn: [0.0, 90.0, 0.0],
        ..In3d::at([0.0, 0.0, 0.0])
    }));
    let joint = world.get_mut(id).unwrap().joint.as_mut().unwrap();
    (joint.is, joint.to) = (Is::Rope, Some(post));
    assert!(Joint3::of(&world, id).unwrap().is_apart);
    dragged(&mut world, id, JointGrip::There, [0.0, 3.0, 1.0]);
    let there = solid(&world).there.unwrap();
    let ends = world.joint_ends3(id).unwrap().0;
    assert!(near(ends[0], [0.0, 3.0, 1.0]), "{ends:?} {there:?}");
}

#[test]
fn two_ways_across_another_are_a_quarter_turn_apart() {
    for (way, to) in [
        ([0.0, 1.0, 0.0], [2.0, 5.0, 0.0]),
        ([1.0, 0.0, 0.0], [3.0, 0.0, 0.0]),
        ([0.0, 0.0, 1.0], [0.0; 3]),
    ] {
        let [ahead, side] = across(way, to);
        for (a, b) in [(ahead, side), (ahead, way), (side, way)] {
            assert!(dot(a, b).abs() < 1e-5, "{way:?} {ahead:?} {side:?}");
        }
        assert!((length(ahead) - 1.0).abs() < 1e-5);
    }
}
