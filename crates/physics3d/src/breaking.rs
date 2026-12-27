//! Solids broken up: shattered round places inside them, or sliced by a flat
//! cut. Each bit is what's nearer its own place than any other's.

use crate::general::far_apart;
use crate::maths::{M3, Turn, V3, least, most, v3};
use crate::shapes::Convex;
use crate::solids::Sided;

/// Two pieces this near each other hold together.
const TOUCHES: f32 = 0.002;
/// Thinner than this much of how wide its bits would be, something breaks
/// straight through.
const THIN: f32 = 0.7;
/// Corners this near each other are one.
const ONE: f32 = 1.0e-5;

/// A flat cut: what's no farther than `far` along `out` stays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    /// The way out of what stays, one unit long.
    pub out: V3,
    /// How far along that it is.
    pub far: f32,
}

/// A solid with flat sides that never bends inwards, as it's cut.
#[derive(Debug, Clone)]
struct Lump {
    sides: Vec<Vec<V3>>,
}

/// Where the cut goes through the line from `a` to `b`, each so far over it.
fn through([a, b]: [V3; 2], [over_a, over_b]: [f32; 2]) -> V3 {
    a + (b - a) * (over_a / (over_a - over_b))
}

impl Lump {
    fn of(solid: &dyn Convex, at: V3, turn: &M3) -> Self {
        let mut sides = Vec::new();
        solid.skin(&mut |three| sides.push(three.map(|p| at + turn.turn(p)).to_vec()));
        Self { sides }
    }

    fn corners(&self) -> impl Iterator<Item = V3> + '_ {
        self.sides.iter().flatten().copied()
    }

    /// How far from `at` its farthest corner is.
    fn reach(&self, at: V3) -> f32 {
        self.corners()
            .fold(0.0, |far, p| most(far, (p - at).length()))
    }

    /// Whether the place `at` is in it.
    fn holds(&self, at: V3) -> bool {
        self.sides.iter().all(|side| {
            let out = (side[1] - side[0]).cross(side[2] - side[0]);
            (at - side[0]).dot(out) <= 0.0
        })
    }

    /// How much room it takes.
    fn room(&self) -> f32 {
        let from = self.sides.first().map_or(V3::ZERO, |side| side[0]);
        let of = |side: &Vec<V3>| {
            let pairs = side.windows(2).skip(1);
            pairs
                .map(|two| (side[0] - from).dot((two[0] - from).cross(two[1] - from)))
                .sum::<f32>()
        };
        self.sides.iter().map(of).sum::<f32>() * (1.0 / 6.0)
    }

    /// What's left of it by `cut`, and whether that took any of it.
    fn cut(self, cut: &Cut) -> (Option<Self>, bool) {
        let over = |p: V3| p.dot(cut.out) - cut.far;
        let (mut highest, mut lowest) = (f32::NEG_INFINITY, f32::INFINITY);
        for p in self.corners() {
            let over = over(p);
            (highest, lowest) = (most(highest, over), least(lowest, over));
        }
        if highest <= ONE {
            return (Some(self), false);
        }
        if lowest >= -ONE {
            return (None, true);
        }
        let mut sides = Vec::with_capacity(self.sides.len() + 1);
        let mut rim: Vec<V3> = Vec::new();
        for side in &self.sides {
            let mut kept = Vec::with_capacity(side.len() + 1);
            for (n, a) in side.iter().enumerate() {
                let b = side[(n + 1) % side.len()];
                let (over_a, over_b) = (over(*a), over(b));
                if over_a <= 0.0 {
                    kept.push(*a);
                }
                if (over_a <= 0.0) != (over_b <= 0.0) {
                    let p = through([*a, b], [over_a, over_b]);
                    kept.push(p);
                    if !rim.iter().any(|q| (*q - p).length_squared() < ONE * ONE) {
                        rim.push(p);
                    }
                }
            }
            if kept.len() >= 3 {
                sides.push(kept);
            }
        }
        if rim.len() >= 3 {
            go_round(&mut rim, cut.out);
            sides.push(rim);
        }
        (Some(Self { sides }), true)
    }
}

/// Puts the corners of a flat side facing `out` in order round it.
fn go_round(rim: &mut [V3], out: V3) {
    let middle = rim.iter().fold(V3::ZERO, |all, p| all + *p) * (1.0 / rim.len() as f32);
    let across = (rim[0] - middle).unit_or(out.beside());
    let up = out.cross(across);
    // Goes from 0 to 4 as the angle goes round once.
    let round = |p: &V3| {
        let from = *p - middle;
        let (x, y) = (from.dot(across), from.dot(up));
        let share = y / most(x.abs() + y.abs(), 1.0e-30);
        if x >= 0.0 {
            if share >= 0.0 { share } else { 4.0 + share }
        } else {
            2.0 - share
        }
    };
    rim.sort_by(|a, b| round(a).total_cmp(&round(b)));
}

/// A solid to break, where it is, and whose it is.
#[derive(Debug, Clone, Copy)]
pub struct Whole<'a> {
    /// The solid.
    pub solid: &'a dyn Convex,
    /// Its middle.
    pub at: V3,
    /// How it's turned.
    pub turn: Turn,
    /// Whose it is: whatever number whoever asks gives it.
    pub of: usize,
}

/// One of the pieces of a bit.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Whose it is.
    pub of: usize,
    /// Its corners.
    pub corners: Vec<V3>,
    /// How much room it takes.
    pub room: f32,
}

/// A bit of what broke.
#[derive(Debug, Clone, PartialEq)]
pub struct Bit {
    /// The solids it's made of.
    pub pieces: Vec<Piece>,
    /// Every cut that made it.
    pub cuts: Vec<Cut>,
    /// Its middle, and how much room it takes.
    pub middle: V3,
    /// How much room it takes.
    pub room: f32,
}

/// What `cuts` leave of `wholes`, as one bit or as several where it doesn't hold
/// together: `apart` says whether those are told apart.
fn left(wholes: &[(usize, Lump)], cuts: &[Cut], apart: bool, bits: &mut Vec<Bit>) {
    let mut used: Vec<Cut> = Vec::new();
    let mut found: Vec<(Piece, Sided)> = Vec::new();
    for (of, whole) in wholes {
        let mut lump = Some(whole.clone());
        for cut in cuts {
            let Some(now) = lump.take() else {
                break;
            };
            let (left, took) = now.cut(cut);
            lump = left;
            if took && !used.contains(cut) {
                used.push(*cut);
            }
        }
        let Some(lump) = lump else {
            continue;
        };
        let corners: Vec<V3> = lump.corners().collect();
        // A sliver too thin to be anything is dust.
        let Ok(solid) = Sided::wrapped(&corners) else {
            continue;
        };
        let room = lump.room();
        found.push((
            Piece {
                of: *of,
                corners: solid.corners().to_vec(),
                room,
            },
            solid,
        ));
    }
    while let Some((piece, solid)) = found.pop() {
        let (mut pieces, mut solids) = (vec![piece], vec![solid]);
        let mut n = 0;
        while n < solids.len() {
            let mut at = 0;
            while at < found.len() {
                if !apart || touch(&solids[n], &found[at].1) {
                    let (piece, solid) = found.swap_remove(at);
                    pieces.push(piece);
                    solids.push(solid);
                } else {
                    at += 1;
                }
            }
            n += 1;
        }
        let room: f32 = pieces.iter().map(|p| p.room).sum();
        let middle = pieces.iter().zip(&solids).fold(V3::ZERO, |all, (p, s)| {
            all + s.bulk().middle * (p.room / most(room, 1.0e-30))
        });
        bits.push(Bit {
            pieces,
            cuts: used.clone(),
            middle,
            room,
        });
    }
}

/// Whether two solids in the same ways touch, or as good as.
pub fn touch(a: &Sided, b: &Sided) -> bool {
    far_apart(a, &M3::NONE, b, &M3::NONE, V3::ZERO).0 < TOUCHES
}

fn lumps(wholes: &[Whole<'_>]) -> Vec<(usize, Lump)> {
    let of = |w: &Whole<'_>| (w.of, Lump::of(w.solid, w.at, &w.turn.table()));
    wholes.iter().map(of).collect()
}

/// Which way something measuring `size` is thinnest, and how thin.
fn thinnest(size: V3) -> (V3, f32) {
    let ways = [
        (v3(1.0, 0.0, 0.0), size.x),
        (v3(0.0, 1.0, 0.0), size.y),
        (v3(0.0, 0.0, 1.0), size.z),
    ];
    let first = ways[0];
    ways.into_iter()
        .fold(first, |thin, way| if way.1 < thin.1 { way } else { thin })
}

/// The cube root of `v`, near enough.
fn root(v: f32) -> f32 {
    let from = most(v, 1.0e-12);
    (0..24).fold(most(from, 1.0), |root, _| {
        root - (root * root * root - from) / (3.0 * root * root)
    })
}

/// Places inside `wholes` to break them round: `count` of them, every other one
/// nearer `near`, if that's given. `chance` gives numbers from 0 to 1.
pub fn places(
    wholes: &[Whole<'_>],
    count: usize,
    near: Option<V3>,
    chance: &mut dyn FnMut() -> f32,
) -> Vec<V3> {
    let lumps = lumps(wholes);
    let rooms: Vec<f32> = lumps.iter().map(|(_, lump)| lump.room()).collect();
    let all: f32 = rooms.iter().sum();
    // How wide a bit is, were they all cubes.
    let least_side = root(all / most(count as f32, 1.0));
    let mut found = Vec::with_capacity(count);
    for _ in 0..count * 24 {
        if found.len() >= count {
            break;
        }
        // The more room one takes, the more of them are in it.
        let mut goes = chance() * all;
        let which = rooms.iter().position(|room| {
            goes -= room;
            goes <= 0.0
        });
        let Some(whole) = wholes.get(which.unwrap_or(0)) else {
            break;
        };
        // In its own ways, or a thin one lying askew would hardly be hit.
        let own = whole.solid.bounds(V3::ZERO, &M3::NONE);
        let share = v3(chance(), chance(), chance());
        let mut at = whole.at
            + whole
                .turn
                .turn(own.low + (own.high - own.low).each_by(share));
        if let Some(near) = near.filter(|_| found.len() % 2 == 0) {
            at = near + (at - near) * chance();
        }
        // A wall or a pane breaks straight through, or its bits would be held
        // like keystones: all their places are halfway into it.
        let (thin, wide) = thinnest(own.high - own.low);
        if wide < THIN * least_side {
            let way = whole.turn.turn(thin);
            let middle = whole.at + whole.turn.turn((own.low + own.high) * 0.5);
            at += way * (middle - at).dot(way);
        }
        if lumps.iter().any(|(_, lump)| lump.holds(at)) {
            found.push(at);
        }
    }
    found
}

/// `wholes`, all of one thing, broken round each of `round`. `apart` has what
/// doesn't hold together be bits of their own.
pub fn shattered(wholes: &[Whole<'_>], round: &[V3], apart: bool) -> Vec<Bit> {
    let lumps = lumps(wholes);
    let mut bits = Vec::new();
    for (n, own) in round.iter().enumerate() {
        let mut others: Vec<(f32, V3)> = (round.iter().enumerate())
            .filter(|(m, _)| *m != n)
            .map(|(_, other)| ((*other - *own).length(), *other))
            .filter(|(far, _)| *far > ONE)
            .collect();
        others.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Past twice as far as it goes, none takes any more off it.
        let reach = (lumps.iter()).fold(0.0, |far, (_, lump)| most(far, lump.reach(*own)));
        let near = others.iter().take_while(|(far, _)| *far < 2.0 * reach);
        let cuts: Vec<Cut> = near
            .map(|(far, other)| {
                let out = (*other - *own) * (1.0 / far);
                Cut {
                    out,
                    far: out.dot((*other + *own) * 0.5),
                }
            })
            .collect();
        left(&lumps, &cuts, apart, &mut bits);
    }
    bits
}

/// `wholes`, all of one thing, sliced flat through `at`, facing `out`.
pub fn sliced(wholes: &[Whole<'_>], at: V3, out: V3, apart: bool) -> Vec<Bit> {
    let out = out.unit_or(V3::UP);
    let lumps = lumps(wholes);
    let mut bits = Vec::new();
    for out in [out, -out] {
        let far = out.dot(at);
        left(&lumps, &[Cut { out, far }], apart, &mut bits);
    }
    bits
}

#[cfg(test)]
#[path = "breaking_tests.rs"]
mod tests;
