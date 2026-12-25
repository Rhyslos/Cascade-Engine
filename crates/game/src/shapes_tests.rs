use super::*;

/// How much `triangles` of `outline` cover.
fn covered(outline: &[[f32; 2]]) -> f32 {
    triangles(outline)
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|n| outline[n as usize]);
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
        })
        .sum()
}

#[test]
fn an_ellipse_fills_its_box_and_covers_what_one_does() {
    let round = outline(&ellipse(), true, [10.0, 20.0, 40.0, 20.0]);
    let [x, y, w, h] = bounds(&round);
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(near(x, 10.0) && near(y, 20.0) && near(w, 40.0) && near(h, 20.0));
    let whole = std::f32::consts::PI * 20.0 * 10.0;
    assert!((covered(&round) / whole - 1.0).abs() < 0.01);
}

#[test]
fn a_shape_with_a_notch_is_filled_but_for_the_notch_either_way_round() {
    // A flag 10 by 6 with a triangle out of its right end.
    let mut flag = vec![[0.0, 0.0], [10.0, 0.0], [7.0, 3.0], [10.0, 6.0], [0.0, 6.0]];
    assert_eq!(covered(&flag), 60.0 - 9.0);
    flag.reverse();
    assert_eq!(covered(&flag), 51.0);
    assert!(is_on(&flag, true, [5.0, 3.0], 0.0));
    assert!(!is_on(&flag, true, [9.5, 3.0], 0.1), "in the notch");
}

#[test]
fn a_line_is_open_and_is_on_only_near_it() {
    let points = [Point::sharp([0.0, 0.0]), Point::sharp([1.0, 1.0])];
    let line = outline(&points, false, [0.0, 0.0, 10.0, 10.0]);
    assert_eq!(line, [[0.0, 0.0], [10.0, 10.0]]);
    assert!(is_on(&line, false, [5.0, 6.0], 1.0));
    assert!(!is_on(&line, false, [9.0, 1.0], 1.0));
    assert!(triangles(&line).is_empty());
}

#[test]
fn a_bend_leaves_and_comes_the_way_its_points_say() {
    let mut points = [Point::sharp([0.0, 1.0]), Point::sharp([1.0, 1.0])];
    points[0].after = [0.0, -1.0];
    points[1].before = [0.0, -1.0];
    assert!(points[0].bends() && !Point::sharp([0.0, 0.0]).bends());
    let bow = outline(&points, false, [0.0, 0.0, 4.0, 4.0]);
    // A cubic's top is three quarters of the way to its bends.
    let top = bow.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
    assert!((top - 1.0).abs() < 0.01, "{top}");
}

#[test]
fn a_shape_drawn_in_place_becomes_shares_of_its_box_and_goes_back() {
    let mut points = [[10.0, 20.0], [50.0, 20.0], [50.0, 40.0]]
        .map(Point::sharp)
        .to_vec();
    points[1].after = [0.0, 5.0];
    let (shares, rect) = as_shares(&points, true);
    let near = |a: [f32; 2], b: [f32; 2]| (0..2).all(|n| (a[n] - b[n]).abs() < 0.001);
    assert!(near([rect[0], rect[1]], [10.0, 20.0]) && near([rect[2], rect[3]], [40.0, 20.0]));
    assert!(near(shares[2].at, [1.0, 1.0]) && near(shares[1].after, [0.0, 0.25]));
    for (back, was) in in_place(&shares, rect).iter().zip(&points) {
        assert!(near(back.at, was.at) && near(back.after, was.after));
    }
    // A level line still has a box.
    let level = [[0.0, 3.0], [9.0, 3.0]].map(Point::sharp);
    assert_eq!(as_shares(&level, false).1, [0.0, 3.0, 9.0, 1.0]);
}

#[test]
fn a_line_split_keeps_its_look() {
    let mut points = ellipse();
    let rect = [0.0, 0.0, 100.0, 100.0];
    let before = bounds(&outline(&points, true, rect));
    assert_eq!(
        split(&mut points, 3, 0.5),
        4,
        "between the last and the first"
    );
    assert_eq!(points.len(), 5);
    let after = outline(&points, true, rect);
    for (a, b) in before.iter().zip(bounds(&after)) {
        assert!((a - b).abs() < 0.1);
    }
    // Every point of it is still on the circle.
    assert!(
        after
            .iter()
            .all(|p| ((p[0] - 50.0).hypot(p[1] - 50.0) - 50.0).abs() < 0.2)
    );
    let mut line = vec![Point::sharp([0.0, 0.0]), Point::sharp([10.0, 0.0])];
    split(&mut line, 0, 0.25);
    assert_eq!(line[1], Point::sharp([2.5, 0.0]));
}

#[test]
fn a_point_made_smooth_bends_along_its_neighbours() {
    let mut points = [[0.0, 0.0], [3.0, 3.0], [6.0, 0.0]]
        .map(Point::sharp)
        .to_vec();
    smooth(&mut points, 1, false);
    let [x, y] = points[1].after;
    assert!((x - 2.0_f32.sqrt()).abs() < 1e-5 && y.abs() < 1e-5);
    assert_eq!(points[1].before, [-x, -y]);
    // The first of an open line has nothing before it to bend from.
    smooth(&mut points, 0, false);
    assert_eq!(points[0].before, [0.0, 0.0]);
}

proptest::proptest! {
    #[test]
    fn any_outline_is_filled_without_stopping(
        points in proptest::collection::vec([-50.0f32..50.0, -50.0f32..50.0], 0..40),
    ) {
        for t in triangles(&points) {
            proptest::prop_assert!(t.iter().all(|n| (*n as usize) < points.len()));
        }
        let _ = is_on(&points, true, [0.0, 0.0], 1.0);
    }
}
