use super::*;
use game::world::{Transform, World};

/// A box `size` across, its left at `x`, its foot at `y`.
fn at(x: f32, y: f32, size: f32) -> Area {
    [[x, y], [x + size, y + size]]
}

#[test]
fn edges_and_middles_line_up_with_the_box_round_them_all() {
    let boxes = [at(0.0, 0.0, 1.0), at(3.0, 2.0, 2.0), at(9.0, 5.0, 1.0)];
    assert_eq!(moves(Align::Left, &boxes), [0.0, -3.0, -9.0]);
    assert_eq!(moves(Align::Right, &boxes), [9.0, 5.0, 0.0]);
    assert_eq!(moves(Align::Centre, &boxes), [4.5, 1.0, -4.5]);
    assert_eq!(moves(Align::Bottom, &boxes), [0.0, -2.0, -5.0]);
    assert_eq!(moves(Align::Top, &boxes), [5.0, 2.0, 0.0]);
}

#[test]
fn spreading_keeps_the_ends_and_evens_the_gaps_whatever_the_sizes() {
    // Given out of order: 0..1, 9..10 and one two wide between.
    let boxes = [at(9.0, 0.0, 1.0), at(1.0, 0.0, 2.0), at(0.0, 0.0, 1.0)];
    // Six of the ten units are empty: three each side of the wide one.
    assert_eq!(moves(Align::SpreadAcross, &boxes), [0.0, 3.0, 0.0]);
    // Two have no gap to even.
    assert_eq!(moves(Align::SpreadAcross, &boxes[..2]), [0.0, 0.0]);
}

#[test]
fn what_s_picked_is_aligned_in_one_step_children_going_with_their_parent() {
    let mut editor = Editor::headless();
    editor.world = World::default();
    let a = editor.world.spawn("A", Transform::at([0.0, 0.0]));
    let b = editor.world.spawn("B", Transform::at([4.0, 3.0]));
    let hat = editor
        .world
        .spawn_child(b, "Hat", Transform::at([0.0, 1.0]));
    editor.commit("Start");
    // One thing picked: nothing to line up with.
    editor.selection.set(vec![b]);
    editor.align(Align::Bottom);
    assert_eq!(editor.world.local(b).unwrap().position, [4.0, 3.0]);
    editor.selection.set(vec![a, b, hat]);
    editor.align(Align::Bottom);
    assert_eq!(editor.world.local(a).unwrap().position, [0.0, 0.0]);
    assert_eq!(editor.world.local(b).unwrap().position, [4.0, 0.0]);
    assert_eq!(editor.world.local(hat).unwrap().position, [0.0, 1.0]);
    editor.step(true);
    assert_eq!(editor.world.local(b).unwrap().position, [4.0, 3.0]);
}
