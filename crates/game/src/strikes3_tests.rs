use crate::animation_is::AnimationIs;
use crate::in3d::{In3d, Is3, Shape3, Turn3, V3};
use crate::model_is::ModelIs;
use crate::moves3::Came3;
use crate::moves3::tests::{have, hero};
use crate::solid3::Collider3;
use crate::strikes3::StrikeAt;
use crate::world::{EntityId, Transform, World};

const TICK: f32 = 1.0 / 60.0;

/// A box as big as `size` at `at`, on `layers`.
fn a_box(world: &mut World, size: V3, at: V3, layers: u16) -> EntityId {
    let id = world.spawn("Dummy", Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(In3d {
        shape: Some(Shape3 {
            is: Is3::Box,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3 {
            layers,
            ..Collider3::default()
        }),
        ..In3d::at(at)
    }));
    id
}

/// The hero, whose arm is 3 up at 6 to the right as he runs, with a blade a unit
/// long up from it from 0.2 to 0.6 of each second.
fn swordsman(layers: u16) -> (World, EntityId) {
    let (mut world, id) = hero("Run");
    let is = AnimationIs {
        strikes: vec![StrikeAt {
            name: "Sword".into(),
            from: 0.2,
            to: 0.6,
            bone: "Arm".into(),
            reach: [0.0, 1.0, 0.0],
            layers,
            ..StrikeAt::default()
        }],
        ..AnimationIs::default()
    };
    have(&mut world, "Run", is);
    (world, id)
}

/// What's struck in each of `ticks`.
fn struck(world: &mut World, ticks: usize) -> Vec<(usize, EntityId)> {
    let mut all = Vec::new();
    for tick in 0..ticks {
        for (_, came) in world.step_moves3(TICK) {
            if let Came3::Struck(what, with) = came {
                assert_eq!(with, "Sword");
                all.push((tick, what));
            }
        }
    }
    all
}

#[test]
fn a_blade_strikes_what_it_meets_once_a_swing_on_its_layers() {
    let (mut world, _) = swordsman(u16::MAX);
    let near = a_box(&mut world, [0.5; 3], [6.2, 3.6, 0.0], 1);
    a_box(&mut world, [0.5; 3], [6.2, 5.0, 0.0], 1);
    let swings = struck(&mut world, 180);
    let what: Vec<EntityId> = swings.iter().map(|(_, what)| *what).collect();
    assert_eq!(what, [near; 3], "each second: {swings:?}");
    assert!((11..=13).contains(&swings[0].0), "{swings:?}");
    let (mut world, _) = swordsman(0b10);
    a_box(&mut world, [0.5; 3], [6.2, 3.6, 0.0], 1);
    let other = a_box(&mut world, [0.5; 3], [6.2, 3.6, 0.0], 0b10);
    let what: Vec<EntityId> = struck(&mut world, 60).iter().map(|s| s.1).collect();
    assert_eq!(what, [other]);
}

#[test]
fn a_quick_blade_misses_nothing_between_two_ticks_and_never_its_own() {
    let (mut world, id) = swordsman(u16::MAX);
    let own = a_box(&mut world, [0.5; 3], [1.0, 3.6, 0.0], 1);
    world.set_parent(own, Some(id)).unwrap();
    let thin = a_box(&mut world, [0.05, 1.0, 1.0], [6.7, 3.6, 0.0], 1);
    assert_eq!(struck(&mut world, 20), []);
    world.get_mut(id).unwrap().in3d.as_mut().unwrap().position[0] += 1.2;
    assert_eq!(struck(&mut world, 1), [(0, thin)]);
}

#[test]
fn a_strike_shorter_than_a_tick_strikes_too() {
    let (mut world, _) = swordsman(u16::MAX);
    let is = AnimationIs {
        strikes: vec![StrikeAt {
            name: "Sword".into(),
            from: 0.301,
            to: 0.315,
            bone: "Arm".into(),
            reach: [0.0, 1.0, 0.0],
            ..StrikeAt::default()
        }],
        ..AnimationIs::default()
    };
    have(&mut world, "Run", is);
    let near = a_box(&mut world, [0.5; 3], [6.2, 3.6, 0.0], 1);
    let swings = struck(&mut world, 180);
    let what: Vec<EntityId> = swings.iter().map(|(_, what)| *what).collect();
    assert_eq!(what, [near; 3], "each second: {swings:?}");
}

#[test]
fn a_saved_game_loaded_in_the_middle_of_a_swing_strikes_nobody_twice() {
    let (mut world, _) = swordsman(u16::MAX);
    let near = a_box(&mut world, [0.5; 3], [6.2, 3.6, 0.0], 1);
    assert_eq!(struck(&mut world, 20).len(), 1);
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut again, ids) = crate::level::read_numbered(&text).unwrap();
    again.set_shells(&world.shells().clone());
    let now = |was: EntityId| ids[order.iter().position(|one| *one == was).unwrap()];
    assert_eq!(struck(&mut again, 10), [], "the same swing");
    let next = struck(&mut again, 60);
    assert_eq!(next.iter().map(|s| s.1).collect::<Vec<_>>(), [now(near)]);
    let level = crate::level::write(&world);
    assert!(!level.contains("struck"), "only in a saved game");
}

#[test]
fn an_animation_that_moves_its_body_takes_it_along() {
    let walks = |moves_body: bool| {
        let (mut world, id) = hero("Walk");
        let is = AnimationIs {
            moves_body,
            round: Some(false),
            ..AnimationIs::default()
        };
        let mut known = crate::animation_is::tests::known(is, true);
        let is = ModelIs {
            size: 1.0,
            ..(*known.is).clone()
        };
        known.is = std::sync::Arc::new(is);
        let shells: crate::in3d::Shells = [("hero".to_string(), known)].into();
        world.set_shells(&std::sync::Arc::new(shells));
        world.get_mut(id).unwrap().in3d.as_mut().unwrap().turn = [0.0, 90.0, 0.0];
        for _ in 0..90 {
            world.step_moves3(TICK);
        }
        let feet = world.bone_place3(id, "Root").unwrap();
        (world.place3(id).unwrap().at, feet)
    };
    let near = |a: V3, b: V3| (0..3).all(|n| (a[n] - b[n]).abs() < 0.01);
    // Two units ahead, which is to its right as it's turned.
    let (at, feet) = walks(true);
    assert!(
        near(at, [7.0, 0.0, 0.0]) && near(feet, at),
        "{at:?} {feet:?}"
    );
    let (at, feet) = walks(false);
    assert!(near(at, [5.0, 0.0, 0.0]) && near(feet, [7.0, 0.0, 0.0]));
}

#[test]
fn facing_a_way_its_head_is_up() {
    let turn = Turn3::facing([1.0, 0.0, 0.0]);
    assert_eq!(turn.0, [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]);
    for up in [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]] {
        assert_eq!(Turn3::facing(up).0[2], up);
    }
}
