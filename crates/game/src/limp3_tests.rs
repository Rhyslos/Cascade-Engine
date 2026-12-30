use super::*;
use crate::character3::{Character3, Goes3};
use crate::in3d::Shape3;
use crate::reaching3::tests::{add, bone, hero, near};

const TICK: f32 = 1.0 / 60.0;

fn go(world: &mut World, ticks: usize) {
    world.tick = TICK;
    for _ in 0..ticks {
        world.step_moves3(TICK);
        world.hold_limbs3(TICK);
        world.step_bodies3(TICK);
        world.follow_limbs3(TICK);
        world.reach3(TICK);
    }
}

fn block(world: &mut World, size: V3, at: V3) -> EntityId {
    let shape = Shape3 {
        size,
        ..Shape3::default()
    };
    let is = In3d {
        shape: Some(shape),
        collider: Some(Collider3::default()),
        ..In3d::at(at)
    };
    add(world, is)
}

/// Someone on their feet on a floor, as a character is, going so fast.
fn someone(moving: V3) -> (World, EntityId) {
    let (mut world, id) = hero([0.0; 3]);
    let character = Character3 {
        going: Some(Goes3 {
            ground: true,
            moving,
            ..Goes3::default()
        }),
        ..Character3::default()
    };
    world.get_mut(id).unwrap().in3d.as_mut().unwrap().character = Some(Box::new(character));
    block(&mut world, [40.0, 1.0, 40.0], [0.0, -1.0, 0.0]);
    (world, id)
}

fn limbs(world: &World, id: EntityId) -> Vec<EntityId> {
    let limp = world.limp_of3(id).into_iter();
    limp.flat_map(|l| &l.limbs).filter_map(|l| l.body).collect()
}

#[test]
fn someone_goes_limp_where_they_stand_and_falls_down_flat() {
    let (mut world, id) = someone([0.0, 0.0, 3.0]);
    go(&mut world, 2);
    let names = ["Head", "LeftHand", "RightFoot", "Hips"];
    let was = names.map(|name| bone(&world, id, name));
    world.go_limp3(id, Which::All, 0.0, None).unwrap();
    assert!(world.is_limp3(id));
    for (name, was) in names.iter().zip(was) {
        let now = bone(&world, id, name);
        assert!(
            near(now, was, 1.0e-3),
            "{name} with no jump: {was:?} {now:?}"
        );
    }
    let limbs = limbs(&world, id);
    assert!(limbs.len() >= 12, "{}", limbs.len());
    go(&mut world, 1);
    let speed = world.in3d(limbs[0]).unwrap().body.as_ref().unwrap();
    let speed = speed.going.unwrap().moving;
    assert!(speed[2] > 2.0, "it goes on as it went: {speed:?}");
    // Its legs are as long as ever, all the way down.
    let mut most = 0.0_f32;
    for _ in 0..300 {
        go(&mut world, 1);
        let [knee, foot] = ["LeftShin", "LeftFoot"].map(|name| bone(&world, id, name));
        most = most.max((length(along(knee, foot, -1.0)) - 0.4504).abs());
    }
    assert!(most < 0.03, "{most}");
    let head = bone(&world, id, "Head");
    assert!(head[1] < 0.5, "{head:?}");
    let hips = bone(&world, id, "Hips");
    assert!((-0.05..0.35).contains(&hips[1]), "{hips:?}");
    // Who it is came along.
    let at = world.place3(id).unwrap().at;
    assert!(
        (at[2] - hips[2]).abs() < 0.05 && at[1].abs() < 0.2,
        "{at:?}"
    );
    let still = |id: &EntityId| {
        let body = world.in3d(*id).unwrap().body.as_ref().unwrap();
        length(body.going.unwrap().moving) < 0.05
    };
    assert!(limbs.iter().all(still), "it lies still after five seconds");
}

#[test]
fn knees_and_elbows_fold_only_one_way() {
    let (mut world, id) = someone([0.0; 3]);
    go(&mut world, 1);
    world.go_limp3(id, Which::All, 0.0, None).unwrap();
    for ticks in 0..240 {
        go(&mut world, 1);
        let moves = world.moves3(id).unwrap().clone();
        let places = moves.skeleton.places(&world.pose3(id, 0.0).unwrap());
        for side in ["Left", "Right"] {
            let [leg, shin] = ["Leg", "Shin"].map(|name| {
                let n = moves.bone(&format!("{side}{name}")).unwrap();
                rows_turn(&places[n])
            });
            let folds = seen_from(&shin, &leg).turn([0.0, -1.0, 0.0]);
            let angle = (-folds[2]).atan2(-folds[1]).to_degrees();
            assert!((-12.0..150.0).contains(&angle), "{ticks} {side}: {angle}");
            assert!(folds[0].abs() < 0.15, "{ticks} {side} aside: {folds:?}");
        }
    }
}

#[test]
fn an_arm_hangs_limp_while_the_rest_stands() {
    let (mut world, id) = someone([0.0; 3]);
    go(&mut world, 1);
    world
        .go_limp3(id, Which::From("LeftArm"), 0.0, None)
        .unwrap();
    assert!(world.limb3(id, "LeftHand").is_some());
    assert!(world.limb3(id, "RightHand").is_none());
    go(&mut world, 240);
    let hand = bone(&world, id, "LeftHand");
    let shoulder = bone(&world, id, "LeftArm");
    assert!(near(shoulder, [-0.2, 1.5, 0.0], 0.02), "{shoulder:?}");
    assert!(hand[1] < 1.1, "it hangs: {hand:?}");
    let right = bone(&world, id, "RightHand");
    assert!(near(right, [0.8, 1.5, 0.0], 1.0e-3), "{right:?}");
    assert!(world.get_up3(id, 0.4, [None, None]));
    go(&mut world, 40);
    let hand = bone(&world, id, "LeftHand");
    assert!(near(hand, [-0.8, 1.5, 0.0], 1.0e-3), "{hand:?}");
    assert!(limbs(&world, id).is_empty());
    assert!(world.limp_of3(id).is_none());
}

#[test]
fn a_blow_staggers_and_wears_off() {
    let (mut world, id) = someone([0.0; 3]);
    go(&mut world, 1);
    let was = bone(&world, id, "Head");
    world.stagger3(id, "Head", [0.0, 0.0, -0.03], 0.6).unwrap();
    let mut most = 0.0_f32;
    for _ in 0..36 {
        go(&mut world, 1);
        most = most.max(length(along(bone(&world, id, "Head"), was, -1.0)));
    }
    assert!((0.05..0.8).contains(&most), "{most}");
    go(&mut world, 60);
    let now = bone(&world, id, "Head");
    assert!(near(now, was, 1.0e-3), "{now:?}");
    assert!(!world.is_limp3(id));
    let feet = bone(&world, id, "LeftFoot");
    assert!(
        near(feet, [-0.1, 0.1, 0.0], 0.01),
        "its feet stay: {feet:?}"
    );
}

#[test]
fn someone_gets_up_where_they_lie_once_theres_room() {
    let (mut world, id) = someone([0.0, 0.0, 4.0]);
    go(&mut world, 1);
    world.go_limp3(id, Which::All, 0.0, None).unwrap();
    go(&mut world, 200);
    let lies = bone(&world, id, "Hips");
    // Under a table there's no room.
    let table = block(&mut world, [4.0, 0.2, 4.0], [lies[0], 0.9, lies[2]]);
    assert!(!world.get_up3(id, 0.5, [None, None]));
    assert!(world.is_limp3(id));
    world.despawn(table);
    go(&mut world, 1);
    let was = bone(&world, id, "Head");
    assert!(world.get_up3(id, 0.5, [None, None]));
    let now = bone(&world, id, "Head");
    assert!(near(now, was, 1.0e-2), "with no jump: {was:?} {now:?}");
    go(&mut world, 40);
    let head = bone(&world, id, "Head");
    assert!(head[1] > 1.7, "{head:?}");
    let at = world.place3(id).unwrap().at;
    assert!((at[0] - lies[0]).abs() < 0.05 && (at[2] - lies[2]).abs() < 0.05);
    let character = world.in3d(id).unwrap().character.as_ref().unwrap();
    assert!(!character.going.unwrap().limp, "it walks again");
}

#[test]
fn a_saved_game_keeps_someone_limp_as_they_lie() {
    let (mut world, id) = someone([0.0, 0.0, 4.0]);
    go(&mut world, 1);
    world.go_limp3(id, Which::All, 0.0, None).unwrap();
    go(&mut world, 30);
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    assert!(!text.contains("OneHead"), "no limb's kept as an entity");
    let (mut again, ids) = crate::level::read_numbered(&text).unwrap();
    again.set_shells(&world.shells().clone());
    let one = ids[order.iter().position(|o| *o == id).unwrap()];
    assert!(again.is_limp3(one));
    go(&mut world, 60);
    go(&mut again, 60);
    assert!(!limbs(&again, one).is_empty());
    let [a, b] = [bone(&world, id, "Head"), bone(&again, one, "Head")];
    assert!(near(a, b, 0.6), "{a:?} {b:?}");
}

fn rubs(world: &World, id: EntityId) -> Vec<Option<[f32; 2]>> {
    let limbs = limbs(world, id).into_iter();
    let joint = |limb| world.get(limb).unwrap().joint.as_ref()?.motor;
    limbs.map(joint).collect()
}

#[test]
fn someone_with_a_limp_arm_falls_as_loosely_as_anyone() {
    let (mut world, id) = someone([0.0; 3]);
    let (mut other, one) = someone([0.0; 3]);
    go(&mut world, 1);
    go(&mut other, 121);
    world
        .go_limp3(id, Which::From("LeftArm"), 0.0, None)
        .unwrap();
    go(&mut world, 120);
    for (world, id) in [(&mut world, id), (&mut other, one)] {
        world.go_limp3(id, Which::All, 0.0, None).unwrap();
        go(world, 60);
    }
    assert_eq!(rubs(&world, id), rubs(&other, one));
    go(&mut world, 60);
    go(&mut other, 60);
    assert_eq!(rubs(&world, id), rubs(&other, one));
}

#[test]
fn someone_who_lies_still_lies_still_in_a_saved_game() {
    let (mut world, id) = someone([0.0, 0.0, 4.0]);
    go(&mut world, 1);
    world.go_limp3(id, Which::All, 0.0, None).unwrap();
    go(&mut world, 300);
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut again, ids) = crate::level::read_numbered(&text).unwrap();
    again.set_shells(&world.shells().clone());
    let one = ids[order.iter().position(|o| *o == id).unwrap()];
    let was = bone(&world, id, "Head");
    go(&mut again, 60);
    assert_eq!(rubs(&again, one), rubs(&world, id));
    let now = bone(&again, one, "Head");
    assert!(near(now, was, 0.01), "{was:?} {now:?}");
}

#[test]
fn limbs_go_with_the_model_theyre_of() {
    let (mut world, model) = hero([0.0; 3]);
    block(&mut world, [40.0, 1.0, 40.0], [0.0, -1.0, 0.0]);
    let walker = In3d {
        character: Some(Box::default()),
        ..In3d::at([0.0; 3])
    };
    let walker = add(&mut world, walker);
    world.set_parent(model, Some(walker)).unwrap();
    go(&mut world, 1);
    world.go_limp3(walker, Which::All, 0.0, None).unwrap();
    go(&mut world, 5);
    let limbs = limbs(&world, model);
    assert!(!limbs.is_empty());
    world.despawn(model);
    go(&mut world, 2);
    assert!(limbs.iter().all(|limb| !world.lives(*limb)));
    let character = world.in3d(walker).unwrap().character.as_ref().unwrap();
    assert!(!character.going.unwrap().limp, "it walks on without one");
}

#[test]
fn limbs_that_are_nowhere_are_refused() {
    let (mut world, id) = someone([0.0; 3]);
    go(&mut world, 1);
    world.go_limp3(id, Which::All, 0.0, None).unwrap();
    let is = world.get_mut(id).unwrap().in3d.as_mut().unwrap();
    assert_eq!(crate::in3d::problem(is), None);
    let playing = is.model.as_mut().unwrap().playing.as_mut().unwrap();
    playing.limp.as_mut().unwrap().limbs[2].at[1] = f32::NAN;
    let why = crate::in3d::problem(is).unwrap();
    assert!(why.contains("limbs"), "{why}");
}

#[test]
fn twenty_fall_down_some_stairs_and_lie_still() {
    let (mut world, first) = someone([0.0; 3]);
    for step in 0..12 {
        let (high, at) = (0.2 * step as f32, step as f32 * 0.3);
        block(&mut world, [12.0, high + 0.2, 0.3], [0.0, 0.0, at]);
    }
    block(&mut world, [12.0, 2.6, 4.0], [0.0, 0.0, 5.5]);
    let is = world.in3d(first).unwrap().clone();
    let mut all = Vec::new();
    for n in 0..20 {
        let is = In3d {
            position: [(n % 5) as f32 * 2.0 - 4.0, 2.6, 4.0 + (n / 5) as f32 * 0.9],
            turn: [0.0, 180.0 + 20.0 * n as f32, 0.0],
            ..is.clone()
        };
        all.push(add(&mut world, is));
    }
    go(&mut world, 1);
    for (n, id) in all.iter().enumerate() {
        world.go_limp3(*id, Which::All, 0.0, None).unwrap();
        for limb in limbs(&world, *id) {
            world.set_speed3(limb, Some([0.0, 0.0, -3.0 - 0.1 * n as f32]), None);
        }
    }
    let start = std::time::Instant::now();
    go(&mut world, 60 * 8);
    let took = start.elapsed().as_secs_f32() * 1000.0 / 480.0;
    println!("{took} ms a tick");
    let awake = all.iter().filter(|id| {
        limbs(&world, **id).iter().any(|limb| {
            let body = world.in3d(*limb).unwrap().body.as_ref().unwrap();
            !body.going.unwrap().asleep
        })
    });
    assert_eq!(awake.count(), 0, "all lie still in eight seconds");
    let low = all.iter().map(|id| bone(&world, *id, "Hips")[1]);
    let low = low.fold(f32::MAX, f32::min);
    assert!(low > -0.1, "none is through the floor: {low}");
}

#[test]
fn someone_who_lies_still_is_left_alone_till_something_happens() {
    let (mut world, id) = someone([0.0, 0.0, 1.0]);
    go(&mut world, 2);
    world.go_limp3(id, Which::All, 0.0, None).unwrap();
    go(&mut world, 900);
    assert!(world.lies_still3(id));
    let (stamp, bones) = (world.stamp3(id), world.bones3(id));
    let place = world.place3(id);
    go(&mut world, 60);
    assert_eq!(world.stamp3(id), stamp, "nothing's done for it");
    // Were all of it worked out anew it'd be just the same.
    world.playing3(id).unwrap().limp.as_mut().unwrap().lies = None;
    go(&mut world, 1);
    assert_ne!(world.stamp3(id), stamp);
    assert_eq!((world.bones3(id), world.place3(id)), (bones.clone(), place));
    // A blow has it go on.
    let limb = world.limb3(id, "Hips").unwrap();
    let hits = crate::body_calls3::Hits::Once;
    world.knock3(limb, [0.0, 0.3, 0.2], None, hits);
    go(&mut world, 10);
    assert!(!world.lies_still3(id));
    assert_ne!(world.bones3(id), bones);
    go(&mut world, 900);
    assert!(world.lies_still3(id));
    // Moved by code, its character comes back to where its limbs are.
    let at = world.place3(id).unwrap().at;
    world.get_mut(id).unwrap().in3d.as_mut().unwrap().position[0] += 3.0;
    go(&mut world, 1);
    assert!(near(world.place3(id).unwrap().at, at, 0.01));
    assert!(world.get_up3(id, 0.2, [None, None]));
    go(&mut world, 60);
    assert!(!world.is_limp3(id) && world.limp_of3(id).is_none());
}
