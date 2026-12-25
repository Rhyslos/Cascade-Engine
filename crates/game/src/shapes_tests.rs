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
