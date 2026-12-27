use super::*;

#[test]
fn moves_land_on_whole_pixels_the_grid_or_anywhere() {
    let mut snapping = Snapping::default();
    assert_eq!(
        snapping.step(16.0),
        Some(1.0 / 16.0),
        "whole pixels at first"
    );
    snapping.snap = Snap::Grid;
    snapping.grid = 32;
    assert_eq!(snapping.step(16.0), Some(2.0), "a 32 px cell is two units");
    snapping.snap = Snap::Off;
    assert_eq!(snapping.step(16.0), None);
    snapping.snap = Snap::Grid;
    snapping.grid = 0;
    assert_eq!(
        snapping.step(16.0),
        Some(1.0 / 16.0),
        "never a cell of nothing"
    );
    assert!(snapping.step(0.0).is_some_and(f32::is_finite));
}

#[test]
fn a_locked_axis_keeps_its_place() {
    let mut snapping = Snapping::default();
    assert_eq!(snapping.locked([3.0, 4.0]), [3.0, 4.0]);
    snapping.lock = [true, false];
    assert_eq!(snapping.locked([3.0, 4.0]), [0.0, 4.0]);
    snapping.lock = [true, true];
    assert_eq!(snapping.locked([3.0, 4.0]), [0.0, 0.0]);
}

#[test]
fn every_snap_has_its_own_name() {
    let names: Vec<_> = Snap::ALL.iter().map(|s| s.name()).collect();
    assert_eq!(names, ["Off", "Whole pixels", "Grid"]);
}

#[test]
fn a_new_project_s_grid_is_shown_with_a_stronger_line_every_four_cells() {
    let snapping = Snapping::default();
    assert!(snapping.show_grid);
    assert_eq!(snapping.grid, 16);
    assert_eq!(snapping.strong_every, 4);
    assert_eq!(snapping.snap, Snap::Pixels);
}

#[test]
fn the_grid_is_kept_in_the_project_file_and_read_back_as_it_was() {
    let snapping = Snapping {
        grid: 32,
        strong_every: 8,
        show_grid: false,
        snap: Snap::Grid,
        lock: [true, false],
        in_3d: Grid3::default(),
    };
    let back = Snapping::from_kept(&snapping.kept());
    assert_eq!(back.grid, 32);
    assert_eq!(back.strong_every, 8);
    assert!(!back.show_grid);
    assert_eq!(back.snap, Snap::Grid);
    assert_eq!(back.lock, [false, false], "a lock isn't kept");
    // Read from a project file with nothing on the grid: as a new one.
    assert_eq!(
        Snapping::from_kept(&crate::project::ViewGrid::default()),
        Snapping::default()
    );
    // A cell of nothing is read as the smallest.
    let tiny = crate::project::ViewGrid {
        cell: 0,
        ..crate::project::ViewGrid::default()
    };
    assert_eq!(Snapping::from_kept(&tiny).grid, 1);
}

#[test]
fn the_origin_s_lines_are_axes_and_every_few_cells_a_line_is_stronger() {
    assert_eq!(grid_line(0, 4), GridLine::Axis);
    assert_eq!(grid_line(4, 4), GridLine::Strong);
    assert_eq!(grid_line(-8, 4), GridLine::Strong);
    assert_eq!(grid_line(3, 4), GridLine::Faint);
    assert_eq!(grid_line(-1, 4), GridLine::Faint);
    // None stronger with 0 or 1.
    assert_eq!(grid_line(4, 0), GridLine::Faint);
    assert_eq!(grid_line(4, 1), GridLine::Faint);
}
