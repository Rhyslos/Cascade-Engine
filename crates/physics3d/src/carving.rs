//! A model cut into solids that don't bend inwards, so a mug can be poured
//! into, a chair stood among and an arch walked through.
//!
//! The model is laid out in small cells, those it's in and those inside it.
//! What bends inwards most is cut in two again and again, straight across
//! where the two halves bend inwards least, and each piece is wrapped round
//! what's in it of the model itself.

use crate::maths::{V3, least, most, v3};
use crate::solids::Sided;
use crate::wrapping::{D3, room_round, sides_round};
use std::collections::BTreeMap;

/// How many cells there are along the model's longest side.
const FINE: i32 = 40;
/// The most solids a model is cut into.
pub const MOST_PIECES: usize = 64;
/// A piece with fewer cells missing well inside it than this share of the whole
/// model's is as good as one that doesn't bend inwards.
const GOOD: f64 = 0.0005;
/// How deep inside a missing cell is to count, in cells: less is only the steps
/// a slanting side is laid out in.
const DEEP: f64 = 1.2;
/// How thick something flat is made, as a share of a cell.
const THICK: f32 = 0.1;

/// A cell, by how many there are to it each way.
type Cell = [i32; 3];

/// The ways a piece is told by how far out it goes: enough to judge a cut by.
fn ways() -> Vec<Cell> {
    let mut all = Vec::new();
    for x in -2i32..=2 {
        for y in -2i32..=2 {
            for z in -2i32..=2 {
                let sizes = [x.abs(), y.abs(), z.abs()];
                let sum: i32 = sizes.iter().sum();
                let twos = sizes.iter().filter(|s| **s == 2).count();
                // Along an axis, across one or two of them, and those half as
                // steep.
                if sum > 0 && (twos == 0 || twos == 1 && (sum == 3 || sum == 4)) {
                    all.push([x, y, z]);
                }
            }
        }
    }
    all
}

/// The model laid out in cells.
struct Laid {
    low: V3,
    cell: f32,
}

impl Laid {
    fn of(&self, at: V3) -> Cell {
        let by = (at - self.low) * (1.0 / self.cell);
        by.three().map(|v| v.floor() as i32)
    }
}

/// Whether the triangle `three`, seen from the middle of a cell `half` from
/// there to its sides, is in it.
fn is_in(three: &[V3; 3], half: f32) -> bool {
    let [a, b, c] = *three;
    let edges = [b - a, c - b, a - c];
    let apart = |way: V3| {
        let [p, q, r] = [a.dot(way), b.dot(way), c.dot(way)];
        let reach = half * (way.x.abs() + way.y.abs() + way.z.abs());
        least(p, least(q, r)) > reach || most(p, most(q, r)) < -reach
    };
    let axes = [v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)];
    if axes.into_iter().any(apart) || apart(edges[0].cross(edges[1])) {
        return false;
    }
    let mut across = axes.iter().flat_map(|axis| edges.map(|e| axis.cross(e)));
    !across.any(apart)
}

/// The cells `triangles` go through or go round.
fn lay(triangles: &[[V3; 3]]) -> Option<(Laid, Vec<Cell>)> {
    let first = triangles.first()?[0];
    let (mut low, mut high) = (first, first);
    for at in triangles.iter().flatten() {
        if !at.is_finite() {
            return None;
        }
        low = low.least(*at);
        high = high.most(*at);
    }
    let size = high - low;
    let long = most(size.x, most(size.y, size.z));
    if long <= 0.0 {
        return None;
    }
    let cell = long / (FINE as f32 - 0.5);
    // One cell of nothing all round, to come in from.
    let pad = v3(cell, cell, cell) * 1.25;
    let laid = Laid {
        low: low - pad,
        cell,
    };
    let count = laid.of(high + pad).map(|n| n + 1);
    let at = |[x, y, z]: Cell| ((z * count[1] + y) * count[0] + x) as usize;
    // 0 not looked at, 1 the model's skin, 2 outside.
    let mut known = vec![0u8; (count[0] * count[1] * count[2]) as usize];
    for three in triangles {
        let [a, b, c] = *three;
        let from = laid.of(a.least(b).least(c));
        let to = laid.of(a.most(b).most(c));
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    let middle =
                        laid.low + v3(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) * cell;
                    let which = at([x, y, z]);
                    if known[which] == 0 && is_in(&three.map(|p| p - middle), 0.5 * cell) {
                        known[which] = 1;
                    }
                }
            }
        }
    }
    let mut next = vec![[0, 0, 0]];
    known[0] = 2;
    while let Some(own) = next.pop() {
        for axis in 0..3 {
            for by in [-1, 1] {
                let mut beside = own;
                beside[axis] += by;
                if (0..count[axis]).contains(&beside[axis]) && known[at(beside)] == 0 {
                    known[at(beside)] = 2;
                    next.push(beside);
                }
            }
        }
    }
    let mut cells = Vec::new();
    for z in 0..count[2] {
        for y in 0..count[1] {
            for x in 0..count[0] {
                if known[at([x, y, z])] != 2 {
                    cells.push([x, y, z]);
                }
            }
        }
    }
    Some((laid, cells))
}

/// Some of the model's cells, and how many that aren't there would be well
/// inside a solid wrapped round them.
struct Lot {
    cells: Vec<Cell>,
    dents: usize,
}

/// The box round `cells`: its least cell and the one past its greatest.
fn ends(cells: &[Cell]) -> (Cell, Cell) {
    let first = cells.first().copied().unwrap_or_default();
    let (mut low, mut high) = (first, first.map(|n| n + 1));
    for cell in cells {
        for n in 0..3 {
            low[n] = low[n].min(cell[n]);
            high[n] = high[n].max(cell[n] + 1);
        }
    }
    (low, high)
}

/// The corner of `cell` farthest along `way`.
fn corner(cell: Cell, way: Cell) -> D3 {
    [0, 1, 2].map(|n| f64::from(cell[n]) + if way[n] > 0 { 1.0 } else { 0.0 })
}

/// For each of `ways`, the cell of `cells` farthest along it.
fn farthest(cells: &[Cell], ways: &[Cell]) -> Vec<Option<Cell>> {
    let of = |way: &Cell| {
        let far = |cell: &Cell| cell[0] * way[0] + cell[1] * way[1] + cell[2] * way[2];
        let mut best: Option<Cell> = None;
        for cell in cells {
            if best.is_none_or(|b| far(cell) > far(&b)) {
                best = Some(*cell);
            }
        }
        best
    };
    ways.iter().map(of).collect()
}

fn points(far: &[Option<Cell>], ways: &[Cell]) -> Vec<D3> {
    let all = far.iter().zip(ways);
    let mut found: Vec<D3> = all
        .filter_map(|(cell, way)| Some(corner((*cell)?, *way)))
        .collect();
    found.sort_by(|a, b| {
        let one = |n: usize| a[n].total_cmp(&b[n]);
        one(0).then(one(1)).then(one(2))
    });
    found.dedup();
    found
}

impl Lot {
    fn new(cells: Vec<Cell>, ways: &[Cell]) -> Self {
        let sides = sides_round(&points(&farthest(&cells, ways), ways));
        let (low, high) = ends(&cells);
        let size = [0, 1, 2].map(|n| (high[n] - low[n]) as usize);
        let mut has = vec![false; size.iter().product()];
        let at = |cell: Cell| {
            let [x, y, z] = [0, 1, 2].map(|n| (cell[n] - low[n]) as usize);
            (z * size[1] + y) * size[0] + x
        };
        cells.iter().for_each(|cell| has[at(*cell)] = true);
        let is_deep = |[x, y, z]: Cell| {
            let middle = [x, y, z].map(|v| f64::from(v) + 0.5);
            let over = |(out, level): &(D3, f64)| {
                out[0] * middle[0] + out[1] * middle[1] + out[2] * middle[2] - level
            };
            sides.iter().all(|side| over(side) < -DEEP)
        };
        let mut dents = 0;
        if !sides.is_empty() {
            for z in low[2]..high[2] {
                for y in low[1]..high[1] {
                    for x in low[0]..high[0] {
                        let is_none = !has[at([x, y, z])];
                        dents += usize::from(is_none && is_deep([x, y, z]));
                    }
                }
            }
        }
        Self { cells, dents }
    }

    /// Cut in two straight across where the two bend inwards least.
    fn cut(&self, ways: &[Cell]) -> Option<[Vec<Cell>; 2]> {
        let mut best: Option<(f64, usize, i32)> = None;
        let (lows, highs) = ends(&self.cells);
        let longest = (0..3).map(|n| highs[n] - lows[n]).max().unwrap_or(1);
        for axis in 0..3 {
            let low = lows[axis];
            let count = (highs[axis] - low) as usize;
            if count < 2 {
                continue;
            }
            // Rather across what's long: a tube cut in rings is no better off.
            let short = 1.0 - count as f64 / f64::from(longest);
            let mut slices: Vec<Vec<Cell>> = vec![Vec::new(); count];
            for cell in &self.cells {
                slices[(cell[axis] - low) as usize].push(*cell);
            }
            let told: Vec<_> = slices.iter().map(|s| farthest(s, ways)).collect();
            let far =
                |cell: &Cell, way: &Cell| cell[0] * way[0] + cell[1] * way[1] + cell[2] * way[2];
            let join = |a: &[Option<Cell>], b: &[Option<Cell>]| -> Vec<Option<Cell>> {
                let both = a.iter().zip(b).zip(ways);
                both.map(|((a, b), way)| match (a, b) {
                    (Some(x), Some(y)) if far(y, way) > far(x, way) => *b,
                    (Some(_), _) => *a,
                    _ => *b,
                })
                .collect()
            };
            // What's up to each slice, and what's from it on.
            let mut upto = vec![told[0].clone()];
            for n in 1..count {
                upto.push(join(&upto[n - 1], &told[n]));
            }
            let mut from = vec![told[count - 1].clone()];
            for n in (0..count - 1).rev() {
                from.push(join(&from[count - 2 - n], &told[n]));
            }
            from.reverse();
            for n in 1..count {
                let two = [&upto[n - 1], &from[n]];
                let sum: f64 = two.iter().map(|far| room_round(&points(far, ways))).sum();
                // Of cuts nearly as good, the one nearest the middle.
                let off = (2.0 * n as f64 / count as f64 - 1.0).abs();
                let sum = sum * (1.0 + 0.01 * off + 0.05 * short);
                if best.is_none_or(|(b, ..)| sum < b) {
                    best = Some((sum, axis, low + n as i32));
                }
            }
        }
        let (_, axis, at) = best?;
        let (one, other) = self.cells.iter().partition(|c| c[axis] < at);
        Some([one, other])
    }
}

/// `cells` in lots that hang together.
fn together(cells: Vec<Cell>) -> Vec<Vec<Cell>> {
    let mut left: std::collections::BTreeSet<Cell> = cells.into_iter().collect();
    let mut found = Vec::new();
    while let Some(first) = left.pop_first() {
        let (mut lot, mut n) = (vec![first], 0);
        while let Some([x, y, z]) = lot.get(n).copied() {
            n += 1;
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let beside = [x + dx, y + dy, z + dz];
                        if left.remove(&beside) {
                            lot.push(beside);
                        }
                    }
                }
            }
        }
        found.push(lot);
    }
    found
}

/// What's left of a flat side within `level` along `axis`, on the side `sign`
/// says.
fn clipped(side: &[V3], axis: usize, level: f32, sign: f32) -> Vec<V3> {
    let deep = |p: &V3| sign * (level - p.three()[axis]);
    let mut kept = Vec::with_capacity(side.len() + 1);
    for (n, a) in side.iter().enumerate() {
        let b = &side[(n + 1) % side.len()];
        let (da, db) = (deep(a), deep(b));
        if da >= 0.0 {
            kept.push(*a);
        }
        if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
            kept.push(*a + (*b - *a) * (da / (da - db)));
        }
    }
    kept
}

/// The solids wrapped round what's of the model in each of the `lots`.
fn wrap(triangles: &[[V3; 3]], laid: &Laid, lots: &[Lot]) -> Vec<Sided> {
    let mut whose: BTreeMap<Cell, usize> = BTreeMap::new();
    for (n, lot) in lots.iter().enumerate() {
        whose.extend(lot.cells.iter().map(|cell| (*cell, n)));
    }
    let mut points: Vec<Vec<V3>> = vec![Vec::new(); lots.len()];
    for three in triangles {
        let [a, b, c] = *three;
        let from = laid.of(a.least(b).least(c));
        let to = laid.of(a.most(b).most(c));
        // Cut off in slabs, then rows, then cells.
        let cut = |side: &[V3], axis: usize, at: i32| {
            let start = laid.low.three()[axis];
            let of = |n: i32| start + n as f32 * laid.cell;
            let side = clipped(side, axis, of(at + 1), 1.0);
            clipped(&side, axis, of(at), -1.0)
        };
        for x in from[0]..=to[0] {
            let slab = cut(three, 0, x);
            for y in from[1]..=to[1] {
                let row = cut(&slab, 1, y);
                if row.is_empty() {
                    continue;
                }
                for z in from[2]..=to[2] {
                    if let Some(lot) = whose.get(&[x, y, z]) {
                        points[*lot].extend(cut(&row, 2, z));
                    }
                }
            }
        }
    }
    let by = THICK * laid.cell;
    let made = points.iter().filter_map(|points| {
        Sided::wrapped(points).ok().or_else(|| {
            // Flat: given a little thickness.
            let all = [v3(by, 0.0, 0.0), v3(0.0, by, 0.0), v3(0.0, 0.0, by)];
            let thick = points.iter().flat_map(|p| all.map(|by| *p + by));
            let thick: Vec<V3> = thick.chain(points.iter().copied()).collect();
            Sided::wrapped(&thick).ok()
        })
    });
    made.collect()
}

/// The model of `triangles` as up to `most_pieces` solids that don't bend
/// inwards: none for a model with nothing in it. The more there are, the nearer
/// they are to how it looks.
pub fn carved(triangles: &[[V3; 3]], most_pieces: usize) -> Vec<Sided> {
    let Some((laid, cells)) = lay(triangles) else {
        return Vec::new();
    };
    let ways = ways();
    let good = (GOOD * cells.len() as f64) as usize;
    let mut lots: Vec<Lot> = together(cells)
        .into_iter()
        .map(|cells| Lot::new(cells, &ways))
        .collect();
    let most_pieces = most_pieces.clamp(1, MOST_PIECES);
    while lots.len() < most_pieces {
        let worst = (0..lots.len()).max_by_key(|n| lots[*n].dents);
        let Some(worst) = worst.filter(|n| lots[*n].dents > good) else {
            break;
        };
        let Some(two) = lots[worst].cut(&ways) else {
            break;
        };
        lots.swap_remove(worst);
        let made = two.into_iter().flat_map(together);
        lots.extend(made.map(|cells| Lot::new(cells, &ways)));
    }
    wrap(triangles, &laid, &lots)
}

#[cfg(test)]
#[path = "carving_tests.rs"]
mod tests;
