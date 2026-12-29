use super::*;
use eframe::egui::pos2;

const NEAR: f32 = 1.0e-3;

fn near(a: V3, b: V3) -> bool {
    length(along(a, b, -1.0)) < NEAR
}

/// A limb standing straight up a metre, that bends so.
fn reach(bends: Bends) -> Reach {
    let rest = Place3 {
        at: [1.0, 1.0, 0.0],
        turn: Turn3::NONE,
        size: 1.0,
    };
    Reach::of(&rest, bends, 1.0 / OUT)
}

#[test]
fn the_outline_round_points_holds_whats_in_it() {
    let points = [
        [0.0, 0.0],
        [5.0, 5.0],
        [10.0, 0.0],
        [0.0, 10.0],
        [10.0, 10.0],
        [4.0, 6.0],
        [0.0, 0.0],
    ];
    let round = round_all(points.map(|[x, y]| pos2(x, y)).to_vec());
    assert_eq!(round.len(), 4, "{round:?}");
    assert!(is_inside(&round, pos2(3.0, 8.0)));
    assert!(!is_inside(&round, pos2(11.0, 8.0)));
    assert!(!is_inside(&round, pos2(-1.0, -1.0)));
    assert!(!is_inside(&round_all(vec![pos2(1.0, 1.0)]), pos2(1.0, 1.0)));
}

#[test]
fn its_points_say_how_far_it_leans_and_which_way() {
    let up = [0.0, 1.0, 0.0];
    let limb = reach(Bends::Any {
        leans: 60.0,
        twists: 10.0,
        about: up,
    });
    let grips = limb.grips();
    assert_eq!(grips.len(), 5);
    let (sin, cos) = 60.0_f32.to_radians().sin_cos();
    assert!(near(grips[0].1, [1.0 + sin, 1.0 + cos, 0.0]));
    // An edge dragged level leans a right angle, and further than it may, as far as
    // that is.
    let leans = |to: V3| match limb.dragged(grips[0].0, to) {
        Bends::Any { leans, .. } => leans,
        other => panic!("{other:?}"),
    };
    assert_eq!(leans([3.0, 1.0, 0.0]), 90.0);
    assert_eq!(leans([1.0, 0.0, 0.0]), MOST_BENT);
    let turned = limb.dragged(Grip::Middle, [3.0, 1.0, 0.0]);
    let about = [1.0, 0.0, 0.0];
    assert!(matches!(turned, Bends::Any { leans: 60.0, about: a, .. } if near(a, about)));
}

#[test]
fn what_folds_goes_one_way_from_so_far_to_so_far() {
    let limb = reach(Bends::Folds([-10.0, 120.0]));
    let grips = limb.grips();
    assert_eq!(grips.len(), 2);
    let (sin, cos) = 120.0_f32.to_radians().sin_cos();
    assert!(near(grips[1].1, [1.0, 1.0 + cos, sin]));
    let folds = |n: usize, to: V3| match limb.dragged(Grip::Fold(n), to) {
        Bends::Folds(ends) => ends,
        other => panic!("{other:?}"),
    };
    assert_eq!(folds(1, [1.0, 1.0, 2.0]), [-10.0, 90.0]);
    assert_eq!(folds(0, [1.0, 1.0, -2.0]), [-90.0, 120.0]);
    // Neither goes past how it's made to the other's side.
    assert_eq!(folds(0, [1.0, 1.0, 2.0]), [0.0, 120.0]);
    assert_eq!(folds(1, [1.0, 2.0, -0.5]), [-10.0, 0.0]);
    assert_eq!(folds(1, [1.0, 0.0, -0.1]), [-10.0, MOST_BENT]);
}

#[test]
fn a_change_of_how_it_bends_starts_from_whats_found() {
    let found = Bends::Folds([-3.0, 140.0]);
    let up = [0.0, 1.0, 0.0];
    assert_eq!(turned_to(Way::Folds, found, up), found);
    assert_eq!(turned_to(Way::Not, found, up), Bends::Not);
    let any = turned_to(Way::Any, found, up);
    assert!(matches!(any, Bends::Any { about, .. } if about == up));
}

#[test]
fn both_sides_are_told_and_as_it_was_leaves_nothing() {
    let mut is = ModelIs::default();
    let limb = LimbIs {
        bends: Some(Bends::Any {
            leans: 30.0,
            twists: 5.0,
            about: [1.0, 0.0, 0.0],
        }),
        ..LimbIs::default()
    };
    tell(&mut is, "LeftArm", &limb, Some("RightArm"));
    let about = |name: &str| match is.limp.limbs[name].bends {
        Some(Bends::Any { about, .. }) => about,
        other => panic!("{other:?}"),
    };
    assert_eq!(about("LeftArm"), [1.0, 0.0, 0.0]);
    assert_eq!(about("RightArm"), [-1.0, 0.0, 0.0]);
    tell(&mut is, "LeftArm", &LimbIs::default(), Some("RightArm"));
    assert!(is.limp.is_as_made());
}
