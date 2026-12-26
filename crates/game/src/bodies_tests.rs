use super::*;
use crate::colliders::{NEW_BOX, Shape};
use crate::tiles::Tile;

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

/// A tile map, solid, its cells a unit each, painted at `cells`.
fn tiles(world: &mut World, at: [f32; 2], cells: impl Iterator<Item = (i32, i32)>) -> EntityId {
    let id = world.spawn("Ground", Transform::at(at));
    let mut map = TileMap::new("tiles", [16, 16]);
    for cell in cells {
        map.set(cell, Some("Grass"));
    }
    let entity = world.get_mut(id).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    id
}

/// Ground from -40 to 40, its top at 0.
fn ground(world: &mut World) -> EntityId {
    let cells = (-40..40).flat_map(|x| [(x, -1), (x, -2)]);
    tiles(world, [0.0, 0.0], cells)
}

fn crate_at(world: &mut World, at: [f32; 2]) -> EntityId {
    let id = world.spawn("Crate", Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.body = Some(Box::default());
    id
}

fn run(world: &mut World, seconds: f32) {
    for _ in 0..(seconds / TICK).round() as u32 {
        world.step_bodies(TICK, PER_UNIT);
    }
}

fn place(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

fn body(world: &World, id: EntityId) -> &Body {
    world.get(id).unwrap().body.as_deref().unwrap()
}

#[test]
fn a_crate_falls_on_tiles_and_sleeps_standing_on_its_feet() {
    let mut world = World::default();
    ground(&mut world);
    let one = crate_at(&mut world, [0.4, 3.0]);
    run(&mut world, 2.0);
    let [x, y] = place(&world, one);
    assert!((x - 0.4).abs() < 0.01 && y.abs() < 0.01, "{x} {y}");
    assert!(body(&world, one).asleep);
    assert_eq!(body(&world, one).moving, [0.0, 0.0]);
}

#[test]
fn a_world_with_no_bodies_has_no_physics() {
    let mut world = World::default();
    ground(&mut world);
    assert_eq!(world.step_bodies(TICK, PER_UNIT), (Vec::new(), Vec::new()));
    assert!(world.bodies.0.is_none());
}

#[test]
fn a_tile_dug_from_under_a_sleeper_drops_it() {
    let mut world = World::default();
    let map = ground(&mut world);
    let one = crate_at(&mut world, [0.5, 0.0]);
    run(&mut world, 1.0);
    assert!(body(&world, one).asleep);
    for y in [-1, -2] {
        let tiles = world.get_mut(map).unwrap().tiles.as_mut().unwrap();
        for x in -1..=1 {
            tiles.set((x, y), None);
        }
    }
    run(&mut world, 0.5);
    assert!(place(&world, one)[1] < -2.0, "{:?}", place(&world, one));
}

#[test]
fn a_tile_painted_onto_a_crate_eases_it_out() {
    let mut world = World::default();
    let map = ground(&mut world);
    let crates: Vec<_> = (0..12)
        .map(|n| crate_at(&mut world, [n as f32 * 2.0 - 11.5, 0.0]))
        .collect();
    run(&mut world, 1.0);
    let tiles = world.get_mut(map).unwrap().tiles.as_mut().unwrap();
    for n in 0..12 {
        tiles.set((n * 2 - 12, 0), Some("Grass"));
    }
    run(&mut world, 3.0);
    for id in crates {
        let [_, y] = place(&world, id);
        assert!(y > -0.02, "{:?} fell in", place(&world, id));
    }
}

#[test]
fn a_ball_rolls_over_every_square_of_tiles() {
    let mut world = World::default();
    let cells = (-40..400).map(|x| (x, -1));
    let smooth = Some(Box::new(Surface {
        rolls: 0.0,
        ..Surface::default()
    }));
    let map = tiles(&mut world, [0.0, 0.0], cells);
    world
        .get_mut(map)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .surface = smooth.clone();
    let ball = world.spawn("Ball", Transform::at([0.0, 0.5]));
    let entity = world.get_mut(ball).unwrap();
    let mut collider = Collider::solid(Shape::Circle {
        radius: 0.5,
        offset: [0.0, 0.0],
    });
    collider.surface = smooth;
    entity.collider = Some(collider);
    entity.body = Some(Box::new(Body {
        moving: [20.0, 0.0],
        spinning: -40.0,
        spin_slows: 0.0,
        ..Body::default()
    }));
    for _ in 0..600 {
        world.step_bodies(TICK, PER_UNIT);
        let [x, y] = place(&world, ball);
        assert!((y - 0.5).abs() < 0.01, "at {x} it's {y} up");
    }
    assert!(place(&world, ball)[0] > 190.0, "{:?}", place(&world, ball));
}

#[test]
fn a_lift_that_moves_carries_and_pushes() {
    let mut world = World::default();
    ground(&mut world);
    let lift = world.spawn("Lift", Transform::at([0.0, 0.0]));
    world.get_mut(lift).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [4.0, 0.5],
        offset: [0.0, 0.25],
    }));
    let on = crate_at(&mut world, [0.0, 0.5]);
    let beside = crate_at(&mut world, [2.6, 0.0]);
    run(&mut world, 1.0);
    for _ in 0..60 {
        world.place_mut(lift).unwrap().position[0] += 0.05;
        world.step_bodies(TICK, PER_UNIT);
    }
    assert!(
        (place(&world, on)[0] - 2.85).abs() < 0.05,
        "{:?}",
        place(&world, on)
    );
    assert!(
        (place(&world, beside)[0] - 5.5).abs() < 0.05,
        "{:?}",
        place(&world, beside)
    );
    for _ in 0..60 {
        world.place_mut(lift).unwrap().position[1] += 0.05;
        world.step_bodies(TICK, PER_UNIT);
    }
    assert!(
        (place(&world, on)[1] - 3.5).abs() < 0.05,
        "{:?}",
        place(&world, on)
    );
}

#[test]
fn a_cart_is_one_body_with_its_children_and_goes_whole_where_its_put() {
    let mut world = World::default();
    ground(&mut world);
    let cart = crate_at(&mut world, [0.0, 0.5]);
    world.get_mut(cart).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [3.0, 0.5],
        offset: [0.0, 0.25],
    }));
    // A side fixed to it, and a loose thing kept under it in the list.
    let side = world.spawn_child(cart, "Side", Transform::at([1.4, 0.5]));
    world.get_mut(side).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [0.2, 1.0],
        offset: [0.0, 0.5],
    }));
    let load = world.spawn_child(cart, "Load", Transform::at([0.0, 0.5]));
    let entity = world.get_mut(load).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.body = Some(Box::default());
    run(&mut world, 1.0);
    assert!(
        (place(&world, load)[1] - 1.0 + 0.5).abs() < 0.02,
        "{:?}",
        place(&world, load)
    );
    // Pushed, the load is stopped by the cart's own side.
    world.get_mut(load).unwrap().body.as_mut().unwrap().moving = [4.0, 0.0];
    run(&mut world, 1.0);
    let (at, on) = (place(&world, cart), place(&world, load));
    assert!(on[0] - at[0] < 0.92, "{at:?} {on:?}");
    // Put elsewhere, all of it goes.
    world.place_mut(cart).unwrap().position = [20.0, 5.0];
    world.step_bodies(TICK, PER_UNIT);
    let (now, there) = (place(&world, cart), place(&world, load));
    for n in 0..2 {
        assert!(
            (now[n] - there[n] - (at[n] - on[n])).abs() < 0.05,
            "{now:?} {there:?}"
        );
    }
    run(&mut world, 2.0);
    assert!(place(&world, load)[1] > 0.4);
}

#[test]
fn size_and_mirroring_change_its_shape_and_weight() {
    let mut world = World::default();
    ground(&mut world);
    let one = crate_at(&mut world, [0.0, 0.0]);
    world.get_mut(one).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [2.0, 1.0],
        offset: [1.0, 0.5],
    }));
    let near = crate_at(&mut world, [1.4, 1.0]);
    run(&mut world, 1.0);
    assert!((place(&world, near)[1] - 1.0).abs() < 0.02);
    world.place_mut(one).unwrap().scale = 2.0;
    run(&mut world, 1.0);
    let x = place(&world, near)[1];
    assert!((x - 2.0).abs() < 0.05, "stands on it grown: {x}");
    world.place_mut(one).unwrap().flip_x = true;
    run(&mut world, 1.0);
    assert!(
        place(&world, near)[1].abs() < 0.02,
        "it's on the other side now"
    );
}

#[test]
fn a_stack_is_still_standing_after_a_save_and_a_load() {
    let mut world = World::default();
    ground(&mut world);
    for n in 0..6 {
        crate_at(&mut world, [0.0, n as f32]);
    }
    let rolls = crate_at(&mut world, [10.0, 4.0]);
    world.place_mut(rolls).unwrap().rotation = 0.4;
    run(&mut world, 0.3);
    let (text, _) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut again, _) = crate::level::read_numbered(&text).unwrap();
    let ids: Vec<EntityId> = again.having(Kind::Body);
    let was: Vec<EntityId> = world.having(Kind::Body);
    for (a, b) in ids.iter().zip(&was) {
        assert_eq!(body(&again, *a), body(&world, *b));
    }
    run(&mut again, 2.0);
    run(&mut world, 2.0);
    for (a, b) in ids.iter().zip(&was) {
        let (a, b) = (place(&again, *a), place(&world, *b));
        assert!(
            (a[0] - b[0]).abs() < 0.05 && (a[1] - b[1]).abs() < 0.02,
            "{a:?} {b:?}"
        );
    }
}

#[test]
fn a_hold_stops_it_and_it_goes_on_as_it_was_going() {
    let mut world = World::default();
    ground(&mut world);
    let one = crate_at(&mut world, [0.0, 10.0]);
    let speaks = crate_at(&mut world, [5.0, 10.0]);
    world.get_mut(speaks).unwrap().keeps_running = true;
    run(&mut world, 0.2);
    let (at, going) = (place(&world, one), body(&world, one).moving);
    world.held = true;
    run(&mut world, 1.0);
    assert_eq!(place(&world, one), at);
    assert!(place(&world, speaks)[1] < 0.1);
    world.held = false;
    world.step_bodies(TICK, PER_UNIT);
    let now = body(&world, one).moving;
    assert!(
        (now[1] - going[1] + 50.0 * TICK).abs() < 0.01,
        "{now:?} after {going:?}"
    );
}

#[test]
fn every_setting_takes_whether_its_awake_asleep_or_touching() {
    type Change = fn(&mut World, EntityId);
    type Came = fn([f32; 2], &World, EntityId) -> bool;
    let changes: [(&str, Change, Came); 7] = [
        (
            "no gravity and a speed up",
            |w, id| {
                let b = w.get_mut(id).unwrap().body.as_mut().unwrap();
                (b.gravity, b.moving) = (0.0, [0.0, 2.0]);
            },
            |was, w, id| place(w, id)[1] > was[1] + 1.0,
        ),
        (
            "a steady push",
            |w, id| w.get_mut(id).unwrap().body.as_mut().unwrap().push = [80.0, 0.0],
            |was, w, id| place(w, id)[0] > was[0] + 1.0,
        ),
        (
            "moved elsewhere",
            |w, id| w.place_mut(id).unwrap().position = [-20.0, 5.0],
            |_, w, id| (place(w, id)[0] + 20.0).abs() < 0.1,
        ),
        (
            "off",
            |w, id| w.get_mut(id).unwrap().body.as_mut().unwrap().on = false,
            |was, w, id| place(w, id) == was,
        ),
        (
            "no collider",
            |w, id| w.get_mut(id).unwrap().collider = None,
            |was, w, id| place(w, id) == was,
        ),
        (
            "other layers",
            |w, id| w.get_mut(id).unwrap().collider.as_mut().unwrap().layers = 2,
            |was, w, id| place(w, id)[1] < was[1] - 3.0,
        ),
        (
            "still",
            |w, id| w.get_mut(id).unwrap().body.as_mut().unwrap().moves = Moves::Still,
            |was, w, id| place(w, id) == was,
        ),
    ];
    for (name, change, went) in changes {
        for wait in [0.05, 0.5, 2.0] {
            let mut world = World::default();
            ground(&mut world);
            let under = crate_at(&mut world, [0.0, 0.5]);
            let one = crate_at(&mut world, [0.0, 1.6]);
            run(&mut world, wait);
            let was = place(&world, one);
            change(&mut world, one);
            run(&mut world, 1.0);
            assert!(
                went(was, &world, one),
                "{name}, after {wait}: {was:?} {:?}",
                place(&world, one)
            );
            // Whatever it was, the one under it still stands on the ground.
            run(&mut world, 1.0);
            assert!(place(&world, under)[1].abs() < 0.03, "{name}");
        }
    }
}

#[test]
fn whats_removed_or_made_while_playing_is_noticed() {
    let mut world = World::default();
    ground(&mut world);
    let low = crate_at(&mut world, [0.0, 0.0]);
    let high = crate_at(&mut world, [0.0, 1.0]);
    run(&mut world, 1.0);
    let (_, happened) = {
        world.despawn(low);
        world.step_bodies(TICK, PER_UNIT)
    };
    assert!(happened.contains(&Happened::Woke(high)), "{happened:?}");
    run(&mut world, 1.0);
    assert!(place(&world, high)[1].abs() < 0.02);
    let new = crate_at(&mut world, [0.0, 4.0]);
    run(&mut world, 1.5);
    assert!((place(&world, new)[1] - 1.0).abs() < 0.02);
}

#[test]
fn a_mirrored_map_is_solid_on_the_same_side() {
    for (flip, scale, rotation) in [(true, 1.0, 0.0), (false, 2.0, 0.0), (true, 0.5, 0.3)] {
        let mut world = World::default();
        let map = ground(&mut world);
        let at = world.place_mut(map).unwrap();
        (at.flip_x, at.scale, at.rotation) = (flip, scale, rotation);
        let one = crate_at(&mut world, [1.0, 4.0]);
        run(&mut world, 1.5);
        let up = Transform {
            flip_x: flip,
            scale,
            rotation,
            position: [0.0, 0.0],
        };
        let local = up.into_local(place(&world, one));
        assert!(
            local[1] > -0.3 && local[1] < 1.2,
            "{flip} {scale} {rotation}: {local:?}"
        );
    }
}

#[test]
fn slopes_and_half_tiles_hold_things_as_they_look() {
    let mut world = World::default();
    let map = ground(&mut world);
    let tiles = world.get_mut(map).unwrap().tiles.as_mut().unwrap();
    let tile = |name: &str, outline: Vec<[f32; 2]>| Tile {
        name: name.to_string(),
        outline,
        ..crate::body_ground::tests::plain_tile()
    };
    tiles.tiles = Arc::new(vec![
        tile("Grass", Vec::new()),
        tile(
            "Half",
            vec![[0.0, 8.0], [16.0, 8.0], [16.0, 16.0], [0.0, 16.0]],
        ),
        tile("Up", vec![[0.0, 16.0], [16.0, 16.0], [16.0, 0.0]]),
    ]);
    tiles.set((0, 0), Some("Half"));
    tiles.set((10, 0), Some("Up"));
    tiles.set((11, 0), Some("Grass"));
    let on = crate_at(&mut world, [0.5, 3.0]);
    let slides = crate_at(&mut world, [10.4, 3.0]);
    run(&mut world, 2.0);
    assert!(
        (place(&world, on)[1] - 0.5).abs() < 0.02,
        "{:?}",
        place(&world, on)
    );
    let [x, y] = place(&world, slides);
    assert!(x < 10.0 && y < 0.5, "it slid down: {x} {y}");
}

#[test]
fn walkers_stop_bodies_without_being_moved() {
    let mut world = World::default();
    ground(&mut world);
    let hero = world.spawn("Hero", Transform::at([0.0, 0.0]));
    let entity = world.get_mut(hero).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.character = Some(Box::default());
    let one = crate_at(&mut world, [4.0, 0.0]);
    world.get_mut(one).unwrap().body.as_mut().unwrap().moving = [-20.0, 0.0];
    run(&mut world, 1.0);
    assert_eq!(place(&world, hero), [0.0, 0.0]);
    assert!(place(&world, one)[0] > 0.9, "{:?}", place(&world, one));
}

#[test]
fn whats_set_to_keep_running_while_the_game_is_held_does_and_stops() {
    let mut world = World::default();
    let all: Vec<EntityId> = (0..3)
        .map(|n| crate_at(&mut world, [n as f32 * 3.0, 50.0]))
        .collect();
    let high =
        |world: &World| [0, 1, 2].map(|n| world.world_transform(all[n]).unwrap().position[1]);
    let falls = |world: &mut World| {
        let before = high(world);
        (0..3).for_each(|_| drop(world.step_bodies(TICK, PER_UNIT)));
        let after = high(world);
        [0, 1, 2].map(|n| after[n] < before[n])
    };
    assert_eq!(falls(&mut world), [true; 3]);
    world.held = true;
    assert_eq!(falls(&mut world), [false; 3]);
    world.get_mut(all[1]).unwrap().keeps_running = true;
    assert_eq!(falls(&mut world), [false, true, false]);
    world.get_mut(all[1]).unwrap().keeps_running = false;
    // Asked something meanwhile, it's held all the same.
    world.get_mut(all[2]).unwrap().body.as_mut().unwrap().weight = Some(4.0);
    world.knock(all[2], [1.0, 0.0], None, PER_UNIT);
    assert_eq!(falls(&mut world), [false; 3]);
    world.held = false;
    assert_eq!(falls(&mut world), [true; 3]);
}

#[test]
fn ground_not_traced_again_after_a_tile_changes_would_be_the_same() {
    let mut random = crate::random::Random::new(3);
    let plain = crate::body_ground::tests::plain_tile();
    let tile = |name: &str, change: &dyn Fn(&mut Tile)| {
        let mut tile = Tile {
            name: name.to_string(),
            ..plain.clone()
        };
        change(&mut tile);
        tile
    };
    let kinds = vec![
        tile("Whole", &|_| {}),
        tile("Slope", &|t| {
            t.outline = vec![[0.0, 16.0], [16.0, 16.0], [16.0, 0.0]]
        }),
        tile("Half", &|t| {
            t.outline = vec![[0.0, 8.0], [16.0, 8.0], [16.0, 16.0], [0.0, 16.0]];
        }),
        tile("Plank", &|t| t.one_way = true),
        tile("Ice", &|t| t.material = "Ice".to_string()),
        tile("Air", &|t| t.solid = false),
    ];
    let mut map = TileMap::new("tiles", [16, 16]);
    map.tiles = std::sync::Arc::new(kinds.clone());
    let mut spots = 0;
    for step in 0..4_000 {
        let before = map.clone();
        // Mostly by the borders of the square at 0, 0.
        let near = |random: &mut crate::random::Random| match random.int(0, 2) {
            0 => random.int(-4, 3) as i32,
            1 => random.int(12, 19) as i32,
            _ => random.int(-4, 19) as i32,
        };
        let at = (near(&mut random), near(&mut random));
        let which = random.int(0, 8) as usize;
        map.set(at, kinds.get(which).map(|t| t.name.as_str()));
        let (was, now) = (squares_round(&before, (0, 0)), squares_round(&map, (0, 0)));
        let same = (now.iter().zip(&was).enumerate()).all(|(n, (a, b))| {
            a.is(b) || (n != MIDDLE && a.is_beside(b, side_of(n), crate::body_ground::DEEP))
        });
        if same && step > 200 {
            let collider = Collider::solid(Shape::Tiles);
            let traced = |map: &TileMap| {
                let collider = &collider;
                format!("{:?}", Solid { map, collider }.trace((0, 0)))
            };
            assert_eq!(traced(&before), traced(&map), "{at:?}");
            spots += 1;
        }
    }
    assert!(spots > 500, "{spots}");
}

/// A pile of twelve on the ground, come to rest.
fn sleeping_pile(world: &mut World) -> Vec<EntityId> {
    ground(world);
    let pile: Vec<EntityId> = (0..12)
        .map(|n| {
            let (row, x) = (n / 4, (n % 4) as f32);
            crate_at(world, [x * 1.02 + row as f32 * 0.4, row as f32])
        })
        .collect();
    run(world, 4.0);
    assert!(pile.iter().all(|id| body(world, *id).asleep));
    pile
}

/// A pool round the pile, and a ball rolling by, which never sleeps.
fn pool_and_ball(world: &mut World) -> EntityId {
    let pool = world.spawn("Pool", Transform::at([1.0, 0.0]));
    world.get_mut(pool).unwrap().zone = Some(crate::zones::Zone {
        shape: crate::zones::ZoneShape::Box {
            size: [8.0, 1.0],
            offset: [0.0, 0.0],
        },
        area: Some(Box::new(crate::areas::ZoneArea::new(
            crate::areas::What::Slow,
        ))),
        ..Default::default()
    });
    let ball = crate_at(world, [7.0, 0.0]);
    world.get_mut(ball).unwrap().body.as_mut().unwrap().sleeps = false;
    ball
}

#[test]
fn a_sleeping_pile_sleeps_on_in_a_copy_and_a_loaded_game() {
    let mut world = World::default();
    let ball = pool_and_ball(&mut world);
    let pile = sleeping_pile(&mut world);
    let mut copy = world.clone();
    let (moved, told) = copy.step_bodies(TICK, PER_UNIT);
    assert!(pile.iter().all(|id| body(&copy, *id).asleep), "{told:?}");
    assert!(moved == [ball] && copy.body_counts().awake == 1);
    let (text, _) = crate::level::write_played(&world, 0.0).unwrap();
    let (mut again, _) = crate::level::read_numbered(&text).unwrap();
    again.goes_on = true;
    let (_, told) = again.step_bodies(TICK, PER_UNIT);
    let ids = again.having(Kind::Body);
    let ids: Vec<EntityId> = ids
        .into_iter()
        .filter(|id| body(&again, *id).sleeps)
        .collect();
    assert!(ids.iter().all(|id| body(&again, *id).asleep), "{told:?}");
    assert_eq!((ids.len(), told), (12, Vec::new()));
    // It still wakes, all of it, as what it lies on goes.
    let tiles = again.iter().find(|(_, e)| e.tiles.is_some()).unwrap().0;
    again.despawn(tiles);
    run(&mut again, 0.5);
    assert!(ids.iter().all(|id| place(&again, *id)[1] < -1.0));
}

#[test]
fn a_loose_thing_solid_only_from_above_lies_on_the_floor() {
    let mut world = World::default();
    ground(&mut world);
    let plank = crate_at(&mut world, [0.0, 3.0]);
    world
        .get_mut(plank)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .one_way = true;
    let under = crate_at(&mut world, [6.0, 0.0]);
    let upper = crate_at(&mut world, [6.2, 3.0]);
    world
        .get_mut(upper)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .one_way = true;
    run(&mut world, 2.0);
    assert!(
        place(&world, plank)[1].abs() < 0.02,
        "{:?}",
        place(&world, plank)
    );
    assert!((world.weight_of(plank).unwrap().0 - 1.0).abs() < 0.01);
    let over = place(&world, upper)[1] - place(&world, under)[1];
    assert!((over - 1.0).abs() < 0.02, "it lies on the other: {over}");
    // What comes up from below still goes through it, and lands on it.
    let ball = crate_at(&mut world, [0.0, -8.0]);
    world
        .get_mut(ball)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 2;
    world
        .get_mut(plank)
        .unwrap()
        .collider
        .as_mut()
        .unwrap()
        .layers = 3;
    world.step_bodies(TICK, PER_UNIT);
    world.set_speed(ball, Some([0.0, 36.0]), None, PER_UNIT);
    run(&mut world, 3.0);
    let (ball, plank) = (place(&world, ball)[1], place(&world, plank)[1]);
    assert!(
        plank.abs() < 0.05 && (ball - 1.0).abs() < 0.05,
        "{ball} {plank}"
    );
}

#[test]
fn a_body_moved_a_little_each_tick_goes_only_that_far() {
    let mut world = World::default();
    world.set_full_movement(true);
    ground(&mut world);
    let by_place = crate_at(&mut world, [0.0, 0.0]);
    let by_move = crate_at(&mut world, [0.0, 5.0]);
    let shelf = tiles(&mut world, [0.0, 5.0], (-9..9).map(|x| (x, -1)));
    let frozen = crate_at(&mut world, [20.0, 3.0]);
    world.get_mut(frozen).unwrap().body.as_mut().unwrap().frozen = true;
    for _ in 0..60 {
        world.step_bodies(TICK, PER_UNIT);
        world.place_mut(by_place).unwrap().position[0] += 3.0 * TICK;
        world.move_by(by_move, [3.0 * TICK, 0.0], PER_UNIT);
        world.place_mut(frozen).unwrap().position[0] += 3.0 * TICK;
    }
    for (id, from) in [(by_place, 0.0), (by_move, 0.0), (frozen, 20.0)] {
        let went = place(&world, id)[0] - from;
        // The ground grips it a little on its way.
        assert!((2.5..3.1).contains(&went), "it went {went}");
    }
    let _ = shelf;
    // Let go, it goes on as fast as it was taken.
    world.step_bodies(TICK, PER_UNIT);
    assert!((body(&world, by_place).moving[0] - 3.0).abs() < 0.6);
}

#[test]
fn a_character_seen_from_above_with_a_body_runs_as_fast_as_one_without() {
    use crate::input::{Actions, Devices};
    let went = [false, true].map(|with_body| {
        let mut world = World::default();
        world.set_full_movement(true);
        world.set_gravity([0.0, 0.0]);
        let me = crate_at(&mut world, [0.0, 0.0]);
        let entity = world.get_mut(me).unwrap();
        entity.character = Some(Box::new(crate::character::Character {
            top_down: true,
            ..Default::default()
        }));
        if !with_body {
            entity.body = None;
        }
        let mut devices = Devices::default();
        devices.set("D", true);
        let mut far = Vec::new();
        for _ in 0..2 {
            for _ in 0..60 {
                world.step_bodies(TICK, PER_UNIT);
                let frame = devices.sample(&Actions::default());
                world.run_characters(&frame, TICK, PER_UNIT, 0.0);
            }
            far.push(place(&world, me)[0]);
            devices.set("D", false);
        }
        far
    });
    for (plain, body) in went[0].iter().zip(&went[1]) {
        assert!((plain - body).abs() < 0.3, "{went:?}");
    }
}

/// Whatever numbers game code gives, nothing hangs, is lost or can't be saved.
#[test]
fn odd_numbers_from_game_code_lose_nothing() {
    use crate::random::Random;
    let odd = [
        0.0,
        1e-30,
        1e-6,
        -1.0,
        0.5,
        3.0,
        1e4,
        1e6,
        1e9,
        -1e20,
        1e30,
        f32::MAX,
        -f32::MAX,
    ];
    let looking = crate::asking::Looking::default();
    for seed in 0..24 {
        let mut random = Random::new(seed);
        let mut world = World::default();
        world.set_full_movement(true);
        let mut ids = vec![ground(&mut world)];
        ids.extend((0..8).map(|n| crate_at(&mut world, [n as f32 * 0.8, 1.0 + (n % 3) as f32])));
        for _ in 0..80 {
            let mut one = |of: usize| (random.float() * of as f64) as usize;
            let (id, other, what) = (ids[one(ids.len())], ids[one(ids.len())], one(14));
            let [a, b, c] = std::array::from_fn(|_| odd[one(odd.len())]);
            match what {
                0 => _ = world.knock(id, [a, b], Some([c, a]), PER_UNIT),
                1 => _ = world.push_body(id, [a, b], Some([c, a]), PER_UNIT),
                2 => _ = world.set_speed(id, Some([a, b]), Some(c), PER_UNIT),
                3 => _ = world.glide_body(id, [a, b], Some(c), PER_UNIT),
                4 => world.place_mut(id).unwrap().position = [a, b],
                5 => world.place_mut(id).unwrap().scale = a,
                6 => world.place_mut(id).unwrap().rotation = a,
                7 => world.pull_by_code([a, b]),
                8 => _ = world.blast([a, b], c.abs(), a, true, PER_UNIT),
                9 => _ = world.carry(id, other, [a, b]),
                10 => ids.extend(world.shatter(id, 7, Some([a, b]), PER_UNIT)),
                11 => _ = world.move_by(id, [a, b], PER_UNIT),
                12 => _ = world.nearest_on([a, b], c, &looking, PER_UNIT),
                _ => _ = world.sweep_entity(id, [a, b], &looking, PER_UNIT),
            }
            world.step_bodies(TICK, PER_UNIT);
        }
        let lost = |t: &Transform| t.position.iter().any(|v| !v.is_finite());
        let all: Vec<Transform> = world.iter().filter_map(|(id, _)| world.local(id)).collect();
        assert!(!all.iter().any(lost), "seed {seed}: {all:?}");
        let written = crate::level::write_played(&world, 0.0);
        let read = written.and_then(|(text, _)| crate::level::read(&text));
        assert!(read.is_ok(), "seed {seed}: {:?}", read.err());
    }
}
