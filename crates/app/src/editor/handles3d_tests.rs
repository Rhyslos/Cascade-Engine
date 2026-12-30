use super::*;
use crate::project::Grid3;
use eframe::egui::pos2;
use game::in3d::{In3d, Is3, Shape3, first_level};

/// Whether two places are the same but for a hair.
fn near(a: V3, b: V3) -> bool {
    (0..3).all(|n| (a[n] - b[n]).abs() < 2.0e-3)
}

/// An editor on a new 3D level with a box a unit up, picked, and a view of it.
fn editor(tool: Tool) -> (Editor, EntityId, View3) {
    let mut editor = Editor::headless();
    editor.world = first_level();
    let id = editor.world.spawn("Box", game::world::Transform::default());
    editor.world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size: [1.0, 2.0, 1.0],
            ..Shape3::default()
        }),
        ..In3d::at([0.0, 1.0, 0.0])
    }));
    editor.history = game::history::History::new(&editor.world);
    editor.selection.only(id);
    editor.tool = tool;
    let area = Rect::from_min_size(pos2(100.0, 50.0), vec2(900.0, 600.0));
    let view = View3::over(area, editor.look3.eye(), 1.0);
    (editor, id, view)
}

/// Drags the handle at `from` in the world to `to`, letting go there.
fn drag(editor: &mut Editor, view: &View3, from: V3, to: V3, free: bool) -> Drag3 {
    let at = |place: V3| view.screen_of(place).expect("it's ahead").0;
    let mut held = editor.take_hold3(view, at(from)).expect("a handle's there");
    editor.drag_to3(&mut held, view, at(to), free);
    editor.let_go3(&held);
    held
}

#[test]
fn an_arrow_moves_along_its_axis_alone_landing_on_the_steps() {
    let (mut editor, id, view) = editor(Tool::Move);
    let seen = editor.seen3(&view).unwrap();
    let grip = 50.0 * seen.unit;
    let held = drag(
        &mut editor,
        &view,
        [0.0, 1.0 + grip, 0.0],
        [0.0, 2.3 + grip, 0.0],
        false,
    );
    assert_eq!(held.handle, Handle3::Along(1));
    let at = editor.world.place3(id).unwrap().at;
    assert!(near(at, [0.0, 2.25, 0.0]), "{at:?}");
    assert_eq!(held.words, "1.25 m up");
    editor.step_level(true);
    assert!(near(editor.world.place3(id).unwrap().at, [0.0, 1.0, 0.0]));
}

#[test]
fn held_free_it_lands_anywhere() {
    let (mut editor, id, view) = editor(Tool::Move);
    let grip = 50.0 * editor.seen3(&view).unwrap().unit;
    drag(
        &mut editor,
        &view,
        [grip, 1.0, 0.0],
        [grip - 0.4, 1.0, 0.0],
        true,
    );
    let at = editor.world.place3(id).unwrap().at;
    assert!(near(at, [-0.4, 1.0, 0.0]), "{at:?}");
}

#[test]
fn a_square_moves_over_its_two_axes() {
    let (mut editor, id, view) = editor(Tool::Move);
    let grip = 28.0 * editor.seen3(&view).unwrap().unit;
    let held = drag(
        &mut editor,
        &view,
        [grip, 1.0, grip],
        [grip + 1.0, 1.0, grip - 2.0],
        false,
    );
    assert_eq!(held.handle, Handle3::Across(1));
    let at = editor.world.place3(id).unwrap().at;
    assert!(near(at, [1.0, 1.0, -2.0]), "{at:?}");
}

#[test]
fn dragged_by_itself_it_stays_at_its_height() {
    let (mut editor, id, view) = editor(Tool::Move);
    // On its front, off every handle.
    let on = [0.35, 2.6, -0.5];
    let held = drag(&mut editor, &view, on, [1.35, 2.6, 0.5], false);
    assert_eq!(held.handle, Handle3::Over);
    let at = editor.world.place3(id).unwrap().at;
    assert!(near(at, [1.0, 1.0, 1.0]), "{at:?}");
}

#[test]
fn what_isn_t_picked_isn_t_dragged() {
    let (mut editor, _, view) = editor(Tool::Move);
    let floor = view.screen_of([-4.0, 0.0, -4.0]).unwrap().0;
    assert!(editor.under3(&view, floor).is_some());
    assert!(editor.take_hold3(&view, floor).is_none());
    editor.tool = Tool::Select;
    let on = view.screen_of([0.35, 2.6, -0.5]).unwrap().0;
    assert!(editor.take_hold3(&view, on).is_none(), "Select only picks");
}

#[test]
fn a_ring_turns_by_whole_steps() {
    let (mut editor, id, view) = editor(Tool::Turn);
    let round = RING * editor.seen3(&view).unwrap().unit;
    let on = |degrees: f32| {
        let (s, c) = degrees.to_radians().sin_cos();
        [round * s, 1.0, -round * c]
    };
    let held = drag(&mut editor, &view, on(20.0), on(-13.0), false);
    assert_eq!(held.handle, Handle3::About(1));
    let turn = editor.world.place3(id).unwrap().turn.degrees();
    assert!(near(turn, [0.0, 30.0, 0.0]), "{turn:?}");
    assert_eq!(held.words, "30° about Y");
}

#[test]
fn a_side_makes_the_shape_measure_more_and_the_dot_its_size() {
    let (mut editor, id, view) = editor(Tool::Size);
    let off = OFF * editor.seen3(&view).unwrap().unit;
    let (low, high) = ([0.0, 3.0 + off, 0.0], [0.0, 4.0 + off, 0.0]);
    let held = drag(&mut editor, &view, low, high, false);
    assert_eq!(held.handle, Handle3::Side(1));
    let is = editor.world.in3d(id).unwrap();
    assert_eq!(is.shape.as_ref().unwrap().size, [1.0, 3.0, 1.0]);
    assert_eq!((is.size, is.position), (1.0, [0.0, 1.0, 0.0]));
    let (near, far) = ([0.5 + off, 2.5, 0.0], [1.5 + off, 2.5, 0.0]);
    let held = drag(&mut editor, &view, near, far, false);
    assert_eq!(held.words, "3 m wide", "both sides alike");
    let mut held = editor
        .take_hold3(&view, view.screen_of([0.0, 1.0, 0.0]).unwrap().0)
        .unwrap();
    let up = held.pressed - vec2(0.0, DOUBLES);
    editor.drag_to3(&mut held, &view, up, false);
    assert_eq!(editor.world.in3d(id).unwrap().size, 2.0);
    editor.put_back3(&held);
    assert_eq!(editor.world.in3d(id).unwrap().size, 1.0);
}

#[test]
fn several_move_together_and_turn_round_their_middle() {
    let (mut editor, one, view) = editor(Tool::Turn);
    let two = selection::duplicate(&mut editor.world, &[one])[0];
    editor
        .world
        .get_mut(two)
        .unwrap()
        .in3d
        .as_mut()
        .unwrap()
        .position = [2.0, 1.0, 0.0];
    editor.selection.set(vec![one, two]);
    let mut held = editor
        .take_hold3(&view, {
            let seen = editor.seen3(&view).unwrap();
            view.screen_of([1.0, 1.0, -RING * seen.unit]).unwrap().0
        })
        .unwrap();
    editor.turn3(&mut held, 1, 180.0);
    let at = |id| editor.world.place3(id).unwrap().at;
    assert!(near(at(one), [2.0, 1.0, 0.0]), "{:?}", at(one));
    assert!(near(at(two), [0.0, 1.0, 0.0]), "{:?}", at(two));
}

#[test]
fn put_down_stands_it_on_what_s_under_it() {
    let (mut editor, id, _) = editor(Tool::Move);
    editor.put_down3();
    let at = editor.world.place3(id).unwrap().at;
    assert!(near(at, [0.0; 3]), "{at:?}");
}

#[test]
fn moves_are_said_in_plain_words() {
    assert_eq!(moved_words([0.0, 1.25, 0.0]), "1.25 m up");
    assert_eq!(moved_words([-0.5, 0.0, 2.0]), "0.5 m left, 2 m forward");
    assert_eq!(moved_words([0.0, -0.001, 0.0]), "Not moved");
}

#[test]
fn the_steps_are_kept_in_the_project() {
    let mut editor = Editor::headless();
    editor.snapping.in_3d = Grid3 {
        cell: 2.0,
        step: 0.0,
        turns: 45.0,
    };
    let kept = editor.snapping.kept();
    let back = super::super::snapping::Snapping::from_kept(&kept);
    assert_eq!(back.in_3d, editor.snapping.in_3d);
    assert_eq!(back.words3(), "Snap: Off");
}

#[test]
fn a_drawn_shapes_corners_are_dragged_added_and_taken_away() {
    let (mut editor, id, view) = editor(Tool::Size);
    let mut shape = Shape3 {
        is: Is3::Drawn,
        size: [1.0, 0.5, 1.0],
        ..Shape3::default()
    };
    shape.draw(&[[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]);
    let is = editor
        .world
        .get_mut(id)
        .unwrap()
        .in3d
        .as_deref_mut()
        .unwrap();
    is.shape = Some(shape);
    is.position = [0.0; 3];
    editor.history = game::history::History::new(&editor.world);
    let corners = |editor: &Editor| {
        let shape = editor.world.in3d(id).unwrap().shape.as_ref().unwrap();
        shape.corners()
    };
    // The far right corner, at the height of its top.
    let held = drag(
        &mut editor,
        &view,
        [1.0, 0.5, 1.0],
        [2.02, 0.5, 1.51],
        false,
    );
    assert_eq!(held.handle, Handle3::Corner(2));
    assert_eq!(corners(&editor)[2], [2.0, 1.5]);
    assert_eq!(
        editor.world.place3(id).unwrap().at,
        [0.0; 3],
        "it stands still"
    );
    let held = drag(&mut editor, &view, [0.0, 0.5, -1.0], [0.0, 0.5, 0.0], false);
    assert_eq!(held.handle, Handle3::Between(0));
    assert_eq!(corners(&editor).len(), 5);
    assert_eq!(corners(&editor)[1], [0.0, 0.0]);
    // Past the other side it would cross itself, so it stays.
    let held = drag(&mut editor, &view, [0.0, 0.5, 0.0], [0.5, 0.5, 4.0], false);
    assert!(held.words.contains("crosses itself"), "{}", held.words);
    assert_eq!(corners(&editor)[1], [0.0, 0.0]);
    let at = view.screen_of([0.0, 0.5, 0.0]).unwrap().0;
    assert!(editor.take_corner3(&view, at));
    assert_eq!(corners(&editor).len(), 4);
    editor.step_level(true);
    assert_eq!(corners(&editor).len(), 5);
}

#[test]
fn a_joints_limit_is_a_handle_and_a_step_to_undo_and_esc_puts_it_back() {
    use game::joints::{Is, Joint};
    let (mut editor, id, view) = editor(Tool::Move);
    let hinge = Joint {
        limits: Some([0.0, 90.0]),
        solid: Some(Box::new(game::joints3::Solid {
            at: [-0.5, 1.0, 0.0],
            ..Default::default()
        })),
        ..Joint::new(Is::Pin)
    };
    editor.world.get_mut(id).unwrap().joint = Some(Box::new(hinge.clone()));
    editor.commit("Join it");
    let from = [-0.5, 2.0, -1.0];
    let limits = |editor: &Editor| editor.world.get(id).unwrap().joint.as_ref().unwrap().limits;
    let to = [0.366, 2.0, -0.5];
    let held = drag(&mut editor, &view, from, to, false);
    assert_eq!(held.handle, Handle3::Joint(JointGrip::Limit(1)));
    assert_eq!(limits(&editor), Some([0.0, 30.0]), "{}", held.words);
    assert_eq!(
        editor.message.as_deref(),
        Some("Change how far Box's joint goes")
    );
    editor.put_back3(&held);
    assert_eq!(limits(&editor), Some([0.0, 90.0]));
}

#[test]
fn an_undo_in_the_middle_of_a_drag_undoes_the_drag() {
    let (mut editor, id, view) = editor(Tool::Move);
    let grip = 50.0 * editor.seen3(&view).unwrap().unit;
    let was = editor.world.place3(id).unwrap();
    let at = |place: V3| view.screen_of(place).unwrap().0;
    let mut held = editor.take_hold3(&view, at([grip, 1.0, 0.0])).unwrap();
    editor.drag_to3(&mut held, &view, at([grip + 2.0, 1.0, 0.0]), false);
    let moved = editor.world.place3(id).unwrap();
    assert_ne!(moved, was);
    editor.dragged3 = Some(held);
    editor.step(true);
    assert_eq!(editor.world.place3(id), Some(was));
    assert!(editor.dragged3.is_none());
    editor.step(false);
    assert_eq!(editor.world.place3(id), Some(moved));
}
