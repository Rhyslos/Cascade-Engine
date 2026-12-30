use super::*;
use crate::editor::block_tool3d::Sheet;
use game::in3d::Is3;

/// Clicks the corners of `line`, and says how high after the first wall.
fn draw(editor: &mut Editor, line: &[[f32; 2]], closed: bool) -> EntityId {
    for (n, at) in line.iter().enumerate() {
        if n == 0 {
            editor.block_tool.new_walls.drawn = Some(Drawn {
                sheet: Sheet::new([0.0; 3], [0.0, 1.0, 0.0], None),
                line: vec![*at],
                rises: None,
                made: Vec::new(),
                id: None,
            });
            continue;
        }
        let drawn = editor.block_tool.new_walls.drawn.as_mut().unwrap();
        drawn.line.push(*at);
        assert!(editor.make_walls3(false), "{:?}", editor.message);
    }
    if closed {
        assert!(editor.make_walls3(true), "{:?}", editor.message);
        editor.block_tool.new_walls.stop();
    }
    editor.selection.ids()[0]
}

fn editor() -> Editor {
    let mut editor = Editor::headless();
    editor.block_tool.walls = 0.5;
    editor.block_tool.new_walls.high = 2.0;
    editor
}

fn holds(editor: &Editor, id: EntityId) -> f64 {
    let shape = editor.world.in3d(id).unwrap().shape.as_ref().unwrap();
    shape.block().unwrap().holds()
}

#[test]
fn corners_land_on_the_grid_and_on_whole_turns() {
    let near = |a: [f32; 2], b: [f32; 2]| {
        assert!(
            (a[0] - b[0]).abs() < 1.0e-3 && (a[1] - b[1]).abs() < 1.0e-3,
            "{a:?}, not {b:?}"
        );
    };
    near(lands(&[], [1.1, 2.4], 0.5, 15.0), [1.0, 2.5]);
    near(lands(&[[1.0, 1.0]], [4.1, 1.2], 0.5, 15.0), [4.0, 1.0]);
    // Slanted halfway it stays on the grid's corners.
    near(lands(&[[1.0, 1.0]], [3.2, 2.9], 0.5, 15.0), [3.0, 3.0]);
    // On any other turn, as long as so many steps.
    let at = lands(&[[0.0; 2]], [2.0, 1.1], 0.5, 15.0);
    near(at, [2.5 * 0.866_03, 1.25]);
    // Any angle, and then off the grid too.
    near(lands(&[[1.0, 1.0]], [3.2, 1.4], 0.5, 0.0), [3.0, 1.5]);
    near(lands(&[[1.0, 1.0]], [3.2, 1.4], 0.0, 0.0), [3.2, 1.4]);
}

#[test]
fn walls_are_one_block_and_each_is_undone_by_itself() {
    let mut editor = editor();
    let id = draw(&mut editor, &[[0.0, 0.0], [0.0, 4.0], [3.0, 4.0]], false);
    assert!((holds(&editor, id) - 7.0).abs() < 1.0e-3);
    let all = |editor: &Editor| editor.world.iter().count();
    let count = all(&editor);
    let place = editor.world.place3(id).unwrap();
    assert_eq!(place.at, [1.375, 0.0, 2.125]);
    // It's solid where it was clicked.
    let down = |editor: &Editor, x: f32, z: f32| {
        let met = editor.world.met3([x, 9.0, z], [0.0, -1.0, 0.0], None);
        met.is_some_and(|met| (met.at[1] - 2.0).abs() < 1.0e-3)
    };
    assert!(down(&editor, 0.0, 1.0) && down(&editor, 0.2, 4.2) && down(&editor, 2.9, 4.0));

    // The last one undone, the next goes on from the corner before.
    editor.step(true);
    editor.follow_walls3();
    let line = |editor: &Editor| {
        editor
            .block_tool
            .new_walls
            .drawn
            .as_ref()
            .unwrap()
            .line
            .len()
    };
    assert_eq!(line(&editor), 2);
    assert!((holds(&editor, id) - 4.0).abs() < 1.0e-3);
    let drawn = editor.block_tool.new_walls.drawn.as_mut().unwrap();
    drawn.line.push([-2.0, 4.0]);
    assert!(editor.make_walls3(false));
    assert!(down(&editor, -1.5, 4.0) && !down(&editor, 2.0, 4.0));
    assert_eq!(all(&editor), count);

    // With the first undone too, there are none being drawn.
    editor.step(true);
    editor.step(true);
    editor.follow_walls3();
    assert!(!editor.block_tool.new_walls.is_drawing());
}

#[test]
fn a_ring_is_closed_and_its_corners_are_of_something_else() {
    let mut editor = editor();
    let (wall, post) = ("0011223344556677", "8899aabbccddeeff");
    editor.block_tool.material = wall.into();
    editor.block_tool.new_walls.corner_of = post.into();
    let id = draw(
        &mut editor,
        &[[0.0, 0.0], [6.0, 0.0], [6.0, 5.0], [0.0, 5.0]],
        true,
    );
    let shape = editor.world.in3d(id).unwrap().shape.clone().unwrap();
    assert_eq!((shape.is, shape.size), (Is3::Block, [6.5, 2.0, 5.5]));
    let block = shape.block().unwrap();
    assert!((block.holds() - 22.0).abs() < 1.0e-3);
    let posts = block.faces.iter().filter(|face| face.wears > 0).count();
    assert_eq!(posts, 4 * 4);
    assert_eq!((shape.worn(0), shape.worn(1)), (wall, post));
    assert!(!editor.block_tool.new_walls.is_drawing());
}

#[test]
fn a_wall_that_can_t_be_is_said_and_leaves_the_others() {
    let mut editor = editor();
    let id = draw(&mut editor, &[[0.0, 0.0], [0.0, 4.0], [3.0, 4.0]], false);
    let was = holds(&editor, id);
    let drawn = editor.block_tool.new_walls.drawn.as_mut().unwrap();
    drawn.line.extend([[3.0, 2.0], [-3.0, 2.0]]);
    assert!(!editor.make_walls3(false));
    let said = editor.message.clone().unwrap();
    assert!(
        said.starts_with("Those walls run into each other"),
        "{said}"
    );
    assert_eq!(holds(&editor, id), was);
}
