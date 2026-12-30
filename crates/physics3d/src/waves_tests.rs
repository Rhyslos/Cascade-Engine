use super::*;
use crate::areas::{Room, Water};
use crate::body::{Body, Part};
use crate::maths::Turn;
use crate::shapes::Shape;
use crate::space::{Settings, Space};
use std::sync::Arc;

const TICK: f32 = 1.0 / 60.0;

fn at_sea(waves: Waves) -> Space {
    let mut space = Space::new(Settings {
        gravity: v3(0.0, -20.0, 0.0),
        ..Settings::default()
    });
    let room = Room::Box {
        at: Place::new(0.0, -50.0, 0.0),
        turn: Turn::NONE,
        half: v3(400.0, 50.0, 400.0),
    };
    let water = Water {
        surface: Arc::new(waves),
        ..Water::new(room, 0.0)
    };
    space.put_force(1, Box::new(water));
    space
}

fn afloat(space: &mut Space, size: V3) {
    let part = Part {
        weight: 0.5,
        ..Part::new(Shape::a_box(size.x, size.y, size.z))
    };
    space.put(1, Body::default(), vec![part]).unwrap();
}

#[test]
fn they_go_their_way_never_higher_than_told_and_face_as_they_slope() {
    let waves = Waves::new(3.0, 0.8, 14.0, v3(1.0, 0.0, 0.0));
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for n in 0..4000 {
        let at = Place::new(f64::from(n) * 0.37, 0.0, f64::from(n % 91) * 1.3);
        let now = f64::from(n % 60) * 0.21;
        let (is, up) = waves.high(at, now, 0.0);
        (low, high) = (low.min(is), high.max(is));
        // The way out of it is as its height changes round it.
        let by = |x: f64, z: f64| {
            let at = Place::new(at.x + x, 0.0, at.z + z);
            waves.high(at, now, 0.0).0
        };
        let slope = |a: f64, b: f64| ((a - b) / 0.02) as f32;
        let wanted = v3(
            -slope(by(0.01, 0.0), by(-0.01, 0.0)),
            1.0,
            -slope(by(0.0, 0.01), by(0.0, -0.01)),
        );
        assert!((up - wanted.unit_or(V3::UP)).length() < 1e-3, "{up:?}");
    }
    assert!(high <= 3.8 && high > 3.45, "{high}");
    assert!((2.2..2.55).contains(&low), "{low}");
    // The main one's top goes on to the right as fast as it should.
    let main = waves.all[0];
    let speed = main.goes / main.turns[0];
    assert!((speed - (20.0_f64 * 14.0 / std::f64::consts::TAU).sqrt()).abs() < 1e-6);
}

#[test]
fn too_high_for_how_long_they_are_theyre_made_lower() {
    let waves = Waves::new(0.0, 50.0, 10.0, V3::ZERO);
    assert!((waves.highest() - highest_for(10.0)).abs() < 1e-6);
    assert!(waves.highest() < 1.0);
    let calm = Waves::new(0.0, 0.0, 10.0, V3::ZERO);
    let (high, up) = calm.high(Place::new(3.0, 0.0, 4.0), 7.0, 0.0);
    assert_eq!((high, up), (0.0, V3::UP));
    assert!(!calm.stirs(0.0));
}

#[test]
fn a_crate_rides_them_and_a_long_ship_hardly_feels_the_short_ones() {
    let rides = |size: V3| {
        let waves = Waves::new(0.0, 0.5, 8.0, v3(1.0, 0.0, 0.0));
        let mut space = at_sea(waves.clone());
        afloat(&mut space, size);
        let (mut off, mut leans, mut rises) = (0.0_f32, 0.0_f32, 0.0_f32);
        for tick in 0..1800 {
            space.step(TICK);
            let state = space.state(1).unwrap();
            if tick > 300 {
                let (high, _) = waves.high(state.middle, space.now(), 0.0);
                off = off.max((state.middle.y - high).abs() as f32);
                let up = state.turn.turn(V3::UP);
                leans = leans.max(up.y.acos().to_degrees());
                rises = rises.max(state.middle.y.abs() as f32);
            }
        }
        let state = space.state(1).unwrap();
        assert!(state.awake, "waves leave nothing in peace");
        let drifts = state.middle.near().length();
        assert!(drifts < 12.0, "it's carried along slowly: {drifts}");
        (off, leans, rises)
    };
    let (off, leans, rises) = rides(v3(0.6, 0.6, 0.6));
    assert!(off < 0.35, "it stays by the surface: {off}");
    assert!(rises > 0.25 && leans > 4.0, "{rises} {leans}");
    let (_, leans, rises) = rides(v3(24.0, 2.0, 5.0));
    assert!(rises < 0.15 && leans < 2.0, "{rises} {leans}");
}

#[test]
fn deep_down_its_calm() {
    let waves = Waves::new(0.0, 0.5, 8.0, v3(1.0, 0.0, 0.0));
    let fast = |deep: f64| waves.goes(Place::new(0.0, -deep, 0.0), 0.0, 0.0).length();
    assert!(
        fast(0.0) > 10.0 * fast(10.0),
        "{} {}",
        fast(0.0),
        fast(10.0)
    );
    assert!(waves.stirs(0.0) && waves.stirs(-1.0) && !waves.stirs(60.0));
}

#[test]
fn a_whole_net_of_places_is_as_each_is_by_itself() {
    let waves = Waves::new(3.0, 0.5, 9.0, v3(1.0, 0.0, 0.4));
    let from = Place::new(812.5, 1.0, -77.0);
    let ways = [v3(0.8, 0.1, 0.6), v3(-0.6, 0.2, 0.8)];
    let (across, ahead) = ([-30.0, -1.0, 0.0, 2.5], [0.0, 4.0, 91.0]);
    let all = waves.laid(12.3, (from, ways), [&across, &ahead]);
    assert_eq!(all.len(), 12);
    let places = ahead
        .iter()
        .flat_map(|z| across.iter().map(move |x| (*x, *z)));
    for ((x, z), (high, up)) in places.zip(all) {
        let own = waves.high(from.moved(ways[0] * x + ways[1] * z), 12.3, 0.0);
        assert!((own.0 - high).abs() < 1.0e-4, "{x} {z}: {own:?} {high}");
        assert!((own.1 - up).length() < 1.0e-4, "{x} {z}: {own:?} {up:?}");
    }
}
