use super::*;
use game::world::{Transform, World};

/// An editor with a tree in it picked, and the brush in hand.
fn brush_in_hand() -> (Editor, EntityId) {
    let mut editor = Editor::headless();
    editor.world = World::default();
    let forest = editor.world.spawn("Forest", Transform::at([10.0, 0.0]));
    let tree = editor
        .world
        .spawn_child(forest, "Tree", Transform::at([0.0, 0.0]));
    editor.commit("Start");
    editor.selection.only(tree);
    editor.take_up_scatter();
    (editor, forest)
}

/// Where `forest`'s trees are in the world, the first left out.
fn dropped(editor: &Editor, forest: EntityId) -> Vec<Transform> {
    let trees = editor.world.get(forest).unwrap().children()[1..].iter();
    trees
        .filter_map(|id| editor.world.world_transform(*id))
        .collect()
}

#[test]
fn a_stroke_drops_copies_apart_in_one_step_and_going_over_it_adds_none() {
    let (mut editor, forest) = brush_in_hand();
    editor.scatter_to([0.0, 5.0]);
    editor.scatter_to([6.0, 5.0]);
    editor.end_scatter_stroke();
    let trees = dropped(&editor, forest);
    assert_eq!(trees.len(), 7, "one a unit, both ends: {trees:?}");
    for (n, tree) in trees.iter().enumerate() {
        assert_eq!(tree.position, [n as f32, 5.0], "beside its tree");
        assert!((0.9..=1.1).contains(&tree.scale), "{}", tree.scale);
        assert!(tree.rotation.abs() <= 5.0_f32.to_radians() + 1e-4);
    }
    let first = trees[0].scale;
    assert!(trees.iter().any(|t| t.scale != first), "each its own size");
    editor.scatter_to([6.0, 5.0]);
    editor.scatter_to([0.0, 5.0]);
    editor.end_scatter_stroke();
    assert_eq!(dropped(&editor, forest).len(), 7, "no room left there");
    editor.step(true);
    assert_eq!(dropped(&editor, forest).len(), 0, "one step");
    editor.scatter_to([3.0, 5.0]);
    assert_eq!(dropped(&editor, forest).len(), 1, "room again");
}

#[test]
fn picking_something_else_puts_the_brush_down() {
    let (mut editor, forest) = brush_in_hand();
    assert!(editor.scatter_in_hand());
    editor.selection.only(forest);
    assert!(!editor.scatter_in_hand());
    assert!(editor.scattering.brush.is_none());
}

#[test]
fn a_fast_drag_leaves_no_gaps() {
    let places = along([0.0, 0.0], [3.0, 4.0], 1.0);
    assert_eq!(places.len(), 5);
    assert_eq!(places[4], [3.0, 4.0]);
    assert_eq!(along([1.0, 1.0], [1.0, 1.0], 1.0), [[1.0, 1.0]]);
}
