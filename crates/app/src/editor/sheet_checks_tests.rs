use super::*;

fn piece(name: &str, x: u32, y: u32, w: u32, h: u32) -> Piece {
    Piece {
        name: name.into(),
        x,
        y,
        w,
        h,
    }
}

/// A clear picture `w` by `h` with the pixels in `dots` seen.
fn picture(w: u32, h: u32, dots: &[[u32; 2]]) -> image::RgbaImage {
    let mut picture = image::RgbaImage::new(w, h);
    for [x, y] in dots {
        picture.put_pixel(*x, *y, image::Rgba([255, 0, 0, 255]));
    }
    picture
}

#[test]
fn pixels_outside_every_piece_are_one_warning_a_patch() {
    let dots = [[2, 2], [20, 1], [21, 2], [30, 14], [3, 3]];
    let pieces = [piece("A", 0, 0, 8, 8)];
    let (checks, more) = checks_of(&picture(32, 16, &dots), &pieces, &[]);
    assert_eq!(more, 0);
    let areas: Vec<[u32; 4]> = checks.iter().map(|c| c.area).collect();
    assert_eq!(
        areas,
        vec![[20, 1, 2, 2], [30, 14, 1, 1]],
        "the dots in A are its; the two touching by a corner are one patch"
    );
    assert!(checks.iter().all(|c| c.kind == CheckKind::Stray));
    assert_eq!(
        checks[0].words,
        "Pixels at x 20, y 1 (2 × 2) belong to no piece."
    );
}

#[test]
fn overlapping_pieces_are_named_with_the_area_they_share() {
    let pieces = [
        piece("House", 10, 0, 20, 16),
        piece("Grass3", 0, 0, 12, 16),
        piece("Far", 40, 0, 8, 8),
    ];
    let (checks, _) = checks_of(&picture(64, 16, &[]), &pieces, &[]);
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].kind, CheckKind::Overlap);
    assert_eq!(checks[0].area, [10, 0, 2, 16]);
    assert_eq!(checks[0].words, "House overlaps Grass3 by 2 × 16 px.");
    // Side by side is no overlap.
    let (checks, _) = checks_of(
        &picture(64, 16, &[]),
        &[piece("A", 0, 0, 16, 16), piece("B", 16, 0, 16, 16)],
        &[],
    );
    assert!(checks.is_empty());
}

#[test]
fn a_confirmed_area_keeps_its_warnings_quiet_and_only_those() {
    let dots = [[20, 1], [40, 1]];
    let pieces: [Piece; 0] = [];
    let confirmed = [[16, 0, 8, 8]];
    let (checks, _) = checks_of(&picture(64, 16, &dots), &pieces, &confirmed);
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].area, [40, 1, 1, 1]);
    assert!(is_confirmed([20, 1, 1, 1], &confirmed));
    assert!(!is_confirmed([20, 1, 8, 1], &confirmed), "reaching past it");
}

#[test]
fn many_warnings_are_listed_up_to_the_most_and_counted_past_it() {
    let dots: Vec<[u32; 2]> = (0..60).map(|n| [n * 2, 0]).collect();
    let (checks, more) = checks_of(&picture(128, 2, &dots), &[], &[]);
    assert_eq!(checks.len(), MOST_LISTED);
    assert_eq!(more, 10);
}

#[test]
fn checks_are_worked_out_again_only_when_something_changed() {
    let mut checked = Checked::default();
    let pic = picture(16, 16, &[[1, 1]]);
    assert_eq!(checked.of(&pic, &[], &[]).len(), 1);
    // Taken from what was worked out, then again once a piece covers it.
    checked.checks.clear();
    assert!(checked.of(&pic, &[], &[]).is_empty(), "nothing changed");
    assert!(checked.of(&pic, &[piece("A", 0, 0, 4, 4)], &[]).is_empty());
    assert_eq!(checked.of(&pic, &[piece("A", 8, 8, 4, 4)], &[]).len(), 1);
}

#[test]
fn a_big_sheet_is_checked_quickly() {
    // 2048 × 2048 seen pixels, cut into 16 × 16 cells but one: one patch.
    let mut pic = image::RgbaImage::from_pixel(2048, 2048, image::Rgba([1, 2, 3, 255]));
    pic.put_pixel(0, 0, image::Rgba([0, 0, 0, 255]));
    let pieces: Vec<Piece> = (0..128 * 128)
        .filter(|n| *n != 5)
        .map(|n| piece(&format!("C{n}"), (n % 128) * 16, (n / 128) * 16, 16, 16))
        .collect();
    let started = std::time::Instant::now();
    let (checks, _) = checks_of(&pic, &pieces, &[]);
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].area, [80, 0, 16, 16]);
    // Timed only when built for speed: a debug build is many times slower.
    if !cfg!(debug_assertions) {
        assert!(
            started.elapsed() < std::time::Duration::from_millis(1500),
            "took {:?}",
            started.elapsed()
        );
    }
}
