use super::*;
use crate::body::{Body, Kind, Part};
use crate::maths::v3;
use crate::shapes::Shape;
use crate::space::{Settings, Space};

const TICK: f32 = 1.0 / 60.0;
const PULL: f32 = 20.0;

fn a_box(space: &mut Space, key: Key, size: V3, at: V3, kind: Kind) {
    let body = Body {
        kind,
        place: Place::at(at),
        ..Body::default()
    };
    let shape = Shape::a_box(size.x, size.y, size.z);
    space.put(key, body, vec![Part::new(shape)]).unwrap();
}

/// A joint between a place in the world, or on `a`, and `at_b` on `b`.
fn joint(a: Option<Key>, b: Key, at_a: V3, at_b: V3, hold: Hold) -> Joint {
    Joint {
        a,
        b,
        at_a: Place::at(at_a),
        at_b,
        turn_a: Turn::NONE,
        turn_b: Turn::NONE,
        hold,
        meet: false,
        breaks_at: None,
        breaks_twisted: None,
    }
}

const BALL: Hold = Hold::Ball {
    swings: None,
    twists: None,
    stiff: 0.0,
};

fn run(space: &mut Space, seconds: f32) {
    for _ in 0..(seconds / TICK).round() as u32 {
        space.step(TICK);
    }
}

fn at(space: &Space, key: Key) -> V3 {
    space.state(key).unwrap().place.near()
}

/// All the energy of `keys`, which are boxes measuring `size`.
fn energy(space: &Space, keys: &[Key], size: V3) -> f64 {
    let each = |key: &Key| {
        let s = space.state(*key).unwrap();
        let own = s.turn.back(s.spinning);
        let d = v3(
            size.y * size.y + size.z * size.z,
            size.x * size.x + size.z * size.z,
            size.x * size.x + size.y * size.y,
        );
        let spins = own.each_by(own).dot(d) / 12.0;
        let goes = 0.5 * (s.moving.length_squared() + spins) * s.weight;
        f64::from(goes) + f64::from(s.weight * PULL) * s.middle.y
    };
    keys.iter().map(each).sum()
}

#[test]
fn a_thin_double_pendulum_keeps_its_energy_for_a_minute() {
    let mut space = Space::new(Settings::default());
    let size = v3(1.0, 0.05, 0.05);
    a_box(&mut space, 1, size, v3(0.5, 0.0, 0.0), Kind::Falls);
    a_box(&mut space, 2, size, v3(1.5, 0.0, 0.0), Kind::Falls);
    let end = v3(0.5, 0.0, 0.0);
    assert!(space.put_joint(1, joint(None, 1, V3::ZERO, -end, BALL)));
    assert!(space.put_joint(2, joint(Some(1), 2, end, -end, BALL)));
    // Not all in one plane.
    space.set_moving(2, v3(0.0, 0.0, 2.0), V3::ZERO);
    let weight = f64::from(space.state(1).unwrap().weight * PULL);
    let low = -weight * 2.0;
    let began = energy(&space, &[1, 2], size) - low;
    let mut most_seen: f64 = 0.0;
    for _ in 0..3600 {
        space.step(TICK);
        most_seen = most_seen.max((energy(&space, &[1, 2], size) - low) / began);
        assert!(space.joint_now(2).unwrap().off < 0.01);
    }
    let left = (energy(&space, &[1, 2], size) - low) / began;
    assert!(
        left > 0.8 && most_seen < 1.02,
        "{left}, at most {most_seen}"
    );
}

#[test]
fn a_chain_holds_a_hundred_times_a_links_weight_and_comes_to_rest() {
    let mut space = Space::new(Settings::default());
    let link = v3(0.4, 0.1, 0.1);
    let end = v3(0.2, 0.0, 0.0);
    for n in 0..30 {
        let mid = v3(0.2 + 0.4 * n as f32, 0.0, 0.0);
        a_box(&mut space, n + 1, link, mid, Kind::Falls);
        let (a, at_a) = if n == 0 {
            (None, V3::ZERO)
        } else {
            (Some(n), end)
        };
        space.put_joint(n + 1, joint(a, n + 1, at_a, -end, BALL));
    }
    let weight = space.state(1).unwrap().weight;
    let body = Body {
        place: Place::at(v3(12.5, 0.0, 0.0)),
        weight: Some(100.0 * weight),
        ..Body::default()
    };
    space
        .put(99, body, vec![Part::new(Shape::ball(0.5))])
        .unwrap();
    space.put_joint(99, joint(Some(30), 99, end, v3(-0.5, 0.0, 0.0), BALL));
    let mut worst: f32 = 0.0;
    for _ in 0..600 {
        space.step(TICK);
        for key in (1..=30).chain([99]) {
            worst = worst.max(space.joint_now(key).unwrap().off);
        }
    }
    assert!(worst < 0.06, "swinging, {worst} apart at most");
    space.remake(99, |b| b.slows = 3.0);
    run(&mut space, 30.0);
    for key in (1..=30).chain([99]) {
        let now = space.joint_now(key).unwrap();
        assert!(now.off < 0.02, "{key}: {}", now.off);
    }
    let low = at(&space, 99);
    assert!((low.y + 12.5).abs() < 0.3 && low.x.abs() < 0.3, "{low:?}");
    let pull = space.joint_now(1).unwrap().pull;
    let all = 130.0 * weight * PULL;
    assert!((pull / all - 1.0).abs() < 0.05, "{pull} of {all}");
}

#[test]
fn a_door_turns_on_its_hinge_stops_at_its_limits_and_shuts_itself() {
    let mut space = Space::new(Settings::default());
    a_box(
        &mut space,
        1,
        v3(1.0, 2.0, 0.05),
        v3(0.5, 1.0, 0.0),
        Kind::Falls,
    );
    let side = v3(-0.5, 0.0, 0.0);
    let limits = Some((-1.5, 0.3));
    let hinge = |spring, motor| Hold::Hinge {
        limits,
        motor,
        spring,
    };
    space.put_joint(
        1,
        joint(None, 1, v3(0.0, 1.0, 0.0), side, hinge(None, None)),
    );
    // Turned about up, x goes towards -z: a push that way opens it.
    space.knock(1, v3(0.0, 0.0, -0.3), Some(Place::at(v3(1.0, 1.0, 0.0))));
    let mut most: f32 = 0.0;
    for _ in 0..240 {
        space.step(TICK);
        let now = space.joint_now(1).unwrap();
        most = most.max(now.angle);
        assert!(now.off < 0.003, "{}", now.off);
        let up = space.state(1).unwrap().turn.turn(V3::UP);
        assert!(up.y > 0.999_9, "it stays upright: {up:?}");
    }
    assert!((most - 0.3).abs() < 0.03, "{most}");
    let spring = Spring {
        hertz: 0.8,
        damping: 1.0,
    };
    space.change_joint(1, |j| j.hold = hinge(Some((spring, 0.0)), None));
    run(&mut space, 0.4);
    let shuts = space.joint_now(1).unwrap().angle;
    assert!(shuts.abs() < 0.8, "{shuts}");
    run(&mut space, 5.0);
    let shut = space.joint_now(1).unwrap().angle;
    assert!(shut.abs() < 0.012, "{shut}");
    assert!(!space.state(1).unwrap().awake, "it sleeps shut");
    // A motor takes it round to its other limit, and holds it there.
    let motor = Motor {
        speed: -2.0,
        strength: 5.0,
    };
    space.change_joint(1, |j| j.hold = hinge(None, Some(motor)));
    run(&mut space, 0.5);
    let half = space.joint_now(1).unwrap().angle;
    assert!((half + 1.0).abs() < 0.1, "{half}");
    run(&mut space, 2.0);
    let shut = space.joint_now(1).unwrap().angle;
    assert!((shut + 1.5).abs() < 0.02, "{shut}");
}

#[test]
fn a_mill_goes_round_and_round_and_its_turns_are_counted() {
    let mut space = Space::new(Settings {
        gravity: V3::ZERO,
        ..Settings::default()
    });
    a_box(
        &mut space,
        1,
        v3(4.0, 0.2, 0.4),
        v3(3.0, 5.0, 1.0),
        Kind::Falls,
    );
    // A hinge that lies along the world's z.
    let lies = walks_to(V3::UP, v3(0.0, 0.0, 1.0));
    let motor = Motor {
        speed: 6.0,
        strength: 100.0,
    };
    let hold = Hold::Hinge {
        limits: None,
        motor: Some(motor),
        spring: None,
    };
    let made = Joint {
        turn_a: lies,
        turn_b: lies,
        ..joint(None, 1, v3(3.0, 5.0, 1.0), V3::ZERO, hold)
    };
    space.put_joint(1, made);
    run(&mut space, 10.0);
    let now = space.joint_now(1).unwrap();
    assert!((now.angle - 60.0).abs() < 0.6, "{}", now.angle);
    let spin = space.state(1).unwrap().spinning;
    assert!((spin - v3(0.0, 0.0, 6.0)).length() < 0.05, "{spin:?}");
    // Joined anew, it knows how far it had gone.
    let made = space.joint(1).unwrap().clone();
    space.put_joint(1, made);
    space.recall_joint(1, now.angle);
    assert!((space.joint_now(1).unwrap().angle - now.angle).abs() < 0.001);
}

/// The turn that takes the way `from` to the way `to`.
fn walks_to(from: V3, to: V3) -> Turn {
    crate::walker::upright(from, to)
}

#[test]
fn a_rope_lets_it_nearer_and_no_farther_a_rod_neither_and_a_spring_swings() {
    let mut space = Space::new(Settings::default());
    let reach = |least: f32, most: f32, spring| Hold::Reach {
        least,
        most,
        spring,
        motor: None,
    };
    let spring = Spring {
        hertz: 1.0,
        damping: 0.2,
    };
    let all = [
        (1, reach(0.0, 3.0, None)),
        (2, reach(3.0, 3.0, None)),
        (3, reach(0.0, 100.0, Some((spring, 3.0)))),
    ];
    for (key, hold) in all {
        let x = 5.0 * key as f32;
        a_box(
            &mut space,
            key,
            v3(0.5, 0.5, 0.5),
            v3(x, -3.0, 0.0),
            Kind::Falls,
        );
        space.put_joint(key, joint(None, key, v3(x, 0.0, 0.0), V3::ZERO, hold));
        space.set_moving(key, v3(0.0, 6.0, 0.0), V3::ZERO);
    }
    let mut highest = [f32::MIN; 4];
    let mut lowest = [f32::MAX; 4];
    for _ in 0..180 {
        space.step(TICK);
        for key in 1..=3 {
            let y = at(&space, key).y;
            let n = key as usize;
            highest[n] = highest[n].max(y);
            lowest[n] = lowest[n].min(y);
        }
    }
    assert!(
        highest[1] > -2.2 && lowest[1] > -3.03,
        "{highest:?} {lowest:?}"
    );
    assert!(
        highest[2] < -2.98 && lowest[2] > -3.02,
        "{highest:?} {lowest:?}"
    );
    // Hung on the spring, the half a metre its weight stretches it.
    run(&mut space, 12.0);
    let hangs = at(&space, 3).y;
    let sinks = PULL / (2.0 * std::f32::consts::PI).powi(2);
    assert!((hangs + 3.0 + sinks).abs() < 0.03, "{hangs}, {sinks}");
}

#[test]
fn a_lift_slides_up_its_rail_without_turning_and_stops_at_its_end() {
    let mut space = Space::new(Settings::default());
    a_box(
        &mut space,
        1,
        v3(2.0, 0.2, 2.0),
        v3(0.0, 0.0, 0.0),
        Kind::Falls,
    );
    a_box(
        &mut space,
        2,
        v3(0.5, 0.5, 0.5),
        v3(0.7, 0.36, 0.7),
        Kind::Falls,
    );
    let motor = Motor {
        speed: 1.0,
        strength: 100.0,
    };
    let hold = Hold::Slide {
        limits: Some((0.0, 3.0)),
        motor: Some(motor),
        spring: None,
    };
    space.put_joint(1, joint(None, 1, V3::ZERO, V3::ZERO, hold));
    run(&mut space, 2.0);
    let lift = space.state(1).unwrap();
    let is = lift.place.near();
    assert!((is.y - 2.0).abs() < 0.05, "{is:?}");
    assert!(is.x.abs() + is.z.abs() < 0.002, "{is:?}");
    let up = lift.turn.turn(V3::UP);
    assert!(
        up.y > 0.999_99,
        "though what's on it is in a corner: {up:?}"
    );
    run(&mut space, 2.0);
    let now = space.joint_now(1).unwrap();
    assert!((now.along - 3.0).abs() < 0.01 && now.at_limit, "{now:?}");
    assert!((at(&space, 2).y - 3.35).abs() < 0.02);
}

#[test]
fn an_arm_swings_as_far_as_its_shoulder_lets_it_and_twists_no_farther() {
    let mut space = Space::new(Settings::default());
    // It stands straight up on its joint, and falls over.
    a_box(
        &mut space,
        1,
        v3(0.2, 1.0, 0.2),
        v3(0.0, 0.5, 0.0),
        Kind::Falls,
    );
    let low = v3(0.0, -0.5, 0.0);
    let hold = |stiff| Hold::Ball {
        swings: Some(0.8),
        twists: Some((-0.4, 0.2)),
        stiff,
    };
    space.put_joint(1, joint(None, 1, V3::ZERO, low, hold(0.0)));
    space.set_moving(1, V3::ZERO, v3(0.7, 3.0, 0.4));
    let (mut leans, mut twists): (f32, f32) = (0.0, 0.0);
    for _ in 0..300 {
        space.step(TICK);
        let now = space.joint_now(1).unwrap();
        leans = leans.max(now.leans);
        twists = twists.max(now.angle);
        assert!(now.off < 0.005);
    }
    assert!((leans - 0.8).abs() < 0.03, "{leans}");
    assert!((twists - 0.2).abs() < 0.03, "{twists}");
    // Stiff enough, it stands wherever it's put.
    let weight = space.state(1).unwrap().weight;
    space.change_joint(1, |j| j.hold = hold(weight * PULL));
    space.place(1, Place::at(v3(0.0, 0.5, 0.0)), Turn::NONE);
    space.set_moving(1, V3::ZERO, v3(0.2, 0.0, 0.0));
    run(&mut space, 2.0);
    assert!(space.joint_now(1).unwrap().leans < 0.05);
}

#[test]
fn a_welded_beam_stands_out_and_breaks_when_its_loaded() {
    let mut space = Space::new(Settings::default());
    let weld = Hold::Weld {
        gives: None,
        turns: None,
    };
    let half = v3(0.5, 0.0, 0.0);
    for n in 0..4 {
        let mid = v3(0.5 + n as f32, 0.0, 0.0);
        a_box(&mut space, n + 1, v3(1.0, 0.2, 0.2), mid, Kind::Falls);
        let (a, at_a) = if n == 0 {
            (None, V3::ZERO)
        } else {
            (Some(n), half)
        };
        let made = Joint {
            breaks_twisted: Some(12.0),
            ..joint(a, n + 1, at_a, -half, weld)
        };
        space.put_joint(n + 1, made);
    }
    run(&mut space, 3.0);
    let end = at(&space, 4);
    assert!(end.y > -0.06, "it hardly bends: {end:?}");
    // Its own weight at its root: 4 pieces of 0.04, 2 out in the middle.
    let twist = space.joint_now(1).unwrap().twist;
    assert!((twist - 0.16 * PULL * 2.0).abs() < 0.4, "{twist}");
    a_box(
        &mut space,
        9,
        v3(0.6, 0.6, 0.6),
        v3(3.6, 0.5, 0.0),
        Kind::Falls,
    );
    let mut broke = Vec::new();
    for _ in 0..60 {
        broke.extend(space.step(TICK).broke.iter().copied());
    }
    assert_eq!(broke, [1], "at its root, once");
    assert!(space.joint(1).is_none() && at(&space, 1).y < -2.0);
}

#[test]
fn a_cart_drives_springs_and_steers() {
    let mut space = Space::new(Settings::default());
    a_box(
        &mut space,
        1,
        v3(100.0, 1.0, 100.0),
        v3(0.0, -0.5, 0.0),
        Kind::Still,
    );
    a_box(
        &mut space,
        2,
        v3(1.2, 0.3, 2.4),
        v3(0.0, 0.7, 0.0),
        Kind::Falls,
    );
    let wheel = |speed: f32, steers: f32| Hold::Wheel {
        limits: Some((-0.2, 0.2)),
        spring: Some(Spring {
            hertz: 3.0,
            damping: 0.7,
        }),
        motor: Some(Motor {
            speed,
            strength: 3.0,
        }),
        steers,
    };
    let places = [(-0.8, 0.9), (0.8, 0.9), (-0.8, -0.9), (0.8, -0.9)];
    for (n, (x, z)) in places.into_iter().enumerate() {
        let key = 3 + n as Key;
        let body = Body {
            place: Place::at(v3(x, 0.4, z)),
            ..Body::default()
        };
        let mut part = Part::new(Shape::ball(0.4));
        part.surface.grip = 1.0;
        space.put(key, body, vec![part]).unwrap();
        let made = joint(Some(2), key, v3(x, -0.3, z), V3::ZERO, wheel(0.0, 0.0));
        space.put_joint(key, made);
    }
    run(&mut space, 2.0);
    assert!((at(&space, 2).y - 0.56).abs() < 0.05, "{:?}", at(&space, 2));
    for key in 3..7 {
        space.change_joint(key, |j| j.hold = wheel(12.0, 0.0));
    }
    run(&mut space, 4.0);
    let there = at(&space, 2);
    // Turned about x, up goes towards z: it drives forwards.
    assert!(there.z > 9.0 && there.x.abs() < 0.3, "{there:?}");
    for key in 3..5 {
        space.change_joint(key, |j| j.hold = wheel(12.0, 0.4));
    }
    run(&mut space, 2.0);
    let ahead = space.state(2).unwrap().turn.turn(v3(0.0, 0.0, 1.0));
    assert!(ahead.x > 0.3, "it turns right: {ahead:?}");
    assert!(ahead.y.abs() < 0.2, "on its wheels: {ahead:?}");
}

#[test]
fn begun_a_metre_apart_it_closes_gently_and_whats_joined_sleeps_and_wakes_together() {
    let mut space = Space::new(Settings {
        gravity: V3::ZERO,
        ..Settings::default()
    });
    let size = v3(0.5, 0.5, 0.5);
    a_box(&mut space, 1, size, V3::ZERO, Kind::Falls);
    a_box(&mut space, 2, size, v3(2.0, 0.0, 0.0), Kind::Falls);
    let side = v3(0.25, 0.0, 0.0);
    space.put_joint(1, joint(Some(1), 2, side, -side, BALL));
    let mut fastest: f32 = 0.0;
    for _ in 0..60 {
        space.step(TICK);
        fastest = fastest.max(space.state(1).unwrap().moving.length());
    }
    assert!(fastest < 3.2, "{fastest}");
    assert!(space.joint_now(1).unwrap().off < 0.02);
    for key in [1, 2] {
        space.set_moving(key, V3::ZERO, V3::ZERO);
    }
    run(&mut space, 4.0);
    assert!(!space.state(1).unwrap().awake && !space.state(2).unwrap().awake);
    space.knock(1, v3(-0.3, 0.0, 0.0), None);
    run(&mut space, 0.1);
    assert!(space.state(2).unwrap().moving.x < -0.5, "it's drawn along");
    // Taken out, what held it is told.
    space.remove(2);
    assert_eq!(space.step(TICK).broke, [1]);
}

#[test]
fn what_a_pull_holds_follows_and_is_stopped_by_a_wall() {
    let mut space = Space::new(Settings::default());
    a_box(
        &mut space,
        1,
        v3(1.0, 6.0, 6.0),
        v3(3.0, 0.0, 0.0),
        Kind::Still,
    );
    a_box(&mut space, 2, v3(0.5, 0.5, 0.5), V3::ZERO, Kind::Falls);
    let pull = Hold::Pull {
        spring: Spring {
            hertz: 6.0,
            damping: 1.0,
        },
        strength: 20.0,
        twist: 5.0,
    };
    space.put_joint(1, joint(None, 2, V3::ZERO, V3::ZERO, pull));
    run(&mut space, 0.5);
    assert!(at(&space, 2).length() < 0.05, "held up");
    space.change_joint(1, |j| j.at_a = Place::at(v3(1.5, 1.0, 0.0)));
    run(&mut space, 1.0);
    assert!((at(&space, 2) - v3(1.5, 1.0, 0.0)).length() < 0.05);
    space.change_joint(1, |j| j.at_a = Place::at(v3(6.0, 1.0, 0.0)));
    run(&mut space, 2.0);
    let is = at(&space, 2);
    assert!((is.x - 2.25).abs() < 0.03, "the wall stops it: {is:?}");
}

#[test]
fn what_moves_by_itself_takes_what_hangs_on_it_along() {
    let mut space = Space::new(Settings::default());
    a_box(
        &mut space,
        1,
        v3(1.0, 0.2, 1.0),
        v3(0.0, 5.0, 0.0),
        Kind::Moved,
    );
    a_box(
        &mut space,
        2,
        v3(0.3, 0.3, 0.3),
        v3(0.0, 3.0, 0.0),
        Kind::Falls,
    );
    let rope = Hold::Reach {
        least: 0.0,
        most: 2.0,
        spring: None,
        motor: None,
    };
    space.put_joint(1, joint(Some(1), 2, V3::ZERO, V3::ZERO, rope));
    run(&mut space, 3.0);
    assert!(!space.state(2).unwrap().awake, "hanging still, it sleeps");
    for n in 1..=120 {
        let to = Place::at(v3(n as f32 * 0.025, 5.0, 0.0));
        space.glide(1, to, Turn::NONE);
        space.step(TICK);
    }
    let is = at(&space, 2);
    assert!((is.x - 3.0).abs() < 1.0 && is.y > 2.9, "{is:?}");
}

/// A person of eleven boxes, 1.7 high, held together at ten joints, dropped
/// from `at`, their parts called from `first`.
fn person(space: &mut Space, first: Key, at: V3) {
    // Each part's size and middle, then each joint: two parts, where, and how
    // far it swings.
    let parts = [
        ([0.34, 0.22, 0.2], [0.0, 1.0, 0.0]),
        ([0.38, 0.4, 0.22], [0.0, 1.34, 0.0]),
        ([0.2, 0.26, 0.22], [0.0, 1.7, 0.0]),
        ([0.1, 0.3, 0.1], [-0.27, 1.34, 0.0]),
        ([0.09, 0.3, 0.09], [-0.27, 1.02, 0.0]),
        ([0.1, 0.3, 0.1], [0.27, 1.34, 0.0]),
        ([0.09, 0.3, 0.09], [0.27, 1.02, 0.0]),
        ([0.14, 0.42, 0.14], [-0.1, 0.66, 0.0]),
        ([0.12, 0.44, 0.12], [-0.1, 0.22, 0.0]),
        ([0.14, 0.42, 0.14], [0.1, 0.66, 0.0]),
        ([0.12, 0.44, 0.12], [0.1, 0.22, 0.0]),
    ];
    let joints = [
        (0, 1, [0.0, 1.12, 0.0], 0.4),
        (1, 2, [0.0, 1.55, 0.0], 0.5),
        (1, 3, [-0.27, 1.49, 0.0], 1.4),
        (3, 4, [-0.27, 1.18, 0.0], 1.2),
        (1, 5, [0.27, 1.49, 0.0], 1.4),
        (5, 6, [0.27, 1.18, 0.0], 1.2),
        (0, 7, [-0.1, 0.88, 0.0], 1.0),
        (7, 8, [-0.1, 0.44, 0.0], 1.2),
        (0, 9, [0.1, 0.88, 0.0], 1.0),
        (9, 10, [0.1, 0.44, 0.0], 1.2),
    ];
    let key = |n: usize| first + n as Key;
    for (n, (size, mid)) in parts.iter().enumerate() {
        let body = Body {
            place: Place::at(at + V3::of(*mid)),
            family: first,
            spin_slows: 0.2,
            ..Body::default()
        };
        let [w, h, d] = *size;
        space
            .put(key(n), body, vec![Part::new(Shape::a_box(w, h, d))])
            .unwrap();
    }
    for (n, (a, b, place, swings)) in joints.iter().enumerate() {
        let place = V3::of(*place);
        let hold = Hold::Ball {
            swings: Some(*swings),
            twists: Some((-0.5, 0.5)),
            stiff: 0.02,
        };
        let (from_a, from_b) = (V3::of(parts[*a].1), V3::of(parts[*b].1));
        let made = joint(Some(key(*a)), key(*b), place - from_a, place - from_b, hold);
        assert!(space.put_joint(key(n), made));
    }
}

fn crowd(people: u32) -> Space {
    let mut space = Space::new(Settings::default());
    a_box(
        &mut space,
        1,
        v3(60.0, 1.0, 60.0),
        v3(0.0, -0.5, 0.0),
        Kind::Still,
    );
    for n in 0..people {
        let at = v3(
            2.0 * (n % 5) as f32,
            1.0 + 0.6 * n as f32 / 5.0,
            2.0 * (n / 5) as f32,
        );
        person(&mut space, 100 * (n as Key + 1), at);
    }
    space
}

#[test]
fn limp_people_fall_hold_together_and_lie_still() {
    let mut space = crowd(10);
    let mut worst: f32 = 0.0;
    for _ in 0..600 {
        space.step(TICK);
        for n in 1..=10 {
            for m in 0..10 {
                worst = worst.max(space.joint_now(100 * n + m).unwrap().off);
            }
        }
    }
    assert!(worst < 0.04, "{worst}");
    assert_eq!(
        space.awake().count(),
        0,
        "ten seconds on they all lie still"
    );
    for key in space.keys().skip(1) {
        let high = at(&space, key).y;
        assert!(high > 0.02 && high < 1.2, "{key}: {high}");
    }
}

#[test]
fn joined_things_go_the_same_way_every_time() {
    let run = || {
        let mut space = crowd(3);
        for _ in 0..180 {
            space.step(TICK);
        }
        space.fingerprint()
    };
    assert_eq!(run(), run());
}

#[test]
#[ignore = "timing: run with --release"]
fn how_long_joints_take() {
    for people in [20, 60] {
        let mut space = crowd(people);
        let began = std::time::Instant::now();
        for _ in 0..180 {
            space.step(TICK);
        }
        let took = began.elapsed().as_secs_f64() * 1000.0 / 180.0;
        println!("TIMED {people} limp people: {took:.2} ms a tick");
    }
}

#[test]
fn a_limp_person_goes_down_the_stairs_in_one_piece() {
    let mut space = Space::new(Settings::default());
    let floor = v3(30.0, 1.0, 30.0);
    a_box(&mut space, 1, floor, v3(0.0, -0.5, 0.0), Kind::Still);
    for n in 0..10 {
        let high = 0.25 * (10 - n) as f32;
        let at = v3(0.0, 0.5 * high, 0.35 * n as f32 + 0.175);
        let step = v3(4.0, high, 0.35);
        a_box(&mut space, 2 + n, step, at, Kind::Still);
    }
    person(&mut space, 100, v3(0.0, 2.75, 0.4));
    for key in 100..111 {
        space.set_moving(key, v3(0.3, 0.0, 2.5), V3::ZERO);
    }
    let (mut off, mut spins, mut slept) = (0.0f32, 0.0f32, None);
    for tick in 0..600 {
        space.step(TICK);
        for n in 0..10 {
            off = off.max(space.joint_now(100 + n).unwrap().off);
        }
        for key in 100..111 {
            spins = spins.max(space.state(key).unwrap().spinning.length());
        }
        if space.awake().count() == 0 {
            slept.get_or_insert(tick);
        }
    }
    assert!(off < 0.03 && spins < 100.0, "{off} {spins}");
    assert!(slept.is_some_and(|tick| tick < 300), "{slept:?}");
    assert!(at(&space, 100).z > 3.0, "down at the foot");
}

#[test]
fn what_holds_a_beam_holds_one_as_big_as_a_ship() {
    let locked = Hold::Hinge {
        limits: Some((0.0, 0.0)),
        motor: None,
        spring: None,
    };
    let welded = Hold::Weld {
        gives: None,
        turns: None,
    };
    for hold in [locked, welded] {
        let mut space = Space::new(Settings::default());
        let size = v3(300.0, 150.0, 150.0);
        a_box(&mut space, 1, size, V3::ZERO, Kind::Falls);
        space.remake(1, |body| body.weight = Some(1.0e9));
        // Its line lies level, so it's the hinge's own limits that hold it up.
        let on_its_side = Turn::about(v3(1.0, 0.0, 0.0), 0.5 * std::f32::consts::PI);
        let end = v3(-150.0, 0.0, 0.0);
        let joint = Joint {
            turn_a: on_its_side,
            turn_b: on_its_side,
            ..joint(None, 1, end, end, hold)
        };
        assert!(space.put_joint(1, joint));
        run(&mut space, 5.0);
        let state = space.state(1).unwrap();
        assert!(state.middle.y.abs() < 3.0, "{hold:?}: {:?}", state.middle);
    }
}
