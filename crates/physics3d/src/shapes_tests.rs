use super::*;
use crate::solids::{Barrel, Egg, Sided};

/// The least of a cone standing on its flat end: a shape from outside.
#[derive(Debug)]
pub(crate) struct Cone {
    pub(crate) high: f32,
    pub(crate) round: f32,
}

impl Convex for Cone {
    fn farthest(&self, way: V3) -> V3 {
        let across = v3(way.x, 0.0, way.z);
        let (out, long) = across.direction();
        let rim = if long > 0.0 {
            out * self.round
        } else {
            v3(self.round, 0.0, 0.0)
        };
        let (tip, foot) = (
            v3(0.0, 0.75 * self.high, 0.0),
            rim - v3(0.0, 0.25 * self.high, 0.0),
        );
        if tip.dot(way) > foot.dot(way) {
            tip
        } else {
            foot
        }
    }

    fn side(&self, way: V3, side: &mut Side) {
        if way.y < -0.98 * way.length() {
            let mut ring = [V3::ZERO; 16];
            for (n, p) in ring.iter_mut().enumerate() {
                let turn = 2.0 * HALF_TURN * n as f64 / 16.0;
                let (s, c) = physics::maths::sine_and_cosine(turn);
                *p = v3(
                    c as f32 * self.round,
                    -0.25 * self.high,
                    s as f32 * self.round,
                );
            }
            side.set(1, &ring, v3(0.0, -1.0, 0.0));
        } else {
            side.set(0, &[self.farthest(way)], V3::ZERO);
        }
    }

    fn bulk(&self) -> Bulk {
        let r2 = self.round * self.round;
        let size = HALF_TURN as f32 * r2 * self.high / 3.0;
        let across = size * (0.15 * r2 + 0.0375 * self.high * self.high);
        Bulk::even(size, v3(across, 0.3 * size * r2, across))
    }

    fn skin(&self, hear: &mut dyn FnMut([V3; 3])) {
        let mut foot = Side::default();
        self.side(v3(0.0, -1.0, 0.0), &mut foot);
        let (ring, tip) = (foot.corners(), v3(0.0, 0.75 * self.high, 0.0));
        for n in 0..ring.len() {
            let (a, b) = (ring[n], ring[(n + 1) % ring.len()]);
            hear([ring[0], a, b]);
            hear([b, a, tip]);
        }
    }
}

fn all() -> Vec<Shape> {
    vec![
        Shape::ball(0.7),
        Shape::Pill {
            half: 0.8,
            round: 0.3,
        },
        Shape::a_box(1.0, 2.0, 0.4),
        Shape::Other(Arc::new(Cone {
            high: 2.0,
            round: 0.8,
        })),
        Shape::Other(Arc::new(Barrel::new(0.6, 0.5).unwrap())),
        Shape::Other(Arc::new(Egg::new(v3(0.5, 0.3, 0.9)).unwrap())),
        Shape::Other(Arc::new(ramp(1.0, 0.8, 1.5))),
    ]
}

/// A ramp going up forwards, round the middle of its foot.
pub(crate) fn ramp(wide: f32, high: f32, deep: f32) -> Sided {
    let (w, d) = (0.5 * wide, 0.5 * deep);
    let corners = vec![
        v3(-w, 0.0, -d),
        v3(w, 0.0, -d),
        v3(w, 0.0, d),
        v3(-w, 0.0, d),
        v3(-w, high, d),
        v3(w, high, d),
    ];
    let sides = vec![
        vec![0, 1, 2, 3],
        vec![0, 4, 5, 1],
        vec![3, 2, 5, 4],
        vec![0, 3, 4],
        vec![1, 5, 2],
    ];
    Sided::new(corners, sides).unwrap()
}

#[test]
fn a_solid_that_wont_do_says_why() {
    let corners = |bend: f32| {
        vec![
            v3(0.0, 0.0, 0.0),
            v3(1.0, 0.0, 0.0),
            v3(0.0, 1.0, 0.0),
            v3(0.0, 0.0, 1.0),
            v3(bend, bend, bend),
        ]
    };
    let sides = vec![vec![0, 2, 1], vec![0, 3, 2], vec![0, 1, 3], vec![1, 2, 3]];
    let why = |c, s| Sided::new(c, s).unwrap_err().to_string();
    assert!(Sided::new(corners(0.1), sides.clone()).is_ok());
    assert!(why(corners(0.8), sides.clone()).contains("inwards"));
    assert!(why(corners(0.1), vec![vec![0, 9, 1]; 4]).contains("corners"));
    assert!(why(corners(0.1), vec![vec![0, 1, 1]; 4]).contains("no size"));
    let turned = sides.iter().map(|s| s.iter().rev().copied().collect());
    assert!(Sided::new(corners(0.1), turned.collect()).is_err());
    assert!(Barrel::new(0.0, 1.0).is_err() && Egg::new(V3::ZERO).is_err());
}

#[test]
fn every_shape_weighs_what_its_skin_holds() {
    for shape in all() {
        let mut inside = Inside::default();
        shape.solid().skin(&mut |three| inside.add(three));
        let (skin, told) = (inside.bulk(), shape.solid().bulk());
        assert!(
            (skin.size / told.size - 1.0).abs() < 0.05,
            "{shape:?}: {} is {}",
            told.size,
            skin.size
        );
        let off = (skin.middle - told.middle).length();
        assert!(off < 0.02, "{shape:?}: {:?}", skin.middle);
        for n in 0..3 {
            let share = skin.hard.0[n] / told.hard.0[n];
            assert!((share - 1.0).abs() < 0.08, "{shape:?} about {n}: {share}");
        }
    }
}

#[test]
fn every_side_faces_its_way_and_goes_round_it() {
    for shape in all() {
        let solid = shape.solid();
        for n in 0..500 {
            let n = n as f32;
            let way = v3((n * 0.9).sin(), (n * 0.37).cos(), (n * 1.7).sin()).unit_or(V3::UP);
            let mut side = Side::default();
            solid.side(way, &mut side);
            let far = solid.farthest(way).dot(way);
            let c = side.corners();
            assert!(!c.is_empty());
            assert!(c.iter().all(|p| p.dot(way) <= far + 1.0e-5));
            if side.is_flat() {
                assert!((side.out.length() - 1.0).abs() < 1.0e-5);
                let round = (c[1] - c[0]).cross(c[2] - c[1]);
                assert!(round.dot(side.out) > 0.0, "{shape:?}");
                let flat = c[0].dot(side.out);
                assert!(c.iter().all(|p| (p.dot(side.out) - flat).abs() < 1.0e-5));
            }
        }
    }
}

#[test]
fn bounds_hold_the_shape_and_no_more() {
    let turn = Turn::about(v3(1.0, 0.4, -0.3), 0.9).table();
    for shape in all() {
        let solid = shape.solid();
        let at = v3(5.0, -2.0, 1.0);
        let bounds = solid.bounds(at, &turn);
        let mut seen = Bounds::NONE;
        solid.skin(&mut |three| {
            for p in three {
                let p = at + turn.turn(p);
                seen = seen.with(&Bounds::new(p, p));
            }
        });
        assert!(bounds.grown(0.05).holds(&seen), "{shape:?}");
        assert!(seen.grown(0.12).holds(&bounds), "{shape:?}");
    }
}

#[test]
fn things_put_together_weigh_and_turn_as_one() {
    // A box cut in two is as hard to turn as whole.
    let whole = Shape::a_box(2.0, 1.0, 1.0).bulk();
    let half = Shape::a_box(1.0, 1.0, 1.0).bulk();
    let none = Turn::NONE.table();
    let both = half
        .stood(v3(-0.5, 0.0, 0.0), &none)
        .with(&half.stood(v3(0.5, 0.0, 0.0), &none));
    assert!((both.size - whole.size).abs() < 1.0e-6);
    assert!(both.middle.length() < 1.0e-6);
    for (a, b) in both.hard.0.iter().zip(whole.hard.0) {
        assert!((a - b).abs() < 1.0e-5, "{a} {b}");
    }
}

#[test]
fn a_turned_thing_s_own_ways_are_found_again() {
    let turn = Turn::about(v3(0.2, -1.0, 0.6), 1.3);
    let shape = Shape::a_box(1.0, 2.0, 0.4).bulk();
    let stood = shape.stood(V3::ZERO, &turn.table());
    let (ways, hard) = stood.main_ways();
    // Told back from its own ways, it's what it was.
    let back = S3::turned(&ways.table(), hard);
    for (a, b) in back.0.iter().zip(stood.hard.0) {
        assert!((a - b).abs() < 1.0e-5, "{a} {b}");
    }
    let mut had = shape.hard.0[..3].to_vec();
    let mut has = hard.three().to_vec();
    had.sort_by(f32::total_cmp);
    has.sort_by(f32::total_cmp);
    for (a, b) in had.iter().zip(has) {
        assert!((a - b).abs() < 1.0e-5);
    }
}

#[test]
fn shapes_that_wont_do_say_why() {
    for (shape, word) in [
        (Shape::ball(0.0), "ball"),
        (Shape::ball(f32::NAN), "ball"),
        (Shape::a_box(1.0, 0.0, 1.0), "box"),
        (
            Shape::Box {
                half: v3(1.0, 1.0, 0.2),
                rounded: 0.3,
            },
            "round",
        ),
    ] {
        let why = shape.check().unwrap_err().to_string();
        assert!(why.contains(word), "{why}");
    }
    assert!(all().iter().all(|s| s.check().is_ok()));
}
