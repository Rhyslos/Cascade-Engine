use super::*;
use crate::ui::test_window::{Window, click};
use game::world::Transform;

#[test]
fn a_joint_is_given_motored_and_never_joined_to_its_own_body() {
    let mut world = World::default();
    let cart = world.spawn("Cart", Transform::default());
    world.get_mut(cart).unwrap().body = Some(Box::default());
    let hook = world.spawn_child(cart, "Hook", Transform::default());
    let wheel = world.spawn_child(cart, "Wheel", Transform::default());
    world.get_mut(wheel).unwrap().body = Some(Box::default());
    assert!(is_above(&world, hook, cart), "the hook is part of the cart");
    assert!(!is_above(&world, wheel, cart), "the wheel is its own");
    let mut pending = Pending::default();
    let mut window = Window::new();
    let (mut add, mut steps) = (true, Vec::new());
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        let add = std::mem::take(&mut add);
        steps.extend(joint_card(ui, &mut world, &mut pending, wheel, add));
    };
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let motor = window.find("Motor").center();
    click(&mut window, motor, &mut draw);
    window.frame(vec![], &mut draw);
    let joint = world.get(wheel).unwrap().joint.clone().unwrap();
    assert_eq!(joint.motor, Some([180.0, 200.0]));
    assert_eq!(steps, ["Give Wheel a joint", "Change Wheel's joint"]);
}

#[test]
fn a_joint_s_limits_are_put_where_they_re_dragged_never_past_each_other() {
    let mut world = World::default();
    let door = world.spawn("Door", Transform::at([1.0, 0.0]));
    let joint = |is, limits| Joint {
        at: [-1.0, 0.0],
        limits: Some(limits),
        ..Joint::new(is)
    };
    world.get_mut(door).unwrap().joint = Some(Box::new(joint(Is::Pin, [-30.0, 90.0])));
    let [low, high] = limits_shown(&world, door).map(Option::unwrap);
    assert!(low[0] > 1.0 && low[1] < -0.5, "{low:?}");
    assert!(high[0].abs() < 0.01 && high[1] > 1.4, "{high:?}");
    let now = |world: &World| world.get(door).unwrap().joint.as_ref().unwrap().limits;
    set_limit(&mut world, door, 0, [0.0, -3.0]);
    assert_eq!(now(&world), Some([-90.0, 90.0]));
    set_limit(&mut world, door, 0, [-1.0, 0.1]);
    assert_eq!(
        now(&world),
        Some([-186.0, 90.0]),
        "round the way it was going"
    );
    world.get_mut(door).unwrap().joint = Some(Box::new(joint(Is::Slider, [-1.0, 2.0])));
    set_limit(&mut world, door, 1, [5.0, 9.0]);
    set_limit(&mut world, door, 0, [7.0, 0.0]);
    assert_eq!(now(&world), Some([5.0, 5.0]));
}
