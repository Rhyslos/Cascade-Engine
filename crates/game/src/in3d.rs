//! An entity in a 3D level: its place, its shape, and whether it's the sun or
//! a camera. Right is x, up is y and forward is z, as Cas's `Vector3` has
//! them; a turn is in degrees, made as Cas's `Rotation` makes one: about z,
//! then x, then y. Its 2D place isn't used.

use crate::areas3::{Area3, area3_problem};
use crate::broken3::{Broken3, bit_problem};
use crate::character3::{Character3, Round3, character3_problem, round3_problem};
use crate::copies::Part;
use crate::hills::{Ground3, ground3_problem};
use crate::lines3::{Line3, line3_problem};
use crate::model_is::ModelIs;
use crate::moves3::{EASES, Moves3, Playing3};
use crate::pointing3::{Trace3, trace3_problem};
use crate::solid3::{Body3, Collider3, body_problem, collider_problem};
use crate::world::{EntityId, World};
use physics::maths::{angle_of, sine_and_cosine};
use physics3d::ground::Ground;
use physics3d::shapes::Convex;
use physics3d::solids::Sided;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Three numbers: a place, a way, or a size.
pub type V3 = [f32; 3];

/// The farthest anything is from the middle of a level, in units.
pub const FARTHEST: f32 = 1.0e6;
/// The most degrees something's turned.
pub const MOST_TURNED: f32 = 1.0e6;
/// The least and the most a shape measures one way, in units.
pub const SIZES: [f32; 2] = [0.001, 100_000.0];

/// How far `a` goes along `b`.
#[inline]
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The way at right angles to both: right and up give forward.
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `a` with `by` times `b` added.
#[inline]
pub fn along(a: V3, b: V3, by: f32) -> V3 {
    [a[0] + b[0] * by, a[1] + b[1] * by, a[2] + b[2] * by]
}

/// How long `v` is.
pub fn length(v: V3) -> f32 {
    dot(v, v).sqrt()
}

/// How something's turned: where its own right, up and forward go, each one
/// unit long.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn3(pub [V3; 3]);

impl Turn3 {
    /// Not turned.
    pub const NONE: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    /// Turned by these degrees: about z, then x, then y.
    pub fn from_degrees(degrees: V3) -> Self {
        if degrees == [0.0; 3] {
            return Self::NONE;
        }
        let [(sx, cx), (sy, cy), (sz, cz)] = degrees.map(|d| {
            // Quarter turns come out whole.
            let quarters = (f64::from(d) / 90.0).rem_euclid(4.0);
            if quarters.fract() == 0.0 {
                return [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][quarters as usize % 4];
            }
            sine_and_cosine(f64::from(d).to_radians())
        });
        let ways = [
            [cz * cy + sz * sx * sy, sz * cx, sz * sx * cy - cz * sy],
            [cz * sx * sy - sz * cy, cz * cx, sz * sy + cz * sx * cy],
            [cx * sy, -sx, cx * cy],
        ];
        Self(ways.map(|way| way.map(|n| n as f32)))
    }

    /// Its degrees: [`Turn3::from_degrees`] turned round.
    pub fn degrees(&self) -> V3 {
        let [r, u, f] = self.0;
        let level = (r[1] * r[1] + u[1] * u[1]).sqrt();
        let x = angle_of(-f[1], level);
        let (y, z) = if level > 1.0e-4 {
            (angle_of(f[0], f[2]), angle_of(r[1], u[1]))
        } else {
            // Straight up or down, all the rest is about one way.
            (angle_of(-r[2], r[0]), 0.0)
        };
        [x, y, z].map(|a| {
            let degrees = a.to_degrees();
            let whole = degrees.round();
            // A hair off a whole one is that one.
            let tidy = if (degrees - whole).abs() < 2.0e-4 {
                whole
            } else {
                degrees
            };
            if tidy == 0.0 || tidy == -180.0 {
                tidy.abs()
            } else {
                tidy
            }
        })
    }

    /// Where `v` goes, turned so.
    pub fn turn(&self, v: V3) -> V3 {
        let [r, u, f] = self.0;
        along(along(r.map(|n| n * v[0]), u, v[1]), f, v[2])
    }

    /// `v` as something turned so sees it.
    pub fn back(&self, v: V3) -> V3 {
        self.0.map(|way| dot(way, v))
    }

    /// Something turned as `child` on something turned so.
    pub fn then(&self, child: &Self) -> Self {
        Self(child.0.map(|way| self.turn(way))).tidied()
    }

    /// Turned the other way.
    pub fn undone(&self) -> Self {
        let [r, u, f] = self.0;
        Self([0, 1, 2].map(|n| [r[n], u[n], f[n]]))
    }

    /// `degrees` about `way`, which is one unit long, as a screw goes into it.
    pub fn about(way: V3, degrees: f32) -> Self {
        let (s, c) = sine_and_cosine(f64::from(degrees).to_radians());
        let (s, c) = (s as f32, c as f32);
        Self(Self::NONE.0.map(|v| {
            let turned = along(v.map(|n| n * c), cross(way, v), s);
            along(turned, way, dot(way, v) * (1.0 - c))
        }))
        .tidied()
    }

    /// Facing `way`, which is one unit long, its head as near up as it can be.
    pub fn facing(way: V3) -> Self {
        let up = if way[1].abs() > 0.999 {
            [0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        Self([[1.0, 0.0, 0.0], up, way]).tidied()
    }

    /// `share` of the way from it to `other`.
    pub fn towards(&self, other: &Self, share: f32) -> Self {
        Self([0, 1, 2].map(|n| {
            let kept = self.0[n].map(|v| v * (1.0 - share));
            along(kept, other.0[n], share)
        }))
        .tidied()
    }

    /// Its three ways made one unit long and square to each other again.
    fn tidied(self) -> Self {
        let [_, u, f] = self.0;
        let unit = |v: V3, or: V3| {
            let long = length(v);
            if long > 1.0e-6 {
                v.map(|n| n / long)
            } else {
                or
            }
        };
        let f = unit(f, [0.0, 0.0, 1.0]);
        let r = unit(cross(u, f), [1.0, 0.0, 0.0]);
        Self([r, cross(f, r), f])
    }
}

/// Where something is in 3D, how it's turned and how big it is: from its
/// parent, or in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place3 {
    /// Its place, in units.
    pub at: V3,
    /// How it's turned.
    pub turn: Turn3,
    /// Its size: 1 as made.
    pub size: f32,
}

impl Place3 {
    /// `child`, given from this, as the world sees it.
    pub fn then(&self, child: &Self) -> Self {
        Self {
            at: self.point(child.at),
            turn: self.turn.then(&child.turn),
            size: self.size * child.size,
        }
    }

    /// Where a point of its own is in the world.
    pub fn point(&self, own: V3) -> V3 {
        along(self.at, self.turn.turn(own), self.size)
    }

    /// A point of the world as something standing so sees it.
    pub fn into_own(&self, world: V3) -> V3 {
        let size = if self.size.abs() > f32::EPSILON {
            self.size
        } else {
            1.0
        };
        self.turn
            .back(along(world, self.at, -1.0))
            .map(|n| n / size)
    }

    /// `world`, a place in the world, as something standing so sees it.
    pub fn inside(&self, world: &Self) -> Self {
        let size = if self.size.abs() > f32::EPSILON {
            self.size
        } else {
            1.0
        };
        Self {
            at: self.into_own(world.at),
            turn: self.turn.undone().then(&world.turn),
            size: world.size / size,
        }
    }
}

/// What a shape is.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Is3 {
    /// A box.
    #[default]
    Box,
    /// A ball.
    Ball,
    /// A cylinder.
    Cylinder,
    /// A slope going up forwards.
    Ramp,
    /// Steps going up forwards.
    Stairs,
    /// A cylinder with round ends.
    Pill,
    /// An outline drawn on the ground, as high as it's made: a wall, a path,
    /// a pond's edge.
    Drawn,
    /// A block of flat faces, cut and pulled about: drawn in the level, never
    /// offered with the others.
    Block,
}

/// How many steps stairs have.
pub(crate) const STEPS: u32 = 6;
/// How many sides a cylinder has, and a ball round its middle.
const ROUND: u32 = 32;

/// A shape's triangles, for one a unit each way standing on its place: each
/// corner's place and the way its side is turned, and the corners each goes
/// between, clockwise seen from outside.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Triangles {
    /// The corners.
    pub corners: Vec<(V3, V3)>,
    /// Three for each triangle.
    pub each: Vec<[u32; 3]>,
}

impl Triangles {
    /// A flat side through `corners`, going round clockwise seen from outside.
    pub(crate) fn side(&mut self, corners: &[V3]) {
        let [a, b, c] = [corners[0], corners[1], corners[2]];
        let out = cross(along(b, a, -1.0), along(c, a, -1.0));
        let out = out.map(|n| n / length(out).max(1.0e-12));
        let first = self.corners.len() as u32;
        self.corners.extend(corners.iter().map(|at| (*at, out)));
        for n in 1..corners.len() as u32 - 1 {
            self.each.push([first, first + n, first + n + 1]);
        }
    }

    /// A box from `low` to `high`.
    fn a_box(&mut self, low: V3, high: V3) {
        let at = |x: usize, y: usize, z: usize| {
            [[low, high][x][0], [low, high][y][1], [low, high][z][2]]
        };
        for side in [
            [at(0, 0, 0), at(0, 1, 0), at(1, 1, 0), at(1, 0, 0)],
            [at(1, 0, 1), at(1, 1, 1), at(0, 1, 1), at(0, 0, 1)],
            [at(0, 0, 1), at(0, 1, 1), at(0, 1, 0), at(0, 0, 0)],
            [at(1, 0, 0), at(1, 1, 0), at(1, 1, 1), at(1, 0, 1)],
            [at(0, 1, 0), at(0, 1, 1), at(1, 1, 1), at(1, 1, 0)],
            [at(0, 0, 1), at(0, 0, 0), at(1, 0, 0), at(1, 0, 1)],
        ] {
            self.side(&side);
        }
    }
}

impl Triangles {
    /// How much room is inside them, going all round something.
    fn room(&self) -> f32 {
        let of = |each: &[u32; 3]| {
            let [a, b, c] = each.map(|n| self.corners[n as usize].0);
            dot(a, cross(b, c)) / 6.0
        };
        self.each.iter().map(of).sum()
    }

    /// The outline `points`, cut into `pieces`, raised one unit.
    fn raised(&mut self, points: &[[f32; 2]], pieces: &[Vec<[f32; 2]>]) {
        for piece in pieces {
            let at = |up: f32| move |[x, z]: &[f32; 2]| [*x, up, *z];
            // Going round as x goes to z, a side faces down.
            let foot: Vec<V3> = piece.iter().map(at(0.0)).collect();
            let top: Vec<V3> = piece.iter().rev().map(at(1.0)).collect();
            self.side(&foot);
            self.side(&top);
        }
        let next = points.iter().cycle().skip(1);
        let edges: Vec<([f32; 2], [f32; 2])> = points.iter().copied().zip(next.copied()).collect();
        let twice: f32 = edges.iter().map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
        for (a, b) in edges.into_iter().filter(|(a, b)| a != b) {
            let (a, b) = if twice < 0.0 { (b, a) } else { (a, b) };
            let at = |[x, z]: [f32; 2], up: f32| [x, up, z];
            self.side(&[at(a, 0.0), at(a, 1.0), at(b, 1.0), at(b, 0.0)]);
        }
    }

    /// Something `size` big whose edges are rounded by `edge`: a box, or a
    /// cylinder whose upright side stays as round as it is.
    fn rounded(&mut self, size: V3, edge: f32, is_box: bool) {
        /// How many bands go over an edge.
        const BANDS: u32 = 6;
        let half = size.map(|v| 0.5 * v);
        let turn = |share: f64| {
            let (s, c) = sine_and_cosine(share * std::f64::consts::TAU);
            (s as f32, c as f32)
        };
        // Each way round: the way out there, and where the middle of its bend
        // is from the middle of the whole.
        let mut around: Vec<([f32; 2], [f32; 2])> = Vec::new();
        if is_box {
            for quarter in 0..4 {
                for n in 0..=BANDS {
                    let share = (f64::from(quarter) + f64::from(n) / f64::from(BANDS)) / 4.0;
                    let (s, c) = turn(share);
                    let to = |half: f32, share: f64| {
                        let positive = if share < 0.5 { 1.0 } else { -1.0 };
                        positive * (half - edge)
                    };
                    // Right of the middle for the first two quarters, ahead
                    // for the first and the last.
                    let right = to(half[0], f64::from(quarter) / 4.0);
                    let ahead = to(half[2], f64::from((quarter + 1) % 4) / 4.0);
                    around.push(([s, c], [right, ahead]));
                }
            }
        } else {
            for n in 0..ROUND {
                let (s, c) = turn(f64::from(n) / f64::from(ROUND));
                around.push(([s, c], [s * (half[0] - edge), c * (half[2] - edge)]));
            }
        }
        let count = around.len() as u32;
        let mut rows = Vec::new();
        for (up, first) in [(half[1] - edge, 0), (edge - half[1], BANDS)] {
            for n in 0..=BANDS {
                let (s, c) = turn(f64::from(first + n) / f64::from(4 * BANDS));
                rows.push((up, s, c));
            }
        }
        for (up, across, high) in &rows {
            for ([s, c], [x, z]) in &around {
                let out = [s * across, *high, c * across];
                let at = [
                    x + out[0] * edge,
                    half[1] + up + out[1] * edge,
                    z + out[2] * edge,
                ];
                self.corners.push((at, out));
            }
        }
        for row in 0..rows.len() as u32 - 1 {
            for n in 0..count {
                let next = (n + 1) % count;
                let [a, b] = [n, next].map(|n| row * count + n);
                let [c, d] = [n, next].map(|n| (row + 1) * count + n);
                self.each.extend([[a, c, d], [a, d, b]]);
            }
        }
        // The flat of its top and of its foot.
        let last = (rows.len() as u32 - 1) * count;
        for n in 1..count - 1 {
            self.each.push([0, n, n + 1]);
            self.each.push([last, last + n + 1, last + n]);
        }
    }
}

impl Is3 {
    /// Every one, in the order they're offered.
    pub const ALL: [Self; 7] = [
        Self::Box,
        Self::Ball,
        Self::Cylinder,
        Self::Ramp,
        Self::Stairs,
        Self::Pill,
        Self::Drawn,
    ];

    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Box => "Box",
            Self::Ball => "Ball",
            Self::Cylinder => "Cylinder",
            Self::Ramp => "Ramp",
            Self::Stairs => "Stairs",
            Self::Pill => "Pill",
            Self::Drawn => "Drawn",
            Self::Block => "Block",
        }
    }

    /// Whether its edges can be rounded.
    pub fn has_edges(self) -> bool {
        matches!(self, Self::Box | Self::Cylinder)
    }

    /// How much of the box round it it fills, about.
    fn share(self) -> f32 {
        use std::f32::consts::{FRAC_PI_4, FRAC_PI_6};
        match self {
            Self::Box => 1.0,
            Self::Ball => FRAC_PI_6,
            Self::Cylinder | Self::Pill => FRAC_PI_4,
            Self::Drawn | Self::Block => 1.0,
            Self::Ramp => 0.5,
            // Each step whole from the ground up.
            Self::Stairs => 0.5 + 0.5 / STEPS as f32,
        }
    }

    /// Its triangles, a unit each way.
    pub fn triangles(self) -> Triangles {
        let mut made = Triangles::default();
        let way = |n: u32| {
            let (s, c) =
                sine_and_cosine(f64::from(n % ROUND) / f64::from(ROUND) * std::f64::consts::TAU);
            (s as f32, c as f32)
        };
        match self {
            Self::Box | Self::Drawn | Self::Block => made.a_box([-0.5, 0.0, -0.5], [0.5, 1.0, 0.5]),
            Self::Ramp => {
                let (l, r) = (-0.5, 0.5);
                made.side(&[[l, 0.0, -0.5], [l, 1.0, 0.5], [r, 1.0, 0.5], [r, 0.0, -0.5]]);
                made.side(&[[r, 0.0, 0.5], [r, 1.0, 0.5], [l, 1.0, 0.5], [l, 0.0, 0.5]]);
                made.side(&[[l, 0.0, 0.5], [l, 0.0, -0.5], [r, 0.0, -0.5], [r, 0.0, 0.5]]);
                made.side(&[[l, 0.0, -0.5], [l, 0.0, 0.5], [l, 1.0, 0.5]]);
                made.side(&[[r, 0.0, -0.5], [r, 1.0, 0.5], [r, 0.0, 0.5]]);
            }
            Self::Stairs => {
                for n in 0..STEPS {
                    let share = |n: u32| n as f32 / STEPS as f32;
                    made.a_box(
                        [-0.5, 0.0, share(n) - 0.5],
                        [0.5, share(n + 1), share(n + 1) - 0.5],
                    );
                }
            }
            Self::Cylinder | Self::Pill => {
                let ring = |n: u32, y: f32| {
                    let (s, c) = way(n);
                    [s * 0.5, y, c * 0.5]
                };
                for n in 0..ROUND {
                    let first = made.corners.len() as u32;
                    for (n, y) in [(n, 0.0), (n + 1, 0.0), (n + 1, 1.0), (n, 1.0)] {
                        let (s, c) = way(n);
                        made.corners.push((ring(n, y), [s, 0.0, c]));
                    }
                    made.each.push([first, first + 1, first + 2]);
                    made.each.push([first, first + 2, first + 3]);
                }
                let top: Vec<V3> = (0..ROUND).map(|n| ring(n, 1.0)).collect();
                let foot: Vec<V3> = (0..ROUND).rev().map(|n| ring(n, 0.0)).collect();
                made.side(&top);
                made.side(&foot);
            }
            Self::Ball => {
                let rows = ROUND / 2;
                for row in 0..=rows {
                    let (up, across) = {
                        let (s, c) = sine_and_cosine(
                            f64::from(row) / f64::from(rows) * std::f64::consts::PI,
                        );
                        (c as f32, s as f32)
                    };
                    for n in 0..=ROUND {
                        let (s, c) = way(n);
                        let out = [s * across, up, c * across];
                        let at = [out[0] * 0.5, out[1] * 0.5 + 0.5, out[2] * 0.5];
                        made.corners.push((at, out));
                    }
                }
                for row in 0..rows {
                    for n in 0..ROUND {
                        let a = row * (ROUND + 1) + n;
                        let b = a + ROUND + 1;
                        if row + 1 < rows {
                            made.each.push([a, b, b + 1]);
                        }
                        if row > 0 {
                            made.each.push([a, b + 1, a + 1]);
                        }
                    }
                }
            }
        }
        made
    }

    /// Its triangles, worked out once.
    pub fn known(self) -> &'static Triangles {
        static KNOWN: OnceLock<Vec<Triangles>> = OnceLock::new();
        let known = KNOWN.get_or_init(|| Self::ALL.map(Self::triangles).into());
        &known[Self::ALL.iter().position(|is| *is == self).unwrap_or(0)]
    }
}

/// A shape something has in 3D, standing on its place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Shape3 {
    /// What it is.
    pub is: Is3,
    /// How wide, high and deep it is, in units.
    #[serde(with = "crate::short")]
    pub size: V3,
    /// How round its edges are, in units: a box's or a cylinder's, as far as
    /// half its thinnest side.
    #[serde(with = "crate::short", skip_serializing_if = "is_sharp")]
    pub rounded: f32,
    /// A drawn one's corners in order, right and forward, as shares of its
    /// width and depth: from -0.5 to 0.5.
    #[serde(with = "crate::short", skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<[f32; 2]>,
    /// A block's corners and faces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block: Option<Box<crate::blocks3::Block3>>,
    /// Its colour, multiplied with its material's.
    #[serde(with = "crate::short")]
    pub colour: [f32; 3],
    /// The material it wears, by its file's key: empty for only its colour.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub material: String,
    /// It throws no shadow.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_shadow: bool,
}

impl Default for Shape3 {
    fn default() -> Self {
        Self {
            is: Is3::Box,
            size: [1.0; 3],
            rounded: 0.0,
            points: Vec::new(),
            block: None,
            colour: [0.55; 3],
            material: String::new(),
            no_shadow: false,
        }
    }
}

fn is_sharp(rounded: &f32) -> bool {
    *rounded == 0.0
}

/// The most corners a drawn shape has.
pub const MOST_DRAWN: usize = 200;
/// A new drawn shape's corners: an L.
const DRAWN: [[f32; 2]; 6] = [
    [-0.5, -0.5],
    [0.5, -0.5],
    [0.5, 0.0],
    [0.0, 0.0],
    [0.0, 0.5],
    [-0.5, 0.5],
];
/// Outlines are cut into pieces at this many times their size, where the
/// smallest things told apart are small.
const CUT_AT: f32 = 16.0;

impl Shape3 {
    /// A drawn one's corners: an L until it's drawn.
    pub fn drawn(&self) -> &[[f32; 2]] {
        if self.points.is_empty() {
            &DRAWN
        } else {
            &self.points
        }
    }

    /// Its corners in units, right and forward from its place.
    pub fn corners(&self) -> Vec<[f32; 2]> {
        let [w, _, d] = self.size;
        self.drawn().iter().map(|[x, z]| [x * w, z * d]).collect()
    }

    /// Has it wear the material whose file's key is `material`, empty for none.
    /// The colour it was made in, which would only darken it, goes with that.
    pub fn wear(&mut self, material: &str) {
        let made = Self::default().colour;
        if self.material.is_empty() && !material.is_empty() && self.colour == made {
            self.colour = [1.0; 3];
        }
        self.material = material.to_string();
    }

    /// Has it be drawn through `corners`, in units: as wide and deep as they
    /// reach either way.
    pub fn draw(&mut self, corners: &[[f32; 2]]) {
        let reach = |n: usize| corners.iter().fold(0.0, |far: f32, c| far.max(c[n].abs()));
        let sizes = [0, 1].map(|n| (2.0 * reach(n)).clamp(SIZES[0], SIZES[1]));
        (self.size[0], self.size[2]) = (sizes[0], sizes[1]);
        let share = |c: &[f32; 2]| [0, 1].map(|n| (c[n] / sizes[n]).clamp(-0.5, 0.5));
        self.points = corners.iter().map(share).collect();
    }

    /// How round its edges are: no more than it has room for.
    pub fn edges(&self) -> f32 {
        let [w, h, d] = self.size;
        let room = 0.5 * w.min(h).min(d);
        match self.is {
            Is3::Pill => room,
            is if is.has_edges() => self.rounded.min(room),
            _ => 0.0,
        }
    }

    /// Its outline in pieces that don't bend inwards, as shares: or why it
    /// can't be.
    pub(crate) fn pieces(&self) -> Result<Vec<Vec<[f32; 2]>>, String> {
        let big: Vec<[f32; 2]> = (self.drawn().iter())
            .map(|p| p.map(|v| v * CUT_AT))
            .collect();
        let pieces = physics::cutting::pieces(&big).map_err(|why| why.to_string())?;
        let small = |piece: Vec<[f32; 2]>| piece.iter().map(|p| p.map(|v| v / CUT_AT)).collect();
        Ok(pieces.into_iter().map(small).collect())
    }

    /// How much room it takes up, in cubic units.
    pub fn room(&self) -> f32 {
        let [w, h, d] = self.size;
        if self.is == Is3::Block {
            return self.block().map_or(0.0, |block| block.holds() as f32);
        }
        if self.edges() > 0.0
            && let Some(made) = self.own_triangles()
        {
            return made.room();
        }
        let share = match self.is {
            Is3::Drawn => {
                let points = self.drawn();
                let twice = |n: usize| {
                    let ([ax, az], [bx, bz]) = (points[n], points[(n + 1) % points.len()]);
                    ax * bz - bx * az
                };
                0.5 * (0..points.len()).map(twice).sum::<f32>().abs()
            }
            is => is.share(),
        };
        share * w * h * d
    }

    /// Its own triangles, for one that isn't an even one pulled to its size:
    /// a drawn one's a unit each way, others' as big as they are.
    pub fn own_triangles(&self) -> Option<Triangles> {
        if self.is == Is3::Block {
            return Some(self.block.as_ref()?.triangles());
        }
        let mut made = Triangles::default();
        if self.is == Is3::Drawn {
            made.raised(self.drawn(), &self.pieces().ok()?);
            return Some(made);
        }
        let edge = self.edges();
        if edge <= 0.0 {
            return None;
        }
        made.rounded(self.size, edge, self.is == Is3::Box);
        Some(made)
    }
}

/// A model an entity shows, from one of the project's model files, standing as
/// the file has it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Model3 {
    /// The model file, by its ID.
    pub file: String,
    /// The material files this one wears, by their keys, each in place of what
    /// others wear for the file's own material of that name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub materials: BTreeMap<String, String>,
    /// It throws no shadow.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_shadow: bool,
    /// The animation it starts in, by its name: empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub animation: String,
    /// The page of states that says what it plays, by its file's key: empty for
    /// none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub states: String,
    /// How long one animation eases into the next, in seconds.
    #[serde(with = "crate::short", skip_serializing_if = "is_usual_ease")]
    pub eases: f32,
    /// What it's playing, in a game that runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playing: Option<Box<Playing3>>,
}

fn is_usual_ease(eases: &f32) -> bool {
    *eases == EASES
}

impl Default for Model3 {
    fn default() -> Self {
        Self {
            file: String::new(),
            materials: BTreeMap::new(),
            no_shadow: false,
            animation: String::new(),
            states: String::new(),
            eases: EASES,
            playing: None,
        }
    }
}

impl Model3 {
    /// The key of the material file worn in place of the file's own `material`,
    /// if one is: this one's, or what every one of it does as it `is`.
    pub fn wears<'a>(&'a self, is: &'a ModelIs, material: &str) -> Option<&'a str> {
        let worn = self.materials.get(material);
        let worn = worn.or_else(|| is.materials.get(material));
        worn.map(String::as_str).filter(|key| !key.is_empty())
    }
}

/// What the world knows of a model: its triangles, and as ground to stand on,
/// made ready once it's asked for.
#[derive(Debug, Clone)]
pub struct Shell3 {
    shell: models::Shell,
    /// The name of the material that most of it has.
    mostly: String,
    ground: OnceLock<Option<Arc<Ground>>>,
    wrapped: Option<Arc<Sided>>,
    /// Cut into solids, by how many there may be.
    cut: Arc<Mutex<BTreeMap<u8, Arc<OnceLock<Pieces>>>>>,
}

/// The solids a model's cut into, at its own size.
#[derive(Debug, Clone)]
pub struct Pieces(pub(crate) Arc<[Arc<Sided>]>);

impl Pieces {
    /// How many there are.
    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// How much room they take, in cubic units.
    pub fn room(&self) -> f32 {
        self.0.iter().map(|piece| piece.bulk().size).sum()
    }

    /// The two ends of each of their edges.
    pub fn edges(&self) -> impl Iterator<Item = [V3; 2]> + '_ {
        let all = self.0.iter().flat_map(|piece| piece.edges());
        all.map(|ends| ends.map(physics3d::maths::V3::three))
    }
}

/// How thick a flat model is made to fall, in units.
const THIN: f32 = 0.01;
/// More triangles than this are made ready to stand on only once something
/// does.
const READY: usize = 200_000;

impl Shell3 {
    /// The model with these triangles.
    pub fn new(shell: models::Shell) -> Self {
        let corners = shell.triangles().iter().flatten();
        let mut corners: Vec<physics3d::maths::V3> =
            corners.map(|c| physics3d::maths::V3::of(*c)).collect();
        // Flat things are given a centimetre's thickness.
        let wrapped = Sided::wrapped(&corners).or_else(|_| {
            for n in 0..corners.len() {
                for by in [[THIN, 0.0, 0.0], [0.0, THIN, 0.0], [0.0, 0.0, THIN]] {
                    corners.push(corners[n] + physics3d::maths::V3::of(by));
                }
            }
            Sided::wrapped(&corners)
        });
        let made = Self {
            shell,
            mostly: String::new(),
            ground: OnceLock::new(),
            wrapped: wrapped.ok().map(Arc::new),
            cut: Arc::default(),
        };
        if made.shell.triangles().len() <= READY {
            made.ground();
        }
        made
    }

    /// The same for what never falls and isn't cut: made in no time.
    pub(crate) fn that_stays(shell: models::Shell) -> Self {
        Self {
            shell,
            mostly: String::new(),
            ground: OnceLock::new(),
            wrapped: None,
            cut: Arc::default(),
        }
    }

    /// The same, most of it having its file's own `material`.
    pub fn made_of(mut self, material: &str) -> Self {
        self.mostly = material.to_string();
        self
    }

    /// The name of the material that most of it has.
    pub fn mostly(&self) -> &str {
        &self.mostly
    }

    /// Its triangles.
    pub fn shell(&self) -> &models::Shell {
        &self.shell
    }

    /// Cut into up to `most` solids, at its own size. The first time for each
    /// number takes a moment.
    pub fn cut(&self, most: u8) -> Pieces {
        let kept = self.kept_cut(most);
        kept.get_or_init(|| self.cut_now(most)).clone()
    }

    /// The same if it's ready. If not, it's made ready beside whatever else is
    /// going on.
    pub fn cut_soon(self: &Arc<Self>, most: u8) -> Option<Pieces> {
        if most <= 1 {
            return Some(self.cut(most));
        }
        let kept = self.kept_cut(most);
        // Held by whoever's cutting it too.
        if kept.get().is_none() && Arc::strong_count(&kept) <= 2 {
            let (own, held) = (Arc::clone(self), Arc::clone(&kept));
            std::thread::spawn(move || {
                held.get_or_init(|| own.cut_now(most));
            });
        }
        kept.get().cloned()
    }

    fn kept_cut(&self, most: u8) -> Arc<OnceLock<Pieces>> {
        let mut cut = self.cut.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(cut.entry(most.max(1)).or_default())
    }

    /// Whether it's been cut into up to `most` solids already.
    #[cfg(test)]
    pub(crate) fn is_cut(&self, most: u8) -> bool {
        self.kept_cut(most).get().is_some()
    }

    fn cut_now(&self, most: u8) -> Pieces {
        let whole = || Pieces(self.wrapped.iter().cloned().collect());
        if most <= 1 {
            return whole();
        }
        let triangles = self.shell.triangles().iter();
        let all: Vec<_> = triangles.map(|t| t.map(physics3d::maths::V3::of)).collect();
        let cut = physics3d::carving::carved(&all, usize::from(most));
        if cut.is_empty() {
            return whole();
        }
        Pieces(cut.into_iter().map(Arc::new).collect())
    }

    /// As ground, at its own size: none for one with nothing to stand on.
    pub(crate) fn ground(&self) -> Option<&Arc<Ground>> {
        let made = self.ground.get_or_init(|| {
            let triangles = self.shell.triangles().iter();
            let all = triangles.map(|t| (t.map(physics3d::maths::V3::of), 0));
            Ground::new(all, Vec::new()).ok().map(Arc::new)
        });
        made.as_ref()
    }
}

/// The project's models, by their files' IDs, as the world knows them.
pub type Shells = BTreeMap<String, Known3>;

/// One of them.
#[derive(Debug, Clone)]
pub struct Known3 {
    /// Its triangles, as big as it is.
    pub shell: Arc<Shell3>,
    /// How every one of it is.
    pub is: Arc<ModelIs>,
    /// Its bones and animations, if it has any.
    pub moves: Option<Arc<Moves3>>,
    /// What code calls it: empty for nothing it can use.
    pub called: String,
    /// What's worked out of those once, when it's first asked for.
    pub worked: Arc<Worked3>,
}

/// What's worked out of a model for all that show it.
#[derive(Debug, Default)]
pub struct Worked3 {
    /// The parts it goes limp in.
    pub(crate) parts: OnceLock<Vec<crate::limbs3::Part3>>,
    /// For each of those, which before it are into it.
    pub(crate) into: OnceLock<Vec<Vec<usize>>>,
    /// Its bones that sway.
    pub(crate) sways: OnceLock<Vec<crate::sways3::Swayer>>,
    /// How far from its place any of it gets.
    pub(crate) farthest: OnceLock<f32>,
}

/// The sun and the sky: its light goes the way its entity's turned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Sun3 {
    /// The sun's colour.
    #[serde(with = "crate::short")]
    pub colour: [f32; 3],
    /// How bright it is: 1 as made.
    #[serde(with = "crate::short")]
    pub bright: f32,
    /// The sky straight up.
    #[serde(with = "crate::short")]
    pub sky: [f32; 3],
    /// The sky at its foot, which is the fog's colour too.
    #[serde(with = "crate::short")]
    pub foot: [f32; 3],
    /// How far off fog begins, in units, if there's any.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub fog: Option<f32>,
    /// How dark it gets where things meet, from 0 to 1.
    #[serde(with = "crate::short", skip_serializing_if = "is_usual_corners")]
    pub corners: f32,
}

/// How dark corners are, unless a level says.
const CORNERS: f32 = 0.6;

fn is_usual_corners(corners: &f32) -> bool {
    *corners == CORNERS
}

impl Default for Sun3 {
    fn default() -> Self {
        Self {
            colour: [1.0, 0.95, 0.87],
            bright: 1.0,
            sky: [0.27, 0.39, 0.54],
            foot: [0.60, 0.66, 0.71],
            fog: Some(40.0),
            corners: CORNERS,
        }
    }
}

/// How a new sun is turned: as at nine in the morning.
pub const SUN_TURN: V3 = [45.25, 45.0, 0.0];

/// How high the sun gets, at twelve, in degrees.
const HIGHEST: f32 = 64.0;

/// How the sun's turned at `hour`, from 6 to 18: up on the left in the
/// morning, overhead and behind at twelve, down on the right in the evening.
pub fn sun_at(hour: f32) -> V3 {
    let hour = hour.clamp(6.0, 18.0);
    let (rise, _) = sine_and_cosine(f64::from(hour - 6.0) / 12.0 * std::f64::consts::PI);
    let hundredths = |v: f32| (v * 100.0).round() / 100.0;
    [
        hundredths(HIGHEST * rise as f32),
        hundredths((12.0 - hour) * 15.0),
        0.0,
    ]
}

/// The hour a sun turned so shines at, if [`sun_at`] turned it.
pub fn hour_of(turn: V3) -> Option<f32> {
    let hour = 12.0 - turn[1] / 15.0;
    let as_at = sun_at(hour);
    let same = (0..3).all(|n| (as_at[n] - turn[n]).abs() < 0.1);
    (same && (6.0..=18.0).contains(&hour)).then_some(hour)
}

/// A camera: the game's seen from its place, the way it's turned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Camera3 {
    /// How much it sees from top to bottom, in degrees.
    #[serde(with = "crate::short")]
    pub angle: f32,
    /// The game isn't seen through it: the first that isn't off is the one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// It goes round what it's in, turned by the player.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<Round3>,
}

impl Default for Camera3 {
    fn default() -> Self {
        Self {
            angle: 50.0,
            off: false,
            round: None,
        }
    }
}

/// An entity in a 3D level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct In3d {
    /// Its place, in units: from its parent, or in the world.
    #[serde(with = "crate::short")]
    pub position: V3,
    /// Its turn, in degrees, kept as they were typed.
    #[serde(with = "crate::short", skip_serializing_if = "is_unturned")]
    pub turn: V3,
    /// Its size: 1 as made.
    #[serde(with = "crate::short", skip_serializing_if = "is_as_made")]
    pub size: f32,
    /// The bone of the model it's under that it's fastened to: empty for none.
    #[serde(rename = "on_bone", skip_serializing_if = "String::is_empty")]
    pub bone: String,
    /// The bone that holds it, of the model that has it, or something it's on,
    /// fastened to another: empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub held_by: String,
    /// What it's solid as, for a limb of someone limp: made and let go as they
    /// are, and never kept.
    #[serde(skip)]
    pub limb: Option<Box<crate::limp3::Limb3>>,
    /// Its shape, if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape3>,
    /// The model it shows, if it shows one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<Model3>,
    /// It's only a bit of its shape or its model, broken off.
    #[serde(
        with = "crate::broken3::shared",
        skip_serializing_if = "Option::is_none"
    )]
    pub broken: Option<Arc<Broken3>>,
    /// The ground of hills it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ground: Option<Box<Ground3>>,
    /// The line it has, for things to lie and go along.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<Box<Line3>>,
    /// What the room standing on its place does to what's in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<Box<Area3>>,
    /// Its Trace: a line that says what's first in its way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace: Option<Box<Trace3>>,
    /// Its shape is solid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collider: Option<Collider3>,
    /// It falls, or is moved by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Body3>,
    /// It walks, jumps and swims by itself, as the player asks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<Box<Character3>>,
    /// It's the sun and the sky.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sun: Option<Sun3>,
    /// Its light, if it shines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<crate::lamps3::Light3>,
    /// It's a camera.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera: Option<Camera3>,
}

fn is_unturned(turn: &V3) -> bool {
    *turn == [0.0; 3]
}

fn is_as_made(size: &f32) -> bool {
    *size == 1.0
}

impl Default for In3d {
    fn default() -> Self {
        Self::at([0.0; 3])
    }
}

impl In3d {
    /// Nothing but a place.
    pub fn at(position: V3) -> Self {
        Self {
            position,
            turn: [0.0; 3],
            size: 1.0,
            bone: String::new(),
            held_by: String::new(),
            limb: None,
            shape: None,
            model: None,
            broken: None,
            ground: None,
            line: None,
            area: None,
            trace: None,
            collider: None,
            body: None,
            character: None,
            sun: None,
            light: None,
            camera: None,
        }
    }

    /// Its place, from its parent if it has one.
    pub fn place(&self) -> Place3 {
        Place3 {
            at: self.position,
            turn: Turn3::from_degrees(self.turn),
            size: self.size,
        }
    }

    /// Puts it at `place`: its degrees are kept if it's turned as it was.
    pub fn put(&mut self, place: &Place3) {
        self.position = place.at.map(|v| v.clamp(-FARTHEST, FARTHEST));
        self.size = place.size;
        let off = |a: V3, b: V3| [0, 1, 2].iter().any(|n| (a[*n] - b[*n]).abs() > 1.0e-6);
        let now = Turn3::from_degrees(self.turn).0;
        if [0, 1, 2].iter().any(|n| off(now[*n], place.turn.0[*n])) {
            self.turn = place.turn.degrees();
        }
    }

    /// It as set, with nothing of a game's run.
    pub fn settings(&self) -> Self {
        let mut set = self.clone();
        if let Some(body) = &mut set.body {
            body.going = None;
        }
        if let Some(character) = &mut set.character {
            character.going = None;
        }
        if let Some(round) = set.camera.as_mut().and_then(|c| c.round.as_mut()) {
            round.now = None;
        }
        set
    }

    /// The layers it's solid on: its character's or its collider's.
    pub fn layers(&self) -> Option<u16> {
        let character = self.character.as_ref().map(|c| c.layers);
        character.or(self.collider.as_ref().map(|c| c.layers))
    }

    /// Puts it on `layers`: whether it's solid.
    pub fn set_layers(&mut self, layers: u16) -> bool {
        if let Some(character) = &mut self.character {
            character.layers = layers;
        }
        if let Some(collider) = &mut self.collider {
            collider.layers = layers;
        }
        self.character.is_some() || self.collider.is_some()
    }

    /// Has the `part` of a copy as `other` has it: what it looks like, its sun,
    /// its area and so on, by the parts of what's flat.
    pub fn take_part(&mut self, other: &Self, part: Part) {
        match part {
            Part::Look => {
                self.shape.clone_from(&other.shape);
                self.model.clone_from(&other.model);
                self.ground.clone_from(&other.ground);
            }
            Part::Zone => self.area.clone_from(&other.area),
            Part::Trace => self.trace.clone_from(&other.trace),
            Part::Collider => self.collider.clone_from(&other.collider),
            Part::Body => self.body.clone_from(&other.body),
            Part::Character => self.character.clone_from(&other.character),
            Part::Light => {
                self.sun.clone_from(&other.sun);
                self.light = other.light;
            }
            Part::Camera => self.camera.clone_from(&other.camera),
            _ => {}
        }
    }

    /// Whether the two's `part` isn't the same.
    pub fn part_differs(&self, other: &Self, part: Part) -> bool {
        let mut taken = self.settings();
        taken.take_part(&other.settings(), part);
        taken != self.settings()
    }
}

/// The level a new 3D game starts with: a sun, a floor with its top at 0, and
/// a camera looking at it.
pub fn first_level() -> World {
    let mut world = World::default();
    let mut add = |name: &str, is: In3d| {
        let id = world.spawn(name, crate::world::Transform::at([0.0; 2]));
        if let Some(entity) = world.get_mut(id) {
            entity.in3d = Some(Box::new(is));
        }
    };
    add(
        "Sun",
        In3d {
            turn: SUN_TURN,
            sun: Some(Sun3::default()),
            ..In3d::at([-4.0, 6.0, -4.0])
        },
    );
    add(
        "Floor",
        In3d {
            shape: Some(Shape3 {
                size: [20.0, 0.5, 20.0],
                colour: FLOOR,
                ..Shape3::default()
            }),
            collider: Some(Collider3::default()),
            ..In3d::at([0.0, -0.5, 0.0])
        },
    );
    add(
        "Camera",
        In3d {
            turn: [15.0, 0.0, 0.0],
            camera: Some(Camera3::default()),
            ..In3d::at([0.0, 3.5, -9.0])
        },
    );
    world
}

/// How far along a line ground is looked for.
const FAR_SEEN: f32 = 1.0e5;
/// A new floor's colour.
const FLOOR: [f32; 3] = [0.25; 3];

/// Why `is` can't be used as it is, if it can't.
pub fn problem(is: &In3d) -> Option<String> {
    let far = is
        .position
        .iter()
        .any(|v| !v.is_finite() || v.abs() > FARTHEST);
    if far {
        return Some(format!(
            "its place is up to {FARTHEST} units from the middle"
        ));
    }
    let is_turned = |v: &f32| v.is_finite() && v.abs() <= MOST_TURNED;
    if !is.turn.iter().all(is_turned) {
        return Some("its turn is three ordinary numbers, in degrees".into());
    }
    if !(1.0e-4..=1.0e5).contains(&is.size) {
        return Some("its size is over 0, up to 100,000".into());
    }
    let shares = |c: &[f32; 3]| c.iter().all(|v| (0.0..=1.0).contains(v));
    if let Some(shape) = &is.shape {
        if !shape.size.iter().all(|v| (SIZES[0]..=SIZES[1]).contains(v)) {
            return Some(format!(
                "its shape is from {} to {} units each way",
                SIZES[0], SIZES[1]
            ));
        }
        if !(0.0..=SIZES[1]).contains(&shape.rounded) {
            return Some("its edges are rounded by 0 or more".into());
        }
        if shape.points.len() > MOST_DRAWN
            || !(shape.points.iter().flatten()).all(|v| (-0.501..=0.501).contains(v))
        {
            return Some(format!(
                "its outline has up to {MOST_DRAWN} corners, within its size"
            ));
        }
        if shape.is == Is3::Drawn
            && let Err(why) = shape.pieces()
        {
            return Some(why);
        }
        if let Some(why) = shape.block.as_ref().and_then(|own| own.problem(shape.size)) {
            return Some(why);
        }
        if (shape.is == Is3::Block) != shape.block.is_some() {
            return Some("a block has its corners and faces, and nothing else has".into());
        }
        if !shares(&shape.colour) {
            return Some("its shape's colour is three numbers from 0 to 1".into());
        }
    }
    let playing = is.model.as_ref().and_then(|model| model.playing.as_deref());
    let limp = playing.and_then(|playing| playing.limp.as_deref());
    if limp.is_some_and(|limp| !limp.is_fine()) {
        return Some("where its limp limbs are is ordinary numbers".into());
    }
    if let Some(why) = is.ground.as_deref().and_then(ground3_problem) {
        return Some(why);
    }
    if let Some(why) = is.line.as_deref().and_then(line3_problem) {
        return Some(why);
    }
    if let Some(why) = is.trace.as_deref().and_then(trace3_problem) {
        return Some(why);
    }
    if let Some(why) = is.broken.as_deref().and_then(bit_problem) {
        return Some(why);
    }
    if let Some(why) = is.area.as_deref().and_then(area3_problem) {
        return Some(why);
    }
    if let Some(why) = is.collider.as_ref().and_then(collider_problem) {
        return Some(why);
    }
    if let Some(why) = is.body.as_ref().and_then(body_problem) {
        return Some(why);
    }
    if let Some(why) = is.character.as_deref().and_then(character3_problem) {
        return Some(why);
    }
    if let Some(why) = is.light.as_ref().and_then(crate::lamps3::light3_problem) {
        return Some(why);
    }
    if let Some(sun) = &is.sun {
        if ![sun.colour, sun.sky, sun.foot].iter().all(shares) {
            return Some("the sun's and the sky's colours are three numbers from 0 to 1".into());
        }
        if !(0.0..=20.0).contains(&sun.bright) {
            return Some("the sun is from 0 to 20 bright".into());
        }
        if !(0.0..=1.0).contains(&sun.corners) {
            return Some("how dark corners are goes from 0 to 1".into());
        }
        if sun.fog.is_some_and(|v| !(0.0..=FARTHEST).contains(&v)) {
            return Some("fog begins 0 units away or more".into());
        }
    }
    let angle = is.camera.as_ref().map(|c| c.angle);
    if angle.is_some_and(|a| !(1.0..=170.0).contains(&a)) {
        return Some("a camera sees from 1 to 170 degrees".into());
    }
    let round = is.camera.as_ref().and_then(|c| c.round.as_ref());
    round.and_then(round3_problem)
}

/// Something met by a line through the level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Met3 {
    /// What it is.
    pub id: EntityId,
    /// How far along the line, in units.
    pub far: f32,
    /// Where.
    pub at: V3,
    /// The way its side there is turned.
    pub out: V3,
}

/// How far along the line from `from` towards `way` the triangle is met from
/// its front.
fn meets(from: V3, way: V3, [a, b, c]: [V3; 3]) -> Option<f32> {
    let (ab, ac) = (along(b, a, -1.0), along(c, a, -1.0));
    let out = cross(ab, ac);
    let towards = -dot(way, out);
    if towards <= 0.0 {
        return None;
    }
    let by = along(from, a, -1.0);
    let far = dot(by, out);
    if far < 0.0 {
        return None;
    }
    let side = cross(by, way);
    let (u, v) = (dot(ac, side), -dot(ab, side));
    (u >= 0.0 && v >= 0.0 && u + v <= towards).then(|| far / towards)
}

impl World {
    /// The 3D part of `id`, if it has one.
    pub fn in3d(&self, id: EntityId) -> Option<&In3d> {
        self.get(id)?.in3d.as_deref()
    }

    /// Where `id` stands in a 3D level, its parents' places counted.
    pub fn place3(&self, id: EntityId) -> Option<Place3> {
        let own = |id: EntityId| {
            let place = self.in3d(id)?.place();
            Some(self.hook3(id).map_or(place, |hook| hook.then(&place)))
        };
        let mut place = own(id)?;
        let mut up = self.get(id)?.parent();
        while let Some(parent) = up {
            if let Some(is) = own(parent) {
                place = is.then(&place);
            }
            up = self.get(parent)?.parent();
        }
        Some(place)
    }

    /// When anything that [`World::place3`], [`World::hidden`] and what `id` itself
    /// is come from last changed: the same number, the same answers, in this world
    /// and its copies. None for one that goes where a bone does.
    pub fn stamp3(&self, id: EntityId) -> Option<u64> {
        let mut last = 0;
        let mut at = id.slot();
        if !self.lives(id) {
            return None;
        }
        loop {
            if !self.hooks3.is_empty() && self.hook3(self.at_slot(at)?).is_some() {
                return None;
            }
            last = self.stamps.of(at).max(last);
            match self.link(at)?.up {
                crate::world::NO_SLOT => return Some(last),
                up => at = up as usize,
            }
        }
    }

    /// Puts `id` at `place` in the world, whatever it's under.
    pub fn put3(&mut self, id: EntityId, place: &Place3) {
        let parent = self
            .get(id)
            .and_then(|e| e.parent())
            .and_then(|p| self.place3(p));
        let parent = match (parent, self.hook3(id)) {
            (Some(parent), Some(hook)) => Some(parent.then(hook)),
            (parent, _) => parent,
        };
        let own = parent.map_or(*place, |p| p.inside(place));
        if let Some(is) = self.get_mut(id).and_then(|e| e.in3d.as_deref_mut()) {
            is.put(&own);
        }
    }

    /// Whether `id` is `top` or under it.
    fn is_of(&self, id: EntityId, top: EntityId) -> bool {
        let mut at = Some(id);
        while let Some(now) = at {
            if now == top {
                return true;
            }
            at = self.get(now).and_then(|e| e.parent());
        }
        false
    }

    /// What a line from `from` along `way` (one unit long) meets first, but
    /// for `but` and what's under it, and what's hidden.
    pub fn met3(&self, from: V3, way: V3, but: Option<EntityId>) -> Option<Met3> {
        let mut first: Option<Met3> = None;
        for id in self.having(crate::kinds::Kind::Shape3) {
            if but.is_some_and(|top| self.is_of(id, top)) || self.hidden(id) {
                continue;
            }
            let Some((shape, place)) = self
                .in3d(id)
                .filter(|is| is.broken.is_none())
                .and_then(|is| is.shape.as_ref())
                .zip(self.place3(id))
            else {
                continue;
            };
            // As the shape sees the line, itself one unit each way. The way
            // isn't one unit long there, so how far along stays the same.
            let shrunk = |v: V3| [0, 1, 2].map(|n| v[n] / shape.size[n]);
            let own_from = shrunk(place.into_own(from));
            let own_way = shrunk(place.turn.back(way).map(|n| n / place.size));
            // Past the ball round it, nothing's met.
            let to = along([0.0, 0.5, 0.0], own_from, -1.0);
            let long = dot(own_way, own_way).max(1.0e-20);
            let off = along(to, own_way, -(dot(to, own_way) / long).max(0.0));
            if dot(off, off) > 0.7501 {
                continue;
            }
            let has_own = matches!(shape.is, Is3::Drawn | Is3::Block);
            let drawn = has_own.then(|| shape.own_triangles());
            let known = match &drawn {
                Some(Some(drawn)) => drawn,
                _ => shape.is.known(),
            };
            for each in &known.each {
                let three = each.map(|n| known.corners[n as usize].0);
                let Some(far) = meets(own_from, own_way, three) else {
                    continue;
                };
                if first.is_none_or(|f| far < f.far) {
                    let out = cross(
                        along(three[1], three[0], -1.0),
                        along(three[2], three[0], -1.0),
                    );
                    let out = place.turn.turn(shrunk(out));
                    first = Some(Met3 {
                        id,
                        far,
                        at: along(from, way, far),
                        out: out.map(|n| n / length(out).max(1.0e-20)),
                    });
                }
            }
        }
        for id in self.having(crate::kinds::Kind::Ground3) {
            if but.is_some_and(|top| self.is_of(id, top)) || self.hidden(id) {
                continue;
            }
            let ground = self.in3d(id).and_then(|is| is.ground.as_deref());
            let Some((ground, place)) = ground.zip(self.place3(id)) else {
                continue;
            };
            let size = place.size.max(f32::EPSILON);
            let own_way = place.turn.back(way).map(|n| n / size);
            let far = first.map_or(FAR_SEEN, |f| f.far);
            if let Some(met) = ground.meets(place.into_own(from), own_way, far) {
                first = Some(Met3 {
                    id,
                    far: met.far,
                    at: along(from, way, met.far),
                    out: place.turn.turn(met.out),
                });
            }
        }
        for id in self.having(crate::kinds::Kind::Line3) {
            if but.is_some_and(|top| self.is_of(id, top)) || self.hidden(id) {
                continue;
            }
            let laid = self.laid3(id);
            let shell = laid.and_then(|laid| laid.shell.clone());
            let Some((shell, place)) = shell.zip(self.place3(id)) else {
                continue;
            };
            let size = place.size.max(f32::EPSILON);
            let own_way = place.turn.back(way).map(|n| n / size);
            let met = shell.shell().meets(place.into_own(from), own_way);
            let Some(met) = met.filter(|met| first.is_none_or(|f| met.far < f.far)) else {
                continue;
            };
            let out = place.turn.turn(met.out);
            first = Some(Met3 {
                id,
                far: met.far,
                at: along(from, way, met.far),
                out: out.map(|n| n / length(out).max(1.0e-20)),
            });
        }
        let bits = |id: &EntityId| self.in3d(*id).is_some_and(|is| is.broken.is_some());
        let shapes = self.having(crate::kinds::Kind::Shape3).into_iter();
        let bits = shapes
            .chain(self.having(crate::kinds::Kind::Model3))
            .filter(bits);
        for id in bits {
            if but.is_some_and(|top| self.is_of(id, top)) || self.hidden(id) {
                continue;
            }
            let bit = self.in3d(id).and_then(|is| is.broken.as_deref());
            let Some((bit, place)) = bit.zip(self.place3(id)) else {
                continue;
            };
            let size = place.size.max(f32::EPSILON);
            let own_way = place.turn.back(way).map(|n| n / size);
            let own_from = place.into_own(from);
            let known = bit.triangles();
            for each in &known.each {
                let three = each.map(|n| known.corners[n as usize].0);
                let far = meets(own_from, own_way, three);
                let Some(far) = far.filter(|far| first.is_none_or(|f| *far < f.far)) else {
                    continue;
                };
                first = Some(Met3 {
                    id,
                    far,
                    at: along(from, way, far),
                    out: place.turn.turn(known.corners[each[0] as usize].1),
                });
            }
        }
        for id in self.having(crate::kinds::Kind::Model3) {
            let is_bit = self.in3d(id).is_some_and(|is| is.broken.is_some());
            if is_bit || but.is_some_and(|top| self.is_of(id, top)) || self.hidden(id) {
                continue;
            }
            let Some((shell, place)) = self.shell(id).zip(self.place3(id)) else {
                continue;
            };
            // Its way isn't one unit long as the model sees it, so how far along
            // stays the same.
            let size = place.size.max(f32::EPSILON);
            let own_way = place.turn.back(way).map(|n| n / size);
            let Some(met) = shell.shell().meets(place.into_own(from), own_way) else {
                continue;
            };
            if first.is_none_or(|f| met.far < f.far) {
                let out = place.turn.turn(met.out);
                first = Some(Met3 {
                    id,
                    far: met.far,
                    at: along(from, way, met.far),
                    out: out.map(|n| n / length(out).max(1.0e-20)),
                });
            }
        }
        first
    }

    /// The project's models, as the world knows them.
    pub fn shells(&self) -> &Arc<Shells> {
        &self.shells
    }

    /// Lets the world know the project's models: what shows one is solid as it
    /// is now.
    pub fn set_shells(&mut self, shells: &Arc<Shells>) {
        if Arc::ptr_eq(&self.shells, shells) {
            return;
        }
        self.shells = shells.clone();
        self.bones3.forget();
        let lines = self.having(crate::kinds::Kind::Line3).into_iter();
        for id in lines.chain(self.having(crate::kinds::Kind::Model3)) {
            self.bodies3.mark(id.slot() as u32);
        }
    }

    /// What lies along the line `id` has.
    pub fn laid3(&self, id: EntityId) -> Option<Arc<crate::laid3::Laid3>> {
        Some(self.in3d(id)?.line.as_ref()?.laid(&self.shells))
    }

    /// The triangles of the model `id` shows, if it's known.
    pub fn shell(&self, id: EntityId) -> Option<&Arc<Shell3>> {
        self.known3(id).map(|known| &known.shell)
    }

    /// What's known of the model `id` shows.
    pub fn known3(&self, id: EntityId) -> Option<&Known3> {
        self.shells.get(&self.in3d(id)?.model.as_ref()?.file)
    }

    /// The box round what `id` itself is, as it has it: its shape's or its
    /// area's, its model's, or both's.
    pub fn own_box3(&self, id: EntityId) -> Option<[V3; 2]> {
        let is = self.in3d(id)?;
        if let Some(bit) = &is.broken {
            return bit.bounds();
        }
        if let (Some(ground), None) = (is.ground.as_deref(), &is.shape) {
            let ([w, d], [low, high]) = (ground.wide(), ground.heights());
            return Some([[-w / 2.0, low, -d / 2.0], [w / 2.0, high, d / 2.0]]);
        }
        if let (Some(line), None) = (is.line.as_deref(), &is.shape) {
            let laid = line.laid(&self.shells);
            let of_it = laid.shell.as_ref().map(|shell| shell.shell().bounds());
            return of_it.or_else(|| {
                let first = laid.stops.first()?.at;
                let round = laid.stops.iter().fold([first; 2], |[low, high], stop| {
                    [
                        [0, 1, 2].map(|n| low[n].min(stop.at[n])),
                        [0, 1, 2].map(|n| high[n].max(stop.at[n])),
                    ]
                });
                Some(round)
            });
        }
        let size = is.shape.as_ref().map(|shape| shape.size);
        let size = size.or_else(|| Some(is.area.as_deref()?.size));
        let size = size.or_else(|| {
            let c = is.character.as_deref()?;
            Some([c.wide, c.high, c.wide])
        });
        let shape = size.map(|[w, h, d]| [[-w / 2.0, 0.0, -d / 2.0], [w / 2.0, h, d / 2.0]]);
        match (shape, self.shell(id).map(|s| s.shell().bounds())) {
            (Some([a, b]), Some([c, d])) => Some([
                [0, 1, 2].map(|n| a[n].min(c[n])),
                [0, 1, 2].map(|n| b[n].max(d[n])),
            ]),
            (one, other) => one.or(other),
        }
    }

    /// The box round `id`'s shape and all that's under it, straight in the
    /// world: its least and most corner.
    pub fn box3(&self, id: EntityId) -> Option<[V3; 2]> {
        let mut found: Option<[V3; 2]> = None;
        let mut left = vec![id];
        while let Some(id) = left.pop() {
            left.extend(self.get(id).map(|e| e.children()).unwrap_or_default());
            let Some((own, place)) = self.own_box3(id).zip(self.place3(id)) else {
                continue;
            };
            for n in 0..8 {
                let corner = place.point([0, 1, 2].map(|bit| own[n >> bit & 1][bit]));
                let [low, high] = found.get_or_insert([corner; 2]);
                for n in 0..3 {
                    low[n] = low[n].min(corner[n]);
                    high[n] = high[n].max(corner[n]);
                }
            }
        }
        found
    }

    /// How far under `id`'s place the first thing below it is, if there's
    /// any: what `id` would land on.
    pub fn below3(&self, id: EntityId) -> Option<Met3> {
        let at = self.place3(id)?.at;
        self.met3(
            along(at, [0.0, 1.0, 0.0], 1.0e-3),
            [0.0, -1.0, 0.0],
            Some(id),
        )
    }
}

#[cfg(test)]
#[path = "in3d_tests.rs"]
mod tests;
