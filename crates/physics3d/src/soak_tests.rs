use crate::body::{Body, Kind, Part};
use crate::joints::{Hold, Joint, Motor, Spring};
use crate::maths::{Place, Turn, V3, v3};
use crate::shapes::Shape;
use crate::shapes::tests::ramp;
use crate::solids::Barrel;
use crate::space::{Settings, Space};
use crate::touching::tests::Thrown;
use std::collections::BTreeSet;
use std::sync::Arc;

fn any_part(r: &mut Thrown) -> Part {
    let shape = match r.below(5) {
        3 => Shape::Other(Arc::new(
            Barrel::new(r.from(0.05, 1.0), r.from(0.05, 0.8)).unwrap(),
        )),
        4 => Shape::Other(Arc::new(ramp(
            r.from(0.1, 2.0),
            r.from(0.1, 2.0),
            r.from(0.1, 2.0),
        ))),
        0 => Shape::ball(r.from(0.1, 0.8)),
        1 => Shape::Pill {
            half: r.from(0.05, 1.0),
            round: r.from(0.1, 0.4),
        },
        _ => Shape::a_box(r.from(0.05, 2.0), r.from(0.05, 2.0), r.from(0.05, 2.0)),
    };
    let mut part = Part::new(shape);
    part.at = v3(r.from(-0.4, 0.4), r.from(-0.4, 0.4), 0.0);
    part.turn = r.turn();
    part.surface.bounce = [0.0, 0.0, 0.5, 1.0][r.below(4) as usize];
    part.surface.grip = r.from(0.0, 1.0);
    if r.below(4) == 0 {
        part.surface.along = v3(3.0, 0.0, 0.0);
    }
    part.weight = r.from(0.2, 5.0);
    part
}

fn any_way(r: &mut Thrown, far: f32) -> V3 {
    v3(r.from(-far, far), r.from(-far, far), r.from(-far, far))
}

fn any_body(r: &mut Thrown) -> Body {
    let lock = |r: &mut Thrown| r.below(8) == 0;
    Body {
        kind: [
            Kind::Falls,
            Kind::Falls,
            Kind::Falls,
            Kind::Moved,
            Kind::Still,
        ][r.below(5) as usize],
        place: Place::at(v3(r.from(-6.0, 6.0), r.from(0.0, 12.0), r.from(-6.0, 6.0))),
        turn: r.turn(),
        moving: any_way(r, 20.0),
        spinning: any_way(r, 20.0),
        locks: [lock(r), lock(r), lock(r)],
        turn_locks: [lock(r), lock(r), lock(r)],
        fast: r.below(6) == 0,
        family: r.below(4),
        ..Body::default()
    }
}

/// Any joint of `key`, to another or to the world.
fn any_joint(r: &mut Thrown, key: u64) -> Joint {
    let two = |r: &mut Thrown| (-r.from(0.0, 2.0), r.from(0.0, 2.0));
    let spring = |r: &mut Thrown| {
        (r.below(2) == 0).then(|| Spring {
            hertz: r.from(0.2, 12.0),
            damping: r.from(0.0, 2.0),
        })
    };
    let motor = |r: &mut Thrown| {
        (r.below(2) == 0).then(|| Motor {
            speed: r.from(-20.0, 20.0),
            strength: r.from(0.0, 200.0),
        })
    };
    let limits = (r.below(2) == 0).then(|| two(r));
    let (springs, motor) = (spring(r), motor(r));
    let hold = match r.below(7) {
        0 => Hold::Ball {
            swings: (r.below(2) == 0).then(|| r.from(0.0, 3.0)),
            twists: limits,
            stiff: r.from(0.0, 5.0),
        },
        1 => Hold::Hinge {
            limits,
            motor,
            spring: springs.map(|s| (s, 0.5)),
        },
        2 => Hold::Reach {
            least: r.from(0.0, 1.0),
            most: r.from(1.0, 4.0),
            spring: springs.map(|s| (s, 1.0)),
            motor,
        },
        3 => Hold::Slide {
            limits,
            motor,
            spring: springs.map(|s| (s, 0.5)),
        },
        4 => Hold::Wheel {
            limits,
            spring: springs,
            motor,
            steers: r.from(-1.0, 1.0),
        },
        5 => Hold::Weld {
            gives: springs,
            turns: springs,
        },
        _ => Hold::Pull {
            spring: Spring {
                hertz: 5.0,
                damping: 1.0,
            },
            strength: r.from(0.0, 500.0),
            twist: r.from(0.0, 50.0),
        },
    };
    let (at_a, at_b) = (any_way(r, 3.0), any_way(r, 1.0));
    Joint {
        a: (r.below(3) > 0).then(|| 1 + r.below(40)),
        b: key,
        at_a: Place::at(at_a),
        at_b,
        turn_a: r.turn(),
        turn_b: r.turn(),
        hold,
        meet: r.below(2) == 0,
        breaks_at: (r.below(3) == 0).then_some(500.0),
        breaks_twisted: None,
    }
}

/// Everything a game may ask, in any order: nothing's ever lost, never out of
/// bounds, and what's told adds up.
#[test]
fn anything_done_in_any_order_keeps_everything_whole() {
    for seed in 0..12 {
        let mut r = Thrown(1_000 + seed);
        let mut space = Space::new(Settings::default());
        let ground = Body {
            kind: Kind::Still,
            place: Place::new(0.0, -5.0, 0.0),
            ..Body::default()
        };
        let slab = Part::new(Shape::a_box(200.0, 10.0, 200.0));
        space.put(0, ground, vec![slab]).unwrap();
        let mut together: BTreeSet<(u64, u64)> = BTreeSet::new();
        for tick in 0..900 {
            for _ in 0..r.below(3) {
                let key = 1 + r.below(40);
                let at = space.state(key).map(|s| s.middle);
                match r.below(17) {
                    14 | 15 => {
                        let joint = any_joint(&mut r, key);
                        space.put_joint(r.below(20), joint);
                    }
                    16 => {
                        space.take_joint(r.below(20));
                    }
                    0..=3 => {
                        let parts = (0..1 + r.below(3)).map(|_| any_part(&mut r)).collect();
                        let body = any_body(&mut r);
                        space.put(key, body, parts).unwrap();
                    }
                    4 => {
                        space.remove(key);
                    }
                    5 => space.knock(key, any_way(&mut r, 30.0), at),
                    6 => space.push(key, any_way(&mut r, 100.0), at),
                    7 => space.twist(key, any_way(&mut r, 30.0)),
                    8 => space.spin(key, any_way(&mut r, 5.0)),
                    9 => space.hold(key, r.below(2) == 0),
                    10 => space.place(key, Place::at(any_way(&mut r, 5.0)), r.turn()),
                    11 => space.remake(key, |b| {
                        b.kind = [Kind::Falls, Kind::Moved][usize::from(b.kind == Kind::Falls)];
                    }),
                    12 => space.wake(key),
                    _ => space.resurface(key, |_, s| s.grip = 0.9),
                }
            }
            for key in 1..=40 {
                if space.made(key).is_some_and(|b| b.kind == Kind::Moved) && r.below(3) == 0 {
                    let place = space.state(key).unwrap().place;
                    let to = place.moved(any_way(&mut r, 0.2));
                    space.glide(key, to, Turn::about(V3::UP, r.from(-0.1, 0.1)));
                }
            }
            let report = space.step(1.0 / 60.0).clone();
            assert!(report.lost.is_empty(), "{seed} {tick}: {:?}", report.lost);
            for pair in &report.ended {
                assert!(together.remove(pair), "{seed} {tick}: {pair:?} never began");
            }
            for pair in &report.began {
                assert!(
                    together.insert(*pair),
                    "{seed} {tick}: {pair:?} began twice"
                );
            }
            for key in space.keys().collect::<Vec<_>>() {
                let s = space.state(key).unwrap();
                let whole = s.turn.v.length_squared() + s.turn.w * s.turn.w;
                assert!((whole - 1.0).abs() < 1.0e-4, "{seed} {tick} {key}: {s:?}");
                let made = space.made(key).unwrap();
                let by_hand = made.kind == Kind::Moved;
                assert!(
                    by_hand || s.moving.length() < 401.0,
                    "{seed} {tick} {key}: {s:?} {made:?}"
                );
                assert!(s.middle.is_finite());
            }
        }
        for (a, b) in &together {
            assert!(
                space.touching(*a).contains(b),
                "{seed}: {a} and {b} are told to touch"
            );
        }
    }
}
