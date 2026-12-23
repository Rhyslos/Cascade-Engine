use super::*;
use crate::zones::inside_outline;

/// A light at 2.5, 2.5 reaching 6, and rock in `cells`.
fn cave(cells: &[(i32, i32)]) -> World {
    let mut world = World::default();
    let ground = world.spawn("Rock", Transform::default());
    let mut map = TileMap::new("p", [16, 16]);
    let mut rock: crate::tiles::Tile =
        toml::from_str("name = \"Rock\"\npicture = \"p\"\nat = [0, 0]").unwrap();
    rock.stops_light = true;
    map.tiles = std::sync::Arc::new(vec![rock]);
    for cell in cells {
        map.set(*cell, Some("Rock"));
    }
    world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    let lamp = world.spawn("Lamp", Transform::at([2.5, 2.0]));
    world.get_mut(lamp).unwrap().light = Some(Box::new(Light {
        reach: 6.0,
        ..Light::default()
    }));
    world
}

const VIEW: Area = [[0.0, 0.0], [10.0, 10.0]];

fn shines_on(world: &World, p: [f32; 2]) -> bool {
    let lit = world.lit(VIEW, 16.0, 0.0);
    lit.iter().any(|l| inside_outline(&l.edge, p))
}

#[test]
fn rock_is_lit_and_what_is_behind_it_is_dark() {
    let world = cave(&[(5, 2)]);
    assert!(shines_on(&world, [4.5, 2.5]), "before it");
    assert!(shines_on(&world, [5.5, 2.5]), "the rock itself");
    assert!(!shines_on(&world, [6.5, 2.5]), "behind it");
    assert!(shines_on(&world, [5.5, 4.5]), "beside it");
    assert!(!shines_on(&world, [2.5, 9.0]), "too far");
}

#[test]
fn thick_rock_is_lit_about_a_cell_deep_with_no_light_between_its_cells() {
    let wall: Vec<(i32, i32)> = (4..10)
        .flat_map(|x| (-6..12).map(move |y| (x, y)))
        .collect();
    let world = cave(&wall);
    for y in 0..=20 {
        let y = y as f32 * 0.2 + 0.5;
        assert!(!shines_on(&world, [5.6, y]), "through the wall at {y}");
    }
    assert!(shines_on(&world, [4.5, 2.5]), "the wall's face");
}

#[test]
fn a_light_put_out_hidden_or_far_off_shines_on_nothing() {
    let mut world = cave(&[]);
    assert_eq!(world.lit(VIEW, 16.0, 0.0).len(), 1);
    assert!(
        world
            .lit([[50.0, 50.0], [60.0, 60.0]], 16.0, 0.0)
            .is_empty()
    );
    let lamp = world.having(Kind::Light)[0];
    world.get_mut(lamp).unwrap().hidden = true;
    assert!(world.lit(VIEW, 16.0, 0.0).is_empty());
    let entity = world.get_mut(lamp).unwrap();
    entity.hidden = false;
    entity.light.as_mut().unwrap().on = false;
    assert!(world.lit(VIEW, 16.0, 0.0).is_empty());
}

#[test]
fn a_flicker_wavers_a_little_and_never_goes_out() {
    let seen: Vec<f32> = (0..600)
        .map(|n| flicker(f64::from(n) / 60.0, 3).0)
        .collect();
    let (low, high) = (
        seen.iter().copied().fold(f32::MAX, f32::min),
        seen.iter().copied().fold(0.0, f32::max),
    );
    assert!(
        low > 0.8 && high <= 1.0 && high - low > 0.05,
        "{low} to {high}"
    );
}
