//! A 3D level's own part of a tick at the sizes it's built towards, timed: run
//! by hand, on a quiet computer, at a stage's end. Each prints a line for
//! docs/scale.md.

use crate::body::Moves;
use crate::character3::{Character3, Goes3};
use crate::in3d::{In3d, Known3, Model3, Shape3, Shell3, Shells, V3};
use crate::input::Frame;
use crate::limp::Which;
use crate::model_is::ModelIs;
use crate::moves3::Moves3;
use crate::reaching3::Limbs;
use crate::reaching3::tests::{add, body};
use crate::solid3::{Body3, Collider3};
use crate::sways3::SwayIs;
use crate::world::{EntityId, World};
use models::{Animation, Between, Bone, Track};
use std::sync::Arc;
use std::time::Instant;

const TICK: f32 = 1.0 / 60.0;

/// The middle time of `count` goes at `each`, in milliseconds, said as `what`.
fn timed(what: &str, count: usize, mut each: impl FnMut()) {
    let mut times: Vec<f64> = (0..count)
        .map(|_| {
            let start = Instant::now();
            each();
            start.elapsed().as_secs_f64() * 1_000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!(
        "scale | {what} | {:.3} ms, {:.3} the slowest",
        times[count / 2],
        times[count - 1]
    );
}

fn thing(world: &mut World, size: V3, at: V3, body: Option<Body3>) -> EntityId {
    let shape = Shape3 {
        size,
        ..Shape3::default()
    };
    let is = In3d {
        shape: Some(shape),
        collider: Some(Collider3::default()),
        body,
        ..In3d::at(at)
    };
    add(world, is)
}

fn floor(world: &mut World) {
    thing(world, [400.0, 1.0, 400.0], [0.0, -1.0, 0.0], None);
    world.tick = TICK;
}

/// `count` crates in a heap, never asleep.
fn crates(world: &mut World, count: usize) {
    let side = (count as f32 / 10.0).sqrt().ceil() as usize;
    for n in 0..count {
        let (x, y, z) = (n % side, n / (side * side), n / side % side);
        let at = [
            x as f32 * 1.05,
            0.1 + 1.1 * y as f32,
            30.0 + z as f32 * 1.05,
        ];
        let body = Body3 {
            moves: Moves::Falls,
            wakeful: true,
            ..Body3::default()
        };
        thing(world, [1.0; 3], at, Some(body));
    }
}

/// Someone with fingers and a tail, 60 bones in all, who walks: every bone has a
/// track of thirty keys.
fn walker() -> Moves3 {
    let mut skeleton = body().skeleton;
    let hands = ["LeftHand", "RightHand"].map(|name| {
        let is = |bone: &Bone| bone.name == name;
        skeleton.bones.iter().position(is).unwrap()
    });
    let mut on = |name: String, on: usize, at: V3| {
        let mut bone = skeleton.bones[on].clone();
        (bone.name, bone.on, bone.stands.at) = (name, Some(on), at);
        skeleton.bones.push(bone);
        skeleton.bones.len() - 1
    };
    for (side, hand) in hands.into_iter().enumerate() {
        for finger in 0..5 {
            let mut at = hand;
            for joint in 0..3 {
                let x = (side as f32 * 2.0 - 1.0) * 0.03;
                let place = [x, 0.0, (finger as f32 - 2.0) * 0.01];
                at = on(format!("Finger{side}{finger}{joint}"), at, place);
            }
        }
    }
    let mut at = 0;
    for n in 0..14 {
        at = on(format!("Tail{n}"), at, [0.0, 0.0, -0.06]);
    }
    let keys = 30;
    let tracks = skeleton.bones.iter().enumerate().map(|(bone, is)| Track {
        bone,
        times: (0..keys).map(|n| n as f32 / keys as f32).collect(),
        between: Between::Line,
        moves: models::Moves::Turn(
            (0..keys)
                .map(|n| {
                    let half = 0.1 * (n as f32 / keys as f32 * std::f32::consts::TAU).sin();
                    let [x, y, z, w] = is.stands.turn;
                    assert_eq!([x, y, z, w], [0.0, 0.0, 0.0, 1.0]);
                    [half.sin(), 0.0, 0.0, half.cos()]
                })
                .collect(),
        ),
    });
    let walk = Animation {
        name: "Walk".into(),
        long: 1.0,
        tracks: tracks.collect(),
    };
    let mut limbs = Limbs::of(&skeleton);
    // Thirty of its skin's corners round each bone.
    for (n, rest) in limbs.rest.clone().iter().enumerate() {
        for corner in 0..30 {
            let turn = corner as f32;
            let at = rest.map(|row| row[3]);
            let off = [0.03 * turn.sin(), 0.002 * turn, 0.03 * turn.cos()];
            limbs
                .skin
                .push((n as u16, [0, 1, 2].map(|n| at[n] + off[n])));
        }
    }
    let facts = crate::animation_is::Facts {
        round: true,
        ..Default::default()
    };
    Moves3 {
        limbs,
        skeleton,
        animations: vec![walk],
        facts: vec![facts],
    }
}

/// `count` of them on a floor, each a character, walking on the spot.
fn crowd(count: usize, is: ModelIs) -> (World, Vec<EntityId>) {
    let mut world = World::default();
    floor(&mut world);
    let triangle = [[0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    let known = Known3 {
        called: "Hero".into(),
        worked: Default::default(),
        shell: Arc::new(Shell3::new(models::Shell::new(vec![triangle]))),
        is: Arc::new(is),
        moves: Some(Arc::new(walker())),
    };
    let shells: Shells = [("hero".to_string(), known)].into();
    world.set_shells(&Arc::new(shells));
    let side = (count as f32).sqrt().ceil() as usize;
    let all = (0..count).map(|n| {
        let at = [(n % side) as f32 * 2.0, 0.0, (n / side) as f32 * 2.0];
        let is = In3d {
            model: Some(Model3 {
                file: "hero".into(),
                animation: "Walk".into(),
                ..Model3::default()
            }),
            character: Some(Box::new(Character3 {
                going: Some(Goes3 {
                    ground: true,
                    ..Goes3::default()
                }),
                ..Character3::default()
            })),
            ..In3d::at(at)
        };
        add(&mut world, is)
    });
    let all = all.collect();
    (world, all)
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_crates_awake_in_3d() {
    let mut world = World::default();
    floor(&mut world);
    crates(&mut world, 1_000);
    timed("1,000 crates awake in a 3D level, a tick", 200, || {
        world.step_bodies3(TICK);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_crates_taken_away_in_3d() {
    let mut world = World::default();
    floor(&mut world);
    crates(&mut world, 1_001);
    for _ in 0..60 {
        world.step_bodies3(TICK);
    }
    for id in world.having(crate::kinds::Kind::Body3).into_iter().skip(1) {
        world.despawn(id);
    }
    timed("1,000 awake crates taken away, the tick after", 1, || {
        world.step_bodies3(TICK);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_5000_things_that_stand_still_in_3d() {
    let mut world = World::default();
    floor(&mut world);
    for n in 0..5_000 {
        let at = [(n % 70) as f32 * 2.0, 0.0, (n / 70) as f32 * 2.0];
        thing(&mut world, [1.0; 3], at, None);
    }
    crates(&mut world, 1);
    timed("telling the physics of 5,000 still things", 1, || {
        world.step_bodies3(TICK);
    });
    timed("5,000 still things and one crate, a tick", 200, || {
        world.step_bodies3(TICK);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_500_lifts_moved_by_code_in_3d() {
    let mut world = World::default();
    floor(&mut world);
    crates(&mut world, 1);
    let lifts: Vec<EntityId> = (0..500)
        .map(|n| {
            let at = [(n % 25) as f32 * 4.0, 1.0, (n / 25) as f32 * 4.0 + 60.0];
            let body = Body3 {
                moves: Moves::ByHand,
                ..Body3::default()
            };
            thing(&mut world, [2.0, 0.5, 2.0], at, Some(body))
        })
        .collect();
    let mut tick = 0.0;
    timed("500 lifts moved by code, a tick", 200, || {
        tick += TICK;
        for id in &lifts {
            let is = world.get_mut(*id).unwrap().in3d.as_mut().unwrap();
            is.position[1] = 1.0 + tick;
        }
        world.step_bodies3(TICK);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_crowd_in_3d() {
    let frame = Frame::default();
    for (many, loose) in [(100, 0), (100, 1_000)] {
        let (mut world, _) = crowd(many, ModelIs::default());
        crates(&mut world, loose);
        world.step_bodies3(TICK);
        timed(
            &format!("{many} characters among {loose} crates, walking"),
            100,
            || {
                world.run_characters3(&frame, TICK);
                world.follow_limbs3(TICK);
            },
        );
        timed(
            &format!("{many} characters among {loose} crates, the physics"),
            100,
            || {
                world.step_bodies3(TICK);
            },
        );
    }
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_models_with_bones_in_3d() {
    let sways = SwayIs::default();
    let is = ModelIs {
        sways: [("Tail0".to_string(), sways)].into(),
        ..ModelIs::default()
    };
    for (what, is) in [("", ModelIs::default()), (" and a tail that sways", is)] {
        let (mut world, all) = crowd(100, is);
        world.step_bodies3(TICK);
        world.step_moves3(TICK);
        world.reach3(TICK);
        let of = format!("100 models of 60 bones{what}");
        timed(&format!("{of}: what they play"), 100, || {
            world.step_moves3(TICK);
        });
        timed(&format!("{of}: feet, heads and hands"), 100, || {
            world.reach3(TICK);
        });
        timed(&format!("{of}: how they stand, for a frame"), 100, || {
            for id in &all {
                std::hint::black_box(world.pose3(*id, 0.005));
            }
        });
        let asked = ["Head", "LeftHand", "RightHand", "LeftFoot", "RightFoot"];
        timed(&format!("{of}: code asking where five are"), 100, || {
            for id in &all {
                for bone in asked {
                    std::hint::black_box(world.bone_place3(*id, bone)).unwrap();
                }
            }
        });
        for id in &all {
            let sword = add(&mut world, In3d::at([0.0; 3]));
            let none = ([0.0; 3], [0.0; 3]);
            world.fasten3(*id, sword, "RightHand", none).unwrap();
        }
        timed(&format!("{of}: the same, a sword in hand"), 100, || {
            world.step_moves3(TICK);
            world.reach3(TICK);
        });
    }
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_limp_people_in_3d() {
    let (mut world, all) = crowd(50, ModelIs::default());
    world.step_moves3(TICK);
    world.step_bodies3(TICK);
    timed("50 people go limp", 1, || {
        for id in &all {
            world.go_limp3(*id, Which::All, 0.0, None).unwrap();
        }
    });
    let mut took = [0.0; 5];
    let ticks = 40;
    for _ in 0..ticks {
        let mut last = Instant::now();
        let mut at = 0;
        let mut done = || {
            took[at] += last.elapsed().as_secs_f64() * 1_000.0 / f64::from(ticks);
            (at, last) = (at + 1, Instant::now());
        };
        world.step_moves3(TICK);
        done();
        world.hold_limbs3(TICK);
        done();
        world.step_bodies3(TICK);
        done();
        world.follow_limbs3(TICK);
        done();
        world.reach3(TICK);
        done();
    }
    println!(
        "scale | 50 limp people: playing, holding, physics, following, reaching | {:.3?} ms",
        took
    );
}

/// A bumpy ball of so many triangles.
fn boulder(rings: u32) -> Vec<[V3; 3]> {
    let place = |ring: u32, turn: u32| {
        let up = std::f32::consts::PI * ring as f32 / rings as f32;
        let round = std::f32::consts::TAU * (turn % (2 * rings)) as f32 / (2 * rings) as f32;
        let far = 1.0 + 0.05 * (7.0 * up).sin() * (5.0 * round).cos();
        [
            far * up.sin() * round.cos(),
            1.1 + far * up.cos(),
            far * up.sin() * round.sin(),
        ]
    };
    let mut all = Vec::new();
    for ring in 0..rings {
        for turn in 0..2 * rings {
            let [a, b] = [ring, ring + 1].map(|r| [place(r, turn), place(r, turn + 1)]);
            all.push([a[0], b[1], b[0]]);
            all.push([a[0], a[1], b[1]]);
        }
    }
    all
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_big_model_breaks_in_3d() {
    let mut world = World::default();
    floor(&mut world);
    let triangles = boulder(112);
    let corners = triangles.iter().flatten().map(|at| models::Corner {
        at: *at,
        out: [0.0, 1.0, 0.0],
        on: [0.0; 2],
        colour: [255; 4],
    });
    let look = models::Model {
        parts: vec![models::Part {
            corners: corners.collect(),
            triangles: (0..triangles.len() as u32)
                .map(|n| [3 * n, 3 * n + 1, 3 * n + 2])
                .collect(),
            ..Default::default()
        }],
        ..Default::default()
    };
    println!("scale | triangles of the boulder | {}", triangles.len());
    let known = Known3 {
        called: "Boulder".into(),
        worked: Default::default(),
        shell: Arc::new(Shell3::new(models::Shell::new(triangles))),
        is: Arc::new(ModelIs::default()),
        moves: None,
    };
    let shells: Shells = [("boulder".to_string(), known)].into();
    world.set_shells(&Arc::new(shells));
    let model = Model3 {
        file: "boulder".into(),
        ..Model3::default()
    };
    let is = In3d {
        model: Some(model),
        collider: Some(Collider3::default()),
        ..In3d::at([0.0; 3])
    };
    let id = add(&mut world, is);
    world.get_mut(id).unwrap().breaks = Some(Box::default());
    timed("telling the physics of it", 1, || {
        world.lend_bodies3();
    });
    timed(
        "cutting it into solids to break, beside the game",
        1,
        || {
            world.shell(id).unwrap().cut(crate::breaking3::AS_IT_LOOKS);
        },
    );
    let mut bits = Vec::new();
    timed("the boulder shattered into 32", 1, || {
        bits = world.shatter3(id, 32, None);
    });
    assert!(bits.len() > 16);
    let mut print = 0xcbf2_9ce4_8422_2325_u64;
    timed("how those bits look, on one core", 1, || {
        for bit in &bits {
            let bit = world.in3d(*bit).unwrap().broken.clone().unwrap();
            let (parts, within) = bit.of_model(&look, [255; 4]);
            for part in parts.iter().chain(&within) {
                for c in &part.corners {
                    for v in c.at.iter().chain(&c.out).chain(&c.on) {
                        print = (print ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3);
                    }
                }
            }
        }
    });
    println!("print look {print:x}");
    world.despawn(id);
    timed("the first tick after", 1, || {
        world.step_bodies3(TICK);
    });
    timed("a tick after", 60, || {
        world.step_bodies3(TICK);
    });
}

#[test]
fn no_bone_gets_farther_than_its_model_is_said_to() {
    let mut stretches = walker();
    let stretch = |bone, moves, between| Track {
        bone,
        times: vec![0.0, 1.0],
        between,
        moves,
    };
    stretches.animations[0].tracks.extend([
        stretch(
            3,
            models::Moves::Size(vec![[1.0; 3], [2.0, 1.0, 1.5]]),
            Between::Line,
        ),
        stretch(
            5,
            models::Moves::At(vec![
                [0.0; 3],
                [0.0, 0.3, 0.0],
                [4.0, 0.0, 0.0],
                [-4.0, 0.0, 0.0],
                [0.0, 0.5, 0.0],
                [0.0; 3],
            ]),
            Between::Curve,
        ),
    ]);
    let far = |moves: &Moves3| {
        let known = Known3 {
            called: String::new(),
            worked: Default::default(),
            shell: Arc::new(Shell3::new(models::Shell::new(Vec::new()))),
            is: Arc::default(),
            moves: Some(Arc::new(moves.clone())),
        };
        known.farthest(&[])
    };
    assert!(far(&walker()) < 14.0, "{}", far(&walker()));
    let far = far(&stretches);
    let mut most = 0.0_f32;
    for n in 0..=100 {
        let mut pose = stretches.skeleton.rest();
        stretches.animations[0].put(n as f32 * 0.01, &mut pose);
        for rows in stretches.skeleton.places(&pose) {
            most = most.max(crate::in3d::length(rows.map(|row| row[3])));
        }
    }
    assert!(most <= far && far < 12.0 * most, "{most} {far}");
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_digging_wide_ground_in_3d() {
    use crate::hills::{Brush, Ground3};
    let mut world = World::default();
    let is = In3d {
        ground: Some(Box::new(Ground3::flat([32, 32], 1.0))),
        collider: Some(Collider3::default()),
        ..In3d::at([0.0; 3])
    };
    let id = add(&mut world, is);
    world.tick = TICK;
    crates(&mut world, 100);
    timed(
        "telling the physics of ground of 32 by 32 pieces",
        1,
        || {
            world.step_bodies3(TICK);
        },
    );
    let mut n = 0.0;
    timed("that ground dug, a tick", 100, || {
        n += 0.3;
        let is = world.get_mut(id).unwrap().in3d.as_mut().unwrap();
        let ground = is.ground.as_mut().unwrap();
        ground.brush([n, 40.0], 3.0, Brush::Raise(-0.05));
        world.step_bodies3(TICK);
    });
}

/// How much memory the program has now, in megabytes.
fn memory() -> f64 {
    let all = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    let pages = all.split(' ').nth(1).and_then(|n| n.parse::<f64>().ok());
    pages.unwrap_or(0.0) * 4096.0 / 1.0e6
}

fn whole_tick(world: &mut World) {
    world.step_moves3(TICK);
    world.hold_limbs3(TICK);
    world.step_bodies3(TICK);
    world.follow_limbs3(TICK);
    world.reach3(TICK);
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_limp_people_lying_for_minutes_in_3d() {
    for (how, apart) in [("apart", 1.0), ("in a heap", 0.25)] {
        let (mut world, all) = crowd(50, ModelIs::default());
        for (n, id) in all.iter().enumerate() {
            let is = world.get_mut(*id).unwrap().in3d.as_mut().unwrap();
            is.position = is.position.map(|v| v * apart);
            is.position[1] = if apart < 1.0 { 0.3 * n as f32 } else { 0.0 };
        }
        whole_tick(&mut world);
        for id in &all {
            world.go_limp3(*id, Which::All, 0.0, None).unwrap();
        }
        for seconds in [5, 5, 10, 20, 20, 60] {
            let start = Instant::now();
            for _ in 0..seconds * 60 {
                whole_tick(&mut world);
            }
            let took = start.elapsed().as_secs_f64() * 1.0e3 / f64::from(seconds * 60);
            let limbs = world.having(crate::kinds::Kind::Body3);
            let awake = limbs.iter().filter(|id| {
                let body = world.in3d(**id).and_then(|is| is.body.clone());
                body.is_some_and(|b| b.going.is_none_or(|g| !g.asleep))
            });
            println!(
                "scale | 50 limp people {how}, {seconds} s more | {took:.3} ms a tick, {} of {} limbs awake",
                awake.count(),
                limbs.len()
            );
        }
    }
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_taking_from_a_sleeping_heap_in_3d() {
    let mut world = World::default();
    floor(&mut world);
    let mut all = Vec::new();
    for n in 0..4_000 {
        let (x, y, z) = (n % 40, n / 1_600, n / 40 % 40);
        let at = [x as f32 * 1.05, 0.02 + 1.02 * y as f32, z as f32 * 1.05];
        all.push(thing(&mut world, [1.0; 3], at, Some(Body3::default())));
    }
    for _ in 0..300 {
        world.step_bodies3(TICK);
    }
    timed("4,000 crates asleep, a tick", 50, || {
        world.step_bodies3(TICK);
    });
    let mut left = all.into_iter().rev().step_by(7);
    timed("one taken from them, a tick", 100, || {
        world.despawn(left.next().unwrap());
        world.step_bodies3(TICK);
    });
    timed("20 taken from them, a tick", 10, || {
        for id in left.by_ref().take(20) {
            world.despawn(id);
        }
        world.step_bodies3(TICK);
    });
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_long_play_keeps_no_more_in_3d() {
    let (mut world, _) = crowd(1, ModelIs::default());
    let mut had = std::collections::VecDeque::new();
    for n in 0..100_000 {
        let at = [(n % 50) as f32, 3.0, (n / 50 % 20) as f32];
        had.push_back(thing(&mut world, [0.5; 3], at, Some(Body3::default())));
        if had.len() > 300 {
            world.despawn(had.pop_front().unwrap());
        }
        if n % 20 == 0 {
            whole_tick(&mut world);
        }
        if n % 20_000 == 19_999 {
            println!(
                "scale | {} things made and taken away | {:.1} MB",
                n + 1,
                memory()
            );
        }
    }
    let level = world.clone();
    for n in 0..200 {
        world = level.clone();
        for _ in 0..5 {
            whole_tick(&mut world);
        }
        if n % 50 == 49 {
            println!("scale | {} levels gone to | {:.1} MB", n + 1, memory());
        }
    }
}
