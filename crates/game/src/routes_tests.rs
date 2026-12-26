use super::*;
use crate::colliders::{Collider, Shape};

/// A map 12 by 7 cells, a unit each, with a wall up `x` = 5 from the
/// bottom to `top`, and a villager in the cell 1, 1.
fn town(top: i32) -> (World, EntityId) {
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("p", [16, 16]);
    for x in 0..12 {
        for y in 0..7 {
            map.set((x, y), Some("Grass"));
        }
    }
    world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    let walls = world.spawn("Walls", Transform::default());
    let mut map = TileMap::new("p", [16, 16]);
    for y in 0..=top {
        map.set((5, y), Some("Wall"));
    }
    let walls = world.get_mut(walls).unwrap();
    walls.tiles = Some(Box::new(map));
    walls.collider = Some(Collider::solid(Shape::Tiles));
    let villager = world.spawn("Mira", Transform::at([1.5, 1.5]));
    world.get_mut(villager).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [0.6, 0.4],
        offset: [0.0, 0.2],
    }));
    (world, villager)
}

#[test]
fn someone_walks_round_a_wall_and_arrives_where_they_were_sent() {
    let (mut world, mira) = town(4);
    let to = [9.25, 1.75];
    let way = world.find_way(mira, to, 16.0).unwrap();
    assert_eq!(way.last(), Some(&to));
    let mut ahead = way;
    ahead.reverse();
    world.get_mut(mira).unwrap().walk = Some(Box::new(Walk {
        ahead,
        speed: 3.0,
        stuck: 0.0,
    }));
    let mut highest = 0.0_f32;
    let mut ticks = 0;
    loop {
        ticks += 1;
        let (moved, arrived) = world.walk_ways(1.0 / 60.0, 0.0, 16.0);
        assert_eq!(moved, [mira]);
        let (_, area, layers) = world.mover(mira).unwrap();
        let hits = world.blocks_in(area, 16.0);
        let hits = hits.iter().filter(|b| b.entity != mira);
        assert_eq!(
            hits.filter(|b| b.layers & layers != 0).count(),
            0,
            "in the wall"
        );
        highest = highest.max(world.local(mira).unwrap().position[1]);
        if arrived == [mira] {
            break;
        }
        assert!(ticks < 1000, "never arrives");
    }
    assert_eq!(world.local(mira).unwrap().position, to);
    assert!(highest > 5.0, "over the top of the wall: {highest}");
    assert!(world.get(mira).unwrap().walk.is_none());
    assert!(world.walk_ways(1.0, 0.0, 16.0).0.is_empty(), "arrived once");
}

#[test]
fn a_wall_right_across_leaves_no_way_and_someone_in_the_way_is_no_wall() {
    let (mut world, mira) = town(6);
    assert_eq!(world.find_way(mira, [9.5, 1.5], 16.0), None);
    assert_eq!(world.find_way(mira, [40.0, 1.5], 16.0), None, "off the map");
    let (mut world, mira) = town(5);
    // Someone standing in the only gap, who walks about too.
    let tom = world.spawn("Tom", Transform::at([5.5, 6.2]));
    let collider = world.get(mira).unwrap().collider.clone();
    let made = world.get_mut(tom).unwrap();
    made.collider = collider;
    assert_eq!(world.find_way(mira, [9.5, 1.5], 16.0), None);
    world.get_mut(tom).unwrap().character = Some(Box::default());
    assert!(world.find_way(mira, [9.5, 1.5], 16.0).is_some());
}

#[test]
fn something_that_blocks_is_walked_up_to() {
    let (mut world, mira) = town(4);
    let counter = world.spawn("Counter", Transform::at([3.5, 1.5]));
    let collider = Collider::solid(Shape::Box {
        size: [1.0, 1.0],
        offset: [0.0, 0.0],
    });
    world.get_mut(counter).unwrap().collider = Some(collider);
    let way = world.find_way(mira, [3.5, 1.5], 16.0).unwrap();
    assert_eq!(way.last(), Some(&[2.5, 1.5]), "beside it, on the near side");
}

#[test]
fn a_straight_way_is_one_point_and_the_same_every_time() {
    let (mut world, mira) = town(0);
    assert_eq!(world.find_way(mira, [1.5, 5.5], 16.0).unwrap().len(), 1);
    let first = world.find_way(mira, [10.5, 4.5], 16.0);
    assert_eq!(world.find_way(mira, [10.5, 4.5], 16.0), first);
    let here = world.find_way(mira, [1.6, 1.4], 16.0).unwrap();
    assert_eq!(here, [[1.6, 1.4]], "within its own cell");
}

#[test]
fn a_tile_villagers_keep_off_is_gone_round_and_never_walked_to() {
    let (mut world, mira) = town(0);
    let ground = world.iter().find(|(_, e)| e.name == "Ground").unwrap().0;
    let map = world.get_mut(ground).unwrap().tiles.as_mut().unwrap();
    let mut bed: crate::tiles::Tile =
        toml::from_str("name = \"Bed\"\npicture = \"p\"\nat = [0, 0]\nsolid = false").unwrap();
    bed.kept_off = true;
    map.tiles = std::sync::Arc::new(vec![bed]);
    for y in 0..6 {
        map.set((3, y), Some("Bed"));
    }
    let way = world.find_way(mira, [4.5, 1.5], 16.0).unwrap();
    assert!(way.iter().any(|p| p[1] > 6.0), "round the top: {way:?}");
    let to_it = world.find_way(mira, [3.5, 1.5], 16.0).unwrap();
    assert_eq!(to_it.last(), Some(&[2.5, 1.5]), "up to it");
}

#[test]
fn what_one_found_is_used_by_the_next_and_forgotten_as_something_changes() {
    let (mut world, mira) = town(4);
    let walls = world.iter().find(|(_, e)| e.name == "Walls").unwrap().0;
    let character = Some(Box::new(crate::character::Character::default()));
    world.get_mut(mira).unwrap().character = character.clone();
    let tom = world.spawn("Tom", Transform::at([2.5, 1.5]));
    let collider = world.get(mira).unwrap().collider.clone();
    let one = world.get_mut(tom).unwrap();
    (one.character, one.collider) = (character, collider);
    let to = [9.5, 1.5];
    let round = world.find_way(mira, to, 16.0).unwrap();
    assert!(round.len() > 1 && world.known_cells.is_some());
    // Setting off herself, she isn't in the way: it's still known.
    world.get_mut(mira).unwrap().walk = None;
    assert!(world.known_cells.is_some());
    assert!(world.find_way(tom, to, 16.0).unwrap().len() > 1);
    // A gap in the wall is gone through at once, and closed, not.
    let gap = |world: &mut World, tile: Option<&str>| {
        let map = world.get_mut(walls).unwrap().tiles.as_mut().unwrap();
        map.set((5, 1), tile);
        world.find_way(tom, to, 16.0).unwrap().len()
    };
    assert_eq!(gap(&mut world, None), 1);
    assert!(gap(&mut world, Some("Wall")) > 1);
    // Nor through the wall moved, or gone.
    world.place_mut(walls).unwrap().position = [0.0, 20.0];
    assert_eq!(world.find_way(mira, to, 16.0).unwrap().len(), 1);
    world.place_mut(walls).unwrap().position = [0.0, 0.0];
    assert!(world.find_way(mira, to, 16.0).unwrap().len() > 1);
    world.despawn(walls);
    assert_eq!(world.find_way(mira, to, 16.0).unwrap().len(), 1);
}
