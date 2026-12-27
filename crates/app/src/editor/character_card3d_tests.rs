use super::*;
use game::kinds::Kind;

#[test]
fn a_new_character_takes_the_levels_camera_in_one_step() {
    let mut editor = Editor::headless();
    editor.world = game::in3d::first_level();
    editor.history = game::history::History::new(&editor.world);
    let camera = editor.world.camera3().unwrap();
    editor.add_character3();
    let hero = editor.selection.ids()[0];
    assert_eq!(editor.world.having(Kind::Character3), vec![hero]);
    assert_eq!(editor.world.having(Kind::Camera3), vec![camera]);
    assert_eq!(editor.world.get(camera).unwrap().parent(), Some(hero));
    assert!(editor.world.wants_mouse3());
    for (_, entity) in editor.world.iter() {
        let is = entity.in3d.as_deref().unwrap();
        assert_eq!(game::in3d::problem(is), None, "{}", entity.name);
    }
    // Another has a camera of its own.
    editor.add_character3();
    assert_eq!(editor.world.having(Kind::Camera3).len(), 2);
    editor.step_level(true);
    editor.step_level(true);
    assert_eq!(editor.world.len(), 3);
    assert_eq!(editor.world.get(camera).unwrap().parent(), None);
}

#[test]
fn only_what_changed_goes_to_the_others() {
    let before = Character3::default();
    let after = Character3 {
        run_speed: 9.0,
        jump: "Leap".into(),
        ..before.clone()
    };
    let mut own = Character3 {
        high: 1.1,
        ..Character3::default()
    };
    carry(&mut own, &before, &after);
    assert_eq!(
        (own.high, own.run_speed, own.jump.as_str()),
        (1.1, 9.0, "Leap")
    );
}
