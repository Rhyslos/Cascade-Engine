//! The speed test: the engine's own work timed on this computer, a tick
//! at a time, so a speed change can be checked where it counts, on the
//! computer a game is made on (File › Speed test…). Its levels are the
//! transform study's (`transform_study.rs`), which times other ways
//! against the engine's on the same ones.

use crate::bridge::{Bridge, Names};
use crate::grid::{Area, around};
use crate::input::Frame;
use crate::world::{EntityId, Transform, World};
use std::hint::black_box;
use std::time::Instant;

/// What the speed test times, in order.
pub const CASES: [&str; 6] = [
    "1,000 units moving",
    "50 groups of 100",
    "100 chains",
    "A mixed level",
    "A Veer module on 1,000 units",
    "A view of 100,000 things, 1,000 moving",
];

/// Times case `n` of [`CASES`]: the middle tick of many, in milliseconds
/// (the middle one, so a hiccup of the computer's doesn't count), the
/// quickest of three runs.
pub fn time_case(n: usize) -> f64 {
    // Each run three times, the quickest kept: the computer doing
    // something else for a moment only ever makes a run slower.
    (0..3).map(|_| once(n)).fold(f64::INFINITY, f64::min)
}

fn once(n: usize) -> f64 {
    match n {
        0 => engine(level(1_000, 0, 0, 10_000)),
        1 => engine(level(0, 50, 0, 10_000)),
        2 => engine(level(0, 0, 100, 10_000)),
        3 => engine(level(1_000, 50, 100, 50_000)),
        4 => module_on_units(),
        _ => engine(level(1_000, 0, 0, 97_000)),
    }
}

/// The middle of `took`, in milliseconds.
fn middle(mut took: Vec<f64>) -> f64 {
    took.sort_by(f64::total_cmp);
    took.get(took.len() / 2).copied().unwrap_or(0.0)
}

/// 200 ticks of `level`, each moving what moves and asking what's in the
/// view, as the editor does every frame.
fn engine(level: Level) -> f64 {
    let Level { mut world, moving } = level;
    let tick = |world: &mut World, tick: u32| {
        let d = step(tick);
        for (id, how) in &moving {
            if let Some(local) = world.place_mut(*id) {
                match how {
                    Moves::Slides => local.position[0] += d,
                    Moves::Turns => local.rotation += d,
                }
            }
        }
        black_box(world.seen_in(VIEW, 1, box_of));
    };
    // A first tick builds what the engine keeps.
    tick(&mut world, 0);
    middle(
        (1..=200)
            .map(|n| {
                let start = Instant::now();
                tick(&mut world, n);
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect(),
    )
}

/// 60 ticks of a Veer module on each of 1,000 units, moving it.
fn module_on_units() -> f64 {
    let mut world = World::default();
    let ids: Vec<EntityId> = (0..1_000)
        .map(|n| {
            let id = world.spawn("Unit", Transform::at(spot(n)));
            if let Some(entity) = world.get_mut(id) {
                entity.tags.push("Unit".into());
            }
            id
        })
        .collect();
    let source =
        "module Unit {\n    update {\n        entity.position +: [1, 0] * delta;\n    }\n}\nend\n";
    let names = Names {
        tags: vec!["Unit".into()],
        ..Default::default()
    };
    let Ok(mut bridge) = Bridge::veer_with_tables(
        source,
        "units.vr",
        1,
        &[],
        Default::default(),
        &[],
        &names,
        &[],
        &[],
    ) else {
        return 0.0;
    };
    for id in &ids {
        bridge.put_on(*id, "Unit");
    }
    let frame = Frame::default();
    let _ = bridge.tick(&mut world, &frame, 0);
    middle(
        (1..=60)
            .map(|n| {
                let start = Instant::now();
                let _ = black_box(bridge.tick(&mut world, &frame, n).map(|said| said.len()));
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect(),
    )
}

/// Every entity's box about its place: a unit square.
pub(crate) const BOX: Area = [[-0.5, -0.5], [0.5, 0.5]];
/// The camera's view, in the middle of the level.
pub(crate) const VIEW: Area = [[480.0, 480.0], [520.0, 502.5]];

/// What moves in a level, and how.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Moves {
    /// Slides along a little.
    Slides,
    /// Turns a little.
    Turns,
}

/// A level for a case: the world, and what moves each tick.
pub(crate) struct Level {
    pub(crate) world: World,
    pub(crate) moving: Vec<(EntityId, Moves)>,
}

/// A number from `n` that looks random, 0 to 1.
fn scatter(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

/// A place in the 1,000 by 1,000 level, from `n`, gathered round the
/// middle so a view sees a few hundred things.
fn spot(n: u32) -> [f32; 2] {
    [
        440.0 + scatter(n) * 120.0 + (scatter(n + 7) - 0.5) * 900.0 * scatter(n + 3),
        440.0 + scatter(n + 1) * 120.0 + (scatter(n + 9) - 0.5) * 900.0 * scatter(n + 5),
    ]
}

/// Builds a level: `units` units (each with a gun and a health bar that
/// move with it), `groups` groups of 100 parts moving as one, `chains`
/// chains 8 long (the root slides, the 4th link turns), and `props`
/// things that never move.
pub(crate) fn level(units: u32, groups: u32, chains: u32, props: u32) -> Level {
    let mut world = World::default();
    let mut moving = Vec::new();
    let mut n = 0;
    for _ in 0..props {
        n += 1;
        world.spawn("Prop", Transform::at(spot(n)));
    }
    for _ in 0..units {
        n += 1;
        let unit = world.spawn("Unit", Transform::at(spot(n)));
        world.spawn_child(unit, "Gun", Transform::at([0.6, 0.2]));
        world.spawn_child(unit, "Health", Transform::at([0.0, 1.2]));
        moving.push((unit, Moves::Slides));
    }
    for _ in 0..groups {
        n += 1;
        let group = world.spawn("Ship", Transform::at(spot(n)));
        for part in 0..100 {
            let at = [
                (part % 10) as f32 * 0.8 - 4.0,
                (part / 10) as f32 * 0.8 - 4.0,
            ];
            world.spawn_child(group, "Part", Transform::at(at));
        }
        moving.push((group, Moves::Slides));
    }
    for _ in 0..chains {
        n += 1;
        let mut link = world.spawn("Arm", Transform::at(spot(n)));
        moving.push((link, Moves::Slides));
        for at in 1..8 {
            link = world.spawn_child(link, "Link", Transform::at([1.0, 0.0]));
            if at == 4 {
                moving.push((link, Moves::Turns));
            }
        }
    }
    Level { world, moving }
}

/// The step a mover takes on tick `tick`: there and back again, so a long
/// run stays in place.
pub(crate) fn step(tick: u32) -> f32 {
    if (tick / 30).is_multiple_of(2) {
        0.02
    } else {
        -0.02
    }
}

pub(crate) fn box_of(_: EntityId, _: &crate::world::Entity, placed: &Transform) -> Option<Area> {
    Some(around(placed, BOX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_veer_module_case_runs_its_code() {
        // A mistake in the case's code would time nothing and give 0.
        assert!(module_on_units() > 0.0);
    }

    #[test]
    #[ignore = "the whole speed test, run by hand"]
    fn every_case_times_something() {
        let start = Instant::now();
        for (n, name) in CASES.iter().enumerate() {
            let ms = time_case(n);
            println!("speed test | {name} | {ms:.4} ms");
            assert!(ms > 0.0, "{name}");
        }
        println!(
            "speed test | all of it | {:.1} s",
            start.elapsed().as_secs_f64()
        );
    }
}
