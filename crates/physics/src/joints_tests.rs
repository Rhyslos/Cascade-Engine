use crate::body::{Body, Key, Kind, Part};
use crate::joints::{Hold, Joint, Motor, Spring};
use crate::maths::{Place, V2, v2};
use crate::shapes::Shape;
use crate::space::{Settings, Space};

const TICK: f32 = 1.0 / 60.0;

fn space() -> Space {
    Space::new(Settings::default())
}

fn put(space: &mut Space, key: Key, at: (f64, f64), size: (f32, f32)) {
    let body = Body {
        place: Place::new(at.0, at.1),
        ..Body::default()
    };
    space
        .put(key, body, vec![Part::new(Shape::boxed(v2(size.0, size.1)))])
        .unwrap();
}

fn joint(a: Option<Key>, b: Key, at_a: (f64, f64), at_b: (f32, f32), hold: Hold) -> Joint {
    Joint {
        a,
        b,
        at_a: Place::new(at_a.0, at_a.1),
        at_b: v2(at_b.0, at_b.1),
        angle: 0.0,
        hold,
        meet: false,
        breaks_at: None,
        breaks_twisted: None,
    }
}

fn run(space: &mut Space, seconds: f32) {
    for _ in 0..(seconds / TICK).round() as u32 {
        space.step(TICK);
    }
}

const PLAIN_PIN: Hold = Hold::Pin {
    limits: None,
    motor: None,
    spring: None,
};

#[test]
fn a_swing_keeps_swinging() {
    let mut s = space();
    put(&mut s, 1, (3.0, 0.0), (1.0, 1.0));
    assert!(s.put_joint(1, joint(None, 1, (0.0, 0.0), (-3.0, 0.0), PLAIN_PIN)));
    // Let go level, it swings up level on the other side.
    let mut farthest = 0.0_f64;
    for _ in 0..600 {
        s.step(TICK);
        farthest = farthest.min(s.state(1).unwrap().place.x);
        assert!(s.joint_now(1).unwrap().off < 0.01);
    }
    assert!(farthest < -2.9, "{farthest}");
    let state = s.state(1).unwrap();
    let speed = f64::from(state.moving.length_squared())
        + f64::from(state.turning * state.spinning * state.spinning);
    assert!(
        0.5 * speed + 50.0 * state.place.y > -8.0,
        "it's lost its swing: {state:?}"
    );
}

#[test]
fn a_pin_turns_no_farther_than_its_limits() {
    for (low, high) in [(-0.5, 0.3), (-3.5, 0.1)] {
        let mut s = space();
        put(&mut s, 1, (1.0, 0.0), (2.0, 0.3));
        let limits = Hold::Pin {
            limits: Some((low, high)),
            motor: None,
            spring: None,
        };
        s.put_joint(1, joint(None, 1, (0.0, 0.0), (-1.0, 0.0), limits));
        s.set_moving(1, V2::ZERO, -20.0);
        let mut least = 0.0_f32;
        for _ in 0..240 {
            s.step(TICK);
            least = least.min(s.joint_now(1).unwrap().angle);
        }
        assert!(least > low - 0.05, "{least} past {low}");
        if low > -1.5 {
            // It hangs on its limit.
            let now = s.joint_now(1).unwrap();
            assert!((now.angle - low).abs() < 0.01 && now.at_limit, "{now:?}");
        }
    }
}

#[test]
fn a_motor_turns_as_fast_as_its_set_if_its_strong_enough() {
    for (strength, turns) in [(1_000.0, true), (0.01, false)] {
        let mut s = space();
        put(&mut s, 1, (0.0, 0.0), (2.0, 2.0));
        let motor = Some(Motor {
            speed: 4.0,
            strength,
        });
        let hold = Hold::Pin {
            limits: None,
            motor,
            spring: None,
        };
        s.put_joint(1, joint(None, 1, (0.0, 0.0), (0.0, 0.0), hold));
        run(&mut s, 1.0);
        let spin = s.state(1).unwrap().spinning;
        assert_eq!((spin - 4.0).abs() < 0.01, turns, "{spin}");
        if turns {
            let angle = s.joint_now(1).unwrap().angle;
            assert!(
                (angle - 4.0).abs() < 0.1,
                "whole turns are counted: {angle}"
            );
        }
    }
}

#[test]
fn a_door_springs_back() {
    let mut s = space();
    let hold = Hold::Pin {
        limits: None,
        motor: None,
        spring: Some((
            Spring {
                hertz: 2.0,
                damping: 0.7,
            },
            0.0,
        )),
    };
    let body = Body {
        gravity: 0.0,
        place: Place::new(1.0, 0.0),
        ..Body::default()
    };
    s.put(1, body, vec![Part::new(Shape::boxed(v2(2.0, 0.2)))])
        .unwrap();
    s.put_joint(1, joint(None, 1, (0.0, 0.0), (-1.0, 0.0), hold));
    s.set_moving(1, v2(0.0, 5.0), 5.0);
    run(&mut s, 0.1);
    assert!(s.joint_now(1).unwrap().angle > 0.1);
    run(&mut s, 2.0);
    assert!(s.joint_now(1).unwrap().angle.abs() < 0.02);
}

#[test]
fn a_rope_goes_slack_and_a_rod_doesnt() {
    for (least, most) in [(0.0, 3.0), (3.0, 3.0)] {
        let mut s = space();
        let hold = Hold::Reach {
            least,
            most,
            spring: None,
            motor: None,
        };
        put(&mut s, 1, (0.0, -3.0), (0.5, 0.5));
        s.put_joint(1, joint(None, 1, (0.0, 0.0), (0.0, 0.0), hold));
        s.set_moving(1, v2(0.0, 12.0), 0.0);
        let mut shortest = 3.0_f32;
        let mut longest = 0.0_f32;
        for _ in 0..240 {
            s.step(TICK);
            let along = s.joint_now(1).unwrap().along;
            shortest = shortest.min(along);
            longest = longest.max(along);
        }
        assert!(longest < 3.02, "{longest}");
        assert_eq!(shortest < 2.0, least == 0.0, "{shortest}");
    }
}

#[test]
fn a_spring_hangs_where_its_pull_is_the_weight() {
    let mut s = space();
    let hertz = 2.0_f32;
    let hold = Hold::Reach {
        least: 0.0,
        most: 100.0,
        spring: Some((
            Spring {
                hertz,
                damping: 0.5,
            },
            2.0,
        )),
        motor: None,
    };
    put(&mut s, 1, (0.0, -2.0), (1.0, 1.0));
    s.put_joint(1, joint(None, 1, (0.0, 0.0), (0.0, 0.0), hold));
    run(&mut s, 5.0);
    let w = 2.0 * std::f32::consts::PI * hertz;
    let now = s.joint_now(1).unwrap();
    assert!((now.along - 2.0 - 50.0 / (w * w)).abs() < 0.02, "{now:?}");
    assert!((now.pull - 50.0).abs() < 1.0, "{now:?}");
}

#[test]
fn a_lift_on_a_slide_goes_up_to_its_stop() {
    let mut s = space();
    put(&mut s, 1, (0.0, 0.0), (2.0, 0.5));
    let hold = Hold::Slide {
        way: v2(0.0, 1.0),
        limits: Some((0.0, 4.0)),
        motor: Some(Motor {
            speed: 2.0,
            strength: 500.0,
        }),
        spring: None,
    };
    s.put_joint(1, joint(None, 1, (0.0, 0.0), (0.0, 0.0), hold));
    // Something on one end doesn't tip it.
    put(&mut s, 2, (0.8, 0.75), (0.8, 1.0));
    run(&mut s, 1.0);
    let half = s.joint_now(1).unwrap();
    assert!((half.along - 2.0).abs() < 0.1, "{half:?}");
    run(&mut s, 2.0);
    let top = s.joint_now(1).unwrap();
    assert!((top.along - 4.0).abs() < 0.02 && top.at_limit, "{top:?}");
    let state = s.state(1).unwrap();
    assert!(
        state.turn.s.abs() < 0.01 && state.place.x.abs() < 0.01,
        "{state:?}"
    );
    assert!((s.state(2).unwrap().place.y - 4.75).abs() < 0.03);
}

#[test]
fn a_cart_drives_on_its_wheels() {
    let mut s = space();
    let ground = Body {
        kind: Kind::Still,
        place: Place::new(0.0, -5.0),
        ..Body::default()
    };
    s.put(9, ground, vec![Part::new(Shape::boxed(v2(400.0, 10.0)))])
        .unwrap();
    put(&mut s, 1, (0.0, 1.2), (4.0, 0.6));
    for (key, x) in [(2, -1.3), (3, 1.3)] {
        let body = Body {
            place: Place::new(x, 0.5),
            ..Body::default()
        };
        let wheel = Shape::Round {
            at: V2::ZERO,
            radius: 0.5,
        };
        s.put(key, body, vec![Part::new(wheel)]).unwrap();
        let hold = Hold::Wheel {
            way: v2(0.0, 1.0),
            limits: Some((-0.3, 0.3)),
            spring: Some(Spring {
                hertz: 4.0,
                damping: 0.7,
            }),
            motor: Some(Motor {
                speed: -10.0,
                strength: 40.0,
            }),
        };
        s.put_joint(key, joint(Some(1), key, (x, -0.7), (0.0, 0.0), hold));
    }
    run(&mut s, 4.0);
    let cart = s.state(1).unwrap();
    assert!((cart.moving.x - 5.0).abs() < 0.3, "{cart:?}");
    assert!(cart.turn.s.abs() < 0.1 && cart.place.y > 0.8, "{cart:?}");
}

#[test]
fn a_weld_holds_things_as_one() {
    let mut s = space();
    put(&mut s, 1, (0.0, 0.0), (1.0, 1.0));
    put(&mut s, 2, (1.0, 0.0), (1.0, 1.0));
    let weld = Hold::Weld {
        gives: None,
        turns: None,
    };
    s.put_joint(1, joint(None, 1, (-0.5, 0.0), (-0.5, 0.0), weld));
    s.put_joint(2, joint(Some(1), 2, (0.5, 0.0), (-0.5, 0.0), weld));
    run(&mut s, 3.0);
    let end = s.state(2).unwrap();
    assert!(
        (end.place.x - 1.0).abs() < 0.02 && end.place.y.abs() < 0.05,
        "{end:?}"
    );
    // Its pull is their weight, and its twist their weight times how far.
    let now = s.joint_now(1).unwrap();
    assert!((now.pull - 100.0).abs() < 3.0, "{now:?}");
    assert!((now.twist - 100.0).abs() < 5.0, "{now:?}");
}

#[test]
fn a_pull_is_no_stronger_than_its_set() {
    for (weight, lifts) in [(1.0, true), (4.0, false)] {
        let mut s = space();
        let ground = Body {
            kind: Kind::Still,
            place: Place::new(0.0, -1.0),
            ..Body::default()
        };
        s.put(9, ground, vec![Part::new(Shape::boxed(v2(40.0, 1.0)))])
            .unwrap();
        let mut part = Part::new(Shape::boxed(v2(1.0, 1.0)));
        part.weight = weight;
        s.put(1, Body::default(), vec![part]).unwrap();
        let hold = Hold::Pull {
            spring: Spring {
                hertz: 5.0,
                damping: 1.0,
            },
            strength: 100.0,
            twist: 0.0,
        };
        s.put_joint(1, joint(None, 1, (0.0, 3.0), (0.0, 0.0), hold));
        run(&mut s, 2.0);
        let y = s.state(1).unwrap().place.y;
        assert_eq!(y > 2.5, lifts, "{y}");
    }
}

#[test]
fn joints_break_when_pulled_too_hard() {
    let mut s = space();
    put(&mut s, 1, (0.0, -2.0), (1.0, 1.0));
    let rope = Hold::Reach {
        least: 0.0,
        most: 2.0,
        spring: None,
        motor: None,
    };
    let mut held = joint(None, 1, (0.0, 0.0), (0.0, 0.0), rope);
    held.breaks_at = Some(80.0);
    s.put_joint(7, held);
    run(&mut s, 1.0);
    assert!(s.joint(7).is_some(), "it holds the crate's own weight");
    put(&mut s, 2, (0.0, 1.0), (1.0, 1.0));
    let mut broke = Vec::new();
    for _ in 0..120 {
        broke.extend(s.step(TICK).broke.iter().copied());
    }
    assert_eq!(broke, [7]);
    assert!(s.joint(7).is_none());
    assert!(s.state(1).unwrap().place.y < -10.0);
}

#[test]
fn a_joint_out_of_place_closes_gently() {
    for hold in [
        PLAIN_PIN,
        Hold::Weld {
            gives: None,
            turns: None,
        },
        Hold::Slide {
            way: v2(1.0, 0.0),
            limits: Some((0.0, 0.0)),
            motor: None,
            spring: None,
        },
        Hold::Reach {
            least: 0.0,
            most: 0.1,
            spring: None,
            motor: None,
        },
    ] {
        let mut s = Space::new(Settings {
            gravity: V2::ZERO,
            ..Settings::default()
        });
        put(&mut s, 1, (1.0, 1.0), (1.0, 1.0));
        s.put_joint(1, joint(None, 1, (0.0, 0.0), (0.0, 0.0), hold));
        let mut fastest = 0.0_f32;
        for _ in 0..180 {
            s.step(TICK);
            fastest = fastest.max(s.state(1).unwrap().moving.length());
        }
        let state = s.state(1).unwrap();
        assert!(fastest < 4.5, "{hold:?} goes at {fastest}");
        assert!(
            state.place.seen_from(Place::default()).length() < 0.12,
            "{hold:?}: {state:?}"
        );
    }
}

#[test]
fn whats_taken_away_takes_its_joints() {
    let mut s = space();
    put(&mut s, 1, (0.0, 0.0), (1.0, 1.0));
    put(&mut s, 2, (2.0, 0.0), (1.0, 1.0));
    assert!(s.put_joint(4, joint(Some(1), 2, (1.0, 0.0), (-1.0, 0.0), PLAIN_PIN)));
    assert!(!s.put_joint(5, joint(Some(1), 3, (1.0, 0.0), (-1.0, 0.0), PLAIN_PIN)));
    s.remove(1);
    assert_eq!(s.step(TICK).broke, [4]);
    assert_eq!(s.counts().joints, 0);
}

const STIFF: Hold = Hold::Weld {
    gives: None,
    turns: None,
};

#[test]
fn whats_locked_hangs_well_by_a_joint_off_its_middle() {
    for (across, up, turn) in [
        (true, false, false),
        (false, true, false),
        (false, false, true),
        (true, false, true),
        (false, true, true),
        (true, true, false),
        (true, true, true),
    ] {
        for hold in [PLAIN_PIN, STIFF] {
            let mut s = space();
            put(&mut s, 1, (0.0, 0.0), (1.0, 1.0));
            let body = Body {
                place: Place::new(2.0, 0.5),
                lock_across: across,
                lock_up: up,
                lock_turn: turn,
                ..Body::default()
            };
            let part = Part::new(Shape::boxed(v2(1.0, 1.0)));
            s.put(2, body, vec![part]).unwrap();
            // Pinned at a corner, and to the world by the other.
            assert!(s.put_joint(1, joint(Some(1), 2, (0.5, 0.5), (-1.5, 0.0), hold)));
            assert!(s.put_joint(2, joint(None, 1, (-0.5, 0.5), (-0.5, 0.5), PLAIN_PIN)));
            for tick in 0..900 {
                if tick == 200 {
                    s.push(1, v2(30.0, 20.0), None, true);
                }
                s.step(TICK);
                for key in [1, 2] {
                    let is = s.state(key).unwrap();
                    let far = is.place.x.abs().max(is.place.y.abs());
                    let locks = (across, up, turn);
                    assert!(
                        is.moving.length() < 60.0 && far < 10.0,
                        "{locks:?} {tick}: {is:?}"
                    );
                }
                let is = s.state(2).unwrap();
                assert!(!across || is.place.x == 2.0);
                assert!(!up || is.place.y == 0.5);
            }
        }
    }
}
