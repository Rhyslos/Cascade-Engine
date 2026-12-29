use super::*;
use crate::limbs3::{Bends, LimbIs};
use crate::model_is::ModelIs;
use crate::moves3::tests::have_all;
use crate::reaching3::tests::hero;
use crate::sways3::SwayIs;

/// The hero tried on their own, being so.
fn tried(is: ModelIs) -> Trying3 {
    let (mut world, _) = hero([0.0; 3]);
    have_all(&mut world, is);
    Trying3::new(&world.shells, "hero", 0.0)
}

fn bone(tried: &Trying3, name: &str) -> V3 {
    tried.world.bone_place3(tried.id, name).unwrap()
}

#[test]
fn it_falls_and_a_limb_comes_where_its_pulled() {
    let mut tried = tried(ModelIs::default());
    let head = bone(&tried, "Head")[1];
    assert!(!tried.hold([0.0, 1.0, -5.0], [0.0, 0.0, 1.0]), "it stands");
    tried.fall().unwrap();
    for _ in 0..240 {
        tried.go_on(TICK, None);
    }
    let lies = bone(&tried, "Head");
    assert!(lies[1] < 0.4 * head, "{lies:?}");
    // Held by the head from above, and pulled up.
    let limb = tried.world.limb3(tried.id, "Head").unwrap();
    let is = tried.world.in3d(limb).unwrap().limb.as_ref().unwrap();
    let middle = along(is.at, [0.0, is.size[1], 0.0], 0.5);
    let middle = tried.world.place3(limb).unwrap().point(middle);
    let from = [middle[0], 5.0, middle[2]];
    assert!(tried.hold(from, [0.0, -1.0, 0.0]), "{middle:?}");
    let to = [middle[0], 1.5, middle[2]];
    tried.pull(to);
    for _ in 0..180 {
        tried.go_on(TICK, None);
    }
    let held = tried.held().unwrap();
    assert!(length(along(held, to, -1.0)) < 0.15, "{held:?}");
    assert!(bone(&tried, "Head")[1] > 1.2, "all of it's pulled up");
    tried.let_go();
    for _ in 0..180 {
        tried.go_on(TICK, None);
    }
    assert!(bone(&tried, "Head")[1] < 0.4 * head, "down again");
}

#[test]
fn it_goes_round_facing_ahead_and_what_sways_lags() {
    let sways = [("LeftArm".to_string(), SwayIs::default())].into();
    let mut tried = tried(ModelIs {
        sways,
        ..ModelIs::default()
    });
    for _ in 0..60 {
        tried.go_on(TICK, Some([2.0, 1.0]));
    }
    let (pose, rows) = tried.stands();
    let at = rows.map(|row| row[3]);
    assert!((length(at) - 2.0).abs() < 1.0e-3, "{at:?}");
    let ahead = rows.map(|row| row[2]);
    assert!(crate::in3d::dot(at, ahead).abs() < 0.05, "along its ring");
    let rest = tried.world.moves3(tried.id).unwrap().skeleton.rest();
    assert_ne!(pose.unwrap(), rest);
    // On the spot again.
    tried.go_on(TICK, None);
    tried.go_on(TICK, None);
    assert_eq!(tried.stands().1.map(|row| row[3]), [0.0; 3]);
}

#[test]
fn a_limb_has_its_other_side_and_is_told_the_same() {
    let tried = tried(ModelIs::default());
    let known = tried.world.known3(tried.id).unwrap();
    let bones = &known.moves.as_ref().unwrap().skeleton.bones;
    let part = |name: &str| {
        let is = |p: &crate::limbs3::Part3| bones[p.bone].name == name;
        known.parts().iter().position(is).unwrap()
    };
    assert_eq!(known.other_side(part("LeftArm")), Some(part("RightArm")));
    assert_eq!(known.other_side(part("RightFoot")), Some(part("LeftFoot")));
    assert_eq!(known.other_side(part("Head")), None);
    let bends = |x: f32| Bends::Any {
        leans: 30.0,
        twists: 10.0,
        about: [x, 0.8, 0.0],
    };
    let limb = LimbIs {
        bends: Some(bends(0.6)),
        ..LimbIs::default()
    };
    assert_eq!(limb.mirrored().bends, Some(bends(-0.6)));
}
