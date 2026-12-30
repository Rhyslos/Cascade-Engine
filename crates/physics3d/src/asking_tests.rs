use super::*;
use crate::body::{Body, Part};
use crate::ground::Ground;
use crate::maths::{Turn, v3};
use crate::solids::Barrel;
use crate::space::Settings;
use crate::touching::tests::Thrown;
use std::sync::Arc;

fn still(space: &mut Space, key: Key, shape: Shape, at: V3, turn: Turn) {
    let body = Body {
        kind: Kind::Still,
        place: Place::at(at),
        turn,
        ..Body::default()
    };
    space.put(key, body, vec![Part::new(shape)]).unwrap();
}

/// A number from -1 to 1, the same every time.
fn thrown(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA77);
    x ^= x >> 13;
    (x & 0xffff) as f32 / 32_768.0 - 1.0
}

/// Boxes, balls and a hill, thrown about.
fn clutter() -> Space {
    let mut space = Space::new(Settings::default());
    for n in 0..60u32 {
        let at = v3(
            thrown(n) * 10.0,
            2.0 + thrown(n + 100) * 3.0,
            thrown(n + 200) * 10.0,
        );
        let turn = Turn::about(v3(0.6, 0.8, 0.0), 3.0 * thrown(n + 300));
        let shape = if n % 2 == 0 {
            Shape::a_box(1.0, 0.4, 2.0)
        } else {
            Shape::ball(0.6)
        };
        still(&mut space, u64::from(n) + 1, shape, at, turn);
    }
    let mut hill = Vec::new();
    let high = |x: i32, z: i32| {
        v3(
            x as f32,
            0.6 * thrown((x * 31 + z * 7 + 900) as u32) - 2.0,
            z as f32,
        )
    };
    for x in -12..12 {
        for z in -12..12 {
            hill.push([high(x, z), high(x, z + 1), high(x + 1, z)]);
            hill.push([high(x + 1, z + 1), high(x + 1, z), high(x, z + 1)]);
        }
    }
    let ground = Ground::new(hill.into_iter().map(|t| (t, 0)), Vec::new()).unwrap();
    still(&mut space, 900, ground.into(), V3::ZERO, Turn::NONE);
    space
}

#[test]
fn a_sweep_stops_where_small_steps_first_touch() {
    let space = clutter();
    let shapes = [
        Shape::ball(0.3),
        Shape::Pill {
            half: 0.5,
            round: 0.3,
        },
        Shape::a_box(0.5, 0.5, 0.8),
    ];
    let any = Among::default();
    let gap_at = |shape: &Shape, turn: &M3, at: Place| {
        let mut least = f32::INFINITY;
        space.beside(shape, turn, at, &any, &mut |b| {
            least = least.min(b.nearest())
        });
        least
    };
    let (mut met, mut free) = (0, 0);
    for n in 0..400u32 {
        let shape = &shapes[(n % 3) as usize];
        let turn = Turn::about(V3::UP, thrown(n + 11)).table();
        let from = Place::at(v3(thrown(n + 1_000) * 9.0, 6.5, thrown(n + 2_000) * 9.0));
        let by = v3(thrown(n + 3_000) * 5.0, -10.0, thrown(n + 4_000) * 5.0);
        let told = space.sweep(shape, &turn, from, by, &any);
        let steps = 2_000;
        let first = (0..=steps).find(|s| {
            let share = *s as f32 / steps as f32;
            gap_at(shape, &turn, from.moved(by * share)) <= 0.0
        });
        match (told, first) {
            (Some(told), Some(first)) => {
                met += 1;
                let off = (told.share - first as f32 / steps as f32).abs() * by.length();
                assert!(off < 0.03, "{n}: {told:?} {first}");
                assert!(told.out.dot(by) < 0.0);
            }
            (None, None) => free += 1,
            // Brushing past by a hair may be told either way.
            (Some(told), None) => {
                let gap = gap_at(shape, &turn, from.moved(by * told.share));
                assert!(gap < 0.004, "{n}: {told:?} {gap}");
            }
            (None, Some(first)) => {
                let share = (first as f32 + 4.0) / steps as f32;
                let gap = gap_at(shape, &turn, from.moved(by * share));
                assert!(gap > -0.01, "{n}: missed, {gap} in");
            }
        }
    }
    assert!(met > 200, "{met} {free}");
}

#[test]
fn a_line_meets_whats_first_and_only_whats_asked_for() {
    let mut space = Space::new(Settings::default());
    let one = Shape::a_box(1.0, 1.0, 1.0);
    still(&mut space, 1, one.clone(), v3(3.0, 0.0, 0.0), Turn::NONE);
    still(&mut space, 2, one.clone(), v3(6.0, 0.0, 0.0), Turn::NONE);
    let falls = Body {
        place: Place::new(1.5, 0.0, 0.0),
        ..Body::default()
    };
    space.put(3, falls, vec![Part::new(one)]).unwrap();
    let by = v3(10.0, 0.0, 0.0);
    let line = |among: Among<'_>| space.line(Place::default(), by, &among).unwrap();
    let met = line(Among::default());
    assert_eq!((met.key, met.out), (3, v3(-1.0, 0.0, 0.0)));
    assert!((met.at.x - 1.0).abs() < 0.002 && (met.share - 0.1).abs() < 0.001);
    let firm = Among {
        only_firm: true,
        ..Among::default()
    };
    assert_eq!(line(firm).key, 1);
    assert_eq!(
        line(Among {
            but: &[1, 3],
            ..Among::default()
        })
        .key,
        2
    );
    let none = Among {
        layers: 2,
        ..Among::default()
    };
    assert!(space.line(Place::default(), by, &none).is_none());
}

#[test]
fn whats_beside_is_told_from_outside_with_how_far_it_is() {
    let mut space = Space::new(Settings::default());
    still(
        &mut space,
        1,
        Shape::a_box(4.0, 1.0, 4.0),
        v3(0.0, -0.5, 0.0),
        Turn::NONE,
    );
    still(
        &mut space,
        2,
        Shape::a_box(1.0, 4.0, 4.0),
        v3(1.31, 0.0, 0.0),
        Turn::NONE,
    );
    let pill = Shape::Pill {
        half: 0.5,
        round: 0.8,
    };
    let mut found = Vec::new();
    let at = Place::new(0.0, 1.29, 0.0);
    space.beside(&pill, &M3::NONE, at, &Among::default(), &mut |b| {
        found.push(*b)
    });
    assert_eq!(found.len(), 2);
    assert!((found[0].out - V3::UP).length() < 1.0e-3);
    assert!((found[0].nearest() + 0.01).abs() < 1.0e-3);
    assert!((found[1].out - v3(-1.0, 0.0, 0.0)).length() < 1.0e-3);
    assert!((found[1].nearest() - 0.01).abs() < 1.0e-3);
    assert!((found[1].points()[0].0.x - 0.805).abs() < 0.01);
}

#[test]
fn the_nearest_place_is_no_farther_than_any_seen_by_looking_all_round() {
    let space = clutter();
    let mut met = 0;
    for n in 0..60 {
        let at = Place::at(v3(
            thrown(n + 2_000) * 9.0,
            1.0 + thrown(n + 2_100) * 3.0,
            thrown(n + 2_200) * 9.0,
        ));
        let Some(near) = space.nearest(at, 4.0, &Among::default()) else {
            continue;
        };
        met += 1;
        assert!((near.at.seen_from(at).length() - near.far).abs() < 1.0e-3);
        assert!(space.nearest_on(near.key, at).unwrap().far <= near.far + 1.0e-3);
        // No line that long, any way, meets anything sooner.
        for m in 0..200 {
            let way = v3(
                thrown(n * 7 + m),
                thrown(n * 7 + m + 5_000),
                thrown(n * 7 + m + 9_000),
            );
            let (way, _) = way.direction();
            let line = space.line(at, way * 6.0, &Among::default());
            if let Some(line) = line.filter(|_| near.far > 0.0) {
                assert!(
                    line.share * 6.0 >= near.far - 0.003,
                    "{n}: {near:?} {line:?}"
                );
            }
        }
    }
    assert!(met > 30, "{met}");
}

/// Whatever comes down on a side however wide meets it where it is.
#[test]
fn what_comes_down_on_something_wide_meets_it_where_it_is() {
    let mut r = Thrown(5);
    let shapes = [
        Shape::a_box(1.0, 1.0, 1.0),
        Shape::a_box(4.0, 0.2, 1.0),
        Shape::Pill {
            half: 0.5,
            round: 0.25,
        },
        Shape::Other(Arc::new(Barrel::new(0.5, 0.4).unwrap())),
    ];
    for far in [10.0f32, 200.0, 1_000.0] {
        let corner = |x: f32, z: f32| v3(x * far, 1.0, z * far);
        let two = [
            [corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0)],
            [corner(-1.0, -1.0), corner(1.0, 1.0), corner(1.0, -1.0)],
        ];
        let flat = Ground::new(two.map(|three| (three, 0)), Vec::new()).unwrap();
        for floor in [Shape::a_box(2.0 * far, 2.0, 2.0 * far), flat.into()] {
            let mut space = Space::new(Settings::default());
            let body = Body {
                kind: Kind::Still,
                place: Place::new(0.0, -1.0, 0.0),
                ..Body::default()
            };
            space.put(1, body, vec![Part::new(floor)]).unwrap();
            for n in 0..1_000 {
                let shape = &shapes[n % shapes.len()];
                let table = r.turn().table();
                let low = shape.solid().bounds(V3::ZERO, &table).low.y;
                let high = r.from(0.5, 3.0);
                let aside = 0.6 * far;
                let [x, z] = [r.from(-aside, aside), r.from(-aside, aside)];
                let from = Place::at(v3(x, high - low, z));
                let by = v3(r.from(-1.0, 1.0), -5.0, r.from(-1.0, 1.0));
                let met = space.sweep(shape, &table, from, by, &Among::default());
                let met = met.unwrap_or_else(|| panic!("{far} {n}: {shape:?} went by"));
                let off = (5.0 * met.share - high).abs();
                assert!(off < 0.005 && met.out.y > 0.99, "{far} {n}: {off} {met:?}");
                // And lying a little over it, or a little in.
                let gap = r.from(-0.01, 0.1);
                let at = Place::at(v3(x, gap - low, z));
                let mut told = f32::INFINITY;
                space.beside(shape, &table, at, &Among::default(), &mut |beside| {
                    told = told.min(beside.nearest());
                });
                let is_near = gap < 0.8 * MARGIN;
                let is_right = if is_near {
                    (told - gap).abs() < 0.006
                } else {
                    told > 0.7 * MARGIN
                };
                assert!(is_right, "{far} {n}: {gap} told as {told}, {shape:?}");
            }
        }
    }
}
