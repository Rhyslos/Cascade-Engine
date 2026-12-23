//! The test scene the editor opens on until projects exist: a crowd of
//! slimes, far hills drifting slowly behind (a parallax layer), ground
//! with walls and a step, a hill and a steep slope drawn
//! as lines, one-way platforms over it, a
//! lift going back and forth over them, carrying what stands on it, and a
//! lime slime, the player, carrying a little one on its head, followed by
//! the game's camera, which shakes when it lands hard, and a sign, a
//! trigger zone that greets what walks into it. It's a level
//! like any other: saved, opened and added to. Its game code (`scene.cas`,
//! written in Cas, through the bridge) makes the player walk, lean, jump
//! and land on the ground and platforms with the game's Move and Jump
//! actions, and moves the lift; the crowd hops on the game's clock as it's
//! drawn.

use game::code::Component;
use game::colliders::{Collider, NEW_BOX, Shape};
use game::tiles::TileMap;
use game::world::{Look, NO_PICTURE, Transform, World};

/// The name of the entity the game's actions steer.
pub(crate) const PLAYER: &str = "Player";

/// The player's colour: lime.
const LIME: [f32; 4] = [1.0, 1.0, 0.4, 1.0];

/// How many slimes stand in the test crowd.
const CROWD: u32 = 150;

/// The test scene: a crowd of slimes scattered over the game's picture
/// (20 by 11 units at 320 by 180 pixels, 16 to a unit), some facing left,
/// some a shade darker; the ground (`ground`) and the one-way platforms
/// (`platforms`), and the lime player standing on the ground in the
/// middle, with its rider. The same every time: each slime's place comes
/// from its number.
pub(crate) fn test_level() -> World {
    let mut world = World::default();
    for n in 0..CROWD {
        let place = [
            (scatter(n, 1) - 0.5) * 18.0,
            (scatter(n, 2) - 0.5) * 10.0 - 0.5,
        ];
        let slime = world.spawn(
            &format!("Slime {}", n + 1),
            Transform {
                flip_x: n % 3 == 0,
                ..Transform::at(place)
            },
        );
        if let Some(entity) = world.get_mut(slime) {
            entity.look = Some(slime_look(n));
        }
    }
    for (name, map, one_way) in [
        ("Ground", ground(), false),
        ("Platforms", platforms(), true),
    ] {
        let id = world.spawn(name, Transform::default());
        if let Some(entity) = world.get_mut(id) {
            entity.tiles = Some(Box::new(map));
            entity.collider = Some(Collider {
                one_way,
                ..Collider::solid(Shape::Tiles)
            });
        }
    }
    // Far hills: big, dark slimes behind everything, drifting slowly.
    let far = world.spawn(
        "Far hills",
        Transform {
            scale: 4.0,
            ..Transform::at([0.0, -4.0])
        },
    );
    if let Some(entity) = world.get_mut(far) {
        entity.look = Some(Look {
            tint: [0.25, 0.3, 0.4, 1.0],
            ..Look::new(NO_PICTURE)
        });
        entity.parallax = Some(game::parallax::Parallax {
            scroll: [0.3, 0.3],
            ..game::parallax::Parallax::default()
        });
    }
    // Hills: lines of ground, seen with Show › Every collider.
    for (name, at, points) in hills() {
        let id = world.spawn(name, Transform::at(at));
        if let Some(entity) = world.get_mut(id) {
            entity.collider = Some(Collider::solid(Shape::Line { points }));
        }
    }
    let lift = world.spawn(LIFT, Transform::at(LIFT_START));
    if let Some(entity) = world.get_mut(lift) {
        let mut map = TileMap::new("", [16, 16]);
        for x in 0..3 {
            map.set((x, 0), Some("Lift"));
        }
        entity.tiles = Some(Box::new(map));
        entity.collider = Some(Collider {
            one_way: true,
            carries: true,
            walked_over: Vec::new(),
            ..Collider::solid(Shape::Tiles)
        });
        entity.code = vec![Component::new(LIFT_MODULE)];
    }
    let patroller = world.spawn(PATROLLER, Transform::at([3.0, 2.0]));
    if let Some(entity) = world.get_mut(patroller) {
        entity.collider = Some(Collider::solid(NEW_BOX));
        entity.look = Some(Look {
            tint: ORANGE,
            ..Look::new(NO_PICTURE)
        });
        entity.code = vec![Component::new(PATROL_MODULE)];
    }
    let player = world.spawn(PLAYER, Transform::at(START));
    let rider = world.spawn_child(
        player,
        "Rider",
        Transform {
            scale: 0.5,
            ..Transform::at([0.1, 0.75])
        },
    );
    if let Some(entity) = world.get_mut(player) {
        entity.collider = Some(Collider::solid(NEW_BOX));
        entity.code = vec![Component::new(PLAYER_MODULE)];
    }
    // A sign by the path: a trigger zone on the ground left of the start,
    // whose code greets what walks in and says goodbye as it leaves.
    let sign = world.spawn(SIGN, Transform::at(SIGN_AT));
    if let Some(entity) = world.get_mut(sign) {
        entity.zone = Some(game::zones::Zone::default());
        entity.code = vec![Component::new(SIGN_MODULE)];
    }
    // The game's camera, following the player with room to move.
    let camera = world.spawn("Camera", Transform::default());
    if let Some(entity) = world.get_mut(camera) {
        entity.camera = Some(Box::new(game::cameras::Camera {
            follows: Some(player),
            dead_zone: [3.0, 4.5],
            smoothing: 0.3,
            ..game::cameras::Camera::default()
        }));
    }
    for id in [player, rider] {
        if let Some(entity) = world.get_mut(id) {
            entity.look = Some(Look {
                tint: LIME,
                ..Look::new(NO_PICTURE)
            });
        }
    }
    world
}

/// The name of the lift: a one-way platform three units wide that goes
/// back and forth over the highest platform, carrying what stands on it.
pub(crate) const LIFT: &str = "Lift";

/// Where the lift starts: in the middle of its way, its top at 4, a jump
/// above the highest platform.
pub(crate) const LIFT_START: [f32; 2] = [-1.5, 3.0];

/// Where the player starts: on the ground, in the middle.
pub(crate) const START: [f32; 2] = [0.0, -4.0];

/// The test scene's ground, a unit a cell: a floor across the game's
/// picture with its top at -4, a wall three high at each side, and a step
/// one high to walk into and jump onto. Its tiles have no picture, so the
/// placeholder shows, darkened.
fn ground() -> TileMap {
    let mut map = TileMap::new("", [16, 16]);
    for x in -10..=9 {
        map.set((x, -5), Some("Ground"));
    }
    for y in -4..=-2 {
        map.set((-10, y), Some("Ground"));
        map.set((9, y), Some("Ground"));
    }
    map.set((4, -4), Some("Ground"));
    map.set((5, -4), Some("Ground"));
    map
}

/// A line of ground in the test scene: its name, where its entity stands,
/// and its points from there.
type Hill = (&'static str, [f32; 2], Vec<[f32; 2]>);

/// The test scene's lines of ground, each entity standing on the floor
/// under its line, so its marker is there: a low hill at the left, its
/// sides about 27° (walked up and down), and at the right a slope of
/// about 60° up to a ledge (too steep to walk up: jumped onto).
fn hills() -> [Hill; 2] {
    [
        (
            "Hill",
            [-7.25, -4.0],
            vec![[-2.25, 0.0], [-0.75, 0.75], [0.75, 0.75], [2.25, 0.0]],
        ),
        (
            "Steep slope",
            [7.5, -4.0],
            vec![[-1.0, 0.0], [-0.2, 1.4], [1.45, 1.4]],
        ),
    ]
}

/// The test scene's one-way platforms, a unit a cell: three, each two
/// higher than the one before, their tops at -2, 0 and 2, so a jump
/// reaches the next.
fn platforms() -> TileMap {
    let mut map = TileMap::new("", [16, 16]);
    for (y, from) in [(-3, -7), (-1, -3), (1, 1)] {
        for x in from..from + 4 {
            map.set((x, y), Some("Platform"));
        }
    }
    map
}

/// Slime `n`'s look: no picture, so the placeholder slime, a shade darker
/// or lighter.
pub(crate) fn slime_look(n: u32) -> Look {
    let shade = 0.75 + 0.25 * scatter(n, 3);
    Look {
        tint: [shade, shade, shade, 1.0],
        ..Look::new(NO_PICTURE)
    }
}

/// The test scene's component on the player, in `scene.cas`: it walks,
/// leans and jumps.
pub(crate) const PLAYER_MODULE: &str = "Player";

/// The test scene's component on the lift, in `scene.cas`.
pub(crate) const LIFT_MODULE: &str = "Lift";

/// The patroller: an orange slime walking back and forth along the highest
/// platform, turning round at its edges and at anything in its way, which
/// it finds by tracing lines.
pub(crate) const PATROLLER: &str = "Patroller";

/// The test scene's component on the patroller, in `scene.cas`.
pub(crate) const PATROL_MODULE: &str = "Patrol";

/// The sign: a trigger zone two units square on the ground left of where
/// the player starts.
pub(crate) const SIGN: &str = "Sign";

/// Where the sign stands: on the ground, three units left of the start.
pub(crate) const SIGN_AT: [f32; 2] = [-3.0, -4.0];

/// The test scene's component on the sign, in `scene.cas`.
pub(crate) const SIGN_MODULE: &str = "Sign";

/// The patroller's colour: orange.
const ORANGE: [f32; 4] = [1.0, 0.6, 0.25, 1.0];

/// The test scene's data table, `walkers.ctable`: how fast the player and
/// the patroller walk and how hard the player jumps, read by `scene.cas` as
/// `Walker.Player.speed`.
pub(crate) const WALKERS: &str = include_str!("walkers.ctable");

/// The test scene's data table's file name.
pub(crate) const WALKERS_FILE: &str = "walkers.ctable";

/// What checking the test scene's own code needs: its code, built in, and
/// its data table, `walkers.ctable`, first.
pub(crate) fn code_input(
    actions: &[String],
    clips: game::bridge::ClipNames,
    tiles: &[String],
) -> crate::code::Input {
    crate::code::Input {
        watch: false,
        whose: crate::code::Whose::Scene,
        folder: None,
        actions: actions.to_vec(),
        clips,
        tiles: tiles.to_vec(),
        names: game::bridge::Names::default(),
        screen_files: Vec::new(),
        conversation_files: Vec::new(),
        lines_files: Vec::new(),
        skeleton_files: Vec::new(),
        tables: vec![(WALKERS_FILE.to_string(), std::path::PathBuf::new())],
    }
}

/// The test scene's game code read and ready to run on `world`, with the
/// game's `actions` (by name), `clips` files (by ID), `tiles` (by name) and
/// data `tables` (by file name, after the scene's own, `walkers.ctable`):
/// each entity's components put on it (the test level's Player, Lift and
/// Patroller have the modules of their names). For tests: the editor
/// checks the code once and keeps it (`code_cards.rs`).
#[cfg(test)]
pub(crate) fn game_code(
    world: &World,
    actions: &[String],
    clips: std::collections::BTreeMap<String, game::clips::Clips>,
    tiles: &[String],
    tables: &[(String, game::tables::Table)],
) -> Result<game::bridge::Bridge, game::bridge::ScriptError> {
    let names = game::bridge::ClipNames::of(clips.values());
    let mut checked = crate::code::check(&code_input(actions, names, tiles));
    checked.tables.extend(tables.iter().cloned());
    crate::code::ready(
        &checked,
        SEED,
        world,
        actions,
        clips,
        tiles,
        game::bridge::Things::new(),
    )
}

/// The seed the test scene's random numbers start from (a project's own is
/// in its settings), so every run is the same.
#[cfg(test)]
pub(crate) const SEED: u64 = 1;

/// A number from 0 to 1 that looks random but is always the same for the
/// same `n` and `salt`.
pub(crate) fn scatter(n: u32, salt: u32) -> f32 {
    let mut x = n
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(salt.wrapping_mul(0x85eb_ca6b));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;
