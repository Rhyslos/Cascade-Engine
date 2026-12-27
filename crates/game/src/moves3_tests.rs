use super::*;
use crate::in3d::{In3d, Known3, Model3, Shell3, Shells};
use crate::model_is::ModelIs;
use crate::world::Transform;
use models::{Between, Bone, Moves, STRAIGHT, Track};

const TICK: f32 = 1.0 / 60.0;

/// A body of three bones, each a unit above the last: Hips, Chest and Arm. Its
/// animations move how far to the right a bone is, so how much of each is seen
/// can be read off it: Idle and Run the hips, 0 and 1; Wave the arm, once, 10.
pub(crate) fn body() -> Moves3 {
    let bone = |name: &str, on: Option<usize>| Bone {
        name: name.into(),
        on,
        stands: Stand {
            at: [0.0, 1.0, 0.0],
            ..Stand::default()
        },
    };
    let moves = |name: &str, bone: usize, right: f32, long: f32, end: f32| Animation {
        name: name.into(),
        long,
        tracks: vec![Track {
            bone,
            times: vec![0.0, long],
            between: Between::Line,
            moves: Moves::At(vec![[right, 1.0, 0.0], [end, 1.0, 0.0]]),
        }],
    };
    Moves3 {
        skeleton: Skeleton {
            bones: vec![
                bone("Hips", None),
                bone("Chest", Some(0)),
                bone("Arm", Some(1)),
            ],
            hooks: Vec::new(),
            root: STRAIGHT,
        },
        animations: vec![
            moves("Idle", 0, 0.0, 2.0, 0.0),
            moves("Run", 0, 1.0, 1.0, 1.0),
            moves("Wave", 2, 10.0, 0.5, 10.0),
        ],
        round: vec![true, true, false],
    }
}

/// A world with a hero that shows that, starting in `animation`.
pub(crate) fn hero(animation: &str) -> (World, EntityId) {
    let mut world = World::default();
    let known = Known3 {
        shell: Arc::new(Shell3::new(models::Shell::new(vec![[
            [0.0; 3],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
        ]]))),
        is: Arc::new(ModelIs::default()),
        moves: Some(Arc::new(body())),
    };
    let shells: Shells = [("hero".to_string(), known)].into();
    world.set_shells(&Arc::new(shells));
    let id = world.spawn("Hero", Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        model: Some(Model3 {
            file: "hero".into(),
            animation: animation.into(),
            ..Model3::default()
        }),
        ..In3d::at([5.0, 0.0, 0.0])
    }));
    (world, id)
}

/// How far to the right the bone `n` is on the one it's on.
fn right(world: &World, id: EntityId, n: usize) -> f32 {
    world.pose3(id, 0.0).unwrap()[n].at[0]
}

fn go(world: &mut World, ticks: usize) -> Vec<String> {
    let all = (0..ticks).flat_map(|_| world.step_moves3(TICK));
    all.map(|(_, name)| name).collect()
}

#[test]
fn one_eases_into_the_next_and_the_same_again_carries_on() {
    let (mut world, id) = hero("Idle");
    assert_eq!(world.animation3(id), Some("Idle"), "as its card says");
    go(&mut world, 30);
    assert!((world.animation_at3(id).unwrap() - 0.5).abs() < 1e-4);
    world.play3(id, Some("Run"), None, false).unwrap();
    assert_eq!(world.animation3(id), Some("Run"));
    let mut last = 0.0;
    for tick in 1..=12 {
        go(&mut world, 1);
        world.play3(id, Some("Run"), None, false).unwrap();
        let now = right(&world, id, 0);
        assert!(now > last, "{tick}: {now}");
        last = now;
    }
    assert_eq!(last, 1.0, "in a fifth of a second");
    assert!((world.animation_at3(id).unwrap() - 0.2).abs() < 1e-4);
    // Turned round halfway, it comes back from where it was, with no jump.
    world.play3(id, Some("Idle"), Some(0.4), false).unwrap();
    go(&mut world, 12);
    let half = right(&world, id, 0);
    world.play3(id, Some("Run"), Some(0.4), false).unwrap();
    assert!((right(&world, id, 0) - half).abs() < 1e-5);
    go(&mut world, 30);
    assert_eq!(right(&world, id, 0), 1.0);
    // For nothing it stands as it's made.
    world.play3(id, None, Some(0.0), false).unwrap();
    go(&mut world, 1);
    assert_eq!((right(&world, id, 0), world.animation3(id)), (0.0, None));
}

#[test]
fn once_played_it_ends_and_stays_and_what_goes_round_never_does() {
    let (mut world, id) = hero("");
    assert_eq!(world.pose3(id, 0.0), None, "nothing's done to it");
    world.play3(id, Some("Wave"), Some(0.0), false).unwrap();
    assert_eq!(go(&mut world, 29), Vec::<String>::new());
    assert_eq!(go(&mut world, 2), ["Wave"]);
    assert_eq!(go(&mut world, 60), Vec::<String>::new(), "said once");
    assert_eq!(right(&world, id, 2), 10.0, "it stays on its last");
    world.play3(id, Some("Wave"), None, true).unwrap();
    assert_eq!(world.animation_at3(id), Some(0.0), "from its start again");
    world.set_animation_speed3(id, 2.0).unwrap();
    assert_eq!(go(&mut world, 16), ["Wave"], "twice as fast");
    world.play3(id, Some("Run"), None, false).unwrap();
    assert!(go(&mut world, 300).is_empty());
}

#[test]
fn its_page_says_what_goes_round() {
    let (mut world, _) = hero("Run");
    let mut shells = (**world.shells()).clone();
    let is = ModelIs {
        rounds: [("Run".to_string(), false)].into(),
        ..ModelIs::default()
    };
    shells.get_mut("hero").unwrap().is = Arc::new(is);
    world.set_shells(&Arc::new(shells));
    assert_eq!(go(&mut world, 61), ["Run"]);
}

#[test]
fn a_wave_over_the_arm_leaves_the_legs_running_and_eases_out() {
    let (mut world, id) = hero("Run");
    world.play_over3(id, "Wave", "Chest").unwrap();
    go(&mut world, 13);
    assert_eq!([0, 2].map(|n| right(&world, id, n)), [1.0, 10.0]);
    // It's out as it ends, not after.
    let ended = go(&mut world, 18);
    assert_eq!(ended, ["Wave"]);
    assert!(right(&world, id, 2) < 0.2, "{}", right(&world, id, 2));
    go(&mut world, 5);
    assert_eq!([0, 2].map(|n| right(&world, id, n)), [1.0, 0.0]);
    // Over the arm alone, what's of the hips isn't taken.
    world.play_over3(id, "Idle", "Arm").unwrap();
    go(&mut world, 20);
    assert_eq!(right(&world, id, 0), 1.0);
    world.stop_over3(id, "Arm").unwrap();
    go(&mut world, 20);
    let playing = world.in3d(id).unwrap().model.as_ref().unwrap();
    assert!(playing.playing.as_ref().unwrap().over.is_empty());
}

#[test]
fn a_bone_is_turned_about_the_models_own_ways_however_it_lies() {
    let (mut world, id) = hero("Run");
    let at = |world: &World, bone: &str| world.bone_place3(id, bone).unwrap();
    assert_eq!(at(&world, "Arm"), [6.0, 3.0, 0.0], "in the world");
    let near = |a: V3, b: V3| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
    // The chest a quarter about up, and the hips a quarter about forward: what
    // was above comes to the left, about the model's own ways both times.
    world
        .turn_bone3(id, "Hips", Some([0.0, 0.0, 90.0]))
        .unwrap();
    let left = at(&world, "Chest");
    assert!(
        near(left, [5.0, 1.0, 0.0]) || near(left, [7.0, 1.0, 0.0]),
        "{left:?}"
    );
    let side = left[0] - 6.0;
    world
        .turn_bone3(id, "Chest", Some([0.0, 90.0, 0.0]))
        .unwrap();
    let arm = at(&world, "Arm");
    let by = [arm[0] - left[0], arm[1] - left[1], arm[2] - left[2]];
    assert!(near(by, [0.0, 0.0, -side]), "level still: {by:?}");
    for bone in ["Hips", "Chest"] {
        world.turn_bone3(id, bone, None).unwrap();
    }
    assert!(near(at(&world, "Arm"), [6.0, 3.0, 0.0]));
}

#[test]
fn whats_playing_is_saved_with_the_level_and_mistakes_say_what_there_is() {
    let (mut world, id) = hero("Idle");
    go(&mut world, 10);
    world.play3(id, Some("Run"), None, false).unwrap();
    world.play_over3(id, "Wave", "Arm").unwrap();
    world
        .turn_bone3(id, "Hips", Some([0.0, 10.0, 0.0]))
        .unwrap();
    go(&mut world, 5);
    let model = world.in3d(id).unwrap().model.clone().unwrap();
    let text = toml::to_string(&model).unwrap();
    assert_eq!(toml::from_str::<Model3>(&text), Ok(model));
    let why = world.play3(id, Some("Swim"), None, false).unwrap_err();
    assert!(
        why.contains("Swim") && why.contains("Idle, Run, Wave"),
        "{why}"
    );
    let why = world.turn_bone3(id, "Tail", None).unwrap_err();
    assert!(why.contains("no bone called Tail"), "{why}");
    let plain = world.spawn("Crate", Transform::default());
    world.get_mut(plain).unwrap().in3d = Some(Box::default());
    let why = world.play3(plain, Some("Run"), None, false).unwrap_err();
    assert!(why.contains("Crate has no model with bones"), "{why}");
}

#[test]
fn a_held_game_holds_its_animations_and_the_late_see_where_it_was() {
    let (mut world, id) = hero("Run");
    go(&mut world, 30);
    let at = world.animation_at3(id);
    world.held = true;
    go(&mut world, 30);
    assert_eq!(world.animation_at3(id), at);
}

#[test]
fn names_from_files_are_ones_code_can_use_each_once() {
    let names = [
        "mixamorig:Left Arm",
        "b_Hip_01",
        "leg.L",
        "leg.L",
        "01",
        "",
        "Arm2",
        "arm2",
    ];
    let made = code_names(names.into_iter(), "Bone");
    assert_eq!(
        made,
        [
            "LeftArm", "B_Hip_01", "LegL", "LegL2", "Bone01", "Bone", "Arm2", "Arm"
        ]
    );
}

#[test]
#[ignore = "takes a while"]
fn scale_1000_that_move() {
    let (mut world, id) = hero("Idle");
    let own = world.in3d(id).unwrap().clone();
    let mut all = vec![id];
    for n in 0..999 {
        let one = world.spawn(&format!("Hero{n}"), Transform::default());
        world.get_mut(one).unwrap().in3d = Some(Box::new(own.clone()));
        all.push(one);
    }
    // Sixty bones, each moved.
    let mut moves = body();
    let (bone, track) = (
        moves.skeleton.bones[1].clone(),
        moves.animations[0].tracks[0].clone(),
    );
    for n in 3..60 {
        moves.skeleton.bones.push(Bone {
            on: Some(n - 1),
            ..bone.clone()
        });
    }
    for animation in &mut moves.animations {
        animation.tracks = (0..60)
            .map(|bone| Track {
                bone,
                ..track.clone()
            })
            .collect();
    }
    let mut shells = (**world.shells()).clone();
    shells.get_mut("hero").unwrap().moves = Some(Arc::new(moves));
    world.set_shells(&Arc::new(shells));
    for id in &all {
        world.play3(*id, Some("Run"), Some(5.0), false).unwrap();
    }
    let start = std::time::Instant::now();
    for _ in 0..60 {
        world.step_moves3(TICK);
    }
    println!("a tick of 1,000: {:?}", start.elapsed() / 60);
    let start = std::time::Instant::now();
    let moves = world.moves3(id).unwrap().clone();
    for id in &all {
        let pose = world.pose3(*id, 0.0).unwrap();
        std::hint::black_box(moves.skeleton.places(&pose));
    }
    println!(
        "1,000 poses of 60 bones, eased between two: {:?}",
        start.elapsed()
    );
}
