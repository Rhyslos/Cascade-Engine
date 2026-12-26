//! Four numbers worked on together, by the computer's own means: the same
//! as one after another.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};
use wide::f32x4;

/// Four numbers.
#[derive(Debug, Clone, Copy)]
pub(crate) struct F4(f32x4);

impl Default for F4 {
    #[inline(always)]
    fn default() -> Self {
        Self::all(0.0)
    }
}

impl F4 {
    /// These four.
    #[inline(always)]
    pub(crate) fn new(v: [f32; 4]) -> Self {
        Self(f32x4::from_array(v))
    }

    /// The same one four times.
    #[inline(always)]
    pub(crate) fn all(v: f32) -> Self {
        Self(f32x4::splat(v))
    }

    /// Each on its own.
    #[inline(always)]
    pub(crate) fn each(self) -> [f32; 4] {
        self.0.to_array()
    }

    /// The greater of each, its own if they're the same.
    #[inline(always)]
    pub(crate) fn most(self, other: F4) -> F4 {
        F4(other.0.simd_gt(self.0).select(other.0, self.0))
    }

    /// The lesser of each, its own if they're the same.
    #[inline(always)]
    pub(crate) fn least(self, other: F4) -> F4 {
        F4(other.0.simd_lt(self.0).select(other.0, self.0))
    }

    /// `yes` where it's over 0, `no` where it isn't.
    #[inline(always)]
    pub(crate) fn where_over(self, yes: F4, no: F4) -> F4 {
        F4(self.0.simd_gt(f32x4::ZERO).select(yes.0, no.0))
    }
}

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

impl AddAssign for F4 {
    #[inline(always)]
    fn add_assign(&mut self, o: F4) {
        *self = *self + o;
    }
}

impl SubAssign for F4 {
    #[inline(always)]
    fn sub_assign(&mut self, o: F4) {
        *self = *self - o;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_what_one_alone_gives() {
        let odd = [0.0, -0.0, 1.5, -2.25, 1.0e-30, 3.0e20, -1.0e-3, 7.0];
        for a in odd {
            for b in odd {
                let (x, y) = (F4::new([a, b, a, b]), F4::new([b, a, b, a]));
                let is = |four: F4, one: fn(f32, f32) -> f32| {
                    let want = [one(a, b), one(b, a), one(a, b), one(b, a)];
                    assert_eq!(
                        four.each().map(f32::to_bits),
                        want.map(f32::to_bits),
                        "{a} {b}"
                    );
                };
                is(x + y, |a, b| a + b);
                is(x - y, |a, b| a - b);
                is(x * y, |a, b| a * b);
                is(-x, |a, _| -a);
                is(x.most(y), |a, b| if b > a { b } else { a });
                is(x.least(y), |a, b| if b < a { b } else { a });
                is(x.where_over(y, x), |a, b| if a > 0.0 { b } else { a });
            }
        }
    }
}
