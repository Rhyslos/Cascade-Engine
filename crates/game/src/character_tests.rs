use crate::character::*;
use crate::colliders::{Collider, NEW_BOX, Shape};
use crate::input::{Actions, Devices, Frame};
use crate::tiles::TileMap;
use crate::world::{EntityId, Transform, World};

const PER_UNIT: f32 = 16.0;
const TICK: f32 = 1.0 / 60.0;

/// Ground from -10 to 10 across, its top at 0, with a wall at x = 5 two
/// cells high, and a character standing on it at `at` with `settings`.
fn level(at: [f32; 2], settings: Character) -> (World, EntityId) {
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in -10..=10 {
        map.set((x, -1), Some("Grass"));
    }
    map.set((5, 0), Some("Grass"));
    map.set((5, 1), Some("Grass"));
    let entity = world.get_mut(ground).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    let hero = world.spawn("Hero", Transform::at(at));
    let entity = world.get_mut(hero).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.character = Some(Box::new(settings));
    (world, hero)
}

/// The keyboard, sampled a tick at a time with some keys held.
struct Keys {
    devices: Devices,
    actions: Actions,
}

impl Keys {
    fn new() -> Self {
        Self {
            devices: Devices::default(),
            actions: Actions::default(),
        }
    }

    fn frame(&mut self, down: &[&str]) -> Frame {
        for key in ["A", "D", "W", "S", "Space"] {
            self.devices.set(key, down.contains(&key));
        }
        self.devices.sample(&self.actions)
    }
}

fn at(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

fn state(world: &World, id: EntityId) -> &Character {
    world.get(id).unwrap().character.as_deref().unwrap()
}

/// Plays `ticks` ticks with `down` held, giving what it did, by tick.
fn play(world: &mut World, keys: &mut Keys, down: &[&str], ticks: usize) -> Vec<(usize, Did)> {
    let mut did = Vec::new();
    for tick in 0..ticks {
        let frame = keys.frame(down);
        for (_, what) in world.run_characters(&frame, TICK, PER_UNIT, 0.0).1 {
            did.push((tick, what));
        }
    }
    did
}

#[test]
fn it_falls_and_lands_once() {
    let (mut world, hero) = level([0.0, 4.0], Character::default());
    let mut keys = Keys::new();
    let did = play(&mut world, &mut keys, &[], 120);
    assert_eq!(
        did.iter().filter(|(_, d)| *d == Did::Landed).count(),
        1,
        "{did:?}"
    );
    assert!(at(&world, hero)[1].abs() < 1e-3);
    assert!(state(&world, hero).touched.unwrap().ground);
    // Standing there says nothing more.
    assert!(play(&mut world, &mut keys, &[], 60).is_empty());
}

#[test]
fn it_runs_up_to_speed_in_its_time_and_stops_in_its_time() {
    let settings = Character::default();
    let (mut world, hero) = level([-8.0, 0.0], settings.clone());
    let mut keys = Keys::new();
    play(&mut world, &mut keys, &["D"], 1);
    play(
        &mut world,
        &mut keys,
        &["D"],
        (settings.speed_up / TICK) as usize + 1,
    );
    assert!((state(&world, hero).moving[0] - settings.run_speed).abs() < 1e-3);
    play(
        &mut world,
        &mut keys,
        &[],
        (settings.slow_down / TICK) as usize + 1,
    );
    assert_eq!(state(&world, hero).moving[0], 0.0);
    // Left runs the other way.
    play(&mut world, &mut keys, &["A"], 30);
    assert!(state(&world, hero).moving[0] < 0.0);
}

#[test]
fn a_held_jump_reaches_its_height_and_comes_back_down() {
    let settings = Character::default();
    let (mut world, hero) = level([0.0, 0.0], settings.clone());
    let mut keys = Keys::new();
    play(&mut world, &mut keys, &[], 1);
    let mut highest: f32 = 0.0;
    let mut did = Vec::new();
    for _ in 0..120 {
        did.extend(
            play(&mut world, &mut keys, &["Space"], 1)
                .into_iter()
                .map(|(_, d)| d),
        );
        highest = highest.max(at(&world, hero)[1]);
    }
    assert!(did.contains(&Did::Jumped), "{did:?}");
    assert!(did.contains(&Did::Landed), "{did:?}");
    assert!(
        (highest - settings.jump_height).abs() < 0.15,
        "{highest} against {}",
        settings.jump_height
    );
}

#[test]
fn letting_go_early_makes_a_lower_jump() {
    let settings = Character::default();
    let (mut world, hero) = level([0.0, 0.0], settings.clone());
    let mut keys = Keys::new();
    play(&mut world, &mut keys, &[], 1);
    play(&mut world, &mut keys, &["Space"], 4);
    let mut highest: f32 = 0.0;
    for _ in 0..90 {
        play(&mut world, &mut keys, &[], 1);
        highest = highest.max(at(&world, hero)[1]);
    }
    assert!(
        highest > 0.2 && highest < settings.jump_height * 0.6,
        "{highest}"
    );
    // Turned off, letting go doesn't cut it short.
    let (mut world, hero) = level(
        [0.0, 0.0],
        Character {
            lower_jump: false,
            ..settings.clone()
        },
    );
    play(&mut world, &mut keys, &[], 1);
    play(&mut world, &mut keys, &["Space"], 4);
    let mut highest: f32 = 0.0;
    for _ in 0..90 {
        play(&mut world, &mut keys, &[], 1);
        highest = highest.max(at(&world, hero)[1]);
    }
    assert!((highest - settings.jump_height).abs() < 0.15, "{highest}");
}

#[test]
fn holding_jump_doesnt_jump_again_on_landing() {
    let (mut world, _) = level([0.0, 0.0], Character::default());
    let mut keys = Keys::new();
    play(&mut world, &mut keys, &[], 1);
    let did = play(&mut world, &mut keys, &["Space"], 240);
    assert_eq!(
        did.iter().filter(|(_, d)| *d == Did::Jumped).count(),
        1,
        "{did:?}"
    );
}

/// Ticks from running right off the ground's right end at x = 10 (with no
/// wall in the way) until it's in the air.
fn run_off_edge() -> (World, EntityId, Keys) {
    let (mut world, hero) = level([7.0, 0.0], Character::default());
    let mut keys = Keys::new();
    for _ in 0..240 {
        play(&mut world, &mut keys, &["D"], 1);
        if !state(&world, hero).touched.unwrap().ground {
            return (world, hero, keys);
        }
    }
    panic!("never ran off the edge");
}

#[test]
fn a_jump_just_after_running_off_an_edge_still_jumps() {
    // The wall at x = 5 is two cells high: start past it.
    let (mut world, _, mut keys) = run_off_edge();
    play(&mut world, &mut keys, &["D"], 2);
    let did = play(&mut world, &mut keys, &["D", "Space"], 1);
    assert_eq!(did, vec![(0, Did::Jumped)]);
}

#[test]
fn a_jump_long_after_running_off_an_edge_doesnt() {
    let (mut world, _, mut keys) = run_off_edge();
    play(&mut world, &mut keys, &["D"], 12);
    let did = play(&mut world, &mut keys, &["D", "Space"], 1);
    assert!(did.is_empty(), "{did:?}");
}

#[test]
fn a_jump_pressed_just_before_landing_jumps_on_landing() {
    // When it lands, falling from 4 units up.
    let (mut world, _) = level([0.0, 4.0], Character::default());
    let mut keys = Keys::new();
    let landed = play(&mut world, &mut keys, &[], 120)
        .into_iter()
        .find(|(_, d)| *d == Did::Landed)
        .unwrap()
        .0;
    // Again, pressing jump 3 ticks before.
    let (mut world, _) = level([0.0, 4.0], Character::default());
    play(&mut world, &mut keys, &[], landed - 3);
    let did = play(&mut world, &mut keys, &["Space"], 6);
    assert!(did.iter().any(|(_, d)| *d == Did::Jumped), "{did:?}");
    // Pressed long before, it doesn't.
    let (mut world, _) = level([0.0, 4.0], Character::default());
    play(&mut world, &mut keys, &[], landed - 20);
    play(&mut world, &mut keys, &["Space"], 1);
    let did = play(&mut world, &mut keys, &[], 30);
    assert!(!did.iter().any(|(_, d)| *d == Did::Jumped), "{did:?}");
}

#[test]
fn a_wall_stops_it() {
    let (mut world, hero) = level([2.0, 0.0], Character::default());
    let mut keys = Keys::new();
    play(&mut world, &mut keys, &["D"], 120);
    let x = at(&world, hero)[0];
    assert!(x < 5.0 && x > 4.0, "{x}");
    assert!(state(&world, hero).touched.unwrap().wall);
}

#[test]
fn down_and_jump_drop_it_through_a_one_way_platform() {
    let (mut world, hero) = level([0.0, 3.0], Character::default());
    let shelf = world.spawn("Shelf", Transform::at([0.0, 2.0]));
    world.get_mut(shelf).unwrap().collider = Some(Collider {
        one_way: true,
        ..Collider::solid(Shape::Box {
            size: [4.0, 0.25],
            offset: [0.0, -0.125],
        })
    });
    let mut keys = Keys::new();
    play(&mut world, &mut keys, &[], 60);
    assert!((at(&world, hero)[1] - 2.0).abs() < 1e-3);
    let did = play(&mut world, &mut keys, &["S", "Space"], 1);
    assert!(!did.iter().any(|(_, d)| *d == Did::Jumped));
    play(&mut world, &mut keys, &[], 60);
    assert!(at(&world, hero)[1].abs() < 1e-3);
}

#[test]
fn turned_off_it_stays_still() {
    let (mut world, hero) = level(
        [0.0, 4.0],
        Character {
            on: false,
            ..Character::default()
        },
    );
    let mut keys = Keys::new();
    assert!(play(&mut world, &mut keys, &["D", "Space"], 30).is_empty());
    assert_eq!(at(&world, hero), [0.0, 4.0]);
}

#[test]
fn odd_settings_never_make_nonsense() {
    let odd = [
        Character {
            speed_up: 0.0,
            slow_down: 0.0,
            grace: 0.0,
            early_press: 0.0,
            ..Character::default()
        },
        Character {
            run_speed: 0.0,
            jump_height: 0.0,
            fastest_fall: 0.0,
            ..Character::default()
        },
        Character {
            time_up: 0.01,
            jump_height: 1000.0,
            run_speed: 1000.0,
            fastest_fall: 1000.0,
            ..Character::default()
        },
        Character {
            moves: "Nothing".to_string(),
            jump: String::new(),
            ..Character::default()
        },
    ];
    for settings in odd {
        assert_eq!(character_problem(&settings), None, "{settings:?}");
        let (mut world, hero) = level([0.0, 1.0], settings);
        let mut keys = Keys::new();
        for (i, down) in [&["D", "Space"][..], &["A"], &["S", "Space"], &[]]
            .iter()
            .enumerate()
        {
            play(&mut world, &mut keys, down, 30 + i);
            let p = at(&world, hero);
            assert!(p[0].is_finite() && p[1].is_finite(), "{p:?}");
            // Running off the ground's ends is fine; through it isn't.
            if p[0].abs() < 9.0 {
                assert!(p[1] > -0.01, "fell through the ground: {p:?}");
            }
        }
    }
}

#[test]
fn settings_out_of_range_are_problems() {
    for bad in [
        Character {
            run_speed: f32::NAN,
            ..Character::default()
        },
        Character {
            jump_height: -1.0,
            ..Character::default()
        },
        Character {
            time_up: 0.0,
            ..Character::default()
        },
        Character {
            grace: f32::INFINITY,
            ..Character::default()
        },
        Character {
            jump: "J".repeat(65),
            ..Character::default()
        },
    ] {
        assert!(character_problem(&bad).is_some(), "{bad:?}");
    }
}

#[test]
fn characters_are_saved_in_a_level_and_read_back() {
    let settings = Character {
        run_speed: 9.0,
        jump_height: 4.5,
        lower_jump: false,
        moves: "Walk".to_string(),
        on: false,
        ..Character::default()
    };
    let (world, _) = level([0.0, 0.0], settings.clone());
    let text = crate::level::write(&world);
    assert!(text.contains("[entity.character]"), "{text}");
    let back = crate::level::read(&text).unwrap();
    let (_, hero) = back.iter().find(|(_, e)| e.name == "Hero").unwrap();
    assert_eq!(
        hero.character.as_deref().unwrap().settings(),
        settings.settings()
    );
    // Settings out of range are refused, not read.
    let bad = text.replace("run_speed = 9.0", "run_speed = -9.0");
    assert!(bad != text && crate::level::read(&bad).is_err());
}

#[test]
fn a_thousand_characters_run_quickly() {
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    world.get_mut(ground).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [4000.0, 1.0],
        offset: [0.0, -0.5],
    }));
    for i in 0..1000 {
        let id = world.spawn("Hero", Transform::at([i as f32 * 2.0 - 1000.0, 1.0]));
        let entity = world.get_mut(id).unwrap();
        entity.collider = Some(Collider::solid(NEW_BOX));
        entity.character = Some(Box::new(Character::default()));
    }
    let mut keys = Keys::new();
    play(&mut world, &mut keys, &["D"], 30);
    let start = std::time::Instant::now();
    play(&mut world, &mut keys, &["D", "Space"], 60);
    let each = start.elapsed().as_secs_f64() * 1000.0 / 60.0;
    eprintln!("1,000 characters: {each:.3} ms a tick");
    if !cfg!(debug_assertions) {
        assert!(each < 4.0, "{each} ms a tick");
    }
}

/// A top-down character on open ground at `at`, nothing under it, with a
/// wall of tiles at x = 5.
fn from_above(at: [f32; 2]) -> (World, EntityId) {
    let (mut world, hero) = level(
        at,
        Character {
            top_down: true,
            speed_up: 0.0,
            slow_down: 0.0,
            ..Character::default()
        },
    );
    // Lift it clear of the ground's tiles, which a top-down game wouldn't
    // stand on.
    world.place_mut(hero).unwrap().position[1] = 4.0;
    (world, hero)
}

#[test]
fn from_above_it_walks_every_way_and_never_falls() {
    let (mut world, hero) = from_above([0.0, 0.0]);
    let mut keys = Keys::new();
    keys.devices.set("W", true);
    let frame = keys.devices.sample(&keys.actions);
    for _ in 0..30 {
        world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    }
    let up = at(&world, hero);
    assert!(up[1] > 4.0 + 2.0, "walked up: {up:?}");
    keys.devices.set("W", false);
    let still = keys.devices.sample(&keys.actions);
    for _ in 0..30 {
        world.run_characters(&still, TICK, PER_UNIT, 0.0);
    }
    let after = at(&world, hero);
    assert!((after[1] - up[1]).abs() < 1e-4, "doesn't fall: {after:?}");
}

#[test]
fn from_above_it_is_never_faster_on_a_slant() {
    let (mut world, hero) = from_above([0.0, 0.0]);
    let mut keys = Keys::new();
    keys.devices.set("A", true);
    keys.devices.set("W", true);
    let frame = keys.devices.sample(&keys.actions);
    world.run_characters(&frame, TICK, PER_UNIT, 0.0);
    let speed = state(&world, hero).moving;
    let length = (speed[0] * speed[0] + speed[1] * speed[1]).sqrt();
    assert!(length <= Character::default().run_speed + 1e-3, "{speed:?}");
    assert!(speed[0] < 0.0 && speed[1] > 0.0);
}

#[test]
fn from_above_a_wall_stops_it_and_says_so() {
    let (mut world, hero) = from_above([3.0, 0.0]);
    world.place_mut(hero).unwrap().position[1] = 0.0;
    let mut keys = Keys::new();
    let frame = keys.frame(&["D"]);
    let mut hit = 0;
    for _ in 0..60 {
        let (_, did) = world.run_characters(&frame, TICK, PER_UNIT, 0.0);
        hit += did.iter().filter(|(_, d)| *d == Did::HitWall).count();
    }
    assert!(at(&world, hero)[0] < 5.0, "stopped by the wall");
    assert_eq!(hit, 1, "said once");
}

#[test]
fn a_top_down_character_is_saved_and_read_back() {
    let settings = Character {
        top_down: true,
        ..Character::default()
    };
    let (world, _) = level([0.0, 0.0], settings);
    let text = crate::level::write(&world);
    assert!(text.contains("top_down = true"), "{text}");
    let back = crate::level::read(&text).unwrap();
    let (_, hero) = back.iter().find(|(_, e)| e.name == "Hero").unwrap();
    assert!(hero.character.as_deref().unwrap().top_down);
}

#[test]
fn a_push_knocks_it_back_and_up_and_fades() {
    let (mut world, hero) = level([0.0, 0.0], Character::default());
    let mut keys = Keys::new();
    play(&mut world, &mut keys, &[], 10);
    let start = at(&world, hero);
    world
        .get_mut(hero)
        .unwrap()
        .character
        .as_deref_mut()
        .unwrap()
        .push([-20.0, 8.0]);
    play(&mut world, &mut keys, &[], 3);
    let after = at(&world, hero);
    assert!(after[0] < start[0] - 0.5, "knocked back: {after:?}");
    assert!(after[1] > start[1], "off the ground: {after:?}");
    // Faded within its time: standing still again, back on the ground.
    play(&mut world, &mut keys, &[], 120);
    assert_eq!(state(&world, hero).pushed, [0.0, 0.0]);
    let settled = at(&world, hero);
    play(&mut world, &mut keys, &[], 5);
    assert_eq!(at(&world, hero), settled);
    // A wall ends a push.
    let push = state(&world, hero).clone();
    assert!(!push.clone().push([f32::NAN, 0.0]));
    assert!(!push.clone().push([HARDEST_PUSH * 2.0, 0.0]));
}

#[test]
fn from_above_a_push_fades_both_ways() {
    let (mut world, hero) = from_above([0.0, 0.0]);
    world
        .get_mut(hero)
        .unwrap()
        .character
        .as_deref_mut()
        .unwrap()
        .push([0.0, 10.0]);
    let mut keys = Keys::new();
    let still = keys.frame(&[]);
    let start = at(&world, hero);
    for _ in 0..60 {
        world.run_characters(&still, TICK, PER_UNIT, 0.0);
    }
    let moved = at(&world, hero)[1] - start[1];
    // 10 units a second slowing by 40 each second: 10² / (2 × 40).
    assert!((moved - 1.25).abs() < 0.2, "{moved}");
    assert_eq!(state(&world, hero).pushed, [0.0, 0.0]);
}

#[test]
fn a_run_speed_of_nothing_stops_it() {
    for top_down in [false, true] {
        let (mut world, hero) = level(
            [-8.0, 0.0],
            Character {
                top_down,
                ..Character::default()
            },
        );
        let mut keys = Keys::new();
        play(&mut world, &mut keys, &["D"], 30);
        let entity = world.get_mut(hero).unwrap();
        entity.character.as_mut().unwrap().run_speed = 0.0;
        // Its slowing down takes 0.05 seconds: 3 ticks.
        play(&mut world, &mut keys, &["D"], 4);
        assert_eq!(state(&world, hero).moving[0], 0.0);
    }
}

#[test]
fn running_never_stops_it_dropping_through_tiles() {
    for (way, start) in ["A", "D"]
        .into_iter()
        .flat_map(|w| (0..100).map(move |n| (w, n)))
    {
        let (mut world, hero) = level([start as f32 * 0.01, 3.0], Character::default());
        let shelf = world.spawn("Shelf", Transform::default());
        let mut map = TileMap::new("tiles", [16, 16]);
        for x in -10..=10 {
            map.set((x, 2), Some("Shelf"));
        }
        let entity = world.get_mut(shelf).unwrap();
        entity.tiles = Some(Box::new(map));
        entity.collider = Some(Collider {
            one_way: true,
            ..Collider::solid(Shape::Tiles)
        });
        let mut keys = Keys::new();
        play(&mut world, &mut keys, &[way], 20);
        play(&mut world, &mut keys, &[way, "S", "Space"], 10);
        assert!(at(&world, hero)[1] < 2.9, "running {way} from {start}");
    }
}

/// A top-down farmer whose look plays `Idle`, walking with `Walk`.
fn farmer(starts_with: &str) -> (World, EntityId) {
    let (mut world, hero) = from_above([0.0, 0.0]);
    let entity = world.get_mut(hero).unwrap();
    let mut look = crate::world::Look::new(crate::world::NO_PICTURE);
    look.clips = Some(crate::clips::Playing::new("farmer", starts_with));
    entity.look = Some(look);
    let c = entity.character.as_mut().unwrap();
    c.walk_clip = "Walk".to_string();
    c.stand_clip = "Idle".to_string();
    (world, hero)
}

fn playing(world: &World, id: EntityId) -> crate::clips::Playing {
    let look = world.get(id).unwrap().look.as_ref().unwrap();
    look.clips.clone().unwrap()
}

/// One tick at the time `now` with `keys` held.
fn tick(world: &mut World, held: &[&str], now: f64) {
    let frame = Keys::new().frame(held);
    world.run_characters(&frame, TICK, PER_UNIT, now);
}

#[test]
fn from_above_it_faces_each_of_the_eight_ways_it_walks_and_keeps_the_last() {
    use crate::clips::Facing;
    let (mut world, hero) = farmer("Idle");
    for (keys, facing) in [
        (&["D"][..], Facing::Right),
        (&["D", "W"], Facing::UpRight),
        (&["W"], Facing::Up),
        (&["A", "W"], Facing::UpLeft),
        (&["A"], Facing::Left),
        (&["A", "S"], Facing::DownLeft),
        (&["S"], Facing::Down),
        (&["D", "S"], Facing::DownRight),
        (&[], Facing::DownRight),
    ] {
        tick(&mut world, keys, 0.0);
        assert_eq!(playing(&world, hero).facing, facing, "{keys:?}");
    }
    // Not when it's unticked, and never from the side.
    for (turns, top_down) in [(false, true), (true, false)] {
        let c = world.get_mut(hero).unwrap().character.as_mut().unwrap();
        (c.turns, c.top_down) = (turns, top_down);
        tick(&mut world, &["A"], 0.0);
        assert_eq!(playing(&world, hero).facing, Facing::DownRight);
    }
}

#[test]
fn from_above_it_plays_its_clips_from_when_it_starts_and_stops() {
    let (mut world, hero) = farmer("Wave");
    let seen = |world: &mut World, keys: &[&str], now: f64| {
        tick(world, keys, now);
        let p = playing(world, hero);
        (p.clip, p.started)
    };
    // It takes over what its look starts with, once.
    assert_eq!(seen(&mut world, &[], 1.0), ("Idle".to_string(), 1.0));
    assert_eq!(seen(&mut world, &["A"], 2.0), ("Walk".to_string(), 2.0));
    assert_eq!(seen(&mut world, &["W"], 3.0), ("Walk".to_string(), 2.0));
    assert_eq!(seen(&mut world, &[], 4.0), ("Idle".to_string(), 4.0));
    // A swing game code plays is left alone until code plays its own again.
    let play = |world: &mut World, clip: &str| {
        let look = world.get_mut(hero).unwrap().look.as_mut().unwrap();
        look.clips.as_mut().unwrap().clip = clip.to_string();
    };
    play(&mut world, "Hoe");
    assert_eq!(seen(&mut world, &["A"], 5.0).0, "Hoe");
    play(&mut world, "Idle");
    assert_eq!(seen(&mut world, &["A"], 6.0).0, "Walk");
    // Turned off mid-walk, it stands.
    assert!(world.stop_walking(hero, 7.0));
    assert_eq!(playing(&world, hero).clip, "Idle");
    assert!(!world.stop_walking(hero, 8.0));
    // With only one chosen, clips are game code's.
    let c = world.get_mut(hero).unwrap().character.as_mut().unwrap();
    c.stand_clip.clear();
    assert_eq!(seen(&mut world, &["A"], 9.0).0, "Idle");
}

#[test]
fn from_above_its_look_is_saved_and_an_older_file_leaves_turning_to_code() {
    let (world, _) = farmer("Idle");
    let text = crate::level::write(&world);
    let read = |text: &str| {
        let back = crate::level::read(text).unwrap();
        let c = back.iter().find_map(|(_, e)| e.character.clone()).unwrap();
        (c.turns, c.walk_clip.clone(), c.stand_clip.clone())
    };
    assert_eq!(read(&text), (true, "Walk".into(), "Idle".into()));
    let older: String = text
        .lines()
        .filter(|l| {
            !["turns", "walk_clip", "stand_clip"]
                .iter()
                .any(|w| l.starts_with(w))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(read(&older), (false, String::new(), String::new()));
}
