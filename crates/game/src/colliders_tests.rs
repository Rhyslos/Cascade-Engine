use super::*;
use crate::world::World;

/// A world with an entity at `at` carrying `collider`.
fn with(world: &mut World, at: Transform, collider: Collider) -> EntityId {
    let id = world.spawn("Thing", at);
    world.get_mut(id).unwrap().collider = Some(collider);
    id
}

fn close(a: Area, b: Area) -> bool {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(x, y)| (x - y).abs() < 1e-4)
}

#[test]
fn a_box_is_found_where_it_stands() {
    let mut world = World::default();
    let id = with(
        &mut world,
        Transform::at([5.0, 1.0]),
        Collider::solid(NEW_BOX),
    );
    let found = world.blocks_in([[4.0, 1.0], [5.0, 1.5]], 16.0);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].entity, id);
    assert_eq!(found[0].cell, None);
    assert!(!found[0].one_way);
    assert!(close(found[0].area, [[4.5, 1.0], [5.5, 2.0]]));
    assert!(world.blocks_in([[6.0, 0.0], [7.0, 1.0]], 16.0).is_empty());
}

#[test]
fn a_box_moves_grows_and_mirrors_with_its_entity_but_stays_upright() {
    let mut world = World::default();
    let shape = Shape::Box {
        size: [2.0, 1.0],
        offset: [1.0, 0.5],
    };
    let id = with(&mut world, Transform::default(), Collider::solid(shape));
    let area =
        |world: &mut World| world.blocks_in([[-100.0, -100.0], [100.0, 100.0]], 16.0)[0].area;
    assert!(close(area(&mut world), [[0.0, 0.0], [2.0, 1.0]]));
    *world.parts_mut(id).unwrap().1 = Transform {
        flip_x: true,
        scale: 2.0,
        ..Transform::at([10.0, 0.0])
    };
    assert!(
        close(area(&mut world), [[6.0, 0.0], [10.0, 2.0]]),
        "mirrored to the left, twice as big"
    );
    *world.parts_mut(id).unwrap().1 = Transform {
        rotation: std::f32::consts::FRAC_PI_2,
        ..Transform::at([0.0, 0.0])
    };
    let turned = area(&mut world);
    assert!(
        close(turned, [[-1.5, 0.5], [0.5, 1.5]]),
        "its middle turns round with it, but it stays upright: {turned:?}"
    );
}

#[test]
fn a_child_s_box_follows_its_parent() {
    let mut world = World::default();
    let parent = world.spawn("Cart", Transform::at([0.0, 0.0]));
    let wheel = world.spawn_child(parent, "Wheel", Transform::at([1.0, 0.0]));
    world.get_mut(wheel).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let here = [[29.0, 0.0], [32.0, 1.0]];
    assert!(world.blocks_in(here, 16.0).is_empty());
    world.parts_mut(parent).unwrap().1.position = [30.0, 0.0];
    let found = world.blocks_in(here, 16.0);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].entity, wheel);
}

#[test]
fn one_way_is_said() {
    let mut world = World::default();
    with(
        &mut world,
        Transform::default(),
        Collider {
            shape: NEW_BOX,
            one_way: true,
            layers: crate::colliders::FIRST_LAYER,
            carries: false,
            turns: false,
            rounded: 0.0,
            never: Vec::new(),
            on: true,
            surface: None,
            walked_over: Vec::new(),
        },
    );
    assert!(world.blocks_in([[0.0, 0.0], [0.0, 0.0]], 16.0)[0].one_way);
}

#[test]
fn removing_a_collider_or_its_entity_takes_it_away() {
    let mut world = World::default();
    let a = with(&mut world, Transform::default(), Collider::solid(NEW_BOX));
    let b = with(&mut world, Transform::default(), Collider::solid(NEW_BOX));
    let here = [[0.0, 0.0], [0.1, 0.1]];
    assert_eq!(world.blocks_in(here, 16.0).len(), 2);
    world.get_mut(a).unwrap().collider = None;
    world.despawn(b);
    assert!(world.blocks_in(here, 16.0).is_empty());
}

/// A tile map of 16-pixel cells, painted at `cells`, on an entity with a
/// tiles collider.
fn ground(world: &mut World, at: Transform, cells: &[(i32, i32)]) -> EntityId {
    let id = with(world, at, Collider::solid(Shape::Tiles));
    let mut map = TileMap::new("tiles", [16, 16]);
    for cell in cells {
        map.set(*cell, Some("dirt"));
    }
    world.get_mut(id).unwrap().tiles = Some(Box::new(map));
    id
}

#[test]
fn a_tile_map_blocks_with_its_painted_cells_neighbours_in_a_row_as_one() {
    let mut world = World::default();
    let id = ground(
        &mut world,
        Transform::default(),
        &[(0, 0), (1, 0), (2, 0), (1, 1), (5, 0)],
    );
    let found = world.blocks_in([[0.5, 0.5], [2.5, 1.5]], 16.0);
    let cells: Vec<_> = found.iter().map(|b| b.cell.unwrap()).collect();
    assert_eq!(
        cells,
        vec![(0, 0), (1, 1)],
        "the painted cells under the box, row by row, each run by its first"
    );
    assert!(found.iter().all(|b| b.entity == id));
    assert!(
        close(found[0].area, [[0.0, 0.0], [3.0, 1.0]]),
        "three cells, one box"
    );
    assert!(close(found[1].area, [[1.0, 1.0], [2.0, 2.0]]));
    assert!(
        world.blocks_in([[3.2, 0.2], [4.8, 0.8]], 16.0).is_empty(),
        "an empty cell blocks nothing"
    );
    // At 32 pixels a unit, each cell is half a unit.
    let small = world.blocks_in([[0.6, 0.1], [0.9, 0.2]], 32.0);
    assert_eq!(small.len(), 1);
    assert_eq!(small[0].cell, Some((1, 0)));
    // A turned map's cells stay one each.
    world.parts_mut(id).unwrap().1.rotation = 0.5;
    assert!(world.blocks_in([[-9.0, -9.0], [9.0, 9.0]], 16.0).len() >= 5);
}

#[test]
fn painting_and_moving_a_map_keep_its_cells_found() {
    let mut world = World::default();
    let id = ground(&mut world, Transform::default(), &[(0, 0)]);
    let far = [[40.5, 0.5], [40.6, 0.6]];
    assert!(world.blocks_in(far, 16.0).is_empty());
    let map = world.get_mut(id).unwrap().tiles.as_deref_mut().unwrap();
    map.set((40, 0), Some("dirt"));
    assert_eq!(world.blocks_in(far, 16.0)[0].cell, Some((40, 0)));
    world.parts_mut(id).unwrap().1.position = [100.0, 0.0];
    assert!(world.blocks_in(far, 16.0).is_empty());
    assert_eq!(
        world.blocks_in([[140.5, 0.5], [140.6, 0.6]], 16.0)[0].cell,
        Some((40, 0))
    );
}

#[test]
fn tiles_without_a_map_block_nothing() {
    let mut world = World::default();
    with(
        &mut world,
        Transform::default(),
        Collider::solid(Shape::Tiles),
    );
    assert!(world.blocks_in([[-9.0, -9.0], [9.0, 9.0]], 16.0).is_empty());
}

#[test]
fn a_big_question_over_a_big_map_finds_the_same_cells() {
    let mut world = World::default();
    let cells: Vec<(i32, i32)> = (0..300).flat_map(|x| [(x, 0), (x, x % 7)]).collect();
    ground(&mut world, Transform::at([0.5, 0.0]), &cells);
    // A box over more cells than are looked at one by one.
    let big = world.blocks_in([[-10.0, -10.0], [400.0, 100.0]], 16.0);
    let mut painted: Vec<(i32, i32)> = cells.clone();
    painted.sort_unstable_by_key(|at| (at.1, at.0));
    painted.dedup();
    // Each run of neighbours in a row, by its first cell.
    let expected: Vec<(i32, i32)> = painted
        .iter()
        .enumerate()
        .filter(|(n, at)| *n == 0 || painted[n - 1] != (at.0 - 1, at.1))
        .map(|(_, at)| *at)
        .collect();
    let found: Vec<_> = big.iter().map(|b| b.cell.unwrap()).collect();
    assert_eq!(found, expected, "row by row, each run once");
    assert_eq!(found[0], (0, 0), "the bottom row is one box");
}

mod random {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn what_blocks_is_what_looking_at_everything_finds(
            boxes in prop::collection::vec((-40.0f32..40.0, -40.0f32..40.0, 0.0f32..6.0, 0.0f32..6.0, any::<bool>()), 0..30),
            moves in prop::collection::vec((0usize..30, -40.0f32..40.0, -40.0f32..40.0), 0..20),
            asks in prop::collection::vec((-50.0f32..50.0, -50.0f32..50.0, 0.0f32..20.0), 1..6),
        ) {
            let mut world = World::default();
            let ids: Vec<EntityId> = boxes
                .iter()
                .map(|(x, y, w, h, one_way)| {
                    with(&mut world, Transform::at([*x, *y]), Collider {
                        shape: Shape::Box { size: [*w, *h], offset: [0.0, *h / 2.0] },
                        one_way: *one_way,
                        layers: crate::colliders::FIRST_LAYER,
                        carries: false,
                        turns: false,
                        rounded: 0.0,
                        never: Vec::new(),
                        on: true,
                        surface: None,
                        walked_over: Vec::new(),
                    })
                })
                .collect();
            world.blocks_in([[0.0, 0.0], [1.0, 1.0]], 16.0);
            for (n, x, y) in moves {
                if let Some(id) = ids.get(n) {
                    world.parts_mut(*id).unwrap().1.position = [x, y];
                }
            }
            for (x, y, side) in asks {
                let area = [[x, y], [x + side, y + side]];
                let found: Vec<EntityId> = world.blocks_in(area, 16.0).iter().map(|b| b.entity).collect();
                let every: Vec<EntityId> = world
                    .iter()
                    .filter(|(id, e)| {
                        let placed = world.world_transform(*id).unwrap();
                        let Some(Collider { shape: Shape::Box { size, offset }, .. }) = e.collider else {
                            return false;
                        };
                        meet(&box_area(&placed, size, offset), &area)
                    })
                    .map(|(id, _)| id)
                    .collect();
                prop_assert_eq!(found, every);
            }
        }
    }
}

#[test]
fn asking_into_a_kept_list_gives_exactly_what_a_new_list_gets() {
    // A list kept from one question to the next starts empty each time,
    // and holds what a fresh question finds.
    let mut world = World::default();
    for n in 0..20 {
        let id = world.spawn("Crate", Transform::at([n as f32, 0.0]));
        world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    }
    let mut kept = Vec::new();
    for x in [0.0f32, 5.5, 12.0, 40.0, 3.0] {
        let area = [[x, -0.5], [x + 2.0, 0.5]];
        world.blocks_into(area, 16.0, &mut kept);
        let fresh = world.blocks_in(area, 16.0);
        assert_eq!(kept, fresh, "at {x}");
    }
}

#[test]
fn a_tile_that_isn_t_solid_is_walked_over() {
    use crate::tiles::{Tile, TileMap};
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    map.tiles = std::sync::Arc::new(vec![
        Tile {
            plays: crate::tiles::Plays::Loop,
            random_start: false,
            folder: String::new(),
            pivot: None,
            one_way: false,
            others: Vec::new(),
            kept_off: false,
            stops_light: false,
            round: None,
            labels: Vec::new(),
            asset: None,
            part: None,
            outline: Vec::new(),
            random: Vec::new(),
            weight: 1,
            stands: 0,
            frames: Vec::new(),
            speed: crate::tiles::FRAME_SPEED,
            joins: String::new(),
            sides: 0,
            name: "Wall".into(),
            picture: "tiles".into(),
            at: [0, 0],
            solid: true,
            material: String::new(),
            strength: 0.0,
            tag: String::new(),
        },
        Tile {
            plays: crate::tiles::Plays::Loop,
            random_start: false,
            folder: String::new(),
            pivot: None,
            one_way: false,
            others: Vec::new(),
            kept_off: false,
            stops_light: false,
            round: None,
            labels: Vec::new(),
            asset: None,
            part: None,
            outline: Vec::new(),
            random: Vec::new(),
            weight: 1,
            stands: 0,
            frames: Vec::new(),
            speed: crate::tiles::FRAME_SPEED,
            joins: String::new(),
            sides: 0,
            name: "Floor".into(),
            picture: "tiles".into(),
            at: [1, 0],
            solid: false,
            material: String::new(),
            strength: 0.0,
            tag: String::new(),
        },
    ]);
    map.set((0, 0), Some("Wall"));
    map.set((1, 0), Some("Floor"));
    let entity = world.get_mut(ground).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    // Cells are a unit each at 16 pixels a unit.
    let mut blocks = |x: f32| {
        !world
            .blocks_in([[x + 0.25, 0.25], [x + 0.75, 0.75]], 16.0)
            .is_empty()
    };
    assert!(blocks(0.0), "the wall blocks");
    assert!(!blocks(1.0), "the floor is walked over");
}

#[test]
fn a_tile_s_outline_moves_with_its_pivot() {
    use crate::tiles::{Tile, TileMap};
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    // A post: its left half of the cell, its art drawn from x 0 to 8.
    let post = |pivot| Tile {
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot,
        round: None,
        labels: Vec::new(),
        asset: None,
        part: None,
        outline: vec![[0.0, 0.0], [8.0, 0.0], [8.0, 16.0], [0.0, 16.0]],
        random: Vec::new(),
        weight: 1,
        stands: 0,
        frames: Vec::new(),
        speed: crate::tiles::FRAME_SPEED,
        joins: String::new(),
        sides: 0,
        name: "Post".into(),
        picture: "tiles".into(),
        at: [0, 0],
        solid: true,
        material: String::new(),
        strength: 0.0,
        tag: String::new(),
    };
    map.tiles = std::sync::Arc::new(vec![post(None)]);
    map.set((0, 0), Some("Post"));
    let entity = world.get_mut(ground).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    let blocks = |world: &mut World, x: f32| {
        !world
            .blocks_in([[x, 0.25], [x + 0.1, 0.5]], 16.0)
            .is_empty()
    };
    assert!(
        blocks(&mut world, 0.2) && !blocks(&mut world, 0.7),
        "the left half"
    );
    // Its pivot on its art's middle (4, 16): moved 4 pixels right, a
    // quarter of the cell, as its picture is.
    let map = world.get_mut(ground).unwrap().tiles.as_mut().unwrap();
    map.tiles = std::sync::Arc::new(vec![post(Some([4.0, 16.0]))]);
    assert!(!blocks(&mut world, 0.1) && blocks(&mut world, 0.4) && blocks(&mut world, 0.65));
}

#[test]
fn a_shape_is_outlined_where_it_blocks() {
    let mut placed = Transform::at([3.0, 1.0]);
    placed.rotation = 0.7;
    let size = [2.0, 1.0];
    let offset = [0.5, 0.5];
    let shapes = [
        Shape::Box { size, offset },
        Shape::Pill { size, offset },
        Shape::Pill {
            size: [1.0, 2.0],
            offset,
        },
        Shape::Circle {
            radius: 0.6,
            offset,
        },
    ];
    for shape in shapes {
        for (turns, rounded) in [(true, 0.0), (true, 0.3), (false, 0.3)] {
            let collider = Collider {
                turns,
                rounded,
                ..Collider::solid(shape.clone())
            };
            let points = outline(&placed, &collider).unwrap();
            let real = crate::shaped::Real::of(&placed, &collider).unwrap();
            let middle = placed.then(&Transform::at(offset)).position;
            for p in points {
                let by = |t: f32| [0, 1].map(|n| middle[n] + (p[n] - middle[n]) * t);
                assert!(
                    real.holds(by(0.999)) && !real.holds(by(1.01)),
                    "{collider:?}"
                );
            }
        }
    }
}
