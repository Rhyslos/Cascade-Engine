//! Shapes with holes, tiles solid in several places, and tiles solid only
//! from above, by every way of meeting them.

use crate::asking::{Asked, Looking};
use crate::bodies::shape_problem;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::tiles::{Tile, TileMap};
use crate::world::{EntityId, Transform, World};

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn square(half: f32) -> Vec<[f32; 2]> {
    vec![[-half, -half], [half, -half], [half, half], [-half, half]]
}

/// A room four units a side with walls half a unit thick.
fn room() -> Shape {
    Shape::Outline {
        points: square(2.0),
        holes: vec![square(1.5)],
    }
}

fn put(world: &mut World, at: [f32; 2], shape: Shape) -> EntityId {
    let id = world.spawn("Thing", Transform::at(at));
    world.get_mut(id).unwrap().collider = Some(Collider::solid(shape));
    id
}

fn ball(world: &mut World, at: [f32; 2]) -> EntityId {
    let radius = 0.25;
    let offset = [0.0, 0.0];
    let id = put(world, at, Shape::Circle { radius, offset });
    world.get_mut(id).unwrap().body = Some(Box::default());
    id
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

#[test]
fn a_ball_stays_in_a_room_and_lines_and_zones_see_that_it_s_hollow() {
    let mut world = World::default();
    let room = put(&mut world, [0.0, 0.0], room());
    let inside = ball(&mut world, [0.3, 0.0]);
    world.step_bodies(TICK, PER_UNIT);
    world.set_speed(inside, Some([9.0, 6.0]), None, PER_UNIT);
    for _ in 0..240 {
        world.step_bodies(TICK, PER_UNIT);
        let [x, y] = place(&world, inside);
        assert!(x.abs() < 1.5 && y.abs() < 1.5, "it got out: {x} {y}");
    }
    assert!(
        (place(&world, inside)[1] + 1.25).abs() < 0.02,
        "it lies on the floor"
    );
    let but = Looking {
        but: vec![inside],
        ..Looking::default()
    };
    let hit = world.sweep_all(&Asked::Point([0.0, 0.0]), [9.0, 0.0], &but, PER_UNIT);
    assert_eq!(hit[0].entity, room);
    assert!((hit[0].distance - 1.5).abs() < 1e-3, "{hit:?}");
    let empty = Asked::Circle([0.0, 0.0], 1.0);
    assert!(world.within_shape(&empty, &but, PER_UNIT).is_empty());
    assert_eq!(
        world.within_shape(&Asked::Point([1.75, 0.0]), &but, PER_UNIT),
        [room]
    );
    // A zone inside it, and one in its wall.
    let mut zone = |at: [f32; 2]| {
        let id = world.spawn("Zone", Transform::at(at));
        world.get_mut(id).unwrap().zone = Some(crate::zones::Zone {
            shape: crate::zones::ZoneShape::Circle {
                radius: 0.4,
                offset: [0.0, 0.0],
            },
            ..crate::zones::Zone::default()
        });
        id
    };
    let (_, walled) = (zone([0.0, 0.5]), zone([1.9, 0.0]));
    let found: Vec<_> = world.inside(PER_UNIT).into_iter().collect();
    assert_eq!(found, [(walled, room)]);
}

#[test]
fn a_hero_walks_inside_a_hollow_room() {
    let mut world = World::default();
    world.set_full_movement(true);
    put(&mut world, [0.0, 0.0], room());
    let hero = put(&mut world, [0.0, -1.0], NEW_BOX);
    for _ in 0..60 {
        world.move_by(hero, [0.05, -0.1], PER_UNIT);
    }
    let [x, y] = place(&world, hero);
    assert!((x - 1.0).abs() < 0.01 && (y + 1.5).abs() < 0.01, "{x} {y}");
}

#[test]
fn holes_are_saved_and_a_shape_that_crosses_itself_is_said() {
    let mut world = World::default();
    let id = put(&mut world, [0.0, 0.0], room());
    let text = crate::level::write(&world);
    let back = crate::level::read(&text).unwrap();
    assert_eq!(
        back.get(id).unwrap().collider,
        world.get(id).unwrap().collider
    );
    assert!(world.shape_by_code(id, square(1.0), false).is_ok());
    assert!(world.shape_by_code(id, square(0.5), true).is_ok());
    let bow = vec![[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]];
    let why = world.shape_by_code(id, bow, false).unwrap_err();
    assert!(!why.is_empty());
    let far: Vec<_> = square(0.2).iter().map(|p| [p[0] + 9.0, p[1]]).collect();
    let why = world.shape_by_code(id, far, true).unwrap_err();
    assert!(why.contains("outside"), "{why}");
    let kept = world.get(id).unwrap().collider.clone().unwrap();
    assert!(matches!(&kept.shape, Shape::Outline { holes, .. } if holes.len() == 1));
    assert_eq!(shape_problem(&kept), None);
}

#[test]
fn hollowing_out_leaves_walls_as_thick_all_round_or_says_no() {
    let inner = crate::shapes::inset(&square(2.0), 0.5).unwrap();
    for p in &inner {
        assert!((p[0].abs() - 1.5).abs() < 1e-4 && (p[1].abs() - 1.5).abs() < 1e-4);
    }
    assert!(crate::shapes::inset(&square(2.0), 2.5).is_none());
    // An L keeps its bend.
    let bent = vec![
        [0.0, 0.0],
        [3.0, 0.0],
        [3.0, 1.0],
        [1.0, 1.0],
        [1.0, 3.0],
        [0.0, 3.0],
    ];
    assert_eq!(crate::shapes::inset(&bent, 0.2).unwrap().len(), 6);
    assert!(crate::shapes::inset(&bent, 0.6).is_none());
}

fn tile(name: &str, more: &str) -> Tile {
    let text = format!("name = \"{name}\"\npicture = \"p\"\nat = [0, 0]\n{more}");
    toml::from_str(&text).unwrap()
}

fn map(world: &mut World, tiles: Vec<Tile>, cells: &[(i32, i32, &str)]) -> EntityId {
    let id = world.spawn("Ground", Transform::at([0.0, 0.0]));
    let mut map = TileMap::new("tiles", [16, 16]);
    map.tiles = std::sync::Arc::new(tiles);
    for (x, y, name) in cells {
        map.set((*x, *y), Some(name));
    }
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    id
}

#[test]
fn a_tile_solid_in_two_places_lets_a_ball_fall_between_them() {
    let mut world = World::default();
    // Two posts, four pixels wide, at the cell's sides.
    let fence = "outline = [[0, 0], [2, 0], [2, 16], [0, 16]]\nothers = [[[14, 0], [16, 0], [16, 16], [14, 16]]]\n";
    let tiles = vec![tile("Fence", fence), tile("Stone", "")];
    map(
        &mut world,
        tiles,
        &[
            (0, 0, "Fence"),
            (-1, -1, "Stone"),
            (0, -1, "Stone"),
            (1, -1, "Stone"),
        ],
    );
    let between = ball(&mut world, [0.5, 2.0]);
    let on_post = Asked::Point([0.95, 0.5]);
    for _ in 0..120 {
        world.step_bodies(TICK, PER_UNIT);
    }
    let [x, y] = place(&world, between);
    assert!((y - 0.25).abs() < 0.02 && (x - 0.5).abs() < 0.3, "{x} {y}");
    let looking = Looking::default();
    for full in [false, true] {
        world.set_full_movement(full);
        assert_eq!(world.within_shape(&on_post, &looking, PER_UNIT).len(), 1);
    }
}

#[test]
fn a_one_way_tile_is_stood_on_and_jumped_through_and_walls_beside_it_still_block() {
    for full in [false, true] {
        let mut world = World::default();
        world.set_full_movement(full);
        let tiles = vec![tile("Plank", "one_way = true\n"), tile("Stone", "")];
        map(
            &mut world,
            tiles,
            &[(0, 2, "Plank"), (1, 2, "Plank"), (2, 2, "Stone")],
        );
        let hero = put(&mut world, [0.7, 0.0], NEW_BOX);
        for _ in 0..40 {
            world.move_by(hero, [0.0, 0.1], PER_UNIT);
        }
        assert!(
            place(&world, hero)[1] > 3.9,
            "up through it: {:?}",
            place(&world, hero)
        );
        for _ in 0..40 {
            world.move_by(hero, [0.0, -0.1], PER_UNIT);
        }
        assert!(
            (place(&world, hero)[1] - 3.0).abs() < 0.01,
            "{:?}",
            place(&world, hero)
        );
        // From inside the plank, the stone beside it is a wall.
        *world.place_mut(hero).unwrap() = Transform::at([0.7, 1.6]);
        for _ in 0..40 {
            world.move_by(hero, [0.1, 0.0], PER_UNIT);
        }
        assert!(
            (place(&world, hero)[0] - 1.5).abs() < 0.01,
            "{:?}",
            place(&world, hero)
        );
    }
}

#[test]
fn a_crate_lands_on_a_one_way_tile_and_goes_up_through_it() {
    let mut world = World::default();
    let tiles = vec![tile("Plank", "one_way = true\n"), tile("Stone", "")];
    map(
        &mut world,
        tiles,
        &[(0, 2, "Plank"), (1, 2, "Plank"), (2, 2, "Stone")],
    );
    let above = ball(&mut world, [0.5, 4.0]);
    let below = ball(&mut world, [1.5, 0.5]);
    world.step_bodies(TICK, PER_UNIT);
    world.set_speed(below, Some([0.0, 20.0]), None, PER_UNIT);
    let mut highest = 0.0_f32;
    for _ in 0..180 {
        world.step_bodies(TICK, PER_UNIT);
        highest = highest.max(place(&world, below)[1]);
    }
    assert!(highest > 3.5, "up through it: {highest}");
    for id in [above, below] {
        assert!(
            (place(&world, id)[1] - 3.25).abs() < 0.02,
            "{:?}",
            place(&world, id)
        );
    }
}
