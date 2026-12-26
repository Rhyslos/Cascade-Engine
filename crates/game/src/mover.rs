//! Full movement: the mover for games with bodies in them. It keeps the
//! rules of `moving.rs` (across, then up or down; flat things held up by any
//! part of the feet, slopes by their middle) and asks them of real shapes:
//! turned boxes, round things, freeform hills and tiles with slopes, all
//! solid right through, with bodies among them.
//!
//! One move, in order: carried by what it stood on, out of what has moved
//! into it, across, along the ground, up or down, and then what's under and
//! beside it is remembered ([`Feet`]).
//!
//! It works in its own frame, where its up is up, so walking round a planet
//! is walking.

use crate::asking::Along;
use crate::bodies::Bodies;
use crate::body_ground::Solid;
use crate::colliders::{Block, Shape};
use crate::grid::{Area, around};
use crate::moving::{TOUCHING, Touched, height_at, level, meets};
use crate::tiles::TileMap;
use crate::world::{EntityId, Transform, World, length};
use physics::maths::{Turn, V2, v2};
use physics::shapes::Bit;
use std::collections::BTreeMap;

/// The farthest one move goes, in units.
const FARTHEST: f32 = 1.0e6;
/// A lip this low is walked over whatever its card says: a plank lying on
/// the ground, two tiles a hair apart.
const LIP: f32 = 0.13;
/// So many ticks unable to fall, it stands on what stops it.
const WEDGED: u8 = 3;
/// Further than this in one go isn't being carried, but put elsewhere.
const JUMP: f32 = 3.0;
/// A surface turned less than this from level is flat: the least its way out
/// goes up (five degrees).
const FLAT: f32 = 0.996_19;
/// Something seen from above that faces this much both ways is slanted, and
/// slid along.
const SLANTS: f32 = 0.02;
/// The most a body beside it moves it out of itself, in units a move.
const EASED: f32 = 0.15;
/// How many moves it may be stuck in something before it's crushed.
const STUCK: u8 = 3;

/// What full movement remembers about each entity between its moves.
pub(crate) type AllFeet = BTreeMap<EntityId, Feet>;

/// What full movement remembers about one entity.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Feet {
    /// The one-way things it's dropping through until it's clear of them.
    dropping: Vec<Piece>,
    /// What it stands on.
    pub(crate) on: Option<Footing>,
    /// What it holds on to, which takes it along until it stands on
    /// something or lets go.
    pub(crate) holds: Option<Footing>,
    /// How fast what it stands on last carried it, in units a second.
    pub(crate) carried: [f32; 2],
    /// How many moves in a row it's been stuck in something.
    stuck: u8,
    /// Ticks in a row that it couldn't fall, though nothing it could stand on
    /// was under it: down between two steep things.
    wedged: u8,
    /// What it's passing through until it's clear, having been crushed by it.
    through: Vec<EntityId>,
    /// What stopped it last: beside it, and which way that faces.
    pub(crate) wall: Option<(EntityId, [f32; 2])>,
    /// And over it.
    pub(crate) ceiling: Option<(EntityId, [f32; 2])>,
    /// The body it's pushing.
    pub(crate) pushing: Option<EntityId>,
    /// How fast it wanted to go in its last move, in units a second.
    pub(crate) wanted: [f32; 2],
    /// What crushed it in its last move.
    pub(crate) crushed: Option<EntityId>,
}

/// What something stands on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Footing {
    /// Whose collider: a child's, for a part of a body.
    pub(crate) entity: EntityId,
    /// The cell of its tile map, for a tile.
    pub(crate) cell: Option<(i32, i32)>,
    /// Which way it faces there.
    pub(crate) normal: [f32; 2],
    /// Where it was stood on, in the world.
    pub(crate) at: [f32; 2],
    /// The same place, as its entity sees it.
    local: [f32; 2],
    /// Whether it takes along what stands on it.
    carries: bool,
    /// How fast its surface goes along, to the right as it's stood on.
    along: f32,
    /// How well it grips.
    pub(crate) grip: f32,
}

impl Footing {
    /// Held on to at `at` in the world, `local` as `entity` sees it.
    pub(crate) fn held(entity: EntityId, at: [f32; 2], local: [f32; 2]) -> Self {
        Self {
            entity,
            cell: None,
            normal: [0.0, 1.0],
            at,
            local,
            carries: true,
            along: 0.0,
            grip: 1.0,
        }
    }
}

/// Which thing, to tell it again: its entity, its cell's row and its line's
/// piece.
type Piece = (EntityId, Option<i32>, Option<usize>);

/// Something near that may be in the way.
#[derive(Debug, Clone)]
pub(crate) struct Thing {
    pub(crate) entity: EntityId,
    /// Its cell, for a tile: the first of `run` side by side.
    pub(crate) cell: Option<(i32, i32)>,
    pub(crate) run: i32,
    pub(crate) form: Form,
    pub(crate) one_way: bool,
    /// A body that falls: it's pushed, not walked into as a wall is.
    loose: bool,
    /// It moves, so it may have moved into the mover.
    moves: bool,
    /// How far something solid only from above has just come up, in the
    /// mover's frame.
    rose: f32,
}

/// What a thing is shaped like, in the mover's frame.
#[derive(Debug, Clone)]
pub(crate) enum Form {
    /// An upright box.
    Area(Area),
    /// Anything else with an inside, one plain piece of it.
    Bit(Bit),
    /// A piece of a line, and which.
    Line(usize, [[f32; 2]; 2]),
}

impl Thing {
    /// A plain thing of `entity`'s shaped like `form`.
    pub(crate) fn of(entity: EntityId, form: Form) -> Self {
        Self {
            entity,
            cell: None,
            run: 1,
            form,
            one_way: false,
            loose: false,
            moves: false,
            rose: 0.0,
        }
    }

    fn piece(&self) -> Piece {
        let line = match &self.form {
            Form::Line(n, _) => Some(*n),
            _ => None,
        };
        (self.entity, self.cell.map(|c| c.1), line)
    }

    fn is_line(&self) -> bool {
        matches!(self.form, Form::Line(..))
    }

    /// Whether it meets the box `area`, touching it counting.
    fn meets_area(&self, area: &Area) -> bool {
        match &self.form {
            Form::Area(own) => crate::grid::meet(own, area),
            Form::Line(_, [a, b]) => crate::colliders::piece_meets(*a, *b, area),
            Form::Bit(bit) => {
                physics::reaching::apart(bit, &Bit::plain(&corners_of(area))).far <= 0.0
            }
        }
    }

    /// The box round it.
    fn area(&self) -> Area {
        match &self.form {
            Form::Area(area) => *area,
            Form::Bit(bit) => {
                let bounds = physics::reaching::swept_bounds(bit, V2::ZERO);
                [bounds.low.into(), bounds.high.into()]
            }
            Form::Line(_, [a, b]) => [
                [a[0].min(b[0]), a[1].min(b[1])],
                [a[0].max(b[0]), a[1].max(b[1])],
            ],
        }
    }
}

/// The mover's own shape, in its frame.
#[derive(Debug, Clone, Copy)]
struct Own {
    /// The box round it.
    area: Area,
    /// How round its corners are: a pill's or a circle's all the way.
    round: f32,
}

impl Own {
    fn middle(&self) -> f32 {
        (self.area[0][0] + self.area[1][0]) / 2.0
    }

    fn feet(&self) -> f32 {
        self.area[0][1]
    }

    /// The part of it along `axis` (0 across, 1 up) that isn't round.
    fn band(&self, axis: usize) -> [f32; 2] {
        let (low, high) = (self.area[0][axis], self.area[1][axis]);
        let round = self.round.min((high - low) / 2.0);
        [low + round, high - round]
    }

    fn move_by(&mut self, by: [f32; 2]) {
        for corner in &mut self.area {
            corner[0] += by[0];
            corner[1] += by[1];
        }
    }

    /// The part of it that never goes into anything: it all, but for the
    /// corners of its feet, which a slope it can walk may reach into as its
    /// middle stands on it.
    fn core(&self, ways: &Ways) -> Bit {
        let [[left, right], [low, high]] = [self.band(0), self.band(1)];
        let half = (right - left) / 2.0;
        if half <= TOUCHING || ways.flat {
            return self.bit();
        }
        let raised = (low + half * ways.rise).min(high);
        let foot = v2(self.middle(), low);
        let head = [v2(right, high), v2(left, high)];
        let bit = if raised < high {
            Bit::plain(&[foot, v2(right, raised), head[0], head[1], v2(left, raised)])
        } else {
            Bit::plain(&[foot, head[0], head[1]])
        };
        bit.rounder(self.round)
    }

    /// It as the physics knows shapes.
    fn bit(&self) -> Bit {
        let [low, high] = [self.band(0), self.band(1)];
        let size = v2(low[1] - low[0], high[1] - high[0]);
        let middle = v2(low[0] + low[1], high[0] + high[1]) * 0.5;
        physics::shapes::Shape::Box {
            at: middle,
            size: size + v2(2.0, 2.0) * self.round,
            angle: 0.0,
            rounded: self.round,
        }
        .bits()
        .ok()
        .and_then(|bits| bits.first().copied())
        .unwrap_or_else(|| Bit::round(middle, TOUCHING))
    }
}

/// The far edge of the shape of `corners` and everything within `round` of
/// them, along `axis` (0 across, 1 up) the way `sign` says, looked at only
/// between `low` and `high` of the other axis: how far, and which way it
/// faces there.
fn edge(
    corners: &[V2],
    round: f32,
    axis: usize,
    sign: f32,
    [low, high]: [f32; 2],
) -> Option<(f32, V2)> {
    // As if looking for the top.
    let seen = |p: V2| {
        if axis == 1 {
            v2(p.x, p.y * sign)
        } else {
            v2(p.y, p.x * sign)
        }
    };
    let back = |v: V2| {
        if axis == 1 {
            v2(v.x, v.y * sign)
        } else {
            v2(v.y * sign, v.x)
        }
    };
    let mut best: Option<(f32, V2)> = None;
    let mut higher = |y: f32, out: V2| {
        let better = match best {
            None => true,
            // Of two as high (a corner), the more level one.
            Some((top, was)) => y > top + 1.0e-5 || (y > top - 1.0e-5 && out.y > was.y),
        };
        if better {
            let top = best.map_or(y, |(top, _)| top.max(y));
            best = Some((top, out));
        }
    };
    let count = corners.len();
    let sides = if count == 2 { 1 } else { count };
    for n in 0..sides {
        let (a, b) = (seen(corners[n]), seen(corners[(n + 1) % count]));
        if count > 1 {
            let (along, long) = (b - a).direction();
            if long > 0.0 {
                let mut out = along.right();
                // Looked at mirrored, or from a line's other side.
                let middle = corners.iter().fold(V2::ZERO, |sum, p| sum + seen(*p));
                let inward = middle * (1.0 / count as f32) - a;
                if (count == 2 && out.y < 0.0) || (count > 2 && out.dot(inward) > 0.0) {
                    out = -out;
                }
                if out.y > 1.0e-6 {
                    let (p, q) = (a + out * round, b + out * round);
                    let (p, q) = if p.x <= q.x { (p, q) } else { (q, p) };
                    let (from, to) = (p.x.max(low), q.x.min(high));
                    if from <= to {
                        let at = |x: f32| {
                            if q.x - p.x <= 0.0 {
                                p.y.max(q.y)
                            } else {
                                p.y + (q.y - p.y) * ((x - p.x) / (q.x - p.x))
                            }
                        };
                        higher(at(from), out);
                        higher(at(to), out);
                    }
                }
            }
        }
        if round > 0.0 {
            for corner in [a, b] {
                let off = corner.x.clamp(low, high) - corner.x;
                if off.abs() <= round {
                    let up = (round * round - off * off).max(0.0).sqrt();
                    higher(corner.y + up, v2(off, up) * (1.0 / round));
                }
            }
        }
    }
    best.map(|(far, out)| (far * sign, back(out)))
}

/// Whether the shape of `corners` and everything within `round` of them has
/// a corner at `at` across and `height` up.
fn is_corner(corners: &[V2], round: f32, at: f32, height: f32) -> bool {
    round == 0.0
        && corners
            .iter()
            .any(|c| (c.x - at).abs() <= 2.0 * TOUCHING && (c.y - height).abs() <= 4.0 * TOUCHING)
}

/// Where the top of the shape of `corners` and everything within `round` of
/// them becomes too steep to walk, nearest to `middle` on the side that rises
/// from it (`way` is the way across the steep part faces): across, and up.
fn brink(corners: &[V2], round: f32, ways: &Ways, way: f32, middle: f32) -> Option<[f32; 2]> {
    let sign = if way < 0.0 { -1.0 } else { 1.0 };
    let steep = (1.0 - ways.walkable * ways.walkable).max(0.0).sqrt();
    corners
        .iter()
        .map(|c| *c + v2(sign * steep, ways.walkable) * round)
        .filter(|p| (middle - p.x) * sign >= -TOUCHING)
        .filter(|p| {
            edge(corners, round, 1, 1.0, [p.x, p.x]).is_some_and(|(top, _)| top <= p.y + TOUCHING)
        })
        .min_by(|a, b| (middle - a.x).abs().total_cmp(&(middle - b.x).abs()))
        .map(|p| [p.x, p.y])
}

/// Where the shape of `corners` and everything within `round` of them starts
/// and ends across.
fn across(corners: &[V2], round: f32) -> [f32; 2] {
    let (low, high) = corners
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), p| {
            (low.min(p.x), high.max(p.x))
        });
    [low - round, high + round]
}

/// What would hold the mover up, of one thing.
#[derive(Debug, Clone, Copy)]
struct Hold {
    /// How high its feet would be.
    height: f32,
    /// Which way it faces there.
    out: V2,
    /// Where across.
    at: f32,
    kind: Holds,
}

/// How a thing holds something up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holds {
    /// Level, under any part of the feet.
    Flat,
    /// Under the middle of the feet.
    Middle,
    /// A corner or a slope under one side of the feet only: when nothing
    /// under their middle is near.
    Side,
}

impl Thing {
    /// How it would hold `own` up, wherever `own` is above or below it.
    fn hold(&self, own: &Own, ways: &Ways) -> Option<Hold> {
        let middle = own.middle();
        let (corners, round) = match &self.form {
            Form::Line(_, piece) => {
                let height = height_at(*piece, middle)?;
                let way = V2::from(piece[1]) - V2::from(piece[0]);
                let out = way.direction().0.left();
                return Some(Hold {
                    height,
                    out: if out.y < 0.0 { -out } else { out },
                    at: middle,
                    kind: Holds::Middle,
                });
            }
            Form::Area(area) if own.round == 0.0 => {
                return meets(area, &own.area, 0).then(|| Hold {
                    height: area[1][1],
                    out: v2(0.0, 1.0),
                    at: middle.clamp(area[0][0], area[1][0]),
                    kind: Holds::Flat,
                });
            }
            Form::Area(area) => (&corners_of(area)[..], own.round),
            Form::Bit(bit) => (bit.corners(), bit.radius() + own.round),
        };
        let [low, high] = own.band(0);
        let slack = TOUCHING.min((high - low) / 2.0);
        let (top, out) = edge(corners, round, 1, 1.0, [low + slack, high - slack])?;
        let height = top - own.round;
        if out.y >= FLAT {
            let [from, to] = across(corners, round);
            // Where it's highest, if it isn't quite level.
            let at = if out.x < -1.0e-5 {
                high
            } else if out.x > 1.0e-5 {
                low
            } else {
                middle
            };
            return Some(Hold {
                height,
                out,
                at: at.clamp(from, to),
                kind: Holds::Flat,
            });
        }
        if let Some((top, out)) = edge(corners, round, 1, 1.0, [middle, middle]) {
            // Past the edge of its top, over a side too steep to walk: held by
            // that edge while it's still under the feet.
            if out.y < ways.walkable
                && let Some([at, brink]) = brink(corners, round, ways, out.x, middle)
                && at >= low
                && at <= high
                && own.feet() >= brink - own.round - TOUCHING
            {
                return Some(Hold {
                    height: brink - own.round,
                    out: v2(0.0, 1.0),
                    at,
                    kind: Holds::Side,
                });
            }
            return Some(Hold {
                height: top - own.round,
                out,
                at: middle,
                kind: Holds::Middle,
            });
        }
        // From above, at its highest under the feet; from lower, as when their
        // middle has just gone past its end, where it ends.
        let [from, to] = across(corners, round);
        let end = middle.clamp(from + slack, (to - slack).max(from + slack));
        let (height, out) = if own.feet() >= height - TOUCHING {
            (height, out)
        } else {
            let (top, out) = edge(corners, round, 1, 1.0, [end, end])?;
            (top - own.round, out)
        };
        if out.y < ways.walkable && !is_corner(corners, round, end, height + own.round) {
            return None;
        }
        Some(Hold {
            height,
            out,
            at: end,
            kind: Holds::Side,
        })
    }

    /// Its top under any part of `own`: how high the mover's feet could be, and
    /// which way it faces.
    fn top_side(&self, own: &Own) -> Option<(f32, V2)> {
        let (corners, round) = match &self.form {
            Form::Line(..) => return None,
            Form::Area(area) if own.round == 0.0 => {
                return meets(area, &own.area, 0).then(|| (area[1][1], v2(0.0, 1.0)));
            }
            Form::Area(area) => (&corners_of(area)[..], own.round),
            Form::Bit(bit) => (bit.corners(), bit.radius() + own.round),
        };
        let [low, high] = own.band(0);
        let slack = TOUCHING.min((high - low) / 2.0);
        let (top, out) = edge(corners, round, 1, 1.0, [low + slack, high - slack])?;
        Some((top - own.round, out))
    }

    /// Its underside over `own`: how high the mover's top could be, and which
    /// way it faces.
    fn under_side(&self, own: &Own) -> Option<(f32, V2)> {
        let (corners, round) = match &self.form {
            Form::Line(..) => return None,
            Form::Area(area) if own.round == 0.0 => {
                return meets(area, &own.area, 0).then(|| (area[0][1], v2(0.0, -1.0)));
            }
            Form::Area(area) => (&corners_of(area)[..], own.round),
            Form::Bit(bit) => (bit.corners(), bit.radius() + own.round),
        };
        let [low, high] = own.band(0);
        let slack = TOUCHING.min((high - low) / 2.0);
        let (low, out) = edge(corners, round, 1, -1.0, [low + slack, high - slack])?;
        Some((low + own.round, out))
    }

    /// Its side in the way of `own` going across, to the right if `right`:
    /// where the mover's own side would touch it, and which way it faces.
    fn side(&self, own: &Own, right: bool) -> Option<(f32, V2)> {
        let sign = if right { -1.0 } else { 1.0 };
        let (corners, round) = match &self.form {
            Form::Line(..) => return None,
            Form::Area(area) if own.round == 0.0 => {
                let at = if right { area[0][0] } else { area[1][0] };
                return meets(area, &own.area, 1).then(|| (at, v2(sign, 0.0)));
            }
            Form::Area(area) => (&corners_of(area)[..], own.round),
            Form::Bit(bit) => (bit.corners(), bit.radius() + own.round),
        };
        let [low, high] = own.band(1);
        let slack = TOUCHING.min((high - low) / 2.0);
        let (at, out) = edge(corners, round, 0, sign, [low + slack, high - slack])?;
        Some((at - sign * own.round, out))
    }
}

/// The corners of a box, going round.
fn corners_of([low, high]: &Area) -> [V2; 4] {
    [
        v2(low[0], low[1]),
        v2(high[0], low[1]),
        v2(high[0], high[1]),
        v2(low[0], high[1]),
    ]
}

/// The mover's frame: the world as it sees it, its up up.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    at: [f32; 2],
    turn: Option<Turn>,
}

impl Frame {
    fn see(&self, p: [f32; 2]) -> [f32; 2] {
        if self.turn.is_none() {
            return p;
        }
        let [x, y] = self.see_way([p[0] - self.at[0], p[1] - self.at[1]]);
        [self.at[0] + x, self.at[1] + y]
    }

    /// The place in the world of `p` in the frame.
    fn back(&self, p: [f32; 2]) -> [f32; 2] {
        if self.turn.is_none() {
            return p;
        }
        let [x, y] = self.back_way([p[0] - self.at[0], p[1] - self.at[1]]);
        [self.at[0] + x, self.at[1] + y]
    }

    fn see_way(&self, way: [f32; 2]) -> [f32; 2] {
        self.turn.map_or(way, |turn| turn.back(way.into()).into())
    }

    fn back_way(&self, way: [f32; 2]) -> [f32; 2] {
        self.turn.map_or(way, |turn| turn.turn(way.into()).into())
    }

    /// The upright box of the world round `area` of the frame.
    fn back_area(&self, area: Area) -> Area {
        let Some(turn) = self.turn else {
            return area;
        };
        let placed = Transform {
            rotation: turn.angle(),
            ..Transform::at(self.at)
        };
        let local = area.map(|p| [p[0] - self.at[0], p[1] - self.at[1]]);
        around(&placed, local)
    }
}

/// How a mover moves, from its character's card or as made.
#[derive(Debug, Clone, Copy)]
struct Ways {
    /// How far up a slope it can walk rises for each unit across.
    rise: f32,
    /// The least a walkable surface's way out goes up.
    walkable: f32,
    /// How high a step it climbs, over a lip.
    climbs: f32,
    /// As fast along a slope as on level ground.
    even: bool,
    /// Seen from above: nothing holds it up, and every way is across.
    flat: bool,
    /// Sent somewhere, it passes others who walk about.
    sent: bool,
}

impl World {
    /// Moves `id` by `by` as [`World::move_by`] does, by full movement.
    pub(crate) fn go_by(&mut self, id: EntityId, by: [f32; 2], per_unit: f32) -> Option<Touched> {
        if self.get(id)?.character.is_none() {
            self.bodies.walked(id);
        }
        let sane = |v: f32| {
            if v.is_finite() {
                v.clamp(-FARTHEST, FARTHEST)
            } else {
                0.0
            }
        };
        let by = by.map(sane);
        let mut feet = self.feet.remove(&id).unwrap_or_default();
        feet.crushed = None;
        let shift = self.carry_of(&feet);
        let seconds = self.tick_seconds();
        feet.carried = shift.map(|v| v / seconds);
        let on = feet.holds.as_ref().or(feet.on.as_ref());
        let carrier = on.filter(|on| on.carries).map(|on| on.entity);
        let mut going = Going::new(self, id, by, shift, carrier, per_unit)?;
        if shift != [0.0, 0.0] {
            let carrier = on.map(|on| on.entity);
            going.go(&feet, going.frame.see_way(shift), carrier);
        }
        going.get_out(&mut feet);
        feet.crushed = feet.crushed.map(|by| Bodies::owner(self, by));
        let wanted = going.frame.see_way(by);
        let mut touched = going.go(&feet, wanted, None);
        feet.wanted = by.map(|v| v / seconds);
        feet.on = going.footing(self, &feet, per_unit);
        // Down between two steep things and not falling, it stands as well.
        let still = going.gone.iter().all(|v| v.abs() < TOUCHING);
        let stays = wanted[1] < 0.0 && still && going.gone[1] > wanted[1] * 0.5;
        let wedged = stays && feet.on.is_none() && !going.ways.flat;
        feet.wedged = if wedged {
            (feet.wedged + 1).min(WEDGED)
        } else {
            0
        };
        touched.ground =
            feet.on.is_some() || feet.wedged >= WEDGED || (going.ways.flat && touched.ground);
        if going.ways.flat
            && feet
                .on
                .as_ref()
                .is_some_and(|on| self.is_loose_body(Bodies::owner(self, on.entity)))
        {
            feet.on = None;
            touched.ground = false;
        }
        let outward = |out: V2| going.frame.back_way(out.into());
        feet.wall = going.wall.map(|(e, out)| (e, outward(out)));
        feet.ceiling = going.ceiling.map(|(e, out)| (e, outward(out)));
        feet.pushing = going.pushing.map(|on| Bodies::owner(self, on));
        touched.pushing = going.pushing.is_some();
        going.clear_of(&mut feet);
        let moved = going.moved();
        if moved != [0.0, 0.0] {
            let placed = self.world_transform(id)?;
            let to = [placed.position[0] + moved[0], placed.position[1] + moved[1]];
            let parent = self.get(id)?.parent();
            let local = match parent.and_then(|p| self.world_transform(p)) {
                Some(parent) => parent.into_local(to),
                None => to,
            };
            self.place_mut(id)?.position = local;
        }
        if let Some(held) = &mut feet.holds {
            // Held where it is now, wherever it climbed to.
            match (feet.on.is_some(), self.world_transform(held.entity)) {
                (false, Some(placed)) => {
                    held.at = self.world_transform(id)?.position;
                    held.local = placed.into_local(held.at);
                }
                _ => feet.holds = None,
            }
        }
        if feet != Feet::default() {
            self.feet.insert(id, feet);
        }
        Some(touched)
    }

    /// How far what `feet` stands on moved the place it's stood on since.
    fn carry_of(&self, feet: &Feet) -> [f32; 2] {
        let Some(on) = feet.holds.as_ref().or(feet.on.as_ref()) else {
            return [0.0, 0.0];
        };
        let mut shift = [0.0, 0.0];
        if on.carries
            && let Some(placed) = self.world_transform(on.entity)
        {
            let now = placed.then(&Transform::at(on.local)).position;
            shift = [now[0] - on.at[0], now[1] - on.at[1]];
            if !shift.iter().all(|v| v.is_finite()) || length(shift) > JUMP {
                shift = [0.0, 0.0];
            }
        }
        if on.along != 0.0 {
            let far = on.along * self.tick_seconds();
            shift = [shift[0] + on.normal[1] * far, shift[1] - on.normal[0] * far];
        }
        shift
    }

    /// Whether `id` moves as in a game seen from above: every way is across.
    pub(crate) fn is_flat(&self, id: EntityId) -> bool {
        let character = self.get(id).and_then(|e| e.character.as_deref());
        match character.filter(|c| c.on) {
            Some(character) => character.top_down,
            None => self.gravity.0 == [0.0, 0.0],
        }
    }

    /// Whether `id` is a body that falls and is on.
    pub(crate) fn is_loose_body(&self, id: EntityId) -> bool {
        self.get(id)
            .and_then(|e| e.body.as_deref())
            .is_some_and(crate::body::Body::is_loose)
    }
}

/// A move going on.
struct Going {
    frame: Frame,
    own: Own,
    /// How far it's gone, in its frame.
    gone: [f32; 2],
    ways: Ways,
    things: Vec<Thing>,
    wall: Option<(EntityId, V2)>,
    ceiling: Option<(EntityId, V2)>,
    pushing: Option<EntityId>,
}

impl Going {
    fn new(
        world: &mut World,
        id: EntityId,
        by: [f32; 2],
        shift: [f32; 2],
        carrier: Option<EntityId>,
        per_unit: f32,
    ) -> Option<Self> {
        let (placed, area, layers) = world.mover(id)?;
        let entity = world.get(id)?;
        let character = entity.character.as_deref();
        let steepest = character
            .and_then(|c| c.steepest)
            .unwrap_or_else(|| world.steepest_slope());
        let slope = Turn::by(steepest * (std::f32::consts::PI / 180.0));
        let ways = Ways {
            rise: slope.s / slope.c.max(1.0e-3),
            walkable: slope.c - 1.0e-4,
            climbs: character.map_or(0.0, |c| c.climbs),
            even: character.is_some_and(|c| c.even),
            flat: world.is_flat(id),
            sent: entity.walk.is_some(),
        };
        let turn = character
            .filter(|c| c.leans && placed.rotation != 0.0)
            .map(|_| Turn::by(placed.rotation));
        let round = match entity.blocking().map(|c| (&c.shape, c.rounded)) {
            Some((Shape::Circle { .. } | Shape::Pill { .. }, _)) => {
                ((area[1][0] - area[0][0]).min(area[1][1] - area[0][1])) / 2.0
            }
            Some((Shape::Box { .. }, rounded)) => rounded.max(0.0) * placed.scale.abs(),
            _ => 0.0,
        };
        let frame = Frame {
            at: placed.position,
            turn,
        };
        let own = Own { area, round };
        // Everything the whole move may come near: as far as it goes, up and
        // down the slopes it could walk that far, and the steps it climbs.
        let (by, shift) = (frame.see_way(by), frame.see_way(shift));
        let far = [0, 1].map(|n| by[n].abs() + shift[n].abs() + EASED);
        let slopes = far[0] * ways.rise + ways.climbs.max(LIP) + TOUCHING;
        let near = [
            [area[0][0] - far[0], area[0][1] - far[1] - slopes],
            [area[1][0] + far[0], area[1][1] + far[1] + slopes],
        ];
        let mut things = Vec::new();
        let near = Near {
            frame: Some(&frame),
            ..Near::area(near)
        };
        world.things_near(Some(id), layers, near, per_unit, &mut things);
        if ways.sent {
            things.retain(|t| !world.walks(t.entity));
        }
        // What carried it may have come up into it.
        for thing in &mut things {
            thing.moves |= carrier == Some(thing.entity);
        }
        Some(Self {
            frame,
            own,
            gone: [0.0, 0.0],
            ways,
            things,
            wall: None,
            ceiling: None,
            pushing: None,
        })
    }

    /// Whether `entity`, near, is a body that falls.
    fn is_loose(&self, entity: EntityId) -> bool {
        self.things.iter().any(|t| t.entity == entity && t.loose)
    }

    /// Moves it by `by`, in its frame.
    fn shift(&mut self, by: [f32; 2]) {
        self.own.move_by(by);
        self.gone = [self.gone[0] + by[0], self.gone[1] + by[1]];
    }

    /// How far it's moved, in the world.
    fn moved(&self) -> [f32; 2] {
        self.frame.back_way(self.gone)
    }

    /// Whether `thing` may be in the way at all.
    fn counts(&self, feet: &Feet, thing: &Thing, passing: Option<EntityId>) -> bool {
        Some(thing.entity) != passing
            && !feet.through.contains(&thing.entity)
            && !(thing.one_way && feet.dropping.contains(&thing.piece()))
    }

    /// What holds it up of what's within `reach` over and under its feet:
    /// the highest, those under its middle before those under a side.
    fn held(
        &self,
        own: &Own,
        low: f32,
        high: f32,
        counts: &dyn Fn(&Thing) -> bool,
    ) -> Option<(Hold, usize)> {
        let near = |h: &Hold| (low..=high).contains(&h.height);
        let holds: Vec<(Hold, usize)> = self
            .things
            .iter()
            .enumerate()
            .filter(|(_, t)| counts(t))
            .filter_map(|(n, t)| Some((t.hold(own, &self.ways)?, n)))
            .collect();
        let half = (own.area[1][0] - own.area[0][0]) / 2.0;
        // A side holds it only when nothing under its middle is about.
        let middle = holds
            .iter()
            .filter(|(h, _)| h.kind != Holds::Side)
            .filter(|(h, _)| h.height <= own.feet() + TOUCHING)
            .map(|(h, _)| h.height)
            .fold(f32::NEG_INFINITY, f32::max);
        let mut best: Option<(Hold, usize)> = None;
        for (hold, n) in holds.into_iter().filter(|(h, _)| near(h)) {
            if hold.kind == Holds::Side && middle >= hold.height - half * self.ways.rise - TOUCHING
            {
                continue;
            }
            if best.as_ref().is_none_or(|(b, _)| {
                hold.height > b.height
                    || (hold.height == b.height && hold.kind == Holds::Flat && b.kind != hold.kind)
            }) {
                best = Some((hold, n));
            }
        }
        best
    }

    /// Goes by `by`, in its frame, as far as what's in the way lets it.
    fn go(&mut self, feet: &Feet, by: [f32; 2], passing: Option<EntityId>) -> Touched {
        if self.ways.flat {
            return self.go_flat(feet, by, passing);
        }
        let mut touched = Touched::default();
        let own = self.own;
        let (began, gone) = (self.own, self.gone);
        let at = own.feet();
        let standing = {
            let counts = |t: &Thing| self.counts(feet, t, passing);
            let near = [at - TOUCHING, at + TOUCHING];
            self.held(&own, near[0], near[1], &counts)
        };
        let walking = by[1] <= 0.0 && standing.is_some();
        // Across.
        let mut dx = by[0];
        if self.ways.even
            && walking
            && let Some((hold, _)) = standing
        {
            dx *= hold.out.y.clamp(0.2, 1.0);
        }
        let wanted = dx;
        let mut met = self.room(&own, feet, passing, standing.filter(|_| walking), dx);
        let mut stepped = false;
        if let Some((room, ..)) = met {
            // A step it climbs, if it goes further from that much higher.
            let up = self.step_up(&own, feet, passing, wanted, room, walking);
            stepped = up.is_some();
            if let Some((higher, further)) = up {
                self.shift([0.0, higher]);
                dx = further;
                met = None;
            } else {
                dx = room;
            }
        }
        // Along the ground, or up out of a slope it goes into.
        let mut dy = by[1];
        if dx != 0.0 {
            let mut there = self.own;
            there.move_by([dx, 0.0]);
            let reach = dx.abs() * self.ways.rise + TOUCHING;
            let feet_at = self.own.feet();
            let counts = |t: &Thing| self.counts(feet, t, passing);
            let solid = |t: &Thing| counts(t) && (walking || (!t.is_line() && !t.one_way));
            let steep = self.rises_steeply(&own, &there, &solid, reach);
            if let Some((entity, out)) = steep {
                dx = 0.0;
                met = Some((0.0, entity, out, false));
            } else {
                let from_slope = walking && standing.is_some_and(|(h, _)| h.out.y < 1.0);
                let middle = |t: &Thing| {
                    let Some(hold) = t.hold(&there, &self.ways).filter(|_| solid(t)) else {
                        return false;
                    };
                    match (hold.kind, &t.form) {
                        // A level top its middle comes over: a little higher,
                        // where a slope led onto it, or lower, off a slope.
                        (Holds::Flat, Form::Area(_)) => from_slope && hold.at == there.middle(),
                        (kind, _) => kind != Holds::Side,
                    }
                };
                let low = if walking { feet_at - reach } else { feet_at };
                if let Some((hold, _)) = self.held(&there, low, feet_at + reach, &middle)
                    && (walking || hold.height > feet_at)
                {
                    let up = hold.height - feet_at;
                    let head = self.head_room(&there, feet, passing);
                    if let Some((_, entity, out)) = head.filter(|(room, ..)| *room < up - TOUCHING)
                    {
                        // No room to rise as the slope does: that's as far as
                        // it goes.
                        dx = 0.0;
                        met = Some((0.0, entity, out, false));
                    } else {
                        dy = if walking { up } else { dy.max(up) };
                    }
                }
            }
        }
        if let Some((_, entity, out, loose)) = met {
            if loose {
                self.pushing = Some(entity);
            } else {
                touched.wall = true;
                self.wall = Some((entity, out));
            }
        }
        self.shift([dx, 0.0]);
        // Up or down.
        let own = self.own;
        if dy > 0.0 {
            if let Some((room, entity, out)) = self.head_room(&own, feet, passing)
                && room < dy
            {
                dy = room;
                touched.ceiling = true;
                self.ceiling = Some((entity, out));
            }
        } else if dy < 0.0 {
            let counts = |t: &Thing| self.counts(feet, t, passing);
            let feet_at = own.feet();
            // It stays on a body that gives under it, as on a hanging bridge,
            // and comes down onto what it stepped on.
            let gives = feet.on.as_ref().is_some_and(|on| self.is_loose(on.entity));
            let stays = gives || stepped;
            let low = feet_at + if stays { dy.min(-LIP) } else { dy };
            if let Some((hold, _)) = self.held(&own, low, feet_at + TOUCHING, &counts) {
                dy = if stays {
                    hold.height - feet_at
                } else {
                    dy.max(hold.height - feet_at)
                };
            }
        }
        self.shift([0.0, dy]);
        if self.settle(feet, passing, began, gone) {
            touched.wall |= by[0] != 0.0;
        }
        touched
    }

    /// Goes by `by` as in a game seen from above, every way alike: as far as
    /// what's in the way lets it, and on along the side of what's slanted or
    /// round.
    fn go_flat(&mut self, feet: &Feet, by: [f32; 2], passing: Option<EntityId>) -> Touched {
        let (began, gone) = (self.own, self.gone);
        let (mut touched, slants) = self.go_straight(feet, by, passing);
        let went = [0, 1].map(|n| self.gone[n] - gone[n]);
        let left = V2::from(by) - V2::from(went);
        if let Some(out) = slants.filter(|out| left.dot(*out) < 0.0) {
            let along = left - out * left.dot(out);
            if along.length() > TOUCHING {
                let before = self.gone;
                let kept = (self.wall, self.ceiling, self.pushing);
                // Away from it first, or it'd only be stopped again.
                for way in [[0.0, along.y], [along.x, 0.0], [0.0, along.y]] {
                    let more = [0, 1].map(|n| {
                        let went = self.gone[n] - before[n];
                        if way[n] == 0.0 { 0.0 } else { way[n] - went }
                    });
                    self.go_straight(feet, more, passing);
                }
                (self.wall, self.ceiling, self.pushing) = kept;
                let on = [0, 1].map(|n| self.gone[n] - before[n]);
                touched.slid = length(on) > TOUCHING;
            }
        }
        self.settle(feet, passing, began, gone);
        touched
    }

    /// Goes by `by` across and then up or down, every way alike, and what it
    /// touched: and which way the last thing that stopped it faces, if that's
    /// neither across nor up.
    fn go_straight(
        &mut self,
        feet: &Feet,
        by: [f32; 2],
        passing: Option<EntityId>,
    ) -> (Touched, Option<V2>) {
        let mut touched = Touched::default();
        let mut slants = None;
        let mut stopped = |out: V2| {
            if out.x.abs() > SLANTS && out.y.abs() > SLANTS {
                slants = Some(out);
            }
        };
        let [mut dx, mut dy] = by;
        if let Some((room, entity, out, loose)) = self.room(&self.own, feet, passing, None, dx) {
            dx = room;
            if loose {
                self.pushing = Some(entity);
            } else {
                touched.wall = true;
                self.wall = Some((entity, out));
                stopped(out);
            }
        }
        self.shift([dx, 0.0]);
        let own = self.own;
        if dy > 0.0 {
            if let Some((room, entity, out)) = self.head_room(&own, feet, passing)
                && room < dy
            {
                dy = room;
                if self.is_loose(entity) {
                    self.pushing = Some(entity);
                } else {
                    touched.ceiling = true;
                    self.ceiling = Some((entity, out));
                    stopped(out);
                }
            }
        } else if dy < 0.0
            && let Some((room, entity, out)) = self.foot_room(&own, feet, passing)
            && room > dy
        {
            dy = room;
            if self.is_loose(entity) {
                self.pushing = Some(entity);
            } else {
                touched.ground = true;
                stopped(out);
            }
        }
        self.shift([0.0, dy]);
        (touched, slants)
    }

    /// How far down `own` can go before something's right under any part of
    /// it, under 0, what, and which way that faces.
    fn foot_room(
        &self,
        own: &Own,
        feet: &Feet,
        passing: Option<EntityId>,
    ) -> Option<(f32, EntityId, V2)> {
        let at = own.feet();
        self.things
            .iter()
            .filter(|t| self.counts(feet, t, passing))
            .filter_map(|t| {
                let (height, out) = if t.one_way {
                    t.hold(own, &self.ways).map(|h| (h.height, h.out))?
                } else {
                    t.top_side(own)?
                };
                (height <= at + TOUCHING).then(|| ((height - at).min(0.0), t.entity, out))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// How far up `own` can go before something is over it, what, and which
    /// way that faces.
    fn head_room(
        &self,
        own: &Own,
        feet: &Feet,
        passing: Option<EntityId>,
    ) -> Option<(f32, EntityId, V2)> {
        let top = own.area[1][1];
        self.things
            .iter()
            .filter(|t| !t.one_way && self.counts(feet, t, passing))
            .filter_map(|t| {
                let (under, out) = t.under_side(own)?;
                (under >= top - TOUCHING).then(|| ((under - top).max(0.0), t.entity, out))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Takes it out of anything it has gone into since it was at `start`, the
    /// shortest way: down beside something steep it slides, and where there's
    /// no way out it stays where it was. Whether it had to stay.
    fn settle(
        &mut self,
        feet: &Feet,
        passing: Option<EntityId>,
        start: Own,
        gone: [f32; 2],
    ) -> bool {
        let deep = |own: &Own, thing: &Thing| {
            if thing.one_way || !self.counts(feet, thing, passing) {
                return None;
            }
            let bit = match &thing.form {
                Form::Bit(bit) => *bit,
                // Its box against another needs no more than the rules.
                Form::Area(area) if own.round > 0.0 => Bit::plain(&corners_of(area)),
                _ => return None,
            };
            let apart = physics::reaching::apart(&bit, &own.core(&self.ways));
            (apart.far < -TOUCHING).then_some(apart)
        };
        if !self.things.iter().any(|t| deep(&self.own, t).is_some()) {
            return false;
        }
        // What it was in already doesn't hold it.
        let new: Vec<usize> = (0..self.things.len())
            .filter(|n| deep(&start, &self.things[*n]).is_none())
            .collect();
        let mut own = self.own;
        let mut by = V2::ZERO;
        for _ in 0..6 {
            let deepest = new
                .iter()
                .filter_map(|n| deep(&own, &self.things[*n]))
                .min_by(|a, b| a.far.total_cmp(&b.far));
            let Some(apart) = deepest else {
                break;
            };
            let out = apart.way * -apart.far;
            by += out;
            own.move_by(out.into());
        }
        // It mustn't have gone into something else on its way out.
        let is_out = new.iter().all(|n| deep(&own, &self.things[*n]).is_none())
            && self.things.iter().all(|t| match &t.form {
                Form::Area(area)
                    if own.round == 0.0 && !t.one_way && self.counts(feet, t, passing) =>
                {
                    !(level(area, &own.area, 0) && level(area, &own.area, 1))
                        || (level(area, &start.area, 0) && level(area, &start.area, 1))
                }
                _ => true,
            });
        if is_out {
            self.shift(by.into());
            return false;
        }
        self.own = start;
        self.gone = gone;
        true
    }

    /// How far across it must go to be out of `thing`, the shorter way.
    fn aside(&self, thing: &Thing) -> Option<f32> {
        let [low, high] = self.own.area;
        let right = thing.side(&self.own, true).map(|(x, _)| x - high[0]);
        let left = thing.side(&self.own, false).map(|(x, _)| x - low[0]);
        right
            .into_iter()
            .chain(left)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
    }

    /// How far across by `dx` it can go before something stops it, what does,
    /// which way that faces and whether it's a body to push: none if nothing.
    fn room(
        &self,
        own: &Own,
        feet: &Feet,
        passing: Option<EntityId>,
        on: Option<(Hold, usize)>,
        dx: f32,
    ) -> Option<(f32, EntityId, V2, bool)> {
        if dx == 0.0 {
            return None;
        }
        let right = dx > 0.0;
        let mine = if right {
            own.area[1][0]
        } else {
            own.area[0][0]
        };
        let mut best: Option<(f32, EntityId, V2, bool)> = None;
        for thing in &self.things {
            if thing.one_way || !self.counts(feet, thing, passing) {
                continue;
            }
            let Some((at, out)) = thing.side(own, right) else {
                continue;
            };
            let gap = at - mine;
            let ahead = if right {
                gap >= -TOUCHING
            } else {
                gap <= TOUCHING
            };
            let walked = out.y >= self.ways.walkable && !self.ways.flat;
            if !ahead || gap.abs() >= dx.abs() || walked {
                continue;
            }
            if on.is_some_and(|(_, n)| self.leads_onto(n, thing, at)) {
                continue;
            }
            let room = if right { gap.max(0.0) } else { gap.min(0.0) };
            if best.is_none_or(|(b, ..)| room.abs() < b.abs()) {
                best = Some((room, thing.entity, out, thing.loose));
            }
        }
        best
    }

    /// Whether the slope it walks on (thing `n`) reaches the top of `wall`
    /// where that starts, at `edge` across: it's where the slope leads.
    fn leads_onto(&self, n: usize, wall: &Thing, edge_at: f32) -> bool {
        let height = match &self.things[n].form {
            Form::Area(_) => return false,
            Form::Line(_, piece) => {
                let (low, high) = (piece[0][0].min(piece[1][0]), piece[0][0].max(piece[1][0]));
                height_at(*piece, edge_at.clamp(low, high))
            }
            Form::Bit(bit) => {
                let [low, high] = across(bit.corners(), bit.radius());
                let at = edge_at.clamp(low, high);
                edge(bit.corners(), bit.radius(), 1, 1.0, [at, at]).map(|(h, _)| h)
            }
        };
        height.is_some_and(|h| wall.area()[1][1] <= h + TOUCHING)
    }

    /// How much higher it goes to climb a step in its way, and how far across
    /// that lets it go: none if it can't.
    fn step_up(
        &self,
        own: &Own,
        feet: &Feet,
        passing: Option<EntityId>,
        dx: f32,
        room: f32,
        walking: bool,
    ) -> Option<(f32, f32)> {
        if !walking {
            return None;
        }
        // As high as there's room over its head.
        let mut up = self.ways.climbs.max(LIP) + TOUCHING;
        for thing in self.things.iter().filter(|t| !t.one_way && !t.is_line()) {
            if let Some((under, _)) = thing.under_side(own) {
                let gap = under - own.area[1][1];
                if gap >= -TOUCHING {
                    up = up.min(gap.max(0.0));
                }
            }
        }
        let mut raised = *own;
        raised.move_by([0.0, up]);
        let further = self
            .room(&raised, feet, passing, None, dx)
            .map_or(dx, |(room, ..)| room);
        if further.abs() <= room.abs() + TOUCHING {
            return None;
        }
        raised.move_by([further, 0.0]);
        let counts = |t: &Thing| self.counts(feet, t, passing);
        // Whatever's highest under any part of its feet, a slope's end too. Not
        // the ground it's on: that'd be into a steep slope's foot.
        let higher = self
            .things
            .iter()
            .filter(|t| counts(t))
            .filter_map(|t| t.hold(&raised, &self.ways))
            .filter(|h| h.out.y >= self.ways.walkable)
            .map(|h| h.height - own.feet())
            .filter(|up| *up > TOUCHING && *up <= raised.feet() - own.feet())
            .max_by(f32::total_cmp)?;
        Some((higher, further))
    }

    /// Whether going from `own` to `there` goes into something too steep to
    /// walk up: whose, and which way it faces.
    fn rises_steeply(
        &self,
        own: &Own,
        there: &Own,
        counts: &dyn Fn(&Thing) -> bool,
        reach: f32,
    ) -> Option<(EntityId, V2)> {
        let at = own.feet();
        let tall = (own.area[1][1] - at).max(reach);
        let (from, to) = (own.middle(), there.middle());
        for thing in self.things.iter().filter(|t| counts(t)) {
            if matches!(thing.form, Form::Area(_)) {
                continue;
            }
            let Some(after) = thing
                .hold(there, &self.ways)
                .filter(|h| h.kind != Holds::Side)
            else {
                continue;
            };
            if after.height <= at + reach || after.height > at + tall {
                continue;
            }
            // It must begin at its feet: a slope it's under isn't in its way.
            let begins = match &thing.form {
                Form::Line(_, piece) => {
                    let foot = if piece[0][1] <= piece[1][1] {
                        piece[0]
                    } else {
                        piece[1]
                    };
                    let here = (from.min(to) - TOUCHING..=from.max(to) + TOUCHING)
                        .contains(&foot[0])
                        && (at - reach..=at + reach).contains(&foot[1]);
                    let under = height_at(*piece, from)
                        .is_some_and(|h| (at - reach..=at + TOUCHING).contains(&h));
                    here || under
                }
                _ => thing
                    .hold(own, &self.ways)
                    .is_none_or(|h| h.height <= at + TOUCHING),
            };
            if begins {
                return Some((thing.entity, after.out));
            }
        }
        None
    }

    /// Out of what has moved into it: up onto a body under its feet, sideways
    /// from one beside it, out of a lift's way. Stuck too long, it's crushed,
    /// and passes through what crushed it.
    fn get_out(&mut self, feet: &mut Feet) {
        let mut stuck = None;
        for n in 0..self.things.len() {
            let thing = &self.things[n];
            if thing.one_way && thing.rose > 0.0 && self.counts(feet, thing, None) {
                // It came up past its feet: it's stood on now.
                let hold = thing.hold(&self.own, &self.ways);
                let up = hold.map_or(0.0, |h| h.height - self.own.feet());
                if up > TOUCHING && up <= thing.rose + TOUCHING {
                    self.go(feet, [0.0, up], Some(thing.entity));
                }
                continue;
            }
            if !thing.moves
                || thing.one_way
                || thing.is_line()
                || feet.through.contains(&thing.entity)
            {
                continue;
            }
            let bit = match &thing.form {
                Form::Area(area) => Bit::plain(&corners_of(area)),
                Form::Bit(bit) => *bit,
                Form::Line(..) => continue,
            };
            let apart = physics::reaching::apart(&bit, &self.own.bit());
            let deep = -apart.far;
            if deep <= TOUCHING {
                continue;
            }
            let entity = thing.entity;
            let loose = thing.loose;
            let at = self.own.feet();
            let tall = self.own.area[1][1] - at;
            // A slope that reaches up into its feet's corner holds it as it
            // should.
            let hold = thing.hold(&self.own, &self.ways);
            if hold.is_some_and(|h| h.kind != Holds::Side && h.height <= at + TOUCHING) {
                continue;
            }
            // Nor does the end of a slope a lip high: it's walked over.
            if hold.is_none() && apart.way.y > 0.7 && deep <= LIP {
                continue;
            }
            let aside = self.aside(thing);
            let up = hold.map(|h| h.height - at);
            let mut by = [0.0, 0.0];
            match (up, aside) {
                // On its head: a body is held up there, anything else presses
                // it down.
                _ if apart.way.y < -0.7 && loose => {}
                _ if apart.way.y < -0.7 => by[1] = -deep,
                (Some(up), aside)
                    if up <= tall * 0.35 && aside.is_none_or(|a| up <= a.abs() * 1.5 || loose) =>
                {
                    by[1] = up;
                }
                (_, Some(aside)) if loose => by[0] = aside.clamp(-EASED, EASED),
                (_, Some(aside)) => by[0] = aside,
                (Some(up), None) => by[1] = up,
                (None, None) => {}
            }
            let before = self.gone;
            // Out against everything else, but not against itself.
            let kept = (self.wall, self.ceiling, self.pushing);
            self.go(feet, by, Some(entity));
            (self.wall, self.ceiling, self.pushing) = kept;
            let went = [0, 1].map(|n| self.gone[n] - before[n]);
            let far = (went[0] - by[0]).abs() + (went[1] - by[1]).abs();
            if far > TOUCHING.max(length(by) * 0.5) && !loose {
                stuck = Some(entity);
            }
        }
        match stuck {
            None => feet.stuck = 0,
            Some(by) => {
                feet.stuck += 1;
                if feet.stuck >= STUCK {
                    feet.stuck = 0;
                    feet.crushed = Some(by);
                    feet.through.push(by);
                }
            }
        }
    }

    /// What it stands on now.
    fn footing(&self, world: &World, feet: &Feet, per_unit: f32) -> Option<Footing> {
        let at = self.own.feet();
        let counts = |t: &Thing| self.counts(feet, t, None);
        let near = [at - TOUCHING, at + TOUCHING];
        let mut best: Option<(bool, f32, Hold, usize)> = None;
        let (highest, _) = self.held(&self.own, near[0], near[1], &counts)?;
        for (n, thing) in self.things.iter().enumerate().filter(|(_, t)| counts(t)) {
            let Some(hold) = thing.hold(&self.own, &self.ways) else {
                continue;
            };
            if !(near[0]..=near[1]).contains(&hold.height)
                || (hold.kind == Holds::Side && highest.kind != Holds::Side)
            {
                continue;
            }
            // What takes it along first, then the nearest its middle.
            let carries = world.carries_walkers(thing.entity);
            let off = (hold.at - self.own.middle()).abs();
            if best
                .as_ref()
                .is_none_or(|(c, o, _, _)| (carries && !c) || (carries == *c && off < *o))
            {
                best = Some((carries, off, hold, n));
            }
        }
        let (carries, _, hold, n) = best?;
        let thing = &self.things[n];
        let at = self.frame.back([hold.at, at]);
        let placed = world.world_transform(thing.entity)?;
        world.get(thing.entity)?.blocking()?;
        let run = (thing.cell, thing.run);
        let cell = crate::colliders::cell_of_run(world, thing.entity, run, at, per_unit);
        let felt = world.felt_at(thing.entity, cell);
        Some(Footing {
            entity: thing.entity,
            cell,
            normal: self.frame.back_way(hold.out.into()),
            at,
            local: placed.into_local(at),
            carries,
            along: felt.along,
            grip: felt.grip,
        })
    }

    /// Forgets what it was dropping or passing through that it's clear of.
    fn clear_of(&self, feet: &mut Feet) {
        if feet.dropping.is_empty() && feet.through.is_empty() {
            return;
        }
        let [low, high] = self.own.area;
        let near = [
            [low[0] - TOUCHING, low[1] - TOUCHING],
            [high[0] + TOUCHING, high[1] + TOUCHING],
        ];
        let still: Vec<&Thing> = self.things.iter().filter(|t| t.meets_area(&near)).collect();
        feet.dropping
            .retain(|p| still.iter().any(|t| t.piece() == *p));
        // What it passes through may be stood on once it's only touched, as a
        // lift that came down on it is.
        let within = [
            [low[0] + 2.0 * TOUCHING, low[1] + 2.0 * TOUCHING],
            [high[0] - 2.0 * TOUCHING, high[1] - 2.0 * TOUCHING],
        ];
        let inside = |t: &&&Thing| t.meets_area(&within);
        let still: Vec<EntityId> = still.iter().filter(inside).map(|t| t.entity).collect();
        feet.through.retain(|e| still.contains(e));
    }
}

/// Whether a tile of `map` is solid outside its own cell.
fn pokes_out(map: &TileMap) -> bool {
    let [w, h] = map.cell.map(|v| v as f32);
    map.tiles.iter().filter(|t| t.outline.len() >= 3).any(|t| {
        let [x, y] = map.nudge(t);
        let within =
            |p: &[f32; 2]| (0.0..=w).contains(&(p[0] + x)) && (0.0..=h).contains(&(p[1] + y));
        w != h || !t.outlines().flatten().all(within)
    })
}

/// Where to look for things.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Near<'a> {
    pub(crate) area: Area,
    /// Whose area it is: the world's own if none.
    pub(crate) frame: Option<&'a Frame>,
    /// Only what's by this way through the area, for the world's own.
    pub(crate) along: Option<&'a Along>,
}

impl Near<'_> {
    /// Near `area` of the world.
    pub(crate) fn area(area: Area) -> Self {
        Self {
            area,
            frame: None,
            along: None,
        }
    }

    /// Gives `each` the areas a tile map's cells are looked for in, the map
    /// standing at `placed`, its cells `side` big: all of `whole`, or a row of
    /// cells at a time where only some of each is by the way.
    fn of_cells(
        &self,
        whole: Area,
        (map, placed, side): (&TileMap, &Transform, [f32; 2]),
        mut each: impl FnMut(Area),
    ) {
        let high = side[1] * placed.scale;
        let rows = self.along.filter(|_| {
            let long = whole[1][1] - whole[0][1] > 2.0 * high;
            placed.rotation == 0.0 && high > 0.0 && long && !pokes_out(map)
        });
        let Some(along) = rows else {
            each(whole);
            return;
        };
        let Some((least, most)) = map.chunk_bounds() else {
            return;
        };
        let row = |y: f32| {
            let row = (y - placed.position[1]) / high;
            row.clamp(-1.0e6, 1.0e6).floor() as i32
        };
        for row in row(whole[0][1]).max(least.1)..=row(whole[1][1]).min(most.1) {
            let low = placed.position[1] + row as f32 * high;
            let Some([left, right]) = along.across(low, low + high) else {
                continue;
            };
            let (left, right) = (left.max(whole[0][0]), right.min(whole[1][0]));
            let middle = low + high * 0.5;
            if left <= right {
                each([[left, middle], [right, middle]]);
            }
        }
    }
}

impl World {
    /// Whether `id` takes along whoever walks on it: bodies do, and what's
    /// ticked to.
    fn carries_walkers(&self, id: EntityId) -> bool {
        self.is_loose_body(Bodies::owner(self, id))
            || self
                .get(id)
                .and_then(crate::world::Entity::blocking)
                .is_some_and(|c| c.carries)
    }

    /// Everything on `layers` near `near` that isn't of `id`'s own family,
    /// nor never met by it, in its frame, added to `found`.
    pub(crate) fn things_near(
        &mut self,
        id: Option<EntityId>,
        layers: u16,
        near: Near,
        per_unit: f32,
        found: &mut Vec<Thing>,
    ) {
        let area = near.area;
        let plain = Frame {
            at: [0.0, 0.0],
            turn: None,
        };
        let frame = near.frame.unwrap_or(&plain);
        let world_area = frame.back_area(area);
        let mut colliders = self.lend_colliders(per_unit);
        let parts = colliders.parts_near(self, world_area);
        let mut blocks: Vec<Block> = Vec::new();
        for (other, placed) in &parts {
            let Some(entity) = self.get(*other) else {
                continue;
            };
            let Some(collider) = entity.blocking() else {
                continue;
            };
            let by_the_way = |along: &Along| {
                matches!(collider.shape, Shape::Tiles)
                    || crate::colliders::area_of(entity, placed, per_unit)
                        .is_none_or(|own| along.meets(&own))
            };
            // What a child's collider is part of goes and meets as one.
            let whole = Bodies::owner(self, *other);
            if collider.layers & layers == 0
                || !near.along.is_none_or(by_the_way)
                || id.is_some_and(|id| {
                    self.is_family(id, *other)
                        || self.never_meet(id, *other)
                        || (whole != *other && self.never_meet(id, whole))
                })
            {
                continue;
            }
            let loose = self.is_loose_body(whole);
            let moves = loose || self.bodies.is_moved(whole);
            let rose = id.filter(|_| moves).and_then(|_| {
                let at = [0, 1].map(|n| (world_area[0][n] + world_area[1][n]) / 2.0);
                let speed = self.bodies.speed_there(whole, at)?;
                let tick = self.tick_seconds();
                Some(frame.see_way(speed.map(|v| v * tick))[1].max(0.0))
            });
            let thing = |form: Form, cell: Option<(i32, i32)>| Thing {
                entity: *other,
                cell,
                run: 1,
                one_way: collider.one_way || matches!(form, Form::Line(..)),
                form,
                loose,
                moves,
                rose: rose.unwrap_or(0.0),
            };
            let place = |p: [f32; 2]| V2::from(frame.see(p));
            let area_form = |own: Area| match frame.turn {
                None => Form::Area(own),
                Some(_) => {
                    let corners = corners_of(&own).map(|c| place(c.into()));
                    Form::Bit(Bit::plain(&corners))
                }
            };
            match &collider.shape {
                Shape::Line { points } => {
                    let points = crate::colliders::line_points(placed, points);
                    for (n, piece) in points.windows(2).enumerate() {
                        let piece = [frame.see(piece[0]), frame.see(piece[1])];
                        let one = thing(Form::Line(n, piece), None);
                        if crate::colliders::piece_meets(piece[0], piece[1], &area) {
                            found.push(one);
                        }
                    }
                }
                Shape::Tiles => {
                    let Some(map) = entity.tiles.as_deref() else {
                        continue;
                    };
                    let side = map.cell.map(|v| v as f32 / per_unit.max(f32::EPSILON));
                    let cells = (map, placed, side);
                    if placed.rotation == 0.0 && !map.tiles.iter().any(|t| t.outline.len() >= 3) {
                        blocks.clear();
                        near.of_cells(world_area, cells, |area| {
                            let blocks = &mut blocks;
                            crate::colliders::blocks(
                                *other, entity, placed, area, per_unit, blocks,
                            );
                        });
                        found.extend(blocks.iter().map(|b| Thing {
                            one_way: b.one_way,
                            run: b.run,
                            ..thing(area_form(b.area), b.cell)
                        }));
                        continue;
                    }
                    let solid = Solid { map, collider };
                    let mut cell = |at, corners: &[V2]| {
                        let thing = |form, cell| Thing {
                            one_way: solid.is_one_way(at),
                            ..thing(form, cell)
                        };
                        // A whole cell standing upright is a plain box.
                        if placed.rotation == 0.0 && is_whole(corners) {
                            let area = [corners[0].into(), corners[2].into()];
                            let [a, b]: Area = area;
                            let area = [
                                [a[0].min(b[0]), a[1].min(b[1])],
                                [a[0].max(b[0]), a[1].max(b[1])],
                            ];
                            found.push(thing(area_form(area), Some(at)));
                            return;
                        }
                        let points: Vec<V2> = corners.iter().map(|c| place((*c).into())).collect();
                        for bit in bits_of(&points) {
                            found.push(thing(Form::Bit(bit), Some(at)));
                        }
                    };
                    near.of_cells(world_area, cells, |area| {
                        solid.near(placed, area, per_unit, &mut cell);
                    });
                }
                _ => match crate::shaped::Real::of(placed, collider) {
                    None => {
                        if let Some(own) = crate::colliders::area_of(entity, placed, per_unit) {
                            found.push(thing(area_form(own), None));
                        }
                    }
                    Some(real) => {
                        let points: Vec<V2> = real.in_world().map(place).collect();
                        if points.len() < 3 {
                            let bit = Bit::plain(&points).rounder(real.round());
                            found.push(thing(Form::Bit(bit), None));
                            continue;
                        }
                        let rings = real.rings(place);
                        let bits = match rings.split_first() {
                            Some((outer, holes)) => physics::shapes::Shape::Outline {
                                points: outer.clone(),
                                holes: holes.to_vec(),
                            }
                            .bits()
                            .unwrap_or_default(),
                            None => bits_of(&points),
                        };
                        for bit in bits {
                            found.push(thing(Form::Bit(bit.rounder(real.round())), None));
                        }
                    }
                },
            }
        }
        colliders.give_back(parts);
        self.colliders = Some(colliders);
    }

    /// Lets `id` drop down through the one-way things it stands on, by full
    /// movement: whether it stood on any.
    pub(crate) fn go_down(&mut self, id: EntityId, per_unit: f32) -> bool {
        let Some(going) = Going::new(self, id, [0.0, 0.0], [0.0, 0.0], None, per_unit) else {
            return false;
        };
        let at = going.own.feet();
        let platforms: Vec<Piece> = going
            .things
            .iter()
            .filter(|t| t.one_way)
            .filter(|t| {
                t.hold(&going.own, &going.ways)
                    .is_some_and(|h| (h.height - at).abs() <= TOUCHING)
            })
            .map(Thing::piece)
            .collect();
        if platforms.is_empty() {
            return false;
        }
        let feet = self.feet.entry(id).or_default();
        for platform in platforms {
            if !feet.dropping.contains(&platform) {
                feet.dropping.push(platform);
            }
        }
        true
    }
}

/// Whether `corners` are a box's, standing upright.
fn is_whole(corners: &[V2]) -> bool {
    corners.len() == 4
        && (0..4).all(|n| {
            let by = corners[(n + 1) % 4] - corners[n];
            by.x == 0.0 || by.y == 0.0
        })
}

/// The plain pieces of the shape going round `points`.
pub(crate) fn bits_of(points: &[V2]) -> Vec<Bit> {
    physics::shapes::Shape::outline(points)
        .bits()
        .unwrap_or_default()
}

/// A world on full movement, for the tests of `moving.rs` run on it too.
#[cfg(test)]
fn new_world() -> World {
    let mut world = World::default();
    world.set_full_movement(true);
    world
}

/// The tests of legacy movement, passed by this one too.
#[cfg(test)]
#[allow(clippy::duplicate_mod)]
#[path = "moving_tests.rs"]
mod as_before;

#[cfg(test)]
#[path = "mover_tests.rs"]
mod tests;
