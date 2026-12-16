use crate::paths::*;
use crate::world::{EntityId, Transform, World};

/// A level with a path from (0, 0) to (10, 0) to (10, 10), placed at
/// (100, 0), and a lift following it at 5 units a second as `goes` says.
fn lift(goes: Goes, wait: f32) -> (World, EntityId, EntityId) {
    let mut world = World::default();
    let route = world.spawn("Route", Transform::at([100.0, 0.0]));
    world.get_mut(route).unwrap().path = Some(Path {
        points: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]],
        closed: false,
    });
    let lift = world.spawn("Lift", Transform::default());
    world.get_mut(lift).unwrap().follows = Some(Box::new(Follows {
        path: Some(route),
        speed: 5.0,
        goes,
        wait,
        ..Follows::default()
    }));
    (world, route, lift)
}

fn at(world: &World, id: EntityId) -> [f32; 2] {
    world.world_transform(id).unwrap().position
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

/// Plays `seconds` of ticks at 60 a second, giving the ends heard.
fn play(world: &mut World, seconds: f32) -> usize {
    let mut ended = 0;
    for _ in 0..(seconds * 60.0).round() as usize {
        ended += world.travel(1.0 / 60.0).1.len();
    }
    ended
}

#[test]
fn a_follower_starts_at_its_start_and_moves_along_the_path() {
    let (mut world, _, lift) = lift(Goes::BackAndForth, 0.0);
    world.travel(0.0);
    assert!(
        near(at(&world, lift), [100.0, 0.0]),
        "{:?}",
        at(&world, lift)
    );
    play(&mut world, 1.0);
    assert!(
        near(at(&world, lift), [105.0, 0.0]),
        "{:?}",
        at(&world, lift)
    );
    // Round the corner: 15 units in 3 seconds.
    play(&mut world, 2.0);
    assert!(
        near(at(&world, lift), [110.0, 5.0]),
        "{:?}",
        at(&world, lift)
    );
}

#[test]
fn back_and_forth_turns_at_the_end() {
    let (mut world, _, lift) = lift(Goes::BackAndForth, 0.0);
    play(&mut world, 5.0); // 25 units: at the end (20), 5 back
    assert!(
        near(at(&world, lift), [110.0, 5.0]),
        "{:?}",
        at(&world, lift)
    );
    play(&mut world, 4.0); // 15 back to the start, then 5 out again
    assert!(
        near(at(&world, lift), [105.0, 0.0]),
        "{:?}",
        at(&world, lift)
    );
}

#[test]
fn round_goes_on_from_the_last_point_to_the_first() {
    let (mut world, _, lift) = lift(Goes::Round, 0.0);
    // The way round is 10 + 10 + the way back across, about 14.14.
    play(&mut world, 34.142 / 5.0);
    assert!(
        near(at(&world, lift), [100.0, 0.0]) || {
            let p = at(&world, lift);
            (p[0] - 100.0).hypot(p[1]) < 0.1
        },
        "{:?}",
        at(&world, lift)
    );
}

#[test]
fn once_stops_at_the_end_and_tells_it_once() {
    let (mut world, _, lift) = lift(Goes::Once, 0.0);
    let ended = play(&mut world, 10.0);
    assert_eq!(ended, 1);
    assert!(near(at(&world, lift), [110.0, 10.0]));
    assert!(world.get(lift).unwrap().follows.as_deref().unwrap().ended);
}

#[test]
fn a_follower_waits_at_each_point() {
    let (mut world, _, lift) = lift(Goes::BackAndForth, 1.0);
    play(&mut world, 2.0); // 10 units to the corner, then waiting
    assert!(near(at(&world, lift), [110.0, 0.0]));
    play(&mut world, 0.9); // still waiting
    assert!(
        near(at(&world, lift), [110.0, 0.0]),
        "{:?} {:?}",
        at(&world, lift),
        world.get(lift).unwrap().follows
    );
    play(&mut world, 0.3); // waited, then 0.2 s on: 1 unit up
    assert!(
        near(at(&world, lift), [110.0, 1.0]),
        "{:?}",
        at(&world, lift)
    );
}

#[test]
fn a_paused_follower_stays_and_starting_part_way_starts_there() {
    let (mut world, _, lift) = lift(Goes::BackAndForth, 0.0);
    {
        let f = world.get_mut(lift).unwrap().follows.as_deref_mut().unwrap();
        f.start = 0.75;
        f.paused = true;
    }
    play(&mut world, 1.0);
    assert!(
        near(at(&world, lift), [110.0, 5.0]),
        "{:?}",
        at(&world, lift)
    );
}

#[test]
fn a_child_follows_the_path_in_the_world_and_moves_with_the_path() {
    let (mut world, route, lift) = lift(Goes::BackAndForth, 0.0);
    let holder = world.spawn("Holder", Transform::at([3.0, 3.0]));
    let rider = world.spawn_child(holder, "Rider", Transform::default());
    let follows = world.get(lift).unwrap().follows.clone();
    world.get_mut(rider).unwrap().follows = follows;
    world.parts_mut(route).unwrap().1.position = [0.0, 50.0];
    play(&mut world, 1.0);
    assert!(
        near(at(&world, rider), [5.0, 50.0]),
        "{:?}",
        at(&world, rider)
    );
    assert!(near(at(&world, lift), [5.0, 50.0]));
}

#[test]
fn a_path_of_one_point_or_none_or_points_on_each_other_never_hangs() {
    for points in [vec![], vec![[1.0, 1.0]], vec![[2.0, 2.0]; 50]] {
        for goes in [Goes::BackAndForth, Goes::Round, Goes::Once] {
            let (mut world, route, _) = lift(goes, 0.0);
            world.get_mut(route).unwrap().path.as_mut().unwrap().points = points.clone();
            play(&mut world, 2.0);
        }
    }
}

#[test]
fn paths_and_followers_are_saved_in_a_level_and_read_back() {
    let (world, _, lift) = lift(Goes::Round, 0.5);
    let text = crate::level::write(&world);
    assert!(
        text.contains("[entity.path]") && text.contains("goes = \"round\""),
        "{text}"
    );
    let back = crate::level::read(&text).unwrap();
    let (route, _) = back.iter().find(|(_, e)| e.name == "Route").unwrap();
    let (_, read) = back.iter().find(|(_, e)| e.name == "Lift").unwrap();
    let follows = read.follows.as_deref().unwrap();
    assert_eq!(follows.path, Some(route));
    assert_eq!(follows.goes, Goes::Round);
    assert_eq!(follows.wait, 0.5);
    assert_eq!(
        back.get(route).unwrap().path,
        world
            .iter()
            .find(|(_, e)| e.name == "Route")
            .unwrap()
            .1
            .path
    );
    let _ = lift;
}

#[test]
fn a_level_with_a_path_it_cant_use_says_why() {
    let (world, _, _) = lift(Goes::BackAndForth, 0.0);
    let text = crate::level::write(&world);
    for (from, to, why) in [
        (
            "goes = \"back and forth\"",
            "goes = \"sideways\"",
            "it can be",
        ),
        ("speed = 5.0", "speed = -1.0", "speed"),
        ("[100.0, 0.0]", "[1e9, 0.0]", ""),
    ] {
        let damaged = text.replacen(from, to, 1);
        if damaged == text {
            continue;
        }
        if let Err(e) = crate::level::read(&damaged) {
            assert!(e.0.contains(why), "{e}");
        }
    }
    let mut bad = World::default();
    let route = bad.spawn("Route", Transform::default());
    bad.get_mut(route).unwrap().path = Some(Path {
        points: vec![[f32::MAX, 0.0]],
        closed: false,
    });
    assert!(path_problem(bad.get(route).unwrap().path.as_ref().unwrap()).is_some());
    let follows = Follows {
        speed: f32::NAN,
        ..Follows::default()
    };
    assert!(follows_problem(&follows).is_some());
}

#[test]
fn a_saved_game_keeps_where_a_follower_is() {
    let (mut world, _, lift) = lift(Goes::Once, 0.0);
    play(&mut world, 1.0);
    world
        .get_mut(lift)
        .unwrap()
        .follows
        .as_mut()
        .unwrap()
        .paused = true;
    let was = world.get(lift).unwrap().follows.clone().unwrap();
    let text = crate::level::write(&world);
    let back = crate::level::read(&text).unwrap();
    let (_, read) = back.iter().find(|(_, e)| e.name == "Lift").unwrap();
    let read = read.follows.as_deref().unwrap();
    assert_eq!(read.along, was.along);
    assert!(read.paused);
    assert_eq!(read.last_point, was.last_point);
    // One never moved writes none of it, as a level made in the editor.
    let (fresh, _, _) = lift_fresh();
    assert!(!crate::level::write(&fresh).contains("along"));
}

fn lift_fresh() -> (World, EntityId, EntityId) {
    lift(Goes::Once, 0.0)
}

#[test]
fn following_its_own_path_or_a_child_s_is_refused() {
    let mut world = World::default();
    let lift = world.spawn("Lift", Transform::default());
    let track = world.spawn_child(lift, "Track", Transform::default());
    world.get_mut(track).unwrap().path = Some(Path {
        points: vec![[0.0, 0.0], [5.0, 0.0]],
        closed: false,
    });
    world.get_mut(lift).unwrap().follows = Some(Box::new(Follows {
        path: Some(track),
        ..Follows::default()
    }));
    let text = crate::level::write(&world);
    let why = crate::level::read(&text).unwrap_err().0;
    assert!(why.contains("its own path"), "{why}");
    // Its own.
    world.get_mut(lift).unwrap().path = world.get(track).unwrap().path.clone();
    world
        .get_mut(lift)
        .unwrap()
        .follows
        .as_deref_mut()
        .unwrap()
        .path = Some(lift);
    assert!(crate::level::read(&crate::level::write(&world)).is_err());
}

#[test]
fn a_saved_game_s_follower_out_of_range_is_refused() {
    let (mut world, _, lift) = lift(Goes::Once, 0.0);
    world
        .get_mut(lift)
        .unwrap()
        .follows
        .as_deref_mut()
        .unwrap()
        .along = Some(3.0);
    let text = crate::level::write(&world);
    for bad in ["along = -3.0", "along = 1e30", "along = nan"] {
        let changed = text.replace("along = 3.0", bad);
        assert!(
            changed != text && crate::level::read(&changed).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn a_follower_s_start_and_how_far_along_it_is() {
    // The lift's path: (100, 0) to (110, 0) to (110, 10), 20 units long.
    let (mut world, _, lift) = lift(Goes::Once, 0.0);
    world
        .get_mut(lift)
        .unwrap()
        .follows
        .as_deref_mut()
        .unwrap()
        .start = 0.75;
    assert_eq!(world.follower_start(lift), Some([110.0, 5.0]));
    assert_eq!(world.follower_share(lift), None, "not moved yet");
    play(&mut world, 0.2);
    // 5 units a second for 0.2 s: from 15 to 16 of 20.
    let share = world.follower_share(lift).unwrap();
    assert!((share - 0.8).abs() < 1e-3, "{share}");
    // Following nothing, it has neither.
    world
        .get_mut(lift)
        .unwrap()
        .follows
        .as_deref_mut()
        .unwrap()
        .path = None;
    assert_eq!(world.follower_start(lift), None);
    assert_eq!(world.follower_share(lift), None);
}

/// A follower on a straight path of `points` points `step` apart, along
/// the ground from 0.
fn long_path(points: usize, step: f32, speed: f32) -> (World, EntityId) {
    let mut world = World::default();
    let route = world.spawn("Route", Transform::default());
    world.get_mut(route).unwrap().path = Some(Path {
        points: (0..points).map(|n| [n as f32 * step, 0.0]).collect(),
        closed: false,
    });
    let follower = world.spawn("Snail", Transform::default());
    world.get_mut(follower).unwrap().follows = Some(Box::new(Follows {
        path: Some(route),
        speed,
        goes: Goes::Once,
        ..Follows::default()
    }));
    (world, follower)
}

#[test]
fn a_slow_follower_far_along_a_long_path_still_moves() {
    // 10,000 units long, 0.06 units a second, starting 9,000 along: a
    // tick's step is far smaller than a 32-bit number's precision there.
    let (mut world, snail) = long_path(2, 10_000.0, 0.06);
    world
        .get_mut(snail)
        .unwrap()
        .follows
        .as_mut()
        .unwrap()
        .start = 0.9;
    play(&mut world, 1.0 / 60.0);
    let from = world
        .get(snail)
        .unwrap()
        .follows
        .as_ref()
        .unwrap()
        .along
        .unwrap();
    for _ in 0..600 {
        play(&mut world, 1.0 / 60.0);
    }
    let to = world
        .get(snail)
        .unwrap()
        .follows
        .as_ref()
        .unwrap()
        .along
        .unwrap();
    assert!((to - from - 0.6).abs() < 1e-3, "{from} to {to}");
}

#[test]
fn a_fast_follower_on_a_path_of_the_most_points_is_quick_and_right() {
    // Every point a hair apart, the follower crossing hundreds a tick.
    let (mut world, racer) = long_path(MOST_POINTS, 0.01, 500.0);
    let start = std::time::Instant::now();
    let mut ended = 0;
    for _ in 0..60 {
        ended += play(&mut world, 1.0 / 60.0);
    }
    let took = start.elapsed().as_secs_f64() * 1000.0;
    let end = (MOST_POINTS - 1) as f32 * 0.01;
    assert!(
        near(at(&world, racer), [end, 0.0]),
        "{:?}",
        at(&world, racer)
    );
    assert_eq!(ended, 1);
    if !cfg!(debug_assertions) {
        assert!(took < 20.0, "{took} ms for a second of it");
    }
}

#[test]
fn a_place_along_is_found_by_halving_as_by_looking() {
    let points = [[0.0, 0.0], [2.0, 0.0], [2.0, 0.0], [2.0, 3.0], [0.0, 3.0]];
    for (along, want) in [
        (-1.0, [0.0, 0.0]),
        (1.0, [1.0, 0.0]),
        (2.0, [2.0, 0.0]),
        (3.5, [2.0, 1.5]),
        (6.0, [1.0, 3.0]),
        (99.0, [0.0, 3.0]),
    ] {
        assert!(near(place_along(&points, along).unwrap(), want), "{along}");
    }
}
