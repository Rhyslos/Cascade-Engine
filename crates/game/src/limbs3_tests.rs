use super::*;
use crate::reaching3::tests::body;

fn named(moves: &Moves3, parts: &[Part3], n: usize) -> String {
    moves.skeleton.bones[parts[n].bone].name.clone()
}

#[test]
fn someone_is_cut_where_they_bend() {
    let moves = body();
    let parts = parts_of(&moves);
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
        let parts = parts_of(&moves);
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
