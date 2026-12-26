//! The scale check: how long the per-frame work takes at the sizes Cascade is
//! built towards (PLAN.md, "Where it's headed"). Run at each stage's end,
//! in release, and kept in docs/scale.md:
//! `cargo test --release -p app scale -- --ignored --nocapture --test-threads 1`.

use crate::level_sprites;
use game::history::History;
use game::tiles::TileMap;
use game::world::{Look, Transform, World};
use render::{PictureId, Sprite};
use std::hint::black_box;
use std::time::Instant;

/// The median of `runs` timings of `work`, in milliseconds.
pub(crate) fn time<T>(runs: usize, mut work: impl FnMut() -> T) -> f64 {
    let mut took: Vec<f64> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            black_box(work());
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    took.sort_by(f64::total_cmp);
    took[runs / 2]
}

/// A world of `units` slimes spread over a square, with a tile map of
/// `side` × `side` cells under them.
fn world(units: usize, side: i32) -> World {
    let mut world = World::default();
    for n in 0..units {
        let at = [(n % 40) as f32 * 2.0, (n / 40) as f32 * 2.0];
        let id = world.spawn(&format!("Slime {n}"), Transform::at(at));
        world.get_mut(id).unwrap().look = Some(Look::new("slime"));
    }
    if side > 0 {
        let ground = world.spawn("Ground", Transform::default());
        let mut map = TileMap::new("tiles", [16, 16]);
        for x in 0..side {
            for y in 0..side {
                map.set((x, y), Some("grass"));
            }
        }
        world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    }
    world
}

/// What the game's picture shows at 1× (320 by 180 pixels, 16 to a unit)
/// with the camera on `centre`.
fn view(centre: [f32; 2]) -> level_sprites::Seen {
    [
        [centre[0] - 10.0, centre[1] - 5.625],
        [centre[0] + 10.0, centre[1] + 5.625],
    ]
}

/// One frame's drawing work: the sprites built (a tile map's only in the
/// camera's view), then sorted as the renderer sorts them before
/// uploading.
fn frame(world: &mut World, seen: Option<level_sprites::Seen>) -> usize {
    let found = seen.map(|view| (view, in_view(world, view)));
    let mut sprites: Vec<Sprite> = level_sprites::sprites(
        world,
        false,
        1.0,
        16.0,
        found.as_ref().map(|(view, ids)| (*view, ids.as_slice())),
        [0.0, 0.0],
        PictureId::nth(0),
        |_, _| Some((PictureId::nth(0), None)),
        |_| None,
        |_| None,
        |_| None,
    )
    .into_iter()
    .map(|(_, s)| s)
    .collect();
    sprites.sort_by(|a, b| a.order(b));
    sprites.len()
}

/// The entities within `view`, found through the world's grid of what's
/// where, every picture 16 pixels square.
fn in_view(world: &mut World, view: level_sprites::Seen) -> Vec<game::world::EntityId> {
    world.seen_in(level_sprites::looked_for(view), 0, |_, entity, placed| {
        level_sprites::area_of(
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

fn report(case: &str, ms: f64) {
    println!("scale | {case} | {ms:.2} ms");
}

/// Reports `case` and fails if it took longer than its `budget`, in
/// milliseconds: the scale study's cases (2026-12-10) each have one, a
/// margin over what they measured, lowered as fixes land, so a slower
/// change is caught at a stage's end.
pub(crate) fn within(case: &str, ms: f64, budget: f64) {
    println!("scale | {case} | {ms:.2} ms (budget {budget} ms)");
    assert!(
        ms <= budget,
        "{case}: {ms:.2} ms, over its budget of {budget} ms"
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_drawing_1000_units() {
    let mut world = world(1_000, 0);
    report(
        "drawing 1,000 units, a frame",
        time(30, || {
            black_box(frame(&mut world, Some(view([40.0, 25.0]))))
        }),
    );
}

/// A world of `units` slimes in rows of 400, two units apart: 100,000
/// cover 800 by 500 units.
fn wide_world(units: usize) -> World {
    let mut world = World::default();
    for n in 0..units {
        let at = [(n % 400) as f32 * 2.0, (n / 400) as f32 * 2.0];
        let id = world.spawn(&format!("Slime {n}"), Transform::at(at));
        world.get_mut(id).unwrap().look = Some(Look::new("slime"));
    }
    world
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_drawing_a_view_of_a_big_world() {
    let mut world = wide_world(100_000);
    let seen = Some(view([400.0, 250.0]));
    report(
        "drawing a view of 100,000 units, a frame, through the grid",
        time(30, || black_box(frame(&mut world, seen))),
    );
    report(
        "the same, every unit (as before the grid)",
        time(10, || black_box(frame(&mut world, None))),
    );
    // 1,000 of them moving each frame, wherever they are: only those are
    // placed in the grid again.
    let movers: Vec<_> = world.iter().map(|(id, _)| id).step_by(100).collect();
    let mut tick = 0;
    report(
        "1,000 of the 100,000 moving, the grid kept current and the view drawn, a frame",
        time(30, || {
            tick += 1;
            for id in &movers {
                let (_, place) = world.parts_mut(*id).unwrap();
                place.position[0] += if tick % 2 == 0 { 0.5 } else { -0.5 };
            }
            black_box(frame(&mut world, seen))
        }),
    );
    let mut first = wide_world(100_000);
    report(
        "making the grid of 100,000 units (once, after opening a level or Stop)",
        time(1, || black_box(in_view(&mut first, view([0.0, 0.0])).len())),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_colliders_under_1000_moving_units() {
    use game::colliders::{Collider, NEW_BOX, Shape};
    // 1,000 units with box colliders over a 1,000 × 1,000 tile map with
    // its own collider, among 100,000 other units: each unit moves, then
    // asks what blocks just under its feet, every tick.
    let mut world = wide_world(100_000);
    let units: Vec<_> = world.iter().map(|(id, _)| id).step_by(100).collect();
    for id in &units {
        world.get_mut(*id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    }
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in 0..1_000 {
        for y in 0..1_000 {
            map.set((x, y), Some("grass"));
        }
    }
    let entity = world.get_mut(ground).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    let mut tick = 0;
    report(
        "1,000 units moving and each asking what blocks under its feet, among 100,000 and a million-cell map, a tick",
        time(30, || {
            tick += 1;
            let mut found = 0;
            for id in &units {
                let (_, place) = world.parts_mut(*id).unwrap();
                place.position[0] += if tick % 2 == 0 { 0.5 } else { -0.5 };
                let [x, y] = place.position;
                found += world
                    .blocks_in([[x - 0.5, y - 0.1], [x + 0.5, y]], 16.0)
                    .len();
            }
            found
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_game_code_asking_what_blocks_under_1000_units() {
    use game::colliders::{Collider, NEW_BOX};
    // Each of 1,000 units asks through the bridge what blocks just under
    // its feet, every tick, among the others' box colliders.
    let source = "
        function tick()
            local solid = 0
            for _, id in engine.entities() do
                local x, y = engine.position(id)
                if engine.collider_at(x, y + 0.01) ~= nil then solid += 1 end
            end
        end
    ";
    let mut world = world(1_000, 0);
    let ids: Vec<_> = world.iter().map(|(id, _)| id).collect();
    for id in ids {
        world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    }
    let mut bridge = game::bridge::Bridge::new(source, "scale", 1).unwrap();
    let mut tick = 0;
    report(
        "game code asking what blocks under 1,000 units, a tick",
        time(60, || {
            tick += 1;
            bridge
                .tick(&mut world, &game::input::Frame::default(), tick)
                .unwrap()
                .len()
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_game_code_moving_1000_units() {
    // Each unit read and moved through the bridge, every tick: what
    // game code steering 1,000 units costs before it thinks at all.
    let source = "
        function tick()
            local t = engine.time()
            for _, id in engine.entities() do
                local x, y = engine.position(id)
                engine.set_position(id, x + math.sin(t) * 0.01, y + engine.random() * 0.01)
            end
        end
    ";
    let mut world = world(1_000, 0);
    let mut bridge = game::bridge::Bridge::new(source, "scale", 1).unwrap();
    let mut tick = 0;
    report(
        "game code moving 1,000 units, a tick",
        time(60, || {
            tick += 1;
            bridge
                .tick(&mut world, &game::input::Frame::default(), tick)
                .unwrap()
                .len()
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_cas_modules_moving_1000_units() {
    // The way games are written: a Cas module on each of 1,000 units,
    // reading the input and moving and turning its entity every tick.
    let source = "
import Input, Action from \"game\";

module Unit {
    update {
        Vector2 move: Input.axis(Action.Move);
        entity.position +: ([1, 0] + move) * delta;
        entity.turn +: 1;
    }
}
end
";
    let mut world = world(1_000, 0);
    let ids: Vec<_> = world.iter().map(|(id, _)| id).collect();
    let actions = vec!["Move".to_string()];
    let mut bridge = game::bridge::Bridge::cas(source, "units.cas", 1, &actions).unwrap();
    for id in ids {
        bridge.put_on(id, "Unit");
    }
    let mut tick = 0;
    report(
        "Cas modules moving 1,000 units, a tick",
        time(60, || {
            tick += 1;
            bridge
                .tick(&mut world, &game::input::Frame::default(), tick)
                .unwrap()
                .len()
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_drawing_a_big_tile_map() {
    let mut big = world(0, 300);
    report(
        "drawing a 300 × 300 tile map (90,000 cells), a frame, its chunks in view",
        time(30, || {
            black_box(frame(&mut big, Some(view([150.0, 150.0]))))
        }),
    );
    report(
        "the same, every cell (as before view culling)",
        time(10, || black_box(frame(&mut big, None))),
    );
    let mut huge = world(0, 1_000);
    report(
        "drawing a 1,000 × 1,000 tile map (a million cells), a frame, its chunks in view",
        time(30, || {
            black_box(frame(&mut huge, Some(view([500.0, 500.0]))))
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_tile_map_of_assets() {
    // A 300 × 300 map covered in 3 × 3-cell houses (10,000 of them), as a
    // map painting with a sprite sheet fills them in.
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    let mut tiles = Vec::new();
    for j in 0..3 {
        for i in 0..3 {
            let name = if [i, j] == [0, 0] {
                "House".to_string()
            } else {
                game::tiles::asset_cell_name("House", [i, j])
            };
            tiles.push(game::tiles::Tile {
                plays: game::tiles::Plays::Loop,
                random_start: false,
                folder: String::new(),
                pivot: None,
                one_way: false,
                others: Vec::new(),
                kept_off: false,
                stops_light: false,
                round: None,
                labels: Vec::new(),
                name,
                picture: "tiles".into(),
                at: [0, 0],
                part: Some([0, 0, 48, 48]),
                asset: Some(game::tiles::AssetPart {
                    name: "House".into(),
                    at: [i, j],
                    span: [3, 3],
                }),
                solid: true,
                material: String::new(),
                strength: 0.0,
                tag: String::new(),
                joins: String::new(),
                sides: 0,
                frames: Vec::new(),
                speed: game::tiles::FRAME_SPEED,
                random: Vec::new(),
                weight: 1,
                stands: 0,
                outline: Vec::new(),
            });
        }
    }
    map.tiles = std::sync::Arc::new(tiles);
    let started = std::time::Instant::now();
    for y in (0..300).step_by(3) {
        for x in (0..300).step_by(3) {
            map.paint((x, y), Some("House"));
        }
    }
    report(
        "painting 10,000 houses of 3 × 3 cells on a 300 × 300 map",
        started.elapsed().as_secs_f64() * 1000.0,
    );
    world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    report(
        "drawing it, a frame, its chunks in view",
        time(30, || {
            black_box(frame(&mut world, Some(view([150.0, 150.0]))))
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_an_undo_step_in_a_big_world() {
    let mut world = world(10_000, 0);
    let mut history = History::new(&world);
    let first = world.iter().next().unwrap().0;
    report(
        "an undo step in a world of 10,000 entities (the whole world compared)",
        time(30, || {
            world.parts_mut(first).unwrap().1.position[0] += 1.0;
            history.commit(&world, "Move");
        }),
    );
    report(
        "the same step, naming what changed",
        time(30, || {
            world.parts_mut(first).unwrap().1.position[0] += 1.0;
            history.commit_slots(&world, "Move", &[first.slot()]);
        }),
    );
    report(
        "copying the world, as Play does",
        time(30, || black_box(world.clone())),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_effects_in_a_big_level() {
    let mut world = wide_world(100_000);
    let mut particles = crate::editor::particles::Particles::default();
    within(
        "looking for effects among 100,000 entities, a tick",
        time(30, || {
            particles
                .step(&mut world, 16.0, Vec::new(), 1.0 / 60.0)
                .len()
        }),
        0.1,
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_saving_and_opening_a_big_level() {
    let world = world(10_000, 300);
    let mut text = String::new();
    report(
        "saving a level of 10,000 entities and 90,000 tiles",
        time(5, || text = black_box(game::level::write(&world))),
    );
    report(
        "the same, sure to open again, as the editor and a saved game write it",
        time(5, || {
            black_box(game::level::write_with_built_in(&world, None).unwrap()).len()
        }),
    );
    report(
        "opening it",
        time(5, || black_box(game::level::read(&text).unwrap())),
    );
}

// --- The scale study (2026-12-10): where the time goes at big sizes ---

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_study_storage() {
    // How entities are kept: one record each, with room for every part.
    println!(
        "scale | an entity's record | {} bytes",
        std::mem::size_of::<game::world::Entity>()
    );
    let world = wide_world(100_000);
    within(
        "walking 100,000 entities, reading each one's place",
        time(30, || {
            world
                .iter_placed()
                .map(|(_, p, _)| p.position[0])
                .sum::<f32>()
        }),
        1.5,
    );
    let packed: Vec<[f32; 2]> = world.iter_placed().map(|(_, p, _)| p.position).collect();
    within(
        "the same places kept in one packed list, walked",
        time(30, || black_box(&packed).iter().map(|p| p[0]).sum::<f32>()),
        0.2,
    );
    within(
        "walking 100,000 entities to find the 100 projectiles (none here: the whole walk)",
        time(30, || {
            world.iter().filter(|(_, e)| e.projectile.is_some()).count()
        }),
        1.5,
    );
}

/// `world` with `n` projectiles flying right from x = -50, a row each.
fn add_bullets(world: &mut World, n: usize) {
    for k in 0..n {
        let id = world.spawn("Bullet", Transform::at([-50.0, k as f32 * 0.1 - 2_000.0]));
        world.get_mut(id).unwrap().projectile = Some(Box::new(game::projectiles::Projectile {
            speed: 30.0,
            range: 0.0,
            ..Default::default()
        }));
    }
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_study_bullets() {
    let mut alone = World::default();
    add_bullets(&mut alone, 500);
    within(
        "500 bullets flying in an empty level, a tick",
        time(30, || {
            black_box(game::projectiles::fly(&mut alone, 1.0 / 60.0, 16.0).len())
        }),
        0.2,
    );
    let mut crowded = wide_world(100_000);
    add_bullets(&mut crowded, 500);
    within(
        "500 bullets flying among 100,000 other entities, a tick",
        time(30, || {
            black_box(game::projectiles::fly(&mut crowded, 1.0 / 60.0, 16.0).len())
        }),
        0.3,
    );
    // Making and removing: a bullet file of an entity with a look, a
    // projectile and one child (its trail), copied 20 times a tick and the
    // 20 oldest taken away, in a level of 10,000.
    let mut file = World::default();
    let top = file.spawn("Bullet", Transform::default());
    file.get_mut(top).unwrap().look = Some(Look::new("bullet"));
    file.get_mut(top).unwrap().projectile = Some(Default::default());
    let trail = file.spawn("Trail", Transform::default());
    file.set_parent(trail, Some(top)).unwrap();
    let mut level = world(10_000, 0);
    let mut alive = std::collections::VecDeque::new();
    within(
        "making 20 bullets (with a child each) and removing the 20 oldest, a tick, in 10,000",
        time(60, || {
            for _ in 0..20 {
                let onto = level.spawn("Bullet", Transform::default());
                level.graft(&file, top, onto);
                alive.push_back(onto);
            }
            while alive.len() > 200 {
                level.despawn(alive.pop_front().unwrap());
            }
        }),
        0.1,
    );
}

/// A bridge running `source`, with `module` on each of `ids` (none for a
/// single module), its tags known.
fn bridge_on(
    source: &str,
    module: Option<&str>,
    ids: &[game::world::EntityId],
) -> game::bridge::Bridge {
    let names = game::bridge::Names {
        tags: vec!["Unit".into()],
        ..Default::default()
    };
    let mut bridge = game::bridge::Bridge::cas_with_tables(
        source,
        "units.cas",
        1,
        &[],
        Default::default(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    if let Some(module) = module {
        for id in ids {
            bridge.put_on(*id, module);
        }
    }
    bridge
}

fn ticks(bridge: &mut game::bridge::Bridge, world: &mut World, runs: usize) -> f64 {
    let mut tick = 0;
    time(runs, || {
        tick += 1;
        bridge
            .tick(world, &game::input::Frame::default(), tick)
            .unwrap()
            .len()
    })
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_study_game_code() {
    let mut units = world(1_000, 0);
    let ids: Vec<_> = units.iter().map(|(id, _)| id).collect();
    for id in &ids {
        units.get_mut(*id).unwrap().tags.push("Unit".into());
    }
    // One module on each unit, moving it every tick.
    let each = "
module Unit {
    update {
        entity.position +: [1, 0] * delta;
    }
}
end
";
    let mut bridge = bridge_on(each, Some("Unit"), &ids);
    within(
        "a module on each of 1,000 units moving it, a tick",
        ticks(&mut bridge, &mut units, 60),
        3.0,
    );
    // One module for the whole group, moving every unit.
    let group = "
import Entity, Tag, World from \"game\";

export single module Units {
    update {
        loop (Entity u in World.tagged(Tag.Unit)) {
            u.position +: [1, 0] * delta;
        }
    }
}
end
";
    let mut bridge = bridge_on(group, None, &ids);
    within(
        "one module moving all 1,000 units, a tick",
        ticks(&mut bridge, &mut units, 60),
        2.5,
    );
    // Modules that only listen (no update), as a bullet that only hears Hit.
    let listening = "
module Unit {
    link entity.HitWall: bumped;
    method bumped() { }
}
end
";
    let mut bridge = bridge_on(listening, Some("Unit"), &ids);
    within(
        "a module on each of 1,000 units that only listens, a tick",
        ticks(&mut bridge, &mut units, 60),
        0.1,
    );
    // What a tick costs with nothing to run, in a big level: the engine's
    // own steps (clips' events, projectiles, zones) look at every entity.
    let mut big = wide_world(100_000);
    let mut bridge = bridge_on("module Idle { }\nend\n", None, &[]);
    within(
        "a tick with no game code running, in a level of 100,000 entities",
        ticks(&mut bridge, &mut big, 30),
        0.3,
    );
    let mut small = world(1_000, 0);
    within(
        "the same in a level of 1,000",
        ticks(&mut bridge, &mut small, 60),
        0.1,
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_study_where_game_code_time_goes() {
    let mut units = world(1_000, 0);
    let ids: Vec<_> = units.iter().map(|(id, _)| id).collect();
    for id in &ids {
        units.get_mut(*id).unwrap().tags.push("Unit".into());
    }
    let cases = [
        (
            "Cas arithmetic alone, 1,000 times round a loop, a tick",
            "export single module Sums {\n    update {\n        float total: 0;\n        loop (int i in 1..1000) { total +: i * delta; }\n    }\n}\nend\n",
            0.3,
        ),
        (
            "finding the 1,000 tagged units, a tick",
            "import Entity, Tag, World from \"game\";\n\nexport single module Units {\n    update {\n        int n: 0;\n        loop (Entity u in World.tagged(Tag.Unit)) { n +: 1; }\n    }\n}\nend\n",
            1.0,
        ),
        (
            "reading each one's place, a tick",
            "import Entity, Tag, World from \"game\";\n\nexport single module Units {\n    update {\n        float x: 0;\n        loop (Entity u in World.tagged(Tag.Unit)) { x +: u.position.x; }\n    }\n}\nend\n",
            1.5,
        ),
        (
            "reading and setting each one's place, a tick",
            "import Entity, Tag, World from \"game\";\n\nexport single module Units {\n    update {\n        loop (Entity u in World.tagged(Tag.Unit)) { u.position +: [1, 0] * delta; }\n    }\n}\nend\n",
            2.5,
        ),
    ];
    for (case, source, budget) in cases {
        let mut bridge = bridge_on(source, None, &ids);
        within(case, ticks(&mut bridge, &mut units, 60), budget);
    }
    // The same 1,000 tagged units found in a level of 100,000: the tag's
    // own list is asked, not the whole level.
    let mut big = wide_world(100_000);
    let tagged: Vec<_> = big.iter().map(|(id, _)| id).step_by(100).collect();
    for id in &tagged {
        big.get_mut(*id).unwrap().tags.push("Unit".into());
    }
    let mut bridge = bridge_on(cases[1].1, None, &tagged);
    within(
        "finding 1,000 tagged units in a level of 100,000, a tick",
        ticks(&mut bridge, &mut big, 30),
        1.0,
    );
    // 100 of them each asking for the nearest unit: only the tagged ones
    // are looked at.
    let asking = "import Entity, Tag, World from \"game\";\n\nexport single module Units {\n    update {\n        int n: 0;\n        loop (Entity u in World.tagged(Tag.Unit)) {\n            n +: 1;\n            is n <= 100? then { Entity near: World.nearest(u.position, Tag.Unit); }\n        }\n    }\n}\nend\n";
    let mut bridge = bridge_on(asking, None, &tagged);
    within(
        "100 units each asking for the nearest of 1,000 tagged, in a level of 100,000, a tick",
        ticks(&mut bridge, &mut big, 10),
        5.0,
    );
}

/// A soldier's skeleton: a body, a head, two legs, a gun and two arms of
/// two bones each, the forearms reaching for the gun, and a walk clip of
/// four poses.
fn soldier_skeleton() -> game::skeletons::Skeleton {
    use game::skeletons::{Bend, Bone, BoneClip, Pose, Reach, Skeleton};
    let bone = |name: &str, parent: Option<&str>, turn: f32| Bone {
        parent: parent.map(str::to_string),
        turn,
        length: 6.0,
        picture: "part".to_string(),
        ..Bone::new(name, None)
    };
    let mut bones = vec![
        bone("Body", None, 90.0),
        bone("Head", Some("Body"), 0.0),
        bone("LegA", Some("Body"), 180.0),
        bone("LegB", Some("Body"), 170.0),
        Bone {
            length: 12.0,
            joint: [4.0, -6.0],
            ..bone("Gun", Some("Body"), -90.0)
        },
    ];
    for side in ["A", "B"] {
        bones.push(bone(&format!("Upper{side}"), Some("Body"), -120.0));
        bones.push(Bone {
            reach: Some(Reach {
                bone: "Gun".to_string(),
                grip: [if side == "A" { 2.0 } else { 8.0 }, 0.0],
                bend: Bend::Down,
            }),
            ..bone(&format!("Fore{side}"), Some(&format!("Upper{side}")), 0.0)
        });
    }
    let mut walk = BoneClip::new("Walk");
    for (n, swing) in [-25.0, 0.0, 25.0, 0.0].into_iter().enumerate() {
        walk.key(Pose {
            at: n as f32 * 0.25,
            turns: [
                ("LegA".to_string(), 180.0 + swing),
                ("LegB".to_string(), 180.0 - swing),
            ]
            .into(),
        });
    }
    Skeleton {
        bones,
        clips: vec![walk],
    }
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_posing_1000_skeletons() {
    let skeleton = soldier_skeleton();
    let on = game::skeletons::OnEntity {
        file: "soldier".to_string(),
        clip: Some("Walk".to_string()),
        turns: [("Gun".to_string(), -60.0)].into(),
        ..Default::default()
    };
    let placed = Transform::default();
    let mut tick = 0.0;
    report(
        "posing 1,000 walking soldiers (9 bones, two arms reaching), a frame",
        time(30, || {
            tick += 1.0 / 60.0;
            let mut sprites = 0;
            for _ in 0..1_000 {
                sprites += level_sprites::skeleton_sprites(
                    &skeleton,
                    &on,
                    &placed,
                    16.0,
                    tick,
                    |_, _| Some((PictureId::nth(0), None)),
                    |_| Some([8, 8]),
                )
                .len();
            }
            sprites
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_10000_particles() {
    use game::effects::{Burst, Effect, Start};
    let mut effect = Effect::default();
    effect.emitters[0].burst = Burst {
        count: 200,
        every: Some(0.1),
    };
    effect.emitters[0].particle = Start {
        lifetime: [1.0, 1.0],
        ..Start::default()
    };
    let mut particles = crate::editor::particles_for_scale(effect);
    let mut world = World::default();
    for n in 0..5 {
        let id = world.spawn(&format!("Torch {n}"), Transform::at([n as f32 * 4.0, 0.0]));
        world.get_mut(id).unwrap().effect = Some("torch".to_string());
    }
    // Played for two seconds: each torch keeps about 2,000 alive.
    for _ in 0..120 {
        particles.step(&mut world, 16.0, Vec::new(), 1.0 / 60.0);
    }
    let alive = particles
        .sprites(&world, 16.0, PictureId::nth(0), PictureId::nth(1), |_| None)
        .len();
    assert!(alive > 9_000, "only {alive} particles");
    report(
        "10,000 particles stepped and drawn, a tick",
        time(30, || {
            particles.step(&mut world, 16.0, Vec::new(), 1.0 / 60.0);
            particles
                .sprites(&world, 16.0, PictureId::nth(0), PictureId::nth(1), |_| None)
                .len()
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_2000_particles_landing_with_trails() {
    let mut effect = game::effects::Effect::default();
    let emitter = &mut effect.emitters[0];
    emitter.burst.count = 40;
    emitter.burst.every = Some(0.1);
    emitter.particle.lifetime = [1.0, 1.0];
    emitter.particle.speed = [60.0, 160.0];
    emitter.particle.spread = 360.0;
    emitter.gravity.pull = -400.0;
    emitter.trail.lasts = 0.2;
    let mut plain = effect.clone();
    effect.emitters[0].hits.on = true;
    plain.emitters[0].trail.lasts = 0.0;
    for (what, effect, most) in [
        ("2,000 particles falling, a tick", plain, 0.6),
        (
            "2,000 particles landing among 10,000 colliders with trails, a tick",
            effect,
            3.0,
        ),
    ] {
        let mut particles = crate::editor::particles_for_scale(effect);
        let mut world = World::default();
        for n in 0..10_000 {
            let at = [(n % 200) as f32 - 100.0, -((n / 200) as f32)];
            let id = world.spawn("Ground", Transform::at(at));
            world.get_mut(id).unwrap().collider = Some(game::colliders::Collider::solid(
                game::colliders::Shape::Box {
                    size: [1.0, 1.0],
                    offset: [0.0, 0.0],
                },
            ));
        }
        for n in 0..5 {
            let id = world.spawn(&format!("Torch {n}"), Transform::at([n as f32 * 4.0, 1.0]));
            world.get_mut(id).unwrap().effect = Some("torch".to_string());
        }
        for _ in 0..120 {
            particles.step(&mut world, 16.0, Vec::new(), 1.0 / 60.0);
        }
        within(
            what,
            time(30, || {
                particles.step(&mut world, 16.0, Vec::new(), 1.0 / 60.0);
                particles
                    .sprites(&world, 16.0, PictureId::nth(0), PictureId::nth(1), |_| None)
                    .len()
            }),
            most,
        );
    }
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_100_trails_in_a_big_level() {
    use game::trails::Trail;
    let mut world = wide_world(100_000);
    let ids: Vec<_> = world.iter().map(|(id, _)| id).take(1_000).collect();
    for (n, id) in ids.iter().step_by(10).enumerate() {
        let trail = match n % 2 {
            0 => Trail::copies(),
            _ => Trail::ribbon([[0.0, 0.0], [0.0, 1.0]]),
        };
        world.get_mut(*id).unwrap().trail = Some(Box::new(Trail { on: true, ..trail }));
    }
    let mut trails = crate::editor::trails::Trails::default();
    let mut now = 0.0;
    within(
        "100 trails noted and drawn, 1,000 sprites in view, a frame",
        time(60, || {
            now += 1.0 / 60.0;
            for id in ids.iter().step_by(10) {
                let at = world.world_transform(*id).unwrap().position;
                world.place_mut(*id).unwrap().position = [at[0] + 0.2, at[1]];
            }
            let shown: Vec<_> = ids
                .iter()
                .map(|id| (*id, render::Sprite::new(PictureId::nth(0), [0.0, 0.0])))
                .collect();
            trails.note(&world, now, &shown, |_| false);
            trails.sprites(&world, PictureId::nth(0)).len()
        }),
        1.0,
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_boxing_1000_aiming_skeletons() {
    let skeleton = soldier_skeleton();
    let on = game::skeletons::OnEntity {
        file: "soldier".to_string(),
        clip: Some("Walk".to_string()),
        turns: [("Gun".to_string(), -60.0)].into(),
        ..Default::default()
    };
    let placed = Transform::default();
    report(
        "the boxes of 1,000 walking soldiers whose code aims each tick, a tick",
        time(30, || {
            (0..1_000)
                .filter_map(|_| {
                    level_sprites::skeleton_area(&skeleton, &on, &placed, 16.0, |_| {
                        Some([8.0, 8.0])
                    })
                })
                .count()
        }),
    );
}

/// Alpha 1's Milestone 2: ground for its cases, a solid tile map 2,000
/// cells across with its top at 0.
fn milestone_2_ground(world: &mut World) {
    use game::colliders::{Collider, Shape};
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in -1_000..1_000 {
        map.set((x, -1), Some("grass"));
    }
    let entity = world.get_mut(ground).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_path_followers() {
    use game::paths::{Follows, Goes, Path};
    let mut world = World::default();
    for n in 0..1_000 {
        let at = [(n % 40) as f32 * 10.0, (n / 40) as f32 * 10.0];
        let route = world.spawn(&format!("Route {n}"), Transform::at(at));
        world.get_mut(route).unwrap().path = Some(Path {
            points: (0..8)
                .map(|p| {
                    let a = p as f32 * std::f32::consts::TAU / 8.0;
                    [a.cos() * 4.0, a.sin() * 4.0]
                })
                .collect(),
            closed: true,
        });
        let lift = world.spawn(&format!("Lift {n}"), Transform::default());
        world.get_mut(lift).unwrap().follows = Some(Box::new(Follows {
            path: Some(route),
            speed: 3.0,
            goes: if n % 2 == 0 {
                Goes::Round
            } else {
                Goes::BackAndForth
            },
            wait: 0.2,
            ..Follows::default()
        }));
    }
    world.travel(1.0 / 60.0);
    within(
        "1,000 platforms following paths, a tick",
        time(60, || world.travel(1.0 / 60.0).0.len()),
        1.5,
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_ready_made_characters() {
    use game::character::Character;
    use game::colliders::{Collider, NEW_BOX};
    use game::input::{Actions, Devices};
    let mut world = World::default();
    milestone_2_ground(&mut world);
    for n in 0..1_000 {
        let id = world.spawn(
            &format!("Hero {n}"),
            Transform::at([n as f32 * 1.5 - 750.0, 0.0]),
        );
        let entity = world.get_mut(id).unwrap();
        entity.collider = Some(Collider::solid(NEW_BOX));
        entity.character = Some(Box::new(Character::default()));
    }
    let actions = Actions::default();
    let mut devices = Devices::default();
    let mut tick = 0;
    let mut play = |world: &mut World| {
        tick += 1;
        // Running right, jumping every half second.
        devices.set("D", true);
        devices.set("Space", tick % 30 < 10);
        let frame = devices.sample(&actions);
        world.run_characters(&frame, 1.0 / 60.0, 16.0, 0.0).0.len()
    };
    for _ in 0..30 {
        play(&mut world);
    }
    within(
        "1,000 ready-made characters running and jumping, a tick",
        time(60, || play(&mut world)),
        2.0,
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_camera_among_1000_areas() {
    use game::cameras::{Camera, CameraArea};
    let mut world = World::default();
    for n in 0..1_000 {
        let room = world.spawn(&format!("Room {n}"), Transform::at([n as f32 * 20.0, 0.0]));
        world.get_mut(room).unwrap().camera_area = Some(CameraArea {
            size: [20.0, 12.0],
            ..CameraArea::default()
        });
    }
    let hero = world.spawn("Hero", Transform::at([0.0, 0.0]));
    let camera = world.spawn("Camera", Transform::default());
    world.get_mut(camera).unwrap().camera = Some(Box::new(Camera {
        follows: Some(hero),
        areas: true,
        ..Camera::default()
    }));
    // The hero runs across a room every 20 ticks, so the camera keeps
    // finding the next.
    let mut x = 0.0;
    within(
        "a camera following a runner through 1,000 camera areas, a tick",
        time(200, || {
            x += 1.0;
            world.parts_mut(hero).unwrap().1.position = [x, 0.0];
            world.follow_cameras(1.0 / 60.0, [20.0, 11.25], 16.0).len()
        }),
        0.5,
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_500_swordsmen_swinging_at_1000_targets() {
    use game::clips::Playing;
    use game::clips::{Clip, Clips, Hitbox};
    use game::colliders::{Collider, NEW_BOX};
    let mut clips = Clips::new("hero");
    let mut slash = Clip::new("Slash", (1..=4).map(|n| format!("s{n}")).collect());
    slash.fps = 10.0;
    slash.hitboxes.push(Hitbox {
        name: "Blade".to_string(),
        size: [2.0, 1.0],
        offset: [1.5, 0.5],
        frames: vec![2, 3],
        layers: 1,
    });
    clips.clips.push(slash);
    let clips = std::collections::BTreeMap::from([("hero".to_string(), clips)]);
    let mut world = World::default();
    for n in 0..500 {
        let at = [(n % 25) as f32 * 4.0, (n / 25) as f32 * 3.0];
        let id = world.spawn(&format!("Swordsman {n}"), Transform::at(at));
        world.get_mut(id).unwrap().look = Some(Look {
            clips: Some(Playing::new("hero", "Slash")),
            ..Look::new("")
        });
    }
    for n in 0..1_000 {
        let at = [(n % 50) as f32 * 2.0 + 1.5, (n / 50) as f32 * 3.0];
        let id = world.spawn(&format!("Goblin {n}"), Transform::at(at));
        world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    }
    let on = world.hitboxes_on(&clips, 0.15);
    assert_eq!(on.len(), 500);
    assert!(world.strikes(&on, 16.0).len() >= 500);
    within(
        "500 swordsmen's hitboxes on and what they strike among 1,000 goblins, a tick",
        time(60, || {
            let on = world.hitboxes_on(&clips, 0.15);
            world.strikes(&on, 16.0).len()
        }),
        2.0,
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_chain_4000_deep_moving() {
    // A chain of 4,000 seen things, each a step from the one above it (a
    // long rope or a tail), its top moved every tick and the view asked.
    let mut world = World::default();
    let top = world.spawn("Link", Transform::default());
    world.get_mut(top).unwrap().look = Some(Look::new("slime"));
    let mut last = top;
    for _ in 0..4_000 {
        last = world.spawn_child(last, "Link", Transform::at([1.0, 0.0]));
        world.get_mut(last).unwrap().look = Some(Look::new("slime"));
    }
    let mut first = in_view(&mut world, view([0.0, 0.0])).len();
    let mut tick = 0;
    within(
        "a chain 4,000 deep, its top moved and the view drawn, a tick",
        time(30, || {
            tick += 1;
            world.place_mut(top).unwrap().position[1] = if tick % 2 == 0 { 0.5 } else { 0.0 };
            first += in_view(&mut world, view([0.0, 0.0])).len();
            first
        }),
        2.0,
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_colliders_crowded_under_one_parent() {
    use game::colliders::{Collider, NEW_BOX};
    // 2,000 box colliders crowded into 5 by 5 units under one parent (a
    // pile of crates made as one thing), and 1,000 small questions of what
    // blocks among them, a tick.
    let mut world = World::default();
    let parent = world.spawn("Pile", Transform::default());
    for n in 0..2_000 {
        let at = [(n % 50) as f32 * 0.1, (n / 50) as f32 * 0.125];
        let id = world.spawn_child(parent, "Crate", Transform::at(at));
        world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    }
    within(
        "1,000 questions of what blocks among 2,000 colliders under one parent, a tick",
        time(30, || {
            let mut found = 0;
            for n in 0..1_000 {
                let x = (n % 40) as f32 * 0.125;
                let y = (n / 40) as f32 * 0.2;
                found += world.blocks_in([[x, y], [x + 0.1, y + 0.1]], 16.0).len();
            }
            found
        }),
        5.0,
    );
}

/// A conversation of `nodes` nodes: a long chain of lines, every tenth a
/// choice of three back into it, with conditions and effects.
fn big_conversation(nodes: usize) -> game::conversations::Conversation {
    use game::conversations::{Choosing, Conversation, Kind, Node};
    let id = |n: usize| format!("n{n}");
    let nodes = (0..nodes)
        .map(|n| Node {
            id: id(n),
            x: 0.0,
            y: 0.0,
            effects: vec!["Story.seen +: 1;".to_string()],
            kind: if n % 10 == 9 {
                Kind::Choice {
                    options: (0..3)
                        .map(|o| Choosing {
                            text: format!("Option {o}"),
                            condition: "Story.seen > 2".to_string(),
                            locked: o == 2,
                            effects: Vec::new(),
                            to: id((n + 1 + o * 7) % nodes),
                        })
                        .collect(),
                }
            } else {
                Kind::Line {
                    speaker: "Mira".to_string(),
                    text: "A line of words, as long as most are in a conversation.".to_string(),
                    next: id(n + 1),
                }
            },
        })
        .collect();
    Conversation {
        start: id(0),
        holds_game: true,
        nodes,
    }
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_conversation_of_10000_nodes() {
    let conversation = big_conversation(10_000);
    let text = game::conversations::write(&conversation);
    within(
        "reading a conversation of 10,000 nodes",
        time(5, || game::conversations::read(&text).unwrap().nodes.len()),
        150.0,
    );
    let speakers = vec!["Mira".to_string()];
    within(
        "its problems, as Problems and its page find them",
        time(5, || {
            crate::editor::conversation_page_problems(&conversation, &speakers).len()
        }),
        20.0,
    );
    within(
        "its graph's nodes, as its page makes them each frame",
        time(5, || {
            crate::editor::conversation_page_nodes(&conversation, &speakers).len()
        }),
        40.0,
    );
    within(
        "its game code, as the check writes it",
        time(5, || {
            game::conversations::cas_code(&[("Big".to_string(), conversation.clone())])
                .0
                .len()
        }),
        40.0,
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_the_dialogue_box_laid_out_with_32_choices() {
    use game::screens::{Asks, PartLook};
    let screen = game::dialogue_box::ready_made();
    let asks = Asks {
        text_size: &|_, _| [120.0, 10.0],
        shown: &|_, _| true,
        items: &|_| 32,
        look: &|_| PartLook::default(),
        button_height: &|_, _, _| None,
    };
    within(
        "laying out the dialogue box with 32 choices, a frame",
        time(200, || screen.layout([320.0, 180.0], &asks).len()),
        0.5,
    );
}

/// A GPU to draw on with no window, as the editor's own drawing gets it,
/// or none on a machine without one.
pub(crate) fn hidden_gpu() -> Option<eframe::egui_wgpu::RenderState> {
    use eframe::egui_wgpu;
    let instance = eframe::wgpu::Instance::default();
    let adapter = pollster::block_on(
        instance.request_adapter(&eframe::wgpu::RequestAdapterOptions::default()),
    )
    .ok()?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&eframe::wgpu::DeviceDescriptor::default()))
            .ok()?;
    let format = eframe::wgpu::TextureFormat::Rgba8Unorm;
    let renderer = egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());
    Some(egui_wgpu::RenderState {
        adapter: adapter.clone(),
        available_adapters: vec![adapter],
        instance,
        device,
        queue,
        target_format: format,
        renderer: std::sync::Arc::new(eframe::epaint::mutex::RwLock::new(renderer)),
        surface_config: egui_wgpu::SurfaceConfig::LOW_LATENCY,
    })
}

/// The editor playing a sample game, frame after frame at 60 a second,
/// laid out and cut into triangles as the window would: the middle
/// frame's time. Needs a GPU (a software one does).
#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_the_editor_playing_the_samples() {
    let Some(gpu) = hidden_gpu() else {
        println!("scale | the editor playing: not timed, no GPU");
        return;
    };
    for sample in ["town", "platformer", "crowded platformer"] {
        let mut editor = crate::editor::Editor::new(&gpu).expect("the editor");
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples")
            .join(sample.trim_start_matches("crowded "));
        editor.open_project(&folder).expect("the sample opens");
        if sample.starts_with("crowded") {
            crowd(editor.world_for_scale());
        }
        let ctx = eframe::egui::Context::default();
        crate::ui::theme::apply(&ctx);
        let mut clock = 0.0;
        let mut frame = |editor: &mut crate::editor::Editor| {
            clock += 1.0 / 60.0;
            let input = eframe::egui::RawInput {
                screen_rect: Some(eframe::egui::Rect::from_min_size(
                    eframe::egui::Pos2::ZERO,
                    eframe::egui::vec2(1400.0, 860.0),
                )),
                time: Some(clock),
                focused: true,
                ..Default::default()
            };
            let start = Instant::now();
            let out = ctx.run_ui(input, |ui| editor.ui(ui, &gpu));
            black_box(ctx.tessellate(out.shapes, out.pixels_per_point));
            start.elapsed().as_secs_f64() * 1000.0
        };
        for _ in 0..30 {
            frame(&mut editor);
        }
        let mut editing: Vec<f64> = (0..60).map(|_| frame(&mut editor)).collect();
        editor.play_for_scale();
        for _ in 0..30 {
            frame(&mut editor);
        }
        let mut playing: Vec<f64> = (0..120).map(|_| frame(&mut editor)).collect();
        editing.sort_by(f64::total_cmp);
        playing.sort_by(f64::total_cmp);
        report(
            &format!("the editor on the {sample} sample, a frame"),
            editing[editing.len() / 2],
        );
        report(
            &format!("the editor playing the {sample} sample, a frame"),
            playing[playing.len() / 2],
        );
        editor.let_go_of_view(&gpu);
    }
}

/// The platformer's level crowded: 1,000 more slimes with their code,
/// side by side above the ground, and the ground 400 cells wide and 40
/// deep.
fn crowd(world: &mut World) {
    let found = |name: &str| {
        world
            .iter()
            .find(|(_, e)| e.name == name)
            .map(|(id, e)| (id, e.clone()))
    };
    let (_, slime) = found("Slime").expect("the sample's slime");
    let (ground, _) = found("Ground").expect("the sample's ground");
    if let Some(map) = world.get_mut(ground).and_then(|g| g.tiles.as_mut()) {
        for x in -100..300 {
            for y in -44..-4 {
                map.set((x, y), Some("Dirt"));
            }
        }
    }
    for n in 0..1_000 {
        let at = [-5.0 + (n % 100) as f32 * 0.5, 1.0 + (n / 100) as f32];
        let id = world.spawn(&format!("Slime{n}"), Transform::at(at));
        if let Some(e) = world.get_mut(id) {
            e.look.clone_from(&slime.look);
            e.collider.clone_from(&slime.collider);
            e.zone.clone_from(&slime.zone);
            e.code.clone_from(&slime.code);
            e.tags.clone_from(&slime.tags);
        }
    }
}

/// 1,000 units side by side, each with a zone and a box collider, and the
/// ground a tile map under them: what's inside each zone, as a tick asks.
#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_1000_zones_a_tick() {
    use game::colliders::{Collider, NEW_BOX};
    let mut world = world(0, 300);
    for n in 0..1_000 {
        let at = [(n % 100) as f32 * 0.5, 1.0 + (n / 100) as f32];
        let id = world.spawn(&format!("Unit{n}"), Transform::at(at));
        let unit = world.get_mut(id).expect("just made");
        unit.collider = Some(Collider::solid(NEW_BOX));
        unit.zone = Some(game::zones::Zone::default());
    }
    within(
        "what's inside each of 1,000 zones, a tick",
        time(21, || world.inside(16.0).len()),
        3.0,
    );
}

/// A wide box over solid ground, as a long platform or a big enemy asks:
/// what blocks it, from a tile map 300 cells across and 20 deep.
#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_wide_box_over_solid_ground() {
    use game::colliders::{Collider, Shape};
    let mut world = world(0, 0);
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in 0..300 {
        for y in 0..20 {
            map.set((x, y), Some("dirt"));
        }
    }
    let entity = world.get_mut(ground).expect("just made");
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    let wide = [[10.0, 15.5], [250.0, 25.0]];
    println!(
        "scale | blocks found under a box 240 units across: {}",
        world.blocks_in(wide, 16.0).len()
    );
    within(
        "what blocks a box 240 units across over solid ground 20 deep",
        time(51, || world.blocks_in(wide, 16.0).len()),
        0.5,
    );
}

/// 64 sounds playing at once: mixing them for one frame, on the sound
/// card's own thread.
#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_64_sounds_mixed_a_frame() {
    let best = (0..5)
        .filter_map(|_| sound::time_mixing(64))
        .fold(f64::MAX, f64::min);
    within("64 sounds mixed, a frame (beside the game)", best, 1.5);
}
