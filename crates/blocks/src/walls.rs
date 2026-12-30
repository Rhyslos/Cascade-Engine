//! Walls one after another along a line, a piece of its own joining each two: none
//! runs into the next.

use crate::faces::{Block, Face, Trouble};
use crate::{V3, plus};
use std::collections::BTreeMap;

/// How two walls are joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corners {
    /// By a square piece where they meet square, and by an angled one where they don't.
    #[default]
    Square,
    /// By one that comes to a point, however they meet.
    Pointed,
    /// By a round one.
    Round,
}

/// Turned less than this, two walls go straight on: in degrees.
const STRAIGHT: f64 = 0.5;
/// How far each side of a round corner turns at most, in degrees.
const ROUND: f64 = 7.5;
/// The most a corner comes to a point: turned further back it's cut off.
const POINTED: f64 = 140.0;
/// The least there is of a wall between its corners, in metres.
const LEAST: f64 = 0.01;

type On = [f64; 2];

/// Where one wall ends and the next begins, from above: the left and right of either,
/// and the outline between them outside, from the first's to the next's.
#[derive(Debug)]
struct Joint {
    ends: [On; 2],
    starts: [On; 2],
    /// Which side's outside, if it turns: 0 for the left.
    outside: Option<(usize, Vec<On>)>,
    /// How much of each wall it takes.
    takes: f64,
    is_round: bool,
}

fn along(a: On, way: On, far: f64) -> On {
    [a[0] + way[0] * far, a[1] + way[1] * far]
}

/// The way to the left of `way`, seen from above with forward up.
fn left_of([x, z]: On) -> On {
    [-z, x]
}

/// How the walls `half` as thick twice, that go `a` and then `b`, are joined at `at`.
fn joined(at: On, [a, b]: [On; 2], half: f64, corners: Corners) -> Result<Joint, Trouble> {
    let turn = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]);
    let sides = |at: On, way: On| [half, -half].map(|far| along(at, left_of(way), far));
    let much = turn.abs();
    if much.to_degrees() < STRAIGHT {
        // Both as if it went the way between the two.
        let both = sides(at, along(a, b, 1.0).map(|v| v / (2.0 * (0.5 * much).cos())));
        return Ok(Joint {
            ends: both,
            starts: both,
            outside: None,
            takes: 0.0,
            is_round: false,
        });
    }
    if much.to_degrees() > 179.0 {
        return Err(Trouble::Crosses);
    }
    let takes = half * (0.5 * much).tan();
    let ends = sides(along(at, a, -takes), a);
    let mut starts = sides(along(at, b, takes), b);
    let inside = usize::from(turn < 0.0);
    // To the last bit the same one.
    starts[inside] = ends[inside];
    let outside = 1 - inside;
    let (from, to, about) = (ends[outside], starts[outside], ends[inside]);
    let point = along(along(at, at, 1.0), about, -1.0);
    let is_square = (much.to_degrees() - 90.0).abs() < STRAIGHT;
    let between = match corners {
        Corners::Square if is_square => vec![point],
        Corners::Square => Vec::new(),
        Corners::Pointed if much.to_degrees() > POINTED => Vec::new(),
        Corners::Pointed => vec![point],
        Corners::Round => {
            let count = (much.to_degrees() / ROUND).ceil() as usize;
            let arm = along(from, about, -1.0);
            (1..count)
                .map(|n| {
                    let (sin, cos) = (turn * n as f64 / count as f64).sin_cos();
                    let turned = [arm[0] * cos - arm[1] * sin, arm[0] * sin + arm[1] * cos];
                    along(about, turned, 1.0)
                })
                .collect()
        }
    };
    let round = [vec![from], between, vec![to]].concat();
    Ok(Joint {
        ends,
        starts,
        outside: Some((outside, round)),
        takes,
        is_round: corners == Corners::Round,
    })
}

/// Whether two shapes seen from above, that bend inwards nowhere, lie over each other.
fn overlap(a: &[On], b: &[On]) -> bool {
    let apart = |one: &[On], other: &[On]| {
        (0..one.len()).any(|n| {
            let (from, to) = (one[n], one[(n + 1) % one.len()]);
            let way = left_of([to[0] - from[0], to[1] - from[1]]);
            let long = way[0].hypot(way[1]).max(1.0e-12);
            let far = |at: &On| ((at[0] - from[0]) * way[0] + (at[1] - from[1]) * way[1]) / long;
            let ends = |all: &[On]| {
                let far = all.iter().map(far);
                far.fold([f64::MAX, f64::MIN], |[a, b], v| [a.min(v), b.max(v)])
            };
            let (own, others) = (ends(one), ends(other));
            own[1] <= others[0] + 1.0e-6 || others[1] <= own[0] + 1.0e-6
        })
    };
    !apart(a, b) && !apart(b, a)
}

/// The shape as it's put together: corners from above by where they are, each low and
/// high.
struct Making {
    block: Block,
    had: BTreeMap<[i64; 2], u32>,
    high: f64,
}

impl Making {
    fn corner(&mut self, at: On) -> u32 {
        let key = at.map(|v| (v * 1.0e6).round() as i64);
        if let Some(n) = self.had.get(&key) {
            return *n;
        }
        let n = self.block.corners.len() as u32;
        self.had.insert(key, n);
        for y in [0.0, self.high] {
            self.block.corners.push([at[0], y, at[1]]);
        }
        n
    }

    fn face(&mut self, ring: Vec<u32>, wears: u16) -> usize {
        self.block.faces.push(Face {
            rings: vec![ring],
            wears,
            ..Face::default()
        });
        self.block.faces.len() - 1
    }

    /// A piece `round` from above: its foot and its top.
    fn piece(&mut self, round: &[On], wears: u16) {
        let mut ring: Vec<u32> = round.iter().map(|at| self.corner(*at)).collect();
        self.face(ring.iter().map(|n| n + 1).collect(), wears);
        ring.reverse();
        self.face(ring, wears);
    }

    /// The side under the edge from `a` to `b` of a piece.
    fn side(&mut self, a: On, b: On, wears: u16) -> usize {
        let [a, b] = [a, b].map(|at| self.corner(at));
        self.face(vec![a, b, b + 1, a + 1], wears)
    }
}

impl Block {
    /// Walls `thick` and `high` along `line`, right and forward from above at its middle,
    /// back to its first place if it's `closed`: joined by pieces of their own, whose
    /// faces wear 1.
    pub fn walls(
        line: &[On],
        closed: bool,
        [thick, high]: [f64; 2],
        corners: Corners,
    ) -> Result<Self, Trouble> {
        let count = line.len();
        let walls = if closed {
            count
        } else {
            count.saturating_sub(1)
        };
        if walls == 0 || (closed && count < 3) {
            return Err(Trouble::Nothing);
        }
        let half = 0.5 * thick;
        let mut ways = Vec::with_capacity(walls);
        for n in 0..walls {
            let (from, to) = (line[n], line[(n + 1) % count]);
            let by = [to[0] - from[0], to[1] - from[1]];
            let long = by[0].hypot(by[1]);
            if long < LEAST {
                return Err(Trouble::Short);
            }
            ways.push((by.map(|v| v / long), long));
        }
        // The one at each wall's end, on to the next.
        let mut joints: Vec<Joint> = Vec::new();
        for n in 0..if closed { walls } else { walls - 1 } {
            let next = (n + 1) % walls;
            let ways = [ways[n].0, ways[next].0];
            joints.push(joined(line[(n + 1) % count], ways, half, corners)?);
        }
        let ends_at = |at: On, way: On| [half, -half].map(|far| along(at, left_of(way), far));
        let mut rounds = Vec::with_capacity(walls);
        for n in 0..walls {
            let before = (n + walls - 1) % walls;
            let first = joints.get(before).filter(|_| closed || n > 0);
            let last = joints.get(n);
            let takes = [first, last].map(|joint| joint.map_or(0.0, |joint| joint.takes));
            if ways[n].1 - takes[0] - takes[1] < LEAST {
                return Err(Trouble::Short);
            }
            let from = first.map_or_else(|| ends_at(line[n], ways[n].0), |joint| joint.starts);
            let to = (n + 1) % count;
            let to = last.map_or_else(|| ends_at(line[to], ways[n].0), |joint| joint.ends);
            rounds.push([from[0], to[0], to[1], from[1]]);
        }
        for a in 0..walls {
            for b in a + 1..walls {
                let beside = b == a + 1 || (closed && a == 0 && b == walls - 1);
                if !beside && overlap(&rounds[a], &rounds[b]) {
                    return Err(Trouble::Crosses);
                }
            }
        }
        let mut made = Making {
            block: Self::default(),
            had: BTreeMap::new(),
            high,
        };
        // Each wall's left and right side.
        let mut sides = Vec::with_capacity(walls);
        for (n, round) in rounds.iter().enumerate() {
            made.piece(round, 0);
            let [a, b, c, d] = *round;
            sides.push([made.side(a, b, 0), made.side(c, d, 0)]);
            if !closed && n == 0 {
                made.side(d, a, 0);
            }
            if !closed && n == walls - 1 {
                made.side(b, c, 0);
            }
        }
        for (n, joint) in joints.iter().enumerate() {
            let Some((outside, round)) = &joint.outside else {
                continue;
            };
            let about = joint.ends[1 - outside];
            let mut outline = round.clone();
            if *outside == 1 {
                outline.reverse();
            }
            made.piece(&[vec![about], outline.clone()].concat(), 1);
            let edges = outline.windows(2);
            let sided = edges.map(|ends| made.side(ends[0], ends[1], 1));
            let mut faces: Vec<usize> = sided.collect();
            if joint.is_round {
                if *outside == 1 {
                    faces.reverse();
                }
                let next = (n + 1) % walls;
                made.block.bend(sides[n][*outside], &faces);
                // The next wall's bricks go on from its, but for the first's.
                if let Some(last) = faces.last().filter(|_| next > 0) {
                    made.block.goes_on(*last, sides[next][*outside]);
                }
            }
        }
        if made.block.holds() < 0.0 {
            made.block.turn_out();
        }
        made.block.check()?;
        Ok(made.block)
    }

    /// Has the faces `round`, one beside the next, seem one that's bent, and the picture
    /// go on over them from the face `before`.
    pub(crate) fn bend(&mut self, before: usize, round: &[usize]) {
        let mut last = before;
        for n in round {
            self.faces[*n].bends = true;
            self.goes_on(last, *n);
            last = *n;
        }
    }

    /// Has the picture on the face `n` go on from where it's come to on the face `last`, at
    /// the edge they share.
    fn goes_on(&mut self, last: usize, n: usize) {
        let is_on = |a: &u32| self.faces[n].corners().any(|b| b == *a);
        let shared = self.faces[last].corners().find(is_on);
        let Some(at) = shared.filter(|_| last != n) else {
            return;
        };
        let at = self.corners[at as usize];
        let [come, is] = [last, n].map(|n| self.lies(n, at)[0]);
        self.faces[n].laid.moved[0] += is - come;
    }

    /// Which way each corner of each face is lit as facing, by [`Self::lit`].
    pub fn lighting(&self) -> Lighting {
        let mut beside = vec![Vec::new(); self.corners.len()];
        for (n, face) in self.faces.iter().enumerate() {
            face.corners()
                .for_each(|corner| beside[corner as usize].push(n));
        }
        Lighting {
            outs: (0..self.faces.len()).map(|n| self.out(n)).collect(),
            beside,
        }
    }

    /// Which way the face `n` is lit as facing at its `corner`: straight out, or between
    /// it and those it bends into.
    pub fn lit(&self, by: &Lighting, n: usize, corner: u32) -> V3 {
        let own = by.outs[n];
        if !self.faces[n].bends {
            return own;
        }
        let near = |other: &usize, least: f64| crate::dot(own, by.outs[*other]) > least;
        let beside = &by.beside[corner as usize];
        // One that's flat it goes on into as that faces.
        let flat = beside
            .iter()
            .find(|n| !self.faces[**n].bends && near(n, 0.96));
        if let Some(flat) = flat {
            return by.outs[*flat];
        }
        let bent = beside
            .iter()
            .filter(|n| self.faces[**n].bends && near(n, 0.7));
        let sum = bent.fold([0.0; 3], |sum, n| plus(sum, by.outs[*n], 1.0));
        crate::unit(sum).unwrap_or(own)
    }
}

/// What [`Block::lit`] goes by: which way each face is turned, and which go round each
/// corner.
#[derive(Debug, Clone)]
pub struct Lighting {
    outs: Vec<V3>,
    beside: Vec<Vec<usize>>,
}
