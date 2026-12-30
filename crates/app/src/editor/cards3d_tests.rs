use super::*;

#[test]
fn several_dragged_together_stay_apart_and_typed_together_meet() {
    let before = In3d::at([1.0, 2.0, 3.0]);
    let mut after = before.clone();
    after.position[0] = 4.0;
    let own = In3d::at([10.0, 0.0, 0.0]);
    assert_eq!(
        carried3(&own, &before, &after, true).position,
        [13.0, 0.0, 0.0]
    );
    assert_eq!(
        carried3(&own, &before, &after, false).position,
        [4.0, 0.0, 0.0]
    );
}

#[test]
fn a_shape_given_to_several_is_kept_by_those_with_their_own() {
    let before = In3d::default();
    let after = In3d {
        shape: Some(Shape3::default()),
        ..In3d::default()
    };
    let ball = Shape3 {
        is: Is3::Ball,
        ..Shape3::default()
    };
    let has = In3d {
        shape: Some(ball.clone()),
        ..In3d::default()
    };
    assert_eq!(carried3(&has, &before, &after, false).shape, Some(ball));
    let bare = carried3(&In3d::default(), &before, &after, false);
    assert_eq!(bare.shape, after.shape);
}

#[test]
fn only_what_changed_of_a_shape_goes_to_the_others() {
    let shape = |is, colour| In3d {
        shape: Some(Shape3 {
            is,
            colour,
            ..Shape3::default()
        }),
        ..In3d::default()
    };
    let before = shape(Is3::Box, [0.0; 3]);
    let after = shape(Is3::Box, [1.0; 3]);
    let own = shape(Is3::Ramp, [0.5; 3]);
    assert_eq!(
        carried3(&own, &before, &after, false),
        shape(Is3::Ramp, [1.0; 3])
    );
}

#[test]
fn whatever_a_card_changes_of_one_is_changed() {
    let was = In3d {
        shape: Some(Shape3::default()),
        model: Some(Model3::default()),
        ..In3d::default()
    };
    let changes: [fn(&mut In3d); 9] = [
        |is| is.shape.as_mut().unwrap().rounded = 0.2,
        |is| is.shape.as_mut().unwrap().size[1] = 3.0,
        |is| is.shape.as_mut().unwrap().no_shadow = true,
        |is| is.model.as_mut().unwrap().states = "page".into(),
        |is| is.model.as_mut().unwrap().animation = "Walk".into(),
        |is| is.model.as_mut().unwrap().eases = 0.5,
        |is| is.bone = "Hand".into(),
        |is| is.held_by = "Hand".into(),
        |is| is.size = 2.0,
    ];
    for (n, change) in changes.into_iter().enumerate() {
        let mut now = was.clone();
        change(&mut now);
        assert_eq!(carried3(&was, &was, &now, false), now, "the change {n}");
    }
}

#[test]
fn new_things_stand_where_the_view_looks_and_are_one_step_to_undo() {
    let mut editor = Editor::headless();
    editor.world = in3d::first_level();
    editor.history = game::history::History::new(&editor.world);
    editor.add_shape3(Is3::Ball);
    let id = editor.selection.ids()[0];
    let is = editor.world.in3d(id).unwrap();
    assert_eq!(is.shape.as_ref().unwrap().is, Is3::Ball);
    assert!(
        is.position[1].abs() < 0.26,
        "on the floor: {:?}",
        is.position
    );
    editor.add_sun3();
    assert_eq!(
        editor.world.having(Kind::Sun3).len(),
        1,
        "one sun is enough"
    );
    editor.add_camera3();
    let camera = editor.world.place3(editor.selection.ids()[0]).unwrap();
    let eye = editor.look3.eye();
    for n in 0..3 {
        assert!((camera.turn.0[2][n] - eye.ways[2][n]).abs() < 1.0e-4);
    }
    editor.step_level(true);
    editor.step_level(true);
    assert_eq!(editor.world.len(), 3);
}
