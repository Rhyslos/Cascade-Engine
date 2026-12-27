//! Still things side by side, pushed against as if they were one: a side of
//! one of them counts only where none of the others covers it. Without this
//! something sliding over a floor of boxes trips on sides that aren't really
//! there.

use crate::general;
use crate::maths::{M3, V3, least};
use crate::shapes::{Convex, Shape, Side};
use crate::touching::{Touch, lie_within};

/// How far past a side it's looked whether something covers it: steps and gaps
/// up to this count as level.
const PAST: f32 = 0.012;
/// A side this near a place is one it lies on.
const NEAR: f32 = 1.5 * PAST;
/// Pushed out by another side than it was found at, never farther than this.
const FAR_OUT: f32 = 0.1;
/// As near outside a side as this is on it.
const HAIR: f32 = 1.0e-4;

/// A still part near something loose, from the loose one's middle.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Still<'a> {
    pub(crate) shape: &'a Shape,
    pub(crate) table: &'a M3,
    pub(crate) at: V3,
}

/// A flat side of a still part.
#[derive(Debug, Clone, Copy)]
struct Face {
    out: V3,
    /// How far along that it is from the loose one's middle.
    level: f32,
    /// Which of the ground's triangles, if it's one.
    which: usize,
}

impl Still<'_> {
    fn own(&self, at: V3) -> V3 {
        self.table.back(at - self.at)
    }

    /// Its flat sides: of ground, those near the place `at`.
    fn faces(&self, at: V3, into: &mut Vec<Face>) {
        into.clear();
        let mut add = |out: V3, level: f32, which: usize| {
            let out = self.table.turn(out);
            into.push(Face {
                out,
                level: level + out.dot(self.at),
                which,
            });
        };
        match self.shape {
            Shape::Ground(ground) => ground.flats_near(self.own(at), NEAR, &mut add),
            shape => shape.solid().flats(&mut |out, level| add(out, level, 0)),
        }
    }

    /// Whether the place `at` is in it.
    fn holds(&self, at: V3) -> bool {
        let own = self.own(at);
        match self.shape {
            Shape::Box { half, .. } => {
                let off = own.sizes() - *half;
                off.x <= HAIR && off.y <= HAIR && off.z <= HAIR
            }
            Shape::Ground(ground) => ground.is_under(own, 2.0 * NEAR),
            shape => {
                let dot = Shape::Ball { round: HAIR };
                general::far_apart(shape.solid(), &M3::NONE, dot.solid(), &M3::NONE, own).0 <= 0.0
            }
        }
    }

    /// Where `own`, turned by `turn`, touches its side `face` alone.
    fn against(&self, face: &Face, own: &dyn Convex, turn: &M3) -> Touch {
        let (mut flat, mut side) = (Side::default(), Side::default());
        match self.shape {
            Shape::Ground(ground) => ground.flat(face.which, &mut flat),
            shape => shape.solid().side(self.table.back(face.out), &mut flat),
        }
        if !flat.is_flat() {
            return Touch::NONE;
        }
        let flat = flat.stood(self.at, self.table);
        own.side(-turn.back(face.out), &mut side);
        let round = own.round() + self.shape.solid().round();
        let under = self.shape.solid().round();
        lie_within(&flat, &side.stood(V3::ZERO, turn), round, under, HAIR).bent([0.0, side.bends])
    }
}

/// Whether the side `face` is covered at `at` by any of `stills` but the one
/// numbered `me`, whose sides `faces` are.
fn is_covered(face: &Face, at: V3, faces: &[Face], stills: &[Still<'_>], me: usize) -> bool {
    let mut past = at + face.out * (face.level - face.out.dot(at) + PAST);
    // Well inside its other sides, so an edge level with the next one's counts
    // as covered.
    for other in faces {
        let deep = other.level - other.out.dot(past);
        if deep < PAST && other.out.dot(face.out).abs() < 0.9 {
            past -= other.out * (PAST - deep);
        }
    }
    let others = stills.iter().enumerate().filter(|(n, _)| *n != me);
    others.into_iter().any(|(_, still)| still.holds(past))
}

/// How `own`, turned by `turn`, is really pushed where it touches the one of
/// `stills` numbered `me` as `touch` tells, out of that and into `own`, from
/// `own`'s middle. None where that's as it should be.
pub(crate) fn mended(
    own: &dyn Convex,
    turn: &M3,
    touch: &Touch,
    stills: &[Still<'_>],
    me: usize,
) -> Option<Touch> {
    let still = stills.get(me)?;
    let points = touch.points();
    let on = |n: usize| points[n].at - touch.way * (0.5 * points[n].gap);
    let mut faces: Vec<Face> = Vec::new();
    still.faces(on(0), &mut faces);
    let lies_on = |f: &Face| (0..points.len()).all(|n| (f.out.dot(on(n)) - f.level).abs() < NEAR);
    let is_lost = |f: &Face, touch: &Touch| {
        let points = touch.points();
        points.iter().all(|p| {
            let at = p.at - touch.way * (0.5 * p.gap);
            is_covered(f, at, &faces, stills, me)
        })
    };
    let mut is_any_hidden = false;
    let mut kept: Option<(f32, &Face)> = None;
    for face in &faces {
        let leans = face.out.dot(touch.way);
        if leans <= 1.0e-4 {
            continue;
        }
        let is_on = lies_on(face);
        if (is_on || leans > 0.999) && is_lost(face, touch) {
            is_any_hidden = true;
        } else if is_on && kept.is_none_or(|(most, _)| leans > most) {
            kept = Some((leans, face));
        }
    }
    if !is_any_hidden {
        return None;
    }
    if let Some((_, face)) = kept {
        return Some(still.against(face, own, turn));
    }
    // By the nearest open side it isn't pushed away from: with none, its
    // neighbours hold it.
    let mut best = Touch::NONE;
    let mut far = f32::NEG_INFINITY;
    let is_deep = touch.nearest() < -2.0 * PAST;
    for face in &faces {
        if face.out.dot(touch.way) < -1.0e-4 {
            continue;
        }
        let made = still.against(face, own, turn);
        let gap = least(made.nearest(), 1.0e9);
        if !made.is_none() && gap > far && (gap > -FAR_OUT || is_deep) && !is_lost(face, &made) {
            (best, far) = (made, gap);
        }
    }
    Some(best)
}
