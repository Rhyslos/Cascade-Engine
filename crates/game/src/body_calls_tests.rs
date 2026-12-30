use super::*;
use crate::bodies::Happened;
use crate::body::Body;
use crate::bridge::Bridge;
use crate::colliders::{NEW_BOX, Shape};
use crate::input::{Actions, Devices};
use crate::random::Random;
use crate::world::Transform;
use std::collections::BTreeSet;

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn floor(world: &mut World) -> EntityId {
    let id = world.spawn("Floor", Transform::at([0.0, -0.5]));
    world.get_mut(id).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [40.0, 1.0],
        offset: [0.0, 0.0],
    }));
    id
}

/// Ground of tiles from -40 to 40, its top at 0.
fn tiled(world: &mut World) -> EntityId {
    let id = world.spawn("Ground", Transform::default());
    let mut map = crate::tiles::TileMap::new("tiles", [16, 16]);
    for x in -40..40 {
        map.set((x, -1), Some("Grass"));
    }
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    id
}

fn crate_at(world: &mut World, name: &str, at: [f32; 2]) -> EntityId {
    let id = world.spawn(name, Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider {
        turns: true,
        ..Collider::solid(NEW_BOX)
    });
    entity.body = Some(Box::default());
    id
}

fn run(world: &mut World, ticks: u32) -> Vec<Happened> {
    let mut all = Vec::new();
    for _ in 0..ticks {
        all.extend(world.step_bodies(TICK, PER_UNIT).1);
    }
    all
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

/// Runs `code`, the inside of a module on `who`, for `ticks`: what it
/// printed.
fn played(world: &mut World, who: EntityId, code: &str, ticks: u64) -> Vec<String> {
    let source = format!(
        "import Entity, World, Colliders, Hit, Bump, Contact, JointKind from \"game\";\n\nmodule Own {{\n{code}\n}}\nend\n"
    );
    let mut bridge = Bridge::cas(&source, "own.cas", 1, &[]).unwrap_or_else(|e| panic!("{e}"));
    bridge.put_on(who, "Own");
    let frame = Devices::default().sample(&Actions::default());
    for tick in 1..=ticks {
        let went = bridge.tick(world, &frame, tick);
        went.unwrap_or_else(|e| panic!("tick {tick}: {e}"));
    }
    bridge.take_printed()
}

#[test]
fn every_beginning_gets_exactly_one_end_whatever_is_done() {
    let mut random = Random::new(5);
    for round in 0..20 {
        let mut world = World::default();
        let is_tiles = round % 2 == 0;
        let floor = if is_tiles {
            tiled(&mut world)
        } else {
            floor(&mut world)
        };
        let mut ids: Vec<EntityId> = (0..10)
            .map(|n| crate_at(&mut world, "Crate", [n as f32 % 3.0 - 1.0, 1.0 + n as f32]))
            .collect();
        let mut touching = BTreeSet::new();
        let mut hear = |world: &mut World| {
            for what in world.step_bodies(TICK, PER_UNIT).1 {
                match what {
                    Happened::Touched(a, b) => {
                        assert!(touching.insert(pair(a, b)), "touched twice: {a:?} {b:?}");
                    }
                    Happened::Parted(a, b) => {
                        assert!(touching.remove(&pair(a, b)), "parted alone: {a:?} {b:?}");
                    }
                    _ => {}
                }
            }
            touching.len()
        };
        for _ in 0..240 {
            hear(&mut world);
            let pick = |random: &mut Random| (random.float() * ids.len() as f64) as usize;
            let (one, two) = (pick(&mut random), pick(&mut random));
            let (one, two) = (ids[one], ids[two]);
            assert!(world.lives(one) && world.lives(two));
            let on = random.float() > 0.5;
            match (random.float() * 60.0) as u32 {
                0 if ids.len() > 6 => {
                    world.despawn(one);
                    ids.retain(|id| world.lives(*id));
                }
                1 => world.get_mut(one).unwrap().collider.as_mut().unwrap().on = on,
                2 | 3 => {
                    if let Some(body) = &mut world.get_mut(one).unwrap().body {
                        (body.on, body.frozen) = (on || random.float() > 0.5, !on);
                    }
                }
                4 => world.set_never_meet(one, two, on),
                5 => {
                    let body = world.get_mut(one).unwrap().body.take();
                    if body.is_none() {
                        world.get_mut(one).unwrap().body = Some(Box::default());
                    }
                }
                6 => {
                    *world.place_mut(one).unwrap() = Transform::at([0.0, 6.0]);
                }
                7 => {
                    world.knock(one, [random.float() as f32 * 9.0, 6.0], None, PER_UNIT);
                }
                8 => {
                    world
                        .get_mut(one)
                        .unwrap()
                        .collider
                        .as_mut()
                        .unwrap()
                        .layers = 1 + u16::from(on)
                }
                9 => {
                    let _ = world.set_parent(one, on.then_some(two));
                }
                10 if is_tiles => {
                    let tiles = world.get_mut(floor).unwrap().tiles.as_mut().unwrap();
                    let x = (random.float() * 8.0) as i32 - 4;
                    tiles.set((x, -1), on.then_some("Grass"));
                }
                11 => {
                    let collider = world.get_mut(floor).unwrap().collider.as_mut();
                    collider.unwrap().surface.get_or_insert_default().grip = random.float() as f32;
                }
                _ => {}
            }
            for id in &ids {
                let entity = world.get_mut(*id).unwrap();
                if entity.body.is_none() && random.float() < 0.02 {
                    entity.body = Some(Box::default());
                }
            }
        }
        for id in ids.iter().chain([&floor]) {
            world.despawn(*id);
        }
        assert_eq!(
            hear(&mut world),
            0,
            "everything's gone, and some still touch"
        );
    }
}

#[test]
fn two_that_pass_through_each_other_do_until_told_to_meet_again() {
    let mut world = World::default();
    floor(&mut world);
    let low = crate_at(&mut world, "Low", [0.0, 0.0]);
    let high = crate_at(&mut world, "High", [0.0, 2.0]);
    world.set_never_meet(low, high, true);
    assert!(world.why_apart(low, high, PER_UNIT).contains("passThrough"));
    run(&mut world, 90);
    assert!(
        place(&world, high)[1].abs() < 0.02,
        "it fell through the low one"
    );
    *world.place_mut(high).unwrap() = Transform::at([0.0, 2.0]);
    world.set_never_meet(low, high, false);
    run(&mut world, 90);
    assert!(
        (place(&world, high)[1] - 1.0).abs() < 0.02,
        "it stands on it"
    );
}

#[test]
fn what_never_meets_and_gravity_go_on_in_a_saved_game() {
    let mut world = World::default();
    let low = crate_at(&mut world, "Low", [0.0, 0.0]);
    let high = crate_at(&mut world, "High", [0.0, 2.0]);
    world.set_never_meet(low, high, true);
    world.pull_by_code([1.0, -8.0]);
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let (back, ids) = crate::level::read_numbered(&text).unwrap();
    let now = |id| ids[order.iter().position(|o| *o == id).unwrap()];
    assert!(back.never_meet(now(low), now(high)));
    assert_eq!(back.gravity(), [1.0, -8.0]);
    // A level's own file keeps neither.
    let level = crate::level::read(&crate::level::write(&world)).unwrap();
    assert!(level.never.is_empty());
    assert_eq!(level.gravity(), crate::world::GRAVITY);
}

#[test]
fn a_collider_never_meets_what_has_a_tag_it_names() {
    let mut world = World::default();
    floor(&mut world);
    let low = crate_at(&mut world, "Low", [0.0, 0.0]);
    let high = crate_at(&mut world, "High", [0.0, 2.0]);
    world.get_mut(low).unwrap().tags = vec!["Ghost".into()];
    world
        .get_mut(high)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .never = vec!["Ghost".into()];
    run(&mut world, 90);
    assert!(
        place(&world, high)[1].abs() < 0.02,
        "{:?}",
        place(&world, high)
    );
    assert!(world.why_apart(low, high, PER_UNIT).contains("Never meets"));
    // Without the tag, they meet: it's lifted out and stands on it.
    *world.place_mut(high).unwrap() = Transform::at([0.0, 2.0]);
    world.get_mut(low).unwrap().tags.clear();
    run(&mut world, 90);
    assert!((place(&world, high)[1] - 1.0).abs() < 0.02);
}

#[test]
fn why_two_don_t_touch_is_said_in_words() {
    let mut world = World::default();
    let floor = floor(&mut world);
    let wall = world.spawn("Wall", Transform::at([9.0, 0.0]));
    let one = crate_at(&mut world, "One", [0.0, 5.0]);
    let mut why = |a, b, said: &str| {
        world.step_bodies(TICK, PER_UNIT);
        let words = world.why_apart(a, b, PER_UNIT);
        assert!(words.contains(said), "{words}");
    };
    why(one, wall, "Wall has no collider");
    why(one, one, "one thing");
    why(one, floor, "units apart");
    world.get_mut(wall).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let words = world.why_apart(wall, floor, PER_UNIT);
    assert!(words.contains("moves"), "{words}");
    world
        .get_mut(one)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 2;
    let words = world.why_apart(one, floor, PER_UNIT);
    assert!(words.contains("share no layer"), "{words}");
    world.get_mut(one).unwrap().body.as_mut().unwrap().on = false;
    let words = world.why_apart(one, floor, PER_UNIT);
    assert!(words.contains("switched off"), "{words}");
}

#[test]
fn a_glide_ends_where_it_was_sent_and_pushes_what_s_in_its_way() {
    let mut world = World::default();
    floor(&mut world);
    let lift = crate_at(&mut world, "Lift", [0.0, 3.0]);
    world.get_mut(lift).unwrap().body.as_mut().unwrap().moves = crate::body::Moves::ByHand;
    let load = crate_at(&mut world, "Load", [0.0, 4.0]);
    run(&mut world, 30);
    for n in 1..=60 {
        let to = [n as f32 * 0.05, 3.0];
        world.glide_body(lift, to, None, PER_UNIT);
        run(&mut world, 1);
        let at = place(&world, lift);
        assert!(
            (at[0] - to[0]).abs() < 1e-3 && (at[1] - 3.0).abs() < 1e-3,
            "{at:?}"
        );
    }
    assert!(
        place(&world, load)[0] > 2.0,
        "it rides along: {:?}",
        place(&world, load)
    );
}

#[test]
fn a_body_moved_by_hand_goes_on_by_itself_at_a_speed_set() {
    let mut world = World::default();
    let lift = crate_at(&mut world, "Lift", [0.0, 3.0]);
    let load = crate_at(&mut world, "Load", [0.0, 4.0]);
    let body = world.get_mut(lift).unwrap().body.as_mut().unwrap();
    body.moves = crate::body::Moves::ByHand;
    world.set_speed(lift, Some([2.0, 0.0]), None, PER_UNIT);
    run(&mut world, 60);
    assert!(
        (place(&world, lift)[0] - 2.0).abs() < 1e-3,
        "{:?}",
        place(&world, lift)
    );
    assert_eq!(world.speed_of(lift).unwrap().0, [2.0, 0.0]);
    let [x, y] = place(&world, load);
    assert!(x > 1.5 && (y - 4.0).abs() < 0.05, "it rides along: {x} {y}");
    world.set_speed(lift, Some([0.0, 0.0]), None, PER_UNIT);
    run(&mut world, 10);
    assert!((place(&world, lift)[0] - 2.0).abs() < 1e-3);
}

#[test]
fn cas_sets_and_reads_how_a_body_goes() {
    let mut world = World::default();
    floor(&mut world);
    let one = crate_at(&mut world, "One", [0.0, 5.0]);
    let code = r#"
    init {
        entity.gravity: 0;
        entity.moving: [3, 0];
        entity.weight: 4;
        entity.grip: 0.1;
        entity.bounce: 0.5;
        print(entity.moving, entity.gravity, entity.weight, entity.grip, entity.bounce);
        print(entity.bodyOn, entity.colliderOn, entity.frozen, entity.oneWay);
        after 1.0 {
            print((entity.position.x * 10).round(), entity.spinning);
            entity.spinning: 90;
            print(entity.spinning);
            entity.spinning: 0;
            entity.frozen: true;
        }
        after 1.5 {
            print((entity.position.x * 10).round(), entity.frozen);
            entity.frozen: false;
            entity.push([0, 2]);
            print(entity.moving.x.round(), entity.moving.y.round());
            entity.knock([-4, 0]);
            print(entity.moving.x.round());
            entity.rest();
            print(entity.moving, entity.isResting());
            entity.wake();
            print(World.gravity());
            World.setGravity([0, -9.5]);
            print(World.gravity());
        }
    }
"#;
    let said = played(&mut world, one, code, 120);
    let expected = [
        "[3.0, 0.0] 0.0 4.0 0.1 0.5",
        "true true false false",
        "30 0.0",
        "90.0",
        "30 true",
        "3 2",
        "2",
        "[0.0, 0.0] true",
        "[0.0, -50.0]",
        "[0.0, -9.5]",
    ];
    assert_eq!(said, expected);
}

#[test]
fn cas_hears_a_crate_land_bump_rest_and_part() {
    let mut world = World::default();
    floor(&mut world);
    let one = crate_at(&mut world, "One", [0.0, 3.0]);
    let code = r#"
    init {
        link entity.Touched: touched;
        link entity.Parted: parted;
        link entity.Bumped: bumped;
        link entity.Rested: rested;
        link entity.Woke: woke;
        after 2.0 {
            print("on", entity.standsOn(), entity.groundNormal().y, entity.touching().count(), entity.touches(entity.standsOn()));
            float all: 0;
            loop (Contact place in entity.contacts()) {
                all +: place.push;
            }
            print((all / entity.weight).round());
            entity.moving: [0, 10];
        }
    }
    method touched(Entity other) { print("touched", other); }
    method parted(Entity other) { print("parted", other); }
    method bumped(Entity other, Bump how) {
        is how.speed > 10? then { print("bumped", other, how.normal, how.strength > 10); }
    }
    method rested() { print("rested"); }
    method woke() { print("woke"); }
"#;
    let said = played(&mut world, one, code, 125);
    assert_eq!(said[0], "touched Entity");
    assert_eq!(said[1], "bumped Entity [0.0, 1.0] true");
    assert!(said.contains(&"rested".to_string()), "{said:?}");
    assert!(
        said.contains(&"on Entity 1.0 1 true".to_string()),
        "{said:?}"
    );
    assert!(said.contains(&"50".to_string()), "{said:?}");
    assert!(said.contains(&"woke".to_string()), "{said:?}");
    assert_eq!(said.last().unwrap(), "parted Entity");
}

#[test]
fn cas_asks_the_world() {
    let mut world = World::default();
    floor(&mut world);
    let one = crate_at(&mut world, "One", [0.0, 0.5]);
    let wall = crate_at(&mut world, "Wall", [5.0, 0.0]);
    world.get_mut(wall).unwrap().body = None;
    world.get_mut(one).unwrap().trace = Some(Box::new(crate::traces::Trace {
        to: [9.0, 0.5],
        ..crate::traces::Trace::default()
    }));
    let code = r#"
    init {
        print(Colliders.lineTraceAll([-2, 0.5], [9, 0.5]).count(), Colliders.lineTraceAll([-2, 0.5], [9, 0.5], nothing, [entity]).count());
        Hit hit: entity.sweep([9, 0]);
        print(hit.distance, hit.normal);
        print(Colliders.sweepCircle([2, 0.5], [9, 0.5], 0.5).distance);
        print(Colliders.sweepBox([2, 0.5], [9, 0.5], [1, 0.5]).distance);
        print(Colliders.allAt([5, 0.5]).count(), Colliders.inCircle([5, 3], 1).count(), Colliders.inBox([5, 0.5], [1, 0.2]).count());
        print(Colliders.nearest([5, 3], 9).point, entity.distanceTo(hit.entity));
        Vector2 free: Colliders.freePlace([5, 0.55], [0.9, 0.9], 3);
        print(free != nothing, Colliders.inBox(free, [0.9, 0.9]).count());
        print(World.throwPath([0, 3], [5, 5], 0.5, 1, 0, nothing, [entity]).count());
        print(entity.whyApart(hit.entity));
        print(entity.trace().entity == hit.entity, entity.traceOn);
        entity.traceTo: [0, 3];
        print(entity.trace() == nothing);
        entity.passThrough(hit.entity);
        print(entity.sweep([9, 0]) == nothing);
    }
"#;
    let said = played(&mut world, one, code, 1);
    assert_eq!(said[0], "2 1");
    assert!(
        said[1].starts_with("4.0") || said[1].starts_with("3.99"),
        "{said:?}"
    );
    assert_eq!(said[2], "2.0");
    assert_eq!(said[3], "2.0");
    assert_eq!(said[4], "1 0 1");
    assert!(said[5].starts_with("[5.0, 1.0]"), "{said:?}");
    assert_eq!(said[6], "true 0");
    assert_eq!(said[7], "29");
    assert!(said[8].contains("units apart"), "{said:?}");
    assert_eq!(said[9..], ["true true", "true", "true"]);
}

#[test]
fn a_body_s_fields_without_one_say_how_to_give_it_one() {
    let mut world = World::default();
    let one = world.spawn("Bare", Transform::at([0.0, 0.0]));
    let source = "import Entity from \"game\";\n\nmodule Own {\n    init {\n        entity.weight: 3;\n    }\n}\nend\n";
    let mut bridge = Bridge::cas(source, "own.cas", 1, &[]).unwrap();
    bridge.put_on(one, "Own");
    let frame = Devices::default().sample(&Actions::default());
    bridge.tick(&mut world, &frame, 1).unwrap();
    let why = bridge.take_printed().concat();
    assert!(
        why.contains("Bare has none") && why.contains("+ Component"),
        "{why}"
    );
}

#[test]
fn a_knock_at_a_corner_spins_it_and_a_middling_one_doesn_t() {
    let mut world = World::default();
    let one = crate_at(&mut world, "One", [0.0, 0.0]);
    run(&mut world, 1);
    let (weight, middle) = world.weight_of(one).unwrap();
    world.set_speed(one, Some([0.0, 0.0]), Some(0.0), PER_UNIT);
    world.knock(one, [weight, 0.0], Some(middle), PER_UNIT);
    let (moving, spinning) = world.speed_of(one).unwrap();
    assert!((moving[0] - 1.0).abs() < 1e-3 && spinning.abs() < 1e-3);
    world.knock(
        one,
        [weight, 0.0],
        Some([middle[0], middle[1] + 0.5]),
        PER_UNIT,
    );
    let (moving, spinning) = world.speed_of(one).unwrap();
    assert!(
        (moving[0] - 2.0).abs() < 1e-3 && spinning < -1.0,
        "{spinning}"
    );
    let top = world.speed_at(one, [middle[0], middle[1] + 0.5]).unwrap();
    assert!(top[0] > moving[0], "its top goes faster than its middle");
    let _ = Body::default();
}

#[test]
fn cas_joins_drives_reads_and_breaks_a_joint() {
    let mut world = World::default();
    let post = world.spawn("Post", Transform::at([0.0, 4.0]));
    let load = crate_at(&mut world, "Load", [0.0, 2.0]);
    world.set_parent(load, Some(post)).unwrap();
    let said = played(
        &mut world,
        load,
        r#"
    init {
        link entity.JointBroke: broke;
        entity.joinTo(entity.parent, JointKind.Rope, [0, 0]);
        entity.setJointLimits(0, 3);
        after 1.0 {
            print(entity.jointLength().round(), entity.jointTo == entity.parent);
            entity.setJointBreaks(10);
        }
        after 1.6 {
            entity.unjoin();
            entity.joinTo(nothing, JointKind.Pin, [0, 0]);
            entity.motorStrength: 1000;
            entity.motorSpeed: 90;
        }
        after 2.6 {
            print((entity.jointAngle() / 10).round());
            entity.jointOn: false;
            print(entity.jointAngle(), entity.jointOn);
        }
    }
    method broke() {
        print("broke", entity.jointOn);
    }
"#,
        200,
    );
    assert_eq!(said, ["3 true", "broke false", "9", "0.0 false"]);
    assert!(world.get(post).is_some());
}

#[test]
fn cas_carries_tosses_and_drags() {
    let mut world = World::default();
    let hand = crate_at(&mut world, "Hand", [0.0, 0.0]);
    let load = crate_at(&mut world, "Load", [0.0, 1.0]);
    world.get_mut(hand).unwrap().body.as_mut().unwrap().moves = Moves::ByHand;
    world.set_parent(load, Some(hand)).unwrap();
    let said = played(
        &mut world,
        hand,
        r#"
    private Entity load: nothing;
    init {
        load: entity.children()[0];
        entity.carry(load, [0, 2]);
        after 1.0 {
            print(entity.carried() == load, load.carriedBy() == entity, load.position.y.round());
            entity.toss([3, 10]);
            print(entity.carried(), load.moving);
        }
    }
    update {
        is entity.carried() == nothing && load.position.x > 2? then {
            load.pullTo([5, 5]);
        }
    }
"#,
        240,
    );
    assert_eq!(said, ["true true 2", "nothing [3.0, 10.0]"]);
    let [x, y] = place(&world, load);
    assert!((x - 5.0).abs() < 0.1 && (y - 5.0).abs() < 0.2, "{x} {y}");
}

#[test]
fn cas_turns_a_fan_up_and_sets_off_a_blast() {
    let mut world = World::default();
    let fan = world.spawn("Fan", Transform::at([0.0, 0.0]));
    world.get_mut(fan).unwrap().zone = Some(crate::zones::Zone {
        shape: crate::zones::ZoneShape::Box {
            size: [20.0, 20.0],
            offset: [0.0, 0.0],
        },
        area: Some(Box::new(crate::areas::ZoneArea::new(
            crate::areas::What::Gravity,
        ))),
        ..Default::default()
    });
    let load = crate_at(&mut world, "Load", [3.0, 0.0]);
    let said = played(
        &mut world,
        fan,
        r#"
    init {
        entity.areaWay: [0, 10];
        entity.areaStrength: 2;
        print(entity.areaOn, entity.areaWay, entity.areaStrength, entity.feltGravity());
        after 0.5 {
            entity.areaWay: [0, 0];
            Array(Entity) pushed: World.blast([0, 0], 30, 5);
            print(pushed.count(), pushed[0].moving.x > 1, pushed[0].underwater());
            entity.areaOn: false;
        }
    }
"#,
        40,
    );
    let first = "true [0.0, 10.0] 2.0 [0.0, -50.0]";
    assert_eq!(said, [first, "1 true 0.0"]);
    assert!(place(&world, load)[0] > 3.05);
}

#[test]
fn two_side_by_side_told_to_meet_again_do_at_once() {
    let mut world = World::default();
    world.set_gravity([0.0, 0.0]);
    let one = crate_at(&mut world, "One", [0.0, 0.0]);
    let two = crate_at(&mut world, "Two", [1.05, 0.0]);
    for id in [one, two] {
        let body = world.get_mut(id).unwrap().body.as_mut().unwrap();
        body.sleeps = false;
    }
    world.set_never_meet(one, two, true);
    run(&mut world, 10);
    world.set_never_meet(one, two, false);
    world.set_speed(one, Some([0.5, 0.0]), None, PER_UNIT);
    let mut deepest = 0.0_f32;
    for _ in 0..30 {
        run(&mut world, 1);
        let gap = place(&world, two)[0] - place(&world, one)[0] - 1.0;
        deepest = deepest.min(gap);
    }
    assert!(deepest > -0.02, "{deepest} into each other");
}

#[test]
fn the_last_body_s_end_is_told_whatever_is_asked_before_the_next_tick() {
    let mut world = World::default();
    floor(&mut world);
    let one = crate_at(&mut world, "Crate", [0.0, 0.0]);
    let begun = run(&mut world, 5);
    assert!(begun.iter().any(|h| matches!(h, Happened::Touched(..))));
    world.despawn(one);
    // Any question of the physics takes in what's gone.
    world.ask_body(one, PER_UNIT, &Ask::Rest(false));
    let ended = run(&mut world, 1);
    assert!(
        ended.iter().any(|h| matches!(h, Happened::Parted(..))),
        "{ended:?}"
    );
}

#[test]
fn what_touched_in_a_saved_game_isn_t_told_again_and_parts_once() {
    for (settled, asleep) in [(4, false), (120, true)] {
        let mut world = World::default();
        tiled(&mut world);
        let low = crate_at(&mut world, "Low", [0.5, 0.0]);
        let high = crate_at(&mut world, "High", [0.5, 1.0]);
        run(&mut world, settled);
        assert_eq!(
            world.get(low).unwrap().body.as_ref().unwrap().asleep,
            asleep
        );
        let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
        let (mut back, ids) = crate::level::read_numbered(&text).unwrap();
        let rules = crate::starting::Rules {
            looks: crate::look_files::Looks::default(),
            steepest_slope: 50.0,
            gravity: crate::world::GRAVITY,
            full_movement: true,
            materials: crate::materials::Materials::default(),
            drawing: crate::drawing::Drawing::default(),
        };
        back.start_saved(&rules, 0.0, None);
        let now = |id| ids[order.iter().position(|o| *o == id).unwrap()];
        let told = |all: Vec<Happened>| -> Vec<Happened> {
            let mine = |h: &Happened| matches!(h, Happened::Touched(..) | Happened::Parted(..));
            all.into_iter().filter(mine).collect()
        };
        assert_eq!(told(run(&mut back, 10)), [], "{settled}");
        assert_eq!(back.touching(now(low)).len(), 2, "{settled}");
        back.despawn(now(high));
        let all = told(run(&mut back, 1));
        assert_eq!(all.len(), 1, "{settled}: {all:?}");
        *back.place_mut(now(low)).unwrap() = Transform::at([0.5, 5.0]);
        let all = told(run(&mut back, 1));
        assert_eq!(all.len(), 1, "{settled}: {all:?}");
    }
}

#[test]
fn ground_of_tiles_is_touched_once_however_far_something_goes_along_it() {
    let mut world = World::default();
    let ground = tiled(&mut world);
    let one = crate_at(&mut world, "One", [-0.5, 0.0]);
    let told = |all: Vec<Happened>| -> Vec<Happened> {
        let mine = |h: &Happened| matches!(h, Happened::Touched(..) | Happened::Parted(..));
        all.into_iter().filter(mine).collect()
    };
    let mut all = told(run(&mut world, 5));
    for _ in 0..240 {
        world.set_speed(one, Some([8.0, 0.0]), None, PER_UNIT);
        all.extend(told(run(&mut world, 1)));
    }
    assert!(place(&world, one)[0] > 25.0);
    assert_eq!(all, [Happened::Touched(one, ground)]);
    // Its tiles all dug away, it's parted from them, once.
    let tiles = world.get_mut(ground).unwrap().tiles.as_mut().unwrap();
    for x in -40..40 {
        tiles.set((x, -1), None);
    }
    let ended = told(run(&mut world, 5));
    assert_eq!(ended, [Happened::Parted(one, ground)]);
}

#[test]
fn landing_on_two_squares_of_tiles_is_one_hit_as_hard_as_on_one() {
    let mut knocks = Vec::new();
    for x in [5.5, 0.0] {
        let mut world = World::default();
        tiled(&mut world);
        crate_at(&mut world, "One", [x, 3.0]);
        let hits: Vec<f32> = run(&mut world, 40)
            .into_iter()
            .filter_map(|h| match h {
                Happened::Bumped { knock, .. } => Some(knock),
                _ => None,
            })
            .collect();
        assert_eq!(hits.len(), 1, "at {x}: {hits:?}");
        knocks.extend(hits);
    }
    assert!((knocks[0] - knocks[1]).abs() < 0.5, "{knocks:?}");
}

#[test]
fn a_touch_is_heard_from_when_its_linked_until_its_unlinked() {
    let mut world = World::default();
    floor(&mut world);
    let one = crate_at(&mut world, "One", [0.0, 0.1]);
    let code = r#"
    Array(string) heard: [];
    init {
        after 0.5 { entity.moving: [0, 5]; }
        after 1.0 { link entity.Touched: touched; entity.moving: [0, 5]; }
        after 1.5 { unlink entity.Touched: touched; entity.moving: [0, 5]; }
        after 2.0 { link entity.Touched: touched; entity.moving: [0, 5]; }
        after 2.5 { entity.moving: [0, 5]; }
    }
    method touched(Entity other) { print("touched"); }
"#;
    let said = played(&mut world, one, code, 180);
    assert_eq!(said, ["touched", "touched", "touched"]);
}

#[test]
fn why_two_don_t_touch_knows_of_joints_carrying_and_a_child_that_falls_by_itself() {
    let mut world = World::default();
    floor(&mut world);
    let cart = crate_at(&mut world, "Cart", [0.0, 0.0]);
    let wheel = crate_at(&mut world, "Wheel", [0.2, 0.2]);
    let joint = crate::joints::Joint {
        to: Some(cart),
        ..crate::joints::Joint::new(crate::joints::Is::Weld)
    };
    world.get_mut(wheel).unwrap().joint = Some(Box::new(joint));
    run(&mut world, 2);
    let words = world.why_apart(cart, wheel, PER_UNIT);
    assert!(words.contains("joined"), "{words}");
    let me = world.spawn("Me", Transform::at([9.0, 0.0]));
    world.get_mut(me).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let load = crate_at(&mut world, "Load", [9.0, 0.5]);
    world.carry(me, load, [0.0, 0.5]).unwrap();
    run(&mut world, 2);
    let words = world.why_apart(me, load, PER_UNIT);
    assert!(words.contains("carries"), "{words}");
    // A child with a body of its own lies on its parent as on anything.
    let shelf = crate_at(&mut world, "Shelf", [-9.0, 0.0]);
    let vase = crate_at(&mut world, "Vase", [0.0, 1.5]);
    world.set_parent(vase, Some(shelf)).unwrap();
    let words = world.why_apart(shelf, vase, PER_UNIT);
    assert!(words.contains("units apart"), "{words}");
    run(&mut world, 60);
    assert!((place(&world, vase)[1] - 1.0).abs() < 0.02);
    let words = world.why_apart(shelf, vase, PER_UNIT);
    assert!(words.contains("touching"), "{words}");
}
