use super::*;
use crate::animation_is::{AnimationIs, HeardAt};
use crate::in3d::{In3d, Known3, Model3, Shell3, Shells};
use crate::model_is::ModelIs;
use crate::world::Transform;
use models::{Between, Bone, Moves, STRAIGHT, Stand, Track};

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
    let facts = |round| Facts {
        round,
        ..Facts::default()
    };
    let skeleton = Skeleton {
        bones: vec![
            bone("Hips", None),
            bone("Chest", Some(0)),
            bone("Arm", Some(1)),
        ],
        hooks: Vec::new(),
        root: STRAIGHT,
    };
    Moves3 {
        limbs: Limbs::of(&skeleton),
        skeleton,
        animations: vec![
            moves("Idle", 0, 0.0, 2.0, 0.0),
            moves("Run", 0, 1.0, 1.0, 1.0),
            moves("Wave", 2, 10.0, 0.5, 10.0),
        ],
        facts: vec![facts(true), facts(true), facts(false)],
    }
}

/// A world with a hero that shows that, starting in `animation`.
pub(crate) fn hero(animation: &str) -> (World, EntityId) {
    let mut world = World::default();
    let known = Known3 {
        called: "Hero".into(),
        worked: Default::default(),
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
    let all = came(world, ticks).into_iter();
    all.filter_map(|came| match came {
        Came3::Ended(name) => Some(name),
        _ => None,
    })
    .collect()
}

/// All it comes to in so many ticks.
fn came(world: &mut World, ticks: usize) -> Vec<Came3> {
    let all = (0..ticks).flat_map(|_| world.step_moves3(TICK));
    all.map(|(_, came)| came).collect()
}

/// Has the hero's animation `name` be so.
pub(crate) fn have(world: &mut World, name: &str, is: AnimationIs) {
    let is = ModelIs {
        animations: [(name.to_string(), is)].into(),
        ..ModelIs::default()
    };
    have_all(world, is);
}

/// Has the hero's model be so.
pub(crate) fn have_all(world: &mut World, is: ModelIs) {
    let mut shells = (**world.shells()).clone();
    let hero = shells.get_mut("hero").unwrap();
    (hero.is, hero.worked) = (Arc::new(is), Default::default());
    world.set_shells(&Arc::new(shells));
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
    let once = AnimationIs {
        round: Some(false),
        ..AnimationIs::default()
    };
    have(&mut world, "Run", once);
    assert_eq!(go(&mut world, 61), ["Run"]);
}

#[test]
fn its_page_says_what_part_is_played_how_fast_and_what_its_called() {
    let (mut world, id) = hero("Sprint");
    let is = AnimationIs {
        name: "Sprint".into(),
        from: 0.25,
        to: Some(0.75),
        round: Some(false),
        speed: 2.0,
        eases: Some(0.0),
        ..AnimationIs::default()
    };
    have(&mut world, "Run", is);
    assert_eq!(go(&mut world, 14), Vec::<String>::new());
    assert_eq!(
        go(&mut world, 2),
        ["Sprint"],
        "half a second, twice as fast"
    );
    let why = world.play3(id, Some("Run"), None, false).unwrap_err();
    assert!(why.contains("Idle, Sprint, Wave"), "{why}");
    world.play3(id, Some("Idle"), Some(0.0), false).unwrap();
    go(&mut world, 1);
    world.play3(id, Some("Sprint"), None, false).unwrap();
    assert_eq!(right(&world, id, 0), 1.0, "at once, as it says itself");
}

#[test]
fn whats_marked_in_it_comes_once_a_round_the_ends_too() {
    let (mut world, _) = hero("Run");
    let heard = |at: f32, name: &str| HeardAt {
        at,
        name: name.into(),
    };
    let moment = MomentAt {
        at: 0.5,
        moment: "dust".into(),
        strength: 0.5,
        bone: "Chest".into(),
        ..MomentAt::default()
    };
    let is = AnimationIs {
        hears: vec![heard(0.0, "Start"), heard(0.9, "Late"), heard(3.0, "Never")],
        moments: vec![moment],
        ..AnimationIs::default()
    };
    have(&mut world, "Run", is.clone());
    let once = [
        Came3::Heard("Start".into()),
        Came3::Moment("dust".into(), 0.5, [6.0, 2.0, 0.0]),
        Came3::Heard("Late".into()),
    ];
    assert_eq!(came(&mut world, 59), once);
    let three: Vec<Came3> = (0..3).flat_map(|_| once.clone()).collect();
    assert_eq!(came(&mut world, 180), three);
    // Played once, what's at its very end is heard, then that it ended.
    let is = AnimationIs {
        round: Some(false),
        hears: vec![heard(1.0, "Late")],
        ..AnimationIs::default()
    };
    let (mut world, _) = hero("Run");
    have(&mut world, "Run", is);
    let end = [Came3::Heard("Late".into()), Came3::Ended("Run".into())];
    assert_eq!(came(&mut world, 200), end);
}

#[test]
fn it_keeps_step_with_how_fast_the_model_goes() {
    let (mut world, id) = hero("Run");
    let is = AnimationIs {
        goes: Some(2.0),
        ..AnimationIs::default()
    };
    have(&mut world, "Run", is);
    let walk = |world: &mut World, speed: f32| {
        // A moment for how fast it goes to even out.
        let mut was = 0.0;
        for tick in 0..66 {
            if tick == 60 {
                was = world.animation_at3(id).unwrap();
            }
            let place = &mut world.get_mut(id).unwrap().in3d.as_mut().unwrap().position;
            place[2] += speed * TICK;
            go(world, 1);
        }
        (world.animation_at3(id).unwrap() - was).rem_euclid(1.0) / (6.0 * TICK)
    };
    go(&mut world, 1);
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.01, "{a} for {b}");
    near(walk(&mut world, 0.0), 1.0);
    near(walk(&mut world, 3.0), 1.5);
    near(walk(&mut world, 1.0), 0.5);
    near(walk(&mut world, 50.0), 2.0);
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

/// Has the hero moved by a page: Run and, over his arm, nothing; asked for a wave
/// he waves, whole; code can ask for Swing as well.
pub(crate) fn paged() -> (World, EntityId) {
    use crate::states3::{Arrow, Part, State, States, When};
    let (mut world, id) = hero("");
    let state = |name: &str, plays: &str| State {
        name: name.into(),
        plays: plays.into(),
        ..State::default()
    };
    let arrow = |from: &str, to: &str, when: When| Arrow {
        from: from.into(),
        to: to.into(),
        when: vec![when],
        eases: 0.0,
        ..Arrow::default()
    };
    let asked = |ask: &str| When::Asked(ask.into());
    let page = States {
        asks: vec!["Stand".into(), "Wave".into()],
        parts: vec![
            Part {
                states: vec![state("Running", "Run"), state("Standing", "Idle")],
                arrows: vec![arrow("Running", "Standing", asked("Stand"))],
                ..Part::default()
            },
            Part {
                bone: "Arm".into(),
                states: vec![state("Nothing", ""), state("Waving", "Wave")],
                arrows: vec![
                    arrow("Nothing", "Waving", asked("Wave")),
                    arrow("Waving", "Nothing", When::Ended),
                ],
                ..Part::default()
            },
        ],
        ..States::default()
    };
    world.set_pages3(Arc::new([("page".to_string(), Arc::new(page))].into()));
    let is = world.get_mut(id).unwrap().in3d.as_mut().unwrap();
    is.model.as_mut().unwrap().states = "page".into();
    (world, id)
}

#[test]
fn a_page_of_states_moves_it_all_and_its_arm_apart() {
    let (mut world, id) = paged();
    go(&mut world, 30);
    assert_eq!(world.animation3(id), Some("Run"), "where it starts");
    let state = |world: &World, n: usize| world.running3(id).unwrap().state(n).to_string();
    assert_eq!([state(&world, 0), state(&world, 1)], ["Running", "Nothing"]);
    world.ask3(id, "Wave").unwrap();
    go(&mut world, 15);
    assert_eq!(state(&world, 1), "Waving");
    assert_eq!([0, 2].map(|n| right(&world, id, n)), [1.0, 10.0]);
    assert_eq!(go(&mut world, 20), ["Wave"]);
    assert_eq!(state(&world, 1), "Nothing");
    world.ask3(id, "Stand").unwrap();
    go(&mut world, 2);
    assert_eq!(
        (world.animation3(id), right(&world, id, 0)),
        (Some("Idle"), 0.0)
    );
    let why = world.ask3(id, "Jump").unwrap_err();
    assert!(
        why.contains("no Jump") && why.contains("Stand, Wave"),
        "{why}"
    );
    let model = world.in3d(id).unwrap().model.clone().unwrap();
    let text = toml::to_string(&model).unwrap();
    assert_eq!(toml::from_str::<Model3>(&text), Ok(model));
    let (mut world, id) = hero("Idle");
    let why = world.ask3(id, "Jump").unwrap_err();
    assert!(
        why.contains("Hero isn't moved by a page of states"),
        "{why}"
    );
}

#[test]
fn code_that_plays_something_comes_first_till_thats_over() {
    let (mut world, id) = paged();
    go(&mut world, 10);
    // Once played, the page goes on from where it was.
    world.play3(id, Some("Wave"), Some(0.0), false).unwrap();
    world.ask3(id, "Stand").unwrap();
    go(&mut world, 20);
    assert_eq!(world.animation3(id), Some("Wave"));
    go(&mut world, 20);
    assert_eq!(
        world.animation3(id),
        Some("Run"),
        "what was asked for is forgotten"
    );
    // One that goes round is played till code hands it back.
    world.play3(id, Some("Idle"), Some(0.0), false).unwrap();
    go(&mut world, 300);
    assert_eq!(world.animation3(id), Some("Idle"));
    world.play3(id, None, None, false).unwrap();
    go(&mut world, 1);
    assert_eq!(world.animation3(id), Some("Run"));
    // Over the arm the same, the rest going on by the page.
    world.play_over3(id, "Idle", "Arm").unwrap();
    world.ask3(id, "Wave").unwrap();
    go(&mut world, 5);
    assert_eq!(world.running3(id).unwrap().state(1), "Nothing");
    world.stop_over3(id, "Arm").unwrap();
    world.ask3(id, "Wave").unwrap();
    go(&mut world, 2);
    assert_eq!(world.running3(id).unwrap().state(1), "Waving");
}

#[test]
fn bones_kept_are_where_theyd_be_worked_out_to_be_anew() {
    use crate::limp::Which;
    let (mut world, id) = crate::reaching3::tests::hero([0.0; 3]);
    let mut shells = (**world.shells()).clone();
    for known in shells.values_mut() {
        let is = ModelIs {
            sways: [("Head".to_string(), Default::default())].into(),
            ..(*known.is).clone()
        };
        (known.is, known.worked) = (Arc::new(is), Default::default());
    }
    world.set_shells(&Arc::new(shells));
    let held = crate::reaching3::tests::add(&mut world, In3d::at([0.0; 3]));
    let mut at = 1u32;
    let mut chance = |most: u32| {
        at = at.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (at >> 8) % most
    };
    let mut other = 0;
    for round in 0..600 {
        let some = chance(100) as f32 * 0.01;
        match chance(12) {
            0 => world.turn_bone3(id, "Head", Some([40.0 * some, 0.0, 10.0])),
            1 => world.reach_for3(id, "LeftHand", [some, 1.0, 0.5], None),
            2 => world.watch_place3(id, Some([some, 2.0, 1.0])),
            3 => world.watch_place3(id, None),
            4 => world.fasten3(id, held, "RightHand", ([0.0; 3], [0.0; 3])),
            5 => {
                world.get_mut(held).unwrap().in3d.as_mut().unwrap().held_by =
                    ["", "LeftHand"][chance(2) as usize].into();
                Ok(())
            }
            6 if chance(4) == 0 => world.go_limp3(id, Which::All, some, Some(0.3)),
            7 => {
                let moved = world.get_mut(id).unwrap().in3d.as_mut().unwrap();
                moved.position[0] += some;
                Ok(())
            }
            8 => {
                world.set_number3(id, "Hero.aims".into(), some);
                Ok(())
            }
            9 => world.play3(id, None, Some(some), true),
            _ => {
                world.step_moves3(TICK);
                world.hold_limbs3(TICK);
                world.step_bodies3(TICK);
                world.follow_limbs3(TICK);
                world.reach3(TICK);
                Ok(())
            }
        }
        .unwrap();
        // Asked in between, so something's kept.
        let kept = world.bones3(id).unwrap();
        let again = world.bones3(id).unwrap();
        assert_eq!(kept, again, "{round}");
        assert_eq!(kept, world.clone().bones3(id).unwrap(), "{round}");
        other += usize::from(!Arc::ptr_eq(&kept, &again));
    }
    assert!(other < 300, "mostly kept: {other}");
}
