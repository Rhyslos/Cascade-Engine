use super::*;
use crate::areas3::Area3;
use crate::bridge::{Bridge, ClipNames, Names, library_tagged};
use crate::in3d::{Is3, Shape3};
use crate::input::{Actions, Devices};
use crate::joints::{Is, Joint};
use crate::solid3::{Body3, Collider3};
use crate::world::Transform;

fn add(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::at([0.0; 2]));
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn a_box(size: V3, at: V3) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        ..In3d::at(at)
    }
}

/// A floor with its top at 0 and a crate standing on it at `at`.
fn yard(at: V3) -> (World, EntityId) {
    let mut world = World::default();
    add(
        &mut world,
        "Floor",
        a_box([60.0, 1.0, 60.0], [0.0, -1.0, 0.0]),
    );
    let crated = In3d {
        body: Some(Body3::default()),
        ..a_box([1.0; 3], at)
    };
    let id = add(&mut world, "Crate", crated);
    (world, id)
}

fn names() -> Names {
    Names {
        in_3d: true,
        tags: vec!["Crate".into()],
        materials: vec!["Stone".into(), "Wood".into()],
        look_files: ["Clear", "LitWindows", "WarmEvening"]
            .map(Into::into)
            .into(),
        ..Names::default()
    }
}

/// Runs `code`, the inside of a module on `who`, for `ticks`: what it printed.
fn run(world: &mut World, who: EntityId, code: &str, ticks: u64) -> String {
    let source = format!(
        "import Entity, World, Camera, Colliders, Hit, Bump, JointKind, JointWay, Material, Look, Tag, Input, Action from \"game\";\n\nmodule Own {{\n{code}\n}}\nend\n"
    );
    let bridge = Bridge::cas_with_tables(
        &source,
        "own.cas",
        1,
        &["Move".into(), "Jump".into()],
        Default::default(),
        &[],
        &names(),
        &[],
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(who, "Own");
    let (mut keys, actions) = (Devices::default(), Actions::default());
    let mut said = String::new();
    for tick in 1..=ticks {
        let frame = keys.sample(&actions);
        let ran = bridge.tick(world, &frame, tick);
        for line in bridge.take_printed() {
            said.push_str(&line);
            said.push('\n');
        }
        ran.unwrap_or_else(|e| panic!("{e}\n{said}"));
    }
    said
}

#[test]
fn a_3d_games_library_has_nothing_flat_and_keeps_what_isnt() {
    let actions = ["Move".to_string(), "Jump".to_string()];
    let made = library_tagged(&actions, &Default::default(), &[], &names());
    cas::translate(&made).unwrap_or_else(|e| panic!("{e:?}\n{made}"));
    // Only a stick, the mouse and a part of a screen go two ways.
    let flat: Vec<&str> = made.lines().filter(|l| l.contains("Vector2")).collect();
    assert!(flat.len() <= 4, "{flat:#?}");
    for kept in [
        "Vector3 position",
        "Rotation turn",
        "event Touched(Entity other)",
        "method Array(Entity) children()",
        "method Entity make(EntityFile file, Vector3 at)",
        "method saveGame",
        "method K get(Blueprint K)",
        "export single module Screens",
        "export state Tag = [Crate]",
        "method playMusic",
    ] {
        assert!(made.contains(kept), "{kept} is missing:\n{made}");
    }
    for gone in [
        "Tile",
        "BoneAnimation",
        "dropDown",
        "OneWay",
        "mirrored",
        "Strand",
    ] {
        assert!(!made.contains(gone), "{gone} is there:\n{made}");
    }
    assert_eq!(
        declared("method Array(Entity) children() { return []; }"),
        "children"
    );
    assert_eq!(declared("Array(int) layers: [1];"), "layers");
    assert_eq!(declared("event Landed();"), "Landed");
    assert_eq!(declared("export state Tag = [NoTagsYet];"), "Tag");
}

#[test]
fn code_places_turns_and_colours_things() {
    let (mut world, id) = yard([0.0, 0.0, 0.0]);
    let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
    is.body = None;
    let head = add(&mut world, "Head", In3d::at([0.0, 0.0, 2.0]));
    world.set_parent(head, Some(id)).unwrap();
    let said = run(
        &mut world,
        id,
        "    init {
        entity.position +: [1, 0, 0.5];
        entity.turn: [0, 90, 0];
        entity.size: 2;
        entity.colour: [1, 0.5, 0];
        print(entity.position);
        print(entity.turn);
        print(entity.turn.forward());
        print(entity.toWorld([0, 0, 1]));
        print(entity.toOwn(entity.position));
        print(entity.children()[0].position);
    }",
        1,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines,
        [
            "[1.0, 0.0, 0.5]",
            "[0.0, 90.0, 0.0]",
            "[1.0, 0.0, 0.0]",
            "[3.0, 0.0, 0.5]",
            "[0.0, 0.0, 0.0]",
            "[0.0, 0.0, 2.0]"
        ],
        "{said}"
    );
    let is = world.in3d(id).unwrap();
    assert_eq!(is.shape.as_ref().unwrap().colour, [1.0, 0.5, 0.0]);
}

#[test]
fn code_knocks_a_crate_which_lands_rests_and_says_so() {
    let (mut world, id) = yard([0.0, 0.0, 0.0]);
    let said = run(
        &mut world,
        id,
        "    init {
        link entity.Touched: touched;
        link entity.Parted: parted;
        link entity.Rested: rested;
        after 0.5 {
            print(entity.weight);
            entity.knock([0, 5, 3]);
            print(entity.moving);
        }
        after 3.5 {
            print(entity.isResting(), entity.touching().count(), entity.standsOn());
            entity.moving: [0, 0, -4];
            entity.spinning: [0, 90, 0];
            print(entity.spinning);
        }
    }
    method touched(Entity other) { print(\"touched\", other); }
    method parted(Entity other) { print(\"parted\"); }
    method rested() { print(\"rested\"); 
    }",
        260,
    );
    for wanted in [
        "parted",
        "rested",
        "true",
        "1.0",
        "[0.0, 5.0, 3.0]",
        "[0.0, 90.0, 0.0]",
    ] {
        assert!(said.contains(wanted), "{wanted} isn't said:\n{said}");
    }
}

#[test]
fn code_moves_by_hand_asks_who_is_near_and_turns_gravity_round() {
    let (mut world, id) = yard([0.0, 0.0, 4.0]);
    world.get_mut(id).unwrap().tags = vec!["Crate".into()];
    let said = run(
        &mut world,
        id,
        "    init {
        print(World.nearest([0, 0, 0], Tag.Crate) == entity);
        print(World.within([0, 0, 0], 3, Tag.Crate).count());
        print(World.gravity());
        World.setGravity([0, 5, 0]);
        after 0.9 { print(entity.position.y > 1); }
    }",
        60,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines, ["true", "0", "[0.0, -20.0, 0.0]", "true"], "{said}");
}

#[test]
fn what_cant_be_says_how_to_put_it_right() {
    let (mut world, _) = yard([0.0; 3]);
    let bare = add(&mut world, "Marker", In3d::at([3.0, 0.0, 0.0]));
    let said = run(
        &mut world,
        bare,
        "    init { entity.moving: [1, 0, 0]; }",
        1,
    );
    assert!(
        said.contains("entity.moving is for an entity with a Body, and Marker has none"),
        "{said}"
    );
}

#[test]
fn a_lift_moved_by_code_takes_a_hero_along() {
    let mut world = World::default();
    let lift = add(
        &mut world,
        "Lift",
        In3d {
            body: Some(Body3 {
                moves: crate::body::Moves::ByHand,
                ..Body3::default()
            }),
            ..a_box([3.0, 0.2, 3.0], [0.0; 3])
        },
    );
    let hero = add(
        &mut world,
        "Hero",
        In3d {
            character: Some(Box::default()),
            ..In3d::at([0.5, 0.2, 0.0])
        },
    );
    let source = include_str!("../../../../samples/course/code/lift.cas");
    let bridge = Bridge::cas_with_tables(
        source,
        "lift.cas",
        1,
        &[],
        Default::default(),
        &[],
        &names(),
        &[],
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(lift, "Lift");
    let frame = Devices::default().sample(&Actions::default());
    let mut highest: f32 = 0.0;
    for tick in 1..=480 {
        bridge
            .tick(&mut world, &frame, tick)
            .unwrap_or_else(|e| panic!("{e}"));
        let [on, stands] = [lift, hero].map(|id| world.place3(id).unwrap().at);
        assert!(
            (stands[1] - on[1] - 0.2).abs() < 0.06,
            "{tick}: {stands:?} on {on:?}"
        );
        assert!((stands[0] - 0.5).abs() < 0.01, "{stands:?}");
        highest = highest.max(stands[1]);
    }
    assert!(highest > 3.1, "{highest}");
}

#[test]
fn code_asks_whats_where_and_sets_off_a_blast() {
    let (mut world, _) = yard([0.0, 0.0, 4.2]);
    let marker = add(&mut world, "Marker", In3d::at([0.0, 0.5, 0.0]));
    let said = run(
        &mut world,
        marker,
        "    init {
        Hit hit: Colliders.lineTrace([0, 0.5, 0], [0, 0.5, 9]);
        print(hit.entity.hasTag(Tag.Crate), hit.point.z.round(), hit.normal.z.round(), hit.distance.round());
        print(Colliders.lineTrace([0, 5, 0], [0, 5, 9]));
        print(Colliders.lineTraceAll([0, 3, 4], [0, -3, 4]).count());
        print(entity.lineTrace(entity.position, [0, 0.5, 9]).distance.round());
        print(Colliders.sweepBall([0, 1, 0], [0, 1, 9], 0.5).distance.round());
        print(Colliders.sweepBox([0, 1, 0], [0, 1, 9], [1, 1, 1], [0, 90, 0]).distance.round());
        print(Colliders.inBall([0, 0.5, 4], 0.3).count(), Colliders.inBox([0, 0.5, 4], [1, 2, 1]).count());
        print(Colliders.nearest([0, 0.6, 0], 1).point);
        print(Colliders.freePlace([0, 0, 4], [1, 1, 1], 3) != nothing);
        print(World.throwPath([0, 5, 0], [0, 0, 1], 0.1).count());
        Array(Entity) thrown: World.blast([0, 0, 3], 5, 20);
        print(thrown.count(), thrown[0].moving.z > 1);
        print(thrown[0].distanceTo(entity).round());
    }",
        1,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines,
        [
            "false 4 -1 4",
            "nothing",
            "2",
            "4",
            "3",
            "3",
            "1 2",
            "[0.0, 0.0, 0.0]",
            "true",
            "7",
            "1 true",
            "4"
        ],
        "{said}"
    );
}

#[test]
fn code_makes_a_character_fly() {
    let mut world = World::default();
    let hero = In3d {
        character: Some(Box::default()),
        ..In3d::at([0.0, 2.0, 0.0])
    };
    let id = add(&mut world, "Hero", hero);
    let said = run(
        &mut world,
        id,
        "    init {
        print(entity.characterFlies, entity.isCrouching());
        entity.characterFlies: true;
    }",
        30,
    );
    assert_eq!(said.trim(), "false false");
    let is = world.in3d(id).unwrap();
    assert!(is.character.as_ref().unwrap().flies);
    assert!(is.position[1] > 1.98, "nothing pulls it down: {is:?}");
}

#[test]
fn code_asks_by_layer_and_switches_what_it_can() {
    let (mut world, id) = yard([0.0, 0.0, 4.2]);
    let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
    assert!(is.set_layers(0b10));
    let said = run(
        &mut world,
        id,
        "    init {
        print(entity.layers, entity.bodyOn, entity.colliderOn, entity.frozen);
        print(Colliders.lineTrace([0, 0.5, 0], [0, 0.5, 9], [1]));
        print(Colliders.lineTrace([0, 0.5, 0], [0, 0.5, 9], [2]).entity == entity);
        print(Colliders.inBall([0, 0.5, 4], 0.4, [1]).count(), Colliders.inBall([0, 0.5, 4], 0.4).count());
        entity.layers: [1, 3];
        print(Colliders.lineTrace([0, 0.5, 0], [0, 0.5, 9], [3]) != nothing);
        entity.colliderOn: false;
        print(Colliders.lineTrace([0, 0.5, 0], [0, 0.5, 9]));
        entity.colliderOn: true;
        entity.frozen: true;
        print(entity.frozen);
    }",
        5,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines,
        [
            "[2] true true false",
            "nothing",
            "true",
            "0 1",
            "true",
            "nothing",
            "true"
        ],
        "{said}"
    );
}

#[test]
fn an_area_tells_who_comes_in_and_a_bump_how_hard() {
    let (mut world, _) = yard([0.0, 6.0, 0.0]);
    let area = Area3 {
        size: [4.0, 2.0, 4.0],
        ball: true,
        ..Area3::new(crate::areas::What::Notices)
    };
    let zone = In3d {
        area: Some(Box::new(area)),
        ..In3d::at([0.0, 1.0, 0.0])
    };
    let zone = add(&mut world, "Zone", zone);
    let said = run(
        &mut world,
        zone,
        "    link entity.Entered: came;
    link entity.Exited: went;
    method came(Entity who) {
        print(\"in\", who.hasTag(Tag.Crate), entity.inside().count());
        link who.Bumped: bumped;
    }
    method went(Entity who) { print(\"out\", entity.inside().count()); }
    method bumped(Entity other, Bump how) {
        print(how.speed > 9, how.normal.y.round(), how.strength > 5, how.point.y < 0.1);
    }",
        240,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[0], "in false 1", "{said}");
    assert_eq!(lines[1], "true 1 true true", "{said}");
    assert_eq!(*lines.last().unwrap(), "out 0", "{said}");
}

#[test]
fn code_points_at_things_and_a_trace_looks_ahead() {
    let (mut world, id) = yard([0.0, 0.0, 4.2]);
    let camera = In3d {
        camera: Some(crate::in3d::Camera3::default()),
        ..In3d::at([0.0, 0.5, 0.0])
    };
    add(&mut world, "Camera", camera);
    let eye = In3d {
        trace: Some(Box::default()),
        ..In3d::at([0.0, 0.0, 1.0])
    };
    let eye = add(&mut world, "Eye", eye);
    world.get_mut(id).unwrap().tags.push("Crate".into());
    let said = run(
        &mut world,
        eye,
        "    init {
        print(entity.traceTo, entity.trace().entity.hasTag(Tag.Crate), entity.trace().distance.round());
        entity.traceTo: [0, 0.5, 1];
        print(entity.trace());
        entity.traceOn: false;
        print(entity.traceOn);
        print(Input.pointer().z.round(), Input.pointed() == nothing);
    }",
        1,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines,
        ["[0.0, 0.5, 3.0] true 3", "nothing", "false", "4 true"],
        "{said}"
    );
}

#[test]
fn code_joins_things_and_asks_how_they_hold() {
    let (mut world, id) = yard([0.0, 4.0, 0.0]);
    let said = run(
        &mut world,
        id,
        "    init {
        entity.joinTo(nothing, JointKind.Ball, [0, 1, 0]);
        entity.setJointSwing(30, 0);
        entity.knock([20, 0, 0]);
        after 1.5 {
            print(entity.jointOn, entity.jointTo, entity.jointLean() < 32, entity.position.y > 3.9);
            entity.joinTo(nothing, JointKind.Pin, [0, 0.5, 0], JointWay.Y);
            entity.motorStrength: 50;
            entity.motorSpeed: 90;
        }
        after 2.6 {
            print(entity.jointAngle() > 80, entity.spinning.y > 88, entity.jointPull().round());
            entity.unjoin();
        }
        after 4 { print(entity.position.y < 0.1); }
    }",
        260,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines,
        ["true nothing true true", "true true 20", "true"],
        "{said}"
    );
}

#[test]
fn code_moves_a_lift_that_can_be_held_up() {
    let (mut world, id) = yard([0.0, 0.2, 0.0]);
    let load = world.get_mut(id).unwrap().in3d.as_mut().unwrap();
    load.body.as_mut().unwrap().weight = Some(1.0);
    let lift = In3d {
        shape: Some(Shape3 {
            size: [2.0, 0.2, 2.0],
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        body: Some(Body3 {
            moves: crate::body::Moves::ByHand,
            ..Body3::default()
        }),
        ..In3d::at([0.0, 0.0, 0.0])
    };
    let lift = add(&mut world, "Lift", lift);
    let said = run(
        &mut world,
        lift,
        "    link entity.HeldUp: held;
    init {
        print(entity.pushStrength);
        entity.pushStrength: 0.5;
        after 1 {
            print(entity.isHeldUp(), entity.position.y < 0.05);
            entity.pushStrength: 3;
        }
        after 2.1 { print(entity.isHeldUp(), entity.position.y > 0.9); }
    }
    update {
        entity.position: entity.position + [0, delta, 0];
    }
    method held() { print(\"held\"); }",
        140,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines,
        ["nothing", "held", "true true", "false true"],
        "{said}"
    );
}

#[test]
fn code_asks_how_high_the_water_is_and_brings_up_a_storm() {
    let (mut world, _) = yard([0.0, 0.0, 9.0]);
    let sea = In3d {
        area: Some(Box::new(Area3 {
            size: [20.0, 2.0, 20.0],
            ..Area3::default()
        })),
        ..In3d::at([0.0, 0.0, 0.0])
    };
    let sea = add(&mut world, "Sea", sea);
    let said = run(
        &mut world,
        sea,
        "    init {
        print(World.waterAt([1, 0, 1]), World.waterAt([30, 0, 0]), entity.waves);
        entity.waves: 0.4;
        after 1 { print(World.waterAt([1, 0, 1]) == 2, World.waterAt([1, 0, 1]) < 2.41); }
    }",
        80,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines, ["2.0 nothing 0.0", "false true"], "{said}");
}

#[test]
fn the_sample_workshops_code_turns_a_motor_round() {
    let (mut world, id) = yard([0.0, 0.02, 0.0]);
    let slides = Joint {
        limits: Some([0.0, 3.0]),
        motor: Some([1.0, 100.0]),
        ..Joint::new(Is::Slider)
    };
    world.get_mut(id).unwrap().joint = Some(Box::new(slides));
    let source = include_str!("../../../../samples/workshop/code/there_and_back.cas");
    let bridge = Bridge::cas_with_tables(
        source,
        "there_and_back.cas",
        1,
        &[],
        Default::default(),
        &[],
        &names(),
        &[],
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(id, "ThereAndBack");
    let frame = Devices::default().sample(&Actions::default());
    let mut highs = Vec::new();
    for tick in 1..=480 {
        bridge
            .tick(&mut world, &frame, tick)
            .unwrap_or_else(|e| panic!("{e}"));
        highs.push(world.place3(id).unwrap().at[1]);
    }
    assert!(highs[235] > 2.9 && highs[475] < 0.1, "{highs:?}");
}

#[test]
fn code_carries_a_crate_and_tosses_it() {
    let (mut world, id) = yard([0.0, 0.0, 1.5]);
    let hands = add(&mut world, "Hands", In3d::at([0.0, 0.0, 0.0]));
    let said = run(
        &mut world,
        hands,
        "    link entity.Dropped: let_go;
    init {
        Entity crate: Colliders.lineTrace([0, 0.5, 0], [0, 0.5, 9]).entity;
        entity.carry(crate, [0, 3, 0]);
        print(entity.carried() == crate, crate.carriedBy() == entity);
        after 1 {
            print(crate.position.y > 2.3);
            entity.toss([0, 0, 8]);
            print(entity.carried(), crate.moving.z.round());
        }
    }
    method let_go(Entity what) { print(\"dropped\"); }",
        90,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines, ["true true", "true", "nothing 8"], "{said}");
    assert!(world.place3(id).unwrap().at[2] > 1.5);
}

#[test]
fn code_says_what_the_game_is_seen_through_and_shakes_it() {
    let (mut world, _) = yard([0.0, 0.0, 1.5]);
    let camera = |at| In3d {
        camera: Some(crate::in3d::Camera3::default()),
        ..In3d::at(at)
    };
    let first = add(&mut world, "First", camera([0.0, 5.0, 0.0]));
    let second = add(&mut world, "Second", camera([0.0, 9.0, 0.0]));
    assert_eq!(world.camera3(), Some(first));
    let said = run(
        &mut world,
        second,
        "    init {
        entity.cameraOn: true;
        entity.cameraAngle: 30;
        print(Camera.position().y, entity.cameraAngle);
        Camera.shake(4, 1);
        Camera.zoom(2, 0);
    }",
        3,
    );
    assert_eq!(said.lines().collect::<Vec<_>>(), ["9.0 30.0"], "{said}");
    assert_eq!(world.camera3(), Some(second));
    assert!(world.in3d(first).unwrap().camera.as_ref().unwrap().off);
    assert!(world.shaken3(2).iter().any(|v| v.abs() > 0.2));
    assert_eq!(world.shaken3(200), [0.0; 3]);
    assert!((world.zoom() - 2.0).abs() < 1e-6);
}

#[test]
fn the_sample_workshops_hero_picks_a_crate_up_and_throws_it() {
    let (mut world, load) = yard([0.0, 0.0, 1.2]);
    world.get_mut(load).unwrap().tags = vec!["Crate".into()];
    let hero = add(
        &mut world,
        "Hero",
        In3d {
            character: Some(Box::default()),
            trace: Some(Box::new(crate::pointing3::Trace3 {
                from: [0.0, 0.5, 0.2],
                to: [0.0, 0.3, 1.3],
                reach: 0.25,
                ..Default::default()
            })),
            ..In3d::at([0.0; 3])
        },
    );
    let uses = crate::input::Action::Button(vec!["E".into()]);
    let mut actions = Actions::in_3d();
    actions.0.insert("Use".into(), uses);
    let source = include_str!("../../../../samples/workshop/code/hands.cas");
    let of = actions.clone();
    let bridge = Bridge::cas_with_tables(
        source,
        "hands.cas",
        1,
        &of.0.keys().cloned().collect::<Vec<_>>(),
        Default::default(),
        &[],
        &names(),
        &[],
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(hero, "Hands");
    let mut keys = Devices::default();
    let mut held = Vec::new();
    for tick in 1..=200 {
        keys.set("E", tick == 20 || tick == 80);
        let frame = keys.sample(&actions);
        bridge
            .tick(&mut world, &frame, tick)
            .unwrap_or_else(|e| panic!("{e}"));
        held.push(world.carried_by(hero));
    }
    assert_eq!([held[10], held[60], held[100]], [None, Some(load), None]);
    assert!(world.place3(load).unwrap().at[2] > 4.0);
}

#[test]
fn code_gives_a_material_and_hears_what_was_hit() {
    let (mut world, id) = yard([0.0, 2.0, 0.0]);
    let floor = world.iter().find(|(_, e)| e.name == "Floor").unwrap().0;
    let is = world.get_mut(floor).unwrap().in3d.as_deref_mut().unwrap();
    is.collider.as_mut().unwrap().material = "Stone".into();
    let said = run(
        &mut world,
        id,
        "    link entity.Bumped: bumped;
    init {
        print(entity.material);
        entity.material: Material.Wood;
        after 1 { print(entity.material, entity.groundMaterial()); }
        print(Colliders.lineTrace([5, 1, 5], [5, -1, 5]).material);
    }
    method bumped(Entity other, Bump bump) { print(bump.material == Material.Stone); }",
        80,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[..3], ["nothing", "Stone", "true"], "{said}");
    assert_eq!(*lines.last().unwrap(), "Wood Stone", "{said}");
}

#[test]
fn code_digs_a_pit_heaps_up_a_hill_and_asks_how_high_it_is() {
    let (mut world, _) = yard([0.0, 0.0, 1.5]);
    let ground = crate::hills::Ground3::flat([2, 2], 1.0);
    let land = In3d {
        ground: Some(Box::new(ground)),
        collider: Some(Collider3::default()),
        ..In3d::at([30.0, 2.0, 0.0])
    };
    let land = add(&mut world, "Land", land);
    let said = run(
        &mut world,
        land,
        "    init {
        print(entity.groundAt([30, 9, 0]), entity.groundAt([0, 0, 0]));
        entity.dig([30, 2, 0], 3, 1.5);
        entity.dig([25, 2, 0], 3, -1);
        print(entity.groundAt([30, 0, 0]), entity.groundAt([25, 0, 0]));
        entity.setHole([36, 2, 5], 2);
        print(entity.groundAt([36, 0, 5]), Colliders.lineTrace([25, 9, 0], [25, 0, 0]).distance.round());
        entity.levelGround([30, 2, 0], 4);
        print(entity.groundAt([30, 0, 0]));
    }",
        3,
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(
        lines,
        ["2.0 nothing", "0.5 3.0", "nothing 6", "2.0"],
        "{said}"
    );
}

#[test]
fn code_fills_a_tank_and_hears_how_much_runs_through_a_hole() {
    let (mut world, _) = yard([0.0, 0.0, 9.0]);
    let of = |area: Area3| In3d {
        area: Some(Box::new(area)),
        ..In3d::at([0.0, 1.0, 0.0])
    };
    let tank = Area3 {
        size: [2.0, 2.0, 2.0],
        full: Some(0.0),
        ..Area3::default()
    };
    let tank = add(&mut world, "Tank", of(tank));
    let said = run(
        &mut world,
        tank,
        "    init {
        print(entity.howFull);
        entity.howFull: 0.5;
        after 0.2 { print(entity.howFull, World.waterAt([0, 1.5, 0])); }
        after 0.3 { print(entity.waterRuns()); }
    }",
        30,
    );
    assert!(said.starts_with("0.0\n0.5 2.0\n"), "{said}");
    assert!(said.contains("Opening"), "{said}");
}

#[test]
fn code_breaks_and_slices_things_and_goes_on_with_their_bits() {
    let (mut world, _) = yard([0.0, 0.0, 9.0]);
    let of = |at| In3d {
        shape: Some(Shape3::default()),
        collider: Some(Collider3::default()),
        body: Some(Body3::default()),
        ..In3d::at(at)
    };
    let vase = add(&mut world, "Vase", of([0.0, 1.0, 0.0]));
    let said = run(
        &mut world,
        vase,
        "    init {
        after 0.1 {
            Array(Entity) halves: entity.slice([0, 1.5, 0], [0, 1, 0]);
            print(halves.count());
            Array(Entity) bits: halves[1].breakApart(5, [0, 1, 0]);
            print(bits.count() >= 4);
        }
    }",
        20,
    );
    assert!(said.starts_with("2\ntrue"), "{said}");
}

#[test]
fn a_mix_goes_by_a_field_of_the_games_own() {
    use crate::mixes::{InMix, Mix, Number};
    let (mut world, hero) = crate::moves3::tests::hero("");
    let one = |name: &str, at: f32| InMix {
        animation: name.into(),
        at: [at, 0.0],
    };
    let mix = Mix {
        by: Number::Own("Own.lean".into()),
        all: vec![one("Idle", 0.0), one("Run", 2.0)],
        ..Mix::default()
    };
    let is = crate::model_is::ModelIs {
        mixes: [("Leaning".to_string(), mix)].into(),
        ..Default::default()
    };
    crate::moves3::tests::have_all(&mut world, is);
    let names = Names {
        models: ClipNames {
            clips: vec!["Leaning".into()],
            ..ClipNames::default()
        },
        ..names()
    };
    let source = "import Entity, Animation from \"game\";

module Own {
    float lean: 0;
    init { entity.animation: Animation.Leaning; }
    update { lean: 1; }
}
end
";
    let (no, empty): (&[_], &[_]) = (&[], &[]);
    let bridge = Bridge::cas_with_tables(
        source,
        "own.cas",
        1,
        no,
        Default::default(),
        &[],
        &names,
        empty,
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(hero, "Own");
    let mut devices = Devices::default();
    for tick in 1..=30 {
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let hips = world.pose3(hero, 0.0).unwrap()[0].at[0];
    assert!((hips - 0.5).abs() < 1e-4, "{hips}");
}

#[test]
fn code_plays_a_models_animations_and_hears_one_end() {
    let (mut world, hero) = crate::moves3::tests::hero("Idle");
    let is = crate::animation_is::AnimationIs {
        hears: vec![crate::animation_is::HeardAt {
            at: 0.1,
            name: "Step".into(),
        }],
        ..Default::default()
    };
    crate::moves3::tests::have(&mut world, "Run", is);
    let names = Names {
        bones: vec![(
            "Hero".into(),
            vec!["Hips".into(), "Chest".into(), "Arm".into()],
        )],
        models: ClipNames {
            clips: ["Idle", "Run", "Wave"].map(String::from).to_vec(),
            events: vec!["Step".into()],
            ..ClipNames::default()
        },
        ..names()
    };
    let source = "import Entity, Animation, FrameEvent, Bone from \"game\";

module Own {
    int tick: 0;
    link entity.AnimationEnded: ended;
    link entity.Frame: heard;
    init {
        print(entity.animation);
        entity.animation: Animation.Run;
        entity.playOver(Animation.Wave, Bone.Hero.Arm);
        print(entity.bonePosition(Bone.Hero.Arm));
    }
    update {
        tick +: 1;
        entity.animation: Animation.Run;
        is tick == 20? then {
            print(entity.animationAt > 0.3, entity.bonePosition(Bone.Hero.Chest).x);
            entity.animationSpeed: 0;
            entity.turnBone(Bone.Hero.Hips, [0, 0, 180]);
            print(entity.bonePosition(Bone.Hero.Arm).y);
            entity.turnBone(Bone.Hero.Hips, nothing);
        }
        is tick == 25? then {
            entity.animationSpeed: 1;
            entity.play(Animation.Run, 0);
        }
    }
    method ended(Animation animation) { print(animation == Animation.Wave, tick); }
    method heard(FrameEvent what) { print(what == FrameEvent.Step, tick); }
}
end
";
    let bridge = Bridge::cas_with_tables(
        source,
        "own.cas",
        1,
        &[],
        Default::default(),
        &[],
        &names,
        &[],
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(hero, "Own");
    let mut devices = Devices::default();
    let actions = Actions::default();
    for tick in 1..=60 {
        let frame = devices.sample(&actions);
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let said = bridge.take_printed().concat();
    // The step is a tenth of a second into the run, both times. The wave over
    // the arm took half a second, and stood still for five ticks.
    assert_eq!(
        said, "Idle[5.0, 3.0, 0.0]true 7true 6.0-1.0true 31true 35",
        "{said}"
    );
}

#[test]
fn code_asks_a_page_of_states_and_a_flag_of_its_own_opens_an_arrow() {
    use crate::states3::{Fact, When};
    let (mut world, hero) = crate::moves3::tests::paged();
    let mut page = (*world.pages3()["page"]).clone();
    let armed = When::Is(Fact::Own("Own.armed".into()), true);
    page.parts[0].arrows[0].when = vec![armed];
    world.set_pages3(std::sync::Arc::new(
        [("page".to_string(), page.into())].into(),
    ));
    let names = Names {
        asks: vec!["Stand".into(), "Wave".into()],
        ..names()
    };
    let source = "import Entity, Ask from \"game\";

module Own {
    bool armed: false;
    int tick: 0;
    update {
        tick +: 1;
        is tick == 5? then { entity.ask(Ask.Wave); }
        is tick == 20? then { armed: true; }
    }
}
end
";
    let (no, empty): (&[_], &[_]) = (&[], &[]);
    let bridge = Bridge::cas_with_tables(
        source,
        "own.cas",
        1,
        no,
        Default::default(),
        &[],
        &names,
        empty,
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(hero, "Own");
    let mut devices = Devices::default();
    let mut states = Vec::new();
    for tick in 1..=30 {
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
        let running = world.running3(hero).unwrap();
        states.push([0, 1].map(|n| running.state(n).to_string()));
    }
    assert_eq!(states[3], ["Running", "Nothing"]);
    assert_eq!(states[6], ["Running", "Waving"]);
    assert_eq!(states[22][0], "Standing");
}

#[test]
fn code_fastens_a_thing_to_a_bone_and_lets_go_of_it() {
    let (mut world, hero) = crate::moves3::tests::hero("Idle");
    let sword = add(&mut world, "Sword", In3d::at([40.0, 0.0, 0.0]));
    world.set_parent(sword, Some(hero)).unwrap();
    let names = Names {
        bones: vec![(
            "Hero".into(),
            vec!["Hips".into(), "Chest".into(), "Arm".into()],
        )],
        ..names()
    };
    let source = "import Entity, Bone from \"game\";

module Own {
    int tick: 0;
    Entity sword: nothing;
    init { sword: entity.children()[0]; }
    update {
        tick +: 1;
        is tick == 1? then { entity.fasten(sword, Bone.Hero.Arm, [0, 1, 0]); }
        is tick == 3? then { print(sword.parent == entity, sword.position.y); entity.unfasten(sword); }
        is tick == 5? then { print(sword.parent == nothing, sword.position); }
    }
}
end
";
    let (no, empty): (&[_], &[_]) = (&[], &[]);
    let bridge = Bridge::cas_with_tables(
        source,
        "own.cas",
        1,
        no,
        Default::default(),
        &[],
        &names,
        empty,
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(hero, "Own");
    let mut devices = Devices::default();
    for tick in 1..=6 {
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let said = bridge.take_printed().concat();
    assert_eq!(said, "true 1.0true [5.0, 4.0, 0.0]", "{said}");
}

#[test]
fn code_has_a_head_watch_and_says_what_cant_reach() {
    let (mut world, hero) = crate::moves3::tests::hero("Idle");
    let names = Names {
        bones: vec![(
            "Hero".into(),
            vec!["Hips".into(), "Chest".into(), "Arm".into()],
        )],
        ..names()
    };
    let source = "import Entity, Bone from \"game\";

module Own {
    int tick: 0;
    update {
        tick +: 1;
        is tick == 1? then { entity.stopReaching(Bone.Hero.Arm); entity.stopWatching(); }
        is tick == 2? then { entity.watch([0, 1, 5]); }
        is tick == 3? then { entity.reachFor(Bone.Hero.Hips, [0, 1, 5], [0, 90, 0]); }
    }
}
end
";
    let (no, empty): (&[_], &[_]) = (&[], &[]);
    let bridge = Bridge::cas_with_tables(
        source,
        "own.cas",
        1,
        no,
        Default::default(),
        &[],
        &names,
        empty,
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(hero, "Own");
    let mut devices = Devices::default();
    for tick in 1..=3 {
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let said = bridge.take_printed().concat();
    assert!(
        !said.contains("own.cas:7"),
        "there's nothing to stop: {said}"
    );
    assert!(said.contains("own.cas:8: Hero's model has no head that's found"));
    assert!(
        said.contains("own.cas:9: Hero's Hips can't reach"),
        "{said}"
    );
}

#[test]
fn code_has_someone_go_limp_and_get_up() {
    let (mut world, hero) = crate::reaching3::tests::hero([0.0, 3.0, 0.0]);
    let names = Names {
        bones: vec![(
            "Hero".into(),
            vec!["Head".into(), "LeftArm".into(), "Neck".into()],
        )],
        ..names()
    };
    let source = "import Entity, Bone from \"game\";

module Own {
    int tick: 0;
    update {
        tick +: 1;
        is tick == 1? then {
            print(entity.isLimp(), entity.limb(Bone.Hero.Head) == nothing);
            entity.stagger(Bone.Hero.Head, [0, 0, 0.02]);
            print(entity.isLimp());
            entity.goLimp();
        }
        is tick == 2? then {
            print(entity.limb(Bone.Hero.Neck) == nothing);
            entity.limb(Bone.Hero.Head).knock([0, 0, 0.02]);
        }
        is tick == 30? then { print(entity.position.y < 2.5, entity.getUp(0.1), entity.isLimp()); }
        is tick == 40? then { entity.loosen(Bone.Hero.LeftArm, 0.5); print(entity.isLimp()); }
    }
}
end
";
    let (no, empty): (&[_], &[_]) = (&[], &[]);
    let bridge = Bridge::cas_with_tables(
        source,
        "own.cas",
        1,
        no,
        Default::default(),
        &[],
        &names,
        empty,
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(hero, "Own");
    let mut devices = Devices::default();
    for tick in 1..=42 {
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let said = bridge.take_printed().concat();
    let wanted = "false truetruefalsetrue true falsetrue";
    assert_eq!(said, wanted, "{said}");
}

#[test]
fn code_lights_a_lamp_dims_it_and_turns_it_to_a_cone() {
    let (mut world, id) = yard([0.0; 3]);
    let is = world.get_mut(id).unwrap().in3d.as_deref_mut().unwrap();
    is.light = Some(Default::default());
    let said = run(
        &mut world,
        id,
        "    init {
        entity.lightReach: 5;
        entity.lightColour: [0, 1, 0];
        print(entity.lightOn, entity.lightReach, entity.lightCone == nothing, entity.lightColour.g);
        entity.lightCone: 40;
        entity.lightBright: 0.5;
        entity.lightOn: false;
        print(entity.lightCone, entity.lightBright, entity.lightOn);
        entity.lightCone: nothing;
        entity.lightCone: 300;
    }",
        1,
    );
    assert!(said.contains("true 5.0 true 1.0"), "{said}");
    assert!(said.contains("40.0 0.5 false"), "{said}");
    let why = "entity.lightCone takes 2 to 160, and was given 300";
    assert!(said.contains(why), "{said}");
    let light = world.in3d(id).unwrap().light.unwrap();
    assert_eq!((light.cone, light.off), (None, true));
}

#[test]
fn a_line_says_which_bone_it_met() {
    let (mut world, hero) = crate::reaching3::tests::hero([0.0; 3]);
    world
        .get_mut(hero)
        .unwrap()
        .in3d
        .as_mut()
        .unwrap()
        .character = Some(Default::default());
    let names = Names {
        bones: vec![(
            "Hero".into(),
            vec!["Head".into(), "LeftArm".into(), "Neck".into()],
        )],
        ..names()
    };
    let source = "import Entity, Bone, Colliders, Hit from \"game\";

module Own {
    update {
        Hit hit: Colliders.lineTrace([0, 1.88, -5], [0, 1.88, 5]);
        print(hit.entity == entity, hit.bone == Bone.Hero.Head, hit.bone == Bone.Hero.LeftArm);
        print(Colliders.lineTrace([0, 0.35, -5], [0, 0.35, 5]) == nothing);
    }
}
end
";
    let (no, empty): (&[_], &[_]) = (&[], &[]);
    let bridge = Bridge::cas_with_tables(
        source,
        "own.cas",
        1,
        no,
        Default::default(),
        &[],
        &names,
        empty,
        &[],
    );
    let mut bridge = bridge.unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(hero, "Own");
    let mut devices = Devices::default();
    let frame = devices.sample(&Actions::default());
    bridge.tick(&mut world, &frame, 1).unwrap();
    let said = bridge.take_printed().concat();
    assert_eq!(said, "true true falsetrue", "{said}");
}

#[test]
fn what_code_makes_is_as_big_and_turned_as_its_kept() {
    let mut file = World::default();
    let kept = In3d {
        turn: [0.0, 90.0, 0.0],
        size: 2.0,
        ..a_box([1.0; 3], [5.0, 0.0, 0.0])
    };
    let top = add(&mut file, "Crate", kept.clone());
    let thing = crate::bridge::Thing {
        world: file,
        top: Some(top),
        parts: Vec::new(),
    };
    let mut world = World::default();
    let (made, _) = crate::bridge::things::make(&mut world, &thing, [0.0; 2], 0.0).unwrap();
    assert_eq!(world.in3d(made), Some(&kept));
}

#[test]
fn a_lamp_hung_from_a_place_hangs_from_there_wherever_its_copied() {
    let mut file = World::default();
    let top = add(&mut file, "Lamp", a_box([0.2; 3], [5.0, 1.0, 0.0]));
    let solid = crate::joints3::Solid {
        there: Some([5.0, 3.0, 0.0]),
        ..Default::default()
    };
    file.get_mut(top).unwrap().joint = Some(Box::new(Joint {
        solid: Some(Box::new(solid)),
        ..Joint::new(Is::Rope)
    }));
    let mut world = World::default();
    let copy = add(&mut world, "Lamp", In3d::at([-4.0, 2.0, 7.0]));
    world.graft(&file, top, copy);
    let joint = world.get(copy).unwrap().joint.as_deref().unwrap();
    let there = joint.solid.as_ref().unwrap().there;
    assert_eq!(there, Some([-4.0, 4.0, 7.0]));
}

/// A hero with bones and a Trace, a crate and a field: whoever can be told
/// anything.
fn everything() -> (World, EntityId) {
    let (mut world, hero) = crate::reaching3::tests::hero([0.0, 0.0, 0.0]);
    let mut under = a_box([60.0, 1.0, 60.0], [0.0, -1.0, 0.0]);
    under.ground = None;
    add(&mut world, "Floor", under);
    let is = world.get_mut(hero).unwrap().in3d.as_deref_mut().unwrap();
    is.trace = Some(Default::default());
    let tagged = |world: &mut World, name: &str, is: In3d| {
        let id = add(world, name, is);
        world.get_mut(id).unwrap().tags = vec![name.to_string()];
        id
    };
    tagged(
        &mut world,
        "Crate",
        In3d {
            body: Some(Body3::default()),
            ..a_box([1.0; 3], [2.0, 0.0, 0.0])
        },
    );
    tagged(
        &mut world,
        "Field",
        In3d {
            ground: Some(Default::default()),
            collider: Some(Collider3::default()),
            ..In3d::at([0.0, -5.0, 0.0])
        },
    );
    (world, hero)
}

/// What code can say to `everything` with a number in it, `N`.
const SAID: &[&str] = &[
    "entity.turn: [0, N, 0];",
    "box.position: [0, N, 0];",
    "entity.traceTo: [N, 0, 0];",
    "entity.animationSpeed: N;",
    "field.dig([0, 0, 0], N, 1);",
    "field.levelGround([0, 1, 0], 2, N);",
    "entity.fasten(box, Bone.Hero.LeftHand, [N, 0, 0]); entity.unfasten(box);",
    "entity.fasten(box, Bone.Hero.LeftHand, [0, 0, 0], [N, 0, 0]);",
    "entity.watch([0, N, N]);",
    "entity.reachFor(Bone.Hero.LeftHand, [N, 0, 0]);",
    "entity.reachFor(Bone.Hero.LeftHand, [1, 1, 1], [N, 0, 0]);",
    "entity.goLimp(N);",
    "entity.loosen(Bone.Hero.LeftArm, N);",
    "entity.stagger(Bone.Hero.Head, [0, 0, 1], N);",
    "entity.goLimp(); entity.getUp(N);",
    "entity.turnBone(Bone.Hero.LeftArm, [N, 0, 0]);",
];

#[test]
fn numbers_nobody_means_are_told_and_never_spoil_the_level() {
    let made = ["none", "far", "0 - far"];
    let names = Names {
        bones: vec![(
            "Hero".into(),
            ["Head", "LeftArm", "LeftHand"].map(String::from).to_vec(),
        )],
        tags: ["Crate", "Field"].map(String::from).to_vec(),
        ..names()
    };
    let mut wrong = Vec::new();
    for said in SAID {
        for number in made {
            let done = said.replace('N', &format!("({number})"));
            let source = format!(
                "import Entity, World, Camera, Colliders, JointKind, Tag, Bone from \"game\";
module Own {{
    init {{
        float a: 10000000000;
        float far: a * a * a;
        float b: far * a;
        float huge: b * b * b * b * b * b * b * b;
        float none: huge - huge;
        Entity box: World.tagged(Tag.Crate)[0];
        Entity field: World.tagged(Tag.Field)[0];
        {done}
    }}
}}
end
"
            );
            let (mut world, hero) = everything();
            let bridge = Bridge::cas_with_tables(
                &source,
                "own.cas",
                1,
                &["Move".into(), "Jump".into()],
                Default::default(),
                &[],
                &names,
                &[],
                &[],
            );
            let mut bridge = bridge.unwrap_or_else(|e| panic!("{done}: {e}"));
            bridge.put_on(hero, "Own");
            let mut devices = Devices::default();
            for tick in 1..=20 {
                let frame = devices.sample(&Actions::default());
                if let Err(why) = bridge.tick(&mut world, &frame, tick) {
                    wrong.push(format!("{done}: tick {tick} {why}"));
                    break;
                }
            }
            let printed = bridge.take_printed().concat();
            if number == "none" && !printed.contains("isn't a number") {
                wrong.push(format!("{done}: nothing's said, but {printed}"));
            }
            if let Err(why) = crate::level::write_played(&world, 1.0) {
                wrong.push(format!("{done}: can't be saved: {why:?}"));
            }
            let spoilt = |id: &EntityId| {
                let place = world.place3(*id);
                place.is_some_and(|p| {
                    let all = p.at.iter().chain(p.turn.0.iter().flatten());
                    !all.chain([&p.size]).all(|v| v.is_finite())
                })
            };
            for (id, entity) in world.iter() {
                if spoilt(&id) {
                    wrong.push(format!("{done}: {} is nowhere", entity.name));
                }
            }
            if let Some(pose) = world.pose3(hero, 0.0) {
                let all = pose.iter().flat_map(|s| s.at.iter().chain(&s.turn));
                if !all.into_iter().all(|v| v.is_finite()) {
                    wrong.push(format!("{done}: its bones are nowhere"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn code_goes_from_one_look_to_another_and_to_none() {
    use crate::look_files::{LevelLook, Looks, Named, ready_made};
    let (mut world, id) = yard([0.0; 3]);
    let named = |(name, look): (&str, _)| Named {
        name: name.into(),
        key: format!("key of {name}"),
        look,
    };
    world.set_looks(&Looks::new(ready_made().into_iter().map(named).collect()));
    world.look = Some(LevelLook {
        key: "key of Clear".into(),
        changed: None,
    });
    let said = run(
        &mut world,
        id,
        "    init {
            print(World.look(), World.look() == Look.Clear);
            World.setLook(Look.LitWindows, 1);
            print(World.look());
            World.setLook(nothing);
            print(World.look());
            World.setLook(Look.WarmEvening);
        }",
        2,
    );
    assert_eq!(said, "Clear true\nLitWindows\nnothing\n");
    assert_eq!(world.look_name(), Some("WarmEvening"));
    assert_eq!(world.look_now().unwrap().edges, 0.2);
}
