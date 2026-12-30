//! The sun's own pictures of a level, which its shadows are read from: a small one
//! of what's near the eye, where they're sharp, and wider ones farther off.

use crate::eye::{Eye, V3, Width, along, cross, dot, unit};
use bytemuck::{Pod, Zeroable};

/// How many of them there are at most: the drawing program counts on it too.
pub(crate) const MOST_SUNS: usize = 4;
/// How far ahead of the eye each one shows, in units.
const ENDS: [f32; MOST_SUNS] = [9.0, 30.0, 90.0, 260.0];
/// The same without a graphics card.
const FEW_ENDS: [f32; 2] = [22.0, 120.0];
/// How wide each is where everything's seen at its own size, for how high the
/// picture is.
const FLAT_REACHES: [f32; MOST_SUNS] = [1.0, 2.0, 4.0, 8.0];
/// How far towards the sun something may be and still throw a shadow, in units, and
/// for how far its picture reaches.
const FAR: f32 = 400.0;
const FAR_FOR: f32 = 2.0;
/// From this one on they move by a good part of themselves at a time, so they're
/// seldom drawn again as the eye goes.
const LAZY: usize = 2;
/// How much that is, for how far one reaches.
const LEAP: f32 = 1.0 / 16.0;

/// One of the sun's pictures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sun {
    /// Its right, up, and the way its light goes.
    pub(crate) ways: [V3; 3],
    middle: V3,
    /// How far it sees to each side, and towards the sun and away from it.
    reach: f32,
    far: f32,
    /// How big a dot of it is, in units.
    pub(crate) dot: f32,
}

/// What the drawing program knows of them all.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Told {
    right: [f32; 4],
    up: [f32; 4],
    /// How many there are, and how much of all their pictures one is, across and
    /// down.
    head: [f32; 4],
    /// Of each: how far off the middle is across and up, one over how far it
    /// reaches, and how big a dot is.
    lies: [[f32; 4]; MOST_SUNS],
    /// How near it is for how far along, and what's added; and its corner.
    deep: [[f32; 4]; MOST_SUNS],
}

/// How many pictures of the sun there are, and how they lie on the one they share.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sheet {
    pub(crate) count: usize,
    /// How many dots wide each is.
    pub(crate) dots: u32,
}

impl Sheet {
    /// For a computer that draws `without_a_card` or with one, whose pictures are
    /// `most` dots wide at most.
    pub(crate) fn new(without_a_card: bool, most: u32) -> Self {
        let (count, dots) = if without_a_card {
            (FEW_ENDS.len(), 1024)
        } else {
            (MOST_SUNS, 2048)
        };
        Self {
            count,
            dots: dots.min(most / 2),
        }
    }

    /// How big the picture they share is.
    pub(crate) fn size(&self) -> [u32; 2] {
        [2 * self.dots, self.count.div_ceil(2) as u32 * self.dots]
    }

    /// Where the first dot of the picture `n` is.
    pub(crate) fn corner(&self, n: usize) -> [u32; 2] {
        [(n % 2) as u32 * self.dots, (n / 2) as u32 * self.dots]
    }
}

impl Sun {
    /// All of them for what `eye` sees, in a picture so many `edges` wide and high
    /// one unit ahead, `to_sun` being the way to it.
    pub(crate) fn all(eye: &Eye, edges: [f32; 2], to_sun: V3, sheet: Sheet) -> Vec<Self> {
        let ends = if sheet.count < MOST_SUNS {
            &FEW_ENDS[..]
        } else {
            &ENDS[..]
        };
        let one = |n: usize| {
            let (ahead, reach) = match eye.width {
                Width::Flat(units) => (0.0, units * FLAT_REACHES[n]),
                Width::Angle(_) => {
                    // A ball round this much of what's seen, a little of the one
                    // before it too.
                    let from = if n == 0 { 0.0 } else { 0.7 * ends[n - 1] };
                    ball_of(from, ends[n], edges)
                }
            };
            let looked = along(eye.at, eye.ways[2], ahead);
            Self::over(looked, reach, to_sun, sheet.dots, n >= LAZY)
        };
        (0..sheet.count).map(one).collect()
    }

    /// One of what's within `reach` of `looked`, so many `dots` wide.
    fn over(looked: V3, reach: f32, to_sun: V3, dots: u32, is_lazy: bool) -> Self {
        let to_sun = unit(to_sun, [0.0, 1.0, 0.0]);
        let forward = to_sun.map(|n| -n);
        let level = if to_sun[1].abs() > 0.99 {
            [0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let side = unit(cross(level, forward), [1.0, 0.0, 0.0]);
        let ways = [side, cross(forward, side), forward];
        let leap = if is_lazy { LEAP } else { 0.0 };
        let reach = reach * (1.0 + leap);
        // Moved by whole dots, so edges don't swim as the eye goes.
        let size = 2.0 * reach / dots as f32;
        let step = size * (leap * dots as f32 / 2.0).floor().max(1.0);
        let middle = ways.iter().fold([0.0; 3], |at, way| {
            along(at, *way, (dot(*way, looked) / step).round() * step)
        });
        Self {
            ways,
            middle,
            reach,
            far: FAR.max(FAR_FOR * reach),
            dot: size,
        }
    }

    /// Whether the shadow of what's within `round` of `at` may be seen in it.
    pub(crate) fn meets(&self, at: V3, round: f32) -> bool {
        let by = along(at, self.middle, -1.0);
        round > 0.5 * self.dot
            && dot(self.ways[0], by).abs() < self.reach + round
            && dot(self.ways[1], by).abs() < self.reach + round
            && dot(self.ways[2], by).abs() < self.far + round
    }

    /// Four columns, near the sun 1 and far 0.
    pub(crate) fn to_clip(self) -> [[f32; 4]; 4] {
        let [r, u, f] = self.ways;
        let row = |way: V3, by: f32, add: f32| {
            let [x, y, z] = way.map(|n| n * by);
            [x, y, z, add - dot(way, self.middle) * by]
        };
        let rows = [
            row(r, 1.0 / self.reach, 0.0),
            row(u, 1.0 / self.reach, 0.0),
            row(f, -0.5 / self.far, 0.5),
            [0.0, 0.0, 0.0, 1.0],
        ];
        [0, 1, 2, 3].map(|c| [0, 1, 2, 3].map(|r| rows[r][c]))
    }
}

impl Told {
    /// Of `suns`, as `sheet` has them lie.
    pub(crate) fn of(suns: &[Sun], sheet: Sheet) -> Self {
        let mut told = Self::zeroed();
        let four = |[x, y, z]: V3| [x, y, z, 0.0];
        let [wide, high] = sheet.size().map(|n| n as f32);
        let one = [sheet.dots as f32 / wide, sheet.dots as f32 / high];
        told.head = [suns.len() as f32, one[0], one[1], 1.0 / sheet.dots as f32];
        for (n, sun) in suns.iter().enumerate().take(MOST_SUNS) {
            let [r, u, f] = sun.ways;
            (told.right, told.up) = (four(r), four(u));
            let off = |way: V3| -dot(way, sun.middle);
            told.lies[n] = [off(r), off(u), 1.0 / sun.reach, sun.dot];
            let deep = -0.5 / sun.far;
            let [x, y] = sheet.corner(n).map(|n| n as f32);
            told.deep[n] = [deep, 0.5 + off(f) * deep, x / wide, y / high];
        }
        told
    }
}

/// How far ahead the middle of a ball round all that's seen from `from` to `to`
/// units ahead is, and how big that is, the picture's `edges` being so far out one
/// unit ahead.
fn ball_of(from: f32, to: f32, edges: [f32; 2]) -> (f32, f32) {
    let out = edges[0] * edges[0] + edges[1] * edges[1];
    let middle = ((from + to) / 2.0 * (1.0 + out)).min(to);
    let reach = (to - middle).powi(2) + out * to * to;
    (middle, reach.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eye(at: V3, width: Width) -> Eye {
        Eye::looking(at, 30.0, -10.0, width)
    }

    #[test]
    fn whats_seen_far_off_is_in_a_wider_picture_and_whats_near_in_a_sharper_one() {
        let sheet = Sheet::new(false, 8192);
        assert_eq!((sheet.size(), sheet.corner(3)), ([4096; 2], [2048; 2]));
        let eye = eye([3.0, 2.0, 1.0], Width::Angle(60.0));
        let edges = [1.0, 0.577];
        let suns = Sun::all(&eye, edges, [0.5, 1.0, 0.2], sheet);
        assert_eq!(suns.len(), 4);
        for (n, sun) in suns.iter().enumerate() {
            for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (0.0, 0.0)] {
                let ahead = 0.99 * ENDS[n];
                let at = along(eye.at, eye.ways[2], ahead);
                let at = along(at, eye.ways[0], x * edges[0] * ahead);
                let at = along(at, eye.ways[1], y * edges[1] * ahead);
                assert!(sun.meets(at, sun.dot), "{n}: {x} {y}");
            }
        }
        assert!(suns[0].dot < 0.015, "{}", suns[0].dot);
        assert!(suns.windows(2).all(|two| two[0].dot < two[1].dot));
        // What's smaller than a dot of the far one throws none there.
        assert!(!suns[3].meets(along(eye.at, eye.ways[2], 200.0), 0.05));
    }

    #[test]
    fn the_far_ones_stay_where_they_are_as_the_eye_goes_a_little() {
        let sheet = Sheet::new(false, 8192);
        let of = |x: f32| {
            let eye = eye([x, 2.0, 0.0], Width::Angle(60.0));
            Sun::all(&eye, [1.0, 0.577], [0.0, 1.0, 0.3], sheet)
        };
        let (was, now) = (of(0.0), of(0.2));
        assert_ne!(was[0], now[0]);
        assert_eq!(was[3], now[3]);
    }
}
