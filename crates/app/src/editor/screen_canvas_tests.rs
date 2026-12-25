//! Tests of what a drag on a screen's canvas lands on.

use super::*;

fn lines(across: &[f32], down: &[f32]) -> SnapLines {
    SnapLines([across.to_vec(), down.to_vec()])
}

#[test]
fn a_drag_lands_on_the_nearest_line_each_way_on_its_own() {
    let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(20.0, 10.0));
    let near = lines(&[33.0, 60.0], &[100.0]);
    // Its right edge, 3 from the line, moved 2: a pixel more reaches it.
    let (by, found) = snapped(rect, vec2(2.0, 5.0), None, &near, 4.0);
    assert_eq!(by, vec2(3.0, 5.0));
    assert_eq!(found, [Some(33.0), None]);
    // Too far from anything: left as it is.
    let (by, found) = snapped(rect, vec2(17.5, 5.0), None, &near, 4.0);
    assert_eq!((by, found), (vec2(17.5, 5.0), [None, None]));
}

#[test]
fn a_side_dragged_lands_by_that_side_alone() {
    let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(20.0, 10.0));
    // The left edge would land at once, but it's the right one held.
    let near = lines(&[11.0, 36.0], &[21.0]);
    let (by, found) = snapped(rect, vec2(4.0, 1.0), Some([1, 0]), &near, 4.0);
    assert_eq!(by, vec2(6.0, 1.0));
    assert_eq!(found, [Some(36.0), None]);
}
