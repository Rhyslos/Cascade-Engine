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

#[test]
fn what_s_typed_on_the_cards_can_always_be_opened_again() {
    let mut world = World::default();
    let door = world.spawn("Door", Transform::default());
    let entity = world.get_mut(door).unwrap();
    entity.joint = Some(Box::new(Joint {
        limits: Some([-45.0, 45.0]),
        ..Joint::new(Is::Pin)
    }));
    entity.body = Some(Box::new(game::body::Body {
        middle: Some([0.0, 0.0]),
        ..Default::default()
    }));
    let mut typed = |name: &str, text: &str| {
        let mut pending = Pending::default();
        let mut window = Window::high(2_000.0);
        let mut draw = |ui: &mut egui::Ui| {
            pending.start_frame();
            joint_card(ui, &mut world, &mut pending, door, false);
            let (body, fit) = (super::super::body_card::body_card, None);
            body(ui, &mut world, &mut pending, door, false, fit, false);
        };
        window.frame(vec![], &mut draw);
        window.frame(vec![], &mut draw);
        let at = window.find(name).center();
        click(&mut window, at, &mut draw);
        window.frame(vec![], &mut draw);
        window.frame(vec![egui::Event::Text(text.into())], &mut draw);
        let enter = crate::ui::test_window::key(egui::Key::Enter);
        window.frame(enter, &mut draw);
        window.frame(vec![], &mut draw);
        game::level::read(&game::level::write(&world)).unwrap();
        let entity = world.get(door).unwrap();
        let limits = entity.joint.as_ref().unwrap().limits.unwrap();
        (limits, entity.body.as_ref().unwrap().middle.unwrap())
    };
    assert_eq!(typed("Joint's most", "90").0, [-45.0, 90.0]);
    assert_eq!(typed("Joint's least", "120").0, [90.0, 90.0]);
    assert_eq!(typed("Balance up", "50000").1, [0.0, 10_000.0]);
}

#[test]
fn a_joint_s_other_end_is_set_from_where_it_s_found() {
    let mut world = World::default();
    let post = world.spawn("Post", Transform::at([10.0, 2.0]));
    let door = world.spawn("Door", Transform::at([12.0, 5.0]));
    let mut joint = Joint {
        at: [1.0, 0.0],
        ..Joint::new(Is::Pin)
    };
    for (to, wanted) in [(None, [13.0, 5.0]), (Some(post), [3.0, 3.0])] {
        joint.to = to;
        world.get_mut(door).unwrap().joint = Some(Box::new(joint.clone()));
        let mut pending = Pending::default();
        let mut window = Window::new();
        let mut draw = |ui: &mut egui::Ui| {
            joint_card(ui, &mut world, &mut pending, door, false);
        };
        window.frame(vec![], &mut draw);
        window.frame(vec![], &mut draw);
        let set = window.find("Other end: Set").center();
        click(&mut window, set, &mut draw);
        window.frame(vec![], &mut draw);
        let there = world.get(door).unwrap().joint.as_ref().unwrap().there;
        assert_eq!(there, Some(wanted));
    }
}

#[test]
fn a_joint_in_3d_has_three_numbers_its_own_kinds_and_a_way() {
    let mut world = World::default();
    let arm = world.spawn("Arm", Transform::default());
    world.get_mut(arm).unwrap().in3d = Some(Box::new(game::in3d::In3d::at([1.0, 2.0, 3.0])));
    let mut ball = Joint::new(Is::Ball);
    ball.solid.get_or_insert_default().at = [0.0, 1.0, 0.0];
    world.get_mut(arm).unwrap().joint = Some(Box::new(ball));
    let mut pending = Pending::default();
    let mut window = Window::high(900.0);
    let mut draw = |ui: &mut egui::Ui| {
        pending.start_frame();
        joint_card(ui, &mut world, &mut pending, arm, false);
    };
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    for name in ["Leans", "Other end: Set", "Leans from: Its Z"] {
        let at = window.find(name).center();
        click(&mut window, at, &mut draw);
        for _ in 0..3 {
            window.frame(vec![], &mut draw);
        }
    }
    let joint = world.get(arm).unwrap().joint.clone().unwrap();
    let solid = joint.solid.unwrap();
    assert_eq!(solid.swings, Some(45.0));
    assert_eq!(solid.about, About::Z);
    assert_eq!(solid.there, Some([1.0, 3.0, 3.0]), "where it was found");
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
