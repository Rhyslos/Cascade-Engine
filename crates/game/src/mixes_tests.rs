use super::*;
use crate::animation_is::{AnimationIs, Down, HeardAt};
use crate::model_is::ModelIs;
use crate::moves3::tests::{have_all, hero};
use crate::moves3::{Came3, EASES};
use crate::world::{EntityId, World};

const TICK: f32 = 1.0 / 60.0;

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0e-3
}

#[test]
fn one_number_shares_between_the_two_round_it() {
    let at = [[0.0, 0.0], [1.4, 0.0], [4.2, 0.0]];
    let seen = |speed: f32| shares(&at, [speed, 0.0]);
    assert_eq!(seen(0.0), [1.0, 0.0, 0.0]);
    assert_eq!(seen(1.4), [0.0, 1.0, 0.0]);
    let between = seen(2.8);
    assert!(between[0] == 0.0 && near(between[1], 0.5) && near(between[2], 0.5));
    assert_eq!(seen(9.0), [0.0, 0.0, 1.0], "past the last");
    assert_eq!(seen(-3.0), [1.0, 0.0, 0.0]);
    assert_eq!(
        shares(&[[1.0, 0.0]; 2], [0.0; 2]),
        [1.0, 0.0],
        "two at one place"
    );
    assert_eq!(shares(&[], [0.0; 2]), [0.0; 0]);
}

#[test]
fn two_numbers_share_between_those_round_them_and_never_jump() {
    let at = [[0.0, 0.0], [0.0, 4.0], [0.0, -2.0], [2.0, 0.0], [-2.0, 0.0]];
    let seen = |x: f32, y: f32| shares(&at, [x, y]);
    assert_eq!(seen(0.0, 4.0), [0.0, 1.0, 0.0, 0.0, 0.0]);
    let both = seen(2.0, 4.0);
    assert!(both[1] > 0.15 && both[3] > 0.15 && both[2] == 0.0 && both[4] == 0.0);
    // All the way round, a small step changes little.
    let round = |n: usize| {
        let turn = n as f32 / 720.0 * std::f32::consts::TAU;
        seen(1.7 * turn.cos(), 3.1 * turn.sin())
    };
    for n in 0..720 {
        let (a, b) = (round(n), round(n + 1));
        assert!(near(a.iter().sum(), 1.0));
        let most = a.iter().zip(&b).map(|(a, b)| (a - b).abs());
        assert!(most.fold(0.0, f32::max) < 0.03, "at {n}: {a:?} {b:?}");
    }
}

fn of(animations: &[(&str, f32)]) -> Mix {
    let all = animations.iter().map(|(name, at)| InMix {
        animation: name.to_string(),
        at: [*at, 0.0],
    });
    Mix {
        all: all.collect(),
        ..Mix::default()
    }
}

/// Has the hero, whose hips are 0 to the right in Idle and 1 in Run, move by a
/// mix of them.
fn moving(mix: Mix, run: AnimationIs) -> (World, EntityId) {
    let (mut world, id) = hero("Moving");
    let is = ModelIs {
        mixes: [("Moving".to_string(), mix)].into(),
        animations: [("Run".to_string(), run)].into(),
        ..ModelIs::default()
    };
    have_all(&mut world, is);
    (world, id)
}

fn walk(world: &mut World, id: EntityId, speed: f32, ticks: usize) -> Vec<Came3> {
    let mut all = Vec::new();
    for _ in 0..ticks {
        let place = &mut world.get_mut(id).unwrap().in3d.as_mut().unwrap().position;
        place[2] += speed * TICK;
        all.extend(world.step_moves3(TICK).into_iter().map(|(_, came)| came));
    }
    all
}

fn hips(world: &World, id: EntityId) -> f32 {
    world.pose3(id, 0.0).unwrap()[0].at[0]
}

#[test]
fn a_mix_is_played_as_an_animation_is_by_how_fast_its_model_goes() {
    let mix = of(&[("Idle", 0.0), ("Run", 4.0)]);
    let (mut world, id) = moving(mix, AnimationIs::default());
    assert_eq!(world.animation3(id), Some("Moving"));
    walk(&mut world, id, 0.0, 10);
    assert_eq!(hips(&world, id), 0.0);
    walk(&mut world, id, 2.0, 60);
    assert!(
        (hips(&world, id) - 0.5).abs() < 0.01,
        "{}",
        hips(&world, id)
    );
    walk(&mut world, id, 7.0, 60);
    assert_eq!(hips(&world, id), 1.0);
    // Eased out of like any, and it's saved with the level.
    world.play3(id, Some("Idle"), None, false).unwrap();
    walk(&mut world, id, 7.0, (EASES / TICK) as usize + 2);
    assert_eq!(hips(&world, id), 0.0);
    world.play3(id, Some("Moving"), None, false).unwrap();
    walk(&mut world, id, 2.0, 5);
    let model = world.in3d(id).unwrap().model.clone().unwrap();
    let text = toml::to_string(&model).unwrap();
    assert_eq!(toml::from_str(&text), Ok(model));
    let why = world.play3(id, Some("Swim"), None, false).unwrap_err();
    assert!(why.contains("Wave, Moving"), "{why}");
}

#[test]
fn what_code_hears_is_of_the_one_most_is_seen_of() {
    let run = AnimationIs {
        hears: vec![HeardAt {
            at: 0.5,
            name: "Step".into(),
        }],
        goes: Some(4.0),
        ..AnimationIs::default()
    };
    let (mut world, id) = moving(of(&[("Idle", 0.0), ("Run", 4.0)]), run);
    assert_eq!(walk(&mut world, id, 0.0, 200), []);
    walk(&mut world, id, 4.0, 60);
    let heard = walk(&mut world, id, 4.0, 300).len();
    assert!(
        (4..=6).contains(&heard),
        "five seconds of a second each: {heard}"
    );
    // Past the last it's faster, unless that's off.
    walk(&mut world, id, 8.0, 60);
    let heard = walk(&mut world, id, 8.0, 300).len();
    assert!((9..=11).contains(&heard), "{heard}");
}

#[test]
fn those_in_step_put_the_same_foot_down_at_once() {
    let feet = |at: [f32; 2]| {
        let foot = |bone: &str, from: f32| Down {
            bone: bone.into(),
            from,
            to: from + 0.1,
        };
        Some(vec![foot("LeftFoot", at[0]), foot("RightFoot", at[1])])
    };
    let mut is = ModelIs::default();
    let with = |feet| AnimationIs {
        feet,
        ..AnimationIs::default()
    };
    is.animations.insert("Idle".into(), with(feet([1.5, 0.5])));
    is.animations.insert("Run".into(), with(feet([0.2, 0.7])));
    let mix = of(&[("Idle", 0.0), ("Run", 1.0)]);
    let (mut world, id) = hero("");
    have_all(&mut world, is);
    let known = world.known3(id).unwrap();
    let mixed = known.mixed(&mix, [0.5, 0.0]);
    let into = |at: f32| -> Vec<f32> {
        let seen = mixed.seen.iter();
        seen.map(|(own, _)| mixed.time_of(own, at)).collect()
    };
    assert_eq!(into(0.0), [1.5, 0.2], "both left feet");
    let half = into(0.5);
    assert!(
        near(half[0], 0.5) && near(half[1], 0.7),
        "and both right: {half:?}"
    );
    // One step of it is as long as each has a share in it.
    assert!(near(mixed.long(), 1.5));
}

#[test]
fn what_a_mix_cant_have_is_brought_back() {
    let mut mix = of(&[("Idle", f32::NAN), ("Run", 1.0e9)]);
    mix.and = Some(Number::Own("Hero.aims".into()));
    mix.tidy();
    let at: Vec<f32> = mix.all.iter().map(|one| one.at[0]).collect();
    assert_eq!(at, [0.0, FURTHEST]);
    let text = toml::to_string(&mix).unwrap();
    assert_eq!(toml::from_str(&text), Ok(mix));
}
