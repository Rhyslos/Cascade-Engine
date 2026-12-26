use super::*;
use crate::colliders::NEW_BOX;
use crate::tiles::Tile;
use std::sync::Arc;

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn thing(world: &mut World, at: [f32; 2], shape: Shape, breaks: Option<Breaks>) -> EntityId {
    let id = world.spawn("Vase", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.look = Some(Look::new("vase"));
    entity.collider = Some(Collider {
        turns: true,
        ..Collider::solid(shape)
    });
    entity.body = Some(Box::default());
    entity.breaks = breaks.map(Box::new);
    id
}

fn floor(world: &mut World) -> EntityId {
    let id = world.spawn("Floor", Transform::at([0.0, -0.5]));
    world.get_mut(id).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [80.0, 1.0],
        offset: [0.0, 0.0],
    }));
    id
}

fn run(world: &mut World, ticks: u32) -> Vec<EntityId> {
    let mut broken = Vec::new();
    for _ in 0..ticks {
        world.step_bodies(TICK, PER_UNIT);
        let done = world.break_due(TICK, PER_UNIT);
        for id in done.broken.iter().chain(&done.faded) {
            world.despawn(*id);
        }
        broken.extend(done.broken);
    }
    broken
}

#[test]
fn the_bits_weigh_and_move_as_the_whole_did() {
    let mut world = World::default();
    world.set_gravity([0.0, 0.0]);
    let holed = Shape::Outline {
        points: vec![[-1.0, -1.0], [1.0, -1.0], [1.4, 1.0], [-1.0, 1.0]],
        holes: vec![vec![[-0.3, -0.3], [0.3, -0.3], [0.3, 0.3], [-0.3, 0.3]]],
    };
    let id = thing(&mut world, [3.0, 4.0], holed, None);
    world.get_mut(id).unwrap().body.as_mut().unwrap().weight = Some(8.0);
    world.place_mut(id).unwrap().rotation = 0.6;
    world.step_bodies(TICK, PER_UNIT);
    world.set_speed(id, Some([5.0, -2.0]), Some(3.0), PER_UNIT);
    let (whole, middle) = world.weight_of(id).unwrap();
    let bits = world.shatter(id, 9, Some([3.0, 4.0]), PER_UNIT);
    assert!(bits.len() >= 7, "{}", bits.len());
    world.despawn(id);
    // Asked about at once, before they've gone anywhere.
    world.step_bodies(1.0e-4, PER_UNIT);
    let (mut weight, mut moves, mut spins) = (0.0, [0.0, 0.0], 0.0);
    let mut turns = 0.0;
    for bit in &bits {
        let (own, at) = world.weight_of(*bit).unwrap();
        let (moving, spinning) = world.speed_of(*bit).unwrap();
        weight += own;
        moves = [0, 1].map(|n| moves[n] + moving[n] * own);
        let from = [at[0] - middle[0], at[1] - middle[1]];
        let own_turning = own * (from[0] * from[0] + from[1] * from[1]);
        spins += own * (from[0] * (moving[1] + 2.0) - from[1] * (moving[0] - 5.0));
        turns += own_turning;
        assert!((spinning - 3.0).abs() < 0.05, "{spinning}");
    }
    assert!((weight - whole).abs() < 0.05, "{weight} of {whole}");
    assert!((moves[0] / weight - 5.0).abs() < 0.1 && (moves[1] / weight + 2.0).abs() < 0.1);
    assert!((spins / turns - 3.0).abs() < 0.3, "{}", spins / turns);
}

#[test]
fn a_hard_landing_breaks_it_and_a_soft_one_doesn_t_and_its_bits_fade() {
    let mut world = World::default();
    floor(&mut world);
    let breaks = Breaks {
        lasts: 1.0,
        ..Breaks::default()
    };
    let low = thing(&mut world, [-5.0, 0.5], NEW_BOX, Some(breaks.clone()));
    let high = thing(&mut world, [5.0, 12.0], NEW_BOX, Some(breaks));
    assert_eq!(run(&mut world, 60), [high]);
    assert!(world.lives(low));
    let bits = |world: &World| {
        world
            .iter()
            .filter(|(_, e)| e.name.starts_with("VaseBit"))
            .count()
    };
    assert!(bits(&world) >= 5);
    for (_, e) in world.iter().filter(|(_, e)| e.name.starts_with("VaseBit")) {
        assert!(e.look.as_ref().unwrap().shard.is_some());
    }
    run(&mut world, 180);
    assert_eq!(bits(&world), 0, "they fade away");
}

#[test]
fn a_slice_makes_two_and_a_miss_none_and_a_blast_breaks_too() {
    let mut world = World::default();
    let id = thing(&mut world, [0.0, 0.0], NEW_BOX, Some(Breaks::default()));
    assert!(world.slice(id, [0.0, 5.0], [1.0, 0.0], PER_UNIT).is_empty());
    assert!(world.get(id).unwrap().collider.as_ref().unwrap().on);
    let two = world.slice(id, [0.0, 0.5], [1.0, 0.2], PER_UNIT);
    assert_eq!(two.len(), 2);
    let pot = thing(&mut world, [9.0, 0.0], NEW_BOX, Some(Breaks::default()));
    world.blast([9.0, 1.5], 3.0, 40.0, true, PER_UNIT);
    let done = world.break_due(TICK, PER_UNIT);
    assert_eq!(done.broken, [pot]);
}

/// A map of brick, which breaks, and rock, which doesn't.
fn bricks(world: &mut World, rows: &[&str]) -> EntityId {
    let mut map = TileMap::new("walls", [16, 16]);
    let tile = |name: &str, strength: f32| Tile {
        name: name.to_string(),
        strength,
        ..crate::body_ground::tests::plain_tile()
    };
    map.tiles = Arc::new(vec![tile("Brick", 5.0), tile("Rock", 0.0)]);
    for (y, row) in rows.iter().rev().enumerate() {
        for (x, letter) in row.chars().enumerate() {
            let name = match letter {
                'b' => "Brick",
                'r' => "Rock",
                _ => continue,
            };
            map.set((x as i32, y as i32), Some(name));
        }
    }
    let id = world.spawn("Wall", Transform::default());
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    id
}

fn left(world: &World, id: EntityId) -> usize {
    world.get(id).unwrap().tiles.as_ref().unwrap().len()
}

#[test]
fn tiles_break_out_and_what_s_left_hanging_comes_down_as_one() {
    let mut world = World::default();
    // An arm of bricks held out from a rock wall.
    let wall = bricks(
        &mut world,
        &["r.....", "rbbbbb", "r...bb", "r.....", "rrrrrr"],
    );
    let count = world.break_tiles([1.5, 3.5], 0.1, f32::INFINITY, PER_UNIT);
    assert_eq!(count, 1);
    assert_eq!(left(&world, wall), 17 - 7, "the arm's out of the map");
    let (chunk, entity) = world.iter().find(|(_, e)| e.name == "WallChunk").unwrap();
    assert_eq!(entity.children().len(), 6);
    let high = world.world_transform(chunk).unwrap().position[1];
    run(&mut world, 60);
    let now = world.world_transform(chunk).unwrap().position[1];
    assert!(now < high - 0.8, "and falls: {high} {now}");
    // What still holds on stays.
    let mut world = World::default();
    let wall = bricks(&mut world, &["rbbbr", "r...r", "rrrrr"]);
    assert_eq!(
        world.break_tiles([2.5, 2.5], 0.1, f32::INFINITY, PER_UNIT),
        1
    );
    assert_eq!(left(&world, wall), 11);
    // Too weak a blow, and rock, never.
    assert_eq!(world.break_tiles([1.5, 2.5], 0.1, 1.0, PER_UNIT), 0);
    assert_eq!(
        world.break_tiles([0.5, 0.5], 0.4, f32::INFINITY, PER_UNIT),
        0
    );
}

#[test]
fn something_heavy_falls_through_a_brick_floor() {
    let mut world = World::default();
    let wall = bricks(
        &mut world,
        &["r......r", "rbbbbbbr", "r......r", "rrrrrrrr"],
    );
    let ball = thing(&mut world, [4.0, 12.0], NEW_BOX, None);
    world.get_mut(ball).unwrap().body.as_mut().unwrap().weight = Some(20.0);
    let before = left(&world, wall);
    run(&mut world, 120);
    assert!(left(&world, wall) < before);
    let y = world.world_transform(ball).unwrap().position[1];
    assert!(y < 2.4, "it's through: {y}");
}

#[test]
fn bits_go_on_in_a_saved_game() {
    let mut world = World::default();
    floor(&mut world);
    let id = thing(&mut world, [0.0, 3.0], NEW_BOX, Some(Breaks::default()));
    world.shatter(id, 5, None, PER_UNIT);
    world.despawn(id);
    run(&mut world, 30);
    let (text, _) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut back, _) = crate::level::read_numbered(&text).unwrap();
    assert_eq!(back.lying.len(), world.lying.len());
    let shards = back
        .iter()
        .filter(|(_, e)| e.look.as_ref().is_some_and(|l| l.shard.is_some()));
    assert_eq!(shards.count(), world.lying.len());
    run(&mut back, 600);
    assert_eq!(back.iter().count(), 1, "only the floor's left");
}

#[test]
fn broken_tiles_are_made_of_what_they_were_in_the_map() {
    let mut world = World::default();
    let wall = bricks(&mut world, &["r....", "rbbbb", "r....", "rrrrr"]);
    let map = world.get_mut(wall).unwrap().tiles.as_mut().unwrap();
    Arc::make_mut(&mut map.tiles)[0].material = "Glass".to_string();
    world.break_tiles([1.5, 2.5], 0.1, f32::INFINITY, PER_UNIT);
    let (mut bits, mut tiles) = (0, 0);
    for (id, entity) in world.iter().filter(|(id, _)| *id != wall) {
        let Some(collider) = &entity.collider else {
            continue;
        };
        let made_of = collider.surface.as_ref().map(|s| s.material.as_str());
        assert_eq!(made_of, Some("Glass"), "{}", entity.name);
        match entity.parent() {
            Some(_) => tiles += 1,
            None => bits += 1,
        }
        assert!(world.lives(id));
    }
    assert!(bits > 1 && tiles == 3, "{bits} bits, {tiles} tiles");
}

#[test]
fn a_big_blast_breaks_every_tile_but_leaves_no_more_bits_than_may_lie_about() {
    let mut world = World::default();
    let row = "b".repeat(30);
    let wall = bricks(&mut world, &vec![row.as_str(); 20]);
    let count = world.break_tiles([15.0, 10.0], 9.0, f32::INFINITY, PER_UNIT);
    assert!(count > 200);
    assert!(left(&world, wall) <= 600 - count);
    assert!(
        (150..=MOST_LYING).contains(&world.lying.len()),
        "{}",
        world.lying.len()
    );
    // And one after another, soon none but the last.
    for n in 0..5 {
        let wall = bricks(&mut world, &vec![row.as_str(); 20]);
        world.place_mut(wall).unwrap().position[0] = 100.0 * n as f32 + 100.0;
        world.break_tiles(
            [100.0 * n as f32 + 115.0, 10.0],
            9.0,
            f32::INFINITY,
            PER_UNIT,
        );
        run(&mut world, 1);
        assert!(world.lying.len() <= 2 * MOST_LYING, "{}", world.lying.len());
    }
}

#[test]
fn what_s_left_hanging_comes_down_with_every_place_it_s_solid_in() {
    let mut world = World::default();
    let wall = bricks(&mut world, &["r...", "rbbb", "rrrr"]);
    // Only the bricks' top and bottom quarters are solid.
    let map = world.get_mut(wall).unwrap().tiles.as_mut().unwrap();
    let mut tiles = map.tiles.to_vec();
    let strip = |from: f32| {
        vec![
            [0.0, from],
            [16.0, from],
            [16.0, from + 4.0],
            [0.0, from + 4.0],
        ]
    };
    for tile in tiles.iter_mut().filter(|t| t.strength > 0.0) {
        (tile.outline, tile.others) = (strip(0.0), vec![strip(12.0)]);
    }
    map.tiles = std::sync::Arc::new(tiles);
    for x in 1..4 {
        map.set((x, 0), None);
    }
    world.break_tiles([1.5, 1.5], 0.1, f32::INFINITY, PER_UNIT);
    let (chunk, _) = world.iter().find(|(_, e)| e.name == "WallChunk").unwrap();
    world.step_bodies(1.0 / 60.0, PER_UNIT);
    let (weight, _) = world.weight_of(chunk).unwrap();
    assert!(
        (weight - 1.0).abs() < 0.01,
        "two tiles, half solid: {weight}"
    );
}

/// A rock wall with a window three cells across and two up, painted `turn`.
fn windowed(world: &mut World, turn: crate::turns::Turn) -> EntityId {
    let wall = bricks(
        world,
        &["rrrrrrr", "r.....r", "r.....r", "r.....r", "rrrrrrr"],
    );
    let map = world.get_mut(wall).unwrap().tiles.as_mut().unwrap();
    let mut tiles = map.tiles.to_vec();
    for j in 0..2 {
        for i in 0..3 {
            let name = match [i, j] {
                [0, 0] => "Window".to_string(),
                at => crate::tiles::asset_cell_name("Window", at),
            };
            tiles.push(Tile {
                name,
                strength: if [i, j] == [0, 0] { 5.0 } else { 0.0 },
                part: Some([0, 0, 48, 32]),
                asset: Some(crate::tiles::AssetPart {
                    name: "Window".into(),
                    at: [i, j],
                    span: [3, 2],
                }),
                ..crate::body_ground::tests::plain_tile()
            });
        }
    }
    map.tiles = Arc::new(tiles);
    map.paint_turned((1, 1), Some("Window"), turn);
    wall
}

#[test]
fn a_tile_bigger_than_a_cell_breaks_whole_whichever_cell_is_hit() {
    use crate::turns::Turn;
    let quarter = Turn::default().then_turned();
    for turn in [Turn::default(), quarter, Turn::default().then_mirrored()] {
        for hit in [[1.5, 1.5], [2.5, 2.5]] {
            let mut world = World::default();
            let wall = windowed(&mut world, turn);
            let before = left(&world, wall);
            assert_eq!(world.break_tiles(hit, 0.1, f32::INFINITY, PER_UNIT), 1);
            assert_eq!(before - left(&world, wall), 6, "all its cells go");
            let bits: Vec<_> = world.iter().filter(|(_, e)| e.body.is_some()).collect();
            assert!(bits.len() > 4, "{}", bits.len());
            // Together they're as big as it was, where it was.
            let size: f32 = bits.iter().map(|(_, e)| area(e)).sum();
            assert!((size - 6.0).abs() < 0.1, "{size}");
            let [w, h] = turn.span([3, 2]).map(|v| v as f32);
            for (id, _) in &bits {
                let [x, y] = world.middle_of(*id, PER_UNIT).unwrap();
                assert!((1.0..=1.0 + w).contains(&x) && (1.0..=1.0 + h).contains(&y));
            }
        }
    }
}

/// How big a bit's collider is.
fn area(entity: &crate::world::Entity) -> f32 {
    let Some(Shape::Outline { points, .. }) = entity.collider.as_ref().map(|c| &c.shape) else {
        return 0.0;
    };
    let points: Vec<V2> = points.iter().map(|p| V2 { x: p[0], y: p[1] }).collect();
    physics::cutting::area(&points).abs()
}

#[test]
fn a_tile_solid_in_two_places_breaks_in_both() {
    let mut world = World::default();
    let wall = bricks(&mut world, &["b"]);
    let map = world.get_mut(wall).unwrap().tiles.as_mut().unwrap();
    let mut tiles = map.tiles.to_vec();
    let bar = |from: f32| {
        vec![
            [from, 0.0],
            [from + 4.0, 0.0],
            [from + 4.0, 16.0],
            [from, 16.0],
        ]
    };
    tiles[0].outline = bar(0.0);
    tiles[0].others = vec![bar(12.0)];
    map.tiles = Arc::new(tiles);
    world.break_tiles([0.1, 0.5], 0.1, f32::INFINITY, PER_UNIT);
    let bits: Vec<_> = world.iter().filter(|(_, e)| e.body.is_some()).collect();
    let size: f32 = bits.iter().map(|(_, e)| area(e)).sum();
    assert!((size - 0.5).abs() < 0.02, "{size}");
    assert!(bits.iter().all(|(_, e)| e.look.is_some()));
}
