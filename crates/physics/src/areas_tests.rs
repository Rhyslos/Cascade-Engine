use super::*;
use crate::body::{Body, Part};
use crate::shapes::Shape;
use crate::space::Settings;

const TICK: f32 = 1.0 / 60.0;

fn pool(low: V2, high: V2, does: Does) -> Area {
    Area {
        pieces: vec![vec![low, v2(high.x, low.y), high, v2(low.x, high.y)]],
        from: Place::from([0.0, 0.0]),
        does,
    }
}

fn water(heavy: f32) -> Area {
    let does = Does::Water {
        heavy,
        current: V2::ZERO,
        thick: 3.0,
    };
    pool(v2(-20.0, -20.0), v2(20.0, 0.0), does)
}

fn with(shape: Shape, at: [f32; 2], weight: f32) -> Space {
    let mut space = Space::new(Settings {
        gravity: v2(0.0, -50.0),
        ..Settings::default()
    });
    let body = Body {
        place: Place::from(at),
        weight: Some(weight),
        ..Body::default()
    };
    let part = Part {
        shape,
        ..Part::new(Shape::boxed(v2(1.0, 1.0)))
    };
    space.put(1, body, vec![part]).unwrap();
    space
}

fn run(space: &mut Space, areas: &[Area], ticks: u32) {
    let gravity = space.settings().gravity;
    for _ in 0..ticks {
        let state = space.state(1).unwrap();
        let going = Going {
            middle: state.middle,
            moving: state.moving,
            spinning: state.spinning,
            weight: state.weight,
            turning: state.turning,
        };
        let outlines = space.outlines(1);
        for area in areas {
            if let Some(felt) = area.felt(&outlines, &going, gravity, TICK) {
                space.bear(1, felt.push, felt.twist);
            }
        }
        space.step(TICK);
    }
}

#[test]
fn half_as_heavy_as_water_floats_half_under_and_rests() {
    for (shape, weight) in [
        (Shape::boxed(v2(1.0, 1.0)), 1.0),
        (Shape::boxed(v2(3.0, 0.5)), 1.5),
        (
            Shape::Round {
                radius: 0.5,
                at: V2::ZERO,
            },
            std::f32::consts::PI * 0.25,
        ),
    ] {
        let mut space = with(shape, [0.0, 2.0], weight);
        run(&mut space, &[water(2.0)], 900);
        let state = space.state(1).unwrap();
        assert!(state.middle.y.abs() < 0.02, "half under: {state:?}");
        assert!(!state.awake, "it rests: {state:?}");
    }
    let mut space = with(Shape::boxed(v2(1.0, 1.0)), [0.0, 2.0], 3.0);
    run(&mut space, &[water(2.0)], 120);
    assert!(space.state(1).unwrap().middle.y < -3.0, "heavier sinks");
}

#[test]
fn wind_takes_the_broad_side_harder_and_never_blows_past_itself() {
    let does = Does::Wind {
        speed: v2(12.0, 0.0),
        strength: 1.0,
    };
    let wind = pool(v2(-500.0, -500.0), v2(500.0, 500.0), does);
    let speeds = [[0.2, 2.0], [2.0, 0.2]].map(|size| {
        let mut space = with(Shape::boxed(V2::from(size)), [0.0, 0.0], 1.0);
        run(&mut space, std::slice::from_ref(&wind), 10);
        space.state(1).unwrap().moving.x
    });
    assert!(speeds[0] > speeds[1] * 4.0, "{speeds:?}");
    let mut space = with(Shape::boxed(v2(2.0, 2.0)), [0.0, 0.0], 0.05);
    for _ in 0..200 {
        run(&mut space, std::slice::from_ref(&wind), 1);
        assert!(space.state(1).unwrap().moving.x < 12.1);
    }
}

#[test]
fn how_much_is_inside_agrees_with_counting_points() {
    let ring = [v2(-1.0, -0.5), v2(0.8, -0.9), v2(1.2, 0.7), v2(-0.4, 1.0)];
    for (dx, dy) in [(0.0, 0.0), (0.9, 0.3), (-1.1, 0.8), (3.0, 0.0)] {
        let of = [
            v2(dx - 0.7, dy - 0.6),
            v2(dx + 0.7, dy - 0.6),
            v2(dx, dy + 0.9),
        ];
        let part = inside(&ring, &of);
        let got = if part.len() > 2 {
            bulk_inside(&part).area
        } else {
            0.0
        };
        let step = 0.01;
        let mut count = 0;
        for x in -300..300 {
            for y in -300..300 {
                let p = v2(x as f32 * step, y as f32 * step);
                let within =
                    crate::cutting::is_inside(&ring, p) && crate::cutting::is_inside(&of, p);
                count += u32::from(within);
            }
        }
        let slow = count as f32 * step * step;
        assert!((got - slow).abs() < 0.03, "{got} {slow}");
    }
}

#[test]
fn a_pull_fades_out_and_settles_at_its_point_and_thick_air_stops_things() {
    let does = Does::Pull {
        at: Place::from([0.0, 0.0]),
        strength: 60.0,
        round: 0.0,
        reach: 5.0,
    };
    let pull = pool(v2(-50.0, -50.0), v2(50.0, 50.0), does);
    let slow = Does::Slow {
        going: 4.0,
        spinning: 4.0,
    };
    let slow = pool(v2(-50.0, -50.0), v2(50.0, 50.0), slow);
    let calm = |at| {
        let mut space = with(Shape::boxed(v2(0.5, 0.5)), at, 2.0);
        space.set_settings(Settings {
            gravity: V2::ZERO,
            ..*space.settings()
        });
        space
    };
    let mut near = calm([3.0, 1.0]);
    run(&mut near, &[pull.clone(), slow.clone()], 600);
    let at = near.state(1).unwrap().middle;
    assert!(at.x.abs() < 0.05 && at.y.abs() < 0.05, "{at:?}");
    let mut far = calm([6.0, 0.0]);
    run(&mut far, &[pull], 60);
    assert!((far.state(1).unwrap().middle.x - 6.0).abs() < 0.001);
    let mut going = calm([0.0, 0.0]);
    going.set_moving(1, v2(10.0, 0.0), 5.0);
    run(&mut going, &[slow], 60);
    let state = going.state(1).unwrap();
    assert!(state.moving.x < 0.3 && state.spinning < 0.2, "{state:?}");
}
