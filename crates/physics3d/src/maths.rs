//! Places, ways, turns and boxes in 3D, and the sums the rest is worked out
//! with. Sines, angles and the like are 2D's ([`physics::maths`]): the same on
//! every computer.

use physics::maths::sine_and_cosine;
pub use physics::maths::{HALF_TURN, angle_of, least, most, within};
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

/// Three numbers: a way, a speed, or a place from somewhere near.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[repr(C)]
pub struct V3 {
    /// To the right.
    pub x: f32,
    /// Up.
    pub y: f32,
    /// Forward.
    pub z: f32,
}

/// These three numbers.
pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    /// Nowhere.
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    /// Up, one unit.
    pub const UP: V3 = v3(0.0, 1.0, 0.0);

    /// How far this goes along `other`, if that's one unit long.
    #[inline(always)]
    pub fn dot(self, other: V3) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// The way at right angles to both, as long as the area between them.
    #[inline(always)]
    pub fn cross(self, other: V3) -> V3 {
        v3(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Its length times itself.
    #[inline(always)]
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    /// It, made shorter if it's longer than `long`.
    #[inline(always)]
    pub fn at_most(self, long: f32) -> V3 {
        let now = self.length_squared();
        if now > long * long {
            self * (long / now.sqrt())
        } else {
            self
        }
    }

    /// Its length.
    #[inline(always)]
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }

    /// The same way one unit long, and how long it was: no way at all if it
    /// had next to no length.
    pub fn direction(self) -> (V3, f32) {
        let long = self.length();
        if long > 1.0e-18 && long.is_finite() {
            (self * (1.0 / long), long)
        } else {
            (V3::ZERO, 0.0)
        }
    }

    /// The same way one unit long, or `or` if it has none.
    pub fn unit_or(self, or: V3) -> V3 {
        match self.direction() {
            (_, 0.0) => or,
            (way, _) => way,
        }
    }

    /// One of the ways at right angles to this one, which is one unit long.
    #[inline(always)]
    pub fn beside(self) -> V3 {
        let other = if self.x.abs() < 0.577_35 {
            v3(1.0, 0.0, 0.0)
        } else {
            v3(0.0, 1.0, 0.0)
        };
        self.cross(other).direction().0
    }

    /// Each number times the other's.
    #[inline(always)]
    pub fn each_by(self, other: V3) -> V3 {
        v3(self.x * other.x, self.y * other.y, self.z * other.z)
    }

    /// Each number without its sign.
    #[inline(always)]
    pub fn sizes(self) -> V3 {
        v3(self.x.abs(), self.y.abs(), self.z.abs())
    }

    /// Its three numbers.
    #[inline(always)]
    pub fn three(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    /// From three numbers.
    #[inline(always)]
    pub const fn of([x, y, z]: [f32; 3]) -> V3 {
        v3(x, y, z)
    }

    /// Whether all are ordinary numbers.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// The lesser of each.
    #[inline(always)]
    pub fn least(self, other: V3) -> V3 {
        v3(
            least(self.x, other.x),
            least(self.y, other.y),
            least(self.z, other.z),
        )
    }

    /// The greater of each.
    #[inline(always)]
    pub fn most(self, other: V3) -> V3 {
        v3(
            most(self.x, other.x),
            most(self.y, other.y),
            most(self.z, other.z),
        )
    }
}

impl Add for V3 {
    type Output = V3;
    #[inline(always)]
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for V3 {
    type Output = V3;
    #[inline(always)]
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for V3 {
    type Output = V3;
    #[inline(always)]
    fn mul(self, by: f32) -> V3 {
        v3(self.x * by, self.y * by, self.z * by)
    }
}

impl Neg for V3 {
    type Output = V3;
    #[inline(always)]
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

impl AddAssign for V3 {
    #[inline(always)]
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}

impl SubAssign for V3 {
    #[inline(always)]
    fn sub_assign(&mut self, o: V3) {
        *self = *self - o;
    }
}

/// A table of three ways: what a turn does to each axis.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct M3 {
    /// Where one unit along x, y and z goes.
    pub ways: [V3; 3],
}

impl M3 {
    /// Not turned.
    pub const NONE: M3 = M3 {
        ways: [v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)],
    };

    /// `of`, told in these ways, as the world's ways lie.
    pub fn squares(&self, of: &S3) -> S3 {
        let [a, b, c] = self.ways;
        let whole = of.whole();
        // Each of the three ways first, then those by the ways again.
        let [x, y, z] = whole.ways.map(|way| self.turn(way));
        let one = |n: usize, m: usize| {
            let by = |v: V3| v.three();
            by(x)[n] * by(a)[m] + by(y)[n] * by(b)[m] + by(z)[n] * by(c)[m]
        };
        S3([
            one(0, 0),
            one(1, 1),
            one(2, 2),
            one(0, 1),
            one(0, 2),
            one(1, 2),
        ])
    }

    /// Where `v` goes.
    #[inline(always)]
    pub fn turn(&self, v: V3) -> V3 {
        self.ways[0] * v.x + self.ways[1] * v.y + self.ways[2] * v.z
    }

    /// `v` as something turned so sees it.
    #[inline(always)]
    pub fn back(&self, v: V3) -> V3 {
        v3(
            self.ways[0].dot(v),
            self.ways[1].dot(v),
            self.ways[2].dot(v),
        )
    }

    /// `other`'s ways, each turned by this.
    #[inline(always)]
    pub fn then(&self, other: &M3) -> M3 {
        M3 {
            ways: other.ways.map(|w| self.turn(w)),
        }
    }

    /// Rows for columns: for a turn, the turn back.
    #[inline(always)]
    pub fn flipped(&self) -> M3 {
        let [a, b, c] = self.ways;
        M3 {
            ways: [v3(a.x, b.x, c.x), v3(a.y, b.y, c.y), v3(a.z, b.z, c.z)],
        }
    }

    /// What undoes it, or nothing but noughts if nothing does.
    pub fn undone(&self) -> M3 {
        // Brought near 1 first, or a kilometre's and a hair's numbers run out:
        // by twos, which rounds nothing.
        let sizes = self.ways.map(V3::sizes).map(|v| most(v.x, most(v.y, v.z)));
        let by = near_one(most(sizes[0], most(sizes[1], sizes[2])));
        let [a, b, c] = self.ways.map(|way| way * by);
        let (x, y, z) = (b.cross(c), c.cross(a), a.cross(b));
        let whole = a.dot(x);
        let over = if whole.abs() > 1.0e-30 {
            by / whole
        } else {
            0.0
        };
        M3 {
            ways: [x * over, y * over, z * over],
        }
        .flipped()
    }
}

/// The twos to take `size` by to bring it near 1.
fn near_one(size: f32) -> f32 {
    let twos = (size.to_bits() >> 23 & 0xff).clamp(1, 253);
    f32::from_bits((254 - twos) << 23)
}

/// A table the same across its diagonal, as how hard something is to turn is:
/// xx, yy, zz, xy, xz, yz.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[repr(C)]
pub struct S3(pub [f32; 6]);

impl S3 {
    /// What it makes of `v`.
    #[inline(always)]
    pub fn of(&self, v: V3) -> V3 {
        let m = &self.0;
        v3(
            m[0] * v.x + m[3] * v.y + m[4] * v.z,
            m[3] * v.x + m[1] * v.y + m[5] * v.z,
            m[4] * v.x + m[5] * v.y + m[2] * v.z,
        )
    }

    /// `each` along its own three ways, for something turned `by`.
    #[inline(always)]
    pub fn turned(by: &M3, each: V3) -> S3 {
        let [a, b, c] = by.ways;
        let (da, db, dc) = (a * each.x, b * each.y, c * each.z);
        S3([
            a.x * da.x + b.x * db.x + c.x * dc.x,
            a.y * da.y + b.y * db.y + c.y * dc.y,
            a.z * da.z + b.z * db.z + c.z * dc.z,
            a.x * da.y + b.x * db.y + c.x * dc.y,
            a.x * da.z + b.x * db.z + c.x * dc.z,
            a.y * da.z + b.y * db.z + c.y * dc.z,
        ])
    }

    /// `v` times itself, `by` times: what goes `by` hard along it and not at all
    /// beside it.
    #[inline(always)]
    pub fn squared(v: V3, by: f32) -> S3 {
        let d = v * by;
        S3([
            v.x * d.x,
            v.y * d.y,
            v.z * d.z,
            v.x * d.y,
            v.x * d.z,
            v.y * d.z,
        ])
    }

    /// The whole table.
    #[inline(always)]
    pub fn whole(&self) -> M3 {
        let m = &self.0;
        M3 {
            ways: [
                v3(m[0], m[3], m[4]),
                v3(m[3], m[1], m[5]),
                v3(m[4], m[5], m[2]),
            ],
        }
    }

    /// The two together.
    #[inline(always)]
    pub fn with(&self, other: &S3) -> S3 {
        let mut both = self.0;
        for (a, b) in both.iter_mut().zip(other.0) {
            *a += b;
        }
        S3(both)
    }

    /// What undoes it for something that can't turn about the axes in `not`:
    /// noughts for those, and exact for the rest.
    pub fn undone_but(&self, not: [bool; 3]) -> S3 {
        let mut whole = self.whole();
        for (n, stiff) in not.into_iter().enumerate() {
            if !stiff {
                continue;
            }
            for way in &mut whole.ways {
                *way = V3::of(with_nought(way.three(), n));
            }
            whole.ways[n] = V3::of([0, 1, 2].map(|m| if m == n { 1.0 } else { 0.0 }));
        }
        let mut back = whole.undone();
        for (way, stiff) in back.ways.iter_mut().zip(not) {
            if stiff {
                *way = V3::ZERO;
            }
        }
        let [a, b, c] = back.ways;
        S3([a.x, b.y, c.z, b.x, c.x, c.y])
    }
}

/// `three` with nought at `n`.
fn with_nought(mut three: [f32; 3], n: usize) -> [f32; 3] {
    three[n] = 0.0;
    three
}

/// How something's turned.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Turn {
    /// The way it's turned about, times the sine of half the angle.
    pub v: V3,
    /// The cosine of half the angle.
    pub w: f32,
}

impl Default for Turn {
    fn default() -> Self {
        Self::NONE
    }
}

impl Turn {
    /// Not turned.
    pub const NONE: Turn = Turn {
        v: V3::ZERO,
        w: 1.0,
    };

    /// `angle` radians about `way`: from x towards y about z.
    pub fn about(way: V3, angle: f32) -> Turn {
        let (s, c) = sine_and_cosine(f64::from(angle) * 0.5);
        Turn {
            v: way.direction().0 * s as f32,
            w: c as f32,
        }
        .tidied()
    }

    /// The turn that takes x, y and z to these three ways, each one unit long
    /// and square to the others.
    pub fn to_ways([a, b, c]: [V3; 3]) -> Turn {
        // From the greatest of the four, so nothing's divided by next to
        // nothing.
        let all = a.x + b.y + c.z;
        let four = [
            1.0 + all,
            1.0 + a.x - b.y - c.z,
            1.0 - a.x + b.y - c.z,
            1.0 - a.x - b.y + c.z,
        ];
        let mut best = 0;
        for n in 1..4 {
            if four[n] > four[best] {
                best = n;
            }
        }
        let s = 0.5 / most(four[best], 1.0e-12).sqrt();
        let big = four[best] * s;
        let (x, y, z) = (b.z - c.y, c.x - a.z, a.y - b.x);
        let (xy, xz, yz) = (a.y + b.x, a.z + c.x, b.z + c.y);
        let turn = match best {
            0 => Turn {
                v: v3(x * s, y * s, z * s),
                w: big,
            },
            1 => Turn {
                v: v3(big, xy * s, xz * s),
                w: x * s,
            },
            2 => Turn {
                v: v3(xy * s, big, yz * s),
                w: y * s,
            },
            _ => Turn {
                v: v3(xz * s, yz * s, big),
                w: z * s,
            },
        };
        turn.tidied()
    }

    /// Where `v` goes.
    #[inline(always)]
    pub fn turn(self, v: V3) -> V3 {
        let twice = self.v.cross(v) * 2.0;
        v + twice * self.w + self.v.cross(twice)
    }

    /// `v` as something turned so sees it.
    #[inline(always)]
    pub fn back(self, v: V3) -> V3 {
        self.undone().turn(v)
    }

    /// Turned the other way.
    #[inline(always)]
    pub fn undone(self) -> Turn {
        Turn {
            v: -self.v,
            w: self.w,
        }
    }

    /// Something turned as `child` on something turned so.
    #[inline(always)]
    pub fn then(self, child: Turn) -> Turn {
        Turn {
            v: self.v.cross(child.v) + child.v * self.w + self.v * child.w,
            w: self.w * child.w - self.v.dot(child.v),
        }
    }

    /// How it's turned as something turned `from` sees it.
    pub fn seen_from(self, from: Turn) -> Turn {
        from.undone().then(self)
    }

    /// Turned on by `by`, a small turn told as a way in the world as long as
    /// its angle in radians.
    #[inline(always)]
    pub fn turned(self, by: V3) -> Turn {
        let half = by * 0.5;
        Turn {
            v: self.v + half * self.w + half.cross(self.v),
            w: self.w - half.dot(self.v),
        }
        .tidied()
    }

    /// Turned on by just `by`, however far that is: the way it turns about, as
    /// long as the angle.
    pub fn turned_by(self, by: V3) -> Turn {
        let (way, angle) = by.direction();
        if angle > 0.0 {
            Turn::about(way, angle).then(self)
        } else {
            self
        }
    }

    /// The same turn, one unit long again.
    #[inline(always)]
    pub fn tidied(self) -> Turn {
        let long = self.v.length_squared() + self.w * self.w;
        if !(long > 1.0e-20 && long.is_finite()) {
            return Turn::NONE;
        }
        let over = 1.0 / long.sqrt();
        Turn {
            v: self.v * over,
            w: self.w * over,
        }
    }

    /// Where it takes each axis.
    #[inline(always)]
    pub fn table(self) -> M3 {
        let V3 { x, y, z } = self.v;
        let w = self.w;
        let (x2, y2, z2) = (x + x, y + y, z + z);
        let (xx, yy, zz) = (x * x2, y * y2, z * z2);
        let (xy, xz, yz) = (x * y2, x * z2, y * z2);
        let (wx, wy, wz) = (w * x2, w * y2, w * z2);
        M3 {
            ways: [
                v3(1.0 - yy - zz, xy + wz, xz - wy),
                v3(xy - wz, 1.0 - xx - zz, yz + wx),
                v3(xz + wy, yz - wx, 1.0 - xx - yy),
            ],
        }
    }

    /// The way it's turned about, as long as its angle in radians: the short
    /// way round.
    pub fn as_way(self) -> V3 {
        let turn = if self.w < 0.0 {
            Turn {
                v: -self.v,
                w: -self.w,
            }
        } else {
            self
        };
        let (way, sine) = turn.v.direction();
        way * (2.0 * angle_of(sine, turn.w))
    }
}

/// A place in the world, in more digits than a [`V3`] has, so slow things
/// keep moving far from the middle of the world.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Place {
    /// To the right.
    pub x: f64,
    /// Up.
    pub y: f64,
    /// Forward.
    pub z: f64,
}

impl Place {
    /// The place `x` right, `y` up and `z` forward.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// The place at `v` from the middle of the world.
    pub fn at(v: V3) -> Self {
        Self::new(f64::from(v.x), f64::from(v.y), f64::from(v.z))
    }

    /// Where it is from `from`.
    #[inline(always)]
    pub fn seen_from(self, from: Place) -> V3 {
        v3(
            (self.x - from.x) as f32,
            (self.y - from.y) as f32,
            (self.z - from.z) as f32,
        )
    }

    /// The place `by` farther.
    #[inline(always)]
    pub fn moved(self, by: V3) -> Place {
        Place {
            x: self.x + f64::from(by.x),
            y: self.y + f64::from(by.y),
            z: self.z + f64::from(by.z),
        }
    }

    /// The same in fewer digits.
    pub fn near(self) -> V3 {
        v3(self.x as f32, self.y as f32, self.z as f32)
    }

    /// Whether all are ordinary numbers.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

/// A box straight in the world, round something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// Its least corner.
    pub low: V3,
    /// Its greatest corner.
    pub high: V3,
}

impl Bounds {
    /// Round nothing: with anything it's the box round that.
    pub const NONE: Bounds = Bounds {
        low: v3(f32::INFINITY, f32::INFINITY, f32::INFINITY),
        high: v3(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
    };

    /// From its least corner to its greatest.
    pub const fn new(low: V3, high: V3) -> Self {
        Self { low, high }
    }

    /// Whether the two share anything.
    #[inline(always)]
    pub fn meets(&self, other: &Bounds) -> bool {
        self.low.x <= other.high.x
            && self.high.x >= other.low.x
            && self.low.y <= other.high.y
            && self.high.y >= other.low.y
            && self.low.z <= other.high.z
            && self.high.z >= other.low.z
    }

    /// Whether all of `corners` are past one of its sides.
    #[inline]
    pub fn is_past(&self, corners: &[V3; 3]) -> bool {
        let [a, b, c] = corners;
        let (low, high) = (a.least(*b).least(*c), a.most(*b).most(*c));
        !self.meets(&Bounds::new(low, high))
    }

    /// Whether all of the other is in this one.
    #[inline(always)]
    pub fn holds(&self, other: &Bounds) -> bool {
        self.low.x <= other.low.x
            && self.high.x >= other.high.x
            && self.low.y <= other.low.y
            && self.high.y >= other.high.y
            && self.low.z <= other.low.z
            && self.high.z >= other.high.z
    }

    /// The box round both.
    #[inline(always)]
    pub fn with(&self, other: &Bounds) -> Bounds {
        Bounds {
            low: self.low.least(other.low),
            high: self.high.most(other.high),
        }
    }

    /// The box `by` bigger all round.
    pub fn grown(&self, by: f32) -> Bounds {
        let by = v3(by, by, by);
        Bounds {
            low: self.low - by,
            high: self.high + by,
        }
    }

    /// The box round this as it moves `by`.
    pub fn swept(&self, by: V3) -> Bounds {
        Bounds {
            low: self.low + by.least(V3::ZERO),
            high: self.high + by.most(V3::ZERO),
        }
    }

    /// Half how much skin it has: how likely something is to meet it.
    #[inline(always)]
    pub fn girth(&self) -> f32 {
        let V3 { x, y, z } = self.high - self.low;
        x * y + y * z + z * x
    }

    /// Its middle.
    pub fn middle(&self) -> V3 {
        (self.low + self.high) * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: V3, b: V3) -> bool {
        (a - b).length() < 1.0e-5 * (1.0 + a.length())
    }

    #[test]
    fn a_turn_goes_the_same_as_its_table_and_back() {
        let turn = Turn::about(v3(1.0, 2.0, -0.5), 2.1);
        let v = v3(0.3, -4.0, 1.7);
        assert!(near(turn.turn(v), turn.table().turn(v)));
        assert!(near(turn.back(turn.turn(v)), v));
        assert!(near(turn.table().back(v), turn.back(v)));
        let more = Turn::about(v3(0.0, 1.0, 0.2), -0.7);
        assert!(near(turn.then(more).turn(v), turn.turn(more.turn(v))));
        assert!(near(more.seen_from(turn).turn(v), turn.back(more.turn(v))));
    }

    #[test]
    fn a_quarter_about_up_takes_forward_to_the_right() {
        let turn = Turn::about(V3::UP, (HALF_TURN / 2.0) as f32);
        assert!(near(turn.turn(v3(0.0, 0.0, 1.0)), v3(1.0, 0.0, 0.0)));
    }

    #[test]
    fn a_turn_comes_back_from_its_ways() {
        for n in 0..40 {
            let n = n as f32;
            let way = v3((n * 0.7).sin(), (n * 1.3).cos(), (n * 0.4).sin() + 0.1);
            let turn = Turn::about(way, n * 0.31);
            let back = Turn::to_ways(turn.table().ways);
            let v = v3(1.0, -2.0, 0.5);
            assert!(near(turn.turn(v), back.turn(v)), "{n}");
        }
    }

    #[test]
    fn a_turn_told_as_a_way_is_as_long_as_its_angle() {
        let turn = Turn::about(v3(0.0, 0.0, 2.0), 1.25);
        assert!(near(turn.as_way(), v3(0.0, 0.0, 1.25)));
        let far = Turn::about(v3(0.0, 1.0, 0.0), 6.0);
        let short = 2.0 * HALF_TURN as f32 - 6.0;
        assert!(near(far.as_way(), v3(0.0, -short, 0.0)));
    }

    #[test]
    fn a_table_is_undone_but_for_what_cant_turn() {
        let by = Turn::about(v3(1.0, 1.0, 0.3), 0.8).table();
        let hard = S3::turned(&by, v3(2.0, 3.0, 5.0));
        let v = v3(0.4, -1.0, 2.0);
        assert!(near(hard.undone_but([false; 3]).of(hard.of(v)), v));
        let only_up = hard.undone_but([true, false, true]);
        assert_eq!(only_up.of(v3(1.0, 0.0, 1.0)), V3::ZERO);
        let spun = only_up.of(v3(0.0, 1.0, 0.0));
        assert!((spun.y - 1.0 / hard.0[1]).abs() < 1.0e-6);
        assert_eq!((spun.x, spun.z), (0.0, 0.0));
    }

    #[test]
    fn a_table_is_undone_however_small_or_big_its_numbers() {
        let by = Turn::about(v3(1.0, 1.0, 0.3), 0.8).table();
        let v = v3(0.4, -1.0, 2.0);
        for size in [1.0e-15, 1.0e-6, 1.0, 1.0e8, 1.0e14] {
            let hard = S3::turned(&by, v3(2.0, 3.0, 5.0) * size);
            let back = hard.undone_but([false; 3]).of(hard.of(v));
            assert!(near(back, v), "{size}: {back:?}");
        }
    }

    #[test]
    fn a_small_turn_is_as_big_as_it_says() {
        let mut turn = Turn::NONE;
        for _ in 0..1_000 {
            turn = turn.turned(v3(0.0, 0.001, 0.0));
        }
        assert!((turn.as_way().y - 1.0).abs() < 1.0e-4);
    }
}
