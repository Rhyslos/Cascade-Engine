use super::*;

#[test]
fn weights_are_said_as_people_say_them() {
    for (tonnes, words) in [
        (0.0005, "0.5 kg"),
        (0.075, "75 kg"),
        (0.25, "250 kg"),
        (1.2, "1.2 t"),
        (3.375, "3.38 t"),
        (120.0, "120 t"),
    ] {
        assert_eq!(weight_words(tonnes), words);
    }
}

#[test]
fn numbers_differ_only_where_those_picked_do() {
    let mut world = game::in3d::first_level();
    let floor = world.having(game::kinds::Kind::Collider3)[0];
    let other = world.spawn("Ice", game::world::Transform::default());
    world.get_mut(other).unwrap().in3d = Some(Box::new(In3d {
        collider: Some(Collider3 {
            grip: 0.05,
            ..Collider3::default()
        }),
        ..In3d::default()
    }));
    let picked = Picked {
        name: "Floor".into(),
        ids: vec![floor, other],
    };
    let of =
        |of: fn(&Collider3) -> f32| differs(&world, &picked, |is| is.collider.as_ref().map(of));
    assert!(of(|c| c.grip) && !of(|c| c.bounce));
}
