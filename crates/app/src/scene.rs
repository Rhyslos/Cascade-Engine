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

use game::clips::Clips;
use game::code::Component;
use game::colliders::{Collider, NEW_BOX, Shape};
use game::drawing::DrawPlace;
use game::skeletons::Skeleton;
use game::tiles::TileMap;
use game::world::{Entity, EntityId, Look, NO_PICTURE, Transform, World};
use render::{PictureId, Sprite};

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
        whose: crate::code::Whose::Scene,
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
    clips: std::collections::BTreeMap<String, Clips>,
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

/// A box of the world, in units: its least and most corners.
pub(crate) type Seen = game::grid::Area;

/// What the view shows: the box of the world the camera sees, and the
/// entities found there through the grid of what's where
/// ([`game::world::World::seen_in`], with [`area_of`] and [`looked_for`]).
pub(crate) type InView<'s> = (Seen, &'s [EntityId]);

/// How far past the box the camera sees the view looks for entities:
/// room for what's drawn but isn't where the level puts it, such as the
/// crowd's hops.
const SEEN_ROOM: f32 = 1.0;

/// The box the view asks the grid about when the camera sees `seen`.
pub(crate) fn looked_for(seen: Seen) -> Seen {
    [
        [seen[0][0] - SEEN_ROOM, seen[0][1] - SEEN_ROOM],
        [seen[1][0] + SEEN_ROOM, seen[1][1] + SEEN_ROOM],
    ]
}

/// The picture and the part of it a look that plays no clips shows: the
/// part cut out by hand (a sprite's Atlas) before its piece, the picture
/// loaded once and shared, only that part drawn.
fn still_of(
    look: &game::world::Look,
    picture_of: &impl Fn(&str, Option<&str>) -> Option<(PictureId, Option<[u32; 4]>)>,
) -> Option<(PictureId, Option<[u32; 4]>)> {
    match look.cut_part() {
        Some(cut) => picture_of(&look.picture, None).map(|(picture, _)| (picture, Some(cut))),
        None => picture_of(&look.picture, look.piece.as_deref()),
    }
}

/// The box of the world `entity` is seen in, standing at `placed`, for the
/// grid of what's where: its look standing on its feet, grown, turned and
/// mirrored as it stands, and its tile map's painted chunks, grown by
/// [`TILE_REACH`] cells; none for an entity with neither. A look's size
/// is its picture's, or its piece's (`size_of` gives them in pixels), or
/// for a look playing clips the biggest frame of its clip facing its way,
/// from the clips file `clips_of` gives; the `placeholder`'s for anything
/// missing, as it's drawn. A skeleton's box (from `skeleton_of`) goes
/// round its bones and their pictures.
pub(crate) fn area_of<'a>(
    entity: &Entity,
    placed: &Transform,
    per_unit: f32,
    size_of: impl Fn(&str, Option<&str>) -> Option<[u32; 2]>,
    placeholder: [u32; 2],
    clips_of: impl Fn(&str) -> Option<&'a Clips>,
    skeleton_of: impl Fn(&str) -> Option<&'a Skeleton>,
) -> Option<Seen> {
    let per_unit = per_unit.max(f32::EPSILON);
    let look = entity.look.as_ref().map(|look| {
        let [w, h] = match &look.clips {
            None => match look.cut_part() {
                Some([_, _, w, h]) => [w, h],
                None => size_of(&look.picture, look.piece.as_deref()).unwrap_or(placeholder),
            },
            Some(playing) => clips_of(&playing.file)
                .and_then(|clips| {
                    let clip = clips.clip(&playing.clip)?;
                    clip.frames(playing.facing)
                        .iter()
                        .map(|piece| size_of(&clips.picture, Some(piece)).unwrap_or(placeholder))
                        .reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])])
                })
                .unwrap_or(placeholder),
        };
        let [w, h] = [
            w as f32 / per_unit * look.stretch[0],
            h as f32 / per_unit * look.stretch[1],
        ];
        game::grid::around(placed, [[-w / 2.0, 0.0], [w / 2.0, h]])
    });
    let tiles = entity.tiles.as_deref().and_then(|map| {
        let (least, most) = map.chunk_bounds()?;
        let [w, h] = [map.cell[0] as f32 / per_unit, map.cell[1] as f32 / per_unit];
        Some(game::grid::around(
            placed,
            [
                [
                    (least.0 as f32 - TILE_REACH) * w,
                    (least.1 as f32 - TILE_REACH) * h,
                ],
                [
                    (most.0 as f32 + 1.0 + TILE_REACH) * w,
                    (most.1 as f32 + 1.0 + TILE_REACH) * h,
                ],
            ],
        ))
    });
    let bones = entity.skeleton.as_deref().and_then(|on| {
        let skeleton = skeleton_of(&on.file)?;
        skeleton_area(skeleton, on, placed, per_unit, |bone| {
            if bone.picture.is_empty() {
                return None;
            }
            let [w, h] = size_of(&bone.picture, on.piece(bone))?;
            Some([w as f32, h as f32])
        })
    });
    let look = match (look, bones) {
        (Some(a), Some(b)) => Some(joined(a, b)),
        (a, b) => a.or(b),
    };
    let seen = match (look, tiles) {
        (Some(a), Some(b)) => Some(joined(a, b)),
        // An entity with nothing to see: the editor's marker for it, so
        // it's found where it stands.
        (None, None) => {
            let m = MARKER_REACH / per_unit;
            Some(game::grid::around(placed, [[-m, -m], [m, m]]))
        }
        (a, b) => a.or(b),
    };
    // A trigger zone is drawn in the editor, so it's seen wherever its box is.
    match (seen, entity.zone.as_ref().and_then(|z| z.area(placed))) {
        (Some(seen), Some(zone)) => Some(joined(seen, zone)),
        (seen, _) => seen,
    }
}

/// Where a sprite is drawn among the rest: the renderer's layer, its
/// order, its depth and whether it sorts by feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drawn {
    pub(crate) layer: i32,
    pub(crate) order: i32,
    pub(crate) depth: f32,
    pub(crate) by_feet: bool,
}

impl Drawn {
    /// `sprite`, drawn here.
    pub(crate) fn on(self, sprite: Sprite) -> Sprite {
        Sprite {
            layer: self.layer,
            order: self.order,
            depth: self.depth,
            by_feet: self.by_feet,
            ..sprite
        }
    }
}

/// The renderer's layer for the draw layer at `index`: a tile map that
/// didn't say its layer goes behind the rest of it, as ground.
pub(crate) fn layer_number(index: usize, ground: bool) -> i32 {
    let index = i32::try_from(index).unwrap_or(i32::MAX / 4);
    index * 2 + if ground { 0 } else { 1 }
}

/// How far the parallax layers that didn't say their draw layer are drawn
/// from every draw layer: behind them all, or in front of them all.
const PARALLAX_REACH: i32 = 1_000;

/// Where an entity at `place` is drawn: on its layer at its order, and on a
/// layer sorting by feet, by where its family's head stands (`ground`, up,
/// if already known) plus its sort point, a child just in front of its
/// parent; on one that doesn't, a child still just in front.
pub(crate) fn drawn_at(world: &World, place: &DrawPlace, ground: Option<f32>) -> Drawn {
    let family = place.below_head as f32 * 0.001;
    let depth = if place.by_feet {
        let ground = ground.unwrap_or_else(|| {
            world
                .world_transform(place.head)
                .map_or(0.0, |t| t.position[1])
        });
        -(ground + place.sort_point) + family
    } else {
        family
    };
    Drawn {
        layer: layer_number(place.layer, false),
        order: place.order,
        depth,
        by_feet: place.by_feet,
    }
}

/// A skeleton's pictures on an entity `placed` so in the world: each
/// bone's picture pinned to its joint by its pin, standing as drawn in the
/// skeleton's own pose and turned by as much as its bone turns from it, the
/// bones' turns game code set (`on.turns`) in place of the file's, in the
/// skeleton's order. They all sort by the entity's feet, so they keep that
/// order. A bone whose picture or piece is missing isn't drawn (Problems
/// says so).
pub(crate) fn skeleton_sprites(
    skeleton: &Skeleton,
    on: &game::skeletons::OnEntity,
    placed: &Transform,
    per_unit: f32,
    time: f64,
    picture_of: impl Fn(&str, Option<&str>) -> Option<(PictureId, Option<[u32; 4]>)>,
    size_of: impl Fn(PictureId) -> Option<[u32; 2]>,
) -> Vec<Sprite> {
    let per_unit = per_unit.max(f32::EPSILON);
    let posed = skeleton.pose_by_bone(on.turns_by_bone(skeleton, time));
    let rest = skeleton.rest();
    let mut sprites = Vec::new();
    for ((bone, at), still) in skeleton.bones.iter().zip(&posed).zip(&rest) {
        if bone.picture.is_empty() {
            continue;
        }
        let Some((picture, part)) = picture_of(&bone.picture, on.piece(bone)) else {
            continue;
        };
        let Some(whole) = size_of(picture) else {
            continue;
        };
        let [_, _, w, h] = render::shown_part(part, whole);
        let turned = at.angle - still.angle;
        let feet = game::skeletons::picture_feet(at, bone.pin, [w as f32, h as f32], turned);
        let local = Transform::at([feet[0] / per_unit, feet[1] / per_unit]);
        let turn = turned.to_radians();
        sprites.push(Sprite {
            rotation: placed.rotation + if placed.flip_x { -turn } else { turn },
            scale: placed.scale,
            flip_x: placed.flip_x,
            part,
            sorted_at: Some(placed.position[1]),
            ..Sprite::new(picture, placed.then(&local).position)
        });
    }
    sprites
}

/// The box a skeleton takes on an entity `placed` so: round every bone
/// and every picture on one, `size_of` giving a bone's picture's size in
/// pixels. One that moves gets the box of the furthest it can reach.
pub(crate) fn skeleton_area(
    skeleton: &Skeleton,
    on: &game::skeletons::OnEntity,
    placed: &Transform,
    per_unit: f32,
    size_of: impl Fn(&game::skeletons::Bone) -> Option<[f32; 2]>,
) -> Option<Seen> {
    let per_unit = per_unit.max(f32::EPSILON);
    // A skeleton that moves (a clip, code's turns, an arm reaching) gets a
    // box holding any pose: worked out without posing it, since code
    // turning a bone each tick asks for the box again each tick.
    let moves = on.playing(skeleton).is_some()
        || !on.turns.is_empty()
        || skeleton.bones.iter().any(|b| b.reach.is_some());
    if moves {
        let far = skeleton.furthest(|bone| {
            size_of(bone).map_or(0.0, |[w, h]| {
                [[0.0, 0.0], [w, 0.0], [0.0, h], [w, h]]
                    .iter()
                    .map(|c| ((c[0] - bone.pin[0]).powi(2) + (c[1] - bone.pin[1]).powi(2)).sqrt())
                    .fold(0.0, f32::max)
            })
        }) / per_unit;
        return Some(game::grid::around(placed, [[-far, -far], [far, far]]));
    }
    // Still, it stands in its own pose, every picture as drawn.
    let mut points = Vec::new();
    for (bone, at) in skeleton.bones.iter().zip(skeleton.rest()) {
        points.extend([at.start, at.end]);
        if let Some([w, h]) = size_of(bone) {
            for corner in [[0.0, 0.0], [w, 0.0], [0.0, h], [w, h]] {
                points.push([
                    at.start[0] + corner[0] - bone.pin[0],
                    at.start[1] + bone.pin[1] - corner[1],
                ]);
            }
        }
    }
    let least = points
        .iter()
        .copied()
        .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1])])?;
    let most = points
        .iter()
        .copied()
        .reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])])?;
    Some(game::grid::around(
        placed,
        [
            [least[0] / per_unit, least[1] / per_unit],
            [most[0] / per_unit, most[1] / per_unit],
        ],
    ))
}

/// The box round two boxes.
fn joined(a: Seen, b: Seen) -> Seen {
    [
        [a[0][0].min(b[0][0]), a[0][1].min(b[0][1])],
        [a[1][0].max(b[1][0]), a[1][1].max(b[1][1])],
    ]
}

/// How far round an entity with nothing to see its marker reaches, in game
/// pixels, for finding it in the grid.
pub(crate) const MARKER_REACH: f32 = 8.0;

/// Whether `entity` has nothing to see: no look, tile map or skeleton. The
/// editor draws a marker where it stands.
pub(crate) fn is_empty(entity: &Entity) -> bool {
    entity.look.is_none() && entity.tiles.is_none() && entity.skeleton.is_none()
}

/// The sprites showing the entities with a look, each with its entity, at
/// game time `time`: every entity for no `view`, or only those it found,
/// with a tile map's cells drawn only for its chunks in the box it sees,
/// so a frame costs what's on screen, not the whole world. Each look shows
/// its picture, or the part of it its piece names, as
/// `picture_of` finds them; for a look playing clips, its clip's frame
/// at that time, from the clips file `clips_of` gives by its ID; or the
/// `placeholder` (the green slime, whole) when it has no picture, or its
/// picture, piece, clips, clip or frame is missing. Every top-level entity
/// but the player hops, its children with it (the test scene's crowd;
/// drawn only, not part of the level). Each is drawn on its draw layer at
/// its order ([`drawn_at`]): on a layer sorting by feet, by where its
/// family's head stands (plus its sort point), a child just in front of
/// its parent; on one that doesn't, in the order the entities were made.
/// A skeleton (its file from `skeleton_of`) is drawn bone by bone, in
/// front of its entity's look. A hidden entity (and its children) isn't
/// drawn; with `faint_hidden` (the editor, stopped) it's drawn faintly
/// instead, at [`HIDDEN_SHOWN`] of its see-through, so it can be worked on.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sprites<'a>(
    world: &World,
    faint_hidden: bool,
    time: f64,
    per_unit: f32,
    view: Option<InView<'_>>,
    camera_moved: [f32; 2],
    placeholder: PictureId,
    picture_of: impl Fn(&str, Option<&str>) -> Option<(PictureId, Option<[u32; 4]>)>,
    size_of: impl Fn(PictureId) -> Option<[u32; 2]>,
    clips_of: impl Fn(&str) -> Option<&'a Clips>,
    skeleton_of: impl Fn(&str) -> Option<&'a Skeleton>,
) -> Vec<(EntityId, Sprite)> {
    // In the order they were made, so a layer that doesn't sort by feet
    // keeps them so whatever order the view found them in.
    let mut ids: Vec<EntityId> = match view {
        Some((_, found)) => found.to_vec(),
        None => world.iter().map(|(id, _)| id).collect(),
    };
    ids.sort_unstable_by_key(|id| id.slot());
    let seen = view.map(|(seen, _)| seen);
    let mut sprites = Vec::with_capacity(ids.len());
    for &id in &ids {
        let Some(entity) = world.get(id) else {
            continue;
        };
        if !faint_hidden && world.hidden(id) {
            continue;
        }
        let Some(place) = world.draw_place(id) else {
            continue;
        };
        if let Some(map) = &entity.tiles {
            sprites.extend(tile_sprites(
                world,
                id,
                map,
                &place,
                per_unit,
                seen,
                placeholder,
                time,
                &picture_of,
            ));
        }
        if let Some(on) = &entity.skeleton
            && let Some(skeleton) = skeleton_of(&on.file)
            && let Some(placed) = world.world_transform(id)
        {
            let drawn = drawn_at(world, &place, None);
            sprites.extend(
                skeleton_sprites(skeleton, on, &placed, per_unit, time, &picture_of, &size_of)
                    .into_iter()
                    .map(|sprite| (id, drawn.on(sprite))),
            );
        }
        let Some(look) = &entity.look else {
            continue;
        };
        // Parallax layers are drawn below, wherever the view is.
        if entity.parallax.is_some() {
            continue;
        }
        let found = match &look.clips {
            None => still_of(look, &picture_of),
            Some(playing) => clips_of(&playing.file)
                .and_then(|clips| clips.shown(playing, time))
                .and_then(|(picture, piece)| picture_of(picture, Some(piece))),
        };
        let (picture, part) = found.unwrap_or((placeholder, None));
        let Some(mut seen) = world.world_transform(id) else {
            continue;
        };
        // Where it stands, up, before it hops, when it's its family's
        // head: read without asking the world again.
        let own_ground = (place.head == id).then_some(seen.position[1]);
        let (mut root_id, mut root) = (id, entity);
        let mut climbed = 0;
        while let Some(parent_id) = root.parent() {
            let Some(parent) = world.get(parent_id) else {
                break;
            };
            if climbed > world.len() {
                break;
            }
            (root_id, root) = (parent_id, parent);
            climbed += 1;
        }
        // Only the placeholder slime hops (the test scene's slimes, and a
        // look with no picture yet): a game's own pictures stand still
        // unless its code moves them.
        if root.name != PLAYER && look.picture == NO_PICTURE && look.clips.is_none() {
            seen.position[1] += hop(time, root_id.slot() as u32);
        }
        let drawn = drawn_at(world, &place, own_ground);
        sprites.push((
            id,
            drawn.on(Sprite {
                rotation: seen.rotation,
                scale: seen.scale,
                stretch: look.stretch,
                flip_x: seen.flip_x,
                tint: look.tint,
                flash: look.flash,
                part,
                ..Sprite::new(picture, seen.position)
            }),
        ));
    }
    sprites.extend(layer_sprites(
        world,
        faint_hidden,
        time,
        per_unit,
        view.map(|(seen, _)| seen),
        camera_moved,
        placeholder,
        &picture_of,
        &size_of,
        &clips_of,
    ));
    if faint_hidden {
        for (id, sprite) in &mut sprites {
            if world.hidden(*id) {
                sprite.tint[3] *= HIDDEN_SHOWN;
            }
        }
    }
    sprites
}

/// How much of its see-through a hidden entity keeps in the editor,
/// stopped: faint, but there to pick and move.
pub(crate) const HIDDEN_SHOWN: f32 = 0.3;

/// The layer parallax layers that didn't say their draw layer are drawn
/// on, behind every draw layer; those in front on [`front_layer`].
pub(crate) const BEHIND_LAYER: i32 = -PARALLAX_REACH;

/// The layer parallax layers in front that didn't say their draw layer are
/// drawn on: in front of every draw layer `world` has.
pub(crate) fn front_layer(world: &World) -> i32 {
    layer_number(world.drawing().layers.len(), false) + PARALLAX_REACH
}

/// The most copies of a repeated layer drawn each way.
const MOST_COPIES: i64 = 256;

/// The sprites of every parallax layer (an entity with a look and a
/// [`game::parallax::Parallax`]), moved by what they don't move with the
/// camera (which has moved `camera_moved` since the game started), and
/// repeated across or up over `seen` (once, for none). One that said its
/// draw layer is drawn there as any entity is; otherwise behind ones are
/// drawn behind everything, the slowest furthest back, and in front ones
/// over everything, the fastest nearest.
#[allow(clippy::too_many_arguments)]
fn layer_sprites<'a>(
    world: &World,
    faint_hidden: bool,
    time: f64,
    per_unit: f32,
    seen: Option<Seen>,
    camera_moved: [f32; 2],
    placeholder: PictureId,
    picture_of: &impl Fn(&str, Option<&str>) -> Option<(PictureId, Option<[u32; 4]>)>,
    size_of: &impl Fn(PictureId) -> Option<[u32; 2]>,
    clips_of: &impl Fn(&str) -> Option<&'a Clips>,
) -> Vec<(EntityId, Sprite)> {
    let mut sprites = Vec::new();
    let per_unit = per_unit.max(f32::EPSILON);
    for id in world.having(game::kinds::Kind::Parallax) {
        let Some((layer, look)) = world
            .get(id)
            .and_then(|e| Some((e.parallax?, e.look.as_ref()?)))
        else {
            continue;
        };
        if !faint_hidden && world.hidden(id) {
            continue;
        }
        let Some(placed) = world.world_transform(id) else {
            continue;
        };
        let found = match &look.clips {
            None => still_of(look, &picture_of),
            Some(playing) => clips_of(&playing.file)
                .and_then(|clips| clips.shown(playing, time))
                .and_then(|(picture, piece)| picture_of(picture, Some(piece))),
        };
        let (picture, part) = found.unwrap_or((placeholder, None));
        let shift = layer.shift(camera_moved);
        let at = [placed.position[0] + shift[0], placed.position[1] + shift[1]];
        // One copy's size in the world, for repeating.
        let [_, _, w, h] = render::shown_part(part, size_of(picture).unwrap_or([16, 16]));
        let size = [
            (w as f32 / per_unit * placed.scale.abs() * look.stretch[0]).max(f32::EPSILON),
            (h as f32 / per_unit * placed.scale.abs() * look.stretch[1]).max(f32::EPSILON),
        ];
        // The copies needed to cover what's seen, each way repeated.
        let span = |axis: usize, low_side: f32, high_side: f32| -> (i64, i64) {
            match seen.filter(|_| layer.repeat[axis]) {
                Some(seen) => {
                    let from = ((seen[0][axis] - at[axis] - high_side) / size[axis]).floor() as i64;
                    let to = ((seen[1][axis] - at[axis] + low_side) / size[axis]).ceil() as i64;
                    (from, to.min(from.saturating_add(MOST_COPIES)))
                }
                None => (0, 0),
            }
        };
        // Across, a picture spans half its width each side of its feet; up,
        // from its feet to its height.
        let across = span(0, size[0] / 2.0, size[0] / 2.0);
        let up = span(1, 0.0, size[1]);
        let drawn = match world.draw_place(id) {
            Some(place) if place.chosen => drawn_at(world, &place, None),
            place => Drawn {
                layer: if layer.in_front {
                    front_layer(world)
                } else {
                    BEHIND_LAYER
                },
                order: place.map_or(0, |p| p.order),
                depth: layer.scroll[0],
                by_feet: false,
            },
        };
        for x in across.0..=across.1 {
            for y in up.0..=up.1 {
                let position = [at[0] + x as f32 * size[0], at[1] + y as f32 * size[1]];
                sprites.push((
                    id,
                    drawn.on(Sprite {
                        rotation: placed.rotation,
                        scale: placed.scale,
                        stretch: look.stretch,
                        flip_x: placed.flip_x,
                        tint: look.tint,
                        flash: look.flash,
                        part,
                        ..Sprite::new(picture, position)
                    }),
                ));
            }
        }
    }
    sprites
}

/// The layer tile maps that didn't say their draw layer are drawn on, on
/// the default layer of a new project: behind the rest of it, as ground.
#[cfg(test)]
pub(crate) const TILE_LAYER: i32 = 2;

/// How many cells past its own a tile's piece may reach and still be drawn
/// whole at the view's edge.
const TILE_REACH: f32 = 4.0;

/// The tint of a tile whose picture or piece is missing: the placeholder,
/// darkened.
const MISSING_TILE: [f32; 4] = [0.5, 0.5, 0.5, 1.0];

/// How each tile looks is worked out once, not for every cell: a
/// missing picture or piece shows the placeholder, darkened so ground
/// stands back from what walks on it. A tile of its file is a cell of
/// one of its pictures; a map without tiles of its own names its
/// picture's pieces. An animated tile shows its frame at this moment.
/// A tile with random looks keeps each, with its weight, and the cell's
/// place picks one.
type TileLook = (PictureId, Option<[u32; 4]>, [f32; 4]);

/// How one of a map's tiles is drawn: its look, the tile when it has
/// random looks, those looks, how far its pivot moves it, in cells right
/// and down, and the tile when it's animated with each cell starting at a
/// frame of its own.
type PaletteLook<'a> = (
    TileLook,
    Option<&'a game::tiles::Tile>,
    Vec<TileLook>,
    [f32; 2],
    Option<&'a game::tiles::Tile>,
);

/// The sprites showing `map`'s painted cells in the chunks within `seen`
/// (all, for none), each a piece of its picture, or the `placeholder`,
/// darkened, for one that's missing, placed and turned with the entity
/// `id` it belongs to, drawn at `place`: each cell on a layer sorting by
/// feet by where it stands (plus the sort point), so a wall's cell is in
/// front of what stands above it. A map that didn't say its draw layer is
/// drawn behind the rest of its layer, as ground.
#[allow(clippy::too_many_arguments)]
fn tile_sprites(
    world: &World,
    id: EntityId,
    map: &game::tiles::TileMap,
    place: &DrawPlace,
    per_unit: f32,
    seen: Option<Seen>,
    placeholder: PictureId,
    time: f64,
    picture_of: &impl Fn(&str, Option<&str>) -> Option<(PictureId, Option<[u32; 4]>)>,
) -> Vec<(EntityId, Sprite)> {
    let mut sprites = Vec::new();
    let Some(placed) = world.world_transform(id) else {
        return sprites;
    };
    let per_unit = per_unit.max(f32::EPSILON);
    let [w, h] = [map.cell[0] as f32 / per_unit, map.cell[1] as f32 / per_unit];
    // The cells in view: the view's corners in the map's own cells, grown
    // by a few cells each way so a tile bigger than its cell, standing on
    // its cell's foot, isn't cut off at the view's edge. Only the chunks
    // holding them are looked at.
    // An Asset's first cell may be out of view with the rest of it in.
    let reach = map
        .tiles
        .iter()
        .filter_map(|t| t.asset.as_ref())
        .map(|a| a.span[0].max(a.span[1]) as f32)
        .fold(TILE_REACH, f32::max);
    let cells_seen = seen.map(|[low, high]| {
        let corners = [low, [high[0], low[1]], [low[0], high[1]], high]
            .map(|p| placed.into_local(p))
            .map(|[x, y]| [x / w, y / h]);
        let fold = |n: usize, f: fn(f32, f32) -> f32| {
            corners.iter().map(|c| c[n]).reduce(f).unwrap_or(0.0)
        };
        let far = game::tiles::FARTHEST as f32 + 1.0;
        let cell = |v: f32| v.clamp(-far, far) as i32;
        (
            (
                cell((fold(0, f32::min) - reach).floor()),
                cell((fold(1, f32::min) - reach).floor()),
            ),
            (
                cell((fold(0, f32::max) + reach).floor()),
                cell((fold(1, f32::max) + reach).floor()),
            ),
        )
    });
    // Every cell stands the same way: its place is the map's corner moved
    // along the map's two sides, worked out once.
    let origin = placed.then(&Transform::default());
    let across = placed.then(&Transform::at([w, 0.0])).position;
    let up = placed.then(&Transform::at([0.0, h])).position;
    let across = [
        across[0] - origin.position[0],
        across[1] - origin.position[1],
    ];
    let up = [up[0] - origin.position[0], up[1] - origin.position[1]];
    let place_of = |x: f32, y: f32| {
        [
            origin.position[0] + x * across[0] + y * up[0],
            origin.position[1] + x * across[1] + y * up[1],
        ]
    };
    // A tile's look as it stands, its frame worked out already.
    let still_look = |kind: &game::tiles::Tile| -> TileLook {
        match picture_of(&kind.picture, None) {
            Some((picture, _)) => (picture, Some(map.part_of(kind)), [1.0; 4]),
            None => (placeholder, None, MISSING_TILE),
        }
    };
    let look_of = |name: &str| -> TileLook {
        let found = match map
            .tile(name)
            .map(|kind| map.tile(kind.shown_at(time)).unwrap_or(kind))
        {
            Some(kind) => picture_of(&kind.picture, None)
                .map(|(picture, _)| (picture, Some(map.part_of(kind)))),
            None if map.tiles.is_empty() => picture_of(&map.picture, Some(name)),
            None => None,
        };
        match found {
            Some((picture, part)) => (picture, part, [1.0; 4]),
            None => (placeholder, None, MISSING_TILE),
        }
    };
    // Each tile's picture moved by its pivot, in cells right and down.
    let [cw, ch] = [map.cell[0].max(1) as f32, map.cell[1].max(1) as f32];
    let nudge_of = |name: &str| map.tile(name).map_or([0.0, 0.0], |t| map.nudge(t));
    let looks: Vec<PaletteLook> = map
        .palette()
        .iter()
        .map(|name| {
            let kind = map.tile(name).filter(|k| !k.random.is_empty());
            let others = kind.map_or_else(Vec::new, |k| {
                k.random.iter().map(|r| look_of(&r.tile)).collect()
            });
            let [nx, ny] = nudge_of(name);
            let apart = map
                .tile(name)
                .filter(|t| t.random_start && !t.frames.is_empty());
            (look_of(name), kind, others, [nx / cw, ny / ch], apart)
        })
        .collect();
    let mut draw_cell = |((x, y), n): ((i32, i32), usize)| {
        let Some((own, kind, others, nudge, apart)) = looks.get(n) else {
            return;
        };
        // An Asset is drawn whole from its first cell, across the cells it
        // covers; its other cells draw nothing.
        let asset = kind.and_then(|k| k.asset.as_ref());
        if asset.is_some_and(|a| a.at != [0, 0]) {
            return;
        }
        let across = asset.map_or(1.0, |a| a.span[0] as f32);
        let (picture, part, tint) = match kind {
            None => *own,
            Some(kind) => {
                let chosen = kind.chosen_for((x, y));
                kind.random
                    .iter()
                    .position(|r| r.tile == chosen && chosen != kind.name)
                    .and_then(|k| others.get(k).copied())
                    .unwrap_or(*own)
            }
        };
        // Animated, starting at a frame of its own in each cell.
        let (picture, part, tint) = match apart {
            Some(tile) => {
                let shown = tile.shown_in(time, (x, y));
                map.tile(shown).map_or((picture, part, tint), still_look)
            }
            None => (picture, part, tint),
        };
        let at = place_of(x as f32 + across / 2.0 + nudge[0], y as f32 - nudge[1]);
        sprites.push((
            id,
            Sprite {
                rotation: origin.rotation,
                scale: origin.scale,
                flip_x: origin.flip_x,
                part,
                tint,
                layer: layer_number(place.layer, !place.chosen),
                order: place.order,
                depth: if place.by_feet {
                    -(at[1] + place.sort_point)
                } else {
                    0.0
                },
                by_feet: place.by_feet,
                ..Sprite::new(picture, at)
            },
        ));
    };
    match cells_seen {
        Some((least, most)) => map
            .numbered_cells_between(least, most)
            .for_each(&mut draw_cell),
        None => map
            .numbered_cells_in_chunks(|_, _| true)
            .for_each(&mut draw_cell),
    }
    sprites
}

/// How high slime `n` is off the ground, in units, at game time `time`:
/// a hop every second or so, each slime at its own moment. At time 0 (the
/// editor stopped, or Play just pressed) every slime rests on the ground,
/// so a level being edited shows each where it stands.
pub(crate) fn hop(time: f64, n: u32) -> f32 {
    // Each slime starts somewhere in its rest, never in the air.
    let phase = (1.0 + 2.0 * f64::from(scatter(n, 4))) / 3.0;
    let rate = 0.8 + 0.4 * f64::from(scatter(n, 5));
    let along = (time * rate + phase).fract();
    // In the air for the first third of each hop, resting the rest.
    let air = along * 3.0;
    if air >= 1.0 {
        return 0.0;
    }
    (0.4 * (air * std::f64::consts::PI).sin()) as f32
}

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
