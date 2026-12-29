use super::*;
use models::{Between, Bone, STRAIGHT, Track};

/// Two legs under hips a unit up, walking ahead on the spot at 2 units a second:
/// each foot's down for half of the second it takes, and 0.4 up between.
fn walker(travels: bool) -> (Skeleton, Animation) {
    let bone = |name: &str, on: Option<usize>, at: V3| Bone {
        name: name.into(),
        on,
        stands: Stand {
            at,
            ..Stand::default()
        },
    };
    let skeleton = Skeleton {
        bones: vec![
            bone("Root", None, [0.0; 3]),
            bone("Hips", Some(0), [0.0, 1.0, 0.0]),
            bone("RightFoot", Some(0), [0.2, 0.0, 0.0]),
            bone("LeftFoot", Some(0), [-0.2, 0.0, 0.0]),
            bone("LeftToe", Some(3), [0.0, 0.0, 0.1]),
        ],
        hooks: Vec::new(),
        root: STRAIGHT,
    };
    let foot = |bone: usize, x: f32, first: bool| Track {
        bone,
        times: vec![0.0, 0.25, 0.5, 0.75, 1.0],
        between: Between::Line,
        moves: Moves::At(if first {
            let ends = [[x, 0.0, 0.5], [x, 0.0, 0.0], [x, 0.0, -0.5]];
            vec![ends[0], ends[1], ends[2], [x, 0.4, 0.0], ends[0]]
        } else {
            let ends = [[x, 0.0, -0.5], [x, 0.4, 0.0], [x, 0.0, 0.5]];
            vec![ends[0], ends[1], ends[2], [x, 0.0, 0.0], ends[0]]
        }),
    };
    let mut tracks = vec![foot(3, -0.2, true), foot(2, 0.2, false)];
    if travels {
        let along = vec![[0.0; 3], [0.0, 0.0, 2.0]];
        tracks.push(Track {
            bone: 0,
            times: vec![0.0, 1.0],
            between: Between::Line,
            moves: Moves::At(along),
        });
    }
    let walk = Animation {
        name: "Walk".into(),
        long: 1.0,
        tracks,
    };
    (skeleton, walk)
}

#[test]
fn feet_are_found_and_how_fast_they_go_with_or_without_the_model_carried() {
    for travels in [false, true] {
        let (skeleton, walk) = walker(travels);
        let facts = Facts::of(&skeleton, &walk);
        assert!(facts.round);
        assert_eq!(facts.travels.is_some(), travels);
        let feet: Vec<&str> = facts.feet.iter().map(|d| d.bone.as_str()).collect();
        assert_eq!(feet[0], "LeftFoot", "left first: {feet:?}");
        assert!(feet.contains(&"RightFoot") && !feet.contains(&"LeftToe"));
        let left = &facts.feet[0];
        assert!(left.from == 0.0 && (left.to - 0.5).abs() < 0.08, "{left:?}");
        let [side, ahead] = facts.goes;
        assert!(side.abs() < 0.01 && (ahead - 2.0).abs() < 0.1, "{ahead}");
    }
}

#[test]
fn feet_in_the_air_are_never_down_and_those_that_stand_always_are() {
    let (skeleton, mut fall) = walker(false);
    for track in &mut fall.tracks {
        if let Moves::At(keys) = &mut track.moves {
            keys.iter_mut().for_each(|key| key[1] += 0.5);
        }
    }
    let facts = Facts::of(&skeleton, &fall);
    assert_eq!((facts.feet, facts.goes), (vec![], [0.0; 2]));
    let still = Animation {
        long: 2.0,
        ..Animation::default()
    };
    let facts = Facts::of(&skeleton, &still);
    let whole = |d: &Down| d.from == 0.0 && d.to == 2.0;
    assert!(facts.feet.len() == 2 && facts.feet.iter().all(whole));
    assert_eq!(facts.goes, [0.0; 2]);
}

pub(crate) fn known(is: AnimationIs, travels: bool) -> Known3 {
    let (skeleton, walk) = walker(travels);
    let facts = vec![Facts::of(&skeleton, &walk)];
    let moves = crate::moves3::Moves3 {
        limbs: crate::reaching3::Limbs::of(&skeleton),
        skeleton,
        animations: vec![walk],
        facts,
    };
    let shell = models::Shell::new(vec![[[0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]]);
    let is = crate::model_is::ModelIs {
        animations: [("Walk".to_string(), is)].into(),
        ..Default::default()
    };
    Known3 {
        called: "Hero".into(),
        worked: Default::default(),
        shell: std::sync::Arc::new(crate::in3d::Shell3::new(shell)),
        is: std::sync::Arc::new(is),
        moves: Some(std::sync::Arc::new(moves)),
    }
}

#[test]
fn a_foot_comes_down_once_a_round_wherever_its_cut() {
    let steps = |is: AnimationIs| -> Vec<(f32, String)> {
        let known = known(is, false);
        let own = known.own("Walk").unwrap();
        own.steps().map(|(at, foot)| (at, foot.into())).collect()
    };
    let whole = steps(AnimationIs::default());
    let feet: Vec<&str> = whole.iter().map(|(_, foot)| foot.as_str()).collect();
    assert_eq!(feet, ["LeftFoot", "RightFoot"], "{whole:?}");
    // Its own word on them counts over what's found.
    let by_hand = AnimationIs {
        feet: Some(vec![Down {
            bone: "LeftFoot".into(),
            from: 0.3,
            to: 0.4,
        }]),
        ..AnimationIs::default()
    };
    assert_eq!(steps(by_hand), [(0.3, "LeftFoot".to_string())]);
    let cut = AnimationIs {
        from: 0.2,
        to: Some(0.4),
        ..AnimationIs::default()
    };
    assert_eq!(steps(cut), [], "neither comes down in that part");
}

#[test]
fn one_that_goes_round_stays_on_its_spot_and_one_played_once_goes() {
    for (round, there) in [(true, 0.0), (false, 1.0)] {
        let is = AnimationIs {
            round: Some(round),
            ..AnimationIs::default()
        };
        let known = known(is, true);
        let own = known.own("Walk").unwrap();
        let mut pose = known.moves.as_ref().unwrap().skeleton.rest();
        own.put(0.5, &mut pose);
        assert!((pose[0].at[2] - there).abs() < 1.0e-5, "{:?}", pose[0].at);
    }
}

#[test]
fn what_it_cant_be_is_brought_back_and_kept_only_if_something_is_said() {
    let mut is = AnimationIs {
        from: f32::NAN,
        to: Some(-1.0),
        speed: 0.0,
        goes: Some(f32::INFINITY),
        ..AnimationIs::default()
    };
    is.tidy();
    assert_eq!(
        (is.from, is.to, is.speed, is.goes),
        (0.0, None, PACES[0], Some(0.0))
    );
    let text = toml::to_string(&is).unwrap();
    assert_eq!(toml::from_str::<AnimationIs>(&text), Ok(is));
    assert_eq!(toml::to_string(&AnimationIs::default()).unwrap(), "");
    let mut model = crate::model_is::ModelIs::default();
    model
        .animations
        .insert("Walk".into(), AnimationIs::default());
    model.tidy();
    assert!(model.animations.is_empty());
    // Cut to nothing, there's still a little of it.
    let is = AnimationIs {
        from: 5.0,
        ..AnimationIs::default()
    };
    let known = known(is, false);
    assert!((known.own("Walk").unwrap().long() - LEAST).abs() < 1.0e-5);
}

#[test]
fn another_can_be_cut_from_one_and_each_has_its_own_name() {
    let mut known = known(AnimationIs::default(), false);
    let mut is = crate::model_is::ModelIs::default();
    let half = AnimationIs {
        name: "Step".into(),
        cut_from: "Walk".into(),
        to: Some(0.5),
        ..AnimationIs::default()
    };
    is.animations.insert("Walk2".into(), half);
    known.is = std::sync::Arc::new(is.clone());
    let all: Vec<(&str, f32)> = known.owns().map(|own| (own.name, own.long())).collect();
    assert_eq!(all, [("Walk", 1.0), ("Step", 0.5)]);
    assert_eq!(known.own("Step").map(|own| own.key), Some("Walk2"));
    assert!(known.own("Walk2").is_none());
    // Two that swap their names are each other's.
    is.animations.get_mut("Walk2").unwrap().name = "Walk".into();
    let renamed = AnimationIs {
        name: "Step".into(),
        ..AnimationIs::default()
    };
    is.animations.insert("Walk".into(), renamed);
    known.is = std::sync::Arc::new(is);
    let long = |name: &str| known.own(name).map(|own| own.long());
    assert_eq!((long("Walk"), long("Step")), (Some(0.5), Some(1.0)));
}

#[test]
fn sides_are_told_from_names() {
    let sides = [
        "LeftFoot",
        "foot_R",
        "B_RightFoot01_020",
        "Foot_L_3",
        "Tail",
    ];
    let said = sides.map(side_of);
    let (l, r) = (Some("Left"), Some("Right"));
    assert_eq!(said, [l, r, r, l, None]);
}

#[test]
#[ignore = "looks at the models in the folder MODELS names"]
fn what_real_ones_say() {
    struct Nothing;
    impl models::Files for Nothing {
        fn read(&self, _: &str, _: u64) -> Option<Vec<u8>> {
            None
        }
    }
    let folder = std::env::var("MODELS").unwrap();
    for file in std::fs::read_dir(folder).unwrap().flatten() {
        let path = file.path();
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        let bytes = std::fs::read(&path).unwrap();
        let Ok(model) = models::read(&bytes, &ending, &Nothing, &models::Limits::default()) else {
            continue;
        };
        let start = std::time::Instant::now();
        let Some(moves) = crate::moves3::Moves3::of(&model) else {
            continue;
        };
        println!("{path:?} {:?}", start.elapsed());
        for (animation, facts) in moves.animations.iter().zip(&moves.facts) {
            let feet = facts.feet.iter();
            let feet: Vec<String> = feet
                .map(|d| format!("{} {:.2}-{:.2}", d.bone, d.from, d.to))
                .collect();
            println!(
                "  {} {:.2} s, round {}, goes {:?}, travels {}: {}",
                animation.name,
                animation.long,
                facts.round,
                facts.goes,
                facts.travels.is_some(),
                feet.join(", ")
            );
        }
    }
}
