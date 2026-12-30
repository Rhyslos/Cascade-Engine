use super::*;
use crate::areas::What;
use crate::areas3::Area3;
use crate::body::Moves;
use crate::in3d::{Camera3, In3d, Is3, Shape3, along};
use crate::input::{Actions, Devices};
use crate::joints::{Is, Joint};
use crate::solid3::{Body3, Collider3};
use crate::world::Transform;

const TICK: f32 = 1.0 / 60.0;

fn add(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::at([0.0; 2]));
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn solid(is: Is3, size: V3, at: V3) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        ..In3d::at(at)
    }
}

struct Game {
    world: World,
    hero: EntityId,
    keys: Devices,
    actions: Actions,
    did: Vec<Did>,
}

impl Game {
    /// A floor with its top at 0, a hero at `at` and a camera that goes round
    /// him.
    fn new(at: V3) -> Self {
        let mut world = World::default();
        add(
            &mut world,
            "Floor",
            solid(Is3::Box, [60.0, 1.0, 60.0], [0.0, -1.0, 0.0]),
        );
        let hero = add(
            &mut world,
            "Hero",
            In3d {
                character: Some(Box::default()),
                ..In3d::at(at)
            },
        );
        let camera = add(
            &mut world,
            "Camera",
            In3d {
                turn: [15.0, 0.0, 0.0],
                camera: Some(Camera3 {
                    round: Some(Round3::default()),
                    ..Camera3::default()
                }),
                ..In3d::at([0.0, 2.5, -4.0])
            },
        );
        world.set_parent(camera, Some(hero)).unwrap();
        Self {
            world,
            hero,
            keys: Devices::default(),
            actions: Actions::in_3d(),
            did: Vec::new(),
        }
    }

    fn tick(&mut self) {
        let frame = self.keys.sample(&self.actions);
        self.world.look_round3(&frame, TICK);
        let (_, did) = self.world.run_characters3(&frame, TICK);
        self.did.extend(did.into_iter().map(|(_, did)| did));
        self.world.step_bodies3(TICK);
        self.world.follow_round3(TICK);
    }

    fn ticks(&mut self, count: usize) {
        for _ in 0..count {
            self.tick();
        }
    }

    fn at(&self) -> V3 {
        self.world.place3(self.hero).unwrap().at
    }

    fn goes(&self) -> Goes3 {
        let is = self.world.in3d(self.hero).unwrap();
        is.character.as_ref().unwrap().going.unwrap()
    }
}

fn near(a: V3, b: V3, by: f32) -> bool {
    length(crate::in3d::along(a, b, -1.0)) <= by
}

#[test]
fn it_runs_the_way_the_camera_looks_and_faces_it() {
    let mut game = Game::new([0.0; 3]);
    game.ticks(10);
    assert!(
        near(game.at(), [0.0; 3], 0.002) && game.goes().ground,
        "{:?}",
        game.at()
    );
    assert!(
        game.did.is_empty(),
        "put in the level it doesn't land: {:?}",
        game.did
    );
    game.keys.set("W", true);
    game.ticks(60);
    let at = game.at();
    assert!(at[2] > 4.5 && at[2] < 5.0 && at[0].abs() < 0.01, "{at:?}");
    // The camera a quarter round to the right: forward is right then.
    let camera = game.world.camera3().unwrap();
    game.keys.move_mouse([600.0, 0.0]);
    game.ticks(60);
    let on = game.at();
    assert!(on[0] > 4.5 && (on[2] - at[2]).abs() < 0.4, "{on:?}");
    let faces = game.world.place3(game.hero).unwrap().turn.0[2];
    assert!(near(faces, [1.0, 0.0, 0.0], 0.01), "{faces:?}");
    // And it's behind him still, as far off, though he turned.
    let from = game.world.place3(camera).unwrap();
    assert!((from.at[0] - on[0] + 4.35).abs() < 0.05, "{from:?} {on:?}");
    assert!(
        (from.at[1] - 1.5 - 4.5 * 15f32.to_radians().sin()).abs() < 0.02,
        "{from:?}"
    );
    game.keys.set("W", false);
    game.ticks(30);
    assert!(pace(&game.goes()) < 1.0e-3);
}

#[test]
fn it_jumps_as_high_as_its_card_says_and_lands() {
    let mut game = Game::new([0.0; 3]);
    game.ticks(5);
    game.keys.set("Space", true);
    let mut highest: f32 = 0.0;
    for _ in 0..60 {
        game.tick();
        highest = highest.max(game.at()[1]);
    }
    assert!((highest - 1.3).abs() < 0.1, "{highest}");
    assert_eq!(game.did, vec![Did::Jumped, Did::Landed]);
    // Let go early it goes lower.
    game.keys.set("Space", false);
    game.ticks(5);
    game.keys.set("Space", true);
    game.ticks(3);
    game.keys.set("Space", false);
    let mut lower: f32 = 0.0;
    for _ in 0..60 {
        game.tick();
        lower = lower.max(game.at()[1]);
    }
    assert!(lower > 0.2 && lower < 0.9, "{lower}");
}

#[test]
fn it_walks_up_stairs_and_ramps_pushes_crates_and_stops_at_walls() {
    let mut game = Game::new([0.0; 3]);
    let world = &mut game.world;
    add(
        world,
        "Stairs",
        solid(Is3::Stairs, [4.0, 1.8, 3.0], [0.0, 0.0, 4.0]),
    );
    add(
        world,
        "Landing",
        solid(Is3::Box, [4.0, 1.8, 4.0], [0.0, 0.0, 7.5]),
    );
    let mut crated = solid(Is3::Box, [0.6; 3], [0.0, 1.8, 7.0]);
    crated.body = Some(Body3::default());
    let crated = add(world, "Crate", crated);
    add(
        world,
        "Wall",
        solid(Is3::Box, [4.0, 3.0, 1.0], [0.0, 1.8, 9.8]),
    );
    game.keys.set("W", true);
    game.ticks(80);
    assert!(
        (game.at()[1] - 1.8).abs() < 0.01 && game.goes().ground,
        "{:?}",
        game.at()
    );
    game.ticks(240);
    // The crate's against the wall, and he against the crate.
    let stands = game.world.place3(crated).unwrap();
    assert!((stands.at[2] - 9.0).abs() < 0.05, "{stands:?}");
    assert!((game.at()[2] - 8.4).abs() < 0.05, "{:?}", game.at());
}

#[test]
fn it_swims_floats_and_climbs_out() {
    let mut game = Game::new([0.0; 3]);
    game.world.in3d(game.hero).unwrap();
    let world = &mut game.world;
    // A pool 3 deep round him, with a bank 3.2 high ahead.
    let water = Area3 {
        size: [20.0, 3.0, 20.0],
        ..Area3::default()
    };
    add(
        world,
        "Water",
        In3d {
            area: Some(Box::new(water)),
            ..In3d::at([0.0; 3])
        },
    );
    add(
        world,
        "Bank",
        solid(Is3::Box, [20.0, 3.2, 10.0], [0.0, 0.0, 9.0]),
    );
    game.ticks(300);
    // Up from the bottom, to float.
    let floats = 3.0 - FLOATS * 1.8;
    assert!(
        (game.at()[1] - floats).abs() < 0.05 && game.goes().swims,
        "{:?}",
        game.at()
    );
    game.keys.set("W", true);
    let mut was = game.at();
    for _ in 0..200 {
        game.tick();
        let up = game.at()[1] - was[1];
        assert!(up < 0.45, "climbing, not leaping: {up}");
        was = game.at();
    }
    let at = game.at();
    assert!((at[1] - 3.2).abs() < 0.02 && at[2] > 4.3, "{at:?}");
    assert!(!game.goes().swims && game.goes().ground);
}

#[test]
fn it_crouches_under_a_table_and_stands_up_once_theres_room() {
    let mut game = Game::new([0.0; 3]);
    let table = solid(Is3::Box, [4.0, 0.2, 3.0], [0.0, 1.3, 3.5]);
    add(&mut game.world, "Table", table);
    game.keys.set("W", true);
    game.ticks(60);
    assert!(game.at()[2] < 1.8, "too high for it: {:?}", game.at());
    game.keys.set("C", true);
    game.ticks(40);
    assert!(game.goes().low && game.at()[2] > 2.0, "{:?}", game.at());
    // Let go under it, it stays down.
    game.keys.set("C", false);
    game.keys.set("W", false);
    game.ticks(30);
    assert!(game.goes().low);
    let at = game.at()[2];
    game.keys.set("W", true);
    game.ticks(30);
    let went = game.at()[2] - at;
    assert!((went - 1.0).abs() < 0.15, "at a crouch: {went}");
    game.ticks(80);
    assert!(!game.goes().low && game.at()[2] > 6.0, "{:?}", game.at());
}

#[test]
fn whats_joined_to_it_stays_so_as_it_crouches() {
    let mut game = Game::new([0.0; 3]);
    let mut lantern = solid(Is3::Ball, [0.2; 3], [0.8, 0.5, 0.0]);
    lantern.body = Some(Body3::default());
    let lantern = add(&mut game.world, "Lantern", lantern);
    game.world.get_mut(lantern).unwrap().joint = Some(Box::new(Joint {
        to: Some(game.hero),
        ..Joint::new(Is::Rope)
    }));
    game.ticks(10);
    game.keys.set("C", true);
    game.ticks(20);
    assert!(game.goes().low);
    let joint = game.world.get(lantern).unwrap().joint.clone().unwrap();
    assert!(!joint.off && game.world.joint_now(lantern).is_some());
    game.keys.set("C", false);
    game.ticks(20);
    assert!(!game.goes().low && game.world.joint_now(lantern).is_some());
    // Or as its card changes.
    let is = game
        .world
        .get_mut(game.hero)
        .unwrap()
        .in3d
        .as_mut()
        .unwrap();
    is.character.as_mut().unwrap().high = 1.5;
    game.ticks(20);
    let joint = game.world.get(lantern).unwrap().joint.clone().unwrap();
    assert!(!joint.off && game.world.joint_now(lantern).is_some());
}

#[test]
fn a_camera_thats_nowhere_is_refused() {
    let mut round = Round3::default();
    assert_eq!(round3_problem(&round), None);
    round.now = Some(Looks3 {
        high: f32::NAN,
        ..Looks3::default()
    });
    assert!(round3_problem(&round).is_some());
}

#[test]
fn it_stays_down_under_a_table_when_its_loaded_or_changed() {
    let mut game = Game::new([0.0, 0.0, 2.6]);
    game.keys.set("C", true);
    game.ticks(10);
    let table = solid(Is3::Box, [4.0, 0.2, 3.0], [0.0, 1.3, 3.5]);
    add(&mut game.world, "Table", table);
    game.keys.set("C", false);
    game.ticks(10);
    assert!(game.goes().low);
    let (text, order) = crate::level::write_played(&game.world, 0.0).unwrap();
    let (loaded, ids) = crate::level::read_numbered(&text).unwrap();
    let hero = ids[order.iter().position(|o| *o == game.hero).unwrap()];
    let entity = game.world.get_mut(game.hero).unwrap();
    let is = entity.in3d.as_deref_mut().unwrap();
    is.character.as_mut().unwrap().pushes = 1.0;
    game.ticks(10);
    assert!(game.goes().low, "made to push less");
    (game.world, game.hero) = (loaded, hero);
    game.ticks(10);
    assert!(game.goes().low, "loaded");
}

#[test]
fn flying_it_goes_where_the_camera_looks_and_stays_there() {
    let mut game = Game::new([0.0; 3]);
    let hero = game.world.state_mut(game.hero).unwrap();
    let hero = hero.in3d.as_deref_mut().unwrap();
    hero.character.as_deref_mut().unwrap().flies = true;
    game.keys.set("Space", true);
    game.ticks(60);
    game.keys.set("Space", false);
    game.ticks(30);
    let high = game.at()[1];
    assert!(high > 4.0, "{high}");
    game.ticks(60);
    assert!((game.at()[1] - high).abs() < 0.001, "it stays up");
    // The camera looks 15 degrees down.
    game.keys.set("W", true);
    game.ticks(40);
    let at = game.at();
    let slope = (high - at[1]) / at[2];
    assert!((slope - 0.268).abs() < 0.01, "{high} {at:?}");
    game.keys.set("W", false);
    game.keys.set("C", true);
    game.ticks(200);
    assert!(
        game.at()[1].abs() < 0.02 && !game.goes().low,
        "{:?}",
        game.at()
    );
}

#[test]
fn a_boulder_shoves_it_unless_it_stands_firm_and_a_pebble_doesnt() {
    for (firm, size, shoved) in [(false, 1.6, true), (true, 1.6, false), (false, 0.1, false)] {
        let mut game = Game::new([0.0; 3]);
        let hero = game.world.state_mut(game.hero).unwrap();
        let hero = hero.in3d.as_deref_mut().unwrap();
        hero.character.as_deref_mut().unwrap().firm = firm;
        let mut rock = solid(Is3::Ball, [size; 3], [0.0, 0.0, 3.0]);
        rock.body = Some(Body3 {
            sets_off: [0.0, 0.0, -4.0],
            ..Body3::default()
        });
        add(&mut game.world, "Rock", rock);
        game.ticks(120);
        let went = -game.at()[2];
        if shoved {
            assert!(went > 1.2 && went < 4.0, "{went}");
        } else {
            assert!(went.abs() < 0.12, "{firm} {size}: {went}");
        }
    }
}

#[test]
fn a_gate_moves_it_along_and_crushes_it_on_a_wall() {
    let mut game = Game::new([0.0; 3]);
    let wall = solid(Is3::Box, [4.0, 3.0, 1.0], [0.0, 0.0, 3.0]);
    add(&mut game.world, "Wall", wall);
    let mut gate = solid(Is3::Box, [3.0, 3.0, 0.4], [0.0, 0.0, -1.5]);
    gate.body = Some(Body3 {
        moves: crate::body::Moves::ByHand,
        ..Body3::default()
    });
    let gate = add(&mut game.world, "Gate", gate);
    let mut crushed = Vec::new();
    for tick in 0..220 {
        let at = -1.5 + 1.5 * tick as f32 * TICK;
        let to = Place3 {
            at: [0.0, 0.0, at],
            ..game.world.place3(gate).unwrap()
        };
        game.world.put3(gate, &to);
        let frame = game.keys.sample(&game.actions);
        game.world.run_characters3(&frame, TICK);
        let (_, happened) = game.world.step_bodies3(TICK);
        for what in happened {
            if let crate::bodies::Happened::Crushed { who, by } = what {
                assert_eq!((who, by), (game.hero, gate));
                crushed.push(tick);
            }
        }
        let ahead = game.at()[2] - at;
        if crushed.is_empty() && at > -0.4 {
            assert!(
                ahead > 0.40,
                "{tick}: the gate's at {at}, he's {ahead} ahead"
            );
        }
    }
    // Between the two there's 0.6 less than he's wide.
    assert_eq!(crushed.len(), 1, "told once: {crushed:?}");
    assert!((128..136).contains(&crushed[0]), "{crushed:?}");
}

#[test]
fn a_gate_that_can_be_held_up_stops_at_it_and_shuts_once_its_out() {
    let mut game = Game::new([0.0; 3]);
    let wall = solid(Is3::Box, [4.0, 3.0, 1.0], [0.0, 0.0, 3.0]);
    add(&mut game.world, "Wall", wall);
    let mut gate = solid(Is3::Box, [3.0, 3.0, 0.4], [0.0, 0.0, -1.5]);
    gate.body = Some(Body3 {
        moves: crate::body::Moves::ByHand,
        strength: Some(0.3),
        ..Body3::default()
    });
    let gate = add(&mut game.world, "Gate", gate);
    let mut told = Vec::new();
    for tick in 0..480 {
        // On from wherever it is, as code does it.
        let mut to = game.world.place3(gate).unwrap();
        to.at[2] = (to.at[2] + 1.5 * TICK).min(2.3);
        game.world.put3(gate, &to);
        let frame = game.keys.sample(&game.actions);
        game.world.run_characters3(&frame, TICK);
        let (_, happened) = game.world.step_bodies3(TICK);
        told.extend(happened.into_iter().filter_map(|what| match what {
            crate::bodies::Happened::HeldUp(id) => Some((tick, id)),
            crate::bodies::Happened::Crushed { .. } => panic!("{tick}: crushed"),
            _ => None,
        }));
        let at = game.world.place3(gate).unwrap().at[2];
        if tick == 240 {
            assert!(game.world.is_held_up3(gate));
            assert!(
                (1.5..1.75).contains(&at),
                "his width short of the wall: {at}"
            );
            assert!((2.1..2.25).contains(&game.at()[2]), "{:?}", game.at());
            // Out at the side.
            let out = Place3 {
                at: [3.0, 0.0, 0.0],
                ..game.world.place3(game.hero).unwrap()
            };
            game.world.put3(game.hero, &out);
        }
    }
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(!game.world.is_held_up3(gate));
    let at = game.world.place3(gate).unwrap().at;
    assert!((at[2] - 2.3).abs() < 0.01 && at[0] == 0.0, "{at:?}");
}

#[test]
fn it_walks_right_round_a_planet_jumps_there_and_the_camera_goes_with_it() {
    const ROUND: f32 = 8.0;
    let mut game = Game::new([0.0; 3]);
    let world = &mut game.world;
    let floor = world.iter().find(|(_, e)| e.name == "Floor").unwrap().0;
    world.despawn(floor);
    world.set_gravity3([0.0; 3]);
    let planet = solid(Is3::Ball, [2.0 * ROUND; 3], [0.0, -2.0 * ROUND, 0.0]);
    add(world, "Planet", planet);
    let area = Area3 {
        size: [60.0; 3],
        strength: 20.0,
        ..Area3::new(crate::areas::What::Pull)
    };
    let area = In3d {
        area: Some(Box::new(area)),
        ..In3d::at([0.0, -ROUND - 30.0, 0.0])
    };
    add(world, "Pull", area);
    let hero = world.state_mut(game.hero).unwrap();
    let hero = hero.in3d.as_deref_mut().unwrap();
    hero.character.as_deref_mut().unwrap().any_way = true;
    game.ticks(5);
    game.keys.set("W", true);
    let mut lowest: f32 = 0.0;
    let round = std::f32::consts::TAU * ROUND / 5.0;
    let ticks = (round / TICK) as usize;
    for n in 0..ticks {
        game.tick();
        let out = crate::in3d::along(game.at(), [0.0, ROUND, 0.0], 1.0);
        assert!((length(out) - ROUND).abs() < 0.08, "tick {n}: {out:?}");
        assert!(game.goes().ground, "{n}");
        lowest = lowest.min(game.at()[1]);
        // His head is outwards, and the camera's behind him the same way up.
        let up = out.map(|v| v / length(out));
        let place = game.world.place3(game.hero).unwrap();
        assert!(crate::in3d::dot(place.turn.0[1], up) > 0.99, "{n}");
        let camera = game.world.camera3().unwrap();
        let camera = game.world.place3(camera).unwrap();
        assert!(crate::in3d::dot(camera.turn.0[1], up) > 0.9, "{n}");
        assert!(
            crate::in3d::dot(camera.turn.0[2], place.turn.0[2]) > 0.9,
            "{n}"
        );
    }
    assert!(lowest < -2.0 * ROUND + 0.1, "past the far side: {lowest}");
    let back = game.at();
    assert!(length(back) < 1.5, "right round: {back:?}");
    game.keys.set("W", false);
    game.ticks(10);
    game.keys.set("Space", true);
    let mut highest: f32 = 0.0;
    for _ in 0..50 {
        game.tick();
        let out = crate::in3d::along(game.at(), [0.0, ROUND, 0.0], 1.0);
        highest = highest.max(length(out) - ROUND);
    }
    assert!((highest - 1.3).abs() < 0.12, "{highest}");
    assert!(game.goes().ground);
}

#[test]
fn the_camera_comes_nearer_rather_than_going_into_a_wall() {
    let mut game = Game::new([0.0; 3]);
    add(
        &mut game.world,
        "Wall",
        solid(Is3::Box, [10.0, 6.0, 1.0], [0.0, 0.0, -2.5]),
    );
    game.ticks(5);
    let camera = game.world.camera3().unwrap();
    let at = game.world.place3(camera).unwrap().at;
    assert!(at[2] > -1.85 && at[2] < -1.5, "{at:?}");
    // And goes back out where there's room.
    game.keys.move_mouse([1200.0, 0.0]);
    game.ticks(90);
    let at = game.world.place3(camera).unwrap().at;
    assert!((at[2] - 4.35).abs() < 0.05, "{at:?}");
}

#[test]
fn what_it_is_is_written_and_read_back_and_problems_are_told() {
    let is = In3d {
        character: Some(Box::new(Character3 {
            high: 1.2,
            ..Character3::default()
        })),
        camera: Some(Camera3 {
            round: Some(Round3::default()),
            ..Camera3::default()
        }),
        ..In3d::at([1.0, 2.0, 3.0])
    };
    let mut world = World::default();
    let id = add(&mut world, "Hero", is.clone());
    let back = crate::level::read(&crate::level::write(&world)).unwrap();
    assert_eq!(back.in3d(id), Some(&is));
    assert!(crate::in3d::problem(&is).is_none());
    let wrong = |change: fn(&mut Character3)| {
        let mut c = Character3::default();
        change(&mut c);
        character3_problem(&c)
    };
    assert!(wrong(|_| {}).is_none());
    assert!(wrong(|c| c.wide = 3.0).is_some());
    assert!(wrong(|c| c.low = 0.0).is_some());
    assert!(wrong(|c| c.steepest = 88.0).is_some());
    assert!(wrong(|c| c.climbs = 9.0).is_some());
    assert!(wrong(|c| c.weight = 0.0).is_some());
    assert!(wrong(|c| c.run_speed = f32::NAN).is_some());
    assert!(
        round3_problem(&Round3 {
            between: [10.0, -10.0],
            ..Round3::default()
        })
        .is_some()
    );
}

impl Game {
    /// Walks straight towards `to`, for `ticks` at most: whether it got there.
    fn heads_for(&mut self, to: [f32; 2], ticks: usize) -> bool {
        let camera = self.world.camera3().unwrap();
        self.keys.set("W", true);
        for _ in 0..ticks {
            let at = self.at();
            let by = [to[0] - at[0], to[1] - at[2]];
            if length([by[0], 0.0, by[1]]) < 0.15 {
                self.keys.set("W", false);
                return true;
            }
            let is = self.world.state_mut(camera).unwrap().in3d.as_deref_mut();
            let round = is.unwrap().camera.as_mut().unwrap().round.as_mut().unwrap();
            let now = round.now.get_or_insert_default();
            now.round = angle_of(by[0], by[1]).to_degrees();
            self.tick();
        }
        self.keys.set("W", false);
        false
    }
}

#[test]
fn the_sample_course_can_be_walked() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../samples/course/main.clevel"
    );
    let world = crate::level::read(&std::fs::read_to_string(file).unwrap()).unwrap();
    let hero = world.having(crate::kinds::Kind::Character3)[0];
    let start = Game {
        world,
        hero,
        keys: Devices::default(),
        actions: Actions::default(),
        did: Vec::new(),
    };
    let new = || Game {
        world: start.world.clone(),
        did: Vec::new(),
        keys: Devices::default(),
        actions: Actions::default(),
        hero,
    };
    // Each way, and how high its feet are at the end of each stretch.
    type Way<'a> = (&'a str, &'a [([f32; 2], f32)]);
    let ways: [Way<'_>; 4] = [
        ("low stairs", &[([-4.0, 3.0], 0.0), ([-4.0, 13.0], 2.4)]),
        (
            "middle stairs and down the slope",
            &[([-1.0, 3.0], 0.0), ([-1.0, 13.0], 2.4), ([-1.0, 24.0], 0.0)],
        ),
        ("high stairs", &[([2.0, 3.0], 0.0), ([2.0, 13.0], 2.4)]),
        (
            "easy slope and beam",
            &[
                ([-6.5, 2.0], 0.0),
                ([-9.0, 4.5], 0.0),
                ([-9.0, 13.0], 2.6),
                ([-4.0, 13.0], 2.4),
            ],
        ),
    ];
    for (name, way) in &ways {
        let mut game = new();
        for (to, high) in *way {
            assert!(game.heads_for(*to, 600), "{name}, {to:?}: {:?}", game.at());
            assert!(
                (game.at()[1] - high).abs() < 0.05,
                "{name}: {:?}",
                game.at()
            );
        }
    }
    // Up what's as steep as it manages, and not what's steeper.
    let mut game = new();
    assert!(game.heads_for([-8.0, 2.8], 600) && game.heads_for([-12.2, 6.0], 600));
    assert!(game.heads_for([-12.2, 13.0], 600), "{:?}", game.at());
    let mut game = new();
    assert!(game.heads_for([-8.0, 2.8], 600) && game.heads_for([-15.4, 8.0], 600));
    assert!(
        !game.heads_for([-15.4, 13.0], 300) && game.at()[1] < 0.3,
        "{:?}",
        game.at()
    );
    // Into the pool and out on the far side.
    let mut game = new();
    for to in [
        [4.0, 1.5],
        [3.4, 8.0],
        [10.5, 8.5],
        [10.5, 16.5],
        [15.5, 19.0],
    ] {
        assert!(game.heads_for(to, 900), "{to:?}: {:?}", game.at());
    }
    assert!(game.goes().swims, "{:?}", game.at());
    assert!(game.heads_for([15.5, 24.0], 900), "{:?}", game.at());
    assert!(
        game.at()[1].abs() < 0.05 && game.goes().ground,
        "{:?}",
        game.at()
    );
    // Over the rough ground, on its feet nearly all the way.
    let mut game = new();
    assert!(game.heads_for([-20.0, 0.0], 900) && game.heads_for([-26.0, 2.5], 900));
    let mut off = 0;
    for z in 3..13 {
        assert!(game.heads_for([-26.7, z as f32], 200), "{:?}", game.at());
        off += usize::from(!game.goes().ground);
    }
    assert!(off <= 1, "off the ground {off} times");
}

#[test]
fn it_sprints_while_the_keys_held_and_a_load_slows_it() {
    let pace_of = |keys: &[&str], load: Option<f32>| {
        let mut game = Game::new([0.0; 3]);
        game.ticks(5);
        if let Some(heavy) = load {
            let mut is = solid(Is3::Box, [1.0; 3], [0.0, 2.5, 0.0]);
            is.collider.as_mut().unwrap().heavy = heavy;
            is.body = Some(Body3::default());
            let load = add(&mut game.world, "Load", is);
            game.world.carry3(game.hero, load, [0.0, 2.6, 0.0]).unwrap();
        }
        for key in keys {
            game.keys.set(key, true);
        }
        game.ticks(60);
        assert_eq!(game.world.carried_by(game.hero).is_some(), load.is_some());
        pace(&game.goes())
    };
    assert!((pace_of(&["W"], None) - 5.0).abs() < 0.05);
    assert!((pace_of(&["W", "ShiftLeft"], None) - 8.0).abs() < 0.05);
    assert!((pace_of(&["W", "C", "ShiftLeft"], None) - 2.0).abs() < 0.05);
    let light = pace_of(&["W"], Some(0.05));
    let heavy = pace_of(&["W"], Some(1.5));
    assert!(light > 4.8 && (heavy - 2.0).abs() < 0.1, "{light} {heavy}");
}

#[test]
fn an_animation_leads_it_across_and_up_and_no_wall_lets_it_through() {
    let led = |by: V3, wall: bool| {
        let mut game = Game::new([0.0; 3]);
        if wall {
            let wall = solid(Is3::Box, [4.0, 3.0, 0.5], [0.0, 0.0, 1.5]);
            add(&mut game.world, "Wall", wall);
        }
        game.ticks(10);
        for _ in 0..60 {
            let is = game
                .world
                .get_mut(game.hero)
                .unwrap()
                .in3d
                .as_mut()
                .unwrap();
            let going = &mut is.character.as_mut().unwrap().going;
            going.get_or_insert_default().led = Some(by);
            game.tick();
        }
        let place = game.world.place3(game.hero).unwrap();
        assert!(place.turn.0[2][2] > 0.999, "it faces as it did");
        place.at
    };
    let at = led([0.0, 0.0, 2.0], false);
    assert!((at[2] - 2.0).abs() < 0.02 && at[1].abs() < 0.02, "{at:?}");
    assert!((led([0.0, 0.0, -2.0], false)[2] + 2.0).abs() < 0.02);
    let at = led([0.0, 0.0, 2.0], true);
    assert!(at[2] < 1.0, "{at:?}");
    let at = led([0.0, 1.5, 0.2], false);
    assert!(
        (at[1] - 1.5).abs() < 0.03,
        "up, with nothing pulling: {at:?}"
    );
}

#[test]
fn it_goes_through_what_never_meets_its_tag() {
    for (tag, stops) in [("Ghost", false), ("Knight", true)] {
        let mut game = Game::new([0.0; 3]);
        let mut wall = solid(Is3::Box, [6.0, 3.0, 0.4], [0.0, 0.0, 2.0]);
        wall.collider.as_mut().unwrap().never = vec!["Ghost".into()];
        add(&mut game.world, "Curtain", wall);
        let hero = game.hero;
        game.world.get_mut(hero).unwrap().tags.push(tag.into());
        game.keys.set("W", true);
        game.ticks(90);
        let far = game.world.place3(hero).unwrap().at[2];
        assert_eq!(far < 2.0, stops, "{tag}: {far}");
    }
}

#[test]
fn what_an_area_on_it_does_goes_along() {
    for is_own in [true, false] {
        let mut game = Game::new([0.0; 3]);
        let mut pull = Area3::new(What::Gravity);
        (pull.size, pull.way) = ([4.0; 3], [0.0, 30.0, 0.0]);
        if is_own {
            let hero = game.world.get_mut(game.hero).unwrap();
            hero.in3d.as_mut().unwrap().area = Some(Box::new(pull));
        } else {
            let aura = In3d {
                area: Some(Box::new(pull)),
                ..In3d::default()
            };
            let aura = add(&mut game.world, "Aura", aura);
            game.world.set_parent(aura, Some(game.hero)).unwrap();
        }
        let mut near = solid(Is3::Box, [0.4; 3], [1.2, 0.0, 8.0]);
        near.body = Some(Body3::default());
        let near = add(&mut game.world, "Crate", near);
        game.ticks(20);
        assert!(game.world.place3(near).unwrap().at[1] < 0.01);
        game.keys.set("W", true);
        game.ticks(100);
        let high = game.world.place3(near).unwrap().at[1];
        assert!(high > 0.5, "its own {is_own}: {high}");
    }
}

#[test]
fn what_code_moves_goes_along_with_whom_its_on() {
    let mut game = Game::new([0.0; 3]);
    let mut shield = solid(Is3::Box, [1.0, 1.0, 0.1], [1.5, 0.5, 0.0]);
    shield.body = Some(Body3 {
        moves: Moves::ByHand,
        ..Body3::default()
    });
    let shield = add(&mut game.world, "Shield", shield);
    game.world.set_parent(shield, Some(game.hero)).unwrap();
    game.keys.set("W", true);
    game.ticks(60);
    let at = game.world.place3(shield).unwrap().at;
    let found = |world: &mut World, at: V3| {
        let ball = crate::asking3::Asked3::Ball(0.2);
        let of = crate::asking3::Of3 {
            layers: u32::MAX,
            but: &[],
        };
        world.within_shape3(&ball, at, of).contains(&shield)
    };
    assert!(at[2] > 4.0 && found(&mut game.world, along(at, [0.0, 0.5, 0.0], 1.0)));
    assert!(!found(&mut game.world, [1.5, 1.0, 0.0]));
}

#[test]
fn what_sleeps_below_what_moves_stays_where_it_is() {
    for walks in [true, false] {
        let mut game = Game::new([0.0; 3]);
        let mut cart = solid(Is3::Box, [1.0; 3], [5.0, 0.5, 0.0]);
        cart.body = Some(Body3::default());
        let cart = add(&mut game.world, "Cart", cart);
        let mut near = solid(Is3::Box, [0.4; 3], [2.0, 0.2, 0.0]);
        near.body = Some(Body3::default());
        let near = add(&mut game.world, "Crate", near);
        let on = if walks { game.hero } else { cart };
        game.world.set_parent(near, Some(on)).unwrap();
        game.ticks(120);
        let was = game.world.place3(near).unwrap().at;
        if walks {
            game.keys.set("W", true);
        } else {
            game.world.set_speed3(cart, Some([0.0, 0.0, 6.0]), None);
        }
        game.ticks(60);
        assert!(game.world.place3(on).unwrap().at[2] > 1.0);
        let is = game.world.place3(near).unwrap().at;
        assert!(
            (is[2] - was[2]).abs() < 0.01,
            "walks {walks}: {was:?} {is:?}"
        );
    }
}
