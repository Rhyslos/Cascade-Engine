use super::*;
use crate::areas::{Room, Water};
use crate::body::{Body, Hollow, Part};
use crate::maths::v3;
use crate::shapes::Shape;
use crate::space::{Settings, Space};

const G: f32 = 20.0;
const TICK: f32 = 1.0 / 60.0;

fn tank(at: V3, half: V3, full: f32) -> Tank {
    Tank {
        middle: Place::at(at),
        turn: Turn::NONE,
        half,
        full,
    }
}

fn hole(at: V3, sides: [Beyond; 2]) -> Opening {
    Opening {
        middle: Place::at(at),
        edges: [v3(0.0, 0.0, 0.2), v3(0.0, 0.2, 0.0)],
        sides,
    }
}

#[test]
fn however_its_turned_theres_as_much_water_and_it_lies_level() {
    let half = v3(2.0, 0.5, 1.0);
    for n in 0..40 {
        let turn = Turn::about(v3(0.3, 0.2 * n as f32 - 3.0, 1.0), 0.37 * n as f32);
        for full in [0.02, 0.3, 0.5, 0.77, 0.99] {
            let tank = Tank {
                turn,
                ..tank(v3(4.0, 7.0, 1.0), half, full)
            };
            let held = tank.held();
            let off = (held.room - full * tank.most()).abs();
            assert!(off < 1.0e-3 * tank.most(), "{n} {full}: {held:?}");
            // Its skin is closed, and holds just that much.
            let (mut room, mut sides) = (0.0, V3::ZERO);
            tank.skin(&mut |[a, b, c], out| {
                let one = (b - a).cross(c - a) * 0.5;
                assert!(one.dot(out) >= -1.0e-4 && a.y <= tank.stands() + 1.0e-4);
                room += a.dot(one) * (1.0 / 3.0);
                sides += one;
            });
            assert!((room - held.room).abs() < 1.0e-2, "{room} {held:?}");
            assert!(sides.length() < 1.0e-3, "{sides:?}");
            assert!(held.middle.y < tank.stands());
        }
    }
}

#[test]
fn upright_its_as_high_as_its_full_and_its_middle_halfway() {
    let held = tank(V3::ZERO, v3(2.0, 1.0, 3.0), 0.25);
    assert!((held.level() + 0.5).abs() < 1.0e-6);
    let is = held.held();
    assert!((is.flat - 24.0).abs() < 1.0e-3 && (is.middle.y + 0.75).abs() < 1.0e-4);
    for full in [0.0, 1.0] {
        let is = tank(V3::ZERO, v3(2.0, 1.0, 3.0), full).held();
        assert!((is.room - 48.0 * full).abs() < 1.0e-3, "{is:?}");
    }
}

#[test]
fn it_runs_till_both_stand_alike_and_none_is_lost() {
    let mut tanks = [
        tank(v3(-1.0, 0.0, 0.0), v3(1.0, 1.0, 1.0), 0.9),
        tank(v3(2.0, 0.0, 0.0), v3(2.0, 1.0, 1.0), 0.0),
    ];
    let all = |t: &[Tank; 2]| t[0].full * t[0].most() + t[1].full * t[1].most();
    let was = all(&tanks);
    let hole = hole(v3(0.0, -0.8, 0.0), [Beyond::Tank(0), Beyond::Tank(1)]);
    let mut first = 0.0;
    for tick in 0..1200 {
        let goes = run(&mut tanks, &[hole], G, TICK)[0];
        assert!(goes >= 0.0, "never back: {goes}");
        if tick == 0 {
            first = goes;
        }
    }
    // Out of a hole 1.6 deep, as fast as something fallen that far.
    let sums = 0.6 * 0.16 * (2.0 * G * 1.6_f32).sqrt();
    assert!((first - sums).abs() < 0.03 * sums, "{first} {sums}");
    assert!((all(&tanks) - was).abs() < 1.0e-3);
    assert!(
        (tanks[0].level() - tanks[1].level()).abs() < 0.01,
        "{tanks:?}"
    );
}

#[test]
fn it_runs_out_down_to_a_hole_and_in_from_the_sea_to_its_level() {
    let mut out = [tank(V3::ZERO, v3(1.0, 1.0, 1.0), 1.0)];
    let leak = hole(v3(1.0, 0.0, 0.0), [Beyond::Tank(0), Beyond::Air(None)]);
    for _ in 0..6000 {
        run(&mut out, &[leak], G, TICK);
    }
    // To its lowest edge, near enough.
    assert!((0.38..0.46).contains(&out[0].full), "{}", out[0].full);
    // Into one that stands under there, what fell out of the first.
    let mut two = [
        tank(V3::ZERO, v3(1.0, 1.0, 1.0), 1.0),
        tank(v3(2.0, -4.0, 0.0), v3(1.0, 1.0, 1.0), 0.0),
    ];
    let falls = Opening {
        sides: [Beyond::Tank(0), Beyond::Air(Some(1))],
        ..leak
    };
    for _ in 0..6000 {
        run(&mut two, &[falls], G, TICK);
    }
    assert!((two[0].full + two[1].full - 1.0).abs() < 1.0e-3 && two[1].full > 0.5);
    let mut sinks = [tank(V3::ZERO, v3(1.0, 1.0, 1.0), 0.0)];
    let hole = hole(v3(1.0, -0.5, 0.0), [Beyond::Water(0.4), Beyond::Tank(0)]);
    for _ in 0..6000 {
        run(&mut sinks, &[hole], G, TICK);
    }
    assert!(
        (sinks[0].level() - 0.4).abs() < 0.01,
        "{}",
        sinks[0].level()
    );
    // Over the sea's level, nothing.
    let dry = Opening {
        middle: Place::new(1.0, 0.8, 0.0),
        ..hole
    };
    let mut stays = [tank(V3::ZERO, v3(1.0, 1.0, 1.0), 0.0)];
    assert_eq!(run(&mut stays, &[dry], G, TICK), [0.0]);
}

/// A ship of thin plates 4 wide, 2 high and 8 long that weighs 24, about
/// `at`, open on top, with a hold in it.
fn ship(space: &mut Space, at: V3) -> Hollow {
    let plate = |shape: Shape, at: V3| Part {
        at,
        ..Part::new(shape)
    };
    let parts = vec![
        plate(Shape::a_box(4.0, 0.2, 8.0), v3(0.0, -0.9, 0.0)),
        plate(Shape::a_box(0.2, 1.8, 8.0), v3(-1.9, 0.1, 0.0)),
        plate(Shape::a_box(0.2, 1.8, 8.0), v3(1.9, 0.1, 0.0)),
        plate(Shape::a_box(3.6, 1.8, 0.2), v3(0.0, 0.1, -3.9)),
        plate(Shape::a_box(3.6, 1.8, 0.2), v3(0.0, 0.1, 3.9)),
    ];
    let hollow = Hollow {
        shape: Shape::a_box(3.6, 1.8, 7.6),
        at: v3(0.0, 0.1, 0.0),
        turn: Turn::NONE,
    };
    let body = Body {
        place: Place::at(at),
        weight: Some(24.0),
        hollows: vec![hollow.clone()],
        ..Body::default()
    };
    space.put(1, body, parts).unwrap();
    hollow
}

/// The hold as it is now, so `full`.
fn hold(space: &Space, hollow: &Hollow, full: f32) -> Tank {
    let ship = space.state(1).unwrap();
    Tank {
        middle: ship.place.moved(ship.turn.turn(hollow.at)),
        turn: ship.turn,
        half: v3(1.8, 0.9, 3.8),
        full,
    }
}

fn sails(space: &mut Space, hollow: &Hollow, full: f32, seconds: f32) -> Tank {
    let mut tank = hold(space, hollow, full);
    for _ in 0..(seconds / TICK) as usize {
        tank = hold(space, hollow, full);
        space.put_force(2, Box::new(Water::in_tank(tank, Some(1))));
        space.step(TICK);
    }
    tank
}

fn at_sea() -> Space {
    let mut space = Space::new(Settings {
        gravity: v3(0.0, -G, 0.0),
        ..Settings::default()
    });
    let sea = Room::Box {
        at: Place::new(0.0, -20.0, 0.0),
        turn: Turn::NONE,
        half: v3(40.0, 20.0, 40.0),
    };
    space.put_force(1, Box::new(Water::new(sea, 0.0)));
    space
}

#[test]
fn a_ship_floats_by_its_air_and_lower_the_more_water_it_takes_on() {
    let mut space = at_sea();
    let hollow = ship(&mut space, V3::ZERO);
    // 24 over 32 square: 0.75 deep, its foot at -1 from its own place.
    sails(&mut space, &hollow, 0.0, 20.0);
    let at = space.state(1).unwrap();
    assert!((at.place.y - 0.25).abs() < 0.03, "{at:?}");
    assert!(at.turn.turn(V3::UP).y > 0.999, "{at:?}");
    // 0.2 of 49.2 more: 9.85 over the same.
    sails(&mut space, &hollow, 0.2, 20.0);
    let at = space.state(1).unwrap();
    assert!((at.place.y + 0.06).abs() < 0.06, "{at:?}");
    // Brim full it's only its plates, heavier than water.
    sails(&mut space, &hollow, 1.0, 4.0);
    assert!(space.state(1).unwrap().place.y < -3.0);
}

#[test]
fn whats_in_a_dry_hold_is_out_of_the_sea_and_what_floats_there_weighs_on_the_ship() {
    let mut space = at_sea();
    let hollow = ship(&mut space, V3::ZERO);
    sails(&mut space, &hollow, 0.0, 10.0);
    let was = space.state(1).unwrap().place.y;
    let block = Body {
        place: Place::new(0.0, was - 0.3, 0.0),
        weight: Some(0.4),
        ..Body::default()
    };
    let one = vec![Part::new(Shape::a_box(1.0, 1.0, 1.0))];
    space.put(5, block, one).unwrap();
    let lies = |space: &Space| {
        let [ship, block] = [1, 5].map(|key| space.state(key).unwrap());
        (block.place.y - ship.place.y) as f32
    };
    sails(&mut space, &hollow, 0.0, 6.0);
    // On its floor, though that's under the sea's level.
    assert!((lies(&space) + 0.3).abs() < 0.02, "{}", lies(&space));
    let floor = space.state(1).unwrap().place.moved(v3(0.0, -0.79, 2.0));
    assert!(floor.y < -0.3 && space.deep(floor).is_none());
    assert!(space.deep(Place::new(6.0, -0.5, 0.0)).is_some());
    // With water in it, it floats there, and the ship carries it all the same.
    let tank = sails(&mut space, &hollow, 0.4, 20.0);
    let block = space.state(5).unwrap().place.y;
    assert!(
        (block - tank.level() - 0.1).abs() < 0.06,
        "{block} {tank:?}"
    );
    let wet = (24.0 + 0.4 + 0.4 * tank.most()) / 32.0;
    let foot = space.state(1).unwrap().place.y as f32 - 1.0;
    assert!((foot + wet).abs() < 0.04, "{foot} {wet}");
}

#[test]
fn a_hole_in_its_side_sinks_it() {
    let mut space = at_sea();
    let hollow = ship(&mut space, V3::ZERO);
    let mut full = 0.0;
    for tick in 0..60 * 150 {
        let mut tanks = [hold(&space, &hollow, full)];
        let at = space.state(1).unwrap();
        let hole = Opening {
            middle: at.place.moved(at.turn.turn(v3(1.9, -0.6, 2.0))),
            edges: [
                at.turn.turn(v3(0.0, 0.15, 0.0)),
                at.turn.turn(v3(0.0, 0.0, 0.3)),
            ],
            sides: [Beyond::Water(0.0), Beyond::Tank(0)],
        };
        run(&mut tanks, &[hole], G, TICK);
        full = tanks[0].full;
        space.put_force(2, Box::new(Water::in_tank(tanks[0], Some(1))));
        space.step(TICK);
        let at = space.state(1).unwrap();
        if at.place.y < -8.0 {
            break;
        }
        assert!(
            at.moving.length() < 15.0 && at.spinning.length() < 6.0,
            "{tick} {at:?}"
        );
    }
    assert!(
        full > 0.95 && space.state(1).unwrap().place.y < -5.0,
        "{full}"
    );
}
