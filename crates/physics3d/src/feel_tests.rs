//! Numbers of how the physics feels, held to what's true or what's meant: a
//! post topples as slowly as its size says, a coin rings down, a door shuts.
//! Others of the kind are among the scenes, the joints and the spinning.

use crate::body::{Body, Key, Kind, Part, Surface};
use crate::ground::Ground;
use crate::joints::{Hold, Joint, Motor, Spring};
use crate::maths::{Place, Turn, V3, v3};
use crate::shapes::Shape;
use crate::solids::Barrel;
use crate::space::{Settings, Space};
use std::sync::Arc;

const TICK: f32 = 1.0 / 60.0;
const PULL: f32 = 20.0;

/// A wide floor, its top at 0, called 1, among what sleeps or doesn't.
fn yard(sleeps: bool) -> Space {
    let settings = Settings::default();
    let mut space = Space::new(Settings {
        sleep_after: if sleeps { settings.sleep_after } else { 1.0e9 },
        ..settings
    });
    block(
        &mut space,
        1,
        [600.0, 2.0, 600.0],
        v3(0.0, -1.0, 0.0),
        Kind::Still,
    );
    space
}

fn put(space: &mut Space, key: Key, shape: Shape, body: Body) {
    space.put(key, body, vec![Part::new(shape)]).unwrap();
}

/// A body with its middle `at`.
fn standing(at: V3) -> Body {
    Body {
        place: Place::at(at),
        ..Body::default()
    }
}

/// A box `size` big, its middle `at`.
fn block(space: &mut Space, key: Key, size: [f32; 3], at: V3, kind: Kind) {
    let body = Body {
        kind,
        ..standing(at)
    };
    put(space, key, Shape::a_box(size[0], size[1], size[2]), body);
}

fn at(space: &Space, key: Key) -> V3 {
    space.state(key).unwrap().place.near()
}

fn sleeps(space: &mut Space) -> bool {
    space.awake().count() == 0
}

/// Goes on until `done`, for so many seconds at most: how long it took.
fn until(space: &mut Space, most: f32, mut done: impl FnMut(&mut Space) -> bool) -> f32 {
    let mut took = 0.0;
    while took < most {
        space.step(TICK);
        took += TICK;
        if done(space) {
            return took;
        }
    }
    panic!("not within {most} seconds");
}

fn run(space: &mut Space, seconds: f32) {
    for _ in 0..(seconds / TICK).round() as u32 {
        space.step(TICK);
    }
}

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

const FORWARD: V3 = v3(0.0, 0.0, 1.0);

/// How long a post so wide and high, `lean` past its balance, takes to lie
/// down, turning about its foot's edge: worked out by itself.
fn topples_in(wide: f64, high: f64, lean: f64) -> f64 {
    let (w, h) = (0.5 * wide, 0.5 * high);
    let far = w.hypot(h);
    let hard = (wide * wide + high * high) / 12.0 + far * far;
    let end = std::f64::consts::FRAC_PI_2 - w.atan2(h);
    let (mut lean, mut speed, mut took) = (lean, 0.0, 0.0);
    while lean < end {
        speed += f64::from(PULL) * far * lean.sin() / hard * 1.0e-5;
        lean += speed * 1.0e-5;
        took += 1.0e-5;
    }
    took
}

#[test]
fn a_post_topples_as_slowly_as_its_size_says() {
    for (wide, high) in [(0.4_f64, 2.0_f64), (1.0, 6.0), (0.1, 0.5)] {
        let mut space = yard(false);
        let past = 3.0f64.to_radians();
        let turn = Turn::about(FORWARD, -(past + (wide / high).atan()) as f32);
        let (w, h) = (wide as f32, high as f32);
        // Its foot's edge at 0.
        let foot = turn.turn(v3(0.5 * w, -0.5 * h, 0.0));
        let body = Body {
            turn,
            ..standing(V3::ZERO - foot)
        };
        put(&mut space, 2, Shape::a_box(w, h, w), body);
        let took = until(&mut space, 5.0, |s| at(s, 2).y < 0.52 * w);
        let want = topples_in(wide, high, past) as f32;
        let off = (took - want).abs();
        assert!(off < 0.05 * want + TICK, "{high} high: {took}, {want}");
    }
}

#[test]
fn a_ball_sent_sliding_rolls_at_five_sevenths() {
    let mut space = yard(false);
    let mut ball = Part::new(Shape::ball(0.5));
    ball.surface.rolls = 0.0;
    space.resurface(1, |_, surface| surface.rolls = 0.0);
    space
        .put(2, standing(v3(0.0, 0.5, 0.0)), vec![ball])
        .unwrap();
    space.set_moving(2, v3(10.0, 0.0, 0.0), V3::ZERO);
    run(&mut space, 1.0);
    let is = space.state(2).unwrap();
    let speed = is.moving.x;
    assert!((speed / (50.0 / 7.0) - 1.0).abs() < 0.01, "{speed}");
    assert!((speed + 0.5 * is.spinning.z).abs() < 0.02, "{is:?}");
}

#[test]
fn a_rolling_ball_comes_to_rest_and_sleeps() {
    let mut space = yard(true);
    put(&mut space, 2, Shape::ball(0.5), standing(v3(0.0, 0.5, 0.0)));
    space.set_moving(2, v3(5.0, 0.0, 0.0), v3(0.0, 0.0, -10.0));
    until(&mut space, 15.0, sleeps);
    let far = at(&space, 2).x;
    assert!(far > 10.0 && far < 20.0, "{far}");
}

#[test]
fn a_coin_spun_on_its_edge_rings_down_and_lies_still() {
    for round in [0.2, 0.3, 1.0] {
        let mut space = yard(true);
        let coin = Barrel::new(0.05 * round, round).unwrap();
        let body = Body {
            turn: Turn::about(v3(1.0, 0.0, 0.0), 1.5),
            ..standing(v3(0.0, round * 1.01, 0.0))
        };
        put(&mut space, 2, Shape::Other(Arc::new(coin)), body);
        space.set_moving(2, V3::ZERO, v3(0.0, 15.0, 0.0));
        let (mut flat, mut hits) = (false, 0);
        let took = until(&mut space, 6.0, |s| {
            flat |= s.state(2).unwrap().turn.turn(V3::UP).y.abs() > 0.999_9;
            hits += if flat { s.report.hits.len() } else { 0 };
            sleeps(s)
        });
        assert!(flat && took > 0.8 && hits <= 2, "{round}: {took}, {hits}");
    }
}

/// Bricks ten wide and ten high, every other row ending in halves, from 100 on:
/// how many.
fn wall(space: &mut Space) -> u64 {
    let mut many = 0;
    for row in 0..10 {
        let halves = row % 2 == 1;
        for n in 0..10 + u64::from(halves) {
            let (x, long) = match (halves, n) {
                (false, _) => (n as f32, 1.0),
                (true, 0) => (-0.25, 0.5),
                (true, 10) => (9.25, 0.5),
                (true, _) => (n as f32 - 0.5, 1.0),
            };
            let at = v3(x, 0.25 + 0.5 * row as f32, 0.0);
            block(space, 100 + many, [long, 0.5, 0.5], at, Kind::Falls);
            many += 1;
        }
    }
    many
}

#[test]
fn a_wall_stands_a_minute_and_a_ball_leaves_a_hole_in_it() {
    let mut space = yard(true);
    wall(&mut space);
    until(&mut space, 4.0, sleeps);
    let mut space = yard(false);
    let bricks = 100..100 + wall(&mut space);
    let places = |space: &Space| -> Vec<V3> { bricks.clone().map(|k| at(space, k)).collect() };
    let was = places(&space);
    run(&mut space, 60.0);
    let is = places(&space);
    for (is, was) in is.iter().zip(was) {
        assert!((*is - was).length() < 0.02, "{was:?} {is:?}");
    }
    let mut ball = Part::new(Shape::ball(0.5));
    ball.weight = 6.0;
    space
        .put(2, standing(v3(5.0, 2.0, -4.0)), vec![ball])
        .unwrap();
    space.set_moving(2, v3(0.0, 1.0, 18.0), V3::ZERO);
    run(&mut space, 4.0);
    let now = places(&space);
    let stays = |(now, was): (&V3, &V3)| (*now - *was).length() < 0.25;
    let stays = now.iter().zip(&is).filter(|both| stays(*both)).count();
    assert!((60..=102).contains(&stays), "{stays} stay");
    assert!(at(&space, 2).z > 1.0, "through it: {:?}", at(&space, 2));
}

#[test]
fn dominoes_run_at_a_steady_speed() {
    let mut space = yard(true);
    for n in 0..60 {
        let at = v3(0.45 * n as f32, 0.5, 0.0);
        block(&mut space, 100 + n, [0.12, 1.0, 0.5], at, Kind::Falls);
    }
    run(&mut space, 1.0);
    let top = Place::at(v3(-0.06, 0.9, 0.0));
    space.knock(100, v3(0.12, 0.0, 0.0), Some(top));
    let mut fell: Vec<Option<f32>> = vec![None; 60];
    let mut now = 0.0;
    until(&mut space, 20.0, |s| {
        now += TICK;
        for (key, fell) in (100..).zip(&mut fell) {
            if s.state(key).unwrap().turn.turn(V3::UP).y < 0.9 {
                fell.get_or_insert(now);
            }
        }
        fell.iter().all(Option::is_some)
    });
    let took =
        |from: usize, to: usize| (fell[to].unwrap() - fell[from].unwrap()) / (to - from) as f32;
    let all = took(10, 59);
    for from in [10, 25, 40] {
        let one = took(from, from + 15);
        assert!((one / all - 1.0).abs() < 0.1, "from {from}: {one}, {all}");
    }
}

#[test]
fn long_poles_come_to_rest_on_uneven_ground() {
    let high = |x: i32, z: i32| 0.15 * ((x * 7 + z * 13).rem_euclid(5)) as f32;
    let corner = |x: i32, z: i32| v3(x as f32, high(x, z), z as f32);
    let mut all = Vec::new();
    for (x, z) in (-12..12).flat_map(|x| (-12..12).map(move |z| (x, z))) {
        let [a, b, c, d] = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(i, j)| corner(x + i, z + j));
        all.extend([([a, b, c], 0), ([d, c, b], 0)]);
    }
    let ground: Shape = Ground::new(all, vec![Surface::default()]).unwrap().into();
    // Pushed as if it still lay as the tick began, or left spinning about a way
    // it was turned back from, a pole gains enough to shoot off.
    for (many, most) in [(1, 6.0), (20, 15.0)] {
        let mut space = Space::new(Settings::default());
        let still = Body {
            kind: Kind::Still,
            ..Body::default()
        };
        put(&mut space, 1, ground.clone(), still);
        for n in 0..many {
            let up = n as f32;
            let turned = Turn::about(V3::UP, 0.9 * up);
            let body = Body {
                turn: turned.then(Turn::about(FORWARD, 0.52)),
                ..standing(v3(0.13 * up - 1.0, 2.5 + 0.35 * up, 0.21 * up - 2.0))
            };
            put(&mut space, 2 + n, Shape::a_box(6.0, 0.1, 0.1), body);
        }
        let mut fastest: f32 = 0.0;
        until(&mut space, most, |s| {
            for key in 2..2 + many {
                fastest = fastest.max(s.state(key).unwrap().moving.length());
            }
            sleeps(s)
        });
        assert!(fastest < 25.0, "{fastest}");
        for key in 2..2 + many {
            assert!(at(&space, key).y > 0.0, "{key} on the ground");
        }
    }
}

/// A door on its hinge, called 2, that opens towards `z`.
fn hung(space: &mut Space, spring: Option<(Spring, f32)>) {
    let at = v3(0.5, 1.01, 0.0);
    block(space, 2, [1.0, 2.0, 0.05], at, Kind::Falls);
    let hold = Hold::Hinge {
        limits: Some((-1.6, 0.0)),
        motor: None,
        spring,
    };
    let side = v3(-0.5, 0.0, 0.0);
    space.put_joint(1, joint(None, 2, at + side, side, hold));
}

/// Pushes the door `hard`, so far from its hinge.
fn push_door(space: &mut Space, far: f32, hard: f32) {
    let angle = space.joint_now(1).unwrap().angle;
    let turn = Turn::about(V3::UP, angle);
    let at = turn.turn(v3(far, 0.0, 0.0)) + v3(0.0, 1.01, 0.0);
    space.knock(2, turn.turn(FORWARD) * hard, Some(Place::at(at)));
}

#[test]
fn a_door_is_twice_as_hard_to_push_half_way_in_shuts_softly_and_stays_hung() {
    let turns = |far: f32, hard: f32| {
        let mut space = yard(false);
        hung(&mut space, None);
        push_door(&mut space, far, hard);
        space.step(TICK);
        space.state(2).unwrap().spinning.y
    };
    let (edge, half) = (turns(1.0, 0.1), turns(0.5, 0.2));
    assert!(
        (edge / half - 1.0).abs() < 0.01 && edge < -1.0,
        "{edge} {half}"
    );
    let mut space = yard(true);
    let spring = Spring {
        hertz: 0.8,
        damping: 0.7,
    };
    hung(&mut space, Some((spring, 0.0)));
    push_door(&mut space, 1.0, 0.25);
    let (mut widest, mut shut, mut again) = (0.0f32, false, 0.0f32);
    until(&mut space, 5.0, |s| {
        let angle = -s.joint_now(1).unwrap().angle;
        widest = widest.max(angle);
        shut |= widest > 0.3 && angle < 0.01;
        again = if shut { again.max(angle) } else { 0.0 };
        sleeps(s)
    });
    assert!(shut && again.to_degrees() < 5.0, "{widest} {again}");
    // Slammed a hundred times, it's still hung.
    for _ in 0..100 {
        for hard in [0.4, -1.0] {
            push_door(&mut space, 1.0, hard);
            for _ in 0..15 {
                space.step(TICK);
                let off = space.joint_now(1).unwrap().off;
                assert!(off < 0.01, "{off}");
            }
        }
    }
    run(&mut space, 3.0);
    assert!((at(&space, 2) - v3(0.5, 1.01, 0.0)).length() < 0.01);
}

/// A cart on four wheels, standing at 0 on a floor turned so, its bed called 2
/// and its wheels from 3 on.
fn cart(space: &mut Space, turn: Turn, motor: Option<Motor>) {
    let there = |own: V3, more: Turn| Body {
        turn: turn.then(more),
        ..standing(turn.turn(own))
    };
    let bed = there(v3(0.0, 0.7, 0.0), Turn::NONE);
    put(space, 2, Shape::a_box(1.2, 0.3, 2.4), bed);
    let hold = Hold::Wheel {
        limits: Some((-0.2, 0.2)),
        spring: Some(Spring {
            hertz: 5.0,
            damping: 0.7,
        }),
        motor,
        steers: 0.0,
    };
    let places = [(-0.8, 0.9), (0.8, 0.9), (-0.8, -0.9), (0.8, -0.9)];
    // Its axle, its own up, laid across.
    let lies = Turn::about(FORWARD, std::f32::consts::FRAC_PI_2);
    for (key, (x, z)) in (3..).zip(places) {
        let mut wheel = Part::new(Shape::Other(Arc::new(Barrel::new(0.1, 0.4).unwrap())));
        wheel.surface.grip = 1.0;
        wheel.surface.rolls = 0.0;
        let body = there(v3(x, 0.4, z), lies);
        space.put(key, body, vec![wheel]).unwrap();
        let made = Joint {
            turn_b: lies.undone(),
            ..joint(Some(2), key, v3(x, -0.3, z), V3::ZERO, hold)
        };
        space.put_joint(key, made);
    }
}

#[test]
fn a_cart_keeps_its_line_its_brakes_hold_and_its_wheels_go_fast() {
    let mut space = yard(false);
    cart(&mut space, Turn::NONE, None);
    run(&mut space, 1.0);
    for key in 2..7 {
        let spin = if key == 2 { 0.0 } else { 25.0 };
        space.set_moving(key, FORWARD * 10.0, v3(spin, 0.0, 0.0));
    }
    until(&mut space, 9.0, |s| at(s, 2).z > 50.0);
    let aside = at(&space, 2).x / 50.0;
    assert!(aside.abs() < 1.0f32.to_radians(), "{aside}");
    let lean = Turn::about(v3(1.0, 0.0, 0.0), 10.0f32.to_radians());
    let mut space = yard(false);
    let hill = Body {
        kind: Kind::Still,
        turn: lean,
        ..standing(lean.turn(v3(0.0, -1.0, 0.0)))
    };
    put(&mut space, 1, Shape::a_box(60.0, 2.0, 60.0), hill);
    let motor = |speed: f32| Motor {
        speed,
        strength: 20.0,
    };
    cart(&mut space, lean, Some(motor(0.0)));
    run(&mut space, 2.0);
    let was = at(&space, 2);
    run(&mut space, 60.0);
    let crept = (at(&space, 2) - was).length();
    assert!(crept < 0.01, "{crept}");
    let mut space = Space::new(Settings {
        gravity: V3::ZERO,
        ..Settings::default()
    });
    cart(&mut space, Turn::NONE, Some(motor(120.0)));
    run(&mut space, 2.0);
    let spins = space.state(3).unwrap().spinning.x;
    assert!(spins > 100.0, "{spins}");
}

#[test]
fn whats_pinched_by_two_doors_slips_out_and_never_shoots() {
    for turned in [0.0, 0.2, 0.4, 0.6, 0.785] {
        let mut space = yard(false);
        for (key, side) in [(2, -1.6), (3, 1.6)] {
            let at = v3(side, 1.01, 0.0);
            block(&mut space, key, [1.0, 2.0, 0.2], at, Kind::Moved);
        }
        let body = Body {
            turn: Turn::about(V3::UP, turned),
            ..standing(v3(0.0, 0.25, 0.1 * turned))
        };
        put(&mut space, 4, Shape::a_box(0.5, 0.5, 0.5), body);
        for tick in 1..=180 {
            // A metre a second, until they'd meet.
            let far = (1.6 - tick as f32 * TICK).max(0.5);
            for (key, side) in [(2, -far), (3, far)] {
                space.glide(key, Place::at(v3(side, 1.01, 0.0)), Turn::NONE);
            }
            space.step(TICK);
            let speed = space.state(4).unwrap().moving.length();
            assert!(speed < 4.0, "turned {turned}: {speed}");
        }
        assert!(at(&space, 4).z.abs() > 0.2, "{:?}", at(&space, 4));
    }
}

#[test]
fn a_welded_board_held_at_one_end_hardly_sags() {
    let mut space = Space::new(Settings::default());
    let half = v3(0.25, 0.0, 0.0);
    for n in 1..=4 {
        let at = v3(0.5 * n as f32 - 0.25, 0.0, 0.0);
        block(&mut space, n, [0.5, 0.1, 0.3], at, Kind::Falls);
        let weld = Hold::Weld {
            gives: None,
            turns: None,
        };
        let (a, at_a) = match n {
            1 => (None, V3::ZERO),
            _ => (Some(n - 1), half),
        };
        space.put_joint(n, joint(a, n, at_a, -half, weld));
    }
    run(&mut space, 5.0);
    let sags = -at(&space, 4).y / 2.0;
    assert!((0.0..0.04).contains(&sags), "{sags} of its length");
}
