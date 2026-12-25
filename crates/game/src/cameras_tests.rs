use super::*;
use crate::tiles::TileMap;
use crate::world::Transform;

const PER_UNIT: f32 = 16.0;
const VIEW: [f32; 2] = [20.0, 11.25];
const TICK: f32 = 1.0 / 60.0;

/// A world with a hero at `hero` and a camera at the start, following it
/// with `camera`'s settings.
fn world(hero: [f32; 2], camera: Camera) -> (World, EntityId, EntityId) {
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::at(hero));
    let cam = world.spawn("Camera", Transform::default());
    world.get_mut(cam).unwrap().camera = Some(Box::new(Camera {
        follows: Some(hero),
        ..camera
    }));
    (world, hero, cam)
}

fn at(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

#[test]
fn it_stays_put_while_what_it_follows_is_in_its_dead_zone() {
    let (mut world, _, cam) = world([0.9, -0.7], Camera::default());
    assert!(world.follow_cameras(TICK, VIEW, PER_UNIT).is_empty());
    assert_eq!(at(&world, cam), [0.0, 0.0]);
}

#[test]
fn with_no_smoothing_it_keeps_its_target_at_the_dead_zone_s_edge() {
    let camera = Camera {
        smoothing: 0.0,
        ..Camera::default()
    };
    let (mut world, _, cam) = world([5.0, -3.0], camera);
    assert_eq!(world.follow_cameras(TICK, VIEW, PER_UNIT), vec![cam]);
    let [x, y] = at(&world, cam);
    assert!((x - 4.0).abs() < 1e-5 && (y + 2.25).abs() < 1e-5, "{x} {y}");
}

#[test]
fn with_smoothing_it_eases_in_and_catches_up_in_about_that_long_never_going_past() {
    let camera = Camera {
        dead_zone: [0.0, 0.0],
        smoothing: 0.5,
        ..Camera::default()
    };
    let (mut world, _, cam) = world([10.0, 0.0], camera);
    let mut last = 0.0;
    for tick in 1..=60 {
        world.follow_cameras(TICK, VIEW, PER_UNIT);
        let x = at(&world, cam)[0];
        assert!(x > last && x <= 10.0, "tick {tick}: {x}");
        last = x;
        if tick == 30 {
            // Half a second: about 95% of the way.
            assert!((9.3..9.8).contains(&x), "{x}");
        }
    }
}

#[test]
fn staying_inside_a_map_it_never_shows_past_its_edges() {
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in 0..40 {
        map.set((x, 0), Some("Grass"));
    }
    map.set((0, 29), Some("Grass"));
    let camera = Camera {
        smoothing: 0.0,
        dead_zone: [0.0, 0.0],
        ..Camera::default()
    };
    let (mut world, hero, cam) = world([-5.0, 3.0], camera);
    let ground = world.spawn("Ground", Transform::default());
    world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    world
        .get_mut(cam)
        .unwrap()
        .camera
        .as_mut()
        .unwrap()
        .stay_inside = Some(ground);
    world.follow_cameras(TICK, VIEW, PER_UNIT);
    // The map runs from 0 to 40 across and 0 to 30 up: half the view in
    // from its left and bottom edges.
    assert_eq!(at(&world, cam), [10.0, 5.625]);
    world.parts_mut(hero).unwrap().1.position = [100.0, 100.0];
    world.follow_cameras(TICK, VIEW, PER_UNIT);
    assert_eq!(at(&world, cam), [30.0, 24.375]);
    // A map narrower than the view: its middle, across.
    let narrow = world.get_mut(ground).unwrap().tiles.as_deref_mut().unwrap();
    for x in 10..40 {
        narrow.set((x, 0), None);
    }
    world.follow_cameras(TICK, VIEW, PER_UNIT);
    assert_eq!(at(&world, cam)[0], 5.0);
}

#[test]
fn the_game_looks_through_the_first_active_camera() {
    let mut world = World::default();
    assert_eq!(world.active_camera(), None);
    let off = world.spawn("Off", Transform::at([1.0, 0.0]));
    world.get_mut(off).unwrap().camera = Some(Box::new(Camera {
        active: false,
        ..Camera::default()
    }));
    assert_eq!(world.looking_at(0), None);
    let first = world.spawn("First", Transform::at([2.0, 0.0]));
    world.get_mut(first).unwrap().camera = Some(Box::new(Camera::default()));
    let second = world.spawn("Second", Transform::at([3.0, 0.0]));
    world.get_mut(second).unwrap().camera = Some(Box::new(Camera::default()));
    assert_eq!(world.active_camera(), Some(first));
    assert_eq!(world.looking_at(0), Some([2.0, 0.0]));
}

#[test]
fn a_shake_moves_only_what_s_seen_dies_away_and_is_the_same_every_time() {
    let mut world = World::default();
    let cam = world.spawn("Camera", Transform::default());
    world.get_mut(cam).unwrap().camera = Some(Box::new(Camera::default()));
    assert!(world.shake(None, 0.5, 30, 10));
    let mut seen = Vec::new();
    for tick in 10..40 {
        let [x, y] = world.looking_at(tick).unwrap();
        assert!(x.abs() <= 0.5 && y.abs() <= 0.5);
        seen.push([x, y]);
    }
    assert!(seen.iter().any(|p| p[0].abs() > 0.05));
    // Dying away: the last ticks move far less than the first.
    let early: f32 = seen[..5].iter().map(|p| p[0].abs() + p[1].abs()).sum();
    let late: f32 = seen[25..].iter().map(|p| p[0].abs() + p[1].abs()).sum();
    assert!(late < early / 4.0, "{early} {late}");
    // Over, and the camera's own place never moved.
    assert_eq!(world.looking_at(40), Some([0.0, 0.0]));
    assert_eq!(at(&world, cam), [0.0, 0.0]);
    // The same again on another world.
    let mut again = World::default();
    let other = again.spawn("Camera", Transform::default());
    again.get_mut(other).unwrap().camera = Some(Box::new(Camera::default()));
    again.shake(Some(other), 0.5, 30, 10);
    assert_eq!(again.looking_at(12), world.looking_at(12));
    // Nothing to shake: no camera.
    assert!(!World::default().shake(None, 0.5, 30, 0));
}

/// Two rooms side by side, 20 by 12 each, from 0 to 20 and 20 to 40
/// across, the second sliding in over `slide` seconds; a player at
/// `player`, and a camera following it at once, kept in the rooms.
fn rooms(player: [f32; 2], slide: f32) -> (World, EntityId, EntityId) {
    let mut world = World::default();
    for (n, x) in [10.0, 30.0].into_iter().enumerate() {
        let room = world.spawn(&format!("Room {}", n + 1), Transform::at([x, 6.0]));
        world.get_mut(room).unwrap().camera_area = Some(CameraArea {
            size: [20.0, 12.0],
            offset: [0.0, 0.0],
            slide,
        });
    }
    let player = world.spawn("Player", Transform::at(player));
    let camera = world.spawn("Camera", Transform::at([0.0, 0.0]));
    world.get_mut(camera).unwrap().camera = Some(Box::new(Camera {
        follows: Some(player),
        dead_zone: [0.0, 0.0],
        smoothing: 0.0,
        areas: true,
        ..Camera::default()
    }));
    (world, player, camera)
}

/// The game's view in the rooms' tests: 10 by 6 units.
const SMALL_VIEW: [f32; 2] = [10.0, 6.0];

fn camera_at(world: &World, camera: EntityId) -> [f32; 2] {
    world.world_transform(camera).unwrap().position
}

#[test]
fn a_camera_stays_inside_the_room_its_player_is_in() {
    let (mut world, _, camera) = rooms([2.0, 1.0], 0.4);
    world.follow_cameras(1.0 / 60.0, SMALL_VIEW, 16.0);
    // Held 5 and 3 in from the room's edges (half the view).
    assert_eq!(camera_at(&world, camera), [5.0, 3.0]);
    // The first room as the game starts is told, with no slide.
    assert_eq!(world.take_area_changes().len(), 1);
}

#[test]
fn crossing_into_the_next_room_slides_the_camera_there() {
    let (mut world, player, camera) = rooms([18.0, 6.0], 0.5);
    world.follow_cameras(1.0 / 60.0, SMALL_VIEW, 16.0);
    assert_eq!(camera_at(&world, camera), [15.0, 6.0]);
    world.take_area_changes();
    world.parts_mut(player).unwrap().1.position = [22.0, 6.0];
    world.follow_cameras(1.0 / 60.0, SMALL_VIEW, 16.0);
    let changes = world.take_area_changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(world.get(changes[0].1).unwrap().name, "Room 2");
    // On its way, a little.
    let x = camera_at(&world, camera)[0];
    assert!(x > 15.0 && x < 16.0, "{x}");
    // Half a second on, there: 5 in from Room 2's left edge.
    for _ in 0..30 {
        world.follow_cameras(1.0 / 60.0, SMALL_VIEW, 16.0);
    }
    assert_eq!(camera_at(&world, camera), [25.0, 6.0]);
}

#[test]
fn a_room_with_no_slide_cuts_and_a_player_in_no_room_keeps_the_last() {
    let (mut world, player, camera) = rooms([18.0, 6.0], 0.0);
    world.follow_cameras(1.0 / 60.0, SMALL_VIEW, 16.0);
    world.parts_mut(player).unwrap().1.position = [22.0, 6.0];
    world.follow_cameras(1.0 / 60.0, SMALL_VIEW, 16.0);
    assert_eq!(camera_at(&world, camera), [25.0, 6.0]);
    // Fallen out of every room: the camera stays in the last.
    world.parts_mut(player).unwrap().1.position = [100.0, -50.0];
    world.follow_cameras(1.0 / 60.0, SMALL_VIEW, 16.0);
    assert_eq!(camera_at(&world, camera), [35.0, 3.0]);
}

#[test]
fn a_room_smaller_than_the_view_centres_the_camera() {
    // The player off the small room's middle; the room is smaller than
    // the view both ways, so the camera sits in its middle.
    let (mut world, _, camera) = rooms([12.0, 7.0], 0.0);
    let first = world.iter().find(|(_, e)| e.name == "Room 1").unwrap().0;
    world
        .get_mut(first)
        .unwrap()
        .camera_area
        .as_mut()
        .unwrap()
        .size = [6.0, 4.0];
    world.follow_cameras(1.0 / 60.0, SMALL_VIEW, 16.0);
    assert_eq!(camera_at(&world, camera), [10.0, 6.0]);
}

#[test]
fn camera_areas_are_saved_and_read_back() {
    let (world, _, _) = rooms([2.0, 1.0], 0.25);
    let text = crate::level::write(&world);
    assert!(
        text.contains("[entity.camera_area]") && text.contains("areas = true"),
        "{text}"
    );
    let back = crate::level::read(&text).unwrap();
    let (_, room) = back.iter().find(|(_, e)| e.name == "Room 2").unwrap();
    assert_eq!(room.camera_area.unwrap().slide, 0.25);
    let (_, cam) = back.iter().find(|(_, e)| e.name == "Camera").unwrap();
    assert!(cam.camera.as_deref().unwrap().areas);
    let bad = text.replacen("slide = 0.25", "slide = 99.0", 1);
    assert!(
        crate::level::read(&bad)
            .unwrap_err()
            .0
            .contains("slides in")
    );
}

#[test]
fn an_offset_keeps_what_it_follows_off_the_middle() {
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::at([10.0, 0.0]));
    let cam = world.spawn("Camera", Transform::default());
    world.get_mut(cam).unwrap().camera = Some(Box::new(Camera {
        follows: Some(hero),
        dead_zone: [0.0, 0.0],
        smoothing: 0.0,
        offset: [-3.0, 0.0],
        ..Camera::default()
    }));
    world.follow_cameras(1.0 / 60.0, [20.0, 11.25], 16.0);
    let at = world.world_transform(cam).unwrap().position;
    assert!(
        (at[0] - 13.0).abs() < 1e-4,
        "the hero 3 left of the middle: {at:?}"
    );
}

/// Follows for `seconds`, a tick at a time.
fn go_on(world: &mut World, seconds: f32) {
    for _ in 0..(seconds / TICK).round() as u32 {
        world.follow_cameras(TICK, VIEW, PER_UNIT);
    }
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01)
}

#[test]
fn a_pan_slides_there_stays_and_comes_back_to_wherever_the_hero_has_got_to() {
    let still = Camera {
        smoothing: 0.0,
        dead_zone: [0.0, 0.0],
        ..Camera::default()
    };
    let (mut world, hero, cam) = world([0.0, 0.0], still);
    assert!(world.pan(Some([10.0, 4.0]), 1.0));
    go_on(&mut world, 0.5);
    assert!(near(world.looking_at(0).unwrap(), [5.0, 2.0]), "half way");
    assert!(world.camera_sliding());
    go_on(&mut world, 0.6);
    assert!(!world.camera_sliding());
    world.place_mut(hero).unwrap().position = [-6.0, 0.0];
    go_on(&mut world, 1.0);
    assert!(near(world.looking_at(0).unwrap(), [10.0, 4.0]), "stays");
    assert!(near(at(&world, cam), [-6.0, 0.0]), "following beneath");
    world.pan(None, 0.5);
    go_on(&mut world, 0.6);
    assert!(near(world.looking_at(0).unwrap(), [-6.0, 0.0]));
}

#[test]
fn a_pan_changed_half_way_goes_on_from_where_it_is_with_no_jump() {
    let (mut world, _, _) = world([0.0, 0.0], Camera::default());
    world.pan(Some([10.0, 0.0]), 1.0);
    go_on(&mut world, 0.5);
    let was = world.panned().unwrap();
    world.pan(Some([0.0, 10.0]), 1.0);
    assert!(near(world.panned().unwrap(), was));
    // At once, for no seconds; and nothing to pan without a camera.
    world.pan(Some([3.0, 3.0]), 0.0);
    assert!(near(world.panned().unwrap(), [3.0, 3.0]));
    assert!(!World::default().pan(Some([1.0, 1.0]), 1.0));
}

#[test]
fn a_zoom_slides_and_stays_and_a_room_is_kept_to_as_zoomed() {
    let (mut world, _, cam) = world(
        [-9.0, 0.0],
        Camera {
            smoothing: 0.0,
            dead_zone: [0.0, 0.0],
            areas: true,
            ..Camera::default()
        },
    );
    let room = world.spawn("Room", Transform::default());
    world.get_mut(room).unwrap().camera_area = Some(CameraArea::default());
    go_on(&mut world, 0.1);
    assert!(near(at(&world, cam), [0.0, 0.0]), "the room fills the view");
    world.zoom_to(2.0, 0.5);
    go_on(&mut world, 0.6);
    assert_eq!(world.zoom(), 2.0);
    assert!(near(at(&world, cam), [-5.0, 0.0]), "half the room is seen");
    world.zoom_to(1_000.0, 0.0);
    assert_eq!(world.zoom(), ZOOMS[1]);
}

#[test]
fn a_level_s_first_look_is_where_its_camera_settles() {
    let camera = Camera {
        smoothing: 0.3,
        dead_zone: [0.0, 0.0],
        offset: [0.0, 1.0],
        active: true,
        ..Camera::default()
    };
    let (mut world, _, cam) = world([30.0, 8.0], camera);
    let [x, y] = world.first_look(VIEW, PER_UNIT).unwrap();
    assert_eq!(at(&world, cam), [0.0, 0.0], "only looked at");
    for _ in 0..600 {
        world.follow_cameras(TICK, VIEW, PER_UNIT);
    }
    let [there_x, there_y] = at(&world, cam);
    assert!(
        (x - there_x).abs() < 0.01 && (y - there_y).abs() < 0.01,
        "{x} {y}"
    );
    world.get_mut(cam).unwrap().camera.as_mut().unwrap().active = false;
    assert_eq!(world.first_look(VIEW, PER_UNIT), None);
}
