use crate::body::{Body, Key, Kind, Part, Surface};
use crate::joints::{Hold, Joint};
use crate::maths::{Place, Turn, V2, v2};
use crate::shapes::Shape;
use crate::space::{Settings, Space};

const TICK: f32 = 1.0 / 60.0;

fn space(gravity: f32, sleeps: bool) -> Space {
    Space::new(Settings {
        gravity: v2(0.0, -gravity),
        sleep_after: if sleeps { 0.5 } else { f32::INFINITY },
        ..Settings::default()
    })
}

fn boxed(w: f32, h: f32) -> Part {
    Part::new(Shape::boxed(v2(w, h)))
}

fn round(radius: f32) -> Part {
    Part::new(Shape::Round {
        at: V2::ZERO,
        radius,
    })
}

fn with(part: Part, change: impl FnOnce(&mut Surface)) -> Part {
    let mut part = part;
    change(&mut part.surface);
    part
}

fn still(space: &mut Space, key: Key, at: (f64, f64), part: Part) {
    let body = Body {
        kind: Kind::Still,
        place: Place::new(at.0, at.1),
        ..Body::default()
    };
    space.put(key, body, vec![part]).unwrap();
}

fn falls(space: &mut Space, key: Key, at: (f64, f64), part: Part) {
    let body = Body {
        place: Place::new(at.0, at.1),
        ..Body::default()
    };
    space.put(key, body, vec![part]).unwrap();
}

/// A floor 200 wide, its top at 0.
fn floor(space: &mut Space) {
    still(space, 1, (0.0, -5.0), boxed(200.0, 10.0));
}

pub(crate) fn fastest(space: &Space) -> f32 {
    space
        .keys()
        .filter_map(|k| space.state(k))
        .map(|s| s.moving.length().max(s.spinning.abs() * 0.7))
        .fold(0.0, f32::max)
}

fn energy(space: &Space) -> f64 {
    space
        .keys()
        .filter(|k| space.made(*k).is_some_and(|m| m.kind == Kind::Falls))
        .filter_map(|k| space.state(k))
        .map(|s| {
            let speed = f64::from(s.moving.length_squared());
            let spin = f64::from(s.spinning * s.spinning);
            let up = s.middle.y * f64::from(-space.settings().gravity.y);
            f64::from(s.weight) * (0.5 * speed + up) + 0.5 * f64::from(s.turning) * spin
        })
        .sum()
}

pub(crate) fn deepest(space: &Space) -> f32 {
    let mut deep = 0.0_f32;
    for key in space.keys().collect::<Vec<_>>() {
        for meeting in space.meetings(key) {
            deep = deep.max(-meeting.gap);
        }
    }
    deep
}

fn pyramid(space: &mut Space, rows: u32) {
    let mut key = 10;
    for row in 0..rows {
        for n in 0..rows - row {
            let x = f64::from(n) - f64::from(rows - row) * 0.5;
            falls(space, key, (x, 0.5 + f64::from(row)), boxed(0.98, 1.0));
            key += 1;
        }
    }
}

/// How many seconds until all of it is slower than what counts as still,
/// for good, watched for `seconds`.
fn rests_after(space: &mut Space, seconds: f32) -> f32 {
    let mut moved = 0.0;
    for tick in 0..(seconds / TICK) as u32 {
        space.step(TICK);
        if fastest(space) > space.settings().still {
            moved = tick as f32 * TICK;
        }
    }
    moved
}

#[test]
fn a_crate_falls_as_fast_as_it_should_and_lands_flat() {
    let mut s = space(50.0, true);
    floor(&mut s);
    falls(&mut s, 2, (0.0, 3.5), boxed(1.0, 1.0));
    let mut landed = None;
    for tick in 0..120 {
        s.step(TICK);
        let state = s.state(2).unwrap();
        assert!(state.place.y > 0.48, "it's {} deep", 0.5 - state.place.y);
        if s.touch(1, 2) && landed.is_none() {
            landed = Some(tick as f32 * TICK);
        }
    }
    // The ready-made character falls as far in 0.35.
    let landed = landed.unwrap();
    assert!((landed - 0.346).abs() < 0.03, "{landed}");
    let state = s.state(2).unwrap();
    assert!(!state.awake && (state.place.y - 0.5).abs() < 0.01);
    assert!(state.turn.s.abs() < 1.0e-3);
}

#[test]
fn a_column_of_15_crates_stands() {
    for gravity in [10.0, 50.0] {
        let mut s = space(gravity, false);
        floor(&mut s);
        for n in 0..15 {
            let off = if n % 2 == 0 { 0.0 } else { 0.02 };
            falls(&mut s, 10 + n, (off, 0.5 + n as f64), boxed(1.0, 1.0));
        }
        for _ in 0..1_200 {
            s.step(TICK);
        }
        let top = s.state(24).unwrap();
        assert!(
            top.place.y > 14.4,
            "at gravity {gravity} its top is at {:?}",
            top.place
        );
        assert!(fastest(&s) < 0.05, "{}", fastest(&s));
    }
}

#[test]
fn pyramids_come_to_rest() {
    for (rows, gravity) in [(20, 10.0), (20, 50.0), (24, 50.0), (30, 50.0)] {
        let mut s = space(gravity, false);
        floor(&mut s);
        pyramid(&mut s, rows);
        let after = rests_after(&mut s, 12.0);
        let sunk = f64::from(rows)
            - 0.5
            - s.state(10 + u64::from(rows * (rows + 1) / 2) - 1)
                .unwrap()
                .place
                .y;
        println!(
            "{rows} rows at {gravity}: at rest after {after:.1}, sunk {sunk:.3}, {} deep",
            deepest(&s)
        );
        assert!(
            after < 10.0,
            "{rows} rows at gravity {gravity} still move after {after}"
        );
        assert!(sunk < 0.06);
    }
}

#[test]
fn a_pile_falls_quiet_and_sleeps() {
    let mut s = space(50.0, true);
    floor(&mut s);
    still(&mut s, 2, (-8.5, 10.0), boxed(1.0, 40.0));
    still(&mut s, 3, (8.5, 10.0), boxed(1.0, 40.0));
    for n in 0..300_u64 {
        let at = (
            (n % 12) as f64 * 1.2 - 6.6 + (n / 12 % 2) as f64 * 0.3,
            1.0 + (n / 12) as f64 * 1.2,
        );
        let part = match n % 3 {
            0 => round(0.45),
            1 => boxed(0.9, 0.7),
            _ => Part::new(Shape::Pill {
                from: v2(-0.3, 0.0),
                to: v2(0.3, 0.0),
                radius: 0.3,
            }),
        };
        falls(&mut s, 10 + n, at, part);
    }
    let mut slept = None;
    let mut deep = 0.0_f32;
    for tick in 0..1_200 {
        s.step(TICK);
        deep = deep.max(deepest(&s));
        if s.counts().awake == 0 {
            slept = Some(tick);
            break;
        }
    }
    println!("asleep after {slept:?} ticks, {deep} deep at most");
    assert!(slept.is_some_and(|t| t < 900), "{:?} awake", s.counts());
    assert!(deep < 0.5, "{deep}");
    for key in s.keys().collect::<Vec<_>>() {
        let at = s.state(key).unwrap().place;
        assert!(at.y > -6.0 && at.x.abs() < 10.0, "{key} got out: {at:?}");
        if key >= 10 {
            assert!(!s.meetings(key).is_empty(), "{key} hangs in the air");
        }
    }
}

#[test]
fn slopes_hold_and_let_slide_as_their_grip_says() {
    let grip: f32 = 0.6;
    let holds_to = f64::from(grip).atan();
    for (off, slides) in [(-0.035, false), (0.035, true)] {
        let mut s = space(50.0, false);
        let angle = holds_to + off;
        let ground = Body {
            kind: Kind::Still,
            turn: Turn::by_exact(angle),
            ..Body::default()
        };
        s.put(1, ground, vec![boxed(400.0, 1.0)]).unwrap();
        let out = Turn::by_exact(angle).turn(v2(0.0, 1.0));
        let body = Body {
            place: Place::default().moved(out),
            turn: Turn::by_exact(angle),
            ..Body::default()
        };
        s.put(2, body, vec![boxed(1.0, 1.0)]).unwrap();
        let from = s.state(2).unwrap().place;
        for _ in 0..120 {
            s.step(TICK);
        }
        let went = s.state(2).unwrap().place.seen_from(from).length();
        if slides {
            let faster = 50.0 * (angle.sin() - f64::from(grip) * angle.cos());
            let far = 0.5 * faster * 4.0;
            assert!(
                (f64::from(went) - far).abs() < 0.1 * far,
                "{went} but {far}"
            );
        } else {
            assert!(went < 0.01, "it crept {went}");
        }
    }
}

#[test]
fn a_sliding_crate_stops_where_grip_says() {
    let mut s = space(50.0, false);
    floor(&mut s);
    falls(&mut s, 2, (0.0, 0.5), boxed(2.0, 1.0));
    s.set_moving(2, v2(10.0, 0.0), 0.0);
    for _ in 0..120 {
        s.step(TICK);
    }
    let went = s.state(2).unwrap().place.x;
    let far = 100.0 / (2.0 * 0.6 * 50.0);
    assert!((went - far).abs() < 0.06 * far, "{went} but {far}");
}

#[test]
fn bounces_reach_the_height_their_number_says() {
    for bounce in [1.0_f32, 0.8, 0.5] {
        for ticks in [30.0, 60.0, 144.0] {
            let mut s = space(50.0, false);
            floor(&mut s);
            falls(
                &mut s,
                2,
                (0.0, 4.5),
                with(round(0.5), |s| s.bounce = bounce),
            );
            let (mut was, mut top, mut bounced) = (0.0, 0.0_f64, false);
            for _ in 0..(ticks * 1.3) as u32 {
                s.step(1.0 / ticks);
                let state = s.state(2).unwrap();
                bounced |= state.moving.y > 0.0 && was < 0.0;
                if bounced {
                    if state.moving.y < 0.0 {
                        break;
                    }
                    top = top.max(state.place.y - 0.5);
                }
                was = state.moving.y;
            }
            let high = f64::from(4.0 * bounce * bounce);
            assert!(top < 4.05, "{bounce} at {ticks}: {top}");
            assert!(
                (top - high).abs() < 0.1 * high,
                "{bounce} at {ticks}: {top} but {high}"
            );
        }
    }
}

#[test]
fn a_row_of_balls_passes_a_knock_along() {
    let mut s = space(0.0, false);
    for n in 0..6_u64 {
        falls(
            &mut s,
            10 + n,
            (n as f64, 0.0),
            with(round(0.5), |s| s.bounce = 1.0),
        );
    }
    let hits = Body {
        place: Place::new(-5.0, 0.0),
        moving: v2(10.0, 0.0),
        ..Body::default()
    };
    s.put(9, hits, vec![with(round(0.5), |s| s.bounce = 1.0)])
        .unwrap();
    for _ in 0..60 {
        s.step(TICK);
    }
    let speeds: Vec<f32> = (9..=15).map(|k| s.state(k).unwrap().moving.x).collect();
    assert!((speeds[6] - 10.0).abs() < 0.2, "{speeds:?}");
    assert!(speeds[..6].iter().all(|v| v.abs() < 0.2), "{speeds:?}");
}

#[test]
fn energy_never_grows() {
    // Lively things in a closed box, with no gravity and with.
    for gravity in [0.0, 50.0] {
        let mut s = space(gravity, false);
        still(&mut s, 1, (0.0, -5.5), boxed(12.0, 1.0));
        still(&mut s, 2, (0.0, 5.5), boxed(12.0, 1.0));
        still(&mut s, 3, (-5.5, 0.0), boxed(1.0, 12.0));
        still(&mut s, 4, (5.5, 0.0), boxed(1.0, 12.0));
        for n in 0..20_u64 {
            let body = Body {
                place: Place::new((n % 5) as f64 * 1.8 - 3.6, (n / 5) as f64 * 1.8 - 3.0),
                moving: v2((n as f32 * 1.7).sin() * 8.0, (n as f32 * 2.3).cos() * 8.0),
                ..Body::default()
            };
            let part = if n % 2 == 0 {
                round(0.5)
            } else {
                boxed(0.9, 0.9)
            };
            s.put(10 + n, body, vec![with(part, |s| s.bounce = 0.9)])
                .unwrap();
        }
        let base = energy(&s) + 20.0 * 5.0 * f64::from(gravity);
        let mut most = base;
        for _ in 0..1_800 {
            s.step(TICK);
            let now = energy(&s) + 20.0 * 5.0 * f64::from(gravity);
            assert!(
                now < most * 1.01 + 0.5,
                "at gravity {gravity}: {now} from {most}"
            );
            most = now.min(most);
        }
    }
}

#[test]
fn a_ball_rolls_down_as_fast_as_it_should() {
    let mut s = space(50.0, false);
    let angle = 10.0_f64.to_radians();
    let ground = Body {
        kind: Kind::Still,
        turn: Turn::by_exact(-angle),
        ..Body::default()
    };
    s.put(1, ground, vec![with(boxed(400.0, 1.0), |s| s.rolls = 0.0)])
        .unwrap();
    let out = Turn::by_exact(-angle).turn(v2(0.0, 1.0));
    falls(
        &mut s,
        2,
        (f64::from(out.x), f64::from(out.y)),
        with(round(0.5), |s| s.rolls = 0.0),
    );
    for _ in 0..60 {
        s.step(TICK);
    }
    let speed = f64::from(s.state(2).unwrap().moving.length());
    let want = 50.0 * angle.sin() / 1.5;
    assert!((speed - want).abs() < 0.02 * want, "{speed} but {want}");
}

#[test]
fn seen_from_above_the_ground_drags_things_to_a_stop() {
    let mut s = space(0.0, true);
    let body = Body {
        moving: v2(6.0, 8.0),
        spinning: 4.0,
        drag: 20.0,
        ..Body::default()
    };
    s.put(2, body, vec![boxed(1.0, 1.0)]).unwrap();
    for _ in 0..90 {
        s.step(TICK);
    }
    let state = s.state(2).unwrap();
    let went = state.place.seen_from(Place::default());
    assert!(
        !state.awake && (went.length() - 2.5).abs() < 0.03,
        "{state:?}"
    );
    assert!((went.x - 1.5).abs() < 0.03);
}

#[test]
fn a_ball_that_is_hard_to_roll_stops() {
    let mut s = space(50.0, false);
    floor(&mut s);
    let body = Body {
        place: Place::new(0.0, 0.5),
        moving: v2(6.0, 0.0),
        spinning: -12.0,
        ..Body::default()
    };
    s.put(2, body, vec![with(round(0.5), |s| s.rolls = 0.1)])
        .unwrap();
    for _ in 0..180 {
        s.step(TICK);
    }
    assert!(
        s.state(2).unwrap().moving.length() < 0.01,
        "{:?}",
        s.state(2)
    );
}

/// Flat ground of pieces a unit long, `count` of them, from 0 on.
fn pieces(space: &mut Space, count: u32, apart: bool) {
    if apart {
        for n in 0..count {
            still(
                space,
                1_000 + u64::from(n),
                (f64::from(n) + 0.5, -0.5),
                boxed(1.0, 1.0),
            );
        }
        return;
    }
    let part = Part::new(Shape::Line {
        points: (0..=count).rev().map(|n| v2(n as f32, 0.0)).collect(),
        closed: false,
        both_sides: false,
    });
    still(space, 1_000, (0.0, 0.0), part);
}

#[test]
fn nothing_hops_over_the_joins_in_the_ground() {
    for apart in [false, true] {
        for speed in [2.0_f32, 10.0, 40.0] {
            for which in 0..4 {
                let mut s = space(50.0, false);
                pieces(&mut s, 200, apart);
                for key in 1_000..1_200 {
                    s.resurface(key, |_, part| part.surface.rolls = 0.0);
                }
                let part = match which {
                    0 => boxed(1.0, 1.0),
                    1 => round(0.5),
                    2 => Part::new(Shape::Pill {
                        from: v2(-0.4, 0.0),
                        to: v2(0.4, 0.0),
                        radius: 0.5,
                    }),
                    _ => Part::new(Shape::Box {
                        at: V2::ZERO,
                        size: v2(1.0, 1.0),
                        angle: 0.0,
                        rounded: 0.2,
                    }),
                };
                let body = Body {
                    place: Place::new(2.3, 0.5),
                    moving: v2(speed, 0.0),
                    spinning: if which == 1 { -speed / 0.5 } else { 0.0 },
                    lock_turn: false,
                    ..Body::default()
                };
                let slippery = with(part, |s| {
                    s.rolls = 0.0;
                    if which != 1 {
                        s.grip = 0.0;
                    }
                });
                s.put(2, body, vec![slippery]).unwrap();
                let far = 190.0_f32.min(speed * 10.0);
                for _ in 0..(far / speed / TICK) as u32 {
                    s.step(TICK);
                    let state = s.state(2).unwrap();
                    let hop = (state.place.y - 0.5).abs();
                    assert!(
                        hop < 0.02 && (state.moving.x - speed).abs() < 0.02 * speed,
                        "shape {which} at {speed}, apart {apart}: {state:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn landings_are_never_deep() {
    for ticks in [10.0_f32, 30.0, 60.0, 144.0] {
        for tall in 1..40 {
            let mut s = space(50.0, false);
            floor(&mut s);
            let high = f64::from(tall) * 0.37;
            falls(&mut s, 2, (0.0, 0.5 + high), boxed(1.0, 1.0));
            for _ in 0..(ticks * 1.5) as u32 {
                s.step(1.0 / ticks);
                let y = s.state(2).unwrap().place.y;
                assert!(
                    y > 0.48,
                    "from {high} at {ticks} ticks it was {} deep",
                    0.5 - y
                );
            }
        }
    }
}

#[test]
fn nothing_fast_skips_through_a_thin_wall() {
    for bounce in [0.0, 0.7] {
        for speed in [20.0_f32, 50.0, 300.0] {
            for n in 0..50 {
                let mut s = space(0.0, false);
                still(&mut s, 1, (10.0, 0.0), boxed(0.1, 20.0));
                let body = Body {
                    place: Place::new(f64::from(n) * 0.13, 0.0),
                    moving: v2(speed, 0.0),
                    spinning: n as f32,
                    ..Body::default()
                };
                let part = if n % 2 == 0 {
                    round(0.1)
                } else {
                    boxed(0.2, 0.2)
                };
                s.put(2, body, vec![with(part, |s| s.bounce = bounce)])
                    .unwrap();
                for _ in 0..60 {
                    s.step(TICK);
                }
                let x = s.state(2).unwrap().place.x;
                assert!(x < 10.0, "{speed} from {n}: {x}");
            }
        }
    }
}

#[test]
fn what_passes_over_a_corner_isnt_touched() {
    let mut s = space(0.0, false);
    still(&mut s, 1, (10.0, -1.0), boxed(2.0, 2.0));
    let body = Body {
        place: Place::new(0.0, 0.12),
        moving: v2(100.0, 0.0),
        ..Body::default()
    };
    s.put(2, body, vec![round(0.1)]).unwrap();
    for _ in 0..30 {
        s.step(TICK);
        assert_eq!(s.state(2).unwrap().moving, v2(100.0, 0.0));
    }
}

#[test]
fn a_lift_carries_and_a_door_pushes() {
    let mut s = space(50.0, true);
    floor(&mut s);
    let moved = |x: f64, y: f64| Body {
        kind: Kind::Moved,
        place: Place::new(x, y),
        ..Body::default()
    };
    s.put(5, moved(0.0, 0.5), vec![boxed(4.0, 1.0)]).unwrap();
    s.put(6, moved(20.0, 2.0), vec![boxed(1.0, 4.0)]).unwrap();
    falls(&mut s, 10, (0.0, 1.5), boxed(1.0, 1.0));
    falls(&mut s, 11, (22.0, 0.5), boxed(1.0, 1.0));
    for _ in 0..90 {
        s.step(TICK);
    }
    assert_eq!(s.counts().awake, 0);
    for n in 1..=60 {
        let by = f64::from(n) * 0.05;
        s.glide(5, Place::new(by * 0.5, 0.5 + by), Turn::NONE);
        s.glide(6, Place::new(20.0 + by, 2.0), Turn::NONE);
        s.step(TICK);
        let on = s.state(10).unwrap().place;
        assert!((on.y - by - 1.5).abs() < 0.03, "{n}: {on:?}");
    }
    let on = s.state(10).unwrap().place;
    assert!((on.x - 1.5).abs() < 0.1, "carried across: {on:?}");
    let pushed = s.state(11).unwrap().place;
    assert!((pushed.x - 24.0).abs() < 0.05, "{pushed:?}");
}

#[test]
fn one_way_ground_is_jumped_up_through_and_dropped_through() {
    let mut s = space(50.0, true);
    floor(&mut s);
    let mut shelf = boxed(4.0, 0.4);
    shelf.one_way = Some(v2(0.0, 1.0));
    still(&mut s, 5, (0.0, 3.0), shelf);
    falls(&mut s, 2, (0.0, 0.5), boxed(1.0, 1.0));
    s.set_moving(2, v2(0.0, 24.0), 3.0);
    let mut highest = 0.0_f64;
    for _ in 0..240 {
        s.step(TICK);
        highest = highest.max(s.state(2).unwrap().place.y);
    }
    assert!(highest > 4.5, "it got only to {highest}");
    let y = s.state(2).unwrap().place.y;
    assert!((y - 3.7).abs() < 0.25, "on the shelf at {y}");
    assert!(s.drop_through(2));
    for _ in 0..120 {
        s.step(TICK);
    }
    assert!(s.state(2).unwrap().place.y < 1.0);
}

#[test]
fn taking_away_whats_under_wakes_whats_on_it() {
    let mut s = space(50.0, true);
    floor(&mut s);
    for n in 0..5 {
        falls(&mut s, 10 + n, (0.0, 0.5 + n as f64), boxed(1.0, 1.0));
    }
    for _ in 0..120 {
        s.step(TICK);
    }
    assert_eq!(s.counts().awake, 0);
    s.remove(10);
    let ended = s.step(TICK).ended.clone();
    assert_eq!(ended, [(1, 10), (10, 11)]);
    assert_eq!(s.counts().awake, 4);
    for _ in 0..120 {
        s.step(TICK);
    }
    assert!((s.state(14).unwrap().place.y - 3.5).abs() < 0.05);
}

/// A pile with everything in it, for comparing runs.
pub(crate) fn busy(steps: u32, ticks: f32) -> Space {
    busy_from(space(50.0, true), 0, steps, ticks)
}

pub(crate) fn busy_from(mut s: Space, seed: u64, steps: u32, ticks: f32) -> Space {
    floor(&mut s);
    still(&mut s, 2, (-7.0, 10.0), boxed(1.0, 40.0));
    still(&mut s, 3, (7.0, 10.0), boxed(1.0, 40.0));
    for n in 0..80_u64 {
        let off = (seed * 7 % 13) as f64 * 0.02;
        let at = (
            (n % 8) as f64 * 1.4 - 5.0 + (n / 8 % 2) as f64 * (0.3 + off),
            1.0 + (n / 8) as f64 * (1.3 + off),
        );
        let part = match (n + seed * (n / 5)) % 4 {
            0 => with(round(0.45), |s| s.bounce = 0.5),
            1 => boxed(0.9, 0.7),
            2 => Part::new(Shape::Pill {
                from: v2(-0.3, 0.0),
                to: v2(0.3, 0.0),
                radius: 0.3,
            }),
            _ => Part::new(Shape::outline(&[
                v2(-0.5, -0.5),
                v2(0.5, -0.5),
                v2(0.5, 0.0),
                v2(0.0, 0.0),
                v2(0.0, 0.5),
                v2(-0.5, 0.5),
            ])),
        };
        falls(&mut s, 10 + n, at, part);
        // As a swing in air does, in the end.
        s.remake(10 + n, |b| b.spin_slows = 0.3);
    }
    for n in 0..5_u64 {
        let joint = Joint {
            a: Some(10 + n),
            b: 18 + n,
            at_a: Place::new(0.0, 0.7),
            at_b: v2(0.0, -0.6),
            angle: 0.0,
            hold: Hold::Pin {
                limits: None,
                motor: None,
                spring: None,
            },
            meet: false,
            breaks_at: None,
            breaks_twisted: None,
        };
        assert!(s.put_joint(n, joint));
    }
    for _ in 0..steps {
        s.step(1.0 / ticks);
    }
    s
}

#[test]
fn the_same_start_goes_the_same_way() {
    let once = busy(300, 60.0);
    assert_eq!(once.fingerprint(), busy(300, 60.0).fingerprint());
    // A copy goes on as the one it's from.
    let mut first = busy(100, 60.0);
    let mut second = first.clone();
    for _ in 0..200 {
        first.step(TICK);
        second.step(TICK);
        assert_eq!(first.fingerprint(), second.fingerprint());
    }
    assert_eq!(first.fingerprint(), once.fingerprint());
}

/// The same number on every computer this is tested on. It changes when how
/// things move is changed on purpose, and never otherwise.
#[test]
fn it_goes_the_same_way_on_every_computer() {
    assert_eq!(busy(600, 60.0).fingerprint(), 13_086_406_933_305_174_240);
}

#[test]
fn every_tick_rate_ends_much_the_same() {
    for ticks in [10.0, 30.0, 60.0, 144.0, 240.0] {
        let s = busy((ticks * 8.0) as u32, ticks);
        let counts = s.counts();
        assert!(counts.awake == 0, "{} awake at {ticks} ticks", counts.awake);
        assert!(deepest(&s) < 0.03, "{} deep at {ticks} ticks", deepest(&s));
        for key in s.keys() {
            let at = s.state(key).unwrap().place;
            assert!(
                at.y > -6.0 && at.x.abs() < 8.0,
                "{key} got out at {ticks}: {at:?}"
            );
        }
    }
}

#[test]
fn a_chain_holds_a_heavy_ball() {
    let mut s = space(50.0, false);
    let links = 30_u64;
    for n in 0..links {
        falls(&mut s, 10 + n, (n as f64 + 0.5, 0.0), {
            let mut link = boxed(1.0, 0.25);
            link.weight = 4.0;
            link
        });
    }
    let mut ball = round(1.0);
    ball.weight = 100.0 / std::f32::consts::PI;
    falls(&mut s, 100, (links as f64 + 1.0, 0.0), ball);
    let pin = |a: Option<Key>, b: Key, at_a: Place, at_b: V2| Joint {
        a,
        b,
        at_a,
        at_b,
        angle: 0.0,
        hold: Hold::Pin {
            limits: None,
            motor: None,
            spring: None,
        },
        meet: false,
        breaks_at: None,
        breaks_twisted: None,
    };
    assert!(s.put_joint(0, pin(None, 10, Place::default(), v2(-0.5, 0.0))));
    for n in 1..links {
        assert!(s.put_joint(
            n,
            pin(Some(9 + n), 10 + n, Place::new(0.5, 0.0), v2(-0.5, 0.0))
        ));
    }
    assert!(s.put_joint(
        links,
        pin(Some(9 + links), 100, Place::new(0.5, 0.0), v2(-1.0, 0.0))
    ));
    let mut worst = 0.0_f32;
    for _ in 0..600 {
        s.step(TICK);
        for n in 0..=links {
            let (a, b) = s.joint_ends(n).unwrap();
            worst = worst.max(a.seen_from(b).length());
        }
    }
    println!("the chain's worst gap is {worst}");
    assert!(worst < 0.15, "{worst}");
}

#[test]
fn a_hold_changes_nothing() {
    let mut played = busy(60, 60.0);
    let mut held = played.clone();
    let keys: Vec<Key> = held.keys().filter(|k| *k >= 10).collect();
    for key in &keys {
        held.hold(*key, true);
    }
    for _ in 0..100 {
        let report = held.step(TICK);
        assert!(report.began.is_empty() && report.ended.is_empty() && report.hits.is_empty());
    }
    for key in &keys {
        held.hold(*key, false);
    }
    for _ in 0..200 {
        played.step(TICK);
        held.step(TICK);
        assert_eq!(played.fingerprint(), held.fingerprint());
    }
}

#[test]
fn four_at_a_time_is_the_same_as_one() {
    let mut fours = busy(0, 60.0);
    let mut ones = fours.clone();
    ones.set_settings(Settings {
        one_by_one: true,
        ..*ones.settings()
    });
    for tick in 0..300 {
        fours.step(TICK);
        ones.step(TICK);
        assert_eq!(fours.fingerprint(), ones.fingerprint(), "at tick {tick}");
    }
}

#[test]
fn what_is_let_go_on_something_asleep_rests_on_it_still() {
    let mut space = space(50.0, true);
    floor(&mut space);
    falls(&mut space, 2, (0.0, 0.5), boxed(1.0, 1.0));
    falls(&mut space, 3, (0.0, 1.5), boxed(1.0, 1.0));
    (0..5).for_each(|_| drop(space.step(TICK).clone()));
    space.hold(3, true);
    (0..60).for_each(|_| drop(space.step(TICK).clone()));
    assert!(!space.state(2).unwrap().awake);
    space.hold(3, false);
    for _ in 0..60 {
        let told = space.step(TICK).clone();
        assert!(told.ended.is_empty() && told.began.is_empty(), "{told:?}");
        let y = space.state(3).unwrap().place.y;
        assert!((1.48..1.52).contains(&y), "{y}");
    }
}

#[test]
fn many_taken_away_at_once_part_from_what_stays_once_each() {
    let mut space = space(50.0, true);
    floor(&mut space);
    for key in 0..40 {
        let at = (key as f64 * 0.5 * 1.1, f64::from(key as u32 % 2) + 0.5);
        falls(&mut space, key + 2, at, boxed(0.5, 1.0));
    }
    (0..20).for_each(|_| drop(space.step(TICK).clone()));
    let on_floor = space.touching(1);
    assert!(on_floor.len() > 15);
    let gone: Vec<Key> = (2..42).filter(|k| k % 3 != 0).collect();
    for key in &gone {
        space.remove(*key);
        assert!(space.touching(*key).is_empty());
    }
    assert!(
        on_floor
            .iter()
            .all(|k| !gone.contains(k) || !space.touch(1, *k))
    );
    let left = space.counts().near;
    // One of them back at once, somewhere else.
    falls(&mut space, gone[0], (300.0, 9.0), boxed(0.5, 1.0));
    assert_eq!(space.counts().near, left);
    let mut parted = space.step(TICK).ended.clone();
    parted.retain(|pair| pair.0 == 1);
    let wanted = on_floor.iter().filter(|k| gone.contains(k));
    assert_eq!(parted.len(), wanted.count());
}

#[test]
fn a_pile_put_to_sleep_one_by_one_wakes_as_it_was() {
    let mut space = space(50.0, true);
    floor(&mut space);
    for key in 2..12 {
        falls(&mut space, key, (0.0, key as f64 - 1.5), boxed(1.0, 1.0));
    }
    (0..10).for_each(|_| drop(space.step(TICK).clone()));
    for key in 2..12 {
        space.set_moving(key, V2::ZERO, 0.0);
        space.sleep(key);
        assert!(!space.meetings(key).is_empty());
    }
    let told = space.step(TICK).clone();
    assert!(told.ended.is_empty() && told.began.is_empty(), "{told:?}");
    assert_eq!((space.counts().awake, space.counts().near), (0, 0));
    space.knock(6, v2(0.0, -0.5), None);
    for _ in 0..120 {
        let told = space.step(TICK).clone();
        assert!(told.ended.is_empty() && told.began.is_empty(), "{told:?}");
    }
    let top = space.state(11).unwrap();
    assert!((top.place.y - 9.5).abs() < 0.02 && !top.awake, "{top:?}");
}

#[test]
fn whats_put_down_lying_sleeps_soon_and_whats_leaning_falls() {
    let mut s = space(50.0, true);
    floor(&mut s);
    for n in 0..50 {
        let at = ((n / 10) as f64 * 1.2, (n % 10) as f64 + 0.5);
        falls(&mut s, 10 + n, at, boxed(1.0, 1.0));
    }
    // A pole leaning by one degree.
    let pole = Body {
        place: Place::new(-20.0, 2.0),
        turn: Turn::NONE.turned(1.0_f32.to_radians()),
        ..Body::default()
    };
    s.put(2, pole, vec![boxed(0.02, 4.0)]).unwrap();
    for _ in 0..15 {
        s.step(TICK);
    }
    assert_eq!(s.counts().awake, 1);
    for _ in 0..120 {
        s.step(TICK);
    }
    assert!(s.state(2).unwrap().place.y < 0.1, "{:?}", s.state(2));
}
