use super::*;
use models::{Between, Bone, Stand};

/// Hips and a leg on them, `high` up, whose file has forward up and is `size`
/// times as big as it says, if `lies`.
fn body(high: f32, lies: bool, size: f32) -> Skeleton {
    let bone = |name: &str, on: Option<usize>, at: [f32; 3]| Bone {
        name: name.into(),
        on,
        stands: Stand {
            at,
            ..Stand::default()
        },
    };
    let up = |v: f32| if lies { [0.0, 0.0, v] } else { [0.0, v, 0.0] };
    let root = if lies {
        // What's forward in it is up, and what's up in it back.
        [
            [size, 0.0, 0.0, 0.0],
            [0.0, 0.0, size, 0.0],
            [0.0, -size, 0.0, 0.0],
        ]
    } else {
        models::STRAIGHT.map(|row| row.map(|v| v * size))
    };
    Skeleton {
        bones: vec![
            bone("Hips", None, up(high / size)),
            bone("LeftFoot", Some(0), up(-high / size)),
        ],
        hooks: Vec::new(),
        root,
    }
}

/// An animation that has the hips go `far` ahead in their model's own ways.
fn goes(name: &str, by: [f32; 3]) -> Animation {
    Animation {
        name: name.into(),
        long: 1.0,
        tracks: vec![Track {
            bone: 0,
            times: vec![0.0, 1.0],
            between: Between::Line,
            moves: Moves::At(vec![[0.0; 3], by]),
        }],
    }
}

fn moves(skeleton: Skeleton, mut animations: Vec<Animation>) -> Moves3 {
    let rest = skeleton.bones[0].stands.at;
    for track in animations.iter_mut().flat_map(|a| &mut a.tracks) {
        if let Moves::At(keys) = &mut track.moves {
            for key in keys {
                *key = [0, 1, 2].map(|n| key[n] + rest[n]);
            }
        }
    }
    let facts = animations.iter().map(|a| Facts::of(&skeleton, a));
    Moves3 {
        facts: facts.collect(),
        limbs: crate::reaching3::Limbs::of(&skeleton),
        skeleton,
        animations,
    }
}

#[test]
fn anothers_animation_carries_it_as_far_as_fits_whichever_way_its_file_lies() {
    let own = moves(body(1.0, false, 1.0), vec![goes("Walk", [0.0, 0.0, 1.0])]);
    // Twice as high, lying down, and in centimetres: ahead in its file is less
    // than no way up.
    let other = body(2.0, true, 0.01);
    let ahead = [0.0, -300.0, 0.0];
    let other = moves(
        other,
        vec![goes("Walk", ahead), goes("Climb", [0.0, 0.0, 200.0])],
    );
    let whole = |moves: &Moves3, n: usize| {
        let mut pose = moves.skeleton.rest();
        moves.animations[n].put(1.0, &mut pose);
        moves.skeleton.places(&pose)[0].map(|row| row[3])
    };
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
    assert!(
        near(whole(&other, 0), [0.0, 2.0, 3.0]),
        "{:?}",
        whole(&other, 0)
    );
    let joined = own.with_others([&other].into_iter());
    let names: Vec<&str> = joined.animations.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Walk", "Walk2", "Climb"]);
    assert_eq!(joined.facts.len(), 3);
    assert!(near(whole(&joined, 1), [0.0, 1.0, 1.5]), "half as far");
    assert!(near(whole(&joined, 2), [0.0, 2.0, 0.0]));
    assert!(joined.facts[1].travels.is_some());
}

#[test]
fn a_turn_is_the_same_turn_and_strangers_dont_fit() {
    let own = moves(body(1.0, false, 1.0), vec![]);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let turned = |spin: Spin| Animation {
        name: "Lean".into(),
        long: 1.0,
        tracks: vec![Track {
            bone: 0,
            times: vec![0.0],
            between: Between::Step,
            moves: Moves::Turn(vec![spin]),
        }],
    };
    // The hips a quarter about up, on top of how its file lies.
    let other = moves(body(1.0, true, 1.0), vec![turned([0.0, 0.0, half, half])]);
    let foot = |moves: &Moves3| {
        let mut pose = moves.skeleton.rest();
        moves.animations[0].put(0.0, &mut pose);
        let hips = moves.skeleton.places(&pose)[0];
        // Which way the hips' own right goes.
        hips.map(|row| row[0])
    };
    let joined = own.with_others([&other].into_iter());
    let [there, here] = [foot(&other), foot(&joined)];
    let alike: f32 = there.iter().zip(here).map(|(a, b)| a * b).sum();
    assert!(alike > 0.999, "{there:?} {here:?}");
    let mut stranger = moves(body(1.0, false, 1.0), vec![goes("Crawl", [1.0; 3])]);
    stranger.skeleton.bones[0].name = "Pelvis".into();
    let joined = own.with_others([&stranger].into_iter());
    assert!(joined.animations.is_empty());
}

#[test]
fn names_keep_their_numbers_whatever_doesnt_fit() {
    let taken = ["Run".to_string(), "Run2".to_string()];
    let names = names_beside(&taken, ["Run", "Run", "Swing"].into_iter());
    assert_eq!(names, ["Run3", "Run4", "Swing"]);
}
