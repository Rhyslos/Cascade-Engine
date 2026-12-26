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
