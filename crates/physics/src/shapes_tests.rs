use crate::cutting::{area, ring_of, wrapped};
use crate::maths::{Turn, V2, angle_of, sine_and_cosine, v2};
use crate::shapes::{Bulk, Shape, bulk_inside, bulk_of};
use proptest::prelude::*;

fn near(a: f32, b: f32, by: f32) -> bool {
    (a - b).abs() <= by * (1.0 + b.abs())
}

fn bulk_filled(shape: &Shape) -> Bulk {
    let bits = shape.bits().unwrap();
    bits.iter()
        .fold(Bulk::default(), |all, b| all.with(bulk_of(b)))
}

#[test]
fn sines_and_angles_are_right() {
    for n in -4_000..4_000 {
        let angle = f64::from(n) * 0.01;
        let (s, c) = sine_and_cosine(angle);
        assert!((s * s + c * c - 1.0).abs() < 1.0e-12);
        let back = f64::from(angle_of(s as f32, c as f32));
        let off = (back - angle) / (2.0 * std::f64::consts::PI);
        assert!(
            (off - off.round()).abs() < 1.0e-6,
            "{angle} came back as {back}"
        );
    }
    let (s, c) = sine_and_cosine(std::f64::consts::FRAC_PI_6);
    assert!((s - 0.5).abs() < 1.0e-12 && (c - 0.75_f64.sqrt()).abs() < 1.0e-12);
}

#[test]
fn small_turns_add_up_to_big_ones() {
    let mut turn = Turn::NONE;
    for _ in 0..1_000 {
        turn = turn.turned(0.05);
    }
    let once = Turn::by_exact(50.0);
    assert!(near(turn.c, once.c, 1.0e-4) && near(turn.s, once.s, 1.0e-4));
}

#[test]
fn a_pill_weighs_what_its_outline_does() {
    let pill = Shape::Pill {
        from: v2(1.0, -0.5),
        to: v2(1.0, 1.5),
        radius: 0.7,
    };
    let mut corners = ring_of(v2(1.0, -0.5), 0.7, 2_000);
    corners.extend(ring_of(v2(1.0, 1.5), 0.7, 2_000));
    let outline = bulk_inside(&wrapped(&corners));
    let pill = bulk_filled(&pill);
    assert!(near(pill.area, outline.area, 1.0e-4));
    assert!(
        near(pill.turning, outline.turning, 1.0e-4),
        "{pill:?} {outline:?}"
    );
    assert!((pill.middle - outline.middle).length() < 1.0e-4);
}

#[test]
fn a_rounded_box_weighs_what_its_outline_does() {
    let shape = Shape::Box {
        at: v2(2.0, 0.0),
        size: v2(3.0, 2.0),
        angle: 0.4,
        rounded: 0.5,
    };
    let turn = Turn::by(0.4);
    let corners: Vec<V2> = [(-1.0, -0.5), (1.0, -0.5), (1.0, 0.5), (-1.0, 0.5)]
        .into_iter()
        .flat_map(|(x, y)| ring_of(v2(2.0, 0.0) + turn.turn(v2(x, y)), 0.5, 2_000))
        .collect();
    let outline = bulk_inside(&wrapped(&corners));
    let rounded = bulk_filled(&shape);
    assert!(near(rounded.area, outline.area, 1.0e-4));
    assert!(
        near(rounded.turning, outline.turning, 1.0e-4),
        "{rounded:?} {outline:?}"
    );
}

#[test]
fn an_outline_that_bends_in_is_cut_into_few_pieces() {
    // An L: two boxes.
    let l = [
        v2(0.0, 0.0),
        v2(3.0, 0.0),
        v2(3.0, 1.0),
        v2(1.0, 1.0),
        v2(1.0, 3.0),
        v2(0.0, 3.0),
    ];
    let bits = Shape::outline(&l).bits().unwrap();
    assert!(bits.len() <= 2, "{}", bits.len());
    let bulk = bulk_filled(&Shape::outline(&l));
    assert!(near(bulk.area, 5.0, 1.0e-5));
    // Its cut is known to be one.
    assert!(bits.iter().all(|b| b.inside != 0));
    // Either way round it's the same shape.
    let mut other = l.to_vec();
    other.reverse();
    let turned = bulk_filled(&Shape::outline(&other));
    assert!(near(turned.area, bulk.area, 1.0e-5) && near(turned.turning, bulk.turning, 1.0e-4));
}

#[test]
fn a_hole_is_left_empty() {
    let shape = Shape::Outline {
        points: vec![v2(0.0, 0.0), v2(4.0, 0.0), v2(4.0, 4.0), v2(0.0, 4.0)],
        holes: vec![
            vec![v2(1.0, 1.0), v2(2.0, 1.0), v2(2.0, 2.0), v2(1.0, 2.0)],
            ring_of(v2(3.0, 3.0), 0.5, 12),
        ],
    };
    let bits = shape.bits().unwrap();
    let bulk = bulk_filled(&shape);
    let round = area(&ring_of(v2(3.0, 3.0), 0.5, 12));
    assert!(near(bulk.area, 16.0 - 1.0 - round, 1.0e-4), "{bulk:?}");
    for bit in &bits {
        assert!(!holds(bit, v2(1.5, 1.5)) && !holds(bit, v2(3.0, 3.0)));
    }
}

fn holds(bit: &crate::shapes::Bit, p: V2) -> bool {
    bit.corners()
        .iter()
        .zip(&bit.outs)
        .all(|(c, out)| (p - *c).dot(*out) < 0.0)
}

#[test]
fn an_outline_that_crosses_itself_says_where() {
    let bow = [v2(0.0, 0.0), v2(2.0, 2.0), v2(2.0, 0.0), v2(0.0, 2.0)];
    let why = Shape::outline(&bow).bits().unwrap_err();
    assert!(why.0.contains("crosses itself near"), "{why}");
}

proptest! {
    #![proptest_config(crate::same_cases(300))]

    /// Any star drawn round a point is filled whole, by pieces that bend
    /// outwards everywhere.
    #[test]
    fn any_star_is_filled(reaches in prop::collection::vec(0.3_f32..4.0, 3..60)) {
        let count = reaches.len();
        let points: Vec<V2> = reaches
            .iter()
            .enumerate()
            .map(|(n, r)| Turn::by_exact(std::f64::consts::TAU * n as f64 / count as f64).turn(v2(*r, 0.0)))
            .collect();
        let shape = Shape::outline(&points);
        if let Ok(bits) = shape.bits() {
            let filled = bulk_filled(&shape).area;
            prop_assert!(near(filled, area(&points), 0.011));
            for bit in &bits {
                let c = bit.corners();
                for n in 0..c.len() {
                    let (a, b, d) = (c[n], c[(n + 1) % c.len()], c[(n + 2) % c.len()]);
                    prop_assert!((b - a).direction().0.cross(d - b) > -1.0e-4);
                }
            }
        } else {
            // Only thin or folded ones may be refused.
            prop_assert!(count < 5 || area(&points) < 0.5, "{:?}", shape.bits().unwrap_err());
        }
    }
}

#[test]
fn an_angle_however_big_is_still_a_turn() {
    for angle in [1.0e12, 1.0e15, -3.0e20, 1.0e30, f64::from(f32::MAX)] {
        let (s, c) = sine_and_cosine(angle);
        assert!((s * s + c * c - 1.0).abs() < 1.0e-9, "{angle}: {s} {c}");
    }
}
