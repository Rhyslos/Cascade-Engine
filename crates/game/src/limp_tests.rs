use super::*;
use crate::skeletons::Bone;

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

/// Someone standing: a body from the hips up, a head, arms and legs.
pub(crate) fn person() -> Skeleton {
    let bone = |name: &str, parent: Option<&str>, joint: [f32; 2], length: f32, turn: f32| Bone {
        parent: parent.map(str::to_string),
        joint,
        length,
        turn,
        ..Bone::new(name, None)
    };
    Skeleton {
        bones: vec![
            bone("Body", None, [0.0, 16.0], 12.0, 90.0),
            bone("Head", Some("Body"), [12.0, 0.0], 7.0, 0.0),
            bone("ArmL", Some("Body"), [11.0, 1.0], 6.0, 150.0),
            bone("HandL", Some("ArmL"), [6.0, 0.0], 6.0, 10.0),
            bone("ArmR", Some("Body"), [11.0, -1.0], 6.0, -150.0),
            bone("HandR", Some("ArmR"), [6.0, 0.0], 6.0, -10.0),
            bone("LegL", None, [-2.0, 16.0], 8.0, -95.0),
            bone("FootL", Some("LegL"), [8.0, 0.0], 8.0, 5.0),
            bone("LegR", None, [2.0, 16.0], 8.0, -85.0),
            bone("FootR", Some("LegR"), [8.0, 0.0], 8.0, -5.0),
        ],
        clips: Vec::new(),
    }
}

fn floor(world: &mut World) {
    let id = world.spawn("Floor", Transform::at([0.0, -0.5]));
    world.get_mut(id).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [200.0, 1.0],
        offset: [0.0, 0.0],
    }));
}

fn stood(world: &mut World, at: [f32; 2], flip_x: bool) -> EntityId {
    let id = world.spawn(
        "Person",
        Transform {
            flip_x,
            ..Transform::at(at)
        },
    );
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider::solid(Shape::Box {
        size: [0.6, 1.9],
        offset: [0.0, 0.95],
    }));
    entity.character = Some(Box::default());
    entity.skeleton = Some(Box::new(crate::skeletons::OnEntity {
        file: "person".to_string(),
        ..Default::default()
    }));
    id
}

fn tick(world: &mut World, skeleton: &Skeleton) {
    let of = |_: &str| Some(skeleton);
    world.hold_limbs(&of, 0.0, PER_UNIT);
    world.step_bodies(TICK, PER_UNIT);
    world.follow_limbs(&of, 0.0, TICK, PER_UNIT);
}

fn pose(world: &World, id: EntityId, skeleton: &Skeleton) -> Vec<Stands> {
    let on = world.get(id).unwrap().skeleton.as_deref().unwrap();
    let placed = world.world_transform(id).unwrap();
    let pose = skeleton.pose_by_bone(on.turns_by_bone(skeleton, 0.0));
    pose.iter().map(|b| stands(&placed, PER_UNIT, b)).collect()
}

fn go(world: &mut World, id: EntityId, skeleton: &Skeleton, which: Which, stiff: f32) -> bool {
    world.go_limp(id, skeleton, which, (stiff, None), 0.0, PER_UNIT)
}

#[test]
fn going_limp_starts_from_just_the_pose_it_had_mirrored_or_not() {
    let skeleton = person();
    for flip_x in [false, true] {
        let mut world = World::default();
        let id = stood(&mut world, [3.0, 5.0], flip_x);
        let before = pose(&world, id, &skeleton);
        assert!(go(&mut world, id, &skeleton, Which::All, 0.0));
        let after = pose(&world, id, &skeleton);
        for (n, (a, b)) in before.iter().zip(&after).enumerate() {
            let far = crate::world::length([a.start[0] - b.start[0], a.start[1] - b.start[1]]);
            assert!(
                far < 0.001 && near_nought(a.angle - b.angle).abs() < 0.01,
                "{n} {a:?} {b:?}"
            );
        }
        for _ in 0..90 {
            tick(&mut world, &skeleton);
            // The bones are drawn where the limbs are.
            for (bone, drawn) in skeleton.bones.iter().zip(pose(&world, id, &skeleton)) {
                let limb = world.limb(id, &bone.name).unwrap();
                let at = world.world_transform(limb).unwrap();
                let far = crate::world::length([
                    at.position[0] - drawn.start[0],
                    at.position[1] - drawn.start[1],
                ]);
                assert!(far < 0.15, "{} {far}", bone.name);
                let off = near_nought(at.rotation.to_degrees() - drawn.angle);
                assert!(off.abs() < 0.5, "{} {off}", bone.name);
            }
        }
    }
}

#[test]
fn twenty_fall_and_sleep_in_three_seconds() {
    let skeleton = person();
    let mut world = World::default();
    floor(&mut world);
    let all: Vec<EntityId> = (0..20)
        .map(|n| {
            stood(
                &mut world,
                [n as f32 * 3.0 - 30.0, (n % 3) as f32],
                n % 2 == 0,
            )
        })
        .collect();
    for (n, id) in all.iter().enumerate() {
        assert!(go(&mut world, *id, &skeleton, Which::All, 0.0));
        let head = world.limb(*id, "Head").unwrap();
        world.knock(head, [n as f32 % 5.0 - 2.0, 0.5], None, PER_UNIT);
    }
    let awake = |world: &World| {
        let limbs = world.iter().filter(|(_, e)| e.body.is_some());
        limbs
            .filter(|(_, e)| !e.body.as_ref().unwrap().asleep)
            .count()
    };
    for _ in 0..180 {
        tick(&mut world, &skeleton);
    }
    // A hand left hanging may swing a little longer.
    assert!(awake(&world) <= 40, "{} of 200 limbs", awake(&world));
    for _ in 0..180 {
        tick(&mut world, &skeleton);
    }
    assert!(awake(&world) <= 10, "{} of 200 limbs", awake(&world));
    for id in &all {
        let head = world.limb(*id, "Head").unwrap();
        let [_, y] = world.world_transform(head).unwrap().position;
        assert!((0.0..1.6).contains(&y), "it lies down: {y}");
    }
}

#[test]
fn an_arm_goes_limp_while_the_rest_goes_on_and_a_stiff_one_comes_back() {
    let skeleton = person();
    let mut world = World::default();
    let id = stood(&mut world, [0.0, 0.0], false);
    assert!(go(&mut world, id, &skeleton, Which::From("ArmL"), 0.0));
    assert!(world.limb(id, "HandL").is_some() && world.limb(id, "Body").is_none());
    let hand = world.limb(id, "HandL").unwrap();
    world.knock(hand, [2.0, 0.0], None, PER_UNIT);
    for n in 0..60 {
        // It walks: the arm's shoulder goes with it.
        world.place_mut(id).unwrap().position[0] = n as f32 * 0.05;
        tick(&mut world, &skeleton);
    }
    let arm = world
        .world_transform(world.limb(id, "ArmL").unwrap())
        .unwrap();
    let shoulder = pose(&world, id, &skeleton)[2].start;
    let far = crate::world::length([arm.position[0] - shoulder[0], arm.position[1] - shoulder[1]]);
    assert!(far < 0.12, "{far}");
    assert!(world.get(id).unwrap().collider.as_ref().unwrap().on);
    assert!(!go(&mut world, id, &skeleton, Which::From("Tail"), 0.0));

    // Stiff, a knock bends it, and it comes back to its pose.
    let mut world = World::default();
    let id = stood(&mut world, [0.0, 0.0], false);
    let made = pose(&world, id, &skeleton)[1].angle;
    assert!(world.go_limp(
        id,
        &skeleton,
        Which::About("Head"),
        (0.6, Some(1.0)),
        0.0,
        PER_UNIT
    ));
    let head = world.limb(id, "Head").unwrap();
    world.knock(head, [1.5, 0.0], None, PER_UNIT);
    let mut bent = 0.0_f32;
    for _ in 0..50 {
        tick(&mut world, &skeleton);
        bent = bent.max(near_nought(pose(&world, id, &skeleton)[1].angle - made).abs());
    }
    assert!(bent > 8.0, "it's knocked back: {bent}");
    let now = near_nought(pose(&world, id, &skeleton)[1].angle - made);
    assert!(now.abs() < 6.0, "and comes back: {now}");
    for _ in 0..60 {
        tick(&mut world, &skeleton);
    }
    assert!(
        !world.is_limp(id)
            && world
                .get(id)
                .unwrap()
                .skeleton
                .as_ref()
                .unwrap()
                .limp
                .is_none()
    );
    assert_eq!(world.iter().count(), 1, "its limbs are gone");
}

#[test]
fn it_gets_up_where_it_lies_smoothly() {
    let skeleton = person();
    let mut world = World::default();
    floor(&mut world);
    let id = stood(&mut world, [0.0, 1.0], false);
    go(&mut world, id, &skeleton, Which::All, 0.0);
    let body = world.limb(id, "Body").unwrap();
    world.knock(body, [4.0, 1.0], None, PER_UNIT);
    for _ in 0..180 {
        tick(&mut world, &skeleton);
    }
    assert!(!world.get(id).unwrap().character.as_ref().unwrap().on);
    let mut last = pose(&world, id, &skeleton);
    assert!(world.get_up(id, 0.6, PER_UNIT));
    for _ in 0..45 {
        tick(&mut world, &skeleton);
        let now = pose(&world, id, &skeleton);
        for (a, b) in last.iter().zip(&now) {
            let by = crate::world::length([a.start[0] - b.start[0], a.start[1] - b.start[1]]);
            assert!(by < 0.35, "nothing jumps: {by}");
        }
        last = now;
    }
    let entity = world.get(id).unwrap();
    assert!(entity.character.as_ref().unwrap().on && entity.collider.as_ref().unwrap().on);
    let [_, y] = world.world_transform(id).unwrap().position;
    assert!(y.abs() < 0.1, "on its feet: {y}");
    assert!(near_nought(last[0].angle - 90.0).abs() < 0.1);
}

#[test]
fn limp_goes_on_in_a_saved_game_and_limbs_go_with_their_owner() {
    let skeleton = person();
    let mut world = World::default();
    floor(&mut world);
    let id = stood(&mut world, [0.0, 0.0], true);
    go(&mut world, id, &skeleton, Which::All, 0.3);
    for _ in 0..20 {
        tick(&mut world, &skeleton);
    }
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut back, ids) = crate::level::read_numbered(&text).unwrap();
    let now = ids[order.iter().position(|o| *o == id).unwrap()];
    assert!(back.is_limp(now));
    let (a, b) = (pose(&world, id, &skeleton), pose(&back, now, &skeleton));
    assert!(
        a.iter()
            .zip(&b)
            .all(|(a, b)| (a.start[0] - b.start[0]).abs() < 0.001)
    );
    for _ in 0..60 {
        tick(&mut back, &skeleton);
    }
    assert!(back.is_limp(now));
    back.despawn(now);
    tick(&mut back, &skeleton);
    assert_eq!(back.iter().count(), 1);
}

#[test]
fn someone_pushed_and_then_limp_goes_flying_and_isn_t_pushed_again_as_they_get_up() {
    let skeleton = person();
    let mut world = World::default();
    world.set_full_movement(true);
    floor(&mut world);
    let id = stood(&mut world, [0.0, 0.0], false);
    let frame = crate::input::Devices::default().sample(&crate::input::Actions::default());
    for _ in 0..10 {
        tick(&mut world, &skeleton);
        world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    }
    let character = |world: &mut World| world.get_mut(id).unwrap().character.clone().unwrap();
    let mut pushed = character(&mut world);
    pushed.push([-8.0, 6.0]);
    world.get_mut(id).unwrap().character = Some(pushed);
    go(&mut world, id, &skeleton, Which::All, 0.0);
    let limb = world.limb(id, "Body").unwrap();
    let [x, y] = world.speed_of(limb).unwrap().0;
    assert!(x < -7.0 && y > 5.0, "{x} {y}");
    world.get_up(id, 0.1, PER_UNIT);
    for _ in 0..12 {
        tick(&mut world, &skeleton);
    }
    let from = world.world_transform(id).unwrap().position[0];
    for _ in 0..30 {
        tick(&mut world, &skeleton);
        world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    }
    let to = world.world_transform(id).unwrap().position[0];
    assert!((to - from).abs() < 0.01, "pushed from {from} to {to}");
}

#[test]
fn someone_limp_goes_to_another_level_on_their_feet_and_takes_nothing_there_away() {
    let skeleton = person();
    let mut town = World::default();
    floor(&mut town);
    let id = stood(&mut town, [0.0, 0.0], false);
    go(&mut town, id, &skeleton, Which::All, 0.0);
    tick(&mut town, &skeleton);
    let mut house = World::default();
    for _ in 0..30 {
        floor(&mut house);
    }
    let count = house.iter().count();
    let made = house.arrive(&town, id);
    let here = made[&id];
    assert!(!house.is_limp(here));
    assert!(house.get(here).unwrap().collider.as_ref().unwrap().on);
    assert!(house.get(here).unwrap().character.as_ref().unwrap().on);
    house.get_up(here, 0.1, PER_UNIT);
    for _ in 0..30 {
        tick(&mut house, &skeleton);
    }
    assert_eq!(house.iter().count(), count + 1);
}

#[test]
fn arms_left_hanging_come_to_rest_and_whoever_sleeps_is_left_as_they_lie() {
    let skeleton = person();
    let mut world = World::default();
    floor(&mut world);
    let all: Vec<EntityId> = (0..30)
        .map(|n| stood(&mut world, [n as f32 * 1.2 - 18.0, 0.0], n % 2 == 0))
        .collect();
    for id in &all {
        assert!(go(&mut world, *id, &skeleton, Which::All, 0.0));
    }
    (0..360).for_each(|_| tick(&mut world, &skeleton));
    assert_eq!(world.body_counts().awake, 0);
    let of = |_: &str| Some(&skeleton);
    assert!(world.follow_limbs(&of, 0.0, TICK, PER_UNIT).is_empty());
    // Knocked, or put elsewhere, they go where their limbs go again.
    let limb = world.limb(all[3], "Head").unwrap();
    world.knock(limb, [2.0, 0.0], None, PER_UNIT);
    world.place_mut(all[5]).unwrap().position[0] += 1.0;
    let moved = world.follow_limbs(&of, 0.0, TICK, PER_UNIT);
    assert_eq!(moved, [all[3], all[5]]);
    let first = world.limb(all[5], "Body").unwrap();
    let at = world.world_transform(first).unwrap().position;
    let start = pose(&world, all[5], &skeleton)[0].start;
    assert!(crate::world::length([at[0] - start[0], at[1] - start[1]]) < 0.01);
}

#[test]
fn someone_limp_lies_on_the_crate_that_was_made_after_them() {
    let skeleton = person();
    let mut world = World::default();
    floor(&mut world);
    let id = stood(&mut world, [0.0, 1.0], false);
    let under = world.spawn("Crate", Transform::at([0.0, 0.0]));
    let entity = world.get_mut(under).unwrap();
    entity.collider = Some(Collider::solid(Shape::Box {
        size: [6.0, 1.0],
        offset: [0.0, 0.5],
    }));
    entity.body = Some(Box::default());
    go(&mut world, id, &skeleton, Which::All, 0.0);
    for _ in 0..120 {
        tick(&mut world, &skeleton);
    }
    let limb = world.limb(id, "Body").unwrap();
    let [_, y] = world.world_transform(limb).unwrap().position;
    assert!(y > 0.9, "he lies at {y}, in the crate");
}

#[test]
fn someone_limp_is_looked_back_at_as_they_lay() {
    let skeleton = person();
    let mut world = World::default();
    floor(&mut world);
    let id = stood(&mut world, [0.0, 0.0], false);
    let mut recorder = crate::recorder::Recorder::new(10, 60);
    let mut prints = Vec::new();
    for n in 1..=160 {
        tick(&mut world, &skeleton);
        match n {
            20 => assert!(go(&mut world, id, &skeleton, Which::All, 0.2)),
            110 => assert!(world.get_up(id, 0.5, PER_UNIT)),
            _ => {}
        }
        recorder.note(&mut world, n);
        prints.push(world.physics_print());
    }
    for n in [30, 60, 100, 115, 160] {
        let then = recorder.at(n, None).unwrap();
        assert_eq!(then.physics_print(), prints[n as usize - 1], "tick {n}");
    }
}

#[test]
fn an_arm_loosened_stays_loose_after_a_blow_and_a_blow_passes_after_loosening() {
    let skeleton = person();
    for blow_first in [false, true] {
        let mut world = World::default();
        let id = stood(&mut world, [0.0, 0.0], false);
        let blow = |world: &mut World| {
            let how = (0.6, Some(0.5));
            assert!(world.go_limp(id, &skeleton, Which::About("Head"), how, 0.0, PER_UNIT));
        };
        if blow_first {
            blow(&mut world);
        }
        assert!(go(&mut world, id, &skeleton, Which::From("ArmL"), 0.0));
        if !blow_first {
            tick(&mut world, &skeleton);
            blow(&mut world);
        }
        for _ in 0..90 {
            tick(&mut world, &skeleton);
        }
        assert!(world.limb(id, "Head").is_none() && world.limb(id, "Body").is_none());
        let arm = world.limb(id, "ArmL").expect("the arm's loose still");
        assert!(world.limb(id, "HandL").is_some());
        let at = world.world_transform(arm).unwrap().position;
        let shoulder = pose(&world, id, &skeleton)[2].start;
        let far = crate::world::length([at[0] - shoulder[0], at[1] - shoulder[1]]);
        assert!(far < 0.12, "{far}");
    }
}

#[test]
fn a_blow_leaves_who_lies_lying_and_finds_who_gets_up_on_their_feet() {
    let skeleton = person();
    let mut world = World::default();
    floor(&mut world);
    let id = stood(&mut world, [0.0, 0.0], false);
    go(&mut world, id, &skeleton, Which::All, 0.0);
    let stagger = |world: &mut World| {
        let how = (0.6, Some(0.5));
        world.go_limp(id, &skeleton, Which::About("Head"), how, 0.0, PER_UNIT)
    };
    for n in 0..180 {
        tick(&mut world, &skeleton);
        if n == 60 {
            assert!(stagger(&mut world));
        }
    }
    assert!(world.is_limp(id), "they lie as they did");
    assert!(world.get_up(id, 0.5, PER_UNIT));
    for _ in 0..10 {
        tick(&mut world, &skeleton);
    }
    assert!(stagger(&mut world));
    let on = |world: &World| {
        let entity = world.get(id).unwrap();
        entity.collider.as_ref().unwrap().on && entity.character.as_deref().unwrap().on
    };
    assert!(on(&world), "on their feet, struck");
    for _ in 0..90 {
        tick(&mut world, &skeleton);
    }
    assert!(on(&world) && !world.is_limp(id));
    let [_, y] = world.world_transform(id).unwrap().position;
    assert!(y.abs() < 0.05, "{y}");
}

#[test]
fn someone_limp_goes_on_falling_with_only_the_physics() {
    let skeleton = person();
    let mut world = World::default();
    floor(&mut world);
    let id = stood(&mut world, [0.0, 3.0], false);
    go(&mut world, id, &skeleton, Which::All, 0.0);
    let of = |_: &str| Some(&skeleton);
    for _ in 0..90 {
        world.step_alone(&of, 0.0, TICK, PER_UNIT);
    }
    let lies = pose(&world, id, &skeleton);
    assert!(lies.iter().all(|b| b.start[1] < 1.6), "{lies:?}");
}
