use super::*;
use crate::reaching3::tests::body;

fn named(moves: &Moves3, parts: &[Part3], n: usize) -> String {
    moves.skeleton.bones[parts[n].bone].name.clone()
}

#[test]
fn someone_is_cut_where_they_bend() {
    let moves = body();
    let parts = parts_of(&moves, &LimpIs::default());
    let names: Vec<String> = (0..parts.len()).map(|n| named(&moves, &parts, n)).collect();
    for name in ["Hips", "Spine", "Head", "LeftLeg", "RightShin", "LeftFoot"] {
        assert!(names.contains(&name.to_string()), "{name}: {names:?}");
    }
    assert!(!names.contains(&"Neck".to_string()), "{names:?}");
    let part = |name: &str| &parts[names.iter().position(|n| n == name).unwrap()];
    // Knees fold back and elbows ahead.
    let Bends::Folds([back, on]) = part("LeftShin").bends else {
        panic!("a knee folds: {:?}", part("LeftShin"));
    };
    assert!(back > -10.0 && on > 120.0);
    let folded = |name: &str| {
        let part = part(name);
        let turned = Turn3::about([1.0, 0.0, 0.0], 60.0);
        part.rest.turn.then(&turned).turn([0.0, 1.0, 0.0])
    };
    assert!(folded("LeftShin")[2] < -0.5, "{:?}", folded("LeftShin"));
    assert!(folded("LeftElbow")[2] > 0.5, "{:?}", folded("LeftElbow"));
    assert!(folded("RightElbow")[2] > 0.5, "{:?}", folded("RightElbow"));
    assert!(matches!(part("LeftArm").bends, Bends::Any { .. }));
    // Each is on one before it.
    assert!(
        parts
            .iter()
            .enumerate()
            .all(|(n, p)| p.on.is_none_or(|on| on < n))
    );
}

#[test]
fn its_model_says_otherwise_of_a_limb() {
    let moves = body();
    let mut is = LimpIs::default();
    let mut say = |bone: &str, limb: LimbIs| is.limbs.insert(bone.into(), limb);
    say(
        "LeftHand",
        LimbIs {
            own: Some(false),
            ..LimbIs::default()
        },
    );
    say(
        "LeftArm",
        LimbIs {
            thick: Some(0.3),
            long: Some(0.2),
            bends: Some(Bends::Not),
            ..LimbIs::default()
        },
    );
    say(
        "Hips",
        LimbIs {
            own: Some(false),
            ..LimbIs::default()
        },
    );
    let parts = parts_of(&moves, &is);
    let names: Vec<String> = (0..parts.len()).map(|n| named(&moves, &parts, n)).collect();
    assert!(!names.contains(&"LeftHand".to_string()), "{names:?}");
    assert_eq!(names[0], "Hips", "the first's there whatever's said");
    let arm = &parts[names.iter().position(|n| n == "LeftArm").unwrap()];
    assert!((arm.size[0] - 0.3).abs() < 1.0e-5 && (arm.size[1] - 0.2).abs() < 1.0e-5);
    assert_eq!(arm.bends, Bends::Not);
    // Kept in words, and brought to what they can be.
    let text = toml::to_string(&is).unwrap();
    assert_eq!(toml::from_str::<LimpIs>(&text).unwrap(), is, "{text}");
    is.limbs.get_mut("LeftArm").unwrap().bends = Some(Bends::Any {
        leans: 900.0,
        twists: f32::NAN,
        about: [0.0; 3],
    });
    is.limbs.insert("Head".into(), LimbIs::default());
    is.tidy();
    let wanted = Bends::Any {
        leans: MOST_BENT,
        twists: 0.0,
        about: [0.0, 1.0, 0.0],
    };
    assert_eq!(is.limbs["LeftArm"].bends, Some(wanted));
    assert!(!is.limbs.contains_key("Head"), "it said nothing");
}

#[test]
#[ignore = "reads the models in the folder MODELS names"]
fn what_real_ones_are_cut_into() {
    let folder = std::env::var("MODELS").unwrap();
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let read = models::read(&bytes, "glb", &models::NoFiles, &models::Limits::default());
        let Some(moves) = read.ok().and_then(|model| Moves3::of(&model)) else {
            continue;
        };
        println!("{path:?}");
        let parts = parts_of(&moves, &LimpIs::default());
        for (n, part) in parts.iter().enumerate() {
            println!(
                "  {} on {:?}: {:?} {:.2?} from {:.2?}, {:.2?}",
                named(&moves, &parts, n),
                part.on.map(|on| named(&moves, &parts, on)),
                part.is,
                part.size,
                part.at,
                part.bends
            );
        }
    }
}
