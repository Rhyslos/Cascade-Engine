use super::*;

/// Small numbers by chance, the same every time.
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn place(&mut self, far: f32) -> V2 {
        v2(
            (self.next() * 2.0 - 1.0) * far,
            (self.next() * 2.0 - 1.0) * far,
        )
    }
}

/// A star-like outline with some corners that bend in, and a hole or none.
fn shape(chance: &mut Chance) -> (Vec<V2>, Vec<Vec<V2>>) {
    let count = 5 + (chance.next() * 9.0) as usize;
    let round = |far: f32, n: usize, count: usize| {
        crate::maths::Turn::by(n as f32 / count as f32 * 2.0 * std::f32::consts::PI)
            .turn(v2(far, 0.0))
    };
    let points = (0..count).map(|n| round(1.0 + chance.next() * 1.5, n, count));
    let points: Vec<V2> = points.collect();
    let holes = if chance.next() > 0.5 {
        vec![(0..5).map(|n| round(0.3, n, 5)).collect()]
    } else {
        Vec::new()
    };
    (points, holes)
}

fn whole(points: &[V2], holes: &[Vec<V2>]) -> f32 {
    let pieces = plain_pieces(points, holes).unwrap();
    pieces.iter().map(|p| area(p)).sum()
}

#[test]
fn the_parts_fill_the_whole_and_are_outlines_that_can_be_bodies() {
    let mut chance = Chance(5);
    for _ in 0..400 {
        let (points, holes) = shape(&mut chance);
        let all = whole(&points, &holes);
        let round: Vec<V2> = (0..6).map(|_| chance.place(1.5)).collect();
        let at = chance.place(1.0);
        let way = chance.place(1.0);
        for made in [
            shattered(&points, &holes, &round).unwrap(),
            sliced(&points, &holes, at, way).unwrap(),
        ] {
            let sum: f32 = made.iter().map(Broken::area).sum();
            assert!((sum - all).abs() < all * 0.002, "{sum} of {all}");
            assert!(made.len() >= 2 || all < 0.01 || made.len() == 1);
            for one in &made {
                let round = area(&one.points) + area(&[one.points[0]]);
                assert!(round > 0.0);
                // It says how big it is by its outline too.
                if one.area() > 0.01 {
                    let own = whole(&one.points, &one.holes);
                    assert!(
                        (own - one.area()).abs() < 0.01 * crate::maths::most(own, 0.1),
                        "{own} {one:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_ring_sliced_through_its_hole_is_two_halves_without_one() {
    let square = |far: f32| vec![v2(-far, -far), v2(far, -far), v2(far, far), v2(-far, far)];
    let made = sliced(&square(2.0), &[square(1.0)], V2::ZERO, v2(1.0, 0.0)).unwrap();
    assert_eq!(made.len(), 2);
    assert!(
        made.iter()
            .all(|m| m.holes.is_empty() && m.points.len() == 8)
    );
    let made = sliced(&square(2.0), &[square(1.0)], v2(0.0, 1.5), v2(1.0, 0.0)).unwrap();
    assert_eq!(made.len(), 2);
    assert_eq!(
        made.iter().filter(|m| m.holes.len() == 1).count(),
        1,
        "one keeps the hole"
    );
}

#[test]
fn a_shape_like_a_comb_sliced_falls_into_each_of_its_teeth() {
    let mut points = vec![v2(0.0, 0.0), v2(7.0, 0.0)];
    for n in (0..4).rev() {
        let x = n as f32 * 2.0;
        points.extend([v2(x + 1.0, 3.0), v2(x, 3.0)]);
        if n > 0 {
            points.extend([v2(x, 1.0), v2(x - 1.0, 1.0)]);
        }
    }
    let made = sliced(&points, &[], v2(0.0, 2.0), v2(1.0, 0.0)).unwrap();
    assert_eq!(made.len(), 5, "four tips and the rest");
}
