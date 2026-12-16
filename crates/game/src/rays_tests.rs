use super::*;
use crate::colliders::{Collider, FIRST_LAYER, NEW_BOX, Shape};
use crate::tiles::TileMap;
use crate::world::Transform;

const PER_UNIT: f32 = 16.0;
const EVERY_LAYER: u16 = u16::MAX;

/// Ground: solid tiles a unit each from -10 to 10 at row -1 (top at 0); a
/// one-way shelf from 2 to 4 with its top at 3; a line of ground from
/// (6, 0) up to (8, 2).
fn world() -> World {
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in -10..=10 {
        map.set((x, -1), Some("Grass"));
    }
    let entity = world.get_mut(ground).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    let shelf = world.spawn("Shelf", Transform::at([3.0, 2.5]));
    world.get_mut(shelf).unwrap().collider = Some(Collider {
        one_way: true,
        ..Collider::solid(Shape::Box {
            size: [2.0, 1.0],
            offset: [0.0, 0.0],
        })
    });
    let hill = world.spawn("Hill", Transform::default());
    world.get_mut(hill).unwrap().collider = Some(Collider::solid(Shape::Line {
        points: vec![[6.0, 0.0], [8.0, 2.0]],
    }));
    world
}

fn ray(from: [f32; 2], to: [f32; 2]) -> Ray {
    Ray {
        from,
        to,
        layers: EVERY_LAYER,
        one_way: OneWay::FromAbove,
        caster: None,
        infinite: false,
    }
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1.0e-4 && (a[1] - b[1]).abs() < 1.0e-4
}

fn name(world: &World, hit: &Hit) -> String {
    world.get(hit.entity).unwrap().name.clone()
}

#[test]
fn a_ray_down_finds_the_ground_with_its_point_normal_and_distance() {
    let mut world = world();
    let hit = world.ray(ray([0.0, 5.0], [0.0, -5.0]), PER_UNIT).unwrap();
    assert_eq!(name(&world, &hit), "Ground");
    assert!(near(hit.point, [0.0, 0.0]));
    assert!(near(hit.normal, [0.0, 1.0]));
    assert!((hit.distance - 5.0).abs() < 1.0e-4);
}

#[test]
fn a_clear_way_is_nothing_and_a_wall_faces_back_at_the_ray() {
    let mut world = world();
    assert!(world.ray(ray([0.0, 5.0], [5.0, 5.0]), PER_UNIT).is_none());
    // Across into the shelf's side, with every side counting.
    let hit = world
        .ray(
            Ray {
                one_way: OneWay::Always,
                ..ray([0.0, 2.5], [5.0, 2.5])
            },
            PER_UNIT,
        )
        .unwrap();
    assert!(near(hit.point, [2.0, 2.5]));
    assert!(near(hit.normal, [-1.0, 0.0]));
}

#[test]
fn one_way_platforms_are_met_as_asked() {
    let mut world = world();
    // From above, by default: down onto it, and not up through it.
    let down = world.ray(ray([3.0, 5.0], [3.0, -5.0]), PER_UNIT).unwrap();
    assert_eq!(name(&world, &down), "Shelf");
    assert!(near(down.point, [3.0, 3.0]));
    let up = world.ray(ray([3.0, 0.5], [3.0, 10.0]), PER_UNIT);
    assert!(up.is_none());
    // Always: up into its underside.
    let always = Ray {
        one_way: OneWay::Always,
        ..ray([3.0, 0.5], [3.0, 10.0])
    };
    assert!(near(world.ray(always, PER_UNIT).unwrap().point, [3.0, 2.0]));
    // Never: straight through to the ground.
    let never = Ray {
        one_way: OneWay::Never,
        ..ray([3.0, 5.0], [3.0, -5.0])
    };
    let through = world.ray(never, PER_UNIT).unwrap();
    assert_eq!(name(&world, &through), "Ground");
}

#[test]
fn a_line_of_ground_is_met_from_above_with_its_slope_as_normal() {
    let mut world = world();
    let hit = world.ray(ray([7.0, 5.0], [7.0, -5.0]), PER_UNIT).unwrap();
    assert_eq!(name(&world, &hit), "Hill");
    assert!(near(hit.point, [7.0, 1.0]));
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!(near(hit.normal, [-half, half]), "{:?}", hit.normal);
    // From under it, it passes through to the ground... or here, nothing.
    assert!(world.ray(ray([7.5, 0.5], [6.5, 3.0]), PER_UNIT).is_none());
}

#[test]
fn it_sees_only_its_layers_and_skips_its_casters_family_and_what_it_starts_in() {
    let mut world = world();
    let hero = world.spawn("Hero", Transform::at([0.0, 0.0]));
    world.get_mut(hero).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let sword = world.spawn_child(hero, "Sword", Transform::at([0.8, 0.5]));
    world.get_mut(sword).unwrap().collider = Some(Collider::solid(NEW_BOX));
    // From inside the hero, right: its own sword doesn't stop it.
    let own = Ray {
        caster: Some(hero),
        ..ray([0.0, 0.5], [5.0, 0.5])
    };
    assert!(world.ray(own, PER_UNIT).is_none());
    // Anyone else's ray from inside the hero gets out of it, but meets the
    // sword.
    let hit = world.ray(ray([0.0, 0.5], [5.0, 0.5]), PER_UNIT).unwrap();
    assert_eq!(name(&world, &hit), "Sword");
    // On another layer, the ground isn't seen.
    let other = Ray {
        layers: FIRST_LAYER << 1,
        ..ray([-5.0, 5.0], [-5.0, -5.0])
    };
    assert!(world.ray(other, PER_UNIT).is_none());
}

#[test]
fn nonsense_finds_nothing() {
    let mut world = world();
    assert!(
        world
            .ray(ray([f32::NAN, 0.0], [0.0, -5.0]), PER_UNIT)
            .is_none()
    );
    assert!(world.ray(ray([0.0, 5.0], [0.0, 5.0]), PER_UNIT).is_none());
}

#[test]
fn an_infinite_ray_goes_on_past_its_end_until_it_meets_something() {
    let mut world = world();
    let short = ray([-12.0, 5.0], [-11.0, 4.0]);
    assert!(world.ray(short, PER_UNIT).is_none());
    // The same way, on and on: down onto the ground at (-7, 0), far past
    // its end.
    let hit = world
        .ray(
            Ray {
                infinite: true,
                ..short
            },
            PER_UNIT,
        )
        .unwrap();
    assert!(near(hit.point, [-7.0, 0.0]), "{:?}", hit.point);
    assert!((hit.distance - 5.0 * 2f32.sqrt()).abs() < 1.0e-3);
    // Up and away into nothing, it ends once it's past every collider.
    let away = Ray {
        infinite: true,
        ..ray([0.0, 5.0], [0.0, 6.0])
    };
    assert!(world.ray(away, PER_UNIT).is_none());
    // Far away, a long way off, it's still found.
    let far = Ray {
        infinite: true,
        ..ray([-5_000.0, -0.5], [-4_999.0, -0.5])
    };
    let hit = world.ray(far, PER_UNIT).unwrap();
    assert_eq!(name(&world, &hit), "Ground");
    assert!(near(hit.point, [-10.0, -0.5]));
}
