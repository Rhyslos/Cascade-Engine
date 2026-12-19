use super::*;
use proptest::prelude::*;

fn grid(cell: [u32; 2], offset: [u32; 2], gap: [u32; 2]) -> Grid {
    Grid { cell, offset, gap }
}

fn rects(pieces: &[Piece]) -> Vec<[u32; 4]> {
    pieces.iter().map(Piece::rect).collect()
}

#[test]
fn a_grid_cuts_whole_cells_row_by_row_named_in_reading_order() {
    let pieces = grid_pieces([48, 32], &grid([16, 16], [0, 0], [0, 0]), "Knight", |_| {
        false
    });
    assert_eq!(pieces.len(), 6);
    assert_eq!(pieces[0].name, "Knight1");
    assert_eq!(pieces[5].name, "Knight6");
    assert_eq!(
        rects(&pieces)[..4],
        [
            [0, 0, 16, 16],
            [16, 0, 16, 16],
            [32, 0, 16, 16],
            [0, 16, 16, 16]
        ]
    );
}

#[test]
fn a_start_and_a_gap_move_the_cells_and_part_cells_are_left_out() {
    let pieces = grid_pieces([40, 20], &grid([16, 16], [2, 2], [4, 0]), "tree", |_| false);
    assert_eq!(rects(&pieces), vec![[2, 2, 16, 16], [22, 2, 16, 16]]);
    assert!(grid_pieces([10, 10], &grid([16, 16], [0, 0], [0, 0]), "x", |_| false).is_empty());
}

#[test]
fn skipped_cells_don_t_take_a_number() {
    let pieces = grid_pieces([48, 16], &grid([16, 16], [0, 0], [0, 0]), "K", |r| {
        r[0] == 16
    });
    assert_eq!(rects(&pieces), vec![[0, 0, 16, 16], [32, 0, 16, 16]]);
    assert_eq!(pieces[1].name, "K2");
}

#[test]
fn a_cell_of_no_size_cuts_nothing_and_too_many_stop_just_past_the_most() {
    assert!(grid_pieces([64, 64], &grid([0, 16], [0, 0], [0, 0]), "x", |_| false).is_empty());
    let many = grid_pieces([8192, 8192], &grid([1, 1], [0, 0], [0, 0]), "x", |_| false);
    assert_eq!(many.len(), MOST_PIECES + 1);
}

#[test]
fn the_first_grid_is_sixteen_pixels_where_it_fits_and_whole_otherwise() {
    assert_eq!(first_grid([64, 32]).cell, [16, 16]);
    assert_eq!(first_grid([20, 30]).cell, [20, 30]);
    assert_eq!(first_grid([0, 0]).cell, [1, 1]);
}

#[test]
fn a_cell_is_empty_only_when_every_pixel_is_see_through() {
    let mut picture = image::RgbaImage::new(4, 2);
    assert!(is_empty(&picture, [0, 0, 4, 2]));
    picture.put_pixel(3, 1, image::Rgba([0, 0, 0, 1]));
    assert!(is_empty(&picture, [0, 0, 2, 2]));
    assert!(!is_empty(&picture, [2, 0, 2, 2]));
    assert!(
        is_empty(&picture, [10, 10, 5, 5]),
        "outside the picture is empty"
    );
    assert!(!is_empty(&picture, [2, 0, u32::MAX, u32::MAX]));
}

proptest! {
    #[test]
    fn every_piece_lies_inside_the_picture_and_names_are_all_different(
        w in 0u32..300, h in 0u32..300,
        cw in 0u32..40, ch in 0u32..40,
        ox in 0u32..50, oy in 0u32..50,
        gx in 0u32..10, gy in 0u32..10,
    ) {
        let pieces = grid_pieces([w, h], &grid([cw, ch], [ox, oy], [gx, gy]), "p", |_| false);
        let mut names = std::collections::HashSet::new();
        for piece in &pieces {
            prop_assert!(piece.x + piece.w <= w && piece.y + piece.h <= h);
            prop_assert!(names.insert(piece.name.clone()));
        }
    }
}

#[test]
fn a_box_drawn_either_way_covers_both_corner_pixels() {
    assert_eq!(box_between([2, 3], [5, 7]), [2, 3, 4, 5]);
    assert_eq!(box_between([5, 7], [2, 3]), [2, 3, 4, 5]);
    assert_eq!(
        box_between([4, 4], [4, 4]),
        [4, 4, 1, 1],
        "a click is one pixel"
    );
}

#[test]
fn a_new_box_takes_the_next_name_not_taken() {
    let piece = |name: &str| Piece {
        name: name.to_string(),
        x: 0,
        y: 0,
        w: 1,
        h: 1,
    };
    assert_eq!(next_name(&[], "Hero"), "Hero1");
    assert_eq!(
        next_name(&[piece("Hero1"), piece("Hero2")], "Hero"),
        "Hero3"
    );
    // After one was removed, the names left stay theirs.
    assert_eq!(next_name(&[piece("Hero2")], "Hero"), "Hero3");
    assert_eq!(next_name(&[piece("Hero3")], "Hero"), "Hero2");
}

#[test]
fn the_board_s_points_become_the_picture_s_pixels_kept_inside_it() {
    let shown = Rect::from_min_size(egui::pos2(100.0, 50.0), vec2(64.0, 32.0));
    let last = [15, 7];
    assert_eq!(
        pixel_at(shown, 4.0, last, egui::pos2(100.0, 50.0), false),
        [0, 0]
    );
    assert_eq!(
        pixel_at(shown, 4.0, last, egui::pos2(111.0, 57.0), false),
        [2, 1]
    );
    assert_eq!(
        pixel_at(shown, 4.0, last, egui::pos2(0.0, 0.0), false),
        [0, 0]
    );
    assert_eq!(
        pixel_at(shown, 4.0, last, egui::pos2(900.0, 900.0), false),
        [15, 7]
    );
}

#[test]
fn a_box_moves_whole_inside_the_picture_or_by_an_edge() {
    let before = [10, 10, 20, 10];
    // Whole, and kept inside a 64 by 32 picture.
    assert_eq!(
        box_moved(before, [0, 0], [5, -3], [64, 32]),
        [15, 7, 20, 10]
    );
    assert_eq!(
        box_moved(before, [0, 0], [500, -50], [64, 32]),
        [44, 0, 20, 10]
    );
    // By its right edge: only the width.
    assert_eq!(
        box_moved(before, [1, 0], [6, 9], [64, 32]),
        [10, 10, 26, 10]
    );
    // By its top-left corner, never past the far edges.
    assert_eq!(
        box_moved(before, [-1, -1], [4, 2], [64, 32]),
        [14, 12, 16, 8]
    );
    assert_eq!(
        box_moved(before, [-1, 0], [100, 0], [64, 32]),
        [29, 10, 1, 10]
    );
    // By its bottom edge, not out of the picture.
    assert_eq!(
        box_moved(before, [0, 1], [0, 100], [64, 32]),
        [10, 10, 20, 22]
    );
}

#[test]
fn an_edge_or_corner_is_held_within_reach_of_it() {
    let rect = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(100.0, 50.0));
    assert_eq!(edges_at(rect, egui::pos2(100.0, 25.0)), Some([1, 0]));
    assert_eq!(edges_at(rect, egui::pos2(2.0, 48.0)), Some([-1, 1]));
    assert_eq!(
        edges_at(rect, egui::pos2(50.0, 25.0)),
        None,
        "the middle moves"
    );
    assert_eq!(edges_at(rect, egui::pos2(200.0, 25.0)), None);
}

#[test]
fn the_grid_s_start_and_lines_are_held_and_dragged() {
    let g = grid([16, 16], [4, 4], [0, 0]);
    let size = [64, 64];
    assert_eq!(
        grid_hold_at(&g, size, [5.0, 3.0], 2.0),
        Some(GridHold::Start)
    );
    // The line at x = 20, the end of the first cell, beside it.
    let hold = grid_hold_at(&g, size, [21.0, 10.0], 2.0).unwrap();
    assert!(matches!(hold, GridHold::Line { way: 0, .. }));
    // Dragged to 28: cells 24 wide.
    assert_eq!(grid_dragged(g, hold, [28.0, 10.0]).cell, [24, 16]);
    // A line further on sizes every cell before it.
    let third = GridHold::Line {
        way: 1,
        line: Line::Start(3),
    };
    assert_eq!(grid_dragged(g, third, [0.0, 64.0]).cell, [16, 20]);
    // With a gap, a cell's far edge.
    let gapped = grid([16, 16], [0, 0], [2, 2]);
    let end = GridHold::Line {
        way: 0,
        line: Line::End(1),
    };
    assert_eq!(grid_dragged(gapped, end, [40.0, 0.0]).cell, [19, 16]);
    // The first line or the start point moves the start.
    let first = GridHold::Line {
        way: 0,
        line: Line::Start(0),
    };
    assert_eq!(grid_dragged(g, first, [9.4, 0.0]).offset, [9, 4]);
    assert_eq!(grid_dragged(g, GridHold::Start, [-3.0, 7.6]).offset, [0, 8]);
    // Never a cell under a pixel.
    assert_eq!(grid_dragged(g, hold, [-50.0, 0.0]).cell[0], 1);
    // Far from everything: nothing held.
    assert_eq!(grid_hold_at(&g, size, [12.0, 12.0], 2.0), None);
}

#[test]
fn renames_are_the_names_that_changed_for_the_same_box() {
    let piece = |name: &str, x: u32| Piece {
        name: name.to_string(),
        x,
        y: 0,
        w: 16,
        h: 16,
    };
    let before = [
        piece("knight 1", 0),
        piece("knight 2", 16),
        piece("Gone", 32),
    ];
    let after = [piece("Knight1", 0), piece("knight 2", 16)];
    let renames = renames_between(&before, &after);
    assert_eq!(renames.len(), 1);
    assert_eq!(renames["knight 1"], "Knight1");
}

/// A picture `w` by `h`, every pixel seen, ready to cut by a 16 px grid.
fn cutting(w: u32, h: u32) -> Cutting {
    let picture = image::RgbaImage::from_pixel(w, h, image::Rgba([9, 9, 9, 255]));
    let texture = egui::Context::default().load_texture(
        "test",
        egui::ColorImage::filled([1, 1], egui::Color32::WHITE),
        egui::TextureOptions::NEAREST,
    );
    Cutting::new("knight", picture, texture, "Knight".into())
}

#[test]
fn cells_join_into_one_piece_and_taken_away_cells_stay_out() {
    let mut c = cutting(64, 32);
    assert_eq!(pieces_of(&c).len(), 8);
    // Two cells side by side joined: one piece round both, the cells gone.
    c.marked = [[0, 0, 16, 16], [16, 0, 16, 16]].into_iter().collect();
    join_marked(&mut c);
    let pieces = pieces_of(&c);
    assert_eq!(pieces.len(), 7);
    assert!(pieces.iter().any(|p| p.rect() == [0, 0, 32, 16]));
    assert!(!pieces.iter().any(|p| p.rect() == [0, 0, 16, 16]));
    // A cell taken away stays out; the joined piece taken away gives its
    // cells back.
    c.marked = [[48, 16, 16, 16]].into_iter().collect();
    take_marked(&mut c);
    assert_eq!(pieces_of(&c).len(), 6);
    c.marked = [[0, 0, 32, 16]].into_iter().collect();
    take_marked(&mut c);
    assert_eq!(pieces_of(&c).len(), 7, "both cells back, one still taken");
    // Names stay unique.
    let names: std::collections::BTreeSet<String> =
        pieces_of(&c).into_iter().map(|p| p.name).collect();
    assert_eq!(names.len(), 7);
}

#[test]
fn pieces_border_when_they_share_an_edge_within_the_grid_s_gap() {
    assert!(all_bordering(&[[0, 0, 16, 16], [16, 0, 16, 16]], 0));
    assert!(
        !all_bordering(&[[0, 0, 16, 16], [32, 0, 16, 16]], 0),
        "a gap"
    );
    assert!(
        !all_bordering(&[[0, 0, 16, 16], [16, 16, 16, 16]], 0),
        "a corner only"
    );
    assert!(
        all_bordering(&[[0, 0, 16, 16], [18, 0, 16, 16]], 2),
        "the grid's gap"
    );
    assert_eq!(
        box_round(&[[0, 0, 16, 16], [32, 16, 16, 16]]),
        Some([0, 0, 48, 32])
    );
}

#[test]
fn only_the_first_cell_s_edges_hold_the_grid() {
    let g = grid([16, 16], [0, 0], [0, 0]);
    assert!(
        grid_hold_at(&g, [256, 256], [16.0, 8.0], 1.0).is_some(),
        "its right edge"
    );
    assert!(
        grid_hold_at(&g, [256, 256], [16.0, 100.0], 1.0).is_none(),
        "the line further down"
    );
    assert!(
        grid_hold_at(&g, [256, 256], [64.0, 8.0], 1.0).is_none(),
        "another cell's edge"
    );
    assert!(
        grid_hold_at(&g, [256, 256], [0.0, 0.0], 1.0).is_some(),
        "the start point"
    );
}

#[test]
fn a_big_sheet_s_empty_cells_are_found_once_not_every_frame() {
    let c = cutting(2048, 1024);
    let first = std::time::Instant::now();
    let _ = pieces_of(&c);
    let once = first.elapsed();
    let again = std::time::Instant::now();
    for _ in 0..20 {
        let _ = pieces_of(&c);
    }
    assert!(
        again.elapsed() < once * 20,
        "twenty more took {:?}, the first {once:?}",
        again.elapsed()
    );
}

#[test]
fn contrast_shows_the_chosen_colour_and_unticked_the_dark_grey_again() {
    let mut cut = cutting(16, 16);
    assert_eq!(backdrop_of(&cut), crate::ui::theme::colour::VIEWPORT);
    cut.contrast = true;
    assert_eq!(backdrop_of(&cut), egui::Color32::from_rgb(204, 204, 204));
    cut.backdrop = [1.0, 0.0, 1.0, 1.0];
    assert_eq!(backdrop_of(&cut), egui::Color32::from_rgb(255, 0, 255));
    // Unticked: the dark grey, the colour kept for next time.
    cut.contrast = false;
    assert_eq!(backdrop_of(&cut), crate::ui::theme::colour::VIEWPORT);
    assert_eq!(cut.backdrop, [1.0, 0.0, 1.0, 1.0]);
}

#[test]
fn split_turns_a_joined_piece_back_into_the_cells_it_covers() {
    let mut c = cutting(64, 32);
    c.grid = grid([16, 16], [0, 0], [0, 0]);
    c.marked = [[0, 0, 16, 16], [16, 0, 16, 16], [0, 16, 16, 16]]
        .into_iter()
        .collect();
    join_marked(&mut c);
    assert_eq!(
        pieces_of(&c).len(),
        5,
        "the box round the three covers four cells"
    );
    // A cell taken away before joining comes back too.
    c.removed.insert([16, 16, 16, 16]);
    c.marked = std::iter::once([0, 0, 32, 32]).collect();
    split_marked(&mut c);
    assert!(c.extra.is_empty());
    assert_eq!(pieces_of(&c).len(), 8, "every cell a piece again");
    assert_eq!(c.marked.len(), 4, "the cells it covered are marked");
    // A grid cell is one already: splitting it changes nothing.
    let before = pieces_of(&c);
    c.marked = std::iter::once([48, 0, 16, 16]).collect();
    split_marked(&mut c);
    assert_eq!(pieces_of(&c), before);
}

#[test]
fn split_cuts_a_piece_drawn_off_the_grid_into_the_cells_under_it() {
    let mut c = cutting(64, 32);
    c.grid = grid([16, 16], [0, 0], [0, 0]);
    c.removed = c.grid_cells().iter().map(Piece::rect).collect();
    c.extra.push(Piece {
        name: "House".into(),
        x: 10,
        y: 4,
        w: 20,
        h: 8,
    });
    c.marked = std::iter::once([10, 4, 20, 8]).collect();
    split_marked(&mut c);
    let rects: Vec<[u32; 4]> = pieces_of(&c).iter().map(Piece::rect).collect();
    assert_eq!(rects, vec![[0, 0, 16, 16], [16, 0, 16, 16]]);
}
