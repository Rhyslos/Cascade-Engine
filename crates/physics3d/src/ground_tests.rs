use super::*;
use crate::body::{Body, Key, Kind, Part};
use crate::maths::{Place, Turn, v3};
use crate::solids::Barrel;
use crate::space::{Settings, Space};

const TICK: f32 = 1.0 / 60.0;

/// A number between -0.5 and 0.5, always the same for the same three.
fn mix(i: usize, j: usize, k: u32) -> f32 {
    let mut x = (i as u32).wrapping_mul(0x9E37_79B1)
        ^ (j as u32).wrapping_mul(0x85EB_CA77)
        ^ k.wrapping_mul(0xC2B2_AE3D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 13;
    (x & 0xffff) as f32 / 65_536.0 - 0.5
}

type High = dyn Fn(f32, f32) -> f32;

/// Triangles over a level grid `long` by `wide` with corners every `each`,
/// each `high` where it is, moved about by `shaken` of that. From -5 on, and as
/// far to either side.
fn hills(high: &High, long: f32, wide: f32, each: f32, shaken: f32) -> Vec<[V3; 3]> {
    let (rows, lanes) = ((long / each) as usize, (wide / each) as usize);
    let corner = |i: usize, j: usize| {
        let x = (i as f32 + shaken * mix(i, j, 7)) * each - 5.0;
        let z = (j as f32 + shaken * mix(i, j, 8)) * each - wide * 0.5;
        v3(x, high(x, z), z)
    };
    let mut all = Vec::new();
    for i in 0..rows {
        for j in 0..lanes {
            let [a, b, c, d] = [
                corner(i, j),
                corner(i, j + 1),
                corner(i + 1, j),
                corner(i + 1, j + 1),
            ];
            if (i + j) % 2 == 0 {
                all.extend([[a, b, c], [d, c, b]]);
            } else {
                all.extend([[a, b, d], [a, d, c]]);
            }
        }
    }
    all
}

fn ground_of(triangles: Vec<[V3; 3]>, grip: f32) -> Shape {
    let surface = Surface {
        grip,
        rolls: 0.0,
        ..Surface::default()
    };
    let all = triangles.into_iter().map(|t| (t, 0));
    Ground::new(all, vec![surface]).unwrap().into()
}

fn stand(space: &mut Space, key: Key, shape: Shape) {
    let body = Body {
        kind: Kind::Still,
        ..Body::default()
    };
    space.put(key, body, vec![Part::new(shape)]).unwrap();
}

fn space() -> Space {
    Space::new(Settings::default())
}

/// The ground's key: what falls comes before what it falls on.
const LAND: Key = 1 << 48;

/// The shapes that go over it, and how far each one's middle is from what it
/// stands on.
fn movers() -> [(&'static str, Shape, f32); 5] {
    let barrel = Shape::Other(Arc::new(Barrel::new(0.3, 0.4).unwrap()));
    [
        ("box", Shape::a_box(1.0, 1.0, 1.0), 0.5),
        ("long box", Shape::a_box(2.0, 0.2, 0.3), 0.1),
        ("ball", Shape::ball(0.5), 0.5),
        (
            "pill",
            Shape::Pill {
                half: 0.4,
                round: 0.3,
            },
            0.7,
        ),
        ("barrel", barrel, 0.3),
    ]
}

/// What `shape` does sent along x at `speed`, landing askew: its highest hop
/// over where it should be or how far it's sunk, its slowest and its fastest
/// spin, once it's lain half a second.
fn slides(space: &mut Space, shape: Shape, up: f32, speed: f32, high: &High) -> [f32; 3] {
    let is_pill = matches!(shape, Shape::Pill { .. });
    let body = Body {
        place: Place::at(v3(0.0, high(0.0, 0.31) + up + 0.05, 0.31)),
        turn: Turn::about(V3::UP, -0.4),
        moving: v3(speed, 0.0, 0.0),
        // A pill on its end falls over by itself, which isn't the ground's doing.
        turn_locks: if is_pill {
            [true, false, true]
        } else {
            [false; 3]
        },
        sleeps: false,
        ..Body::default()
    };
    let mut part = Part::new(shape);
    part.surface.grip = 0.0;
    part.surface.rolls = 0.0;
    space.put(1, body, vec![part]).unwrap();
    let far = if speed < 3.0 { 12.0 } else { 40.0 };
    let (mut hop, mut slowest, mut spin) = (0.0f32, f32::INFINITY, 0.0f32);
    for n in 0..1_200 {
        space.step(TICK);
        let state = space.state(1).unwrap();
        if state.place.x > far {
            break;
        }
        if n > 30 {
            let at = state.place.near();
            hop = hop.max((at.y - up - high(at.x, at.z)).abs() - SLOP);
            slowest = slowest.min(state.moving.x);
            spin = spin.max(state.spinning.length());
        }
    }
    [hop, slowest / speed, spin]
}

#[test]
fn nothing_trips_on_level_ground_however_its_cut() {
    let level: &High = &|_, _| 0.0;
    for each in [1.0, 0.3] {
        let triangles = hills(level, 50.0, 6.0, each, 0.6);
        let ground = ground_of(triangles, 0.0);
        for (name, shape, up) in movers() {
            for speed in [2.0, 10.0, 25.0] {
                let mut space = space();
                stand(&mut space, LAND, ground.clone());
                let [hop, slowest, spin] = slides(&mut space, shape.clone(), up, speed, level);
                assert!(
                    hop < 0.001 && slowest > 0.99 && spin < 0.05,
                    "{name} at {speed} on {each}: {hop} {slowest} {spin}"
                );
            }
        }
    }
}

#[test]
fn over_hills_and_creases_it_goes_as_over_the_same_cut_finer() {
    let shapes: [(&str, &High); 3] = [
        ("valley", &|x, _| 0.004 * (x - 18.0) * (x - 18.0)),
        ("hill", &|x, _| -0.0008 * (x - 18.0) * (x - 18.0)),
        ("crease", &|x, _| (x - 12.0).max(0.0) * 0.21),
    ];
    for (what, high) in shapes {
        for (name, shape, up) in movers().into_iter().filter(|m| m.0 != "pill") {
            for speed in [4.0, 10.0] {
                let ends = [1.0, 0.25].map(|each| {
                    let mut space = space();
                    let ground = ground_of(hills(high, 45.0, 5.0, each, 0.0), 0.0);
                    stand(&mut space, LAND, ground);
                    let body = Body {
                        place: Place::at(v3(0.0, high(0.0, 0.0) + up + 0.02, 0.13)),
                        moving: v3(speed, 0.0, 0.0),
                        sleeps: false,
                        ..Body::default()
                    };
                    let mut part = Part::new(shape.clone());
                    (part.surface.grip, part.surface.rolls) = (0.0, 0.0);
                    space.put(1, body, vec![part]).unwrap();
                    for _ in 0..(20.0 / speed / TICK) as u32 {
                        space.step(TICK);
                    }
                    space.state(1).unwrap().place.near()
                });
                let off = (ends[0] - ends[1]).length();
                assert!(off < 0.5, "{name} at {speed} over a {what}: {ends:?}");
            }
        }
    }
}

#[test]
fn things_come_to_rest_on_fine_and_rough_ground_and_none_is_lost() {
    let rough: &High = &|x, z| 0.5 * (x * 0.9).sin() * (z * 0.7).cos() + 0.2 * (x * 2.3).cos();
    let mut space = space();
    stand(
        &mut space,
        LAND,
        ground_of(hills(rough, 40.0, 40.0, 0.4, 0.3), 0.8),
    );
    for n in 0..300u64 {
        let i = n as usize;
        let (_, shape, _) = movers()[i % 5].clone();
        let at = v3(
            5.0 + 20.0 * (mix(i, 1, 1) + 0.5),
            3.0 + 0.1 * n as f32,
            24.0 * mix(i, 2, 2),
        );
        let body = Body {
            place: Place::at(at),
            turn: Turn::about(v3(0.6, 0.0, 0.8), 3.0 * mix(i, 3, 3)),
            spin_slows: 0.3,
            ..Body::default()
        };
        let mut part = Part::new(shape);
        part.surface.rolls = 0.1;
        space.put(1 + n, body, vec![part]).unwrap();
    }
    for _ in 0..60 * 25 {
        space.step(TICK);
    }
    let mut asleep = 0;
    for n in 0..300u64 {
        let state = space.state(1 + n).unwrap();
        let at = state.place.near();
        if at.x > -4.0 && at.x < 34.0 && at.z.abs() < 19.0 {
            assert!(at.y > rough(at.x, at.z) - 0.1, "{n} fell through: {at:?}");
        }
        asleep += i32::from(!state.awake);
    }
    assert!(asleep > 285, "{asleep} of 300 lie still");
}

#[test]
fn a_thousand_small_fast_things_thrown_at_rough_ground_all_stay_on_it() {
    let rough: &High = &|x, z| 0.5 * (x * 0.9).sin() * (z * 0.7).cos() + 0.2 * (x * 2.3).cos();
    let mut space = space();
    let land = ground_of(hills(rough, 60.0, 60.0, 0.5, 0.3), 0.8);
    stand(&mut space, LAND, land);
    for n in 0..1_000u64 {
        let i = n as usize;
        let at = v3(
            25.0 + 40.0 * mix(i, 1, 1),
            4.0 + 6.0 * (mix(i, 4, 1) + 0.5),
            40.0 * mix(i, 2, 2),
        );
        let body = Body {
            place: Place::at(at),
            turn: Turn::about(v3(0.6, 0.0, 0.8), 3.0 * mix(i, 3, 3)),
            moving: v3(8.0 * mix(i, 5, 5), -60.0, 8.0 * mix(i, 6, 6)),
            spinning: v3(40.0 * mix(i, 7, 7), 0.0, 40.0 * mix(i, 8, 8)),
            ..Body::default()
        };
        let shape = match i % 3 {
            0 => Shape::ball(0.1),
            1 => Shape::a_box(0.2, 0.2, 0.2),
            _ => Shape::a_box(0.8, 0.06, 0.06),
        };
        space.put(1 + n, body, vec![Part::new(shape)]).unwrap();
    }
    for _ in 0..180 {
        space.step(TICK);
    }
    for n in 0..1_000u64 {
        let at = space.state(1 + n).unwrap().middle.near();
        if (-4.0..54.0).contains(&at.x) && at.z.abs() < 29.0 {
            assert!(at.y > rough(at.x, at.z) - 0.1, "{n} went through: {at:?}");
        }
    }
}

/// The twelve triangles of a box, facing out.
fn box_of(low: V3, high: V3) -> Vec<[V3; 3]> {
    let half = (high - low) * 0.5;
    let middle = (high + low) * 0.5;
    let mut all = Vec::new();
    Shape::a_box(2.0 * half.x, 2.0 * half.y, 2.0 * half.z)
        .skin(&mut |t| all.push(t.map(|p| p + middle)));
    all
}

#[test]
fn a_closed_model_is_solid_all_round_and_fast_things_stop_at_it() {
    let wall = ground_of(box_of(v3(5.0, -3.0, -3.0), v3(5.1, 3.0, 3.0)), 0.5);
    // Long ones swing past their ends: that's for what stops spinning things.
    for (name, shape, _) in movers().into_iter().filter(|m| m.0 != "long box") {
        for n in 0..10 {
            let mut space = Space::new(Settings {
                gravity: V3::ZERO,
                ..Settings::default()
            });
            stand(&mut space, LAND, wall.clone());
            let body = Body {
                place: Place::at(v3(0.17 * n as f32, 0.4 * mix(n, 0, 1), mix(n, 0, 2))),
                turn: Turn::about(v3(0.0, 0.6, 0.8), mix(n, 0, 3) * 6.0),
                moving: v3(100.0, 0.0, 0.0),
                ..Body::default()
            };
            space.put(1, body, vec![Part::new(shape.clone())]).unwrap();
            for _ in 0..60 {
                space.step(TICK);
                let x = space.state(1).unwrap().middle.x;
                assert!(x < 5.0, "{name} {n} went through: {x}");
            }
        }
    }
}

#[test]
fn something_half_on_ice_and_half_on_grass_turns_towards_the_grass() {
    let slab = |low: f32, high: f32| {
        [
            [v3(-9.0, 0.0, low), v3(-9.0, 0.0, high), v3(90.0, 0.0, low)],
            [v3(90.0, 0.0, high), v3(90.0, 0.0, low), v3(-9.0, 0.0, high)],
        ]
    };
    let all = slab(-9.0, 0.0)
        .map(|t| (t, 0))
        .into_iter()
        .chain(slab(0.0, 9.0).map(|t| (t, 1)));
    let grips = [0.0, 0.8].map(|grip| Surface {
        grip,
        ..Surface::default()
    });
    let ground: Shape = Ground::new(all, grips.to_vec()).unwrap().into();
    let mut space = space();
    stand(&mut space, LAND, ground);
    let body = Body {
        place: Place::new(0.0, 0.25, 0.0),
        moving: v3(8.0, 0.0, 0.0),
        ..Body::default()
    };
    space
        .put(1, body, vec![Part::new(Shape::a_box(1.5, 0.5, 1.5))])
        .unwrap();
    for _ in 0..30 {
        space.step(TICK);
    }
    let state = space.state(1).unwrap();
    // The side on the grass, forward of it, drags: it turns from right to
    // forward.
    assert!(state.spinning.y < -0.5, "{state:?}");
    assert!((state.place.y - 0.25).abs() < 0.01);
}

#[test]
fn a_crate_on_fine_ground_touches_it_once_and_sleeps() {
    let level: &High = &|_, _| 0.0;
    let mut space = space();
    stand(
        &mut space,
        LAND,
        ground_of(hills(level, 10.0, 6.0, 0.3, 0.5), 0.6),
    );
    let body = Body {
        place: Place::new(0.0, 0.6, 0.0),
        ..Body::default()
    };
    space
        .put(1, body, vec![Part::new(Shape::a_box(1.0, 1.0, 1.0))])
        .unwrap();
    for _ in 0..20 {
        space.step(TICK);
    }
    assert_eq!(space.counts().points, 4);
    assert_eq!(space.meetings(1).len(), 4);
    for _ in 0..60 {
        space.step(TICK);
    }
    let state = space.state(1).unwrap();
    assert!(!state.awake && (state.place.y - 0.5).abs() < 0.004);
}

/// Boxes of any size side by side, their tops at 0 but for up to `rough` of
/// them: as boxes, or as closed models.
fn boxes(space: &mut Space, seed: usize, rough: f32, as_models: bool) {
    let mut key = LAND;
    let (mut x, mut i) = (-5.0f32, seed * 1_000);
    while x < 45.0 {
        let wide = 1.05 + 0.9 * mix(i, 0, 1);
        let (mut z, mut j) = (-3.0f32, 0);
        while z < 3.0 {
            let long = 1.2 + mix(i, j, 2);
            let half = 0.5 + 0.4 * mix(i, j, 3);
            let top = rough * mix(i, j, 4);
            let middle = v3(x + 0.5 * wide, top - half, z + 0.5 * long);
            let shape = if as_models {
                let half = v3(0.5 * wide, half, 0.5 * long);
                ground_of(box_of(-half, half), 0.0)
            } else {
                Shape::a_box(wide, 2.0 * half, long)
            };
            let body = Body {
                kind: Kind::Still,
                place: Place::at(middle),
                ..Body::default()
            };
            let mut part = Part::new(shape);
            (part.surface.grip, part.surface.rolls) = (0.0, 0.0);
            space.put(key, body, vec![part]).unwrap();
            (key, j, z) = (key + 1, j + 1, z + long);
        }
        (i, x) = (i + 1, x + wide);
    }
}

#[test]
fn nothing_trips_on_a_floor_of_separate_boxes() {
    let level: &High = &|_, _| 0.0;
    let mut tripped: Vec<String> = Vec::new();
    // Up to a centimetre higher and lower is as good as level.
    for (floors, rough, as_models) in [(12, 0.0, false), (6, 0.01, false), (10, 0.0, true)] {
        for seed in 0..floors {
            for (name, shape, up) in movers() {
                for speed in [2.0, 10.0, 25.0] {
                    let mut space = space();
                    boxes(&mut space, seed, rough, as_models);
                    let [hop, slowest, spin] = slides(&mut space, shape.clone(), up, speed, level);
                    let allowed = if as_models {
                        [0.003, 0.99, 2.0]
                    } else if rough > 0.0 {
                        [0.012, 0.9, 5.0]
                    } else {
                        [0.001, 0.99, 1.0]
                    };
                    if hop > allowed[0] || slowest < allowed[1] || spin > allowed[2] {
                        tripped.push(format!(
                            "{name} at {speed} on floor {seed}, rough {rough}, {as_models}: {hop} {slowest} {spin}"
                        ));
                    }
                }
            }
        }
    }
    assert!(tripped.is_empty(), "{}", tripped.join("\n"));
}

#[test]
fn a_wall_and_a_kerb_of_boxes_still_stop_things() {
    for seed in 0..6 {
        for (name, shape, up) in movers() {
            for speed in [2.0, 10.0, 25.0] {
                for kerb in [1.0, 0.05] {
                    let mut space = space();
                    boxes(&mut space, seed, 0.0, false);
                    for n in 0..8 {
                        let body = Body {
                            kind: Kind::Still,
                            place: Place::at(v3(8.0, 0.5 * kerb, n as f32 - 3.5)),
                            ..Body::default()
                        };
                        let part = Part::new(Shape::a_box(1.0, kerb, 1.0));
                        space
                            .put(LAND + 9_000 + n as u64, body, vec![part])
                            .unwrap();
                    }
                    let body = Body {
                        place: Place::at(v3(0.0, up + 0.05, 0.31)),
                        moving: v3(speed, 0.0, 0.0),
                        ..Body::default()
                    };
                    let mut part = Part::new(shape.clone());
                    (part.surface.grip, part.surface.rolls) = (0.0, 0.0);
                    space.put(1, body, vec![part]).unwrap();
                    let (mut farthest, mut lowest) = (0.0f32, f32::INFINITY);
                    for _ in 0..240 {
                        space.step(TICK);
                        let at = space.state(1).unwrap().middle.near();
                        farthest = farthest.max(at.x);
                        if at.x > 40.0 || at.z.abs() > 2.5 {
                            break;
                        }
                        lowest = lowest.min(at.y);
                    }
                    let is_flat = matches!(shape, Shape::Box { .. });
                    if kerb > 0.5 || (is_flat && speed < 3.0) {
                        assert!(
                            farthest < 7.8,
                            "{name} at {speed} got past {kerb}: {farthest}"
                        );
                    }
                    assert!(lowest > 0.05, "{name} at {speed} fell through: {lowest}");
                }
            }
        }
    }
}

/// Two triangles across the way, facing back along it, `x` ahead: nothing
/// behind them.
fn sheet(x: f32) -> Shape {
    let [a, b, c, d] =
        [[-4.0, -4.0], [-4.0, 4.0], [4.0, -4.0], [4.0, 4.0]].map(|[y, z]| v3(x, y, z));
    ground_of(vec![[a, b, c], [d, c, b]], 0.4)
}

#[test]
fn fast_and_spinning_things_never_go_through_a_thin_wall_or_a_sheet() {
    let pole = Shape::a_box(2.0, 0.1, 0.1);
    let walls = [
        ("wall", Shape::a_box(0.05, 8.0, 8.0), v3(5.0, 0.0, 0.0)),
        ("sheet", sheet(5.0), V3::ZERO),
    ];
    let mut through: Vec<String> = Vec::new();
    for (what, wall, at) in walls {
        for (name, shape) in [("ball", Shape::ball(0.1)), ("pole", pole.clone())] {
            for n in 0..50 {
                let mut space = Space::new(Settings {
                    gravity: V3::ZERO,
                    ..Settings::default()
                });
                let body = Body {
                    kind: Kind::Still,
                    place: Place::at(at),
                    ..Body::default()
                };
                space
                    .put(LAND, body, vec![Part::new(wall.clone())])
                    .unwrap();
                let spin = v3(mix(n, 1, 1), mix(n, 1, 2), mix(n, 1, 3)) * 120.0;
                let body = Body {
                    place: Place::at(v3(0.04 * n as f32, mix(n, 1, 4), mix(n, 1, 5))),
                    turn: Turn::about(v3(0.0, 0.6, 0.8), 6.0 * mix(n, 1, 6)),
                    moving: v3(20.0 + 2.0 * n as f32, 4.0 * mix(n, 1, 7), 0.0),
                    spinning: spin,
                    ..Body::default()
                };
                space.put(1, body, vec![Part::new(shape.clone())]).unwrap();
                for _ in 0..90 {
                    space.step(TICK);
                    let state = space.state(1).unwrap();
                    let is_by_it = state.middle.y.abs() < 3.0 && state.middle.z.abs() < 3.0;
                    if state.middle.x > 5.0 && is_by_it {
                        through.push(format!("{name} {n} went through a {what}"));
                        break;
                    }
                }
            }
        }
    }
    assert!(through.is_empty(), "{}", through.join("\n"));
}

#[test]
fn what_passes_two_centimetres_over_a_corner_isnt_touched() {
    let mut space = Space::new(Settings {
        gravity: V3::ZERO,
        ..Settings::default()
    });
    stand(&mut space, LAND, Shape::a_box(1.0, 1.0, 1.0));
    let body = Body {
        place: Place::new(-8.0, 0.62, 0.0),
        moving: v3(60.0, 0.0, 0.0),
        spinning: v3(30.0, 0.0, 0.0),
        ..Body::default()
    };
    space
        .put(1, body, vec![Part::new(Shape::ball(0.1))])
        .unwrap();
    for _ in 0..30 {
        space.step(TICK);
    }
    let state = space.state(1).unwrap();
    assert!((state.middle.x - 22.0).abs() < 1.0e-3 && (state.middle.y - 0.62).abs() < 1.0e-5);
}

#[test]
fn what_cant_be_ground_says_why_and_slivers_are_left_out() {
    let one = [v3(0.0, 0.0, 0.0), v3(0.0, 0.0, 1.0), v3(1.0, 0.0, 0.0)];
    let made =
        |all: Vec<[V3; 3]>| Ground::new(all.into_iter().map(|t| (t, 0)), vec![Surface::default()]);
    assert_eq!(made(vec![one, [one[0]; 3]]).unwrap().count(), 1);
    assert!(made(vec![[one[0]; 3]]).is_err());
    assert!(made(vec![[v3(f32::NAN, 0.0, 0.0), one[1], one[2]]]).is_err());
    assert!(Ground::new([(one, 1)], vec![Surface::default()]).is_err());
    let twice = made(vec![one]).unwrap().sized(2.0);
    assert_eq!(twice.threes[0].corners()[1], v3(0.0, 0.0, 2.0));
    assert_eq!(twice.bounds.high.x, 2.0);
    let mut space = space();
    let falls = space.put(
        1,
        Body::default(),
        vec![Part::new(ground_of(vec![one], 0.5))],
    );
    assert!(falls.unwrap_err().to_string().contains("can't fall"));
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_things_on_ground() {
    let rough: &High = &|x, z| 0.4 * (x * 0.5).sin() * (z * 0.4).cos();
    let triangles = hills(rough, 112.0, 112.0, 0.5, 0.3);
    let many = triangles.len();
    let start = std::time::Instant::now();
    let ground = ground_of(triangles, 0.6);
    println!(
        "scale | ground of {many} triangles made ready in {:.0} ms",
        start.elapsed().as_secs_f64() * 1.0e3
    );
    let mut space = Space::new(Settings {
        sleep_after: 1.0e9,
        ..Settings::default()
    });
    stand(&mut space, LAND, ground);
    for n in 0..200u64 {
        let at = v3(
            10.0 + (n % 15) as f32 * 2.5,
            2.0,
            (n / 15) as f32 * 2.5 - 17.0,
        );
        let body = Body {
            place: Place::at(at),
            ..Body::default()
        };
        let shape = Shape::a_box(1.0, 1.0, 1.0);
        space.put(1 + n, body, vec![Part::new(shape)]).unwrap();
    }
    let mut took: Vec<f64> = (0..300)
        .map(|_| {
            let start = std::time::Instant::now();
            space.step(TICK);
            start.elapsed().as_secs_f64() * 1.0e3
        })
        .collect();
    took.sort_by(f64::total_cmp);
    println!(
        "scale | 200 crates on {many} triangles | {:.2} ms a tick, {:.2} the slowest (budget 3 ms)",
        took[150], took[299]
    );
}

/// Ground of heights in pieces `ACROSS` cells wide, each a part of one body.
fn in_pieces(high: &dyn Fn(i32, i32) -> Option<f32>, pieces: i32) -> Vec<Part> {
    let own = |px: i32, pz: i32| piece(high, px, pz);
    let mut parts = Vec::new();
    for px in 0..pieces {
        for pz in 0..pieces {
            let mut part = Part::new(Shape::from(own(px, pz)));
            part.surface.rolls = 0.0;
            parts.push(part);
        }
    }
    parts
}

const ACROSS: i32 = 8;

fn cell(high: &dyn Fn(i32, i32) -> Option<f32>, x: i32, z: i32) -> Vec<[V3; 3]> {
    let at = |x: i32, z: i32| Some(v3(x as f32, high(x, z)?, z as f32));
    let all = (|| Some([at(x, z)?, at(x + 1, z)?, at(x + 1, z + 1)?, at(x, z + 1)?]))();
    let Some([a, b, c, d]) = all else {
        return Vec::new();
    };
    vec![[a, d, c], [a, c, b]]
}

fn piece(high: &dyn Fn(i32, i32) -> Option<f32>, px: i32, pz: i32) -> Ground {
    let (x, z) = (px * ACROSS, pz * ACROSS);
    let (mut own, mut beside) = (Vec::new(), Vec::new());
    for cx in x - 1..=x + ACROSS {
        for cz in z - 1..=z + ACROSS {
            let inside = (x..x + ACROSS).contains(&cx) && (z..z + ACROSS).contains(&cz);
            let made = cell(high, cx, cz);
            if inside { &mut own } else { &mut beside }.extend(made);
        }
    }
    let own = own.into_iter().map(|three| (three, 0));
    Ground::beside(own, Vec::new(), beside).unwrap_or_else(|_| Ground::none())
}

#[test]
fn a_ball_rolls_over_where_pieces_of_ground_meet_and_falls_where_its_dug() {
    let flat = |_: i32, _: i32| Some(0.0);
    let mut space = Space::new(Settings::default());
    let still = Body {
        kind: Kind::Still,
        ..Body::default()
    };
    space.put(1 << 40, still, in_pieces(&flat, 4)).unwrap();
    let mut ball = Part::new(Shape::ball(0.4));
    ball.surface.rolls = 0.0;
    let sent = |at: V3, moving: V3| Body {
        place: Place::at(at),
        moving,
        ..Body::default()
    };
    space
        .put(1, sent(v3(1.0, 0.4, 7.9), v3(6.0, 0.0, 0.7)), vec![ball])
        .unwrap();
    let crate_of = Part::new(Shape::a_box(1.0, 1.0, 1.0));
    space
        .put(
            2,
            sent(v3(24.0, 0.5, 24.0), V3::ZERO),
            vec![crate_of.clone()],
        )
        .unwrap();
    space
        .put(3, sent(v3(4.0, 0.5, 28.0), V3::ZERO), vec![crate_of])
        .unwrap();
    let mut highest: f32 = 0.0;
    for _ in 0..240 {
        space.step(1.0 / 60.0);
        let ball = space.state(1).unwrap();
        highest = highest.max((ball.place.near().y - 0.4).abs());
    }
    assert!(highest < 0.004, "it hopped {highest}");
    let ball = space.state(1).unwrap();
    assert!(ball.place.near().x > 18.0, "{ball:?}");
    for _ in 0..60 {
        space.step(1.0 / 60.0);
    }
    assert!(!space.state(2).unwrap().awake && !space.state(3).unwrap().awake);
    // A pit under the one where four pieces meet, and all of a piece gone.
    let dug = |x: i32, z: i32| {
        let near = (x - 24).abs() <= 2 && (z - 24).abs() <= 2;
        (x < 8 || z < 8 || x > 16 || z > 16).then_some(if near { -2.0 } else { 0.0 })
    };
    for px in 0..4 {
        for pz in 0..4 {
            let which = (px * 4 + pz) as usize;
            if px + pz >= 2 {
                assert!(space.reshape(1 << 40, which, piece(&dug, px, pz).into()));
            }
        }
    }
    assert!(!space.reshape(1 << 40, 16, Ground::none().into()));
    assert!(space.state(2).unwrap().awake, "what stood there is awake");
    for _ in 0..90 {
        space.step(1.0 / 60.0);
    }
    let fell = space.state(2).unwrap().place.near();
    assert!((fell.y + 1.5).abs() < 0.02, "{fell:?}");
    let other = space.state(3).unwrap().place.near();
    assert!((other.y - 0.5).abs() < 0.02, "{other:?}");
    space
        .put(
            4,
            sent(v3(12.0, 1.0, 12.0), V3::ZERO),
            vec![Part::new(Shape::ball(0.4))],
        )
        .unwrap();
    for _ in 0..60 {
        space.step(1.0 / 60.0);
    }
    assert!(space.state(4).unwrap().place.near().y < -2.0, "a hole");
}

#[test]
fn even_cells_make_the_same_ground_as_their_triangles() {
    let high = |x: i32, z: i32| 0.8 * mix((x + 9) as usize, (z + 9) as usize, 5);
    let is_hole = |x: i32, z: i32| (x, z) == (3, 4) || (x, z) == (8, 2);
    let is_first = |x: i32, z: i32| (x + z) % 3 != 0;
    let corner = |x: i32, z: i32| v3(x as f32, high(x, z), z as f32);
    let (mut own, mut beside) = (Vec::new(), Vec::new());
    for z in -1..=ACROSS {
        for x in -1..=ACROSS {
            if is_hole(x, z) {
                continue;
            }
            let (a, b) = (corner(x, z), corner(x + 1, z));
            let (c, d) = (corner(x + 1, z + 1), corner(x, z + 1));
            let two = if is_first(x, z) {
                [[a, d, c], [a, c, b]]
            } else {
                [[a, d, b], [d, c, b]]
            };
            if (0..ACROSS).contains(&x) && (0..ACROSS).contains(&z) {
                own.extend(two.map(|three| (three, 0)));
            } else {
                beside.extend(two);
            }
        }
    }
    let slow = Ground::beside(own, Vec::new(), beside).unwrap();
    let cell = |x: i32, z: i32| (!is_hole(x, z)).then_some((is_first(x, z), 0));
    let quick = Ground::of_cells(ACROSS, &corner, &cell, Vec::new());
    assert_eq!(slow.threes.len(), quick.threes.len());
    for (a, b) in slow.threes.iter().zip(&quick.threes) {
        assert_eq!((a.middle, a.out, a.is_level), (b.middle, b.out, b.is_level));
        assert_eq!(a.next, b.next, "{a:?}");
    }
    assert_eq!(slow.bounds, quick.bounds);
}
