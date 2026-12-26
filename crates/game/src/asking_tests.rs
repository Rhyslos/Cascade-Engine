use super::*;
use crate::body::Body;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::random::Random;
use crate::world::{EntityId, Transform, World};

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

fn put(world: &mut World, name: &str, at: [f32; 2], collider: Collider) -> EntityId {
    let id = world.spawn(name, Transform::at(at));
    world.get_mut(id).unwrap().collider = Some(collider);
    id
}

fn boxed(size: [f32; 2]) -> Collider {
    Collider::solid(Shape::Box {
        size,
        offset: [0.0, 0.0],
    })
}

fn number(random: &mut Random, low: f32, high: f32) -> f32 {
    low + (high - low) * random.float() as f32
}

/// Shapes of every kind here and there, some turned.
fn scattered(random: &mut Random, count: usize) -> World {
    let mut world = World::default();
    for n in 0..count {
        let at = [number(random, -8.0, 8.0), number(random, -8.0, 8.0)];
        let size = [number(random, 0.3, 2.0), number(random, 0.3, 2.0)];
        let offset = [0.0, 0.0];
        let shape = match n % 3 {
            0 => Shape::Box { size, offset },
            1 => Shape::Circle {
                radius: size[0] / 2.0,
                offset,
            },
            _ => Shape::Pill { size, offset },
        };
        let id = put(&mut world, "Thing", at, Collider::solid(shape));
        let turned = number(random, -3.0, 3.0);
        world.get_mut(id).unwrap().collider.as_mut().unwrap().turns = true;
        let mut placed = Transform::at(at);
        placed.rotation = turned;
        *world.place_mut(id).unwrap() = placed;
    }
    world
}

#[test]
fn a_sweep_stops_where_going_a_little_at_a_time_first_overlaps() {
    let mut random = Random::new(7);
    let mut met = 0;
    for _ in 0..200 {
        let mut world = scattered(&mut random, 12);
        let from = [
            number(&mut random, -9.0, 9.0),
            number(&mut random, -9.0, 9.0),
        ];
        let by = [
            number(&mut random, -9.0, 9.0),
            number(&mut random, -9.0, 9.0),
        ];
        let turned = number(&mut random, -3.0, 3.0);
        let shape = |at: [f32; 2], n: usize| match n % 3 {
            0 => Asked::Box(at, [0.8, 0.4], turned),
            1 => Asked::Circle(at, 0.4),
            _ => Asked::Circle(at, 0.05),
        };
        for n in 0..3 {
            let looking = Looking::default();
            let inside = world.within_shape(&shape(from, n), &looking, PER_UNIT);
            if !inside.is_empty() {
                continue;
            }
            let hit = world.sweep_all(&shape(from, n), by, &looking, PER_UNIT);
            let hit = hit.first().copied();
            let long = length(by);
            let steps = 2_000;
            let slow = (1..=steps).find_map(|step| {
                let part = step as f32 / steps as f32;
                let at = [from[0] + by[0] * part, from[1] + by[1] * part];
                let found = world.within_shape(&shape(at, n), &looking, PER_UNIT);
                found.first().map(|_| part * long)
            });
            match (hit, slow) {
                (Some(hit), Some(slow)) => {
                    met += 1;
                    assert!(
                        hit.distance <= slow + 0.02,
                        "it went {} and really {slow}",
                        hit.distance
                    );
                    // A graze may be a hair deep, and never overlap a step.
                    let past = hit.distance + 0.1 < slow;
                    if past {
                        let part = hit.distance / long;
                        let at = [from[0] + by[0] * part, from[1] + by[1] * part];
                        let near = world.nearest_on(at, 1.0, &looking, PER_UNIT);
                        assert!(near.is_some(), "nothing's near where it stopped");
                    }
                }
                (None, Some(slow)) => panic!("it met nothing, and really overlaps after {slow}"),
                _ => {}
            }
        }
    }
    assert!(met > 100, "{met}");
}

#[test]
fn a_box_swept_past_a_corner_meets_what_a_line_misses() {
    let mut world = World::default();
    let wall = put(&mut world, "Wall", [5.0, 0.8], boxed([1.0, 1.0]));
    let looking = Looking::default();
    let line = Asked::Point([0.0, 0.0]);
    let wide = Asked::Box([0.0, 0.0], [1.0, 1.0], 0.0);
    assert!(
        world
            .sweep_all(&line, [10.0, 0.0], &looking, PER_UNIT)
            .is_empty()
    );
    let hit = world.sweep_all(&wide, [10.0, 0.0], &looking, PER_UNIT)[0];
    assert_eq!(hit.entity, wall);
    assert!((hit.distance - 4.0).abs() < 1e-3, "{hit:?}");
    assert_eq!(hit.normal, [-1.0, 0.0]);
}

#[test]
fn everything_on_a_line_comes_nearest_first_and_what_s_left_out_is_left_out() {
    let mut world = World::default();
    let near = put(&mut world, "Near", [2.0, 0.0], boxed([1.0, 1.0]));
    let far = put(&mut world, "Far", [6.0, 0.0], boxed([1.0, 1.0]));
    let middle = put(&mut world, "Middle", [4.0, 0.0], boxed([1.0, 1.0]));
    world
        .get_mut(middle)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 2;
    let mut all = |looking: &Looking| -> Vec<EntityId> {
        let line = Asked::Point([0.0, 0.0]);
        let hits = world.sweep_all(&line, [10.0, 0.0], looking, PER_UNIT);
        hits.iter().map(|h| h.entity).collect()
    };
    assert_eq!(all(&Looking::default()), [near, middle, far]);
    let but = Looking {
        but: vec![near],
        ..Looking::default()
    };
    assert_eq!(all(&but), [middle, far]);
    let layer = Looking {
        layers: 2,
        ..Looking::default()
    };
    assert_eq!(all(&layer), [middle]);
}

#[test]
fn what_it_starts_inside_counts_only_when_asked() {
    let mut world = World::default();
    let id = put(&mut world, "Room", [0.0, 0.0], boxed([4.0, 4.0]));
    let circle = Asked::Circle([0.0, 0.0], 0.5);
    let plain = Looking::default();
    assert!(
        world
            .sweep_all(&circle, [1.0, 0.0], &plain, PER_UNIT)
            .is_empty()
    );
    let inside = Looking {
        inside: true,
        ..plain
    };
    let hits = world.sweep_all(&circle, [1.0, 0.0], &inside, PER_UNIT);
    assert_eq!((hits[0].entity, hits[0].distance), (id, 0.0));
}

#[test]
fn zones_are_met_only_when_asked() {
    let mut world = World::default();
    let zone = world.spawn("Zone", Transform::at([3.0, 0.0]));
    world.get_mut(zone).unwrap().zone = Some(crate::zones::Zone {
        shape: crate::zones::ZoneShape::Circle {
            radius: 1.0,
            offset: [0.0, 0.0],
        },
        layers: 1,
        zones: false,
        area: None,
    });
    let line = Asked::Point([0.0, 0.0]);
    let plain = Looking::default();
    assert!(
        world
            .sweep_all(&line, [9.0, 0.0], &plain, PER_UNIT)
            .is_empty()
    );
    let zones = Looking {
        zones: true,
        ..plain
    };
    let hits = world.sweep_all(&line, [9.0, 0.0], &zones, PER_UNIT);
    assert_eq!(hits[0].entity, zone);
    assert!((hits[0].distance - 2.0).abs() < 0.02, "{hits:?}");
    let at = Asked::Point([3.0, 0.0]);
    assert_eq!(world.within_shape(&at, &zones, PER_UNIT), [zone]);
}

#[test]
fn a_tile_s_cell_comes_with_what_s_hit() {
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::at([0.0, 0.0]));
    let mut map = crate::tiles::TileMap::new("tiles", [16, 16]);
    for x in -5..5 {
        map.set((x, -1), Some("Grass"));
    }
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    let looking = Looking::default();
    let line = Asked::Point([2.5, 3.0]);
    let hit = world.sweep_all(&line, [0.0, -5.0], &looking, PER_UNIT)[0];
    assert_eq!((hit.entity, hit.cell), (id, Some((2, -1))));
    assert!((hit.distance - 3.0).abs() < 1e-3);
}

#[test]
fn the_nearest_place_is_on_the_nearest_thing_and_the_distance_between_two_agrees() {
    let mut random = Random::new(3);
    for _ in 0..200 {
        let mut world = scattered(&mut random, 8);
        let at = [
            number(&mut random, -8.0, 8.0),
            number(&mut random, -8.0, 8.0),
        ];
        let looking = Looking::default();
        let dot = put(
            &mut world,
            "Dot",
            at,
            Collider::solid(Shape::Circle {
                radius: 0.05,
                offset: [0.0, 0.0],
            }),
        );
        let others = Looking {
            but: vec![dot],
            ..looking
        };
        let Some(near) = world.nearest_on(at, 30.0, &others, PER_UNIT) else {
            panic!("eight things, none within 30 units");
        };
        let ids: Vec<EntityId> = world.iter().map(|(id, _)| id).collect();
        for id in ids.into_iter().filter(|id| *id != dot) {
            let (far, ..) = world.between(dot, id, PER_UNIT).unwrap();
            assert!(near.distance <= far.max(0.0) + 0.051, "{far} {near:?}");
            if id == near.entity {
                let own = (far + 0.05).max(0.0);
                assert!((own - near.distance).abs() < 0.01, "{own} {near:?}");
            }
        }
    }
}

#[test]
fn a_free_place_has_room_and_is_near() {
    let mut random = Random::new(11);
    let mut found = 0;
    for _ in 0..100 {
        let mut world = scattered(&mut random, 40);
        let near = [
            number(&mut random, -6.0, 6.0),
            number(&mut random, -6.0, 6.0),
        ];
        let looking = Looking::default();
        let size = [1.0, 1.5];
        let Some(at) = world.free_place(near, size, 6.0, &looking, PER_UNIT) else {
            continue;
        };
        found += 1;
        let room = world.within_shape(&Asked::Box(at, size, 0.0), &looking, PER_UNIT);
        assert!(room.is_empty());
        assert!(length([at[0] - near[0], at[1] - near[1]]) <= 6.001);
    }
    assert!(found > 90, "{found}");
}

#[test]
fn a_throw_s_way_is_the_way_a_thrown_ball_really_goes() {
    for (speed, share, slows) in [
        ([6.0, 14.0], 1.0, 0.0),
        ([12.0, 3.0], 0.5, 0.0),
        ([-9.0, 20.0], 1.0, 0.8),
    ] {
        let mut world = World::default();
        put(&mut world, "Floor", [0.0, -5.0], boxed([80.0, 1.0]));
        let looking = Looking::default();
        let start = [0.0, 2.0];
        let given = (share, slows);
        let (way, hit) = world.throw_way(start, speed, given, 0.25, 3.0, &looking, PER_UNIT);
        let hit = hit.expect("it comes down");
        let ball = put(
            &mut world,
            "Ball",
            start,
            Collider::solid(Shape::Circle {
                radius: 0.25,
                offset: [0.0, 0.0],
            }),
        );
        world.get_mut(ball).unwrap().body = Some(Box::new(Body {
            moving: speed,
            gravity: share,
            slows,
            ..Body::default()
        }));
        for (n, place) in way.iter().enumerate().take(way.len() - 1).skip(1) {
            world.step_bodies(TICK, PER_UNIT);
            let at = world.world_transform(ball).unwrap().position;
            let off = length([at[0] - place[0], at[1] - place[1]]);
            assert!(off < 0.02, "tick {n}: {at:?} and {place:?}");
        }
        assert!((hit.point[1] + 4.5).abs() < 0.01, "{hit:?}");
    }
}

#[test]
fn sweeping_an_entity_leaves_its_own_family_out() {
    let mut world = World::default();
    let one = put(&mut world, "One", [0.0, 0.0], Collider::solid(NEW_BOX));
    let own = put(&mut world, "Hat", [2.0, 0.0], Collider::solid(NEW_BOX));
    world.set_parent(own, Some(one)).unwrap();
    let wall = put(&mut world, "Wall", [5.0, 0.0], Collider::solid(NEW_BOX));
    let looking = Looking {
        caster: Some(one),
        ..Looking::default()
    };
    let hits = world.sweep_entity(one, [9.0, 0.0], &looking, PER_UNIT);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].entity, wall);
    assert!((hits[0].distance - 4.0).abs() < 1e-3, "{hits:?}");
}

#[test]
fn a_sweep_on_a_slant_misses_nothing_looking_at_all_of_the_box_round_it_would_find() {
    let mut random = Random::new(23);
    let mut met = 0;
    for round in 0..300 {
        let mut world = scattered(&mut random, 20);
        let mut map = crate::tiles::TileMap::new("tiles", [16, 16]);
        let tile = |name: &str, outline: Vec<[f32; 2]>| crate::tiles::Tile {
            name: name.to_string(),
            outline,
            ..crate::body_ground::tests::plain_tile()
        };
        let mut tiles = vec![tile("Whole", Vec::new())];
        if round % 2 == 0 {
            tiles.push(tile("Up", vec![[0.0, 16.0], [16.0, 16.0], [16.0, 0.0]]));
        }
        let names: Vec<String> = tiles.iter().map(|t| t.name.clone()).collect();
        map.tiles = std::sync::Arc::new(tiles);
        for _ in 0..60 {
            let cell = [0, 1].map(|_| number(&mut random, -20.0, 20.0) as i32);
            let name = &names[random.int(0, names.len() as i64 - 1) as usize];
            map.set((cell[0], cell[1]), Some(name));
        }
        let id = put(
            &mut world,
            "Map",
            [0.3, -0.7],
            Collider::solid(Shape::Tiles),
        );
        world.get_mut(id).unwrap().tiles = Some(Box::new(map));
        world.place_mut(id).unwrap().scale = number(&mut random, 0.3, 1.2);
        let from = [0, 1].map(|_| number(&mut random, -12.0, 12.0));
        let by = [0, 1].map(|_| number(&mut random, -20.0, 20.0));
        let asked = match round % 3 {
            0 => Asked::Point(from),
            1 => Asked::Circle(from, number(&mut random, 0.0, 1.0)),
            _ => Asked::Box(from, [number(&mut random, 0.1, 2.0), 0.4], 0.7),
        };
        let (bit, way) = (asked.bit(), V2::from(by));
        let mut all = Vec::new();
        let whole = Near::area(bounds(&bit, way));
        world.things_near(None, u16::MAX, whole, PER_UNIT, &mut all);
        let mut first: std::collections::BTreeMap<EntityId, f32> = Default::default();
        for thing in &all {
            let own = form_bit(&thing.form);
            if apart(&own, &bit).far >= 0.0
                && let Some(hit) = cast(&own, &bit, way)
            {
                let part = first.entry(thing.entity).or_insert(f32::INFINITY);
                *part = part.min(length(by) * hit.part);
            }
        }
        let looking = Looking::default();
        let found = world.sweep_all(&asked, by, &looking, PER_UNIT);
        let found: std::collections::BTreeMap<EntityId, f32> =
            found.iter().map(|hit| (hit.entity, hit.distance)).collect();
        assert_eq!(found, first, "round {round}: {asked:?} by {by:?}");
        met += found.len();
    }
    assert!(met > 300, "met {met}");
}

#[test]
fn asking_far_and_wide_over_turned_tiles_costs_what_s_painted() {
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::at([0.0, 0.0]));
    let mut map = crate::tiles::TileMap::new("tiles", [16, 16]);
    for x in -40..40 {
        map.set((x, -1), Some("Grass"));
    }
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(crate::colliders::Collider::solid(Shape::Tiles));
    world.place_mut(id).unwrap().rotation = 0.3;
    let began = std::time::Instant::now();
    let wide = Asked::Box([0.0, 0.0], [9_000.0, 9_000.0], 0.0);
    assert_eq!(world.within_shape(&wide, &Looking::default(), 16.0), [id]);
    let near = world.nearest_on([0.0, 4_000.0], 9_000.0, &Looking::default(), 16.0);
    assert!(near.is_some_and(|h| h.distance < 4_000.0));
    let took = began.elapsed();
    assert!(took.as_millis() < 200, "{took:?}");
}
