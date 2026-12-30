use super::*;
use eframe::egui::pos2;
use game::in3d::{In3d, Is3, Turn3, cross};

/// A level of one box 4 m wide, 2 m high and 1 m deep, picked, its faces pulled about,
/// and a view of it from the front, up and to the right.
fn yard(of: Of) -> (Editor, EntityId, View3) {
    let mut editor = Editor::headless();
    let id = editor
        .world
        .spawn("Wall", game::world::Transform::default());
    editor.world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(Shape3 {
            size: [4.0, 2.0, 1.0],
            ..Shape3::default()
        }),
        ..In3d::at([0.0; 3])
    }));
    editor.commit("Wall");
    editor.selection.only(id);
    editor.pulling.of = of;
    let unit = |v: V3| v.map(|n| n / dot(v, v).sqrt());
    let ahead = unit([-0.55, -0.35, 1.0]);
    let right = unit(cross([0.0, 1.0, 0.0], ahead));
    editor.look3.look_as(&Place3 {
        at: [4.0, 3.5, -6.0],
        turn: Turn3([right, cross(ahead, right), ahead]),
        size: 1.0,
    });
    while editor.look3.glide(1.0) {}
    let area = Rect::from_min_size(pos2(200.0, 60.0), vec2(800.0, 500.0));
    let view = View3::over(area, editor.look3.eye(), 1.0);
    (editor, id, view)
}

fn shape(editor: &Editor, id: EntityId) -> Shape3 {
    editor.world.in3d(id).unwrap().shape.clone().unwrap()
}

/// Drags what's at the place `at` by `by`, as the mouse would, and lets go.
fn drag(editor: &mut Editor, view: &View3, [at, to]: [V3; 2], grows: bool) {
    let [from, now] = [at, to].map(|at| view.screen_of(at).unwrap().0);
    let (id, place, block) = editor.pulled3().unwrap();
    let part = editor.part_at3(view, from, (&place, &block)).unwrap();
    editor.pulling.picked.insert(part);
    let goes = goes_as(view, part, (&place, &block));
    editor.begin_pull3(from, (id, place, block), goes, grows);
    let mut pull = editor.pulling.pull.take().unwrap();
    pull.by = dragged(view, &pull, now, 0.25);
    editor.pull_to3(&pull);
    editor.pulling.pull = Some(pull);
    editor.let_go_of_pull3();
}

#[test]
fn a_face_is_dragged_straight_out_and_undone_in_one_step() {
    let (mut editor, id, view) = yard(Of::Faces);
    let end = [2.0, 1.0, 0.0];
    drag(&mut editor, &view, [end, [3.05, 1.0, 0.0]], false);
    let now = shape(&editor, id);
    assert_eq!((now.is, now.size), (Is3::Block, [5.0, 2.0, 1.0]));
    assert_eq!(editor.world.place3(id).unwrap().at, [0.5, 0.0, 0.0]);
    assert_eq!(now.block().unwrap().faces.len(), 6);
    editor.step(true);
    assert_eq!(shape(&editor, id).is, Is3::Box);
    assert_eq!(editor.world.place3(id).unwrap().at, [0.0; 3]);
}

#[test]
fn with_shift_a_new_piece_grows_and_stays_picked() {
    let (mut editor, id, view) = yard(Of::Faces);
    // Half of the front, cut off from the rest of it.
    let mut block = shape(&editor, id).block().unwrap();
    block
        .cut_across([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], None)
        .unwrap();
    editor.be_block3(id, &block).unwrap();
    let faces = block.faces.len();
    drag(
        &mut editor,
        &view,
        [[1.0, 1.0, -0.5], [1.0, 1.0, -1.5]],
        true,
    );
    let block = shape(&editor, id).block().unwrap();
    assert_eq!(block.faces.len(), faces + 4);
    assert!((block.holds() - 12.0).abs() < 1.0e-3, "{}", block.holds());
    let picked = editor.pulling.faces();
    assert_eq!(picked.len(), 1);
    assert!(block.out(picked[0])[2] < -0.999);
    let out = editor.world.place3(id).unwrap();
    let front = out.point(near(block.middle(picked[0])));
    assert!((front[2] + 1.5).abs() < 1.0e-4, "{front:?}");
}

#[test]
fn an_edge_makes_a_roof_and_a_corner_goes_along_the_ground() {
    let (mut editor, id, view) = yard(Of::Edges);
    let edge = [0.0, 2.0, -0.5];
    let at = view.screen_of(edge).unwrap().0;
    let (_, place, block) = editor.pulled3().unwrap();
    let part = editor.part_at3(&view, at, (&place, &block)).unwrap();
    editor.pulling.picked = BTreeSet::from([part]);
    // Its arrow up.
    let (from, way, _) = editor.arrows3(&place, &block)[1];
    assert!((from[1] - 2.0).abs() < 1.0e-4 && way == [0.0, 1.0, 0.0]);
    editor.begin_pull3(at, (id, place, block), Goes::Along(from, way), false);
    let mut pull = editor.pulling.pull.take().unwrap();
    pull.by = dragged(
        &view,
        &pull,
        view.screen_of([0.0, 3.0, -0.5]).unwrap().0,
        0.25,
    );
    assert_eq!(pull.by, [0.0, 1.0, 0.0]);
    editor.pull_to3(&pull);
    let block = shape(&editor, id).block().unwrap();
    assert!((block.holds() - 10.0).abs() < 1.0e-3, "{}", block.holds());
    // Esc has it as it was.
    editor.put_back_block3(&pull);
    assert_eq!(shape(&editor, id).is, Is3::Box);

    editor.pulling.of = Of::Corners;
    editor.pulling.clear();
    let corner = [2.0, 2.0, -0.5];
    drag(&mut editor, &view, [corner, [3.0, 2.0, -1.5]], false);
    let block = shape(&editor, id).block().unwrap();
    let place = editor.world.place3(id).unwrap();
    let has = |at: V3| {
        let mut all = block.corners.iter().map(|on| place.point(near(*on)));
        all.any(|on| (0..3).all(|n| (on[n] - at[n]).abs() < 1.0e-3))
    };
    assert!(has([3.0, 2.0, -1.5]) && !has(corner) && has([2.0, 0.0, -0.5]));
}

#[test]
fn the_keys_pull_out_make_smaller_and_go_back_to_the_whole() {
    let (mut editor, id, _) = yard(Of::Faces);
    editor.snapping.in_3d.step = 0.5;
    editor.do_to_faces3(0);
    assert!(editor.message.as_ref().unwrap().starts_with("Pick a face"));
    let top = |editor: &Editor| {
        let block = shape(editor, id).block().unwrap();
        (0..block.faces.len())
            .filter(|n| block.out(*n)[1] > 0.99)
            .max_by(|a, b| block.middle(*a)[1].total_cmp(&block.middle(*b)[1]))
            .unwrap()
    };
    let n = top(&editor);
    editor.pulling.picked = BTreeSet::from([Part::Face(n)]);
    editor.snapping.in_3d.step = 0.25;
    editor.do_to_faces3(1);
    let size = shape(&editor, id).size;
    assert_eq!(size, [4.0, 2.0, 1.0]);
    editor.do_to_faces3(0);
    let block = shape(&editor, id).block().unwrap();
    // A step in all round, then up: 3.5 by 0.5, 0.25 high.
    assert!((block.holds() - 8.4375).abs() < 1.0e-3, "{}", block.holds());
    // With no room left it says so, and nothing's changed.
    editor.snapping.in_3d.step = 2.0;
    editor.do_to_faces3(1);
    assert!(
        editor
            .message
            .as_ref()
            .unwrap()
            .starts_with("There's no room")
    );
    assert_eq!(shape(&editor, id).block().unwrap(), block);
    editor.stop_pulling3();
    assert!(!editor.pulls_parts3());
}

#[test]
fn all_the_way_round_is_a_ring_of_sides_and_the_edges_of_a_face() {
    let mut block = Block::a_box([4.0, 2.0, 1.0]);
    let side = (0..6).find(|n| block.out(*n)[0] > 0.99).unwrap();
    let ring = all_round(&block, Part::Face(side));
    assert_eq!(ring.len(), 4);
    let up = |part: &Part| matches!(part, Part::Face(n) if block.out(*n)[1].abs() > 0.5);
    assert!(!ring.iter().any(up), "round its sides, not over its top");
    block
        .cut_across([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], None)
        .unwrap();
    assert_eq!(
        all_round(&block, Part::Face(side)).len(),
        4,
        "only the low ones"
    );
    let first = *block.edges().keys().next().unwrap();
    assert_eq!(all_round(&block, Part::Edge(first)).len(), 4);
    assert_eq!(all_round(&block, Part::Corner(0)).len(), 4);
}

#[test]
fn a_material_goes_on_the_face_it_is_let_go_over_and_fits_it() {
    let (mut editor, id, view) = yard(Of::Faces);
    let key = "0011223344556677";
    let front = view.screen_of([1.0, 1.0, -0.5]).unwrap().0;
    assert!(editor.drop_on_face3(&view, front, key));
    let now = shape(&editor, id);
    let block = now.block().unwrap();
    let wearing: Vec<usize> = (0..6).filter(|n| block.faces[*n].wears > 0).collect();
    assert_eq!(wearing.len(), 1);
    assert_eq!(now.worn(1), key);
    assert_eq!(now.colour, Shape3::default().colour);
    let mut fits = block.clone();
    fits.faces[wearing[0]].laid = fitted(&block, wearing[0], 2.0);
    let lies = |at| fits.lies(wearing[0], at);
    // Seen from the front, right is right.
    let (low, high) = (lies([-2.0, 0.0, -0.5]), lies([2.0, 2.0, -0.5]));
    let ends = [low[0].min(high[0]), low[0].max(high[0])];
    assert!(
        ends[0].abs() < 1.0e-5 && (ends[1] - 2.0).abs() < 1.0e-5,
        "{low:?} {high:?}"
    );
    assert!(low[1].abs() < 1.0e-5);
    // Beside it, it isn't for a face.
    assert!(!editor.drop_on_face3(&view, pos2(201.0, 61.0), key));
}
