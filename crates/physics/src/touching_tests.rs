use crate::maths::{Turn, V2, v2};
use crate::reaching::{Path, apart, cast, first_touch};
use crate::shapes::{Bit, Shape};
use crate::touching::{MARGIN, touch};
use proptest::prelude::*;

fn boxed(at: V2, size: V2, angle: f32, rounded: f32) -> Bit {
    let shape = Shape::Box {
        at,
        size,
        angle,
        rounded,
    };
    shape.bits().unwrap()[0]
}

fn pill(from: V2, to: V2, radius: f32) -> Bit {
    Shape::Pill { from, to, radius }.bits().unwrap()[0]
}

#[test]
fn a_box_on_a_box_touches_at_two_corners() {
    let floor = boxed(v2(0.0, -0.5), v2(10.0, 1.0), 0.0, 0.0);
    let on = boxed(v2(0.3, 0.499), v2(1.0, 1.0), 0.0, 0.0);
    for (a, b, up) in [(&floor, &on, 1.0), (&on, &floor, -1.0)] {
        let found = touch(a, b, MARGIN);
        assert_eq!(found.points().len(), 2);
        assert!((found.way - v2(0.0, up)).length() < 1.0e-6);
        assert!(
            found
                .points()
                .iter()
                .all(|p| (p.gap + 0.001).abs() < 1.0e-6)
        );
        assert_ne!(found.points()[0].name, found.points()[1].name);
    }
}

#[test]
fn boxes_side_by_side_the_same_height_touch_along_the_whole_side() {
    let a = boxed(v2(0.0, 0.0), v2(1.0, 1.0), 0.0, 0.0);
    let b = boxed(v2(0.0, 1.01), v2(1.0, 1.0), 0.0, 0.0);
    let found = touch(&a, &b, MARGIN);
    assert_eq!(found.points().len(), 2, "a hair apart is still two points");
    assert!((found.way - v2(0.0, 1.0)).length() < 1.0e-6);
}

#[test]
fn a_ball_in_line_with_a_pill_meets_its_end() {
    let a = pill(v2(0.0, 0.0), v2(1.0, 0.0), 0.25);
    assert!(touch(&a, &Bit::round(v2(1.8, 0.0), 0.5), MARGIN).is_none());
    let found = touch(&a, &Bit::round(v2(1.7, 0.0), 0.5), MARGIN);
    assert!((found.points()[0].gap + 0.05).abs() < 1.0e-6);
    assert!((found.way - v2(1.0, 0.0)).length() < 1.0e-6);
}

#[test]
fn pills_meet_end_to_end_and_side_to_side() {
    let a = pill(v2(0.0, 0.0), v2(1.0, 0.0), 0.25);
    let ends = touch(&a, &pill(v2(1.49, 0.0), v2(2.5, 0.0), 0.25), MARGIN);
    assert_eq!(ends.points().len(), 1);
    assert!((ends.way - v2(1.0, 0.0)).length() < 1.0e-6);
    assert!((ends.points()[0].gap + 0.01).abs() < 1.0e-6);
    let sides = touch(&a, &pill(v2(0.2, 0.5), v2(1.2, 0.5), 0.25), MARGIN);
    assert_eq!(sides.points().len(), 2);
    assert!((sides.way - v2(0.0, 1.0)).length() < 1.0e-6);
}

/// Flat ground from 0 to 20 drawn as pieces a unit long, solid on top.
fn ground() -> Vec<Bit> {
    let points = (0..=20).rev().map(|n| v2(n as f32, 0.0)).collect();
    Shape::Line {
        points,
        closed: false,
        both_sides: false,
    }
    .bits()
    .unwrap()
}

#[test]
fn nothing_trips_where_ground_joins() {
    let ground = ground();
    for n in 0..4_000 {
        let x = 1.0 + n as f32 * 0.004;
        for depth in [0.0, 0.005, 0.03] {
            let shapes = [
                boxed(v2(x, 0.5 - depth), v2(1.0, 1.0), 0.0, 0.0),
                Bit::round(v2(x, 0.4 - depth), 0.4),
                pill(v2(x, 0.3 - depth), v2(x + 0.7, 0.3 - depth), 0.3),
                boxed(v2(x, 0.5 - depth), v2(1.0, 1.0), 0.0, 0.2),
            ];
            for (which, shape) in shapes.iter().enumerate() {
                let mut held = 0;
                for piece in &ground {
                    let found = touch(piece, shape, MARGIN);
                    if !found.is_none() {
                        assert!(
                            found.way.y > 0.999,
                            "shape {which} at {x}, {depth} deep, is pushed {:?}",
                            found.way
                        );
                        held += 1;
                    }
                }
                assert!(held > 0, "shape {which} at {x}, {depth} deep, isn't held");
            }
        }
    }
}

#[test]
fn a_line_solid_on_one_side_lets_go_from_the_other() {
    let ground = ground();
    let under = boxed(v2(5.5, -0.5), v2(1.0, 0.9), 0.0, 0.0);
    assert!(ground.iter().all(|p| touch(p, &under, MARGIN).is_none()));
}

#[test]
fn a_ball_in_a_corner_is_held_by_both_sides() {
    // Down a wall and along a floor: solid to the right of the way drawn.
    let corner = Shape::Line {
        points: vec![v2(5.0, 0.0), v2(0.0, 0.0), v2(0.0, 5.0)],
        closed: false,
        both_sides: false,
    };
    let bits = corner.bits().unwrap();
    let ball = Bit::round(v2(0.495, 0.495), 0.5);
    let ways: Vec<V2> = bits.iter().map(|b| touch(b, &ball, MARGIN).way).collect();
    assert!((ways[0] - v2(0.0, 1.0)).length() < 1.0e-5, "{ways:?}");
    assert!((ways[1] - v2(1.0, 0.0)).length() < 1.0e-5, "{ways:?}");
}

#[test]
fn a_cast_box_stops_at_the_wall() {
    let wall = boxed(v2(10.0, 0.0), v2(1.0, 10.0), 0.0, 0.0);
    let thing = boxed(v2(0.0, 0.0), v2(1.0, 1.0), 0.0, 0.0);
    let met = cast(&wall, &thing, v2(100.0, 0.0)).unwrap();
    assert!((met.part - 0.09).abs() < 1.0e-6);
    assert!((met.out - v2(-1.0, 0.0)).length() < 1.0e-6);
    assert!((met.at.x - 9.5).abs() < 1.0e-4);
    assert!(cast(&wall, &thing, v2(-100.0, 0.0)).is_none());
    assert!(cast(&wall, &thing, v2(0.0, 100.0)).is_none());
}

fn any_bit() -> impl Strategy<Value = Bit> {
    let size = 0.2_f32..3.0;
    prop_oneof![
        (0.05_f32..1.5).prop_map(|r| Bit::round(V2::ZERO, r)),
        (size.clone(), 0.05_f32..0.8, -3.2_f32..3.2).prop_map(|(l, r, a)| {
            let end = Turn::by(a).turn(v2(l, 0.0));
            pill(-end, end, r)
        }),
        (size.clone(), size, -3.2_f32..3.2, 0.0_f32..0.3).prop_map(|(w, h, a, r)| boxed(
            V2::ZERO,
            v2(w, h),
            a,
            r
        )),
        prop::collection::vec((-2.0_f32..2.0, -2.0_f32..2.0), 3..9).prop_filter_map(
            "a real shape",
            |points| {
                let points: Vec<V2> = points.into_iter().map(|(x, y)| v2(x, y)).collect();
                let round = crate::cutting::wrapped(&points);
                (round.len() >= 3 && crate::cutting::area(&round) > 0.2)
                    .then(|| Shape::outline(&round).bits().ok())
                    .flatten()
                    .and_then(|bits| (bits.len() == 1).then(|| bits[0]))
            }
        ),
    ]
}

/// How far apart, by trying every way: the farthest any way tells them
/// apart is how far apart they are.
fn slowly(a: &Bit, b: &Bit) -> f32 {
    let reach = a.radius() + b.radius();
    let gap = |way: V2| {
        let far = |bit: &Bit, way: V2| {
            bit.corners()
                .iter()
                .map(|p| p.dot(way))
                .fold(f32::MIN, f32::max)
        };
        -far(b, -way) - far(a, way) - reach
    };
    let at = |angle: f64| gap(Turn::by_exact(angle).turn(v2(1.0, 0.0)));
    let steps = 3_600;
    let step = std::f64::consts::TAU / f64::from(steps);
    let best = (0..steps)
        .map(|n| f64::from(n) * step)
        .max_by(|x, y| at(*x).total_cmp(&at(*y)))
        .unwrap();
    (-100..=100)
        .map(|n| at(best + f64::from(n) * step / 100.0))
        .fold(f32::MIN, f32::max)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20000))]

    #[test]
    fn apart_is_what_trying_every_way_finds(
        a in any_bit(), b in any_bit(), x in -4.0_f32..4.0, y in -4.0_f32..4.0, turn in -3.2_f32..3.2,
    ) {
        let b = b.placed(v2(x, y), Turn::by(turn));
        let found = apart(&a, &b);
        let slow = slowly(&a, &b);
        prop_assert!((found.far - slow).abs() < 2.0e-3, "{} but {slow}", found.far);
        // And touching agrees with it.
        let touched = touch(&a, &b, MARGIN);
        if slow < MARGIN * 0.8 {
            prop_assert!(!touched.is_none(), "{slow} apart and no touch");
            if slow > -0.02 {
                prop_assert!((touched.deepest() - slow).abs() < 1.2e-2, "{touched:?} but {slow}");
            }
        } else if slow > MARGIN * 1.2 {
            prop_assert!(touched.is_none(), "{slow} apart but {touched:?}");
        }
        // Seen from the other, it's the other way round.
        let back = touch(&b, &a, MARGIN);
        prop_assert_eq!(touched.points().is_empty(), back.points().is_empty());
    }

    /// Moved until it meets, it touches there and not before.
    #[test]
    fn a_cast_ends_where_they_touch(
        a in any_bit(), b in any_bit(), from in 0.0_f32..6.3, aim in -2.0_f32..2.0,
    ) {
        let start = Turn::by(from).turn(v2(12.0, 0.0));
        let by = (Turn::by(from).turn(v2(0.0, aim)) - start) * 2.0;
        let b = b.placed(start, Turn::NONE);
        let least = (0..=400)
            .map(|n| slowly_near(&a, &b.placed(by * (n as f32 / 400.0), Turn::NONE)))
            .fold(f32::MAX, f32::min);
        match cast(&a, &b, by) {
            Some(met) => {
                let there = apart(&a, &b.placed(by * met.part, Turn::NONE));
                prop_assert!(there.far.abs() < 2.0e-3, "{} apart at the end", there.far);
                let just = apart(&a, &b.placed(by * (met.part * 0.99), Turn::NONE));
                prop_assert!(just.far > -1.0e-3);
                // Corner to corner a hair apart, any way out will do.
                let hair = there.far.abs() + a.radius + b.radius < 5.0e-3;
                prop_assert!((met.out - there.way).length() < 0.05 || there.far < 1.0e-3 || hair);
            }
            None => prop_assert!(least > -2.0e-3, "it went {least} deep and met nothing"),
        }
        // The turning way finds the same, near enough.
        let path = Path { from: V2::ZERO, by, turn: Turn::NONE, spin: 0.0, middle: V2::ZERO };
        if let (Some(met), Some(part)) = (cast(&a, &b, by), first_touch(&a, &b, &path)) {
            prop_assert!(part <= met.part + 1.0e-4);
        }
    }
}

fn slowly_near(a: &Bit, b: &Bit) -> f32 {
    apart(a, b).far
}
