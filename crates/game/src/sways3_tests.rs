use super::*;
use crate::model_is::ModelIs;
use crate::moves3::tests::have_all;
use crate::reaching3::tests::{bone, hero, near};

const TICK: f32 = 1.0 / 60.0;

fn swaying(sway: SwayIs) -> (World, EntityId) {
    let (mut world, id) = hero([0.0; 3]);
    let is = ModelIs {
        sways: [("LeftArm".to_string(), sway)].into(),
        ..ModelIs::default()
    };
    have_all(&mut world, is);
    (world, id)
}

fn go(world: &mut World, ticks: usize) {
    (0..ticks).for_each(|_| world.step_tried3(TICK));
}

fn put(world: &mut World, id: EntityId, x: f32) {
    world.get_mut(id).unwrap().in3d.as_mut().unwrap().position = [x, 0.0, 0.0];
}

#[test]
fn what_hangs_hangs_and_the_rest_stays() {
    let (mut world, id) = swaying(SwayIs {
        hangs: 1.0,
        leans: 170.0,
        ..SwayIs::default()
    });
    go(&mut world, 240);
    let hand = bone(&world, id, "LeftHand");
    assert!(near(hand, [-0.2, 0.9, 0.0], 0.05), "{hand:?}");
    let right = bone(&world, id, "RightHand");
    assert!(near(right, [0.8, 1.5, 0.0], 1.0e-4), "{right:?}");
    // It leans no farther than it may.
    let (mut world, id) = swaying(SwayIs {
        hangs: 1.0,
        leans: 30.0,
        all: false,
        ..SwayIs::default()
    });
    go(&mut world, 240);
    let hand = bone(&world, id, "LeftHand");
    let down = 0.6 * 30.0_f32.to_radians().sin();
    assert!((hand[1] - (1.5 - down)).abs() < 0.01, "{hand:?}");
}

#[test]
fn it_lags_behind_as_what_its_on_goes_and_comes_to_rest() {
    let (mut world, id) = swaying(SwayIs {
        hangs: 1.0,
        loose: 1.0,
        leans: 170.0,
        ..SwayIs::default()
    });
    go(&mut world, 240);
    let mut most = 0.0_f32;
    for tick in 1..=20 {
        put(&mut world, id, tick as f32 * 0.08);
        go(&mut world, 1);
        let [arm, hand] = ["LeftArm", "LeftHand"].map(|name| bone(&world, id, name));
        most = most.max(arm[0] - hand[0]);
        let long = length(along(arm, hand, -1.0));
        assert!(long < 0.601, "as long as ever: {long}");
    }
    assert!(most > 0.15, "{most}");
    go(&mut world, 400);
    let [arm, hand] = ["LeftArm", "LeftHand"].map(|name| bone(&world, id, name));
    assert!((arm[0] - hand[0]).abs() < 0.01, "{arm:?} {hand:?}");
    // Put somewhere else, it doesn't fly after.
    put(&mut world, id, 500.0);
    go(&mut world, 1);
    let hand = bone(&world, id, "LeftHand");
    assert!((hand[0] - 499.2).abs() < 0.1, "{hand:?}");
}

#[test]
fn it_keeps_out_of_the_body() {
    let gap = |clear: bool| {
        let (mut world, id) = swaying(SwayIs {
            hangs: 1.0,
            loose: 1.0,
            leans: 175.0,
            clear,
            ..SwayIs::default()
        });
        // Turned on its side, its body's under its arm.
        world.get_mut(id).unwrap().in3d.as_mut().unwrap().turn = [0.0, 0.0, -90.0];
        go(&mut world, 200);
        let known = world.known3(id).unwrap().clone();
        let place = world.place3(id).unwrap();
        let moves = known.moves.clone().unwrap();
        let places = moves.skeleton.places(&world.pose3(id, 0.0).unwrap());
        let end = bone(&world, id, "LeftHand");
        let cores = {
            let moves = known.moves.as_deref().unwrap();
            let one = |part: &Part3| core_of(part, &moves.limbs.rest, &places, &place);
            known.parts().iter().map(one).collect::<Vec<_>>()
        };
        // Those of the arm itself are as near as they are.
        let body = known
            .parts()
            .iter()
            .position(|p| p.bone == moves.bone("Spine").unwrap());
        let ((from, to), thick) = {
            let core = cores[body.unwrap()];
            ((core.0[0], core.0[1]), core.1)
        };
        let line = along(to, from, -1.0);
        let share = dot(along(end, from, -1.0), line) / dot(line, line);
        length(along(end, along(from, line, share.clamp(0.0, 1.0)), -1.0)) - thick
    };
    assert!(gap(true) > -0.01, "{}", gap(true));
}
