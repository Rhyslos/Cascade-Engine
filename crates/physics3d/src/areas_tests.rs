use super::*;
use crate::body::{Body, Key, Part};
use crate::shapes::Shape;
use crate::solids::Barrel;
use crate::space::{Settings, Space};

const TICK: f32 = 1.0 / 60.0;
const FALLS: f32 = 20.0;

/// A deep, wide pool, its surface at 0.
fn sea() -> Water {
    let room = Room::Box {
        at: Place::new(0.0, -50.0, 0.0),
        turn: Turn::NONE,
        half: v3(200.0, 60.0, 200.0),
    };
    Water::new(room, 0.0)
}

fn at_sea() -> Space {
    let mut space = Space::new(Settings {
        gravity: v3(0.0, -FALLS, 0.0),
        ..Settings::default()
    });
    space.put_force(1, Box::new(sea()));
    space
}

/// One of `shape` weighing `heavy` a cubic unit, at `at`, turned.
fn put(space: &mut Space, key: Key, shape: Shape, heavy: f32, at: V3, turn: Turn) {
    let body = Body {
        place: Place::at(at),
        turn,
        ..Body::default()
    };
    let part = Part {
        weight: heavy,
        ..Part::new(shape)
    };
    space.put(key, body, vec![part]).unwrap();
}

fn steps(space: &mut Space, seconds: f32) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        space.step(TICK);
    }
}

/// How much of the body's skin's room is under 0, tried at many places.
fn under(space: &Space, key: Key, shape: &Shape) -> f32 {
    let state = space.state(key).unwrap();
    let solid = shape.solid();
    let table = state.turn.table();
    let bounds = solid.bounds(V3::ZERO, &table);
    let (mut all, mut wet) = (0, 0);
    let each = 40;
    for n in 0..each * each * each {
        let share = |n: i32| (n as f32 + 0.5) / each as f32;
        let by = v3(
            share(n % each),
            share(n / each % each),
            share(n / each / each),
        );
        let p = bounds.low + (bounds.high - bounds.low).each_by(by);
        // Inside if it's behind the farthest side every way.
        let own = table.back(p);
        let is_in = (0..200).all(|n| {
            let up = 1.0 - (n as f32 + 0.5) / 100.0;
            let round = n as f32 * 2.4;
            let wide = (1.0 - up * up).sqrt();
            let way = v3(wide * round.cos(), up, wide * round.sin());
            (own - solid.farthest(way)).dot(way) <= solid.round()
        });
        if is_in {
            all += 1;
            wet += i32::from(p.y + (state.middle.y as f32) < 0.0);
        }
    }
    wet as f32 / all as f32
}

#[test]
fn what_is_half_as_heavy_as_water_floats_half_under_and_rests() {
    let barrel = Shape::Other(Arc::new(Barrel::new(0.6, 0.4).unwrap()));
    let shapes = [
        Shape::a_box(1.0, 1.0, 1.0),
        Shape::ball(0.5),
        Shape::Pill {
            half: 0.5,
            round: 0.3,
        },
        barrel,
        Shape::a_box(4.0, 0.3, 1.0),
    ];
    for (n, shape) in shapes.into_iter().enumerate() {
        for heavy in [0.5, 0.2, 0.8] {
            let mut space = at_sea();
            let turn = Turn::about(v3(0.6, 0.0, 0.8), 0.3);
            put(&mut space, 7, shape.clone(), heavy, v3(0.0, 0.6, 0.0), turn);
            steps(&mut space, 40.0);
            let state = space.state(7).unwrap();
            assert!(
                !state.awake,
                "{n}, {heavy}: {:?} {:?}",
                state.moving, state.spinning
            );
            let share = under(&space, 7, &shape);
            assert!((share - heavy).abs() < 0.03, "{n}, {heavy}: {share}");
        }
    }
}

#[test]
fn a_plank_on_its_edge_lies_down_and_a_post_does_too() {
    for (size, turn) in [
        (v3(3.0, 1.0, 0.2), Turn::NONE),
        (v3(0.3, 4.0, 0.3), Turn::NONE),
        (v3(3.0, 1.0, 0.2), Turn::about(v3(1.0, 0.0, 0.0), 0.1)),
    ] {
        let mut space = at_sea();
        let shape = Shape::a_box(size.x, size.y, size.z);
        put(&mut space, 7, shape, 0.5, v3(0.0, 0.1, 0.0), turn);
        // A breath of a push, as nothing's ever quite upright.
        space.set_moving(7, V3::ZERO, v3(0.01, 0.0, 0.007));
        steps(&mut space, 30.0);
        let state = space.state(7).unwrap();
        // Its longest side is level, and its broadest up.
        let table = state.turn.table();
        let [a, b, c] = table.ways;
        let up = if size.y > 2.0 {
            b.y.abs()
        } else {
            1.0 - c.y.abs()
        };
        assert!(up < 0.02, "{size:?}: {:?}", [a, b, c]);
    }
}

#[test]
fn a_flat_board_sinks_slower_than_one_on_its_edge() {
    let sinks = |turn: Turn| {
        let mut space = at_sea();
        let board = Shape::a_box(2.0, 0.1, 2.0);
        put(&mut space, 7, board, 2.5, v3(0.0, -2.0, 0.0), turn);
        steps(&mut space, 2.0);
        -space.state(7).unwrap().middle.y as f32 - 2.0
    };
    let flat = sinks(Turn::NONE);
    let on_edge = sinks(Turn::about(v3(1.0, 0.0, 0.0), HALF));
    assert!(on_edge > 2.0 * flat && flat > 1.0, "{flat} {on_edge}");
}

/// A quarter turn.
const HALF: f32 = std::f32::consts::FRAC_PI_2;

#[test]
fn a_stone_sinks_and_lies_on_the_bottom_and_a_cork_shoots_up_and_calms() {
    let mut space = at_sea();
    let floor = Body {
        kind: crate::body::Kind::Still,
        place: Place::new(0.0, -8.0, 0.0),
        ..Body::default()
    };
    space
        .put(1, floor, vec![Part::new(Shape::a_box(60.0, 2.0, 60.0))])
        .unwrap();
    put(
        &mut space,
        7,
        Shape::ball(0.5),
        2.5,
        v3(0.0, 3.0, 0.0),
        Turn::NONE,
    );
    put(
        &mut space,
        8,
        Shape::ball(0.2),
        0.1,
        v3(5.0, -6.0, 0.0),
        Turn::NONE,
    );
    let mut highest = f32::MIN;
    for _ in 0..20 * 60 {
        space.step(TICK);
        highest = highest.max(space.state(8).unwrap().place.near().y);
    }
    let (stone, cork) = (space.state(7).unwrap(), space.state(8).unwrap());
    assert!(
        (stone.place.y + 6.5).abs() < 0.02 && !stone.awake,
        "{stone:?}"
    );
    // Out of the water a little, never flung.
    assert!((0.0..1.5).contains(&highest), "{highest}");
    assert!(cork.place.y > 0.1 && !cork.awake, "{cork:?}");
}

#[test]
fn light_thin_things_stay_calm_at_every_tick_rate() {
    for ticks in [20.0, 60.0, 144.0f32] {
        for size in [v3(1.0, 0.02, 1.0), v3(0.05, 0.05, 0.05), v3(6.0, 0.1, 0.1)] {
            let mut space = at_sea();
            let shape = Shape::a_box(size.x, size.y, size.z);
            let turn = Turn::about(v3(0.8, 0.0, 0.6), 0.2);
            put(&mut space, 7, shape, 0.05, v3(0.0, 0.3, 0.0), turn);
            let mut fastest = 0.0f32;
            for n in 0..(ticks * 12.0) as u32 {
                space.step(1.0 / ticks);
                if n as f32 > ticks * 9.0 {
                    let state = space.state(7).unwrap();
                    fastest = fastest.max(state.moving.length() + state.spinning.length());
                }
            }
            assert!(fastest < 0.05, "{size:?} at {ticks}: {fastest}");
        }
    }
}

#[test]
fn a_current_takes_things_along_and_mud_holds_them() {
    let mut space = at_sea();
    let flows = v3(2.0, 0.0, 0.0);
    space.put_force(
        1,
        Box::new(Water {
            current: flows,
            ..sea()
        }),
    );
    put(
        &mut space,
        7,
        Shape::a_box(1.0, 1.0, 1.0),
        0.5,
        V3::ZERO,
        Turn::NONE,
    );
    steps(&mut space, 15.0);
    let going = space.state(7).unwrap().moving;
    assert!((going - flows).length() < 0.1, "{going:?}");
    let sinks = |thick: f32| {
        let mut space = at_sea();
        space.put_force(1, Box::new(Water { thick, ..sea() }));
        put(
            &mut space,
            7,
            Shape::ball(0.5),
            2.0,
            v3(0.0, -1.0, 0.0),
            Turn::NONE,
        );
        steps(&mut space, 1.0);
        -space.state(7).unwrap().moving.y
    };
    assert!(sinks(1.0) > 2.0 && sinks(200.0) < 0.3);
}

#[test]
fn deep_is_told_only_in_the_water() {
    let space = at_sea();
    assert_eq!(space.deep(Place::new(3.0, -2.5, 1.0)), Some(2.5));
    for dry in [Place::new(0.0, 0.1, 0.0), Place::new(300.0, -1.0, 0.0)] {
        assert_eq!(space.deep(dry), None);
    }
}

/// A surface with waves: a force the water knows nothing of.
#[derive(Debug)]
struct Slope(f32);

impl Surface for Slope {
    fn high(&self, at: Place, _: f64, _: f32) -> (f64, V3) {
        let up = v3(-self.0, 1.0, 0.0).unit_or(V3::UP);
        (at.x * f64::from(self.0), up)
    }
}

#[test]
fn a_boat_on_a_slanting_surface_leans_with_it() {
    let mut space = at_sea();
    let water = Water {
        surface: Arc::new(Slope(0.3)),
        ..sea()
    };
    space.put_force(1, Box::new(water));
    put(
        &mut space,
        7,
        Shape::a_box(3.0, 0.4, 2.0),
        0.5,
        V3::ZERO,
        Turn::NONE,
    );
    space.remake(7, |body| body.locks = [true, false, true]);
    steps(&mut space, 12.0);
    let up = space.state(7).unwrap().turn.table().ways[1];
    let wanted = v3(-0.3, 1.0, 0.0).unit_or(V3::UP);
    assert!((up - wanted).length() < 0.1, "{up:?} {wanted:?}");
}

fn in_air(force: impl Force + 'static) -> Space {
    let mut space = Space::new(Settings {
        gravity: v3(0.0, -FALLS, 0.0),
        ..Settings::default()
    });
    space.put_force(1, Box::new(force));
    space
}

#[test]
fn wind_takes_the_light_by_the_side_they_show_and_never_past_itself() {
    let goes = v3(12.0, 0.0, 0.0);
    let mut space = in_air(Wind {
        room: Room::Everywhere,
        goes,
        strength: 1.0,
    });
    let card = Shape::a_box(0.05, 1.0, 1.0);
    let hung = |space: &mut Space, key, heavy, turn| {
        put(
            space,
            key,
            card.clone(),
            heavy,
            v3(0.0, 0.0, 9.0 * key as f32),
            turn,
        );
        space.remake(key, |body| {
            body.gravity = 0.0;
            body.turn_locks = [true; 3];
        });
    };
    hung(&mut space, 2, 0.1, Turn::NONE);
    hung(&mut space, 3, 5.0, Turn::NONE);
    hung(&mut space, 4, 0.1, Turn::about(V3::UP, HALF));
    let fast = |space: &Space, key| space.state(key).unwrap().moving.x;
    steps(&mut space, 0.05);
    let (light, heavy, edge) = (fast(&space, 2), fast(&space, 3), fast(&space, 4));
    assert!(
        light > 5.0 * heavy && light > 3.0 * edge,
        "{light} {heavy} {edge}"
    );
    steps(&mut space, 60.0);
    assert!((10.0..12.01).contains(&fast(&space, 2)));
}

#[test]
fn gravity_of_a_place_a_pull_and_thick_air_do_as_they_say() {
    let room = Room::Box {
        at: Place::new(0.0, 0.0, 0.0),
        turn: Turn::about(V3::UP, 0.7),
        half: v3(10.0, 10.0, 10.0),
    };
    let ball = Shape::ball(0.3);
    let pull = v3(3.0, 0.0, 0.0);
    let mut space = in_air(Gravity {
        room,
        pull,
        instead: true,
    });
    put(&mut space, 7, ball.clone(), 1.0, V3::ZERO, Turn::NONE);
    put(
        &mut space,
        8,
        ball.clone(),
        1.0,
        v3(0.0, 0.0, 40.0),
        Turn::NONE,
    );
    steps(&mut space, 1.0);
    let (inside, outside) = (space.state(7).unwrap(), space.state(8).unwrap());
    assert!((inside.moving - pull).length() < 0.02, "{inside:?}");
    assert!((outside.moving.y + FALLS).abs() < 0.1, "{outside:?}");

    let mut space = in_air(Thick {
        room,
        slows: 4.0,
        spin_slows: 4.0,
    });
    put(&mut space, 7, ball.clone(), 9.0, V3::ZERO, Turn::NONE);
    space.set_moving(7, V3::ZERO, v3(0.0, 8.0, 0.0));
    steps(&mut space, 1.0);
    let state = space.state(7).unwrap();
    let falls = FALLS / 4.0 * (1.0 - (-4.0f32).exp());
    assert!((state.moving.y + falls).abs() < 0.05, "{state:?}");
    assert!((state.spinning.y - 8.0 * (-4.0f32).exp()).abs() < 0.02);

    // Round a point and round it, never flung off or through it.
    let mut space = in_air(Pull {
        room: Room::Everywhere,
        to: Place::default(),
        strength: 10.0,
        round: V3::ZERO,
        fades: 0.0,
    });
    put(&mut space, 7, ball, 1.0, v3(5.0, 0.0, 0.0), Turn::NONE);
    space.remake(7, |body| body.gravity = 1.0);
    space.set_settings(Settings {
        gravity: V3::ZERO,
        ..Settings::default()
    });
    space.set_moving(7, v3(0.0, 0.0, 50.0f32.sqrt()), V3::ZERO);
    for _ in 0..60 * 20 {
        space.step(TICK);
        let far = space.state(7).unwrap().middle.near().length();
        assert!((4.3..5.7).contains(&far), "{far}");
    }
}

#[test]
fn a_room_is_felt_smoothly_at_its_edge() {
    let ball = Room::Ball {
        at: Place::new(1.0, 0.0, 0.0),
        round: 4.0,
    };
    let share = |x: f64| ball.share(Place::new(x, 0.0, 0.0), 0.5);
    assert_eq!([share(1.0), share(5.0), share(5.6)], [1.0, 0.5, 0.0]);
    let bounds = ball.bounds().unwrap();
    assert_eq!((bounds.low.x, bounds.high.y), (-3.0, 4.0));
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_crates_at_sea() {
    let mut space = at_sea();
    for n in 0..1_000u64 {
        let at = v3((n % 32) as f32 * 1.6, 0.2, (n / 32) as f32 * 1.6);
        let shape = if n % 2 == 0 {
            Shape::a_box(1.0, 1.0, 1.0)
        } else {
            Shape::ball(0.5)
        };
        put(&mut space, 10 + n, shape, 0.5, at, Turn::NONE);
    }
    let mut took = |what: &str| {
        let start = std::time::Instant::now();
        steps(&mut space, 1.0);
        let each = start.elapsed().as_secs_f64() * 1.0e3 / 60.0;
        println!("scale | 1000 {what} in 3D | {each:.2} ms a tick");
        space.take_force(1);
    };
    took("floating");
    took("falling, as many as float,");
}
