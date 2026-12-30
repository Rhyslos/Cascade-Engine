use super::*;

/// The ground at 0, as the tool finds it.
fn ground() -> Sheet {
    Sheet::new([3.0, 0.0, 7.0], [0.0, 1.0, 0.0], None)
}

/// The corners of the box `size` big at `place`, the least and the most of each.
fn room(place: &Place3, [w, h, d]: V3) -> [V3; 2] {
    let mut room = [[f32::MAX; 3], [f32::MIN; 3]];
    for n in 0..8 {
        let side = |bit: usize| if n >> bit & 1 == 0 { -0.5 } else { 0.5 };
        let at = place.point([w * side(0), h * (side(1) + 0.5), d * side(2)]);
        for k in 0..3 {
            room[0][k] = room[0][k].min(at[k]);
            room[1][k] = room[1][k].max(at[k]);
        }
    }
    room
}

fn near(a: [V3; 2], b: [V3; 2]) {
    let off = a
        .iter()
        .flatten()
        .zip(b.iter().flatten())
        .map(|(a, b)| (a - b).abs());
    assert!(off.fold(0.0, f32::max) < 1.0e-4, "{a:?}, not {b:?}");
}

#[test]
fn what_is_drawn_stands_where_it_was_drawn_on_the_ground_a_wall_and_a_ceiling() {
    let floor = [[1.0, 2.0], [4.0, 6.0]];
    let box_of = |sheet: &Sheet, high: [f32; 2], makes| {
        let (place, size) = stands(sheet, floor, high, makes);
        room(&place, size)
    };
    for makes in [
        Makes::Box,
        Makes::Room,
        Makes::Stairs,
        Makes::Ramp,
        Makes::Round,
    ] {
        let up = box_of(&ground(), [0.0, 2.0], makes);
        near(up, [[1.0, 0.0, 2.0], [4.0, 2.0, 6.0]]);
        let down = box_of(&ground(), [-1.0, 0.0], makes);
        near(down, [[1.0, -1.0, 2.0], [4.0, 0.0, 6.0]]);
        let ceiling = Sheet::new([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], None);
        near(
            box_of(&ceiling, [0.0, 2.0], makes),
            [[1.0, 3.0, 2.0], [4.0, 5.0, 6.0]],
        );
        // A wall to the left, whose out is to the right.
        let wall = Sheet::new([2.0, 0.0, 0.0], [1.0, 0.0, 0.0], None);
        let [low, high] = box_of(&wall, [0.0, 0.5], makes);
        assert!(
            (low[0] - 2.0).abs() < 1.0e-5 && (high[0] - 2.5).abs() < 1.0e-5,
            "{makes:?}"
        );
        assert!(
            (low[1] - 2.0).abs() < 1.0e-5 && (high[1] - 6.0).abs() < 1.0e-5,
            "{makes:?}"
        );
    }
}

#[test]
fn stairs_go_up_the_way_they_were_drawn() {
    for (to, way) in [
        ([1.0, 6.0], [0.0, 1.0]),
        ([1.0, -6.0], [0.0, -1.0]),
        ([6.0, 1.0], [1.0, 0.0]),
        ([-6.0, 1.0], [-1.0, 0.0]),
    ] {
        let (place, size) = stands(&ground(), [[0.0; 2], to], [0.0, 2.0], Makes::Stairs);
        let forward = place.turn.0[2];
        assert!((forward[0] - way[0]).abs() < 1.0e-5 && (forward[2] - way[1]).abs() < 1.0e-5);
        assert_eq!(size, [1.0, 2.0, 6.0]);
        // Never a mirror of itself.
        let [right, up, _] = place.turn.0;
        assert!(dot(cross(right, up), forward) > 0.999);
    }
}

fn editor() -> Editor {
    Editor::headless()
}

#[test]
fn a_box_is_drawn_a_door_cut_through_it_and_both_undone() {
    let mut editor = editor();
    editor.make_block3(&ground(), [[-3.0, 0.0], [3.0, 0.25]], 3.0);
    let id = editor.selection.ids()[0];
    let shape = |editor: &Editor| editor.world.in3d(id).unwrap().shape.clone().unwrap();
    assert_eq!(
        (shape(&editor).is, shape(&editor).size),
        (Is3::Box, [6.0, 3.0, 0.25])
    );

    editor.block_tool.cuts = true;
    let front = editor
        .world
        .met3([-1.0, 1.0, -5.0], [0.0, 0.0, 1.0], None)
        .unwrap();
    let sheet = Sheet::new(front.at, front.out, Some(front.id));
    let corner = |at: V3| sheet.on(at);
    let door = [corner([-1.5, 0.0, 0.0]), corner([-0.5, 2.0, 0.0])];
    let through = editor.reaching(&sheet, door, 0.0, 0.0);
    assert!((through + 0.26).abs() < 1.0e-3, "right through: {through}");
    editor.make_block3(&sheet, door, through);
    assert_eq!(shape(&editor).is, Is3::Block);
    assert!((shape(&editor).room() - 4.0).abs() < 1.0e-3);
    let ahead = |editor: &Editor, x: f32| {
        editor
            .world
            .met3([x, 1.0, -5.0], [0.0, 0.0, 1.0], None)
            .is_some()
    };
    assert!(!ahead(&editor, -1.0) && ahead(&editor, 1.0));
    editor.step(true);
    assert_eq!(shape(&editor).is, Is3::Box);
    editor.step(true);
    assert!(editor.world.in3d(id).is_none());

    // On nothing, cutting says what it's for.
    editor.make_block3(&ground(), door, -1.0);
    assert!(
        editor
            .message
            .as_ref()
            .unwrap()
            .starts_with("Cuts away is drawn on a block")
    );
}

#[test]
fn an_end_cut_off_moves_its_place_and_whats_under_it_stays() {
    let mut editor = editor();
    editor.make_block3(&ground(), [[0.0, 0.0], [4.0, 1.0]], 1.0);
    let id = editor.selection.ids()[0];
    let lamp = editor
        .world
        .spawn("Lamp", game::world::Transform::default());
    editor.world.get_mut(lamp).unwrap().in3d = Some(Box::new(In3d::at([0.0, 1.0, 0.0])));
    editor.world.set_parent(lamp, Some(id)).unwrap();
    let was = editor.world.place3(lamp).unwrap().at;
    editor.block_tool.cuts = true;
    let sheet = Sheet {
        whose: Some(id),
        ..Sheet::new([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], None)
    };
    editor.make_block3(&sheet, [[2.0, -1.0], [5.0, 2.0]], -1.01);
    assert_eq!(editor.world.place3(id).unwrap().at, [1.0, 0.0, 0.5]);
    let now = editor.world.place3(lamp).unwrap().at;
    assert!(
        (0..3).all(|n| (was[n] - now[n]).abs() < 1.0e-5),
        "{was:?} {now:?}"
    );
}

#[test]
fn a_door_in_a_room_goes_through_the_one_wall_only() {
    let mut editor = editor();
    editor.block_tool.makes = Makes::Room;
    editor.make_block3(&ground(), [[-3.0, -2.0], [3.0, 2.0]], 3.0);
    let id = editor.selection.ids()[0];
    let before = editor
        .world
        .in3d(id)
        .unwrap()
        .shape
        .as_ref()
        .unwrap()
        .room();
    let line = |from: V3, way: V3, editor: &Editor| editor.world.met3(from, way, None);
    let front = line([0.0, 1.0, -9.0], [0.0, 0.0, 1.0], &editor).unwrap();
    let sheet = Sheet::new(front.at, front.out, Some(id));
    let door = [[-0.5, 0.5, -2.0], [0.5, 2.5, -2.0]].map(|at| sheet.on(at));
    editor.block_tool.cuts = true;
    let through = editor.reaching(&sheet, door, 0.0, 0.0);
    assert!((through + 0.21).abs() < 2.0e-3, "{through}");
    editor.make_block3(&sheet, door, through);
    let after = editor
        .world
        .in3d(id)
        .unwrap()
        .shape
        .as_ref()
        .unwrap()
        .room();
    assert!((before - after - 0.4).abs() < 1.0e-3, "{before} {after}");
    let met = line([0.0, 1.0, -9.0], [0.0, 0.0, 1.0], &editor).unwrap();
    assert!(
        (met.at[2] - 1.8).abs() < 1.0e-3,
        "the wall across from it: {met:?}"
    );
}
