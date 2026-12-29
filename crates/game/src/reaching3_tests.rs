use super::*;
use crate::character3::{Character3, Goes3};
use crate::in3d::{Shape3, Shells};
use crate::model_is::ModelIs;
use crate::moves3::Moves3;
use crate::moves3::tests::have_all;
use crate::solid3::Collider3;
use crate::world::Transform;
use models::{Bone, STRAIGHT, Stand};
use std::sync::Arc;

const TICK: f32 = 1.0 / 60.0;

/// Someone two metres tall with straight legs and arms: hips one up, knees half
/// of that, feet a tenth.
pub(crate) fn body() -> Moves3 {
    let bone = |name: &str, on: Option<usize>, at: V3| Bone {
        name: name.into(),
        on,
        stands: Stand {
            at,
            ..Stand::default()
        },
    };
    let mut bones = vec![
        bone("Hips", None, [0.0, 1.0, 0.0]),
        bone("Spine", Some(0), [0.0, 0.5, 0.0]),
        bone("Neck", Some(1), [0.0, 0.2, 0.0]),
        bone("Head", Some(2), [0.0, 0.1, 0.0]),
    ];
    for (side, x) in [("Left", -1.0), ("Right", 1.0)] {
        let n = bones.len();
        bones.push(bone(&format!("{side}Leg"), Some(0), [0.1 * x, 0.0, 0.0]));
        bones.push(bone(&format!("{side}Shin"), Some(n), [0.0, -0.45, 0.02]));
        bones.push(bone(
            &format!("{side}Foot"),
            Some(n + 1),
            [0.0, -0.45, -0.02],
        ));
        bones.push(bone(&format!("{side}Arm"), Some(1), [0.2 * x, 0.0, 0.0]));
        bones.push(bone(
            &format!("{side}Elbow"),
            Some(n + 3),
            [0.3 * x, 0.0, 0.0],
        ));
        bones.push(bone(
            &format!("{side}Hand"),
            Some(n + 4),
            [0.3 * x, 0.0, 0.0],
        ));
    }
    let skeleton = Skeleton {
        bones,
        hooks: Vec::new(),
        root: STRAIGHT,
    };
    Moves3 {
        limbs: Limbs::of(&skeleton),
        skeleton,
        animations: Vec::new(),
        facts: Vec::new(),
    }
}

/// A level with them in it.
pub(crate) fn hero(place: V3) -> (World, EntityId) {
    let mut world = World::default();
    let floor = [[0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    let known = Known3 {
        called: "Hero".into(),
        worked: Default::default(),
        shell: Arc::new(crate::in3d::Shell3::new(models::Shell::new(vec![floor]))),
        is: Arc::new(ModelIs::default()),
        moves: Some(Arc::new(body())),
    };
    let shells: Shells = [("hero".to_string(), known)].into();
    world.set_shells(&Arc::new(shells));
    let model = crate::in3d::Model3 {
        file: "hero".into(),
        ..Default::default()
    };
    let id = add(
        &mut world,
        In3d {
            model: Some(model),
            ..In3d::at(place)
        },
    );
    (world, id)
}

pub(crate) fn add(world: &mut World, is: In3d) -> EntityId {
    let id = world.spawn("One", Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

pub(crate) fn near(a: V3, b: V3, by: f32) -> bool {
    length(along(a, b, -1.0)) < by
}

pub(crate) fn bone(world: &World, id: EntityId, name: &str) -> V3 {
    world.bone_place3(id, name).unwrap()
}

fn go(world: &mut World, ticks: usize) {
    (0..ticks).for_each(|_| world.step_tried3(TICK));
}

/// How long the two bones of a limb are, from where they are now.
fn longs(world: &World, id: EntityId, names: [&str; 3]) -> [f32; 2] {
    let [a, b, c] = names.map(|name| bone(world, id, name));
    [length(along(b, a, -1.0)), length(along(c, b, -1.0))]
}

#[test]
fn its_limbs_are_found_by_their_names_and_its_page_says_otherwise() {
    let moves = body();
    let names = |all: &[usize]| -> Vec<String> {
        let all = all.iter();
        all.map(|n| moves.skeleton.bones[*n].name.clone()).collect()
    };
    let is = Reaches::default();
    let feet = moves.limbs.feet_as(&moves.skeleton, &is);
    assert_eq!(names(&feet), ["LeftFoot", "RightFoot"]);
    let head = moves.limbs.head_as(&moves.skeleton, &is).unwrap();
    assert_eq!(names(&[head]), ["Head"]);
    let is = Reaches {
        right_foot: "RightHand".into(),
        head: "Spine".into(),
        ..is
    };
    let feet = moves.limbs.feet_as(&moves.skeleton, &is);
    assert_eq!(names(&feet), ["LeftFoot", "RightHand"]);
    let head = moves.limbs.head_as(&moves.skeleton, &is).unwrap();
    assert_eq!(names(&[head]), ["Spine"]);
    assert_eq!(
        toml::to_string(&ModelIs::default())
            .unwrap()
            .find("reaches"),
        None,
        "nothing's kept of what's as made"
    );
}

#[test]
fn a_hand_reaches_for_a_place_and_goes_back() {
    let (mut world, id) = hero([5.0, 0.0, 0.0]);
    let rest = bone(&world, id, "RightHand");
    assert!(near(rest, [5.8, 1.5, 0.0], 1.0e-4), "{rest:?}");
    let to = [5.3, 1.3, 0.4];
    world.reach_for3(id, "RightHand", to, None).unwrap();
    let mut last = rest;
    for _ in 0..12 {
        go(&mut world, 1);
        let now = bone(&world, id, "RightHand");
        assert!(near(now, last, 0.12), "with no jump: {last:?} {now:?}");
        last = now;
    }
    go(&mut world, 2);
    let hand = bone(&world, id, "RightHand");
    assert!(near(hand, to, 1.0e-3), "{hand:?}");
    let longs_now = longs(&world, id, ["RightArm", "RightElbow", "RightHand"]);
    assert!(longs_now.iter().all(|long| (long - 0.3).abs() < 1.0e-4));
    let elbow = bone(&world, id, "RightElbow");
    assert!(elbow[1] < 1.4 || elbow[2] < 0.2, "it bends back: {elbow:?}");
    // Too far off, it's stretched towards it.
    world
        .reach_for3(id, "RightHand", [5.2, 1.5, 9.0], None)
        .unwrap();
    go(&mut world, 2);
    let hand = bone(&world, id, "RightHand");
    assert!(near(hand, [5.2, 1.5, 0.6], 0.01), "{hand:?}");
    // The other arm is as it was.
    assert!(near(bone(&world, id, "LeftHand"), [4.2, 1.5, 0.0], 1.0e-4));
    world.stop_reaching3(id, "RightHand").unwrap();
    go(&mut world, 20);
    assert!(near(bone(&world, id, "RightHand"), rest, 1.0e-4));
    let why = world.reach_for3(id, "Hips", to, None).unwrap_err();
    assert!(why.contains("two over it"), "{why}");
}

#[test]
fn a_hand_is_turned_as_its_told_to_be() {
    let (mut world, id) = hero([0.0; 3]);
    world.get_mut(id).unwrap().in3d.as_mut().unwrap().turn = [0.0, 90.0, 0.0];
    let at = world.place3(id).unwrap().point([0.4, 1.3, 0.3]);
    let turn = [0.0, 90.0, 40.0];
    world.reach_for3(id, "RightHand", at, Some(turn)).unwrap();
    go(&mut world, 14);
    let moves = body();
    let places = moves.skeleton.places(&world.pose3(id, 0.0).unwrap());
    let hand = root_spin(&places[moves.bone("RightHand").unwrap()]);
    let wanted = spin(Turn3::from_degrees([0.0, 0.0, 40.0]).0);
    let alike: f32 = hand.iter().zip(wanted).map(|(a, b)| a * b).sum();
    assert!(alike.abs() > 0.99999, "{hand:?} {wanted:?}");
}

#[test]
fn a_head_watches_as_far_as_a_neck_goes_and_gives_up_on_whats_behind() {
    let (mut world, id) = hero([0.0; 3]);
    let faces = |world: &World| {
        let moves = body();
        let places = moves.skeleton.places(&world.pose3(id, 0.0).unwrap());
        let way = places[moves.bone("Head").unwrap()].map(|row| row[2]);
        way[0].atan2(way[2]).to_degrees()
    };
    world.watch_place3(id, Some([5.0, 1.8, 5.0])).unwrap();
    go(&mut world, 90);
    assert!((faces(&world) - 45.0).abs() < 0.5, "{}", faces(&world));
    world.watch_place3(id, Some([5.0, 1.8, -0.5])).unwrap();
    go(&mut world, 90);
    assert!((faces(&world) - SIDEWAYS).abs() < 0.5, "{}", faces(&world));
    // Up at something, its eyes on it.
    world.watch_place3(id, Some([0.0, 4.8, 5.0])).unwrap();
    go(&mut world, 90);
    let moves = body();
    let places = moves.skeleton.places(&world.pose3(id, 0.0).unwrap());
    let way = places[moves.bone("Head").unwrap()].map(|row| row[2]);
    assert!((way[1] / way[2] - 0.6).abs() < 0.02, "{way:?}");
    // Behind it, and no longer watched, it looks ahead.
    world.watch_place3(id, Some([0.5, 1.8, -5.0])).unwrap();
    go(&mut world, 40);
    assert!(faces(&world).abs() < 0.1);
    world.watch_place3(id, None).unwrap();
    go(&mut world, 40);
    let model = world.in3d(id).unwrap().model.as_ref().unwrap();
    let playing = model.playing.as_ref().unwrap();
    assert_eq!(playing.reaching, None, "nothing's left to work out");
}

/// A hero that's a character standing on the ground, one foot over a block this
/// high, and another block under the floor's edge.
fn on_a_step(high: f32) -> (World, EntityId) {
    let (mut world, id) = hero([0.0; 3]);
    let character = Character3 {
        going: Some(Goes3 {
            ground: true,
            ..Goes3::default()
        }),
        ..Character3::default()
    };
    world.get_mut(id).unwrap().in3d.as_mut().unwrap().character = Some(Box::new(character));
    let mut block = |size: V3, at: V3| {
        let shape = Shape3 {
            size,
            ..Shape3::default()
        };
        add(
            &mut world,
            In3d {
                shape: Some(shape),
                collider: Some(Collider3::default()),
                ..In3d::at(at)
            },
        );
    };
    block([8.0, 1.0, 8.0], [0.0, -1.0, 0.0]);
    block([1.0, 1.0, 1.0], [0.55, high - 1.0, 0.0]);
    (world, id)
}

#[test]
fn a_foot_on_a_step_is_on_it_and_the_other_stays_on_the_ground() {
    let (mut world, id) = on_a_step(0.2);
    go(&mut world, 60);
    let [left, right] = ["LeftFoot", "RightFoot"].map(|foot| bone(&world, id, foot));
    assert!(near(right, [0.1, 0.3, 0.0], 0.01), "{right:?}");
    assert!(near(left, [-0.1, 0.1, 0.0], 0.01), "{left:?}");
    let knee = bone(&world, id, "RightShin");
    assert!(knee[2] > 0.1, "the knee's ahead: {knee:?}");
    // In the air they're as its animation has them.
    let is = world.get_mut(id).unwrap().in3d.as_mut().unwrap();
    is.character.as_mut().unwrap().going = Some(Goes3::default());
    go(&mut world, 20);
    let right = bone(&world, id, "RightFoot");
    assert!(near(right, [0.1, 0.1, 0.0], 1.0e-3), "{right:?}");
}

#[test]
fn hips_sink_as_far_as_the_lower_foot_needs() {
    let (mut world, id) = on_a_step(0.2);
    // It stands on the step, one foot over its edge.
    world.get_mut(id).unwrap().in3d.as_mut().unwrap().position = [0.0, 0.2, 0.0];
    go(&mut world, 90);
    let [left, right] = ["LeftFoot", "RightFoot"].map(|foot| bone(&world, id, foot));
    assert!(near(right, [0.1, 0.3, 0.0], 0.01), "{right:?}");
    assert!(near(left, [-0.1, 0.1, 0.0], 0.01), "{left:?}");
    let hips = bone(&world, id, "Hips")[1];
    assert!((1.0..1.01).contains(&hips), "{hips}");
    // Its page may have them stay as they are.
    let is = ModelIs {
        reaches: Reaches {
            feet: false,
            ..Reaches::default()
        },
        ..ModelIs::default()
    };
    have_all(&mut world, is);
    go(&mut world, 1);
    assert!((bone(&world, id, "LeftFoot")[1] - 0.3).abs() < 1.0e-4);
}

#[test]
fn the_other_hand_holds_whats_in_one_hand_and_lets_go_with_it() {
    let (mut world, id) = hero([5.0, 0.0, 0.0]);
    let rifle = add(&mut world, In3d::at([0.0; 3]));
    let grip = add(
        &mut world,
        In3d {
            held_by: "LeftHand".into(),
            ..In3d::at([-0.7, 0.0, 0.3])
        },
    );
    world.set_parent(grip, Some(rifle)).unwrap();
    let none = ([0.0; 3], [0.0; 3]);
    world.fasten3(id, rifle, "RightHand", none).unwrap();
    // In the editor too, where nothing goes on.
    let holds = |world: &World| {
        let (hand, at) = (bone(world, id, "LeftHand"), world.place3(grip).unwrap().at);
        assert!(near(hand, at, 2.0e-3), "{hand:?} {at:?}");
        at
    };
    let was = holds(&world);
    world
        .reach_for3(id, "RightHand", [5.4, 1.3, 0.3], None)
        .unwrap();
    go(&mut world, 15);
    let now = holds(&world);
    assert!(!near(was, now, 0.1), "it goes where the rifle goes");
    world.unfasten3(rifle);
    go(&mut world, 1);
    assert!(near(bone(&world, id, "LeftHand"), now, 0.1), "with no jump");
    go(&mut world, 20);
    let hand = bone(&world, id, "LeftHand");
    assert!(near(hand, [4.2, 1.5, 0.0], 1.0e-4), "{hand:?}");
}

#[test]
fn feet_are_on_a_slope_all_the_way_up_it() {
    let (mut world, id) = on_a_step(-0.5);
    // A slab that rises by half as much as it goes ahead.
    let steep = 0.5_f32.atan().to_degrees();
    let shape = Shape3 {
        size: [4.0, 0.2, 12.0],
        ..Shape3::default()
    };
    let slab = In3d {
        shape: Some(shape),
        collider: Some(Collider3::default()),
        turn: [-steep, 0.0, 0.0],
        ..In3d::at([0.0, 1.0, 0.0])
    };
    add(&mut world, slab);
    let thick = 0.2 / steep.to_radians().cos();
    for tick in 0..60 {
        let z = tick as f32 * 0.07 - 2.0;
        let is = world.get_mut(id).unwrap().in3d.as_mut().unwrap();
        is.position = [0.0, 1.0 + thick + z * 0.5, z];
        go(&mut world, 1);
        let foot = bone(&world, id, "LeftFoot");
        let ground = 1.0 + thick + foot[2] * 0.5;
        assert!((foot[1] - ground - 0.1).abs() < 0.01, "{tick}: {foot:?}");
    }
}
