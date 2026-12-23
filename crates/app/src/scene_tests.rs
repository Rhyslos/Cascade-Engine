use super::*;
use crate::level_sprites::*;
use game::input::{Actions, Devices};
use game::world::EntityId;
use render::{PictureId, Sprite};

/// The game's ready-made actions, by name.
fn action_names() -> Vec<String> {
    Actions::default().0.keys().cloned().collect()
}

/// The test level after `ticks` ticks of its game code, with `keys` held
/// for `held` of them, from the second (after the first, the player knows
/// it's on the ground).
fn played(ticks: u64, keys: &[&str], held: u64) -> World {
    let mut world = test_level();
    let mut bridge = game_code(&world, &action_names(), Default::default(), &[], &[]).unwrap();
    let mut devices = Devices::default();
    for tick in 1..=ticks {
        for key in keys {
            devices.set(key, tick > 1 && tick <= held + 1);
        }
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    world
}

fn player(world: &World) -> &game::world::Entity {
    world.iter().find(|(_, e)| e.name == PLAYER).unwrap().1
}

/// The player's place.
fn player_place(world: &World) -> Transform {
    let (_, place, _) = world
        .iter_placed()
        .find(|(_, _, e)| e.name == PLAYER)
        .unwrap();
    *place
}

/// Whether the player stands at height `y`.
fn stands_at(world: &World, y: f32) -> bool {
    (player_place(world).position[1] - y).abs() < 1e-3
}

#[test]
fn the_player_walks_a_unit_a_quarter_second_on_the_ground() {
    let world = played(16, &["D"], 15);
    let x = player_place(&world).position[0];
    assert!((x - 1.0).abs() < 1e-4, "{x}");
    assert!(stands_at(&world, START[1]));
    assert!(!player_place(&world).flip_x);
    let world = played(16, &["A"], 15);
    assert!(player_place(&world).flip_x, "faces the way it walks");
}

#[test]
fn the_player_jumps_and_lands_and_cant_jump_in_the_air() {
    let up = played(10, &["Space"], 10);
    assert!(player_place(&up).position[1] > START[1] + 1.0, "in the air");
    let down = played(120, &["Space"], 1);
    assert!(stands_at(&down, START[1]), "landed");
    // Held all along: one jump, landing, then (pressed only once) no more.
    let held = played(120, &["Space"], 120);
    assert!(stands_at(&held, START[1]));
}

#[test]
fn the_player_is_stopped_by_the_wall_and_jumps_onto_the_step_and_the_ledge() {
    // Walking right, the step (from 4 across) stops it.
    let world = played(120, &["D"], 119);
    let x = player_place(&world).position[0];
    assert!((x - 3.5).abs() < 1e-3, "against the step: {x}");
    // Walking right and jumping, it lands on the step, jumps onto the
    // ledge over the steep slope (too steep to walk up), and walks on to
    // the wall at the right, which is too high to jump.
    let mut world = test_level();
    let mut bridge = game_code(&world, &action_names(), Default::default(), &[], &[]).unwrap();
    let mut devices = Devices::default();
    devices.set("D", true);
    for tick in 1..=240 {
        devices.set("Space", tick % 40 == 20 && tick < 180);
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let [x, y] = player_place(&world).position;
    assert!((x - 8.5).abs() < 1e-3, "against the right wall: {x} {y}");
    assert!(stands_at(&world, -2.6), "on the ledge: {y}");
}

#[test]
fn the_player_walks_over_the_hill_to_the_left_wall() {
    // Up the hill, along its top and partway down its far side, where the
    // wall at the left stops it: half a unit down that side.
    let world = played(200, &["A"], 200);
    let [x, y] = player_place(&world).position;
    assert!((x + 8.5).abs() < 1e-3, "against the left wall: {x}");
    assert!(stands_at(&world, -3.5), "on the hill's side: {y}");
}

#[test]
fn the_player_jumps_up_through_a_platform_and_lands_on_it() {
    // Under the lowest platform (its top at -2, from -7 to -3 across).
    let mut world = test_level();
    let id = world.iter().find(|(_, e)| e.name == PLAYER).unwrap().0;
    world.parts_mut(id).unwrap().1.position = [-5.0, START[1]];
    let mut bridge = game_code(&world, &action_names(), Default::default(), &[], &[]).unwrap();
    let mut devices = Devices::default();
    for tick in 1..=120 {
        devices.set("Space", tick == 2);
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    assert!(stands_at(&world, -2.0), "on the platform");
}

#[test]
fn down_and_jump_drop_the_player_through_a_platform() {
    // On the lowest platform (its top at -2, from -7 to -3 across).
    let mut world = test_level();
    let id = world.iter().find(|(_, e)| e.name == PLAYER).unwrap().0;
    world.parts_mut(id).unwrap().1.position = [-5.0, -2.0];
    let mut bridge = game_code(&world, &action_names(), Default::default(), &[], &[]).unwrap();
    let mut devices = Devices::default();
    for tick in 1..=120 {
        devices.set("S", tick == 30);
        devices.set("Space", tick == 30);
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
        if tick == 29 {
            assert!(stands_at(&world, -2.0), "on the platform");
        }
    }
    assert!(stands_at(&world, START[1]), "dropped to the ground");
}

#[test]
fn the_lift_goes_back_and_forth_carrying_the_player() {
    let mut world = test_level();
    let id = world.iter().find(|(_, e)| e.name == PLAYER).unwrap().0;
    world.parts_mut(id).unwrap().1.position = [0.0, 4.0];
    let lift = world.iter().find(|(_, e)| e.name == LIFT).unwrap().0;
    let mut bridge = game_code(&world, &action_names(), Default::default(), &[], &[]).unwrap();
    let frame = Devices::default().sample(&Actions::default());
    let mut furthest = 0.0f32;
    for tick in 1..=300 {
        bridge.tick(&mut world, &frame, tick).unwrap();
        let moved = world.local(lift).unwrap().position[0] - LIFT_START[0];
        furthest = furthest.max(moved.abs());
        let carried = player_place(&world).position[0];
        assert!(
            (carried - moved).abs() < 0.1,
            "tick {tick}: {carried} with {moved}"
        );
        assert!(stands_at(&world, 4.0), "tick {tick}: on the lift");
    }
    assert!(furthest > 4.9, "it went its whole way: {furthest}");
}

#[test]
fn the_player_leans_into_its_walk_and_straightens_up() {
    let leaning = played(30, &["D"], 30);
    assert!((player_place(&leaning).rotation + 0.2).abs() < 0.01);
    let straight = played(90, &["D"], 30);
    assert!(player_place(&straight).rotation.abs() < 0.001);
}

#[test]
fn every_slime_stands_where_it_is_while_stopped() {
    // Slot 0, the first slime made in a new level, once stood half a pixel
    // up; others up to six pixels.
    for n in 0..10_000 {
        assert_eq!(hop(0.0, n), 0.0, "slime {n}");
    }
}

#[test]
fn slimes_hop_off_the_ground_and_land() {
    for n in 0..CROWD {
        let heights: Vec<f32> = (0..120).map(|t| hop(f64::from(t) / 60.0, n)).collect();
        assert!(heights.iter().all(|h| (0.0..=0.4).contains(h)), "{n}");
        assert!(
            heights.iter().any(|h| *h > 0.3),
            "slime {n} never leaves the ground"
        );
        assert!(heights.contains(&0.0), "slime {n} never lands");
    }
}

#[test]
fn the_crowd_hops_as_drawn_but_the_player_doesnt() {
    let world = test_level();
    let at = |time| {
        sprites(
            &world,
            false,
            time,
            16.0,
            None,
            [0.0, 0.0],
            render_picture(),
            |_, _| Some((render_picture(), None)),
            |_| None,
            |_| None,
            |_| None,
        )
        .into_iter()
        .map(|(_, s)| s.position)
        .collect::<Vec<_>>()
    };
    let (rest, later) = (at(0.0), at(0.25));
    assert_ne!(rest, later, "the crowd hops");
    let n = rest.len();
    assert_eq!(rest[n - 2], later[n - 2], "the player stands still");
    assert_eq!(rest[n - 1], later[n - 1], "and so does its rider");
}

#[test]
fn every_play_runs_the_same() {
    let once = || game::level::write(&played(200, &["D", "Space"], 90));
    assert_eq!(once(), once());
}

#[test]
fn the_test_level_has_a_crowd_ground_platforms_a_lift_a_player_and_its_rider() {
    let world = test_level();
    assert_eq!(world.len(), CROWD as usize + 11);
    for (name, one_way, carries) in [
        ("Ground", false, false),
        ("Platforms", true, false),
        (LIFT, true, true),
    ] {
        let (_, map) = world.iter().find(|(_, e)| e.name == name).unwrap();
        assert!(map.tiles.is_some());
        let collider = map.collider.clone().unwrap();
        assert_eq!(collider.one_way, one_way, "{name}");
        assert_eq!(collider.carries, carries, "{name}");
    }
    assert!(player(&world).collider.is_some());
    let rider = player(&world).children()[0];
    assert_eq!(world.get(rider).unwrap().name, "Rider");
}

#[test]
fn every_entity_with_a_look_gets_a_sprite_children_in_front() {
    let world = test_level();
    let shown = sprites(
        &world,
        false,
        0.0,
        16.0,
        None,
        [0.0, 0.0],
        render_picture(),
        |_, _| None,
        |_| None,
        |_| None,
        |_| None,
    );
    let cells: usize = world
        .iter()
        .filter_map(|(_, e)| e.tiles.as_deref())
        .map(|map| map.cells_in_chunks(|_, _| true).count())
        .sum();
    let looks = world.iter().filter(|(_, e)| e.look.is_some()).count();
    assert_eq!(shown.len(), looks + cells);
    let player_id = world.iter().find(|(_, e)| e.name == PLAYER).unwrap().0;
    assert!(shown.iter().any(|(id, _)| *id == player_id));
    // The far hills, a parallax layer, are drawn behind everything.
    let sprites: Vec<Sprite> = shown
        .into_iter()
        .map(|(_, s)| s)
        .filter(|s| s.layer != BEHIND_LAYER)
        .collect();
    let rider = sprites.last().unwrap();
    let player = &sprites[sprites.len() - 2];
    assert!(rider.depth > player.depth);
    assert_eq!(rider.scale, 0.5);
}

#[test]
fn a_child_is_drawn_with_its_parent() {
    let mut world = test_level();
    let id = world.iter().find(|(_, e)| e.name == PLAYER).unwrap().0;
    world.parts_mut(id).unwrap().1.position = [0.0, 0.5];
    let sprites: Vec<Sprite> = sprites(
        &world,
        false,
        0.0,
        16.0,
        None,
        [0.0, 0.0],
        render_picture(),
        |_, _| Some((render_picture(), None)),
        |_| None,
        |_| None,
        |_| None,
    )
    .into_iter()
    .map(|(_, s)| s)
    .filter(|s| s.layer != BEHIND_LAYER)
    .collect();
    assert_eq!(sprites[sprites.len() - 2].position, [0.0, 0.5]);
    assert!((sprites.last().unwrap().position[1] - 1.25).abs() < 1e-5);
}

fn render_picture() -> PictureId {
    PictureId::nth(0)
}

#[test]
fn a_tile_map_s_cells_are_sprites_on_the_ground_layer_where_their_cells_are() {
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::at([10.0, 5.0]));
    let mut map = game::tiles::TileMap::new("tiles", [16, 16]);
    map.set((0, 0), Some("grass"));
    map.set((-2, 1), Some("stone"));
    map.set((3, 3), Some("lost"));
    world.get_mut(id).unwrap().tiles = Some(Box::new(map));
    let shown = sprites(
        &world,
        false,
        0.0,
        16.0,
        None,
        [0.0, 0.0],
        render_picture(),
        |name, piece| {
            (name == "tiles" && piece != Some("lost"))
                .then(|| (render_picture(), Some([0, 0, 16, 16])))
        },
        |_| None,
        |_| None,
        |_| None,
    );
    assert_eq!(shown.len(), 3);
    let missing: Vec<_> = shown
        .iter()
        .filter(|(_, s)| s.tint == MISSING_TILE)
        .collect();
    assert_eq!(
        missing.len(),
        1,
        "a tile whose piece isn't known shows the placeholder, darkened"
    );
    assert_eq!(missing[0].1.position, [13.5, 8.0]);
    assert!(
        shown
            .iter()
            .all(|(owner, s)| *owner == id && s.layer == TILE_LAYER)
    );
    let places: Vec<[f32; 2]> = shown.iter().map(|(_, s)| s.position).collect();
    assert!(places.contains(&[10.5, 5.0]));
    assert!(places.contains(&[8.5, 6.0]));
}

#[test]
fn only_a_tile_map_s_chunks_in_view_are_drawn() {
    // A long strip of ground, 16 pixels a cell and a unit, from far left
    // to far right; the view sees 20 by 11 units round the middle.
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::default());
    let mut map = game::tiles::TileMap::new("tiles", [16, 16]);
    for x in -1_000..1_000 {
        map.set((x, 0), Some("grass"));
    }
    world.get_mut(id).unwrap().tiles = Some(Box::new(map));
    let drawn = |world: &mut World, seen: Option<Seen>| {
        let found = seen.map(|view| (view, in_view(world, view)));
        sprites(
            world,
            false,
            0.0,
            16.0,
            found.as_ref().map(|(view, ids)| (*view, ids.as_slice())),
            [0.0, 0.0],
            render_picture(),
            |_, _| Some((render_picture(), None)),
            |_| None,
            |_| None,
            |_| None,
        )
        .into_iter()
        .map(|(_, s)| s.position[0])
        .collect::<Vec<_>>()
    };
    let view = [[-10.0, -5.5], [10.0, 5.5]];
    let seen = drawn(&mut world, Some(view));
    assert_eq!(
        drawn(&mut world, None).len(),
        2_000,
        "with no view, every cell"
    );
    assert!(seen.len() < 100, "{} cells drawn", seen.len());
    for x in -10..10 {
        let middle = x as f32 + 0.5;
        assert!(seen.contains(&middle), "the cell at {x} is in view");
    }
    // Moved far off, then turned a quarter round so the strip stands up
    // through the view: what's drawn follows the map however it stands.
    world.parts_mut(id).unwrap().1.position = [5_000.0, 0.0];
    assert!(drawn(&mut world, Some(view)).is_empty());
    *world.parts_mut(id).unwrap().1 = Transform {
        rotation: std::f32::consts::FRAC_PI_2,
        ..Transform::at([0.0, 0.0])
    };
    let standing = drawn(&mut world, Some(view));
    assert!(!standing.is_empty() && standing.len() < 100);
}

#[test]
fn no_picture_or_a_missing_one_or_a_missing_piece_shows_the_placeholder_whole() {
    let mut world = World::default();
    let slime = PictureId::nth(7);
    let hero = PictureId::nth(1);
    let looks = [
        Look::new(NO_PICTURE),
        Look::new("gone"),
        Look {
            piece: Some("lost".to_string()),
            ..Look::new("hero")
        },
        Look {
            piece: Some("arm".to_string()),
            ..Look::new("hero")
        },
    ];
    for (n, look) in looks.into_iter().enumerate() {
        let id = world.spawn(&format!("Thing {n}"), Transform::at([n as f32, 0.0]));
        world.get_mut(id).unwrap().look = Some(look);
    }
    let shown = sprites(
        &world,
        false,
        0.0,
        16.0,
        None,
        [0.0, 0.0],
        slime,
        |name, piece| match (name, piece) {
            ("hero", Some("arm")) => Some((hero, Some([0, 0, 8, 8]))),
            _ => None,
        },
        |_| None,
        |_| None,
        |_| None,
    );
    let seen: Vec<(PictureId, Option<[u32; 4]>)> =
        shown.iter().map(|(_, s)| (s.picture, s.part)).collect();
    assert_eq!(
        seen,
        vec![
            (slime, None),
            (slime, None),
            (slime, None),
            (hero, Some([0, 0, 8, 8]))
        ]
    );
}

#[test]
fn a_look_playing_clips_shows_its_clip_s_frame_at_the_game_s_time() {
    use game::clips::{ClipLook, Clips, Playing};
    let mut clips = Clips::new("hero");
    let mut walk = game::clips::Clip::new("Walk", vec!["w1".to_string(), "w2".to_string()]);
    walk.fps = 2.0;
    clips.clips.push(walk);
    clips.looks.push(ClipLook {
        name: "Red".to_string(),
        picture: "red".to_string(),
    });
    let mut world = World::default();
    let plays = |clip: &str, look: Option<&str>| Look {
        clips: Some(Playing {
            look: look.map(str::to_string),
            ..Playing::new("walker", clip)
        }),
        ..Look::new(NO_PICTURE)
    };
    for (n, look) in [
        plays("Walk", None),
        plays("Walk", Some("Red")),
        plays("Run", None),
        Look {
            clips: Some(Playing::new("gone", "Walk")),
            ..Look::new(NO_PICTURE)
        },
    ]
    .into_iter()
    .enumerate()
    {
        let id = world.spawn(&format!("Thing {n}"), Transform::at([n as f32, 0.0]));
        world.get_mut(id).unwrap().look = Some(look);
    }
    let slime = PictureId::nth(9);
    let at = |time: f64| -> Vec<(PictureId, Option<[u32; 4]>)> {
        sprites(
            &world,
            false,
            time,
            16.0,
            None,
            [0.0, 0.0],
            slime,
            |picture, piece| {
                let n = match picture {
                    "hero" => 1,
                    "red" => 2,
                    _ => return None,
                };
                let x = match piece? {
                    "w1" => 0,
                    "w2" => 8,
                    _ => return None,
                };
                Some((PictureId::nth(n), Some([x, 0, 8, 8])))
            },
            |_| None,
            |file| (file == "walker").then_some(&clips),
            |_| None,
        )
        .into_iter()
        .map(|(_, s)| (s.picture, s.part))
        .collect()
    };
    let hero = PictureId::nth(1);
    let red = PictureId::nth(2);
    assert_eq!(
        at(0.0),
        vec![
            (hero, Some([0, 0, 8, 8])),
            (red, Some([0, 0, 8, 8])),
            (slime, None),
            (slime, None)
        ],
        "a clip or clips file that isn't there shows the placeholder"
    );
    assert_eq!(
        at(0.6)[..2],
        [(hero, Some([8, 0, 8, 8])), (red, Some([8, 0, 8, 8]))]
    );
    assert_eq!(at(1.1)[0], (hero, Some([0, 0, 8, 8])), "it goes round");
}

/// The entities the view finds within `view` through the world's grid,
/// every picture and piece 16 pixels square, at 16 pixels a unit.
fn in_view(world: &mut World, view: Seen) -> Vec<EntityId> {
    world.seen_in(looked_for(view), 0, |_, entity, placed| {
        area_of(
            entity,
            placed,
            16.0,
            |_, _| Some([16, 16]),
            [16, 16],
            |_| None,
            |_| None,
        )
    })
}

#[test]
fn only_the_entities_in_view_are_drawn() {
    let mut world = World::default();
    let mut add = |name: &str, at: [f32; 2]| {
        let id = world.spawn(name, Transform::at(at));
        world.get_mut(id).unwrap().look = Some(Look::new("slime"));
        id
    };
    let near = add("Near", [0.0, 0.0]);
    let edge = add("Edge", [10.4, 0.0]);
    let far = add("Far", [40.0, 0.0]);
    let below = add("Below", [0.0, -7.5]);
    let view = [[-10.0, -5.5], [10.0, 5.5]];
    assert_eq!(
        in_view(&mut world, view),
        vec![near, edge, below],
        "half a unit over the edge, or just below with room for a hop"
    );
    // Moved into view, it's found; its child comes with it.
    world.parts_mut(far).unwrap().1.position = [3.0, 0.0];
    let rider = world.spawn_child(far, "Rider", Transform::at([0.0, 1.0]));
    world.get_mut(rider).unwrap().look = Some(Look::new("slime"));
    assert_eq!(
        in_view(&mut world, view),
        vec![near, edge, far, below, rider]
    );
    world.parts_mut(far).unwrap().1.position = [60.0, 0.0];
    assert_eq!(in_view(&mut world, view), vec![near, edge, below]);
    let found = in_view(&mut world, view);
    let drawn: Vec<EntityId> = sprites(
        &world,
        false,
        0.0,
        16.0,
        Some((view, &found)),
        [0.0, 0.0],
        render_picture(),
        |_, _| Some((render_picture(), None)),
        |_| None,
        |_| None,
        |_| None,
    )
    .into_iter()
    .map(|(id, _)| id)
    .collect();
    assert_eq!(drawn, found, "only what was found is drawn");
}

#[test]
fn an_entity_s_box_is_its_look_as_it_stands() {
    let size = |_: &str, piece: Option<&str>| match piece {
        Some("tall") => Some([16, 64]),
        Some("gone") => None,
        _ => Some([32, 16]),
    };
    let placeholder = [8, 8];
    let mut entity_world = World::default();
    let id = entity_world.spawn("Thing", Transform::default());
    entity_world.get_mut(id).unwrap().look = Some(Look::new("picture"));
    let entity = entity_world.get(id).unwrap().clone();
    let area = |entity: &game::world::Entity, placed: Transform| {
        area_of(entity, &placed, 16.0, size, placeholder, |_| None, |_| None).unwrap()
    };
    let close = |a: Seen, b: Seen| {
        a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(x, y)| (x - y).abs() < 1e-4)
    };
    // Two units wide, one high, standing on its feet.
    assert!(close(
        area(&entity, Transform::at([5.0, 1.0])),
        [[4.0, 1.0], [6.0, 2.0]]
    ));
    // Doubled and turned a quarter round: it lies to the left of its feet.
    let turned = Transform {
        rotation: std::f32::consts::FRAC_PI_2,
        scale: 2.0,
        ..Transform::at([0.0, 0.0])
    };
    assert!(close(area(&entity, turned), [[-2.0, -2.0], [0.0, 2.0]]));
    // A missing piece takes the placeholder's size.
    let mut lost = entity.clone();
    lost.look.as_mut().unwrap().piece = Some("gone".into());
    assert!(close(
        area(&lost, Transform::default()),
        [[-0.25, 0.0], [0.25, 0.5]]
    ));
    // Nothing to see: its marker's small box, where it stands.
    let mut bare = entity.clone();
    bare.look = None;
    let reach = MARKER_REACH / 16.0;
    assert!(close(
        area(&bare, Transform::default()),
        [[-reach, -reach], [reach, reach]]
    ));
    // A look playing clips takes its clip's biggest frame.
    let mut clips = game::clips::Clips::new("sheet");
    clips.clips.push(game::clips::Clip::new(
        "Grow",
        vec!["small".into(), "tall".into()],
    ));
    let mut playing = entity.clone();
    playing.look.as_mut().unwrap().clips = Some(game::clips::Playing::new("walker", "Grow"));
    let found = area_of(
        &playing,
        &Transform::default(),
        16.0,
        size,
        placeholder,
        |file| (file == "walker").then_some(&clips),
        |_| None,
    )
    .unwrap();
    assert!(close(found, [[-1.0, 0.0], [1.0, 4.0]]), "{found:?}");
}

#[test]
fn an_entity_with_nothing_to_see_is_found_by_its_marker_where_it_stands() {
    let mut world = World::default();
    let id = world.spawn("Spawn point", Transform::at([3.0, 2.0]));
    let entity = world.get(id).unwrap().clone();
    assert!(is_empty(&entity));
    let placed = Transform::at([3.0, 2.0]);
    let area = area_of(
        &entity,
        &placed,
        16.0,
        |_, _| None,
        [8, 8],
        |_| None,
        |_| None,
    )
    .unwrap();
    let reach = MARKER_REACH / 16.0;
    assert_eq!(
        area,
        [[3.0 - reach, 2.0 - reach], [3.0 + reach, 2.0 + reach]]
    );
    world.get_mut(id).unwrap().look = Some(Look::new("picture"));
    assert!(!is_empty(world.get(id).unwrap()));
}

#[test]
fn a_zone_is_seen_wherever_its_box_is() {
    let mut world = World::default();
    let id = world.spawn("Door zone", Transform::at([3.0, 2.0]));
    world.get_mut(id).unwrap().zone = Some(game::zones::Zone::default());
    let entity = world.get(id).unwrap().clone();
    let placed = Transform::at([3.0, 2.0]);
    let area = area_of(
        &entity,
        &placed,
        16.0,
        |_, _| None,
        [8, 8],
        |_| None,
        |_| None,
    )
    .unwrap();
    // Its marker's box and its zone's (2 square on its feet), together.
    assert_eq!(area, [[2.0, 2.0 - MARKER_REACH / 16.0], [4.0, 4.0]]);
}

#[test]
fn the_sign_greets_the_player_walking_in_and_says_goodbye_as_it_leaves() {
    let mut world = test_level();
    let mut bridge = game_code(&world, &action_names(), Default::default(), &[], &[]).unwrap();
    let mut devices = Devices::default();
    // Walking left from the start, through the sign (2 to 4 left of it).
    for tick in 1..=120 {
        devices.set("A", tick > 1);
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let printed = bridge.take_printed();
    let sign: Vec<&String> = printed.iter().filter(|l| l.contains("sign")).collect();
    assert_eq!(
        sign,
        ["Hello from the sign (1 here)", "Goodbye from the sign"],
        "{printed:?}"
    );
}

#[test]
fn the_patroller_turns_at_the_platform_s_edges_found_by_tracing_lines() {
    let mut world = test_level();
    let mut bridge = game_code(&world, &action_names(), Default::default(), &[], &[]).unwrap();
    let frame = Devices::default().sample(&Actions::default());
    let (mut least, mut most) = (f32::MAX, f32::MIN);
    for tick in 1..=360 {
        bridge.tick(&mut world, &frame, tick).unwrap();
        let [x, y] = world
            .iter_placed()
            .find(|(_, _, e)| e.name == PATROLLER)
            .unwrap()
            .1
            .position;
        assert!(
            (y - 2.0).abs() < 1e-3,
            "still on the platform at tick {tick}: {x} {y}"
        );
        least = least.min(x);
        most = most.max(x);
    }
    // The platform runs from 1 to 5: it gets near each end, and no further.
    assert!(least < 1.8 && least > 1.3, "{least}");
    assert!(most > 4.2 && most < 4.7, "{most}");
}

#[test]
fn the_camera_follows_the_player_once_it_leaves_the_dead_zone() {
    let mut world = test_level();
    let mut bridge = game_code(&world, &action_names(), Default::default(), &[], &[]).unwrap();
    let mut devices = Devices::default();
    let camera = world
        .iter()
        .find(|(_, e)| e.camera.is_some())
        .map(|(id, _)| id)
        .unwrap();
    assert_eq!(world.active_camera(), Some(camera));
    for tick in 1..=200 {
        devices.set("A", tick > 1);
        let frame = devices.sample(&Actions::default());
        bridge.tick(&mut world, &frame, tick).unwrap();
        world.follow_cameras(1.0 / 60.0, [20.0, 11.25], 16.0);
    }
    // The player stops against the left wall at -8.5: the camera settles
    // three units (its dead zone) to its right.
    let x = world.world_transform(camera).unwrap().position[0];
    assert!((x + 5.5).abs() < 0.05, "{x}");
}

#[test]
fn a_parallax_layer_moves_its_share_of_the_camera_and_repeats_across_what_s_seen() {
    let mut world = World::default();
    let layer = world.spawn("Hills", game::world::Transform::at([0.0, 0.0]));
    if let Some(entity) = world.get_mut(layer) {
        entity.look = Some(game::world::Look::new(game::world::NO_PICTURE));
        entity.parallax = Some(game::parallax::Parallax {
            scroll: [0.25, 1.0],
            ..game::parallax::Parallax::default()
        });
    }
    // A picture a unit wide (16 pixels at 16 a unit), the view 6 across.
    let seen = [[-3.0, -1.0], [3.0, 2.0]];
    let drawn = |moved: [f32; 2]| -> Vec<Sprite> {
        sprites(
            &world,
            false,
            0.0,
            16.0,
            Some((seen, &[])),
            moved,
            PictureId::nth(0),
            |_, _| Some((PictureId::nth(0), None)),
            |_| Some([16, 16]),
            |_| None,
            |_| None,
        )
        .into_iter()
        .map(|(_, s)| s)
        .collect()
    };
    let still = drawn([0.0, 0.0]);
    // Copies a unit apart, covering the view from -3 to 3 and a bit.
    let xs: Vec<f32> = still.iter().map(|s| s.position[0]).collect();
    assert!(
        xs.contains(&0.0) && xs.contains(&-3.0) && xs.contains(&3.0),
        "{xs:?}"
    );
    assert!(
        still
            .iter()
            .all(|s| s.layer == BEHIND_LAYER && s.position[1] == 0.0)
    );
    // The camera moved 4 across and 2 up: the layer moved 3 across with it
    // (three quarters), and not at all up (it moves with the world).
    let moved = drawn([4.0, 2.0]);
    assert!(moved.iter().any(|s| (s.position[0] - 3.0).abs() < 1e-5));
    assert!(moved.iter().all(|s| s.position[1] == 0.0));
}

#[test]
fn the_scene_s_data_table_is_read_and_its_values_reach_game_code() {
    let walkers = game::tables::read(WALKERS).unwrap();
    assert_eq!(walkers.row_name, "Walker");
    assert_eq!(walkers.rows.len(), 2);
    // A project's own table named Walker too is left out, saying so: the
    // scene's comes first.
    let world = test_level();
    let mut bridge = game_code(
        &world,
        &action_names(),
        Default::default(),
        &[],
        &[("mine.ctable".to_string(), walkers)],
    )
    .unwrap();
    let mut world = world;
    bridge
        .tick(&mut world, &game::input::Frame::default(), 1)
        .unwrap();
    let printed = bridge.take_printed().join("");
    assert!(
        printed.contains("The table mine.ctable is left out"),
        "{printed}"
    );
}

/// A soldier: a body standing up from its feet with a 4 by 8 picture
/// pinned by its bottom middle, and a 10 by 2 arm from its top, pointing
/// right, pinned by its left middle.
fn soldier() -> game::skeletons::Skeleton {
    use game::skeletons::Bone;
    let body = Bone {
        length: 8.0,
        picture: "body".into(),
        pin: [2.0, 8.0],
        ..Bone::new("Body", None)
    };
    let arm = Bone {
        turn: -90.0,
        picture: "arm".into(),
        pin: [0.0, 1.0],
        ..Bone::new("Arm", Some(&body))
    };
    game::skeletons::Skeleton {
        clips: Vec::new(),
        bones: vec![body, arm],
    }
}

fn soldier_sprites(placed: Transform) -> Vec<Sprite> {
    let pictures = |key: &str, _: Option<&str>| {
        Some((PictureId::nth(if key == "body" { 0 } else { 1 }), None))
    };
    let sizes = |picture: PictureId| {
        Some(if picture == PictureId::nth(0) {
            [4, 8]
        } else {
            [10, 2]
        })
    };
    skeleton_sprites(
        &soldier(),
        &game::skeletons::OnEntity::default(),
        &placed,
        1.0,
        0.0,
        pictures,
        sizes,
    )
}

#[test]
fn a_skeletons_pictures_hang_on_their_bones() {
    let shown = soldier_sprites(Transform::at([100.0, 0.0]));
    assert_eq!(shown.len(), 2);
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
    // The body stands on the entity's feet, its picture as drawn.
    assert!(
        near(shown[0].position, [100.0, 0.0]),
        "{:?}",
        shown[0].position
    );
    assert!(shown[0].rotation.abs() < 1e-5);
    // The arm's picture: its feet 5 right and 1 down from the shoulder.
    assert!(
        near(shown[1].position, [105.0, 7.0]),
        "{:?}",
        shown[1].position
    );
    assert!(shown[1].rotation.abs() < 1e-5);
    // They sort as one, by the entity's feet, in the skeleton's order.
    assert!(shown.iter().all(|s| s.sorted_at == Some(0.0)));
    assert_eq!(shown[0].order(&shown[1]), std::cmp::Ordering::Equal);
}

#[test]
fn turning_a_bone_turns_its_picture_and_whats_below() {
    let mut on = game::skeletons::OnEntity::default();
    on.turns.insert("Body".into(), 0.0);
    let shown = skeleton_sprites(
        &soldier(),
        &on,
        &Transform::default(),
        1.0,
        0.0,
        |key: &str, _: Option<&str>| Some((PictureId::nth(usize::from(key != "body")), None)),
        |picture: PictureId| {
            Some(if picture == PictureId::nth(0) {
                [4, 8]
            } else {
                [10, 2]
            })
        },
    );
    // The body now lies to the right: a quarter turn clockwise, and the
    // arm with it.
    let quarter = -std::f32::consts::FRAC_PI_2;
    assert!((shown[0].rotation - quarter).abs() < 1e-5);
    assert!((shown[1].rotation - quarter).abs() < 1e-5);
}

#[test]
fn a_mirrored_skeleton_points_the_other_way() {
    let placed = Transform {
        flip_x: true,
        ..Transform::at([100.0, 0.0])
    };
    let shown = soldier_sprites(placed);
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
    assert!(
        near(shown[1].position, [95.0, 7.0]),
        "{:?}",
        shown[1].position
    );
    assert!(shown[1].flip_x);
}

#[test]
fn an_entity_with_a_skeleton_is_seen_round_its_bones() {
    let mut world = World::default();
    let id = world.spawn("Soldier", Transform::default());
    world.get_mut(id).unwrap().skeleton = Some(Box::new(game::skeletons::OnEntity {
        file: "soldier".into(),
        ..Default::default()
    }));
    let entity = world.get(id).unwrap();
    let skeleton = soldier();
    let seen = area_of(
        entity,
        &Transform::default(),
        1.0,
        |key, _| Some(if key == "body" { [4, 8] } else { [10, 2] }),
        [1, 1],
        |_| None,
        |_| Some(&skeleton),
    )
    .unwrap();
    assert!(seen[0][0] <= -2.0 && seen[1][0] >= 10.0, "{seen:?}");
    assert!(seen[1][1] >= 8.0, "{seen:?}");
    assert!(!is_empty(entity));
}

#[test]
fn a_hidden_entity_and_its_children_arent_drawn_and_a_flash_is_passed_on() {
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    let gun = world.spawn("Gun", Transform::at([1.0, 0.0]));
    world.set_parent(gun, Some(soldier)).unwrap();
    for id in [soldier, gun] {
        world.get_mut(id).unwrap().look = Some(Look::new("soldier"));
    }
    world.get_mut(soldier).unwrap().look.as_mut().unwrap().flash = [1.0, 1.0, 1.0, 0.8];
    let drawn = |world: &World| {
        sprites(
            world,
            false,
            0.0,
            16.0,
            None,
            [0.0, 0.0],
            render_picture(),
            |_, _| None,
            |_| None,
            |_| None,
            |_| None,
        )
    };
    let shown = drawn(&world);
    assert_eq!(shown.len(), 2);
    let flash = shown.iter().find(|(id, _)| *id == soldier).unwrap().1.flash;
    assert_eq!(flash, [1.0, 1.0, 1.0, 0.8]);
    world.get_mut(soldier).unwrap().hidden = true;
    assert!(drawn(&world).is_empty(), "the gun hides with its soldier");
    world.get_mut(soldier).unwrap().hidden = false;
    world.get_mut(gun).unwrap().hidden = true;
    assert_eq!(drawn(&world).len(), 1);
    // In the editor, stopped, the hidden gun is drawn faintly instead.
    let faint = sprites(
        &world,
        true,
        0.0,
        16.0,
        None,
        [0.0, 0.0],
        render_picture(),
        |_, _| None,
        |_| None,
        |_| None,
        |_| None,
    );
    assert_eq!(faint.len(), 2);
    let tint_of = |id| faint.iter().find(|(i, _)| *i == id).unwrap().1.tint[3];
    assert_eq!(tint_of(gun), HIDDEN_SHOWN);
    assert_eq!(tint_of(soldier), 1.0);
}

#[test]
fn a_bone_shows_the_piece_game_code_gave_it() {
    let mut on = game::skeletons::OnEntity::default();
    on.pieces.insert("Arm".into(), Some("Rifle".into()));
    let asked = std::cell::RefCell::new(Vec::new());
    let shown = skeleton_sprites(
        &soldier(),
        &on,
        &Transform::default(),
        1.0,
        0.0,
        |key: &str, piece: Option<&str>| {
            asked
                .borrow_mut()
                .push((key.to_string(), piece.map(str::to_string)));
            Some((PictureId::nth(usize::from(key != "body")), None))
        },
        |_| Some([4, 4]),
    );
    assert_eq!(shown.len(), 2);
    assert_eq!(
        asked.into_inner(),
        [
            ("body".to_string(), None),
            ("arm".to_string(), Some("Rifle".to_string()))
        ]
    );
}

#[test]
fn a_game_s_own_pictures_stand_still_while_the_clock_runs() {
    let mut world = World::default();
    let crate_id = world.spawn("Crate", game::world::Transform::at([2.0, 3.0]));
    world.get_mut(crate_id).unwrap().look = Some(Look::new("crate-picture"));
    let slime = world.spawn("Slime", game::world::Transform::at([0.0, 0.0]));
    world.get_mut(slime).unwrap().look = Some(slime_look(0));
    let at = |time: f64| {
        sprites(
            &world,
            false,
            time,
            16.0,
            None,
            [0.0, 0.0],
            render_picture(),
            |_, _| None,
            |_| None,
            |_| None,
            |_| None,
        )
    };
    let place =
        |shown: &[(EntityId, Sprite)], id| shown.iter().find(|(i, _)| *i == id).unwrap().1.position;
    let mut slime_moved = false;
    for tick in 0..120 {
        let shown = at(f64::from(tick) / 60.0);
        assert_eq!(place(&shown, crate_id), [2.0, 3.0], "tick {tick}");
        slime_moved |= place(&shown, slime)[1] != 0.0;
    }
    assert!(slime_moved, "the placeholder slime still hops");
}

/// The names of `world`'s entities in the order they're drawn, back to
/// front, every picture a 16-pixel square.
fn drawn_names(world: &World) -> Vec<String> {
    let mut shown = sprites(
        world,
        false,
        0.0,
        16.0,
        None,
        [0.0, 0.0],
        render_picture(),
        |_, _| Some((render_picture(), Some([0, 0, 16, 16]))),
        |_| Some([16, 16]),
        |_| None,
        |_| None,
    );
    shown.sort_by(|a, b| a.1.order(&b.1));
    let mut names: Vec<String> = Vec::new();
    for (id, _) in shown {
        let name = world.get(id).unwrap().name.clone();
        if names.last() != Some(&name) {
            names.push(name);
        }
    }
    names
}

/// An entity named `name` with a look, standing at `at`, with `draw`.
fn drawn(
    world: &mut World,
    name: &str,
    at: [f32; 2],
    draw: Option<game::drawing::Draw>,
) -> EntityId {
    let id = world.spawn(name, Transform::at(at));
    let entity = world.get_mut(id).unwrap();
    entity.look = Some(game::world::Look::new("pic"));
    entity.draw = draw.map(Box::new);
    id
}

fn on_layer(layer: &str, order: i32) -> Option<game::drawing::Draw> {
    Some(game::drawing::Draw {
        layer: Some(layer.into()),
        order,
        sort_point: 0.0,
    })
}

#[test]
fn on_the_default_layer_whoever_stands_lower_is_in_front() {
    let mut world = World::default();
    drawn(&mut world, "Tree", [0.0, 0.0], None);
    drawn(&mut world, "Behind", [0.2, 0.5], None);
    drawn(&mut world, "InFront", [0.1, -0.5], None);
    assert_eq!(drawn_names(&world), ["Behind", "Tree", "InFront"]);
}

#[test]
fn a_floor_on_the_background_layer_is_behind_whatever_stands_where() {
    let mut world = World::default();
    drawn(&mut world, "Hero", [0.0, 3.0], None);
    drawn(&mut world, "Floor", [0.0, -5.0], on_layer("Background", 0));
    drawn(&mut world, "Roof", [0.0, -9.0], on_layer("Foreground", 0));
    assert_eq!(drawn_names(&world), ["Floor", "Hero", "Roof"]);
}

#[test]
fn on_a_layer_kept_in_order_a_higher_order_is_in_front_and_equals_keep_the_order_made() {
    let mut world = World::default();
    drawn(&mut world, "Rug", [0.0, -4.0], on_layer("Background", 2));
    drawn(&mut world, "Grass", [0.0, -8.0], on_layer("Background", 0));
    drawn(&mut world, "Path", [0.0, 6.0], on_layer("Background", 0));
    assert_eq!(drawn_names(&world), ["Grass", "Path", "Rug"]);
    // Order counts before where they stand on a layer sorted by feet too.
    let mut world = World::default();
    drawn(&mut world, "Low", [0.0, -2.0], None);
    drawn(
        &mut world,
        "Shadow",
        [0.0, -3.0],
        Some(game::drawing::Draw {
            order: -1,
            ..Default::default()
        }),
    );
    assert_eq!(drawn_names(&world), ["Shadow", "Low"]);
}

#[test]
fn a_sort_point_sorts_by_a_line_above_the_feet() {
    // A house sorted by its front wall, 2 units up: someone standing at 1
    // is in front of it, someone at 3 behind.
    let mut world = World::default();
    drawn(
        &mut world,
        "House",
        [0.0, 0.0],
        Some(game::drawing::Draw {
            sort_point: 2.0,
            ..Default::default()
        }),
    );
    drawn(&mut world, "Near", [0.5, 1.0], None);
    drawn(&mut world, "Far", [0.5, 3.0], None);
    assert_eq!(drawn_names(&world), ["Far", "House", "Near"]);
}

#[test]
fn a_child_that_doesnt_say_is_drawn_with_its_parent_just_in_front() {
    let mut world = World::default();
    let roof = drawn(&mut world, "Roof", [0.0, -9.0], on_layer("Foreground", 0));
    drawn(&mut world, "Hero", [0.0, -20.0], None);
    let chimney = world.spawn_child(roof, "Chimney", Transform::at([0.0, 1.0]));
    world.get_mut(chimney).unwrap().look = Some(game::world::Look::new("pic"));
    assert_eq!(drawn_names(&world), ["Hero", "Roof", "Chimney"]);
    let place = world.draw_place(chimney).unwrap();
    assert!(place.chosen && place.head == roof && place.below_head == 1);
}

#[test]
fn a_layer_the_project_hasnt_is_the_default_one() {
    let mut world = World::default();
    drawn(&mut world, "Lost", [0.0, -1.0], on_layer("Nowhere", 0));
    drawn(&mut world, "Hero", [0.0, 0.0], None);
    assert_eq!(drawn_names(&world), ["Hero", "Lost"]);
    assert_eq!(world.unknown_draw_layers().len(), 1);
}

#[test]
fn a_tile_map_that_doesnt_say_is_ground_and_one_on_a_sorted_layer_sorts_cell_by_cell() {
    let mut world = World::default();
    let map_id = world.spawn("Walls", Transform::default());
    let mut map = game::tiles::TileMap::new("tiles", [16, 16]);
    map.set((0, 0), Some("wall"));
    world.get_mut(map_id).unwrap().tiles = Some(Box::new(map));
    drawn(&mut world, "Hero", [0.5, 2.0], None);
    // Ground: behind even someone standing above it.
    assert_eq!(drawn_names(&world), ["Walls", "Hero"]);
    // On the Default layer itself, a wall cell standing lower is in front.
    world.get_mut(map_id).unwrap().draw = on_layer("Default", 0).map(Box::new);
    assert_eq!(drawn_names(&world), ["Hero", "Walls"]);
}

#[test]
fn a_parallax_layer_that_says_its_draw_layer_is_drawn_there() {
    let mut world = World::default();
    let hills = drawn(&mut world, "Hills", [0.0, 0.0], None);
    world.get_mut(hills).unwrap().parallax = Some(game::parallax::Parallax {
        repeat: [false, false],
        in_front: true,
        ..Default::default()
    });
    drawn(&mut world, "Floor", [0.0, 0.0], on_layer("Background", 0));
    drawn(&mut world, "Roof", [0.0, 0.0], on_layer("Foreground", 0));
    assert_eq!(drawn_names(&world), ["Floor", "Roof", "Hills"]);
    world.get_mut(hills).unwrap().draw = on_layer("Background", 1).map(Box::new);
    assert_eq!(drawn_names(&world), ["Floor", "Hills", "Roof"]);
}

#[test]
fn a_cut_look_draws_only_its_part_of_the_shared_picture_before_any_piece() {
    let mut world = World::default();
    let town = PictureId::nth(3);
    let cut = |c: [u16; 4], piece: Option<&str>| Look {
        cut: Some(c),
        piece: piece.map(str::to_string),
        ..Look::new("town")
    };
    for (n, look) in [
        cut([96, 32, 64, 80], None),
        cut([0, 0, 16, 16], Some("roof")),
    ]
    .into_iter()
    .enumerate()
    {
        let id = world.spawn(&format!("House {n}"), Transform::at([n as f32 * 10.0, 0.0]));
        world.get_mut(id).unwrap().look = Some(look);
    }
    let shown = sprites(
        &world,
        false,
        0.0,
        16.0,
        None,
        [0.0, 0.0],
        PictureId::nth(7),
        |name, piece| match (name, piece) {
            ("town", None) => Some((town, None)),
            ("town", Some("roof")) => Some((town, Some([40, 40, 8, 8]))),
            _ => None,
        },
        |_| None,
        |_| None,
        |_| None,
    );
    let seen: Vec<(PictureId, Option<[u32; 4]>)> =
        shown.iter().map(|(_, s)| (s.picture, s.part)).collect();
    assert_eq!(
        seen,
        vec![(town, Some([96, 32, 64, 80])), (town, Some([0, 0, 16, 16]))],
        "one picture shared, each drawing only its cut"
    );
    // Its size in the world is its cut's.
    let (first, _) = world.iter().next().unwrap();
    let placed = world.world_transform(first).unwrap();
    let seen = area_of(
        world.get(first).unwrap(),
        &placed,
        16.0,
        |_, _| Some([999, 999]),
        [16, 16],
        |_| None,
        |_| None,
    )
    .unwrap();
    assert_eq!(
        seen[1][0] - seen[0][0],
        4.0,
        "64 pixels across at 16 a unit"
    );
    assert_eq!(seen[1][1] - seen[0][1], 5.0, "80 pixels up");
}

#[test]
fn a_repeated_stretched_layer_covers_the_view_however_far_away_it_is() {
    let mut world = World::default();
    let layer = world.spawn("Sky", game::world::Transform::default());
    if let Some(entity) = world.get_mut(layer) {
        entity.look = Some(game::world::Look {
            stretch: [2.0, 1.0],
            ..game::world::Look::new(game::world::NO_PICTURE)
        });
        entity.parallax = Some(game::parallax::Parallax::default());
    }
    for x in [0.0f32, 1_000.0, -20_000.0] {
        // A picture a unit wide drawn two wide, the view 6 across.
        let xs: Vec<f32> = sprites(
            &world,
            false,
            0.0,
            16.0,
            Some(([[x - 3.0, 0.0], [x + 3.0, 1.0]], &[])),
            [0.0, 0.0],
            PictureId::nth(0),
            |_, _| Some((PictureId::nth(0), None)),
            |_| Some([16, 16]),
            |_| None,
            |_| None,
        )
        .into_iter()
        .map(|(_, sprite)| {
            assert_eq!(sprite.stretch, [2.0, 1.0]);
            sprite.position[0]
        })
        .collect();
        assert!(
            xs.first().is_some_and(|first| first - 1.0 <= x - 3.0)
                && xs.last().is_some_and(|last| last + 1.0 >= x + 3.0)
                && xs.windows(2).all(|w| w[1] - w[0] == 2.0),
            "at {x}: {xs:?}"
        );
    }
}

/// A ground map of grass round a `House` 2 cells across and 2 up at the
/// origin, its other cells named as an Asset's are.
fn grass_and_a_house(stands: u8, pivot: Option<[f32; 2]>) -> (World, EntityId) {
    let tile = |name: &str| -> game::tiles::Tile {
        toml::from_str(&format!(
            "name = \"{name}\"\npicture = \"town\"\nat = [0, 0]"
        ))
        .unwrap()
    };
    let mut tiles = vec![tile("Grass")];
    for j in 0..2 {
        for i in 0..2 {
            let mut cell = tile(&if [i, j] == [0, 0] {
                "House".to_string()
            } else {
                game::tiles::asset_cell_name("House", [i, j])
            });
            cell.part = Some([16, 0, 32, 32]);
            cell.asset = Some(game::tiles::AssetPart {
                name: "House".into(),
                at: [i, j],
                span: [2, 2],
            });
            if [i, j] == [0, 0] {
                (cell.stands, cell.pivot) = (stands, pivot);
            }
            tiles.push(cell);
        }
    }
    let mut map = game::tiles::TileMap::new("", [16, 16]);
    map.tiles = std::sync::Arc::new(tiles);
    map.paint((0, 0), Some("House"));
    for x in -2..4 {
        map.paint((x, -1), Some("Grass"));
    }
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    (world, ground)
}

/// How the house and the hero, whose feet are at `y`, are drawn: whether
/// the hero is in front, and how many times the house is drawn.
fn hero_by_the_house(world: &World, y: f32) -> (bool, usize) {
    let mut world = world.clone();
    let hero = drawn(&mut world, "Hero", [1.0, y], None);
    let mut shown = sprites(
        &world,
        false,
        0.0,
        16.0,
        None,
        [0.0, 0.0],
        PictureId::nth(7),
        |_, _| Some((PictureId::nth(1), None)),
        |_| None,
        |_| None,
        |_| None,
    );
    shown.sort_by(|a, b| a.1.order(&b.1));
    let house = |s: &Sprite| s.part == Some([16, 0, 32, 32]);
    let at = |which: &dyn Fn(&(EntityId, Sprite)) -> bool| shown.iter().position(which).unwrap();
    let grass = shown.iter().rposition(|(id, s)| *id != hero && !house(s));
    assert!(grass < Some(at(&|(id, _)| *id == hero)), "grass is ground");
    (
        at(&|(id, _)| *id == hero) > at(&|(_, s)| house(s)),
        shown.iter().filter(|(_, s)| house(s)).count(),
    )
}

#[test]
fn a_house_painted_standing_up_is_walked_behind_and_in_front_of_on_the_ground_map() {
    let (world, ground) = grass_and_a_house(1, None);
    assert_eq!(hero_by_the_house(&world, 0.5), (false, 1), "behind it");
    assert_eq!(hero_by_the_house(&world, -0.5), (true, 1), "in front");
    // Its pivot 8 pixels up its picture still sits on its cell's foot, and
    // that's where it's sorted.
    let (lowered, _) = grass_and_a_house(1, Some([16.0, 24.0]));
    assert!(!hero_by_the_house(&lowered, 0.25).0);
    assert!(hero_by_the_house(&lowered, -0.25).0);
    // Moved with its map.
    let mut moved = world.clone();
    moved.place_mut(ground).unwrap().position[1] = 2.0;
    assert!(hero_by_the_house(&moved, 1.5).0);
    // Lying, it's ground.
    let (flat, _) = grass_and_a_house(0, None);
    assert_eq!(hero_by_the_house(&flat, 0.5), (true, 1));
}

#[test]
fn facing_left_a_mirrored_animation_is_drawn_flipped() {
    use game::clips::{Clip, Clips, Facing, Playing, Ways};
    let mut clips = Clips::new("hero");
    let mut walk = Clip::new("Walk", vec!["w1".to_string()]);
    walk.set_ways(Ways::Eight);
    clips.clips.push(walk);
    let mut world = World::default();
    for facing in [Facing::Right, Facing::Left] {
        let id = world.spawn("Hero", Transform::default());
        world.get_mut(id).unwrap().look = Some(Look {
            clips: Some(Playing {
                facing,
                ..Playing::new("walker", "Walk")
            }),
            ..Look::new(NO_PICTURE)
        });
    }
    let flips = |clips: &Clips| -> Vec<bool> {
        sprites(
            &world,
            false,
            0.0,
            16.0,
            None,
            [0.0, 0.0],
            PictureId::nth(9),
            |_, _| Some((PictureId::nth(1), None)),
            |_| None,
            |file| (file == "walker").then_some(clips),
            |_| None,
        )
        .into_iter()
        .map(|(_, s)| s.flip_x)
        .collect()
    };
    assert_eq!(flips(&clips), [false, false], "off unless it's asked for");
    clips.clips[0].mirrors = true;
    assert_eq!(flips(&clips), [false, true]);
}
