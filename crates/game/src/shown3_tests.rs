use super::*;
use crate::character3::Goes3;
use crate::in3d::{In3d, Is3, Shape3};
use crate::solid3::{Body3, Collider3};
use crate::world::Transform;

fn put(world: &mut World, name: &str, is: In3d) -> EntityId {
    let id = world.spawn(name, Transform::default());
    world.get_mut(id).unwrap().in3d = Some(Box::new(is));
    id
}

fn solid(at: V3, is: Is3, size: V3) -> In3d {
    In3d {
        shape: Some(Shape3 {
            is,
            size,
            ..Shape3::default()
        }),
        collider: Some(Collider3::default()),
        ..In3d::at(at)
    }
}

/// A hero at the middle of a floor, facing forward, `ahead` being right before
/// him.
fn hero_before(ahead: In3d) -> (World, EntityId) {
    let mut world = World::default();
    let floor = solid([0.0, -1.0, 0.0], Is3::Box, [60.0, 1.0, 60.0]);
    put(&mut world, "Floor", floor);
    put(&mut world, "Thing", ahead);
    let hero = In3d {
        character: Some(Box::new(Character3 {
            going: Some(Goes3 {
                ground: true,
                ..Goes3::default()
            }),
            ..Character3::default()
        })),
        ..In3d::at([0.0, 0.0, 0.0])
    };
    let hero = put(&mut world, "Hero", hero);
    (world, hero)
}

#[test]
fn it_says_what_a_character_stands_on_and_whats_in_its_way() {
    let first = |ahead: In3d| {
        let (mut world, hero) = hero_before(ahead);
        world.why3(hero)
    };
    let far = first(solid([0.0, 0.0, 9.0], Is3::Box, [1.0; 3]));
    assert_eq!(far, ["Stands on Floor, which is level there."]);
    let step = first(solid([0.0, 0.0, 0.9], Is3::Box, [2.0, 0.2, 1.0]));
    assert_eq!(
        step[1],
        "Thing is ahead: a step of 0.2 m, which it walks up."
    );
    let high = first(solid([0.0, 0.0, 0.9], Is3::Box, [2.0, 0.8, 1.0]));
    assert!(
        high[1].starts_with("Thing is in its way: it's 0.8 m high"),
        "{high:?}"
    );
    let wall = first(solid([0.0, 0.0, 0.9], Is3::Box, [2.0, 5.0, 1.0]));
    assert_eq!(wall[1], "Thing is in its way: a wall.");
    let steep = first(solid([0.0, 0.0, 1.25], Is3::Ramp, [2.0, 4.0, 2.0]));
    assert!(steep[1].contains("63° steep"), "{steep:?}");
    let heavy = In3d {
        body: Some(Body3 {
            weight: Some(5.0),
            ..Body3::default()
        }),
        ..solid([0.0, 0.0, 0.9], Is3::Box, [1.0; 3])
    };
    let heavy = first(heavy);
    assert!(
        heavy[1].contains("weighs 5 t, too much for it"),
        "{heavy:?}"
    );
}

#[test]
fn everything_solid_near_is_outlined_as_it_goes() {
    let falls = In3d {
        body: Some(Body3::default()),
        ..solid([3.0, 0.0, 0.0], Is3::Box, [1.0; 3])
    };
    let (mut world, hero) = hero_before(falls);
    let all = world.solids3([0.0, 1.0, 0.0], 20.0, 10);
    let of = |name: &str| {
        let is = |s: &&Solid3| world.get(s.id).unwrap().name == name;
        all.iter().find(is).unwrap()
    };
    assert_eq!((all.len(), of("Floor").goes), (3, Goes::Still));
    assert_eq!(all.iter().find(|s| s.id == hero).unwrap().goes, Goes::Walks);
    let thing = of("Thing");
    assert_eq!((thing.goes, thing.lines.len()), (Goes::Awake, 12));
    assert!(
        thing
            .lines
            .iter()
            .flatten()
            .all(|p| (2.4..3.6).contains(&p[0]))
    );
    for _ in 0..30 {
        world.step_bodies(1.0 / 60.0, 16.0);
    }
    assert!(world.touches3([0.0; 3], 20.0).len() >= 3);
    assert!(world.solids3([0.0, 500.0, 0.0], 20.0, 10).is_empty());
}
