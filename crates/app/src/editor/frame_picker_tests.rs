use super::*;
use crate::ui::test_window::{Window, click};

/// Pieces on a grid of frames 10 wide and high, named `f1` and on.
fn sheet(columns: u32, rows: u32) -> Vec<Piece> {
    grid_pieces(
        [columns * 10, rows * 10],
        &Grid {
            cell: [10, 10],
            offset: [0, 0],
            gap: [0, 0],
        },
        "f",
        |_| false,
    )
}

fn all(picker: &mut Picker, pieces: &[Piece]) {
    picker.picks = pieces.iter().map(Piece::rect).collect();
}

#[test]
fn eight_rows_are_eight_directions_clockwise_from_down() {
    let pieces = sheet(3, 8);
    let mut picker = Picker::new(None);
    all(&mut picker, &pieces);
    let mut clip = Clip::new("Walk", Vec::new());
    picker.add_to(&mut clip, Facing::Right, &pieces, false);
    assert_eq!(clip.ways, Ways::Eight);
    for (row, facing) in [
        (0, Facing::Down),
        (1, Facing::DownLeft),
        (2, Facing::Left),
        (4, Facing::Up),
        (6, Facing::Right),
        (7, Facing::DownRight),
    ] {
        let first = format!("f{}", row * 3 + 1);
        assert_eq!(clip.own_frames(facing).len(), 3);
        assert_eq!(clip.own_frames(facing)[0], first, "{facing:?}");
    }
    assert!(!clip.mirrors, "nothing is mirrored unless it's asked for");
    // The other way round.
    picker.clockwise = false;
    let mut other = Clip::new("Walk", Vec::new());
    picker.add_to(&mut other, Facing::Right, &pieces, false);
    assert_eq!(other.own_frames(Facing::DownRight)[0], "f4");
}

#[test]
fn four_rows_are_four_ways_and_one_row_is_the_way_shown() {
    let pieces = sheet(2, 4);
    let mut picker = Picker::new(None);
    all(&mut picker, &pieces);
    let mut clip = Clip::new("Walk", Vec::new());
    picker.add_to(&mut clip, Facing::Right, &pieces, false);
    assert_eq!(clip.ways, Ways::Four);
    assert_eq!(clip.own_frames(Facing::Left), ["f3", "f4"]);
    picker.picks.truncate(2);
    picker.add_to(&mut clip, Facing::Up, &pieces, false);
    assert_eq!(clip.own_frames(Facing::Up), ["f5", "f6", "f1", "f2"]);
    picker.add_to(&mut clip, Facing::Up, &pieces, true);
    assert_eq!(clip.own_frames(Facing::Up), ["f1", "f2"]);
    assert_eq!(clip.own_frames(Facing::Left), ["f3", "f4"], "left alone");
    // Rows that aren't directions play one after another.
    picker.by_rows = false;
    all(&mut picker, &pieces);
    let mut long = Clip::new("Long", Vec::new());
    picker.add_to(&mut long, Facing::Right, &pieces, false);
    assert_eq!(
        (long.ways, long.own_frames(Facing::Right).len()),
        (Ways::One, 8)
    );
}

#[test]
fn a_row_given_a_direction_swaps_with_the_row_that_had_it() {
    let mut picker = Picker::new(None);
    let rows = [0, 1, 2, 3];
    picker.give(1, Facing::Right, &rows, false);
    let facings: Vec<_> = picker.facings(&rows, false).1;
    assert_eq!(
        facings,
        [
            (0, Some(Facing::Down)),
            (1, Some(Facing::Right)),
            (2, Some(Facing::Up)),
            (3, Some(Facing::Left)),
        ]
    );
}

#[test]
fn a_row_left_out_given_a_direction_leaves_the_other_out() {
    let mut picker = Picker::new(None);
    let rows: Vec<usize> = (0..9).collect();
    picker.give(8, Facing::Down, &rows, false);
    let facings = picker.facings(&rows, false).1;
    let down = |f: &&(usize, Option<Facing>)| f.1 == Some(Facing::Down);
    assert_eq!(facings.iter().filter(down).count(), 1);
    assert_eq!(facings[8].1, Some(Facing::Down));
    assert_eq!(facings[0].1, None);
}

#[test]
fn mirrored_five_rows_are_the_ways_not_left_and_a_ninth_row_is_left_out() {
    let (ways, order) = ways_for(5, Facing::Down, false, true);
    assert_eq!(ways, Ways::Eight);
    assert_eq!(
        order,
        [
            Facing::Down,
            Facing::DownRight,
            Facing::Right,
            Facing::UpRight,
            Facing::Up
        ]
    );
    let picker = Picker::new(None);
    let rows: Vec<usize> = (0..9).collect();
    assert_eq!(picker.facings(&rows, false).1[8], (8, None));
}

#[test]
fn pieces_drawn_by_hand_lie_in_rows_by_their_middles() {
    let piece = |name: &str, x, y, h| Piece {
        name: name.into(),
        x,
        y,
        w: 8,
        h,
    };
    let pieces = [
        piece("c", 20, 22, 10),
        piece("b", 12, 3, 9),
        piece("a", 0, 0, 14),
        piece("d", 2, 20, 12),
    ];
    let names: Vec<Vec<&str>> = rows_of(&pieces)
        .iter()
        .map(|row| row.iter().map(|&n| pieces[n].name.as_str()).collect())
        .collect();
    assert_eq!(names, [vec!["a", "b"], vec!["d", "c"]]);
}

#[test]
fn a_picture_is_cut_by_columns_and_rows_without_its_empty_frames() {
    let mut picture = image::RgbaImage::from_pixel(60, 20, image::Rgba([9, 9, 9, 255]));
    for x in 50..60 {
        for y in 10..20 {
            picture.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
        }
    }
    let mut cut = Cut::new(picture, "Hero".into());
    assert_eq!(
        (cut.columns, cut.rows),
        (3, 1),
        "square frames to begin with"
    );
    (cut.columns, cut.rows) = (6, 2);
    assert_eq!(cut.pieces().len(), 11);
    assert_eq!(cut.pieces()[0].name, "Hero1");
    assert!(cut.trouble().is_none());
    // Frames with a gap between them say how many there are.
    let gaps = image::RgbaImage::from_fn(60, 40, |x, y| {
        let drawn = x % 10 > 1 && y % 20 > 1;
        image::Rgba([9, 9, 9, if drawn { 255 } else { 0 }])
    });
    let gaps = Cut::new(gaps, "Hero".into());
    assert_eq!((gaps.columns, gaps.rows), (6, 2));
    cut.columns = 7;
    assert!(cut.trouble().unwrap().contains("7 columns"));
}

#[test]
fn frames_are_picked_by_clicks_and_drags_and_let_go_the_same_way() {
    let pieces = sheet(4, 3);
    let mut window = Window::new();
    let mut state = Picker::new(None);
    let mut clip = Clip::new("Walk", Vec::new());
    let mut asked = None;
    let areas = (
        Rect::from_min_size(pos2(0.0, 0.0), vec2(560.0, 560.0)),
        Rect::from_min_size(pos2(560.0, 0.0), vec2(300.0, 560.0)),
    );
    let draw = |state: &mut Picker, asked: &mut Option<Asked>, clip: &mut Clip, ui: &mut Ui| {
        let what = picker(ui, areas, state, clip, Facing::Right, &pieces, None);
        *asked = asked.or(what);
    };
    window.frame(vec![], |ui| draw(&mut state, &mut asked, &mut clip, ui));
    let second = window.find("Frame f2").center();
    click(&mut window, second, &mut |ui: &mut Ui| {
        draw(&mut state, &mut asked, &mut clip, ui);
    });
    assert_eq!(state.picks, [pieces[1].rect()]);
    // A drag over the last two rows' first two.
    let (from, to) = (
        window.find("Frame f5").center(),
        window.find("Frame f10").center(),
    );
    let moved = |at| vec![egui::Event::PointerMoved(at)];
    window.frame(crate::ui::test_window::press(from), |ui| {
        draw(&mut state, &mut asked, &mut clip, ui)
    });
    for at in [from + vec2(12.0, 12.0), to] {
        window.frame(moved(at), |ui| draw(&mut state, &mut asked, &mut clip, ui));
    }
    window.frame(crate::ui::test_window::release(to), |ui| {
        draw(&mut state, &mut asked, &mut clip, ui)
    });
    assert_eq!(state.picks.len(), 5);
    // A click lets one go; Esc leaves.
    click(&mut window, second, &mut |ui: &mut Ui| {
        draw(&mut state, &mut asked, &mut clip, ui);
    });
    assert_eq!(state.picks.len(), 4);
    assert_eq!(asked, None);
    window.frame(crate::ui::test_window::key(egui::Key::Escape), |ui| {
        draw(&mut state, &mut asked, &mut clip, ui)
    });
    assert_eq!(asked, Some(Asked::Leave));
}
