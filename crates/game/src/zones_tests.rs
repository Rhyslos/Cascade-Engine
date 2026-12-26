use crate::world::{Transform, World};
use crate::zones::*;

/// A box from its least and most corners.
fn boxed(x0: f32, y0: f32, x1: f32, y1: f32) -> crate::grid::Area {
    [[x0, y0], [x1, y1]]
}

#[test]
fn a_circle_notices_a_box_overlapping_it_but_not_one_only_near_its_corner() {
    let zone = Zone {
        shape: ZoneShape::Circle {
            radius: 1.0,
            offset: [0.0, 0.0],
        },
        layers: 1,
        zones: false,
        area: None,
    };
    let placed = zone.placed(&Transform::at([0.0, 0.0]));
    assert!(placed.overlaps(&boxed(0.5, -0.1, 2.0, 0.1)));
    // Inside the box round the circle, but outside the circle.
    assert!(!placed.overlaps(&boxed(0.8, 0.8, 2.0, 2.0)));
    // Touching isn't overlapping.
    assert!(!placed.overlaps(&boxed(1.0, -0.1, 2.0, 0.1)));
    // It grows with its entity.
    let grown = zone.placed(&Transform {
        scale: 2.0,
        ..Transform::at([0.0, 0.0])
    });
    assert!(grown.overlaps(&boxed(0.8, 0.8, 2.0, 2.0)));
    assert_eq!(
        zone.area(&Transform::at([3.0, 1.0])),
        Some(boxed(2.0, 0.0, 4.0, 2.0))
    );
}

/// An outline like a U: two arms up from a floor, a notch between them.
fn u_shape() -> Zone {
    Zone {
        shape: ZoneShape::Freeform {
            points: vec![
                [0.0, 0.0],
                [3.0, 0.0],
                [3.0, 3.0],
                [2.0, 3.0],
                [2.0, 1.0],
                [1.0, 1.0],
                [1.0, 3.0],
                [0.0, 3.0],
            ],
        },
        layers: 1,
        zones: false,
        area: None,
    }
}

#[test]
fn a_freeform_outline_notices_what_overlaps_it_and_not_what_sits_in_its_notch() {
    let zone = u_shape();
    assert_eq!(
        outline_problem(match &zone.shape {
            ZoneShape::Freeform { points } => points,
            _ => unreachable!(),
        }),
        None
    );
    let placed = zone.placed(&Transform::at([0.0, 0.0]));
    // In an arm, in the floor, across the notch's edge, and holding it all.
    assert!(placed.overlaps(&boxed(0.2, 2.0, 0.6, 2.5)));
    assert!(placed.overlaps(&boxed(1.2, 0.2, 1.8, 0.6)));
    assert!(placed.overlaps(&boxed(1.5, 1.5, 2.5, 2.0)));
    assert!(placed.overlaps(&boxed(-1.0, -1.0, 4.0, 4.0)));
    // In the notch, inside the box round the outline but outside it, and
    // standing on the notch's floor, touching.
    assert!(!placed.overlaps(&boxed(1.2, 1.5, 1.8, 2.5)));
    assert!(!placed.overlaps(&boxed(1.2, 1.0, 1.8, 2.5)));
    assert!(!placed.overlaps(&boxed(4.0, 0.0, 5.0, 1.0)));
    // It turns with its entity: a quarter turn puts the arms to the left.
    let turned = zone.placed(&Transform {
        rotation: std::f32::consts::FRAC_PI_2,
        ..Transform::at([0.0, 0.0])
    });
    assert!(turned.overlaps(&boxed(-2.5, 0.2, -2.0, 0.6)));
    assert!(!turned.overlaps(&boxed(0.2, 2.0, 0.6, 2.5)));
}

#[test]
fn an_outline_that_crosses_itself_or_has_no_area_is_refused_saying_why() {
    assert_eq!(outline_problem(&[]), None, "no shape yet is fine");
    for (points, why) in [
        (vec![[0.0, 0.0], [1.0, 0.0]], "at least 3"),
        (
            vec![[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]],
            "crosses",
        ),
        (
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            "same place",
        ),
        (vec![[0.0, 0.0], [2.0, 0.0], [1.0, 0.0]], "one line"),
        (
            vec![[0.0, 0.0], [2.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            "crosses",
        ),
        (vec![[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]], "one line"),
        (vec![[0.0, 0.0], [1e9, 0.0], [0.0, 1.0]], "at most"),
        (
            // A bow tie touching at one point.
            vec![
                [0.0, 0.0],
                [1.0, 1.0],
                [2.0, 0.0],
                [2.0, 2.0],
                [1.0, 1.0],
                [0.0, 2.0],
            ],
            "crosses",
        ),
    ] {
        let problem = outline_problem(&points).unwrap_or_default();
        assert!(problem.contains(why), "{points:?}: {problem}");
    }
    assert_eq!(outline_problem(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]), None);
}

#[test]
fn a_zone_with_no_shape_notices_nothing() {
    use crate::colliders::{Collider, NEW_BOX};
    let mut world = World::default();
    let zone = world.spawn("To draw", Transform::default());
    world.get_mut(zone).unwrap().zone = Some(Zone {
        shape: ZoneShape::Freeform { points: vec![] },
        layers: 1,
        zones: false,
        area: None,
    });
    let thing = world.spawn("Thing", Transform::default());
    world.get_mut(thing).unwrap().collider = Some(Collider::solid(NEW_BOX));
    assert!(!world.get(zone).unwrap().zone.as_ref().unwrap().has_shape());
    assert!(world.inside(16.0).is_empty());
    world.get_mut(zone).unwrap().zone = Some(u_shape());
    world.parts_mut(thing).unwrap().1.position = [0.5, 0.0];
    assert_eq!(world.inside(16.0).len(), 1);
}

#[test]
fn a_point_that_would_cross_the_outline_being_drawn_is_refused() {
    let so_far = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0]];
    assert_eq!(next_point_problem(&so_far, [1.0, 3.0]), None);
    assert_eq!(next_point_problem(&[], [1.0, 3.0]), None);
    let crossing = next_point_problem(&so_far, [1.0, -1.0]).unwrap();
    assert!(crossing.contains("point 1"), "{crossing}");
    let back = next_point_problem(&so_far, [2.0, 1.0]).unwrap();
    assert!(
        back.contains("point 2"),
        "folding back along the last edge: {back}"
    );
    assert!(
        next_point_problem(&so_far, [2.0, 2.0])
            .unwrap()
            .contains("last point")
    );
}

#[test]
fn a_zone_notices_other_zones_only_when_it_says_so() {
    let mut world = World::default();
    let mut zone = |at: [f32; 2], zones: bool| {
        let id = world.spawn("Zone", Transform::at(at));
        world.get_mut(id).unwrap().zone = Some(Zone {
            zones,
            ..Zone::default()
        });
        id
    };
    let notices = zone([0.0, 0.0], true);
    let quiet = zone([1.0, 0.0], false);
    zone([9.0, 0.0], true);
    let inside: Vec<_> = world.inside(16.0).into_iter().collect();
    assert_eq!(inside, [(notices, quiet)]);
    world.get_mut(quiet).unwrap().zone.as_mut().unwrap().layers = 2;
    assert!(world.inside(16.0).is_empty());
}
