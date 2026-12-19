//! A sprite sheet's checks: pixels that belong to no piece, and pieces
//! that overlap (`checks_of`), each with the area it's about, so its
//! warning can take the view there and be marked Confirmed, which keeps it
//! quiet for that area from then on. Worked out only when the pieces or
//! the picture change (`Checked`), as looking at every pixel is too slow
//! to do every frame.

use crate::library::Piece;

/// The most of each kind of warning listed: past it, one says how many
/// more there are.
pub(super) const MOST_LISTED: usize = 50;

/// What a warning is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CheckKind {
    /// Seen pixels outside every piece.
    Stray,
    /// Two pieces sharing pixels.
    Overlap,
}

/// One warning: what it's about, the area of the picture (left, top,
/// width, height in pixels) and what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Check {
    pub(super) kind: CheckKind,
    pub(super) area: [u32; 4],
    pub(super) words: String,
}

/// What checks are worked out from: the pieces, the confirmed areas and
/// the picture's size.
type CheckedFrom = (Vec<Piece>, Vec<[u32; 4]>, [u32; 2]);

/// The checks worked out last, and what they were worked out from.
#[derive(Default)]
pub(super) struct Checked {
    from: Option<CheckedFrom>,
    pub(super) checks: Vec<Check>,
    /// How many of each kind were left out past [`MOST_LISTED`].
    pub(super) more: usize,
}

impl Checked {
    /// The checks of `picture` cut into `pieces`, with the `confirmed`
    /// areas quiet: worked out again only when one of them changed.
    pub(super) fn of(
        &mut self,
        picture: &image::RgbaImage,
        pieces: &[Piece],
        confirmed: &[[u32; 4]],
    ) -> &[Check] {
        let size = [picture.width(), picture.height()];
        let same = self
            .from
            .as_ref()
            .is_some_and(|(p, c, s)| p == pieces && c == confirmed && *s == size);
        if !same {
            let (checks, more) = checks_of(picture, pieces, confirmed);
            self.checks = checks;
            self.more = more;
            self.from = Some((pieces.to_vec(), confirmed.to_vec(), size));
        }
        &self.checks
    }
}

/// Whether `inner` lies wholly in `outer`.
fn within(inner: [u32; 4], outer: [u32; 4]) -> bool {
    let end = |at: u32, long: u32| u64::from(at) + u64::from(long);
    inner[0] >= outer[0]
        && inner[1] >= outer[1]
        && end(inner[0], inner[2]) <= end(outer[0], outer[2])
        && end(inner[1], inner[3]) <= end(outer[1], outer[3])
}

/// Whether a warning about `area` is kept quiet by a confirmed area.
pub(super) fn is_confirmed(area: [u32; 4], confirmed: &[[u32; 4]]) -> bool {
    confirmed.iter().any(|c| within(area, *c))
}

/// The pixels seen in `picture` outside every one of `pieces`, as patches
/// of touching pixels (corners count), and the pieces that overlap, each
/// a warning unless a `confirmed` area holds it; at most [`MOST_LISTED`]
/// of each kind, and how many more were left out.
pub(super) fn checks_of(
    picture: &image::RgbaImage,
    pieces: &[Piece],
    confirmed: &[[u32; 4]],
) -> (Vec<Check>, usize) {
    let mut checks = Vec::new();
    let mut more = 0;
    for area in stray_patches(picture, pieces) {
        if is_confirmed(area, confirmed) {
            continue;
        }
        if checks.len() >= MOST_LISTED {
            more += 1;
            continue;
        }
        let [x, y, w, h] = area;
        checks.push(Check {
            kind: CheckKind::Stray,
            area,
            words: format!("Pixels at x {x}, y {y} ({w} × {h}) belong to no piece."),
        });
    }
    let strays = checks.len();
    for (a, b, area) in overlaps(pieces) {
        if is_confirmed(area, confirmed) {
            continue;
        }
        if checks.len() - strays >= MOST_LISTED {
            more += 1;
            continue;
        }
        checks.push(Check {
            kind: CheckKind::Overlap,
            area,
            words: format!(
                "{} overlaps {} by {} × {} px.",
                pieces[a].name, pieces[b].name, area[2], area[3]
            ),
        });
    }
    (checks, more)
}

/// The boxes round each patch of seen pixels outside every piece, in
/// reading order of where each patch starts.
fn stray_patches(picture: &image::RgbaImage, pieces: &[Piece]) -> Vec<[u32; 4]> {
    let (w, h) = (picture.width() as usize, picture.height() as usize);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    // Every pixel some piece covers, row by row.
    let mut covered = vec![false; w * h];
    for piece in pieces {
        let x0 = (piece.x as usize).min(w);
        let x1 = (piece.x as usize).saturating_add(piece.w as usize).min(w);
        let y0 = (piece.y as usize).min(h);
        let y1 = (piece.y as usize).saturating_add(piece.h as usize).min(h);
        for row in y0..y1 {
            covered[row * w + x0..row * w + x1].fill(true);
        }
    }
    let seen = |i: usize| picture.as_raw()[i * 4 + 3] > 0;
    let mut patches = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if covered[start] || !seen(start) {
            continue;
        }
        // A patch: every stray pixel touching it, marked covered once found.
        covered[start] = true;
        stack.push(start);
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let n = ny as usize * w + nx as usize;
                    if !covered[n] && seen(n) {
                        covered[n] = true;
                        stack.push(n);
                    }
                }
            }
        }
        patches.push([
            left as u32,
            top as u32,
            (right - left + 1) as u32,
            (bottom - top + 1) as u32,
        ]);
    }
    patches
}

/// The pairs of `pieces` that share pixels, by their places in it, each
/// with the box they share: sorted by their left edges, each piece is
/// only weighed against those starting before it ends.
fn overlaps(pieces: &[Piece]) -> Vec<(usize, usize, [u32; 4])> {
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by_key(|&n| pieces[n].x);
    let end = |at: u32, long: u32| u64::from(at) + u64::from(long);
    let mut found = Vec::new();
    for (k, &a) in order.iter().enumerate() {
        let pa = &pieces[a];
        for &b in &order[k + 1..] {
            let pb = &pieces[b];
            if u64::from(pb.x) >= end(pa.x, pa.w) {
                break;
            }
            let left = pa.x.max(pb.x);
            let top = pa.y.max(pb.y);
            let right = end(pa.x, pa.w).min(end(pb.x, pb.w));
            let bottom = end(pa.y, pa.h).min(end(pb.y, pb.h));
            if right > u64::from(left) && bottom > u64::from(top) {
                let (first, second) = if a < b { (a, b) } else { (b, a) };
                found.push((
                    first,
                    second,
                    [
                        left,
                        top,
                        (right - u64::from(left)) as u32,
                        (bottom - u64::from(top)) as u32,
                    ],
                ));
            }
        }
    }
    found.sort_unstable();
    found
}

#[cfg(test)]
#[path = "sheet_checks_tests.rs"]
mod tests;
