use super::*;
use crate::areas::ZoneArea;
use crate::world::Transform;
use crate::zones::{Zone, ZoneShape};

const SEEN: Area = [[-50.0, -50.0], [50.0, 50.0]];

fn pool() -> World {
    let mut world = World::default();
    let id = world.spawn("Pool", Transform::at([0.0, 0.0]));
    world.get_mut(id).unwrap().zone = Some(Zone {
        shape: ZoneShape::Box {
            size: [20.0, 4.0],
            offset: [0.0, -2.0],
        },
        area: Some(Box::new(ZoneArea {
            drawn: Some(Drawn {
                waves: 0.0,
                ..Drawn::default()
            }),
            ..ZoneArea::new(What::Water)
        })),
        ..Zone::default()
    });
    world
}

fn tops(strips: &[Strip]) -> Vec<f32> {
    strips.iter().map(|s| s.top[0]).collect()
}

#[test]
fn what_falls_in_sends_ripples_out_that_die_away_and_never_blow_up() {
    let mut world = pool();
    let id = world.spawn("Crate", Transform::at([0.0, 1.0]));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(crate::colliders::Collider::solid(crate::colliders::NEW_BOX));
    entity.body = Some(Box::default());
    world.set_speed(id, Some([0.0, -12.0]), None, 16.0);
    let mut ripples = Ripples::default();
    let mut far = 0.0_f32;
    for n in 0..900 {
        world.step_bodies(STEP, 16.0);
        ripples.step(&world, f64::from(n) / 60.0, &SEEN, false);
        let (_, strips) = ripples.each(&world, 0.0).next().unwrap();
        assert!(strips.iter().all(|s| s.bottom == [-4.0, -4.0]));
        let high = tops(&strips);
        assert!(high.iter().all(|h| h.abs() <= HIGHEST));
        if n < 300 {
            far = far.max(high[high.len() / 2 + 20].abs());
        }
    }
    assert!(far > 0.03, "they reach four units off: {far}");
    let high = tops(&ripples.each(&world, 0.0).next().unwrap().1);
    let left = high.iter().fold(0.0_f32, |most, h| most.max(h.abs()));
    assert!(left < 0.03, "and die away: {left}");
}

#[test]
fn stopped_or_out_of_view_there_are_none_or_they_re_flat() {
    let world = pool();
    let mut ripples = Ripples::default();
    ripples.step(&world, 0.0, &[[100.0, 100.0], [120.0, 120.0]], false);
    assert_eq!(ripples.each(&world, 0.0).count(), 0);
    ripples.step(&world, 0.0, &SEEN, true);
    let high = tops(&ripples.each(&world, 0.0).next().unwrap().1);
    assert!(high.len() > 50 && high.iter().all(|h| *h == 0.0));
}

/// How much water `strips` hold, and how many of them have a surface.
fn held(strips: &[Strip]) -> (f32, usize) {
    let each = strips.iter().map(|s| {
        let [a, b] = [0, 1].map(|n| s.top[n] - s.bottom[n]);
        assert!(a >= -1.0e-3 && b >= -1.0e-3, "{s:?}");
        (a + b) / 2.0 * (s.across[1] - s.across[0])
    });
    (each.sum(), strips.iter().filter(|s| s.open).count())
}

#[test]
fn water_fills_a_zone_of_any_shape_once_everywhere() {
    let world_of = |shape: ZoneShape, rotation: f32| {
        let mut world = pool();
        let id = world.iter().next().unwrap().0;
        world.get_mut(id).unwrap().zone.as_mut().unwrap().shape = shape;
        world.place_mut(id).unwrap().rotation = rotation;
        world
    };
    // A bowl, a cave whose roof hangs into it, and a round pool.
    let bowl = vec![[-4.0, 0.0], [-2.0, -3.0], [2.0, -3.0], [4.0, 0.0]];
    let cave = vec![
        [0.0, 0.0],
        [0.0, -4.0],
        [8.0, -4.0],
        [8.0, 0.0],
        [6.0, 0.0],
        [6.0, -2.0],
        [2.0, -2.0],
        [2.0, 0.0],
    ];
    let round = ZoneShape::Circle {
        radius: 2.0,
        offset: [0.0, 0.0],
    };
    for (shape, rotation, size) in [
        (ZoneShape::Freeform { points: bowl }, 0.0, 18.0),
        (
            ZoneShape::Freeform {
                points: cave.clone(),
            },
            0.0,
            24.0,
        ),
        (ZoneShape::Freeform { points: cave }, 0.5, 24.0),
        (round, 0.0, 12.57),
    ] {
        let world = world_of(shape.clone(), rotation);
        let mut ripples = Ripples::default();
        ripples.step(&world, 0.0, &SEEN, true);
        let (_, strips) = ripples.each(&world, 0.0).next().unwrap();
        let (water, open) = held(&strips);
        assert!((water - size).abs() < size * 0.01, "{shape:?}: {water}");
        assert!(open > 0);
        // Under the roof there's no surface to see.
        let roofed = |s: &&Strip| s.open && s.top[0] < -1.0;
        let under = strips.iter().filter(roofed).count();
        match shape {
            ZoneShape::Circle { .. } => assert_eq!(open, strips.len()),
            _ if rotation == 0.0 => assert_eq!(under, 0),
            _ => {}
        }
    }
}
