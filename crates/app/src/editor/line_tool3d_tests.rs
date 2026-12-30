use super::*;
use eframe::egui::pos2;
use game::in3d::{Shape3, Turn3, cross};
use game::laid3::{Along3, Runs3};

/// An empty 3D level, the Line tool in hand, looked down on from the front.
fn yard() -> (Editor, View3) {
    let mut editor = Editor::headless();
    editor.line_tool.turn(true);
    let unit = |v: V3| v.map(|n| n / length(v));
    let ahead = unit([0.0, -0.8, 1.0]);
    let right = unit(cross([0.0, 1.0, 0.0], ahead));
    editor.look3.look_as(&Place3 {
        at: [5.0, 14.0, -12.0],
        turn: Turn3([right, cross(ahead, right), ahead]),
        size: 1.0,
    });
    while editor.look3.glide(1.0) {}
    let area = Rect::from_min_size(pos2(200.0, 60.0), vec2(900.0, 700.0));
    let view = View3::over(area, editor.look3.eye(), 1.0);
    (editor, view)
}

fn on(view: &View3, at: V3) -> Pos2 {
    view.screen_of(at).unwrap().0
}

fn click(editor: &mut Editor, view: &View3, at: V3) {
    let at = on(view, at);
    match editor.line_grip3(view, at) {
        Some(Grip::Line(_)) => {}
        Some(grip) => editor.take_line3(grip, at),
        None => editor.put_point3(view, at, false),
    }
    editor.let_go_of_line3();
}

/// Drags what's at `at` to `to`, with these keys held.
fn drag(editor: &mut Editor, view: &View3, [at, to]: [V3; 2], keys: egui::Modifiers) {
    let grip = editor.line_grip3(view, on(view, at)).unwrap();
    editor.take_line3(grip, on(view, at));
    let mut drag = editor.line_tool.drag.take().unwrap();
    let place = editor.world.place3(drag.id).unwrap();
    editor.drag_line3(&mut drag, view, &place, (on(view, to), keys));
    editor.line_tool.drag = Some(drag);
    editor.let_go_of_line3();
}

fn line(editor: &Editor) -> Line3 {
    editor.line_picked3().unwrap().2.clone()
}

fn is_at(editor: &Editor, n: usize, at: V3) {
    let (_, place, line) = editor.line_picked3().unwrap();
    let is = place.point(line.points[n].at);
    assert!(
        (0..3).all(|k| (is[k] - at[k]).abs() < 0.03),
        "{is:?}, not {at:?}"
    );
}

#[test]
fn a_line_is_clicked_out_closed_and_undone_point_by_point() {
    let (mut editor, view) = yard();
    for at in [[0.1, 0.0, 0.1], [0.0, 0.0, 6.0], [6.0, 0.0, 6.0]] {
        click(&mut editor, &view, at);
    }
    assert_eq!(line(&editor).points.len(), 3);
    is_at(&editor, 0, [0.0; 3]);
    is_at(&editor, 2, [6.0, 0.0, 6.0]);
    click(&mut editor, &view, [0.0; 3]);
    assert!(line(&editor).closed);
    editor.step(true);
    editor.step(true);
    assert_eq!(
        (line(&editor).points.len(), line(&editor).closed),
        (2, false)
    );
    editor.step(true);
    editor.step(true);
    assert!(editor.line_picked3().is_none());
}

#[test]
fn points_are_moved_lifted_pulled_put_in_and_taken() {
    let (mut editor, view) = yard();
    for at in [[0.0; 3], [0.0, 0.0, 6.0], [6.0, 0.0, 6.0]] {
        click(&mut editor, &view, at);
    }
    let none = egui::Modifiers::NONE;
    drag(&mut editor, &view, [[0.0, 0.0, 6.0], [2.0, 0.0, 8.1]], none);
    is_at(&editor, 1, [2.0, 0.0, 8.0]);
    drag(
        &mut editor,
        &view,
        [[2.0, 0.0, 8.0], [2.0, 2.0, 8.0]],
        egui::Modifiers::SHIFT,
    );
    let high = line(&editor).points[1].at[1];
    assert!(high > 1.4 && high < 2.6, "{high}");

    // Pulled one side, the other goes the opposite way as far as it did.
    let before = line(&editor);
    let pulls = before.pulls(1);
    let end = along(before.points[1].at, pulls[1], 1.0);
    drag(
        &mut editor,
        &view,
        [end, along(end, [1.0, 0.0, 1.0], 1.0)],
        none,
    );
    let now = line(&editor).pulls(1);
    assert!((length(now[0]) - length(pulls[0])).abs() < 1.0e-3);
    let [a, b] = now.map(|v| v.map(|n| n / length(v)));
    assert!(length(along(a, b, 1.0)) < 1.0e-3, "{now:?}");

    editor.bend_point3(true);
    assert!(line(&editor).points[1].sharp);
    assert_eq!(line(&editor).pulls(1), [[0.0; 3]; 2]);
    editor.put_in_point3(0.5);
    assert_eq!(
        (line(&editor).points.len(), editor.line_tool.picked),
        (4, Some(1))
    );
    editor.take_point3();
    assert_eq!(line(&editor), {
        let mut line = line(&editor);
        line.points.truncate(3);
        line
    });
}

#[test]
fn points_are_let_down_on_whats_under_them_but_the_line_itself() {
    let (mut editor, view) = yard();
    let step = editor
        .world
        .spawn("Step", game::world::Transform::default());
    editor.world.get_mut(step).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(Shape3 {
            size: [4.0, 0.5, 4.0],
            ..Shape3::default()
        }),
        ..In3d::at([6.0, 0.0, 6.0])
    }));
    click(&mut editor, &view, [2.0, 0.0, 2.0]);
    click(&mut editor, &view, [6.0, 0.5, 6.0]);
    is_at(&editor, 1, [6.0, 0.5, 6.0]);
    editor.change_line3("Lift", |line| {
        line.along = vec![Along3::new(Runs3::Road)];
        line.points[1].at[1] += 3.0;
    });
    editor.lower_line3();
    is_at(&editor, 1, [6.0, 0.5, 6.0]);
    assert!(
        editor
            .message
            .as_ref()
            .unwrap()
            .starts_with("1 of its points")
    );
}

#[test]
fn a_model_let_go_on_the_line_goes_along_it_beside_whats_there() {
    let (mut editor, view) = yard();
    for at in [[0.0; 3], [0.0, 0.0, 6.0], [6.0, 0.0, 6.0]] {
        click(&mut editor, &view, at);
    }
    editor.change_line3("Pave", |line| line.along = vec![Along3::new(Runs3::Road)]);
    let model = ("0011223344556677", "Fence");
    let beside = on(&view, [12.0, 0.0, 1.0]);
    assert!(!editor.drop_along_line3(&view, beside, model));
    let there = on(&view, [0.0, 0.0, 6.0]);
    assert!(editor.drop_along_line3(&view, there, model));
    let line = line(&editor);
    let own = &line.along[1];
    assert_eq!((own.file.as_str(), own.name.as_str()), model);
    assert!(own.repeats && own.beside == [-1.5, 0.0]);
    // Until it's read there's nothing of it, and nothing's wrong.
    assert_eq!(
        editor
            .world
            .laid3(editor.selection.ids()[0])
            .unwrap()
            .mine
            .len(),
        2
    );
}
