use super::*;
use crate::editor::Editor;
use game::in3d::{In3d, V3};
use game::world::Transform;

fn add(editor: &mut Editor, name: &str, at: V3, shape: Shape3) -> EntityId {
    let id = editor.world.spawn(name, Transform::default());
    editor.world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(shape),
        ..In3d::at(at)
    }));
    id
}

fn a_box(size: V3) -> Shape3 {
    Shape3 {
        size,
        ..Shape3::default()
    }
}

#[test]
fn two_boxes_are_joined_keep_what_they_wear_and_what_was_on_them() {
    let mut editor = Editor::headless();
    let (brick, wood) = ("0011223344556677", "8899aabbccddeeff");
    let mut one = a_box([4.0, 2.0, 1.0]);
    one.wear(brick);
    let mut other = a_box([1.0, 1.0, 1.0]);
    other.wear(wood);
    let wall = add(&mut editor, "Wall", [0.0; 3], one);
    let shelf = add(&mut editor, "Shelf", [2.5, 0.0, 0.0], other);
    let lamp = add(&mut editor, "Lamp", [2.5, 1.0, 0.0], a_box([0.1; 3]));
    editor.world.set_parent(lamp, Some(shelf)).unwrap();
    let was = editor.world.place3(lamp).unwrap().at;
    editor.commit("All");
    let count = editor.world.iter().count();
    editor.join_blocks3(wall, &[shelf]);
    assert!(editor.world.get(shelf).is_none());
    let shape = editor.world.in3d(wall).unwrap().shape.clone().unwrap();
    let block = shape.block().unwrap();
    assert!((block.holds() - 9.0).abs() < 1.0e-3);
    let top = (0..block.faces.len())
        .filter(|n| block.out(*n)[1] > 0.99)
        .map(|n| shape.worn(block.faces[n].wears).to_string());
    let mut top: Vec<String> = top.collect();
    top.sort();
    assert_eq!(top, [brick, wood]);
    assert_eq!(editor.world.get(lamp).unwrap().parent(), Some(wall));
    let now = editor.world.place3(lamp).unwrap().at;
    assert!(
        (0..3).all(|n| (now[n] - was[n]).abs() < 1.0e-5),
        "{was:?} {now:?}"
    );
    assert_eq!(editor.world.iter().count(), count - 1);
    editor.step(true);
    assert_eq!(editor.world.iter().count(), count);
}

#[test]
fn a_block_cut_in_two_is_taken_apart_where_it_stood() {
    let mut editor = Editor::headless();
    let id = add(&mut editor, "Wall", [5.0, 0.0, 0.0], a_box([6.0, 3.0, 0.2]));
    editor.commit("Wall");
    editor.selection.only(id);
    editor.take_apart3(id);
    assert!(
        editor
            .message
            .as_ref()
            .unwrap()
            .starts_with("It's all one piece")
    );
    let mut gap = Block::a_box([1.0, 9.0, 1.0]);
    gap.move_all([1.0, -1.0, 0.0]);
    let block = Block::a_box([6.0, 3.0, 0.2]).cut(&gap).unwrap();
    editor.be_block3(id, &block).unwrap();
    editor.take_apart3(id);
    let ids = editor.selection.ids().to_vec();
    assert_eq!(ids.len(), 2);
    let mut ends: Vec<[f32; 2]> = ids
        .iter()
        .map(|id| {
            let [low, high] = editor.world.box3(*id).unwrap();
            [low[0], high[0]]
        })
        .collect();
    ends.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let is = [[2.0, 5.5], [6.5, 8.0]];
    for (now, is) in ends.iter().zip(is) {
        assert!(
            (now[0] - is[0]).abs() < 1.0e-3 && (now[1] - is[1]).abs() < 1.0e-3,
            "{now:?}"
        );
    }
}
