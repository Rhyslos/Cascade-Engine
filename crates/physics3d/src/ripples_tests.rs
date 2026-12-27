use super::*;
use crate::areas::{Room, Water};
use crate::body::{Body, Key, Kind, Part};
use crate::maths::Turn;
use crate::shapes::Shape;
use crate::space::{Settings, Space};

const TICK: f32 = 1.0 / 60.0;

/// A pool this far to its sides, its surface at 0 and 4 deep.
fn pool(wide: f32) -> Space {
    let mut space = Space::new(Settings {
        gravity: v3(0.0, -20.0, 0.0),
        ..Settings::default()
    });
    let room = Room::Box {
        at: Place::new(0.0, -2.0, 0.0),
        turn: Turn::NONE,
        half: v3(wide, 2.0, wide),
    };
    space.put_force(1, Box::new(Water::new(room, 0.0)));
    space
}

fn afloat(space: &mut Space, key: Key, size: V3, at: V3) {
    let body = Body {
        place: Place::at(at),
        ..Body::default()
    };
    let part = Part {
        weight: 0.5,
        ..Part::new(Shape::a_box(size.x, size.y, size.z))
    };
    space.put(key, body, vec![part]).unwrap();
}

fn high(space: &Space, x: f64, z: f64) -> f32 {
    space.surface(1, Place::new(x, 0.0, z)).unwrap().0 as f32
}

fn steps(space: &mut Space, seconds: f32) {
    for _ in 0..(seconds / TICK).round() as u32 {
        space.step(TICK);
    }
}

#[test]
fn a_ring_goes_out_as_fast_as_it_should_comes_back_from_the_sides_and_dies() {
    let mut space = pool(10.0);
    assert!(space.stir(Place::default(), 0.8, 0.5));
    assert!((high(&space, 0.0, 0.0) - 0.5).abs() < 0.05);
    steps(&mut space, 1.5);
    let top = (0..40).map(|n| (high(&space, f64::from(n) * 0.25, 0.0), n));
    let (tall, n) = top.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    let far = 0.25 * n as f32;
    assert!((4.0..6.0).contains(&far), "its top's {far} off after 1.5 s");
    assert!(tall > 0.02, "{tall}");
    // As far along each way.
    let along = high(&space, 0.0, f64::from(far));
    assert!((along - tall).abs() < 0.2 * tall, "{along} {tall}");
    assert!(high(&space, 9.8, 0.0).abs() < 0.01);
    // At the side it piles up, and comes back.
    let mut side = 0.0_f32;
    for _ in 0..150 {
        space.step(TICK);
        side = side.max(high(&space, 9.8, 0.0).abs());
    }
    assert!(side > 0.01, "at the side: {side}");
    steps(&mut space, 25.0);
    assert!(space.ripples(1).unwrap().is_calm());
    assert!(!space.stir(Place::new(30.0, 0.0, 0.0), 0.5, 1.0), "past it");
}

#[test]
fn what_falls_in_is_told_once_and_wakes_and_lifts_what_floats_near() {
    let mut space = pool(8.0);
    afloat(&mut space, 1, v3(1.0, 0.4, 1.0), v3(3.0, -0.0, 0.0));
    steps(&mut space, 12.0);
    let rests = space.state(1).unwrap();
    assert!(!rests.awake, "it lies still");
    assert!(space.ripples(1).unwrap().at(rests.place, 0.0).0.abs() < 0.01);
    afloat(&mut space, 2, v3(1.0, 1.0, 1.0), v3(-1.5, 4.0, 0.0));
    let (mut told, mut lifted) = (Vec::new(), 0.0_f32);
    for _ in 0..240 {
        let report = space.step(TICK);
        told.extend(report.splashes.clone());
        let is = space.state(1).unwrap();
        lifted = lifted.max((is.place.y - rests.place.y).abs() as f32);
    }
    let [splash] = told.as_slice() else {
        panic!("once: {told:?}");
    };
    assert_eq!((splash.who, splash.water), (2, 1));
    assert!((splash.speed - 11.5).abs() < 2.5, "{}", splash.speed);
    assert!(splash.at.y.abs() < 0.2);
    assert!((0.02..0.6).contains(&lifted), "{lifted}");
    steps(&mut space, 40.0);
    assert!(!space.state(1).unwrap().awake && !space.state(2).unwrap().awake);
    assert!(high(&space, 0.0, 5.0).abs() < 0.01);
}

#[test]
fn a_boat_moved_on_leaves_a_wake_behind_it() {
    let mut space = pool(40.0);
    let hull = Body {
        kind: Kind::Moved,
        place: Place::new(-20.0, 0.0, 0.0),
        ..Body::default()
    };
    let part = Part::new(Shape::a_box(4.0, 1.0, 1.6));
    space.put(5, hull, vec![part]).unwrap();
    for tick in 1..=240 {
        let to = Place::new(-20.0 + f64::from(tick) * 0.1, 0.0, 0.0);
        space.glide(5, to, Turn::NONE);
        space.step(TICK);
    }
    // At 4, its bow at 6.
    let most = |from: f64, to: f64| {
        let all = (0..200).map(|n| from + (to - from) * f64::from(n) / 200.0);
        all.flat_map(|x| [-3.0, -1.5, 0.0, 1.5, 3.0].map(|z| (x, z)))
            .map(|(x, z)| high(&space, x, z).abs())
            .fold(0.0, f32::max)
    };
    assert!(most(-10.0, 1.0) > 0.05, "{}", most(-10.0, 1.0));
    assert!(most(9.0, 14.0) < 0.02, "calm ahead: {}", most(9.0, 14.0));
}

#[test]
fn it_goes_the_same_way_again_and_takes_little_time() {
    let run = || {
        let mut space = pool(30.0);
        for n in 0..12 {
            let at = v3(
                4.0 * (n % 4) as f32 - 6.0,
                2.0 + n as f32,
                3.0 * (n / 4) as f32,
            );
            afloat(&mut space, n + 1, v3(1.0, 0.7, 1.3), at);
        }
        steps(&mut space, 6.0);
        (1..=12)
            .map(|key| space.state(key).unwrap())
            .collect::<Vec<_>>()
    };
    let began = std::time::Instant::now();
    let first = run();
    let took = began.elapsed().as_secs_f64() * 1000.0 / 360.0;
    println!("scale | water stirred by 12 crates | {took:.2} ms a tick");
    assert_eq!(first, run());
}
