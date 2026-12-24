use super::*;
use crate::world::Transform;
use crate::zones::{Zone, ZoneShape};

/// A level with a fire at `x`, heard fully within 2 units and up to 10.
fn fire(x: f32) -> (World, EntityId) {
    let mut world = World::default();
    let id = world.spawn("Fire", Transform::at([x, 0.0]));
    world.get_mut(id).unwrap().sound = Some(Box::new(PlacedSound {
        full: 2.0,
        reach: 10.0,
        ..PlacedSound::new("k1")
    }));
    (world, id)
}

#[test]
fn a_placed_sound_is_whole_up_close_and_fades_to_nothing_at_its_reach() {
    let (world, id) = fire(0.0);
    let from = |x: f32| world.sounds_heard([x, 0.0]);
    assert_eq!(from(1.0)[0].volume, 1.0);
    let half = from(-6.0)[0];
    assert_eq!(half.id, id);
    assert!(
        (half.volume - 0.5).abs() < 1e-6 && half.pan == 1.0,
        "{half:?}"
    );
    assert!(from(10.0).is_empty() && from(400.0).is_empty());
}

#[test]
fn one_thats_off_isnt_heard() {
    let (mut world, id) = fire(0.0);
    world.get_mut(id).unwrap().sound.as_mut().unwrap().on = false;
    assert!(world.sounds_heard([0.0, 0.0]).is_empty());
}

#[test]
fn a_sound_in_a_zone_is_heard_all_over_it_and_plays_anywhere_in_it() {
    let (mut world, id) = fire(0.0);
    world.get_mut(id).unwrap().zone = Some(Zone {
        shape: ZoneShape::Box {
            size: [100.0, 10.0],
            offset: [0.0, 0.0],
        },
        ..Zone::default()
    });
    let far = world.sounds_heard([45.0, 0.0])[0];
    assert_eq!((far.volume, far.pan), (1.0, 0.0), "inside, all round you");
    let outside = world.sounds_heard([56.0, 0.0])[0];
    assert!(outside.volume < 1.0 && outside.pan < 0.0, "{outside:?}");
    let zone = world.get(id).unwrap().zone.clone().unwrap();
    let place = zone.placed(&world.world_transform(id).unwrap());
    for chance in [[0.1, 0.9], [0.5, 0.5], [0.99, 0.01]] {
        assert!(place.contains(world.somewhere_in(id, chance).unwrap()));
    }
}

#[test]
fn a_level_keeps_its_sounds() {
    let (mut world, id) = fire(3.0);
    let sound = world.get_mut(id).unwrap().sound.as_mut().unwrap();
    sound.plays = Plays::NowAndThen([4.0, 9.0]);
    sound.on = false;
    let read = crate::level::read(&crate::level::write(&world)).unwrap();
    let (_, entity) = read.iter().next().unwrap();
    assert_eq!(entity.sound, world.get(id).unwrap().sound);
}
