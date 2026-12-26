//! Painted tiles as ground for the physics: only the edges between what's
//! solid and what isn't, joined along straight runs, each knowing what it
//! joins, so nothing trips where two tiles meet. Traced a square of cells
//! ([`CHUNK`]) at a time, as something comes near.

use crate::colliders::Collider;
use crate::tiles::{CHUNK, TileMap};
use physics::maths::{V2, v2};
use physics::shapes::GroundPiece;
use std::collections::BTreeMap;

type Cell = (i32, i32);

/// How many cells into the squares round it a square's ground depends on.
pub(crate) const DEEP: i32 = 2;

/// Closer than this, in cells, is the same place.
const SAME: f32 = 1.0e-3;

/// What's solid of a tile map, as its collider says.
pub(crate) struct Solid<'a> {
    pub(crate) map: &'a TileMap,
    pub(crate) collider: &'a Collider,
}

/// What a piece of ground is of: the first of the map's tiles made of the
/// same material, from 1 and 0 for none, and whether it's solid only from
/// above.
pub(crate) type Of = (usize, bool);

/// A piece of edge, going with what's solid on its left.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Edge {
    from: V2,
    to: V2,
    /// What it's of.
    of: Of,
}

impl Edge {
    fn way(&self) -> V2 {
        (self.to - self.from).direction().0
    }
}

impl Solid<'_> {
    /// The corners of what's solid in the cell `at`, anticlockwise, in cells
    /// from its lower left, for each place it's solid; none for an empty cell
    /// or a floor.
    pub(crate) fn corners(&self, at: Cell) -> Vec<Vec<V2>> {
        let Some(name) = self.map.get(at) else {
            return Vec::new();
        };
        if self.collider.walked_over.iter().any(|w| w == name) {
            return Vec::new();
        }
        let whole = || vec![vec![v2(0.0, 0.0), v2(1.0, 0.0), v2(1.0, 1.0), v2(0.0, 1.0)]];
        let Some(tile) = self.map.tile(name) else {
            return whole();
        };
        if !tile.solid {
            return Vec::new();
        }
        if tile.outline.len() < 3 {
            return whole();
        }
        let [nx, ny] = self.map.nudge(tile);
        let [w, h] = self.map.cell.map(|v| v.max(1) as f32);
        let cornered = |outline: &Vec<[f32; 2]>| {
            let moved = outline.iter().map(|p| [p[0] + nx, p[1] + ny]).collect();
            let outline = self.map.turn(at).outline(moved, self.map.cell);
            let points: Vec<V2> = outline
                .iter()
                .map(|p| v2(p[0] / w, 1.0 - p[1] / h))
                .collect();
            let mut points = physics::cutting::tidied(&points);
            if physics::cutting::area(&points) < 0.0 {
                points.reverse();
            }
            points
        };
        let mut all: Vec<Vec<V2>> = tile.outlines().map(cornered).collect();
        all.retain(|points| points.len() >= 3);
        all
    }

    /// Whether the cell `at` is solid all over.
    fn is_whole(&self, at: Cell) -> bool {
        self.map.get(at).is_some_and(|name| {
            let whole = |t: &crate::tiles::Tile| t.solid && t.outline.len() < 3;
            self.map.tile(name).is_none_or(whole)
                && !self.collider.walked_over.iter().any(|w| w == name)
        })
    }

    /// Whether what's in the cell `at` is solid only from above.
    pub(crate) fn is_one_way(&self, at: Cell) -> bool {
        let tile = self.map.get(at).and_then(|name| self.map.tile(name));
        self.collider.one_way || tile.is_some_and(|t| t.one_way)
    }

    /// Gives `found` the corners in the world of what's solid in each cell
    /// near `area`, the map standing at `placed`, its cells measured at
    /// `per_unit` pixels a unit.
    pub(crate) fn near(
        &self,
        placed: &crate::world::Transform,
        area: crate::grid::Area,
        per_unit: f32,
        mut found: impl FnMut(Cell, &[V2]),
    ) {
        let side = self.map.cell.map(|v| v as f32 / per_unit.max(f32::EPSILON));
        let [low, high] = area;
        let corners =
            [low, [high[0], low[1]], high, [low[0], high[1]]].map(|p| placed.into_local(p));
        let far = crate::tiles::FARTHEST as f32 + 1.0;
        let cells = [0, 1].map(|n| {
            let across = corners.map(|c| (c[n] / side[n].max(f32::EPSILON)).clamp(-far, far));
            let low = across.iter().copied().fold(f32::INFINITY, f32::min);
            let high = across.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            (low.floor() as i32, high.floor() as i32)
        });
        let mut points = Vec::new();
        let mut look = |(x, y): Cell| {
            for corners in self.corners((x, y)) {
                points.clear();
                points.extend(corners.iter().map(|c| {
                    let local = [(x as f32 + c.x) * side[0], (y as f32 + c.y) * side[1]];
                    V2::from(placed.then(&crate::world::Transform::at(local)).position)
                }));
                found((x, y), &points);
            }
        };
        let [(left, right), (bottom, top)] = cells;
        let many = [(left, right), (bottom, top)].map(|(a, b)| i64::from(b) - i64::from(a) + 1);
        if many[0] * many[1] <= crate::colliders::MOST_CELLS_LOOKED_AT {
            let row = |y| (left..=right).map(move |x| (x, y));
            (bottom..=top).flat_map(row).for_each(look);
            return;
        }
        // So wide, only what's painted is gone through, in the same order.
        let within = |(x, y): &Cell| (left..=right).contains(x) && (bottom..=top).contains(y);
        let near = |low: Cell, high: Cell| {
            low.0 <= right && left <= high.0 && low.1 <= top && bottom <= high.1
        };
        let painted = self.map.cells_in_chunks(near).map(|(at, _)| at);
        let mut painted: Vec<Cell> = painted.filter(within).collect();
        painted.sort_unstable_by_key(|(x, y)| (*y, *x));
        painted.into_iter().for_each(&mut look);
    }

    /// Whether the place `at`, in cells across the map, is in something
    /// solid from every side.
    pub(crate) fn holds(&self, at: V2) -> bool {
        let cell = (at.x.floor() as i32, at.y.floor() as i32);
        let at = at - v2(cell.0 as f32, cell.1 as f32);
        if self.is_one_way(cell) {
            return false;
        }
        let mut all = self.corners(cell).into_iter();
        all.any(|corners| physics::cutting::is_inside(&corners, at))
    }

    /// The edges of the cell `at` that nothing solid stands against, from
    /// `origin`, a cell.
    fn edges(&self, at: Cell, origin: Cell, found: &mut Vec<Edge>) {
        for corners in self.corners(at) {
            self.edges_of(&corners, at, origin, found);
        }
    }

    /// The edges of `corners`, one place the cell `at` is solid.
    fn edges_of(&self, corners: &[V2], at: Cell, origin: Cell, found: &mut Vec<Edge>) {
        let from_above = self.is_one_way(at);
        let of = (self.made_of(at), from_above);
        let base = v2((at.0 - origin.0) as f32, (at.1 - origin.1) as f32);
        for n in 0..corners.len() {
            let (a, b) = (corners[n], corners[(n + 1) % corners.len()]);
            let against = |v: f32, side: f32| (v - side).abs() < SAME;
            let side = if against(a.x, 0.0) && against(b.x, 0.0) {
                Some((-1, 0))
            } else if against(a.x, 1.0) && against(b.x, 1.0) {
                Some((1, 0))
            } else if against(a.y, 0.0) && against(b.y, 0.0) {
                Some((0, -1))
            } else if against(a.y, 1.0) && against(b.y, 1.0) {
                Some((0, 1))
            } else {
                None
            };
            let Some(side) = side else {
                found.push(Edge {
                    from: base + a,
                    to: base + b,
                    of,
                });
                continue;
            };
            // What the neighbour covers of it isn't an edge at all.
            let next = (at.0 + side.0, at.1 + side.1);
            let along = |p: V2| if side.0 != 0 { p.y } else { p.x };
            let (start, end) = (along(a), along(b));
            let mut left = vec![(start.min(end), start.max(end))];
            // Something solid only from above covers nothing of what's solid
            // all round.
            let covers = from_above || !self.is_one_way(next);
            if covers && self.is_whole(next) {
                continue;
            }
            for theirs in self.corners(next).into_iter().filter(|_| covers) {
                let on = |p: V2| {
                    let across = if side.0 != 0 { p.x } else { p.y };
                    against(across, if side.0 + side.1 > 0 { 0.0 } else { 1.0 })
                };
                for m in 0..theirs.len() {
                    let (c, d) = (theirs[m], theirs[(m + 1) % theirs.len()]);
                    if on(c) && on(d) {
                        let (low, high) = (along(c).min(along(d)), along(c).max(along(d)));
                        left = left
                            .into_iter()
                            .flat_map(|(from, to)| [(from, to.min(low)), (from.max(high), to)])
                            .filter(|(from, to)| to - from > SAME)
                            .collect();
                    }
                }
            }
            left.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (low, high) in left {
                let place = |v: f32| if side.0 != 0 { v2(a.x, v) } else { v2(v, a.y) };
                let (from, to) = if start < end {
                    (low, high)
                } else {
                    (high, low)
                };
                found.push(Edge {
                    from: base + place(from),
                    to: base + place(to),
                    of,
                });
            }
        }
    }

    /// The first of the map's tiles made of what the tile in the cell `at`
    /// is, from 1: 0 for one with no material.
    fn made_of(&self, at: Cell) -> usize {
        let tile = self.map.get(at).and_then(|name| self.map.tile(name));
        let Some(tile) = tile.filter(|t| !t.material.is_empty()) else {
            return 0;
        };
        let mut all = self.map.tiles.iter();
        all.position(|t| t.material == tile.material)
            .map_or(0, |n| n + 1)
    }

    /// The ground of the square of cells at `square`, in cells from its
    /// lower left cell, each piece with what it's of.
    pub(crate) fn trace(&self, square: Cell) -> Vec<(GroundPiece, Of)> {
        let origin = (square.0 * CHUNK, square.1 * CHUNK);
        let mut edges = Vec::new();
        for y in 0..CHUNK {
            for x in 0..CHUNK {
                self.edges((origin.0 + x, origin.1 + y), origin, &mut edges);
            }
        }
        let own = edges.len();
        if own == 0 {
            return Vec::new();
        }
        // And what they join in the squares round it.
        for n in -1..=CHUNK {
            for at in [(n, -1), (n, CHUNK), (-1, n), (CHUNK, n)] {
                self.edges((origin.0 + at.0, origin.1 + at.1), origin, &mut edges);
            }
        }
        joined(&edges, own)
    }
}

/// The first `own` of `edges` as pieces of ground, straight runs made one,
/// each knowing the points beyond its ends.
fn joined(edges: &[Edge], own: usize) -> Vec<(GroundPiece, Of)> {
    let spot = |p: V2| {
        (
            (p.x * 1_024.0).round() as i32,
            (p.y * 1_024.0).round() as i32,
        )
    };
    let mut starts: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    let mut ends: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    for (n, edge) in edges.iter().enumerate() {
        starts.entry(spot(edge.from)).or_default().push(n);
        ends.entry(spot(edge.to)).or_default().push(n);
    }
    // Where two solid corners meet, the ground goes round the gap: the one
    // that turns most to the right.
    let turn = |a: &Edge, b: &Edge| {
        let (a, b) = (a.way(), b.way());
        physics::maths::angle_of(a.cross(b), a.dot(b))
    };
    let next = |n: usize| -> Option<usize> {
        let from = &edges[n];
        let all = starts
            .get(&spot(from.to))?
            .iter()
            .copied()
            .filter(|m| *m != n);
        all.min_by(|a, b| {
            turn(from, &edges[*a])
                .total_cmp(&turn(from, &edges[*b]))
                .then(a.cmp(b))
        })
    };
    let last = |n: usize| -> Option<usize> {
        let to = &edges[n];
        let all = ends
            .get(&spot(to.from))?
            .iter()
            .copied()
            .filter(|m| *m != n);
        all.min_by(|a, b| {
            turn(&edges[*a], to)
                .total_cmp(&turn(&edges[*b], to))
                .then(a.cmp(b))
        })
    };
    let straight = |a: usize, b: usize| {
        edges[a].of == edges[b].of && turn(&edges[a], &edges[b]).abs() < 1.0e-3
    };
    // What it goes straight on to, of its own square.
    let on = |n: usize| next(n).filter(|m| *m < own && straight(n, *m) && last(*m) == Some(n));
    let mut pieces = Vec::new();
    for n in 0..own {
        let goes_on_from = last(n).filter(|m| *m < own && straight(*m, n) && next(*m) == Some(n));
        if goes_on_from.is_some() {
            continue;
        }
        let mut end = n;
        while let Some(more) = on(end) {
            if more == n {
                break;
            }
            end = more;
        }
        let piece = GroundPiece {
            from: edges[n].from,
            to: edges[end].to,
            before: last(n).map(|m| edges[m].from),
            after: next(end).map(|m| edges[m].to),
        };
        pieces.push((piece, edges[n].of));
    }
    pieces
}

#[cfg(test)]
#[path = "body_ground_tests.rs"]
pub(crate) mod tests;
