use super::*;
use crate::body::Surface;
use crate::shapes::Shape;
use crate::shapes::tests::ramp;
use crate::solids::{Barrel, Egg};
use crate::touching::tests::Thrown;
use std::sync::Arc;

const TICK: f32 = 1.0 / 60.0;

/// A space that pulls down so hard, where nothing sleeps.
fn awake(gravity: f32) -> Space {
    Space::new(Settings {
        gravity: v3(0.0, -gravity, 0.0),
        sleep_after: 1.0e9,
        ..Settings::default()
    })
}

fn still(shape: Shape, at: V3, turn: Turn) -> (Body, Vec<Part>) {
    let body = Body {
        kind: Kind::Still,
        place: Place::at(at),
        turn,
        ..Body::default()
    };
    (body, vec![Part::new(shape)])
}

/// A floor with its top at 0, called 1.
fn floor(space: &mut Space) {
    let (body, parts) = still(
        Shape::a_box(2_000.0, 2.0, 2_000.0),
        v3(0.0, -1.0, 0.0),
        Turn::NONE,
    );
    space.put(1, body, parts).unwrap();
}

fn body(at: V3) -> Body {
    Body {
        place: Place::at(at),
        ..Body::default()
    }
}

fn put(space: &mut Space, key: Key, at: V3, shape: Shape) {
    space.put(key, body(at), vec![Part::new(shape)]).unwrap();
}

fn steps(space: &mut Space, seconds: f32) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        space.step(TICK);
    }
}

fn at(space: &Space, key: Key) -> V3 {
    space.state(key).unwrap().place.near()
}

/// The fastest anything goes, turning counted.
fn fastest(space: &Space) -> f32 {
    let speeds = space.keys().map(|k| {
        let s = space.state(k).unwrap();
        s.moving.length().max(0.5 * s.spinning.length())
    });
    speeds.fold(0.0, f32::max)
}

#[test]
fn a_crate_falls_as_fast_as_it_should_and_lands_flat() {
    let mut space = awake(20.0);
    floor(&mut space);
    put(
        &mut space,
        2,
        v3(0.0, 10.5, 0.0),
        Shape::a_box(1.0, 1.0, 1.0),
    );
    steps(&mut space, 0.5);
    let fallen = 10.5 - at(&space, 2).y;
    assert!((fallen - 2.5).abs() < 0.02, "{fallen}");
    steps(&mut space, 2.0);
    let end = at(&space, 2);
    assert!((end.y - 0.5).abs() < 0.002, "{end:?}");
    assert!(end.x.abs() < 1.0e-3 && end.z.abs() < 1.0e-3, "{end:?}");
    assert!(fastest(&space) < 0.001, "{}", fastest(&space));
    let turn = space.state(2).unwrap().turn;
    assert!(turn.v.length() < 1.0e-3);
}

#[test]
fn a_column_of_twenty_stands() {
    for (gravity, high) in [(10.0, 20), (20.0, 20), (50.0, 12)] {
        let mut space = awake(gravity);
        floor(&mut space);
        for n in 0..high {
            let off = if n % 2 == 0 { 0.0 } else { 0.02 };
            let place = v3(off, 0.5 + n as f32, 0.0);
            put(&mut space, 10 + n, place, Shape::a_box(1.0, 1.0, 1.0));
        }
        steps(&mut space, 20.0);
        let top = at(&space, 9 + high);
        assert!(
            (top.y - (high as f32 - 0.5)).abs() < 0.08 && top.x.abs() < 0.3,
            "at {gravity}: {top:?}"
        );
        assert!(fastest(&space) < 0.05, "at {gravity}: {}", fastest(&space));
    }
}

#[test]
fn a_brick_wall_stays_in_line() {
    let mut space = awake(20.0);
    floor(&mut space);
    let brick = |wide: f32| Shape::a_box(wide, 0.5, 0.5);
    let (wide, high) = (40, 15);
    let mut key = 100;
    for row in 0..high {
        let y = 0.25 + 0.5 * row as f32;
        // Every other row ends in half a brick each side.
        let halves = row % 2 == 1;
        for n in 0..wide + u64::from(halves) {
            let (x, long) = match (halves, n) {
                (false, _) => (n as f32, 1.0),
                (true, 0) => (-0.25, 0.5),
                (true, n) if n == wide => (wide as f32 - 0.75, 0.5),
                (true, _) => (n as f32 - 0.5, 1.0),
            };
            put(&mut space, key, v3(x, y, 0.0), brick(long));
            key += 1;
        }
    }
    let was: Vec<V3> = (100..key).map(|k| at(&space, k)).collect();
    steps(&mut space, 15.0);
    let mut worst = 0.0f32;
    for (k, was) in (100..key).zip(was) {
        worst = worst.max((at(&space, k) - was).length());
    }
    assert!(worst < 0.01, "{worst} from where it was laid");
    assert!(fastest(&space) < 0.005, "{}", fastest(&space));
}

#[test]
fn a_heavy_thing_on_a_light_one_doesnt_crush_it() {
    let mut space = awake(10.0);
    floor(&mut space);
    put(
        &mut space,
        2,
        v3(0.0, 0.5, 0.0),
        Shape::a_box(1.0, 1.0, 1.0),
    );
    let mut heavy = Part::new(Shape::a_box(1.0, 1.0, 1.0));
    heavy.weight = 100.0;
    space.put(3, body(v3(0.0, 1.5, 0.0)), vec![heavy]).unwrap();
    steps(&mut space, 5.0);
    let sunk = 1.5 - at(&space, 3).y;
    assert!(sunk < 0.01, "{sunk}");
}

#[test]
fn a_ball_rolls_down_at_its_true_pace_and_goes_on_level() {
    let lean = 10.0f32.to_radians();
    let mut space = awake(10.0);
    let turn = Turn::about(v3(0.0, 0.0, 1.0), -lean);
    let down = turn.turn(v3(1.0, 0.0, 0.0));
    let out = turn.turn(V3::UP);
    let (body_, mut parts) = still(Shape::a_box(400.0, 2.0, 20.0), out * -1.0, turn);
    parts[0].surface.rolls = 0.0;
    space.put(1, body_, parts).unwrap();
    let mut ball = Part::new(Shape::ball(0.5));
    ball.surface.rolls = 0.0;
    space.put(2, body(out * 0.5), vec![ball]).unwrap();
    steps(&mut space, 3.0);
    let speed = space.state(2).unwrap().moving.dot(down);
    let want = 10.0 * 3.0 * lean.sin() / 1.4;
    assert!((speed / want - 1.0).abs() < 0.003, "{speed} {want}");
}

#[test]
fn a_log_rolls_down_at_its_true_pace() {
    let lean = 8.0f32.to_radians();
    let mut space = awake(20.0);
    let turn = Turn::about(v3(0.0, 0.0, 1.0), -lean);
    let (down, out) = (turn.turn(v3(1.0, 0.0, 0.0)), turn.turn(V3::UP));
    let (body_, mut parts) = still(Shape::a_box(400.0, 2.0, 40.0), out * -1.0, turn);
    parts[0].surface.rolls = 0.0;
    space.put(1, body_, parts).unwrap();
    let mut log = Part::new(Shape::Pill {
        half: 1.5,
        round: 0.3,
    });
    log.surface.rolls = 0.0;
    let bulk = log.shape.solid().bulk();
    let across = Turn::about(v3(1.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2);
    let laid = Body {
        turn: turn.then(across),
        ..body(out * 0.3)
    };
    space.put(2, laid, vec![log]).unwrap();
    steps(&mut space, 3.0);
    let s = space.state(2).unwrap();
    let speed = s.moving.dot(down);
    let share = 1.0 + bulk.hard.0[1] / (bulk.size * 0.3 * 0.3);
    let want = 20.0 * 3.0 * lean.sin() / share;
    assert!((speed / want - 1.0).abs() < 0.01, "{speed} {want}");
    assert!(s.moving.z.abs() < 0.02, "straight: {:?}", s.moving);
}

#[test]
fn a_ball_sent_off_and_one_spun_on_the_spot_both_come_to_rest() {
    let mut space = Space::new(Settings::default());
    floor(&mut space);
    put(&mut space, 2, v3(0.0, 0.5, 0.0), Shape::ball(0.5));
    put(&mut space, 3, v3(0.0, 0.5, 9.0), Shape::ball(0.5));
    space.set_moving(2, v3(3.0, 0.0, 0.0), V3::ZERO);
    space.set_moving(3, V3::ZERO, v3(0.0, 10.0, 0.0));
    steps(&mut space, 1.0);
    assert!(at(&space, 2).x > 1.5);
    steps(&mut space, 30.0);
    assert!(!space.state(2).unwrap().awake, "{:?}", space.state(2));
    assert!(!space.state(3).unwrap().awake, "{:?}", space.state(3));
}

#[test]
fn a_plate_slid_and_spun_skates_as_far_as_a_real_one() {
    let mut space = awake(10.0);
    floor(&mut space);
    let mut plate = Part::new(Shape::a_box(1.0, 0.1, 1.0));
    plate.surface.grip = 0.6;
    space.put(2, body(v3(0.0, 0.05, 0.0)), vec![plate]).unwrap();
    space.set_moving(2, v3(5.0, 0.0, 0.0), v3(0.0, 10.0, 0.0));
    steps(&mut space, 4.0);
    // Worked out grain by grain, a real one goes 2.84.
    let far = at(&space, 2).x;
    assert!((far / 2.84 - 1.0).abs() < 0.03, "{far}");
}

#[test]
fn a_crate_on_a_slope_stays_if_it_grips_and_slides_if_it_doesnt() {
    let lean = 30.0f32.to_radians();
    for (grip, stays) in [(0.7, true), (0.4, false)] {
        let mut space = awake(20.0);
        let turn = Turn::about(v3(0.0, 0.0, 1.0), -lean);
        let (down, out) = (turn.turn(v3(1.0, 0.0, 0.0)), turn.turn(V3::UP));
        let (body_, mut parts) = still(Shape::a_box(400.0, 2.0, 20.0), out * -1.0, turn);
        parts[0].surface.grip = grip;
        space.put(1, body_, parts).unwrap();
        let mut one = Part::new(Shape::a_box(1.0, 1.0, 1.0));
        one.surface.grip = grip;
        let leans = Body {
            turn,
            ..body(out * 0.5)
        };
        space.put(2, leans, vec![one]).unwrap();
        steps(&mut space, 0.5);
        let from = at(&space, 2).dot(down);
        steps(&mut space, 20.0 * if stays { 1.0 } else { 0.05 });
        let far = at(&space, 2).dot(down) - from;
        if stays {
            assert!(far.abs() < 0.001, "crept {far}");
        } else {
            let faster = 20.0 * (lean.sin() - grip * lean.cos());
            let want = faster * (0.5 * 1.0 + 0.5);
            assert!((far / want - 1.0).abs() < 0.05, "{far} {want}");
        }
    }
}

#[test]
fn a_ball_bounces_back_as_high_as_it_should() {
    for (bounce, high) in [(1.0, 4.0), (0.5, 1.0), (0.0, 0.0)] {
        let mut space = awake(20.0);
        floor(&mut space);
        let mut ball = Part::new(Shape::ball(0.5));
        ball.surface.bounce = bounce;
        space.put(2, body(v3(0.0, 4.5, 0.0)), vec![ball]).unwrap();
        let mut best = 0.0f32;
        let mut turned = false;
        for _ in 0..180 {
            space.step(TICK);
            turned |= space.state(2).unwrap().moving.y > 0.1;
            if turned {
                best = best.max(at(&space, 2).y - 0.5);
            }
        }
        assert!((best - high).abs() < 0.15, "{bounce}: {best}");
    }
}

#[test]
fn a_bouncy_crate_landing_flat_comes_up_flat() {
    let mut space = awake(20.0);
    floor(&mut space);
    let mut one = Part::new(Shape::a_box(1.0, 1.0, 1.0));
    one.surface.bounce = 0.5;
    space.put(2, body(v3(0.0, 4.5, 0.0)), vec![one]).unwrap();
    steps(&mut space, 0.9);
    let s = space.state(2).unwrap();
    let want = 0.5 * (2.0f32 * 20.0 * 4.0).sqrt() - 20.0 * (0.9 - 0.4f32.sqrt());
    assert!((s.moving.y - want).abs() < 0.2, "{want} {s:?}");
    assert!(s.spinning.length() < 0.05, "{s:?}");
}

#[test]
fn barrels_stand_six_high() {
    let mut space = awake(20.0);
    floor(&mut space);
    for n in 0..6 {
        let barrel = Shape::Other(Arc::new(Barrel::new(0.5, 0.4).unwrap()));
        put(&mut space, 10 + n, v3(0.0, 0.5 + n as f32, 0.0), barrel);
    }
    steps(&mut space, 10.0);
    let top = at(&space, 15);
    assert!((top - v3(0.0, 5.5, 0.0)).length() < 0.02, "{top:?}");
    assert!(fastest(&space) < 0.02, "{}", fastest(&space));
}

#[test]
fn a_barrel_on_its_side_rolls_fifty_metres_straight() {
    let mut space = awake(20.0);
    floor(&mut space);
    space.resurface(1, |_, surface| surface.rolls = 0.0);
    let mut part = Part::new(Shape::Other(Arc::new(Barrel::new(0.6, 0.4).unwrap())));
    part.surface.rolls = 0.0;
    let laid = Body {
        turn: Turn::about(v3(1.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2),
        moving: v3(6.0, 0.0, 0.0),
        spinning: v3(0.0, 0.0, -15.0),
        ..body(v3(-30.0, 0.4, 0.0))
    };
    space.put(2, laid, vec![part]).unwrap();
    steps(&mut space, 50.0 / 6.0);
    let end = at(&space, 2);
    assert!((end.x - 20.0).abs() < 0.5 && end.z.abs() < 0.05, "{end:?}");
}

#[test]
fn a_crate_lies_on_a_ramp_and_a_ball_rolls_off_it() {
    let mut space = awake(20.0);
    floor(&mut space);
    let (still, parts) = still(
        Shape::Other(Arc::new(ramp(4.0, 1.0, 4.0))),
        V3::ZERO,
        Turn::NONE,
    );
    space.put(2, still, parts).unwrap();
    put(
        &mut space,
        3,
        v3(-1.0, 1.3, 0.0),
        Shape::a_box(0.8, 0.8, 0.8),
    );
    put(&mut space, 4, v3(1.0, 1.4, 1.0), Shape::ball(0.4));
    steps(&mut space, 1.0);
    let lay = at(&space, 3);
    steps(&mut space, 3.0);
    assert!((at(&space, 3) - lay).length() < 0.01, "the crate stays");
    let ball = at(&space, 4);
    assert!(ball.z < -4.0 && (ball.y - 0.4).abs() < 0.02, "{ball:?}");
}

#[test]
fn small_things_stack_ten_high() {
    let mut space = awake(20.0);
    floor(&mut space);
    for n in 0..10 {
        let place = v3(0.0, 0.05 + 0.1 * n as f32, 0.0);
        put(&mut space, 10 + n, place, Shape::a_box(0.1, 0.1, 0.1));
    }
    steps(&mut space, 5.0);
    let top = at(&space, 19);
    assert!((top.y - 0.95).abs() < 0.02 && top.x.abs() < 0.02, "{top:?}");
}

#[test]
fn something_tilted_and_locked_stays_so() {
    let mut space = awake(20.0);
    floor(&mut space);
    let turn = Turn::about(v3(0.3, 0.2, 1.0), 0.5);
    let one = Body {
        turn,
        turn_locks: [true; 3],
        ..body(v3(0.0, 1.5, 0.0))
    };
    space
        .put(2, one, vec![Part::new(Shape::a_box(1.0, 1.0, 1.0))])
        .unwrap();
    // One that turns about up alone, knocked off its middle.
    let one = Body {
        turn_locks: [true, false, true],
        ..body(v3(5.0, 0.5, 0.0))
    };
    space
        .put(3, one, vec![Part::new(Shape::a_box(1.0, 1.0, 1.0))])
        .unwrap();
    space.knock(3, v3(2.0, 0.0, 0.0), Some(Place::new(4.5, 0.9, 0.4)));
    steps(&mut space, 4.0);
    let s = space.state(2).unwrap();
    assert!((s.turn.v - turn.v).length() < 1.0e-6, "{s:?}");
    assert!(s.moving.length() < 0.001, "{s:?}");
    let up = space.state(3).unwrap().turn.turn(V3::UP);
    assert!((up - V3::UP).length() < 1.0e-5, "{up:?}");
    assert!(space.state(3).unwrap().turn.v.y.abs() > 0.01, "it turned");
}

#[test]
fn what_lies_still_sleeps_and_wakes_when_its_struck() {
    let mut space = Space::new(Settings::default());
    floor(&mut space);
    for n in 0..3 {
        let place = v3(0.0, 0.5 + n as f32, 0.0);
        put(&mut space, 10 + n, place, Shape::a_box(1.0, 1.0, 1.0));
    }
    steps(&mut space, 2.0);
    assert_eq!(space.awake().count(), 0);
    assert_eq!(space.touching(11), [10, 12]);
    let print = space.fingerprint();
    steps(&mut space, 2.0);
    assert_eq!(print, space.fingerprint());
    put(&mut space, 20, v3(-4.0, 0.5, 0.0), Shape::ball(0.5));
    space.set_moving(20, v3(10.0, 0.0, 0.0), V3::ZERO);
    let mut woke = Vec::new();
    let mut hits = 0;
    for _ in 0..60 {
        let report = space.step(TICK);
        woke.extend(report.woke.iter().copied());
        hits += report
            .hits
            .iter()
            .filter(|h| (h.a, h.b) == (10, 20))
            .count();
    }
    assert!(woke.contains(&10) && woke.contains(&12), "{woke:?}");
    assert!(hits > 0);
}

#[test]
fn taking_away_what_holds_things_up_lets_them_fall() {
    let mut space = Space::new(Settings::default());
    floor(&mut space);
    put(
        &mut space,
        2,
        v3(0.0, 0.5, 0.0),
        Shape::a_box(1.0, 1.0, 1.0),
    );
    put(
        &mut space,
        3,
        v3(0.0, 1.5, 0.0),
        Shape::a_box(1.0, 1.0, 1.0),
    );
    steps(&mut space, 2.0);
    assert!(!space.state(3).unwrap().awake);
    space.remove(2);
    let ended = space.step(TICK).ended.clone();
    assert_eq!(ended, [(1, 2), (2, 3)]);
    steps(&mut space, 2.0);
    assert!((at(&space, 3).y - 0.5).abs() < 0.01);
}

#[test]
fn a_lift_carries_and_a_door_shoves() {
    let mut space = awake(20.0);
    floor(&mut space);
    let moved = |at: V3| Body {
        kind: Kind::Moved,
        ..body(at)
    };
    let lift = Part::new(Shape::a_box(3.0, 0.2, 3.0));
    space.put(5, moved(v3(0.0, 0.1, 0.0)), vec![lift]).unwrap();
    put(
        &mut space,
        6,
        v3(0.5, 0.7, 0.0),
        Shape::a_box(1.0, 1.0, 1.0),
    );
    let door = Part::new(Shape::a_box(0.2, 2.0, 2.0));
    space.put(7, moved(v3(10.0, 1.0, 0.0)), vec![door]).unwrap();
    put(
        &mut space,
        8,
        v3(11.0, 0.5, 0.0),
        Shape::a_box(1.0, 1.0, 1.0),
    );
    for n in 1..=120 {
        let t = n as f32 / 60.0;
        space.glide(5, Place::at(v3(t, 0.1 + t, 0.0)), Turn::NONE);
        space.glide(7, Place::at(v3(10.0 + t, 1.0, 0.0)), Turn::NONE);
        space.step(TICK);
    }
    let on = at(&space, 6);
    assert!(
        (on.y - 2.7).abs() < 0.02 && (on.x - 2.5).abs() < 0.05,
        "{on:?}"
    );
    let shoved = at(&space, 8);
    assert!(shoved.x > 12.55, "{shoved:?}");
}

#[test]
fn what_turns_by_hand_carries_round() {
    let mut space = awake(20.0);
    let table = Body {
        kind: Kind::Moved,
        ..body(V3::ZERO)
    };
    let part = Part::new(Shape::a_box(10.0, 0.2, 10.0));
    space.put(5, table, vec![part]).unwrap();
    put(
        &mut space,
        6,
        v3(2.0, 0.6, 0.0),
        Shape::a_box(1.0, 1.0, 1.0),
    );
    steps(&mut space, 0.5);
    for n in 1..=120 {
        let turn = Turn::about(V3::UP, n as f32 / 120.0);
        space.glide(5, Place::default(), turn);
        space.step(TICK);
    }
    let end = at(&space, 6);
    let want = Turn::about(V3::UP, 1.0).turn(v3(2.0, 0.6, 0.0));
    assert!((end - want).length() < 0.05, "{end:?} {want:?}");
}

#[test]
fn fast_things_never_skip_past_a_thin_wall() {
    let mut thrown = Thrown(31);
    for n in 0..50 {
        let mut space = awake(20.0);
        let (wall, parts) = still(Shape::a_box(0.05, 20.0, 20.0), V3::ZERO, Turn::NONE);
        space.put(1, wall, parts).unwrap();
        let from = v3(-8.0, thrown.from(-2.0, 2.0), thrown.from(-2.0, 2.0));
        put(&mut space, 2, from, Shape::ball(0.1));
        let fast = v3(
            thrown.from(50.0, 390.0),
            thrown.from(-20.0, 20.0),
            thrown.from(-20.0, 20.0),
        );
        space.set_moving(2, fast, V3::ZERO);
        steps(&mut space, 0.5);
        assert!(
            at(&space, 2).x < 0.0,
            "{n}: {:?} at {fast:?}",
            at(&space, 2)
        );
    }
}

/// Things of every kind thrown in a heap.
fn heap(space: &mut Space, many: u64, thrown: &mut Thrown) {
    floor(space);
    for n in 0..many {
        let place = v3(
            thrown.from(-3.0, 3.0),
            1.0 + 0.25 * n as f32,
            thrown.from(-3.0, 3.0),
        );
        let shape = match n % 7 {
            4 => Shape::Other(Arc::new(
                Barrel::new(thrown.from(0.15, 0.6), thrown.from(0.2, 0.5)).unwrap(),
            )),
            5 => Shape::Other(Arc::new(
                Egg::new(v3(0.3, thrown.from(0.2, 0.5), 0.4)).unwrap(),
            )),
            6 => Shape::Other(Arc::new(ramp(0.8, thrown.from(0.3, 0.8), 0.9))),
            0 => Shape::ball(thrown.from(0.2, 0.5)),
            1 => Shape::Pill {
                half: 0.4,
                round: thrown.from(0.15, 0.3),
            },
            _ => Shape::a_box(
                thrown.from(0.3, 1.2),
                thrown.from(0.3, 1.0),
                thrown.from(0.3, 1.0),
            ),
        };
        let mut part = Part::new(shape);
        part.surface = Surface {
            bounce: if n % 7 == 0 { 0.4 } else { 0.0 },
            ..Surface::default()
        };
        let one = Body {
            turn: thrown.turn(),
            ..body(place)
        };
        space.put(100 + n, one, vec![part]).unwrap();
    }
}

#[test]
fn a_heap_comes_to_rest_and_sleeps_and_nothing_is_lost() {
    let mut space = Space::new(Settings::default());
    heap(&mut space, 150, &mut Thrown(8));
    for _ in 0..60 * 60 {
        assert!(space.step(TICK).lost.is_empty());
    }
    let low = space
        .keys()
        .filter(|k| *k > 1)
        .map(|k| space.state(k).unwrap().middle.y)
        .fold(f64::INFINITY, f64::min);
    assert!(low > 0.1, "nothing's in the floor: {low}");
    let up: Vec<_> = space
        .awake()
        .map(|k| (k, space.state(k).unwrap()))
        .collect();
    assert!(up.is_empty(), "{up:#?}");
}

#[test]
fn four_at_a_time_and_one_by_one_go_the_same_way() {
    let run = |one_by_one: bool| {
        let mut space = Space::new(Settings {
            one_by_one,
            ..Settings::default()
        });
        heap(&mut space, 80, &mut Thrown(3));
        steps(&mut space, 5.0);
        space.fingerprint()
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn put_back_as_it_was_it_goes_the_same_way_again() {
    let mut space = Space::new(Settings::default());
    heap(&mut space, 60, &mut Thrown(4));
    steps(&mut space, 1.5);
    let mut other = space.clone();
    steps(&mut space, 3.0);
    steps(&mut other, 3.0);
    assert_eq!(space.fingerprint(), other.fingerprint());
}

/// The same number on every computer this is tested on. It changes when how
/// things move is changed on purpose, and never otherwise.
#[test]
fn it_goes_the_same_way_on_every_computer() {
    let mut space = Space::new(Settings::default());
    heap(&mut space, 80, &mut Thrown(5));
    steps(&mut space, 6.0);
    assert_eq!(space.fingerprint(), 4_093_979_154_278_821_259);
}

/// The same for heaps that sleep, some of them taken away, put back or moved.
#[test]
fn heaps_that_are_taken_from_go_the_same_way_on_every_computer() {
    let mut space = Space::new(Settings::default());
    heap(&mut space, 120, &mut Thrown(6));
    steps(&mut space, 12.0);
    let mut chance = Thrown(21);
    let mut print = 0u64;
    let mut slept = 0;
    for round in 0..90 {
        slept += usize::from(space.awake().next().is_none());
        for _ in 0..3 {
            let key = 100 + (chance.from(0.0, 119.9) as u64);
            match round % 4 {
                0 | 1 => drop(space.remove(key)),
                2 => space.wake(key),
                _ => {
                    let part = Part::new(Shape::a_box(0.6, 0.5, 0.4));
                    let at = v3(chance.from(-2.0, 2.0), 4.0, 0.0);
                    space.put(key, body(at), vec![part]).unwrap();
                }
            }
            print = print.rotate_left(5) ^ space.touching(1).len() as u64;
        }
        steps(&mut space, if round % 5 == 4 { 6.0 } else { 0.5 });
        print = print.rotate_left(7) ^ space.fingerprint();
    }
    assert!(slept > 10, "{slept}");
    assert_eq!(print, 10_197_508_719_959_079_402);
}

#[test]
fn every_tick_rate_ends_much_the_same() {
    for ticks in [10.0, 30.0, 60.0, 144.0, 240.0f32] {
        let mut space = awake(20.0);
        floor(&mut space);
        for n in 0..8 {
            let place = v3(0.0, 0.6 + 1.1 * n as f32, 0.0);
            put(&mut space, 10 + n, place, Shape::a_box(1.0, 1.0, 1.0));
        }
        for _ in 0..(ticks * 5.0) as u32 {
            space.step(1.0 / ticks);
        }
        let top = at(&space, 17);
        assert!((top.y - 7.5).abs() < 0.02, "at {ticks}: {top:?}");
    }
}

/// Air blown sideways, slowing what goes as fast as it: a force the crate
/// knows nothing of.
#[derive(Debug, Clone)]
struct Fan {
    room: Bounds,
    blows: V3,
    thick: f32,
}

impl Force for Fan {
    fn reaches(&self) -> Option<Bounds> {
        Some(self.room)
    }

    fn felt(&self, who: &Who<'_>) -> Felt {
        Felt {
            push: (self.blows - who.moving) * self.thick,
            slows: S3([self.thick, self.thick, self.thick, 0.0, 0.0, 0.0]),
            no_gravity: true,
            ..Felt::default()
        }
    }

    fn copy(&self) -> Box<dyn Force> {
        Box::new(self.clone())
    }
}

#[test]
fn something_new_that_pushes_things_needs_nothing_else_changed() {
    let mut space = Space::new(Settings::default());
    put(&mut space, 2, V3::ZERO, Shape::ball(0.5));
    put(&mut space, 3, v3(50.0, 0.0, 0.0), Shape::ball(0.5));
    let fan = Fan {
        room: Bounds::new(v3(-20.0, -20.0, -20.0), v3(20.0, 20.0, 20.0)),
        blows: v3(2.0, 0.0, 0.0),
        // Far stiffer than a small step could take done simply.
        thick: 5_000.0,
    };
    space.put_force(1, Box::new(fan));
    steps(&mut space, 1.0);
    let (inside, outside) = (space.state(2).unwrap(), space.state(3).unwrap());
    assert!(
        (inside.moving - v3(2.0, 0.0, 0.0)).length() < 0.01,
        "{inside:?}"
    );
    assert!((outside.moving.y + 20.0).abs() < 0.1, "{outside:?}");
    assert!(space.take_force(1));
    steps(&mut space, 0.5);
    assert!(space.state(2).unwrap().moving.y < -9.0, "falls again");
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_crates_in_a_heap() {
    for (many, most_ms) in [(300u64, 1.5), (1_000, 4.0)] {
        let mut space = awake(20.0);
        floor(&mut space);
        let mut thrown = Thrown(1);
        let side = (many as f32 / 10.0).sqrt().ceil() as u64;
        for n in 0..many {
            let (x, y, z) = (n % side, n / (side * side), n / side % side);
            let place = v3(
                x as f32 * 1.05 + thrown.from(-0.02, 0.02),
                0.6 + 1.1 * y as f32,
                z as f32 * 1.05 + thrown.from(-0.02, 0.02),
            );
            put(&mut space, 10 + n, place, Shape::a_box(1.0, 1.0, 1.0));
        }
        let mut took: Vec<f64> = (0..300)
            .map(|_| {
                let start = std::time::Instant::now();
                space.step(TICK);
                start.elapsed().as_secs_f64() * 1.0e3
            })
            .collect();
        took.sort_by(f64::total_cmp);
        let counts = space.counts();
        println!(
            "scale | {many} crates awake in 3D, {} points | {:.2} ms a tick, {:.2} the slowest (budget {most_ms} ms)",
            counts.points, took[150], took[299]
        );
    }
}

/// Something standing on its rim, spinning and tilted any way.
#[test]
fn barrels_rocking_on_their_rims_come_to_rest() {
    let mut thrown = Thrown(1);
    let mut up = Vec::new();
    for n in 0..100 {
        let mut space = Space::new(Settings::default());
        floor(&mut space);
        let (half, round) = (thrown.from(0.15, 0.6), thrown.from(0.2, 0.5));
        let part = Part::new(Shape::Other(Arc::new(Barrel::new(half, round).unwrap())));
        let tilt = thrown.from(0.02, 1.0);
        let one = Body {
            turn: Turn::about(v3(1.0, 0.0, 0.0), tilt),
            ..body(v3(0.0, 2.0, 0.0))
        };
        space.put(2, one, vec![part]).unwrap();
        let spin = [0; 3].map(|_| thrown.from(-6.0, 6.0));
        space.set_moving(2, V3::ZERO, V3::of(spin));
        steps(&mut space, 25.0);
        let is = space.state(2).unwrap();
        // One on its side may roll on.
        if is.awake && is.turn.turn(V3::UP).y.abs() > 0.5 {
            up.push((n, half, round, tilt, is));
        }
    }
    assert!(up.is_empty(), "{up:#?}");
}

#[test]
fn rounded_barrels_and_boxes_stand_lie_and_roll_as_sharp_ones_do() {
    let mut space = awake(20.0);
    floor(&mut space);
    space.resurface(1, |_, surface| surface.rolls = 0.0);
    for n in 0..5 {
        let barrel = Barrel::new(0.5, 0.4).unwrap().rounded(0.08);
        let up = 0.5 + n as f32;
        put(
            &mut space,
            10 + n,
            v3(0.0, up, 0.0),
            Shape::Other(Arc::new(barrel)),
        );
        let crate_of = Shape::Box {
            half: v3(0.5, 0.5, 0.5),
            rounded: 0.08,
        };
        put(&mut space, 20 + n, v3(5.0, up, 0.0), crate_of);
    }
    let log = Barrel::new(0.6, 0.4).unwrap().rounded(0.2);
    let mut part = Part::new(Shape::Other(Arc::new(log)));
    part.surface.rolls = 0.0;
    let laid = Body {
        turn: Turn::about(v3(1.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2),
        moving: v3(6.0, 0.0, 0.0),
        spinning: v3(0.0, 0.0, -15.0),
        ..body(v3(-20.0, 0.4, 10.0))
    };
    space.put(2, laid, vec![part]).unwrap();
    steps(&mut space, 5.0);
    let end = at(&space, 2);
    assert!(
        (end.x - 10.0).abs() < 0.5 && (end.z - 10.0).abs() < 0.05,
        "{end:?}"
    );
    space.remove(2);
    steps(&mut space, 5.0);
    for (key, x) in [(14, 0.0), (24, 5.0)] {
        let top = at(&space, key);
        assert!((top - v3(x, 4.5, 0.0)).length() < 0.03, "{top:?}");
    }
    assert!(fastest(&space) < 0.02, "{}", fastest(&space));
}

#[test]
fn a_fully_rounded_barrel_weighs_what_a_ball_or_a_pill_does() {
    let bulk = |shape: &dyn crate::shapes::Convex| shape.bulk();
    let ball = bulk(&Barrel::new(1.0, 1.0).unwrap().rounded(1.0));
    let true_ball = bulk(&Shape::ball(1.0));
    let pill = bulk(&Barrel::new(1.5, 0.5).unwrap().rounded(0.5));
    let true_pill = bulk(&Shape::Pill {
        half: 1.0,
        round: 0.5,
    });
    for (a, b) in [(ball, true_ball), (pill, true_pill)] {
        assert!((a.size / b.size - 1.0).abs() < 0.01, "{a:?} {b:?}");
        for way in [v3(1.0, 0.0, 0.0), V3::UP] {
            let [x, y] = [a, b].map(|bulk| bulk.hard.of(way).dot(way));
            assert!((x / y - 1.0).abs() < 0.015, "{a:?} {b:?}");
        }
    }
}

/// A moved body `size` big at `at` that pushes as hard as `strength`.
fn moved(space: &mut Space, key: Key, size: V3, at: V3, strength: Option<f32>) {
    let body = Body {
        kind: Kind::Moved,
        place: Place::at(at),
        strength,
        ..Body::default()
    };
    let shape = Shape::a_box(size.x, size.y, size.z);
    space.put(key, body, vec![Part::new(shape)]).unwrap();
}

/// Moves `key` on at `speed` for `ticks`, each from wherever it is, as game code
/// does.
fn drive(space: &mut Space, key: Key, speed: V3, ticks: u32) {
    for _ in 0..ticks {
        let now = space.state(key).unwrap();
        space.glide(key, now.place.moved(speed * TICK), now.turn);
        space.step(TICK);
    }
}

#[test]
fn a_gate_with_a_strength_is_held_up_by_whats_wedged_in_it_and_goes_on_after() {
    let mut space = Space::new(Settings::default());
    let still = Body {
        kind: Kind::Still,
        ..Body::default()
    };
    let floor = Part::new(Shape::a_box(20.0, 1.0, 20.0));
    let post = Part {
        at: v3(3.0, 1.0, 0.0),
        ..Part::new(Shape::a_box(1.0, 3.0, 3.0))
    };
    space.put(1, still, vec![floor, post]).unwrap();
    // As wide as the way in, closing on a crate of a tonne.
    moved(
        &mut space,
        2,
        v3(1.0, 2.0, 2.0),
        v3(-1.5, 1.51, 0.0),
        Some(60.0),
    );
    let crate_ = Body {
        place: Place::at(v3(1.0, 1.0, 0.0)),
        ..Body::default()
    };
    space
        .put(3, crate_, vec![Part::new(Shape::a_box(1.0, 1.0, 1.0))])
        .unwrap();
    let at = |space: &Space, key: Key| space.state(key).unwrap().place.near();
    drive(&mut space, 2, v3(2.0, 0.0, 0.0), 30);
    // It weighs four tonnes, so it takes a moment to get going.
    assert!(
        (-0.7..-0.5).contains(&at(&space, 2).x),
        "{:?}",
        at(&space, 2)
    );
    assert!(!space.is_held_up(2));
    drive(&mut space, 2, v3(2.0, 0.0, 0.0), 120);
    assert!(space.is_held_up(2));
    assert!((at(&space, 3).x - 2.0).abs() < 0.01, "{:?}", at(&space, 3));
    assert!((at(&space, 2).x - 1.0).abs() < 0.02, "{:?}", at(&space, 2));
    assert!(
        at(&space, 2).y == 1.51 && at(&space, 2).z == 0.0,
        "it keeps to its way"
    );
    space.remove(3);
    drive(&mut space, 2, v3(2.0, 0.0, 0.0), 30);
    assert!(!space.is_held_up(2));
    assert!(
        (1.8..2.02).contains(&at(&space, 2).x),
        "{:?}",
        at(&space, 2)
    );
}

#[test]
fn a_lift_takes_what_it_has_the_strength_for_and_is_never_pressed_down() {
    for (strength, lifts) in [(Some(10.0), false), (Some(40.0), true), (None, true)] {
        let mut space = Space::new(Settings {
            gravity: v3(0.0, -20.0, 0.0),
            ..Settings::default()
        });
        moved(&mut space, 1, v3(2.0, 0.2, 2.0), V3::ZERO, strength);
        let load = Body {
            place: Place::at(v3(0.3, 0.6, 0.0)),
            ..Body::default()
        };
        space
            .put(2, load, vec![Part::new(Shape::a_box(1.0, 1.0, 1.0))])
            .unwrap();
        drive(&mut space, 1, v3(0.0, 1.0, 0.0), 120);
        let is = space.state(1).unwrap();
        let up = is.place.near().y;
        if lifts {
            assert!((up - 2.0).abs() < 0.1, "{strength:?}: {up}");
            assert!(!space.is_held_up(1));
        } else {
            assert!((0.0..0.05).contains(&up), "{strength:?}: {up}");
            assert!(space.is_held_up(1));
        }
        let load = space.state(2).unwrap().place.near();
        assert!(
            (load.y - up - 0.6).abs() < 0.02,
            "it's on it: {load:?}, {up}"
        );
        assert!(is.turn.seen_from(Turn::NONE).as_way().length() < 1.0e-4);
        // Down again, no faster than it's asked.
        drive(&mut space, 1, v3(0.0, -1.0, 0.0), 60);
        let down = up - space.state(1).unwrap().place.near().y;
        assert!((0.95..1.001).contains(&down), "{strength:?}: {down}");
    }
}

#[test]
fn a_door_that_falls_behind_a_clock_catches_up_gently() {
    let mut space = Space::new(Settings::default());
    moved(&mut space, 1, v3(1.0, 2.0, 0.2), V3::ZERO, Some(50.0));
    let post = Body {
        kind: Kind::Falls,
        held: true,
        place: Place::at(v3(1.5, 0.0, 0.0)),
        ..Body::default()
    };
    space
        .put(2, post, vec![Part::new(Shape::a_box(0.5, 1.0, 1.0))])
        .unwrap();
    // Asked by the clock, wherever it is.
    let mut fastest = 0.0;
    for tick in 1..=300_u32 {
        if tick == 120 {
            space.remove(2);
        }
        let to = v3(tick as f32 * TICK, 0.0, 0.0);
        space.glide(1, Place::at(to), Turn::NONE);
        space.step(TICK);
        fastest = most(fastest, space.state(1).unwrap().moving.length());
    }
    assert!(fastest < 2.1, "{fastest}");
    assert!((space.state(1).unwrap().place.near().x - 5.0).abs() < 0.01);
}

#[test]
fn what_a_body_touches_is_told_right_as_pairs_come_and_go() {
    let mut space = awake(20.0);
    floor(&mut space);
    for n in 0..40 {
        let at = v3((n % 4) as f32, 0.6 + 1.05 * (n / 4) as f32, 0.0);
        put(&mut space, 10 + n, at, Shape::a_box(1.0, 1.0, 1.0));
    }
    let same = |space: &Space| {
        for key in space.awake() {
            let slot = space.slot(key).unwrap();
            let all = space.near.iter();
            let plainly = all.filter(|n| !n.is_gone && n.holds);
            let plainly = plainly.filter(|n| n.a == slot || n.b == slot);
            let plainly: Vec<_> = plainly.map(|n| n.id).collect();
            let told = space.nears_of(slot).into_iter().filter(|n| n.holds);
            assert_eq!(told.map(|n| n.id).collect::<Vec<_>>(), plainly, "{key}");
        }
        assert!(!space.touching(12).is_empty());
    };
    steps(&mut space, 1.0);
    same(&space);
    space.remove(17);
    same(&space);
    put(
        &mut space,
        90,
        v3(9.0, 0.5, 0.0),
        Shape::a_box(1.0, 1.0, 1.0),
    );
    same(&space);
    steps(&mut space, 0.1);
    same(&space);
}

/// How high something of `shape` bounces off a floor that gives back most of
/// what lands on it, dropped from a unit up.
fn bounces_to(shape: Shape, half: f32) -> f32 {
    let mut space = awake(20.0);
    let (body, mut parts) = still(Shape::a_box(5.0, 1.0, 5.0), v3(0.0, -0.5, 0.0), Turn::NONE);
    parts[0].surface.bounce = 0.8;
    space.put(1, body, parts).unwrap();
    put(&mut space, 2, v3(0.0, 1.0 + half, 0.0), shape);
    let (mut has_landed, mut top) = (false, 0.0f32);
    for _ in 0..60 {
        space.step(TICK);
        has_landed |= space.state(2).unwrap().moving.y > 0.0;
        if has_landed {
            top = top.max(at(&space, 2).y - half);
        }
    }
    top
}

#[test]
fn small_things_bounce_as_high_as_big_ones() {
    for half in [0.01, 0.033, 0.05, 0.1, 0.5] {
        for shape in [
            Shape::ball(half),
            Shape::a_box(2.0 * half, 2.0 * half, 2.0 * half),
        ] {
            let top = bounces_to(shape, half);
            assert!((0.55..0.7).contains(&top), "{half}: {top}");
        }
    }
}

#[test]
fn tiny_things_lie_on_the_floor() {
    for size in [0.001, 0.002, 0.004] {
        let mut space = awake(20.0);
        floor(&mut space);
        put(
            &mut space,
            2,
            v3(0.0, 0.05, 0.0),
            Shape::a_box(size, size, size),
        );
        steps(&mut space, 1.0);
        let end = at(&space, 2);
        assert!((end.y - 0.5 * size).abs() < 1.0e-4, "{size}: {end:?}");
    }
}

#[test]
fn a_pill_comes_down_on_a_floor_kilometres_wide_as_on_any() {
    for ticks in [60.0f32, 240.0] {
        let mut space = awake(20.0);
        let (body, parts) = still(
            Shape::a_box(5_000.0, 200.0, 5_000.0),
            v3(0.0, -100.0, 0.0),
            Turn::NONE,
        );
        space.put(1, body, parts).unwrap();
        let pill = Shape::Pill {
            half: 0.5,
            round: 0.25,
        };
        put(&mut space, 2, v3(0.3, 1.75, 0.7), pill);
        for _ in 0..(0.5 * ticks) as u32 {
            space.step(1.0 / ticks);
        }
        let end = at(&space, 2);
        assert!((end.y - 0.75).abs() < 0.01, "at {ticks}: {end:?}");
    }
}

#[test]
fn something_still_that_may_be_met_now_is_met_at_once() {
    let mut space = Space::new(Settings::default());
    floor(&mut space);
    let (mut body, parts) = still(Shape::a_box(4.0, 1.0, 4.0), v3(0.0, -0.5, 0.0), Turn::NONE);
    body.never = vec![2];
    space.put(3, body, parts).unwrap();
    put(
        &mut space,
        2,
        v3(0.0, 0.5, 0.0),
        Shape::a_box(1.0, 1.0, 1.0),
    );
    steps(&mut space, 2.0);
    space.remake(3, |body| body.never.clear());
    space.remove(1);
    for _ in 0..60 {
        space.step(TICK);
        let low = space.bounds(2).unwrap().low.y;
        assert!(low > -0.01, "{low}");
    }
}

#[test]
fn what_fell_asleep_and_woke_in_one_long_step_isnt_told_to_sleep() {
    for n in 0..60 {
        let mut space = Space::new(Settings::default());
        floor(&mut space);
        put(
            &mut space,
            2,
            v3(0.0, 0.5, 0.0),
            Shape::a_box(1.0, 1.0, 1.0),
        );
        let high = 1.6 + 0.02 * n as f32;
        put(&mut space, 3, v3(0.0, high, 0.0), Shape::ball(0.3));
        for _ in 0..20 {
            for key in space.step(0.25).slept.clone() {
                assert!(!space.state(key).unwrap().awake, "{high}: {key}");
            }
        }
    }
}
