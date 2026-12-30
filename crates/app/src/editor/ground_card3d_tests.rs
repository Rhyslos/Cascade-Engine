use super::*;
use eframe::egui::{Rect, pos2, vec2};

fn editor() -> (Editor, EntityId, View3) {
    let mut editor = Editor::headless();
    editor.world = game::in3d::first_level();
    editor.add_ground3();
    let id = editor.selection.ids()[0];
    editor.history = game::history::History::new(&editor.world);
    let area = Rect::from_min_size(pos2(100.0, 50.0), vec2(900.0, 600.0));
    let view = View3::over(area, editor.look3.eye(), 1.0);
    (editor, id, view)
}

fn high(editor: &Editor, id: EntityId, at: V3) -> f32 {
    let ground = editor.world.in3d(id).unwrap().ground.as_ref().unwrap();
    ground.at(at[0], at[2]).unwrap().0
}

#[test]
fn a_brush_raises_lowers_and_levels_where_the_mouse_is() {
    let (mut editor, id, view) = editor();
    assert_eq!(
        editor.brushed3(),
        Some(id),
        "new ground is ready to be shaped"
    );
    let middle = view.screen_of([1.0, 0.0, 2.0]).unwrap().0;
    let at = editor.on_ground3(id, &view, middle).unwrap();
    assert!(
        (at[0] - 1.0).abs() < 0.01 && (at[2] - 2.0).abs() < 0.01,
        "{at:?}"
    );
    for _ in 0..20 {
        editor.stroke3(id, at, 0.05, false, false);
    }
    // A second at 3 metres a second.
    assert!((high(&editor, id, at) - 3.0).abs() < 0.05);
    assert!(editor.brush3.stroke.unwrap().2);
    for _ in 0..10 {
        editor.stroke3(id, at, 0.05, true, false);
    }
    assert!((high(&editor, id, at) - 1.5).abs() < 0.05, "the other way");
    editor.brush3.stroke = None;
    editor.brush3.does = Some(Does::Level);
    let side = [6.0, 0.0, 2.0];
    editor.stroke3(id, side, 0.05, false, false);
    for _ in 0..30 {
        editor.stroke3(id, at, 0.05, false, false);
    }
    assert!(high(&editor, id, at).abs() < 0.02, "to where it began");
    editor.brush3.does = Some(Does::Hole);
    editor.stroke3(id, at, 0.05, false, false);
    let ground = editor.world.in3d(id).unwrap().ground.as_ref().unwrap();
    assert!(ground.at(at[0], at[2]).is_none());
    editor.selection.clear();
    assert_eq!(editor.brushed3(), None);
}

#[test]
fn what_stands_on_ground_goes_up_with_it_and_what_flies_doesnt() {
    let (mut editor, id, _) = editor();
    let mut put = |at: V3| {
        let one = editor
            .world
            .spawn("Thing", game::world::Transform::default());
        editor.world.get_mut(one).unwrap().in3d = Some(Box::new(In3d::at(at)));
        one
    };
    let (stands, flies) = (put([1.0, 0.0, 2.0]), put([1.0, 3.0, 2.0]));
    for _ in 0..10 {
        editor.stroke3(id, [1.0, 0.0, 2.0], 0.05, false, false);
    }
    let up = high(&editor, id, [1.0, 0.0, 2.0]);
    assert!(up > 1.0);
    let at = |one| editor.world.place3(one).unwrap().at[1];
    assert!((at(stands) - up).abs() < 0.01 && at(flies) == 3.0);
}

#[test]
fn an_undo_in_the_middle_of_a_stroke_undoes_the_stroke() {
    let (mut editor, id, _) = editor();
    let at = [1.0, 0.0, 2.0];
    editor.stroke3(id, at, 0.05, false, false);
    editor.stroke3(id, at, 0.05, false, false);
    let raised = high(&editor, id, at);
    assert!(raised > 0.1);
    editor.step(true);
    assert_eq!(high(&editor, id, at), 0.0);
    editor.step(false);
    assert_eq!(high(&editor, id, at), raised);
}
