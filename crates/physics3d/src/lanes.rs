//! One source for sums done one at a time and four at a time, to the last bit
//! the same: nothing here is rounded any other way four at a time.

use crate::maths::V3;
use std::ops::{Add, Mul, Neg, Sub};
use wide::f32x4;

/// One number, or several worked on together.
pub(crate) trait Lanes:
    Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Neg<Output = Self>
{
    /// How many.
    const WIDE: usize;

    /// The same one in all.
    fn all(v: f32) -> Self;

    /// What `of` gives for each.
    fn each(of: impl FnMut(usize) -> f32) -> Self;

    /// The one at `lane`.
    fn at(self, lane: usize) -> f32;

    /// The greater of each, its own if they're the same.
    fn most(self, other: Self) -> Self;

    /// The lesser of each, its own if they're the same.
    fn least(self, other: Self) -> Self;

    /// Its square root.
    fn root(self) -> Self;

    /// Divided by the other.
    fn over(self, other: Self) -> Self;

    /// `yes` where it's over 0, `no` where it isn't.
    fn where_over(self, yes: Self, no: Self) -> Self;

    /// Four numbers of each: the first of all, the second of all and so on.
    fn rows(of: impl FnMut(usize) -> [f32; 4]) -> [Self; 4];

    /// The other way round.
    fn columns(rows: [Self; 4], put: impl FnMut(usize, [f32; 4]));
}

impl Lanes for f32 {
    const WIDE: usize = 1;

    #[inline(always)]
    fn all(v: f32) -> Self {
        v
    }

    #[inline(always)]
    fn each(mut of: impl FnMut(usize) -> f32) -> Self {
        of(0)
    }

    #[inline(always)]
    fn at(self, _: usize) -> f32 {
        self
    }

    #[inline(always)]
    fn most(self, other: Self) -> Self {
        crate::maths::most(self, other)
    }

    #[inline(always)]
    fn least(self, other: Self) -> Self {
        crate::maths::least(self, other)
    }

    #[inline(always)]
    fn root(self) -> Self {
        self.sqrt()
    }

    #[inline(always)]
    fn over(self, other: Self) -> Self {
        self / other
    }

    #[inline(always)]
    fn where_over(self, yes: Self, no: Self) -> Self {
        if self > 0.0 { yes } else { no }
    }

    #[inline(always)]
    fn rows(mut of: impl FnMut(usize) -> [f32; 4]) -> [Self; 4] {
        of(0)
    }

    #[inline(always)]
    fn columns(rows: [Self; 4], mut put: impl FnMut(usize, [f32; 4])) {
        put(0, rows);
    }
}

/// Four numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct F4(f32x4);

impl Add for F4 {
    type Output = F4;
    #[inline(always)]
    fn add(self, o: F4) -> F4 {
        F4(self.0 + o.0)
    }
}

impl Sub for F4 {
    type Output = F4;
    #[inline(always)]
    fn sub(self, o: F4) -> F4 {
        F4(self.0 - o.0)
    }
}

impl Mul for F4 {
    type Output = F4;
    #[inline(always)]
    fn mul(self, o: F4) -> F4 {
        F4(self.0 * o.0)
    }
}

impl Neg for F4 {
    type Output = F4;
    #[inline(always)]
    fn neg(self) -> F4 {
        F4(-self.0)
    }
}

impl Lanes for F4 {
    const WIDE: usize = 4;

    #[inline(always)]
    fn all(v: f32) -> Self {
        Self(f32x4::splat(v))
    }

    #[inline(always)]
    fn each(mut of: impl FnMut(usize) -> f32) -> Self {
        Self(f32x4::from_array([of(0), of(1), of(2), of(3)]))
    }

    #[inline(always)]
    fn at(self, lane: usize) -> f32 {
        self.0.to_array()[lane]
    }

    #[inline(always)]
    fn most(self, other: Self) -> Self {
        Self(other.0.simd_gt(self.0).select(other.0, self.0))
    }

    #[inline(always)]
    fn least(self, other: Self) -> Self {
        Self(other.0.simd_lt(self.0).select(other.0, self.0))
    }

    #[inline(always)]
    fn root(self) -> Self {
        Self(self.0.sqrt())
    }

    #[inline(always)]
    fn over(self, other: Self) -> Self {
        Self(self.0 / other.0)
    }

    #[inline(always)]
    fn where_over(self, yes: Self, no: Self) -> Self {
        Self(self.0.simd_gt(f32x4::ZERO).select(yes.0, no.0))
    }

    #[inline(always)]
    fn rows(mut of: impl FnMut(usize) -> [f32; 4]) -> [Self; 4] {
        let four = [of(0), of(1), of(2), of(3)];
        let one = |n: usize| f32x4::from_array(four[n]);
        let [a, b, c, d] = f32x4::transpose([one(0), one(1), one(2), one(3)]);
        [Self(a), Self(b), Self(c), Self(d)]
    }

    #[inline(always)]
    fn columns(rows: [Self; 4], mut put: impl FnMut(usize, [f32; 4])) {
        let [x, y, z, w] = rows;
        let [a, b, c, d] = f32x4::transpose([x.0, y.0, z.0, w.0]);
        put(0, a.to_array());
        put(1, b.to_array());
        put(2, c.to_array());
        put(3, d.to_array());
    }
}

/// Many ways, four together: which goes farthest along another, the first of
/// those that go as far.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Many {
    fours: Vec<W3<F4>>,
}

impl Many {
    /// These, one at least; the last again where they aren't in fours.
    pub(crate) fn of(all: &[V3]) -> Self {
        let last = all.last().copied().unwrap_or(V3::ZERO);
        let fours = all.chunks(4).map(|four| {
            let at = |n: usize| four.get(n).copied().unwrap_or(last);
            W3::each(at)
        });
        Self {
            fours: fours.collect(),
        }
    }

    /// Which goes farthest along `way`.
    pub(crate) fn farthest(&self, way: V3) -> usize {
        let along = W3::each(|_| way);
        let Some(first) = self.fours.first() else {
            return 0;
        };
        let mut best = first.dot(along);
        let mut which = F4::all(0.0);
        for (n, four) in self.fours.iter().enumerate().skip(1) {
            let far = four.dot(along);
            let more = far - best;
            which = more.where_over(F4::all(n as f32), which);
            best = more.where_over(far, best);
        }
        let (mut lane, mut four) = (0, which.at(0));
        for other in 1..4 {
            let more = best.at(other) - best.at(lane);
            let is_before = more == 0.0 && which.at(other) < four;
            if more > 0.0 || is_before {
                (lane, four) = (other, which.at(other));
            }
        }
        four as usize * 4 + lane
    }

    /// How far the least and the farthest of them go along `way`.
    pub(crate) fn spread(&self, way: V3) -> (f32, f32) {
        let along = W3::each(|_| way);
        let (mut low, mut high) = (F4::all(f32::INFINITY), F4::all(f32::NEG_INFINITY));
        for four in &self.fours {
            let far = four.dot(along);
            (low, high) = (low.least(far), high.most(far));
        }
        let each = |of: F4| [of.at(0), of.at(1), of.at(2), of.at(3)];
        (
            each(low)
                .into_iter()
                .fold(f32::INFINITY, crate::maths::least),
            each(high)
                .into_iter()
                .fold(f32::NEG_INFINITY, crate::maths::most),
        )
    }
}

/// Three numbers of each: a way for each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct W3<L> {
    pub(crate) x: L,
    pub(crate) y: L,
    pub(crate) z: L,
}

impl<L: Lanes> W3<L> {
    /// Nowhere.
    #[inline(always)]
    pub(crate) fn zero() -> Self {
        let none = L::all(0.0);
        Self {
            x: none,
            y: none,
            z: none,
        }
    }

    /// What `of` gives for each.
    #[inline(always)]
    pub(crate) fn each(mut of: impl FnMut(usize) -> V3) -> Self {
        Self {
            x: L::each(|n| of(n).x),
            y: L::each(|n| of(n).y),
            z: L::each(|n| of(n).z),
        }
    }

    /// The one at `lane`.
    #[inline(always)]
    pub(crate) fn at(self, lane: usize) -> V3 {
        V3 {
            x: self.x.at(lane),
            y: self.y.at(lane),
            z: self.z.at(lane),
        }
    }

    #[inline(always)]
    pub(crate) fn dot(self, o: Self) -> L {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    #[inline(always)]
    pub(crate) fn cross(self, o: Self) -> Self {
        Self {
            x: self.y * o.z - self.z * o.y,
            y: self.z * o.x - self.x * o.z,
            z: self.x * o.y - self.y * o.x,
        }
    }

    #[inline(always)]
    pub(crate) fn plus(self, o: Self) -> Self {
        Self {
            x: self.x + o.x,
            y: self.y + o.y,
            z: self.z + o.z,
        }
    }

    #[inline(always)]
    pub(crate) fn minus(self, o: Self) -> Self {
        Self {
            x: self.x - o.x,
            y: self.y - o.y,
            z: self.z - o.z,
        }
    }

    #[inline(always)]
    pub(crate) fn by(self, by: L) -> Self {
        Self {
            x: self.x * by,
            y: self.y * by,
            z: self.z * by,
        }
    }

    /// Each number times the other's.
    #[inline(always)]
    pub(crate) fn each_by(self, o: Self) -> Self {
        Self {
            x: self.x * o.x,
            y: self.y * o.y,
            z: self.z * o.z,
        }
    }
}

/// What a table the same across its diagonal ([`crate::maths::S3`]) makes of
/// `v`, for each.
#[inline(always)]
pub(crate) fn of_table<L: Lanes>(m: &[L; 6], v: W3<L>) -> W3<L> {
    W3 {
        x: m[0] * v.x + m[3] * v.y + m[4] * v.z,
        y: m[3] * v.x + m[1] * v.y + m[5] * v.z,
        z: m[4] * v.x + m[5] * v.y + m[2] * v.z,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_at_a_time_is_what_one_alone_gives() {
        let odd = [0.0, -0.0, 1.5, -2.25, 1.0e-30, 3.0e20, -1.0e-3, 7.0];
        for a in odd {
            for b in odd {
                let x = F4::each(|n| if n % 2 == 0 { a } else { b });
                let y = F4::each(|n| if n % 2 == 0 { b } else { a });
                let is = |four: F4, one: fn(f32, f32) -> f32| {
                    for n in 0..4 {
                        let want = if n % 2 == 0 { one(a, b) } else { one(b, a) };
                        assert_eq!(four.at(n).to_bits(), want.to_bits(), "{a} {b}");
                    }
                };
                is(x + y, |a, b| a + b);
                is(x - y, |a, b| a - b);
                is(x * y, |a, b| a * b);
                is(-x, |a, _| -a);
                is(x.most(y), Lanes::most);
                is(x.least(y), Lanes::least);
                is(x.where_over(y, x), |a, b| Lanes::where_over(a, b, a));
                if a >= 0.0 && b >= 0.0 {
                    is(x.root(), |a, _| a.sqrt());
                }
                if a != 0.0 && b != 0.0 {
                    is(x.over(y), |a, b| a / b);
                }
            }
        }
    }

    #[test]
    fn rows_and_columns_are_each_other_s() {
        let of = |n: usize| [0, 1, 2, 3].map(|m| (10 * n + m) as f32);
        let rows = F4::rows(of);
        assert_eq!(rows[2].at(3), 32.0);
        F4::columns(rows, |n, one| assert_eq!(one, of(n)));
    }
}
