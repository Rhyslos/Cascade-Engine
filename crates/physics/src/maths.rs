//! The numbers physics is worked out with: only sums, products, divisions
//! and square roots, which every computer rounds alike, so a scene goes the
//! same way on all of them. Sines and their like are worked out here, never
//! asked of the computer.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

/// A direction, a speed or a place near a body, across and up.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct V2 {
    /// Across.
    pub x: f32,
    /// Up.
    pub y: f32,
}

/// Short for a [`V2`].
pub const fn v2(x: f32, y: f32) -> V2 {
    V2 { x, y }
}

impl V2 {
    /// Nowhere.
    pub const ZERO: V2 = v2(0.0, 0.0);

    /// How much of `self` goes along `other`, times how long `other` is.
    pub fn dot(self, other: V2) -> f32 {
        self.x * other.x + self.y * other.y
    }

    /// The area between them: over 0 if `other` is anticlockwise of `self`.
    pub fn cross(self, other: V2) -> f32 {
        self.x * other.y - self.y * other.x
    }

    /// Turned a quarter turn anticlockwise.
    pub fn left(self) -> V2 {
        v2(-self.y, self.x)
    }

    /// Turned a quarter turn clockwise.
    pub fn right(self) -> V2 {
        v2(self.y, -self.x)
    }

    /// How long it is, squared.
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    /// How long it is.
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }

    /// The same way, one long, and how long it was; no way at all for one
    /// too short to have one.
    pub fn direction(self) -> (V2, f32) {
        let length = self.length();
        if length < 1.0e-12 {
            return (V2::ZERO, 0.0);
        }
        (self * (1.0 / length), length)
    }

    /// Whether both are ordinary numbers.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// The lesser of each.
    pub fn least(self, other: V2) -> V2 {
        v2(least(self.x, other.x), least(self.y, other.y))
    }

    /// The greater of each.
    pub fn most(self, other: V2) -> V2 {
        v2(most(self.x, other.x), most(self.y, other.y))
    }
}

impl From<[f32; 2]> for V2 {
    fn from([x, y]: [f32; 2]) -> Self {
        v2(x, y)
    }
}

impl From<V2> for [f32; 2] {
    fn from(v: V2) -> Self {
        [v.x, v.y]
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        v2(self.x + o.x, self.y + o.y)
    }
}

impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        v2(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for V2 {
    type Output = V2;
    fn mul(self, by: f32) -> V2 {
        v2(self.x * by, self.y * by)
    }
}

impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        v2(-self.x, -self.y)
    }
}

impl AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        *self = *self + o;
    }
}

impl SubAssign for V2 {
    fn sub_assign(&mut self, o: V2) {
        *self = *self - o;
    }
}

/// What spinning at `spin` does to a point at `at` from the middle.
pub fn spun(spin: f32, at: V2) -> V2 {
    v2(-spin * at.y, spin * at.x)
}

/// The lesser of two: `f32::min` may give either zero of two, this always
/// the same one.
pub fn least(a: f32, b: f32) -> f32 {
    if b < a { b } else { a }
}

/// The greater of two.
pub fn most(a: f32, b: f32) -> f32 {
    if b > a { b } else { a }
}

/// `v` kept from `low` to `high`.
pub fn within(v: f32, low: f32, high: f32) -> f32 {
    most(low, least(v, high))
}

/// A turn, kept as its cosine and sine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    /// The cosine.
    pub c: f32,
    /// The sine.
    pub s: f32,
}

impl Default for Turn {
    fn default() -> Self {
        Self::NONE
    }
}

impl Turn {
    /// Not turned.
    pub const NONE: Turn = Turn { c: 1.0, s: 0.0 };

    /// Turned by `angle` (radians, anticlockwise).
    pub fn by(angle: f32) -> Self {
        Self::by_exact(f64::from(angle))
    }

    /// Turned by `angle` (radians, anticlockwise), kept as exactly as can be.
    pub fn by_exact(angle: f64) -> Self {
        let (s, c) = sine_and_cosine(angle);
        Self {
            c: c as f32,
            s: s as f32,
        }
        .tidied()
    }

    /// The angle it is, from minus half a turn to half a turn, in radians.
    pub fn angle(self) -> f32 {
        angle_of(self.s, self.c)
    }

    /// `v` turned by it.
    pub fn turn(self, v: V2) -> V2 {
        v2(self.c * v.x - self.s * v.y, self.s * v.x + self.c * v.y)
    }

    /// `v` turned back by it.
    pub fn back(self, v: V2) -> V2 {
        v2(self.c * v.x + self.s * v.y, self.c * v.y - self.s * v.x)
    }

    /// Turned by it and then by `more`.
    pub fn then(self, more: Turn) -> Turn {
        Turn {
            c: more.c * self.c - more.s * self.s,
            s: more.s * self.c + more.c * self.s,
        }
    }

    /// How it's turned as seen from `from`.
    pub fn seen_from(self, from: Turn) -> Turn {
        Turn {
            c: from.c * self.c + from.s * self.s,
            s: from.c * self.s - from.s * self.c,
        }
    }

    /// Turned a little further, by `angle` radians: exactly for a big step,
    /// and without a sine for a small one.
    pub fn turned(self, angle: f32) -> Turn {
        if angle.abs() > 0.1 {
            return self.then(Turn::by(angle)).tidied();
        }
        // The first of the sine's and cosine's sums: right to seven digits
        // for so small an angle.
        let square = angle * angle;
        let s = angle * (1.0 - square * (1.0 / 6.0) * (1.0 - square * (1.0 / 20.0)));
        let c = 1.0 - square * 0.5 * (1.0 - square * (1.0 / 12.0));
        self.then(Turn { c, s }).tidied()
    }

    /// Made one long again.
    pub fn tidied(self) -> Turn {
        let length = (self.c * self.c + self.s * self.s).sqrt();
        if length < 1.0e-6 {
            return Turn::NONE;
        }
        let by = 1.0 / length;
        Turn {
            c: self.c * by,
            s: self.s * by,
        }
    }
}

/// Half a turn, in radians.
pub const HALF_TURN: f64 = std::f64::consts::PI;

/// The sine and cosine of `angle`, in radians.
pub fn sine_and_cosine(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    // So far round that quarters can't be told apart, whole turns go first.
    let angle = if angle.abs() > 1.0e12 {
        angle % (2.0 * HALF_TURN)
    } else {
        angle
    };
    let quarters = (angle / (HALF_TURN / 2.0)).round();
    let left = angle - quarters * (HALF_TURN / 2.0);
    let square = left * left;
    let mut s = 1.0;
    let mut c = 1.0;
    for n in [16.0, 14.0, 12.0, 10.0, 8.0, 6.0, 4.0, 2.0] {
        s = 1.0 - s * square / (n * (n + 1.0));
        c = 1.0 - c * square / (n * (n - 1.0));
    }
    let s = s * left;
    match quarters.rem_euclid(4.0) as u8 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// The angle of a way going `x` across and `y` up, in radians, from minus
/// half a turn to half a turn: 0 to the right.
pub fn angle_of(y: f32, x: f32) -> f32 {
    let (y, x) = (f64::from(y), f64::from(x));
    let (up, across) = (y.abs(), x.abs());
    if up == 0.0 && across == 0.0 {
        return 0.0;
    }
    let steep = up > across;
    let slope = if steep { across / up } else { up / across };
    // Past an eighth of a turn's half, from the other side of it.
    let (slope, from) = if slope > 0.414_213_562_373_095 {
        ((slope - 1.0) / (slope + 1.0), HALF_TURN / 4.0)
    } else {
        (slope, 0.0)
    };
    let square = slope * slope;
    let mut sum = 0.0;
    for n in [
        25.0, 23.0, 21.0, 19.0, 17.0, 15.0, 13.0, 11.0, 9.0, 7.0, 5.0, 3.0, 1.0,
    ] {
        sum = 1.0 / n - square * sum;
    }
    let mut angle = from + slope * sum;
    if steep {
        angle = HALF_TURN / 2.0 - angle;
    }
    if x < 0.0 {
        angle = HALF_TURN - angle;
    }
    (if y < 0.0 { -angle } else { angle }) as f32
}

/// A place in the world, in more digits than a [`V2`] has, so slow things
/// keep moving far from the middle of the world.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Place {
    /// Across.
    pub x: f64,
    /// Up.
    pub y: f64,
}

impl Place {
    /// The place `x` across and `y` up.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// How far and which way it is from `from`.
    pub fn seen_from(self, from: Place) -> V2 {
        v2((self.x - from.x) as f32, (self.y - from.y) as f32)
    }

    /// The place `by` from it.
    pub fn moved(self, by: V2) -> Place {
        Place {
            x: self.x + f64::from(by.x),
            y: self.y + f64::from(by.y),
        }
    }

    /// Whether both are ordinary numbers.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl From<[f32; 2]> for Place {
    fn from([x, y]: [f32; 2]) -> Self {
        Place::new(f64::from(x), f64::from(y))
    }
}

impl From<Place> for [f32; 2] {
    fn from(p: Place) -> Self {
        [p.x as f32, p.y as f32]
    }
}

/// An upright box in the world: its lower left and upper right corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// Lower left.
    pub low: V2,
    /// Upper right.
    pub high: V2,
}

impl Bounds {
    /// The box from one corner to the other.
    pub const fn new(low: V2, high: V2) -> Self {
        Self { low, high }
    }

    /// Whether they share any place, edges counted.
    pub fn meets(&self, other: &Bounds) -> bool {
        self.low.x <= other.high.x
            && other.low.x <= self.high.x
            && self.low.y <= other.high.y
            && other.low.y <= self.high.y
    }

    /// Whether all of `other` is in it.
    pub fn holds(&self, other: &Bounds) -> bool {
        self.low.x <= other.low.x
            && self.low.y <= other.low.y
            && other.high.x <= self.high.x
            && other.high.y <= self.high.y
    }

    /// The box round both.
    pub fn with(&self, other: &Bounds) -> Bounds {
        Bounds::new(self.low.least(other.low), self.high.most(other.high))
    }

    /// Grown by `by` on every side.
    pub fn grown(&self, by: f32) -> Bounds {
        Bounds::new(self.low - v2(by, by), self.high + v2(by, by))
    }

    /// Stretched to hold where it is after moving `by` too.
    pub fn swept(&self, by: V2) -> Bounds {
        self.with(&Bounds::new(self.low + by, self.high + by))
    }

    /// How far round it is, for weighing one box against another.
    pub fn girth(&self) -> f32 {
        let size = self.high - self.low;
        2.0 * (size.x + size.y)
    }
}
