use crate::asking::Looking;
use crate::body::{Body, Kind, Part};
use crate::maths::{Place, Turn, V2, v2};
use crate::shapes::Shape;
use crate::space::{Settings, Space};
use proptest::prelude::*;

fn round(x: f32, y: f32, radius: f32) -> Shape {
    Shape::Round {
        at: v2(x, y),
        radius,
    }
}

/// Bodies here and there: boxes, balls and an L.
fn scattered(places: &[(f32, f32, f32)]) -> Space {
    let mut s = Space::new(Settings::default());
    for (n, (x, y, turn)) in places.iter().enumerate() {
        let shape = match n % 3 {
            0 => Shape::boxed(v2(1.5, 0.8)),
            1 => round(0.0, 0.0, 0.6),
            _ => Shape::outline(&[
                v2(0.0, 0.0),
                v2(1.0, 0.0),
                v2(1.0, 0.4),
                v2(0.4, 0.4),
                v2(0.4, 1.0),
                v2(0.0, 1.0),
            ]),
        };
        let body = Body {
            kind: if n % 2 == 0 { Kind::Still } else { Kind::Falls },
            place: Place::from([*x, *y]),
            turn: Turn::by(*turn),
            ..Body::default()
        };
        let mut part = Part::new(shape);
        part.layers = 1 << (n % 4);
        s.put(n as u64 + 1, body, vec![part]).unwrap();
    }
    s
}

fn places() -> impl Strategy<Value = Vec<(f32, f32, f32)>> {
    prop::collection::vec((-8.0_f32..8.0, -8.0_f32..8.0, -3.0_f32..3.0), 1..14)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// What a sweep finds is what looking all along the way finds.
    #[test]
    fn a_sweep_finds_what_looking_all_along_does(
        all in places(), x in -9.0_f32..9.0, y in -9.0_f32..9.0,
        dx in -15.0_f32..15.0, dy in -15.0_f32..15.0, radius in 0.05_f32..0.7, layers in 1_u32..16,
    ) {
        let s = scattered(&all);
        let looking = Looking { layers, from_inside: true, ..Looking::default() };
        let from = Place::from([x, y]);
        let by = v2(dx, dy);
        let ball = round(0.0, 0.0, radius);
        let found = s.sweep_all(&ball, from, Turn::NONE, by, &looking).unwrap();
        prop_assert!(found.is_sorted_by(|a, b| a.at <= b.at));
        let steps = 600;
        let mut slow: Vec<(u64, f32)> = Vec::new();
        for n in 0..=steps {
            let part = n as f32 / steps as f32;
            for key in s.within(&ball, from.moved(by * part), Turn::NONE, &looking).unwrap() {
                if !slow.iter().any(|(k, _)| *k == key) {
                    slow.push((key, part));
                }
            }
        }
        for (key, part) in &slow {
            let was = found.iter().find(|f| f.key == *key);
            prop_assert!(was.is_some(), "{key} was passed over");
            let step = 1.0 / steps as f32 + 1.0e-3;
            prop_assert!(was.is_some_and(|f| f.at <= *part + 1.0e-3 && f.at >= *part - step));
        }
        // And whatever else it found it only just touched.
        for f in &found {
            if !slow.iter().any(|(k, _)| *k == f.key) {
                let there = s.nearest_to(f.key, from.moved(by * f.at)).unwrap().1;
                prop_assert!((there - radius).abs() < 0.02, "{f:?}: {there}");
            }
        }
        // The first alone is the first of them all.
        let first = s.sweep(&ball, from, Turn::NONE, by, &looking).unwrap();
        prop_assert_eq!(first.map(|f| f.at), found.first().map(|f| f.at));
    }

    /// The nearest place on a thing is on its edge, as far away as it says.
    #[test]
    fn the_nearest_place_is_the_nearest(
        all in places(), x in -9.0_f32..9.0, y in -9.0_f32..9.0,
    ) {
        let s = scattered(&all);
        let at = Place::from([x, y]);
        for key in s.keys() {
            let (on, far) = s.nearest_to(key, at).unwrap();
            if far > 0.0 {
                prop_assert!((on.seen_from(at).length() - far).abs() < 1.0e-3);
                let looking = Looking::default();
                let just = round(0.0, 0.0, far + 0.01);
                prop_assert!(s.within(&just, at, Turn::NONE, &looking).unwrap().contains(&key));
                let short = round(0.0, 0.0, (far - 0.01).max(0.006));
                if far > 0.02 {
                    prop_assert!(!s.within(&short, at, Turn::NONE, &looking).unwrap().contains(&key));
                }
            } else {
                prop_assert!(s.at(at, &Looking::default()).contains(&key) || far > -1.0e-3);
            }
        }
    }
}

#[test]
fn a_line_meets_whats_wanted_and_no_more() {
    let mut s = Space::new(Settings::default());
    let still = |x: f64| Body {
        kind: Kind::Still,
        place: Place::new(x, 0.0),
        ..Body::default()
    };
    s.put(1, still(2.0), vec![Part::new(Shape::boxed(v2(1.0, 1.0)))])
        .unwrap();
    let falls = Body {
        place: Place::new(4.0, 0.0),
        ..Body::default()
    };
    s.put(2, falls, vec![Part::new(Shape::boxed(v2(1.0, 1.0)))])
        .unwrap();
    s.put(3, still(6.0), vec![Part::new(Shape::boxed(v2(1.0, 1.0)))])
        .unwrap();
    let (from, by) = (Place::default(), v2(10.0, 0.0));
    let keys = |looking: &Looking| -> Vec<u64> {
        s.ray_all(from, by, looking).iter().map(|f| f.key).collect()
    };
    assert_eq!(keys(&Looking::default()), [1, 2, 3]);
    let firm = Looking {
        falling: false,
        ..Looking::default()
    };
    assert_eq!(keys(&firm), [1, 3]);
    let but = Looking {
        but: vec![1],
        ..Looking::default()
    };
    assert_eq!(keys(&but), [2, 3]);
    let first = s.ray(from, by, &Looking::default()).unwrap();
    assert!((first.at - 0.15).abs() < 1.0e-5);
    assert!((first.out - v2(-1.0, 0.0)).length() < 1.0e-5);
    // Starting inside something counts only if it's asked to.
    let inside = Place::new(2.0, 0.0);
    let looking = Looking::default();
    assert_eq!(s.ray(inside, by, &looking).unwrap().key, 2);
    let looking = Looking {
        from_inside: true,
        ..Looking::default()
    };
    assert_eq!(s.ray(inside, by, &looking).unwrap().key, 1);
    assert_eq!(s.sweep_body(2, by, &Looking::default()).unwrap().key, 3);
    let near = s.nearest(1, 3).unwrap();
    assert!((near.far - 3.0).abs() < 1.0e-5 && (near.way - v2(1.0, 0.0)).length() < 1.0e-5);
    assert_eq!(V2::from(<[f32; 2]>::from(near.on_a)).x, 2.5);
}
