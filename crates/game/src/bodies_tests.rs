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
