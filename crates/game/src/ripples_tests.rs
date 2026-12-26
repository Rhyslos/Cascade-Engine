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
        let (_, area, high) = ripples.each(&world, 0.0).next().unwrap();
        assert_eq!(area, [[-10.0, -4.0], [10.0, 0.0]]);
        assert!(high.iter().all(|h| h.abs() <= HIGHEST));
        if n < 300 {
            far = far.max(high[high.len() / 2 + 20].abs());
        }
    }
    assert!(far > 0.03, "they reach four units off: {far}");
    let (_, _, high) = ripples.each(&world, 0.0).next().unwrap();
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
    let (_, _, high) = ripples.each(&world, 0.0).next().unwrap();
    assert!(high.len() > 50 && high.iter().all(|h| *h == 0.0));
}
