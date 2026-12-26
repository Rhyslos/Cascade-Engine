//! Colliders: what stops things moving through an entity. A collider is a
//! box, or the painted cells of the entity's tile map, and it's solid from
//! every side or one-way: solid only from above, so something falling
//! onto it lands, and something jumping up from below passes through. Or
//! it's a line: ground drawn point to point, for hills and slopes, always
//! stood on from above as a one-way platform is.
//!
//! Colliders are found through a grid of what's where the world keeps
//! ([`crate::world::World::blocks_in`]), so asking what's solid in a
//! small part of the world costs what's there, not the whole world.
//! Each collider is on one or more of 16 layers: two things block each
//! other only if they share a layer. A collider can carry what stands on
//! it, as a moving platform does. Moving against colliders is in
//! [`crate::moving`].

use crate::grid::{Area, around, meet};
use crate::tiles::TileMap;
use crate::world::{Entity, EntityId, Transform, World};

/// An entity's collider.
#[derive(Debug, Clone, PartialEq)]
pub struct Collider {
    /// Its shape.
    pub shape: Shape,
    /// Solid only from above (a platform to jump up through); from every
    /// side if not.
    pub one_way: bool,
    /// The layers it's on, one bit each (layer 1 is the lowest bit): two
    /// things block each other only if they share a layer.
    pub layers: u16,
    /// Carries what stands on it: something whose move ends standing on it
    /// is moved with it by however far it moved since, however it was
    /// moved (a moving platform).
    pub carries: bool,
    /// A box that turns with its entity, as one with a body does; upright
    /// however it's turned if not. The other shapes always turn.
    pub turns: bool,
    /// How round a box's corners are, in units.
    pub rounded: f32,
    /// On: it blocks and is touched. Off: it's as if it weren't there.
    pub on: bool,
    /// The tags of what it never meets.
    pub never: Vec<String>,
    /// What it's like to touch, for the physics; none for as made.
    pub surface: Option<Box<Surface>>,
    /// For a collider of tiles: the tiles walked over rather than into (a
    /// floor), which never block; every other painted tile does.
    pub walked_over: Vec<String>,
}

/// What a collider is like to touch.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    /// The project's material it's made of, by name, whose numbers count
    /// instead of its own: empty for its own.
    pub material: String,
    /// How well it grips: 0 is ice, 1 rubber.
    pub grip: f32,
    /// How much of its speed something bounces off with: 0 none, 1 all.
    pub bounce: f32,
    /// How hard it is to roll on.
    pub rolls: f32,
    /// How fast it carries what's on it along, to the right as it's stood
    /// on: a conveyor.
    pub along: f32,
    /// Its own grip and bounce count, whatever it meets.
    pub wins: bool,
    /// What each square unit of it weighs.
    pub heavy: f32,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            material: String::new(),
            grip: 0.6,
            bounce: 0.0,
            rolls: 0.02,
            along: 0.0,
            wins: false,
            heavy: 1.0,
        }
    }
}

/// The most a surface may grip or be hard to roll on.
pub const MOST_GRIP: f32 = 10.0;
/// The fastest a surface may carry things along, in units a second.
pub const FASTEST_ALONG: f32 = 400.0;
/// The most a square unit may weigh.
pub const HEAVIEST_UNIT: f32 = 10_000.0;

impl Surface {
    /// What's wrong with it, in words.
    pub fn problem(&self) -> Option<String> {
        let within = |v: f32, low: f32, high: f32| v.is_finite() && (low..=high).contains(&v);
        if !within(self.grip, 0.0, MOST_GRIP) || !within(self.rolls, 0.0, MOST_GRIP) {
            return Some(format!("its grip must be from 0 to {MOST_GRIP}"));
        }
        if !within(self.bounce, 0.0, 1.0) {
            return Some("its bounce must be from 0 to 1".to_string());
        }
        if !within(self.along, -FASTEST_ALONG, FASTEST_ALONG) {
            return Some(format!(
                "it may carry along at most {FASTEST_ALONG} units a second"
            ));
        }
        if !within(self.heavy, 0.0, HEAVIEST_UNIT) {
            return Some(format!("a square unit may weigh from 0 to {HEAVIEST_UNIT}"));
        }
        None
    }
}

/// How many layers there are.
pub const LAYERS: u32 = 16;

/// The layers a new collider is on: layer 1 alone.
pub const FIRST_LAYER: u16 = 1;

/// A collider's shape.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A box, `size` units across and up (at the entity's size 1), its
    /// middle `offset` from the entity's place. It moves, grows and
    /// mirrors with its entity, but stays upright however the entity is
    /// turned.
    Box {
        /// Across and up, in units.
        size: [f32; 2],
        /// Its middle, from the entity's place.
        offset: [f32; 2],
    },
    /// A circle, its middle `offset` from the entity's place.
    Circle {
        /// From its middle to its edge, in units.
        radius: f32,
        /// Its middle, from the entity's place.
        offset: [f32; 2],
    },
    /// A pill: a box `size` units across and up with its two shorter ends
    /// round all the way.
    Pill {
        /// Across and up, in units.
        size: [f32; 2],
        /// Its middle, from the entity's place.
        offset: [f32; 2],
    },
    /// Everything inside an outline of points going round, each from the
    /// entity's place; it may bend inwards but never cross itself.
    Outline {
        /// Three or more.
        points: Vec<[f32; 2]>,
        /// The outlines of its holes, inside it, each three or more.
        holes: Vec<Vec<[f32; 2]>>,
    },
    /// Each painted cell of the entity's tile map; none for an entity with
    /// no tile map.
    Tiles,
    /// Ground drawn from point to point, each point from the entity's
    /// place (at its size 1), moving, growing, mirroring and turning with
    /// it. Stood on from above; jumped up through from below.
    Line {
        /// At least two, in order along the ground.
        points: Vec<[f32; 2]>,
    },
}

/// The line a new line collider is: two units of flat ground under the
/// entity's place.
pub fn new_line() -> Shape {
    Shape::Line {
        points: vec![[-1.0, 0.0], [1.0, 0.0]],
    }
}

/// The most points a line collider may have.
pub const MOST_POINTS: usize = 1_000;

/// The box a new collider is: one unit square, standing on the entity's
/// feet, as a slime does.
pub const NEW_BOX: Shape = Shape::Box {
    size: [1.0, 1.0],
    offset: [0.0, 0.5],
};

/// The biggest a box collider may be, each way, in units.
pub const BIGGEST: f32 = 10_000.0;

impl Collider {
    /// A solid collider of `shape`.
    pub fn solid(shape: Shape) -> Self {
        Self {
            shape,
            one_way: false,
            layers: FIRST_LAYER,
            carries: false,
            turns: false,
            rounded: 0.0,
            on: true,
            never: Vec::new(),
            surface: None,
            walked_over: Vec::new(),
        }
    }
}

/// One thing that blocks, as the world sees it: an entity's box, one
/// painted cell of its tile map, or one piece of its line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    /// The entity it belongs to.
    pub entity: EntityId,
    /// The cell of its tile map, for a tile: the first of `run`.
    pub cell: Option<(i32, i32)>,
    /// How many whole tiles side by side it is.
    pub run: i32,
    /// For a piece of a line: its number along the line (0 is from the
    /// first point to the second), and its two ends in the world.
    pub line: Option<(usize, [[f32; 2]; 2])>,
    /// Where it is: the upright box round it.
    pub area: Area,
    /// Its area is all of it; if not, [`World::real`] is its shape.
    pub plain: bool,
    /// Solid only from above.
    pub one_way: bool,
    /// The layers its collider is on.
    pub layers: u16,
}

/// A box collider's area in the world, for its entity standing at
/// `placed`: upright, its middle carried with the entity, its size grown
/// with it.
pub fn box_area(placed: &Transform, size: [f32; 2], offset: [f32; 2]) -> Area {
    let middle = placed.then(&Transform::at(offset)).position;
    let scale = placed.scale.abs();
    let half = [
        size[0].clamp(0.0, BIGGEST) * scale / 2.0,
        size[1].clamp(0.0, BIGGEST) * scale / 2.0,
    ];
    [
        [middle[0] - half[0], middle[1] - half[1]],
        [middle[0] + half[0], middle[1] + half[1]],
    ]
}

/// The upright box round `collider`'s box, its entity standing at `placed`:
/// the box itself unless it turns.
pub fn box_round(
    placed: &Transform,
    collider: &Collider,
    size: [f32; 2],
    offset: [f32; 2],
) -> Area {
    if !collider.turns || placed.rotation == 0.0 {
        return box_area(placed, size, offset);
    }
    let [x, y] = size.map(|v| v.clamp(0.0, BIGGEST) / 2.0);
    around(
        placed,
        [
            [offset[0] - x, offset[1] - y],
            [offset[0] + x, offset[1] + y],
        ],
    )
}

/// The upright box round a circle, a pill or an outline, for its entity
/// standing at `placed`.
pub fn round_area(placed: &Transform, shape: &Shape) -> Option<Area> {
    let round = |points: &[[f32; 2]], by: f32| {
        let by = by * placed.scale.abs();
        let world = points
            .iter()
            .map(|p| placed.then(&Transform::at(*p)).position);
        world
            .map(|[x, y]| [[x - by, y - by], [x + by, y + by]])
            .reduce(|a: Area, b| {
                [
                    [a[0][0].min(b[0][0]), a[0][1].min(b[0][1])],
                    [a[1][0].max(b[1][0]), a[1][1].max(b[1][1])],
                ]
            })
    };
    match shape {
        Shape::Circle { radius, offset } => round(&[*offset], radius.clamp(0.0, BIGGEST)),
        Shape::Pill { size, offset } => {
            let (ends, radius) = pill_ends(*size, *offset);
            round(&ends, radius)
        }
        Shape::Outline { points, .. } => round(points, 0.0),
        _ => None,
    }
}

/// How many straight pieces a round shape is drawn with, all the way round.
const ROUND_STEPS: usize = 32;

/// The outline of `collider` in the world, going round, for showing it, its
/// entity standing at `placed`: none for tiles or a line.
pub fn outline(placed: &Transform, collider: &Collider) -> Option<Vec<[f32; 2]>> {
    let place = |p: [f32; 2]| placed.then(&Transform::at(p)).position;
    // Round `middle`, from the turn `from`, `share` of the way round.
    let arc = |middle: [f32; 2], radius: f32, from: f32, share: f32| {
        let steps = (ROUND_STEPS as f32 * share) as usize;
        (0..=steps).map(move |n| {
            let turn = from + std::f32::consts::TAU * share * n as f32 / steps.max(1) as f32;
            let at = physics::maths::Turn::by(turn);
            [middle[0] + at.c * radius, middle[1] + at.s * radius]
        })
    };
    match &collider.shape {
        Shape::Box { size, offset } => {
            let half = size.map(|v| v.clamp(0.0, BIGGEST) / 2.0);
            let round = collider.rounded.clamp(0.0, half[0].min(half[1]));
            let [x, y] = half.map(|v| v - round);
            let quarter = std::f32::consts::FRAC_PI_2;
            let corners = [[-x, -y], [x, -y], [x, y], [-x, y]];
            let points: Vec<[f32; 2]> = if round > 0.0 {
                corners
                    .into_iter()
                    .enumerate()
                    .flat_map(|(n, c)| arc(c, round, quarter * (n as f32 + 2.0), 0.25))
                    .collect()
            } else {
                corners.to_vec()
            };
            let middle = place(*offset);
            let scale = placed.scale.abs();
            let stand = |p: [f32; 2]| {
                if collider.turns {
                    place([offset[0] + p[0], offset[1] + p[1]])
                } else {
                    [middle[0] + p[0] * scale, middle[1] + p[1] * scale]
                }
            };
            Some(points.into_iter().map(stand).collect())
        }
        Shape::Circle { radius, offset } => Some(
            arc(*offset, radius.clamp(0.0, BIGGEST), 0.0, 1.0)
                .map(place)
                .collect(),
        ),
        Shape::Pill { size, offset } => {
            let ([from, to], radius) = pill_ends(*size, *offset);
            // Lying down, its ends are to the left and right; standing, below
            // and above.
            let quarter = std::f32::consts::FRAC_PI_2;
            let start = if size[0] > size[1] {
                quarter
            } else {
                2.0 * quarter
            };
            let ends =
                arc(from, radius, start, 0.5).chain(arc(to, radius, start + 2.0 * quarter, 0.5));
            Some(ends.map(place).collect())
        }
        Shape::Outline { points, .. } => Some(points.iter().map(|p| place(*p)).collect()),
        Shape::Tiles | Shape::Line { .. } => None,
    }
}

/// The outlines of `collider`'s holes in the world, its entity standing at
/// `placed`.
pub fn holes(placed: &Transform, collider: &Collider) -> Vec<Vec<[f32; 2]>> {
    let Shape::Outline { holes, .. } = &collider.shape else {
        return Vec::new();
    };
    let place = |p: &[f32; 2]| placed.then(&Transform::at(*p)).position;
    let placed = |hole: &Vec<[f32; 2]>| hole.iter().map(place).collect();
    holes.iter().map(placed).collect()
}

/// The places `collider`'s shape goes round, each from its entity's place: a
/// line's as they are, and none for tiles.
pub fn points_of(collider: &Collider) -> Vec<[f32; 2]> {
    match &collider.shape {
        Shape::Line { points } => points.clone(),
        Shape::Tiles => Vec::new(),
        _ => outline(&Transform::at([0.0, 0.0]), collider).unwrap_or_default(),
    }
}

/// The middles of a pill's two round ends, and how round they are.
pub fn pill_ends(size: [f32; 2], offset: [f32; 2]) -> ([[f32; 2]; 2], f32) {
    let [w, h] = size.map(|v| v.clamp(0.0, BIGGEST));
    let radius = w.min(h) / 2.0;
    let (x, y) = (w / 2.0 - radius, h / 2.0 - radius);
    (
        [
            [offset[0] - x, offset[1] - y],
            [offset[0] + x, offset[1] + y],
        ],
        radius,
    )
}

/// Which of the `run` tiles side by side from `first` on, on the map `id`
/// stands with, is at `at` in the world: the nearest to it.
pub(crate) fn cell_of_run(
    world: &World,
    id: EntityId,
    (first, run): (Option<(i32, i32)>, i32),
    at: [f32; 2],
    per_unit: f32,
) -> Option<(i32, i32)> {
    let (x, y) = first?;
    if run <= 1 {
        return first;
    }
    let map = world.get(id)?.tiles.as_deref()?;
    let placed = world.world_transform(id)?;
    let (there, _) = crate::tiles::cell_at(&placed, cell_size(map, per_unit), at);
    Some((there.clamp(x, x + run - 1), y))
}

/// A line collider's points in the world, for its entity standing at
/// `placed`.
pub fn line_points(placed: &Transform, points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    points
        .iter()
        .map(|p| placed.then(&Transform::at(*p)).position)
        .collect()
}

/// The box round a piece of a line from `a` to `b`.
fn piece_area(a: [f32; 2], b: [f32; 2]) -> Area {
    [
        [a[0].min(b[0]), a[1].min(b[1])],
        [a[0].max(b[0]), a[1].max(b[1])],
    ]
}

/// Whether the piece of line from `a` to `b` passes through `area` (its
/// edges counted in).
pub(crate) fn piece_meets(a: [f32; 2], b: [f32; 2], area: &Area) -> bool {
    // The part of the line inside the box, narrowed one way at a time.
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for axis in 0..2 {
        let d = b[axis] - a[axis];
        let (low, high) = (area[0][axis], area[1][axis]);
        if d == 0.0 {
            if a[axis] < low || a[axis] > high {
                return false;
            }
            continue;
        }
        let (mut t0, mut t1) = ((low - a[axis]) / d, (high - a[axis]) / d);
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        from = from.max(t0);
        to = to.min(t1);
        if from > to {
            return false;
        }
    }
    true
}

/// A tile map's cell size in units, at `per_unit` pixels a unit.
fn cell_size(map: &TileMap, per_unit: f32) -> [f32; 2] {
    let per_unit = per_unit.max(f32::EPSILON);
    [map.cell[0] as f32 / per_unit, map.cell[1] as f32 / per_unit]
}

/// The box round `entity`'s collider standing at `placed`, for the grid
/// of what's where: none for no collider, or tiles with none painted.
pub(crate) fn area_of(entity: &Entity, placed: &Transform, per_unit: f32) -> Option<Area> {
    let collider = entity.blocking()?;
    match &collider.shape {
        Shape::Box { size, offset } => Some(box_round(placed, collider, *size, *offset)),
        Shape::Circle { .. } | Shape::Pill { .. } | Shape::Outline { .. } => {
            round_area(placed, &collider.shape)
        }
        Shape::Line { points } => line_points(placed, points)
            .windows(2)
            .map(|w| piece_area(w[0], w[1]))
            .reduce(|a, b| {
                [
                    [a[0][0].min(b[0][0]), a[0][1].min(b[0][1])],
                    [a[1][0].max(b[1][0]), a[1][1].max(b[1][1])],
                ]
            }),
        Shape::Tiles => {
            let map = entity.tiles.as_deref()?;
            let (least, most) = map.chunk_bounds()?;
            let [w, h] = cell_size(map, per_unit);
            Some(around(
                placed,
                [
                    [least.0 as f32 * w, least.1 as f32 * h],
                    [(most.0 as f32 + 1.0) * w, (most.1 as f32 + 1.0) * h],
                ],
            ))
        }
    }
}

/// Past this many cells, a tile map's cells under a box are found chunk
/// by chunk instead of one by one.
pub(crate) const MOST_CELLS_LOOKED_AT: i64 = 4_096;

/// What blocks within `area` of `entity`'s collider (its number `id`,
/// standing at `placed`), added to `found`: its box, or each of its
/// painted cells whose box meets `area`, in the order of the cells.
pub(crate) fn blocks(
    id: EntityId,
    entity: &Entity,
    placed: &Transform,
    area: Area,
    per_unit: f32,
    found: &mut Vec<Block>,
) {
    let Some(collider) = entity.blocking() else {
        return;
    };
    match &collider.shape {
        Shape::Box { size, offset } => {
            let own = box_round(placed, collider, *size, *offset);
            if meet(&own, &area) {
                found.push(Block {
                    entity: id,
                    cell: None,
                    run: 1,
                    line: None,
                    plain: collider.rounded == 0.0 && !(collider.turns && placed.rotation != 0.0),
                    area: own,
                    one_way: collider.one_way,
                    layers: collider.layers,
                });
            }
        }
        // As the box round it, for what knows only boxes.
        Shape::Circle { .. } | Shape::Pill { .. } | Shape::Outline { .. } => {
            if let Some(own) = round_area(placed, &collider.shape)
                && meet(&own, &area)
            {
                found.push(Block {
                    entity: id,
                    cell: None,
                    run: 1,
                    line: None,
                    plain: false,
                    area: own,
                    one_way: collider.one_way,
                    layers: collider.layers,
                });
            }
        }
        Shape::Tiles => {
            let Some(map) = &entity.tiles else {
                return;
            };
            let [w, h] = cell_size(map, per_unit);
            // The cells under the area, as the map sees it.
            let [[x0, y0], [x1, y1]] = area;
            let local = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]].map(|p| placed.into_local(p));
            let fold = |n: usize, f: fn(f32, f32) -> f32| {
                local.iter().map(|p| p[n]).reduce(f).unwrap_or(0.0)
            };
            // No cell is painted past the farthest, so none is looked for.
            let far = crate::tiles::FARTHEST as f32 + 1.0;
            let cell =
                |v: f32, side: f32| (v / side.max(f32::EPSILON)).floor().clamp(-far, far) as i32;
            let from = (cell(fold(0, f32::min), w), cell(fold(1, f32::min), h));
            let to = (cell(fold(0, f32::max), w), cell(fold(1, f32::max), h));
            let within =
                |at: (i32, i32)| (from.0..=to.0).contains(&at.0) && (from.1..=to.1).contains(&at.1);
            // Whole solid cells side by side in a row are one box, on a map
            // standing upright (a turned map's boxes would grow round the
            // turn): fewer, bigger things to collide with.
            let upright = placed.rotation == 0.0;
            // The run being gathered: its first cell and how far it reaches.
            let mut run: Option<((i32, i32), i32)> = None;
            let from_above = |tile: Option<&crate::tiles::Tile>| {
                collider.one_way || tile.is_some_and(|t| t.one_way)
            };
            let layers = collider.layers;
            let close_run = |found: &mut Vec<Block>, (start, last): ((i32, i32), i32)| {
                let one_way = from_above(map.get(start).and_then(|name| map.tile(name)));
                let own = around(
                    placed,
                    [
                        [start.0 as f32 * w, start.1 as f32 * h],
                        [(last as f32 + 1.0) * w, (start.1 as f32 + 1.0) * h],
                    ],
                );
                if meet(&own, &area) {
                    found.push(Block {
                        entity: id,
                        cell: Some(start),
                        run: last - start.0 + 1,
                        line: None,
                        plain: true,
                        area: own,
                        one_way,
                        layers,
                    });
                }
            };
            let mut push = |at: (i32, i32)| {
                // A floor: named on the collider, or a tile that isn't solid.
                if map.get(at).is_some_and(|tile| {
                    collider.walked_over.iter().any(|w| w == tile)
                        || map.tile(tile).is_some_and(|t| !t.solid)
                }) {
                    return;
                }
                // A tile with an outline: its body as a box, its slopes and
                // tops as lines walked on.
                if let Some(tile) = map.get(at).and_then(|name| map.tile(name))
                    && tile.outline.len() >= 3
                {
                    // Moved with its picture by its pivot.
                    let [nx, ny] = map.nudge(tile);
                    let mut line = 0;
                    for outline in tile.outlines() {
                        let outline: Vec<[f32; 2]> =
                            outline.iter().map(|p| [p[0] + nx, p[1] + ny]).collect();
                        let outline = map.turn(at).outline(outline, map.cell);
                        let parts = crate::tiles::outline_collision(&outline, map.cell);
                        let in_map =
                            |p: [f32; 2]| [(at.0 as f32 + p[0]) * w, (at.1 as f32 + p[1]) * h];
                        if let Some([low, high]) = parts.body {
                            let own = around(placed, [in_map(low), in_map(high)]);
                            if meet(&own, &area) {
                                found.push(Block {
                                    entity: id,
                                    cell: Some(at),
                                    run: 1,
                                    line: None,
                                    plain: true,
                                    area: own,
                                    one_way: from_above(Some(tile)),
                                    layers: collider.layers,
                                });
                            }
                        }
                        for [a, b] in parts.lines {
                            let n = line;
                            line += 1;
                            let [a, b] =
                                [a, b].map(|p| placed.then(&Transform::at(in_map(p))).position);
                            if piece_meets(a, b, &area) {
                                found.push(Block {
                                    entity: id,
                                    cell: Some(at),
                                    run: 1,
                                    line: Some((n, [a, b])),
                                    plain: true,
                                    area: piece_area(a, b),
                                    one_way: true,
                                    layers: collider.layers,
                                });
                            }
                        }
                    }
                    return;
                }
                match &mut run {
                    Some((start, last))
                        if upright
                            && start.1 == at.1
                            && *last + 1 == at.0
                            && from_above(map.get(*start).and_then(|name| map.tile(name)))
                                == from_above(map.get(at).and_then(|name| map.tile(name))) =>
                    {
                        *last = at.0;
                    }
                    _ => {
                        if let Some(done) = run.replace((at, at.0)) {
                            close_run(found, done);
                        }
                    }
                }
            };
            let many = (i64::from(to.0) - i64::from(from.0) + 1)
                * (i64::from(to.1) - i64::from(from.1) + 1);
            if many > MOST_CELLS_LOOKED_AT {
                let cells: Vec<(i32, i32)> = map
                    .cells_in_chunks(|low, high| {
                        low.0 <= to.0 && from.0 <= high.0 && low.1 <= to.1 && from.1 <= high.1
                    })
                    .map(|(at, _)| at)
                    .filter(|at| within(*at))
                    .collect();
                let mut cells = cells;
                cells.sort_unstable_by_key(|at| (at.1, at.0));
                cells.into_iter().for_each(&mut push);
            } else {
                for y in from.1..=to.1 {
                    for x in from.0..=to.0 {
                        if map.get((x, y)).is_some() {
                            push((x, y));
                        }
                    }
                }
            }
            if let Some(done) = run {
                close_run(found, done);
            }
        }
        Shape::Line { points } => {
            // Only the pieces passing through the area, so a point under a
            // hill's slope isn't counted as on it.
            let world = line_points(placed, points);
            for (n, w) in world.windows(2).enumerate() {
                if piece_meets(w[0], w[1], &area) {
                    found.push(Block {
                        entity: id,
                        cell: None,
                        run: 1,
                        line: Some((n, [w[0], w[1]])),
                        plain: true,
                        area: piece_area(w[0], w[1]),
                        one_way: true,
                        layers: collider.layers,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "colliders_tests.rs"]
mod tests;
