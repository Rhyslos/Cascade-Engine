//! Seeing in 3D: from where, which way and how wide. Right is x, up is y and
//! forward is z.

/// Three numbers: a place or a way.
pub type V3 = [f32; 3];

/// How much of the world is seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Width {
    /// As an eye sees it, what's farther smaller: this many degrees from
    /// top to bottom.
    Angle(f32),
    /// Straight on, everything at its own size: this many units from top to
    /// bottom.
    Flat(f32),
}

/// How a depth says how far ahead something is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Deep {
    /// This over it.
    Near(f32),
    /// This times how much less than a half it is.
    Flat(f32),
}

/// Where the world's seen from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    /// Where it is.
    pub at: V3,
    /// Its own right, up and forward, each one unit long.
    pub ways: [V3; 3],
    /// How much it sees.
    pub width: Width,
}

/// Nearer than this isn't drawn, in units.
const NEAR: f32 = 0.05;
/// How far a flat view sees before and behind it, in units.
const FLAT: f32 = 2_000.0;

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

/// `v` one unit long, or `or` if it has no length.
pub fn unit(v: V3, or: V3) -> V3 {
    let long = dot(v, v).sqrt();
    if long > 1.0e-12 && long.is_finite() {
        v.map(|n| n / long)
    } else {
        or
    }
}

impl Eye {
    /// One at `at` turned `right` degrees from forward and `up` degrees from
    /// level.
    pub fn looking(at: V3, right: f32, up: f32, width: Width) -> Self {
        let (across, rise) = (right.to_radians(), up.to_radians());
        let forward = [
            across.sin() * rise.cos(),
            rise.sin(),
            across.cos() * rise.cos(),
        ];
        let side = [across.cos(), 0.0, -across.sin()];
        Self {
            at,
            ways: [side, cross(forward, side), forward],
            width,
        }
    }

    /// How far a point one unit ahead may be up and across at the picture's
    /// edges, for one as much wider than high as `shape`: half of what's seen
    /// for a flat one.
    fn reach(&self, shape: f32) -> [f32; 2] {
        let up = match self.width {
            Width::Angle(degrees) => (degrees.clamp(1.0, 170.0).to_radians() / 2.0).tan(),
            Width::Flat(units) => units.max(1.0e-3) / 2.0,
        };
        [up * shape, up]
    }

    fn shape([w, h]: [u32; 2]) -> f32 {
        w.max(1) as f32 / h.max(1) as f32
    }

    /// How far out the right and the top edge of a picture `size` pixels are, one
    /// unit ahead: anywhere, seen flat.
    pub(crate) fn edges(&self, size: [u32; 2]) -> [f32; 2] {
        self.reach(Self::shape(size))
    }

    /// What says how far ahead something of a depth is.
    pub(crate) fn deep(&self) -> Deep {
        match self.width {
            Width::Angle(_) => Deep::Near(NEAR),
            Width::Flat(_) => Deep::Flat(2.0 * FLAT),
        }
    }

    /// What takes a point of the world to the graphics card's own places in a
    /// picture `size` pixels: four columns. Near is 1 and far is 0.
    pub fn to_clip(&self, size: [u32; 2]) -> [[f32; 4]; 4] {
        let [across, up] = self.reach(Self::shape(size));
        let [r, u, f] = self.ways;
        let off = |way: V3| -dot(way, self.at);
        let rows: [[f32; 4]; 4] = match self.width {
            Width::Angle(_) => [
                [r[0] / across, r[1] / across, r[2] / across, off(r) / across],
                [u[0] / up, u[1] / up, u[2] / up, off(u) / up],
                [0.0, 0.0, 0.0, NEAR],
                [f[0], f[1], f[2], off(f)],
            ],
            Width::Flat(_) => {
                let deep = -0.5 / FLAT;
                [
                    [r[0] / across, r[1] / across, r[2] / across, off(r) / across],
                    [u[0] / up, u[1] / up, u[2] / up, off(u) / up],
                    [f[0] * deep, f[1] * deep, f[2] * deep, 0.5 + off(f) * deep],
                    [0.0, 0.0, 0.0, 1.0],
                ]
            }
        };
        [0, 1, 2, 3].map(|c| [0, 1, 2, 3].map(|r| rows[r][c]))
    }

    /// The pixel over `point`, from the top left, and how far ahead it is:
    /// none for one behind.
    pub fn to_pixel(&self, point: V3, size: [u32; 2]) -> Option<([f32; 2], f32)> {
        let [across, up] = self.reach(Self::shape(size));
        let by = along(point, self.at, -1.0);
        let [x, y, ahead] = self.ways.map(|way| dot(way, by));
        let far = match self.width {
            Width::Angle(_) if ahead < NEAR => return None,
            Width::Angle(_) => ahead,
            Width::Flat(_) => 1.0,
        };
        let [w, h] = size.map(|n| n as f32);
        let pixel = [
            (x / (across * far) + 1.0) * 0.5 * w,
            (1.0 - y / (up * far)) * 0.5 * h,
        ];
        Some((pixel, ahead))
    }

    /// The line going into the world under `pixel`: where it starts, and its
    /// way, one unit long.
    pub fn line(&self, pixel: [f32; 2], size: [u32; 2]) -> (V3, V3) {
        let [across, up] = self.reach(Self::shape(size));
        let [w, h] = size.map(|n| n.max(1) as f32);
        let (x, y) = (
            (pixel[0] / w * 2.0 - 1.0) * across,
            (1.0 - pixel[1] / h * 2.0) * up,
        );
        let [r, u, f] = self.ways;
        match self.width {
            Width::Angle(_) => (self.at, unit(along(along(f, r, x), u, y), f)),
            Width::Flat(_) => {
                let from = along(along(self.at, r, x), u, y);
                (along(from, f, -FLAT), f)
            }
        }
    }

    /// How many units one pixel is, `ahead` of the eye.
    pub fn units_a_pixel(&self, ahead: f32, size: [u32; 2]) -> f32 {
        let [_, up] = self.reach(Self::shape(size));
        let far = match self.width {
            Width::Angle(_) => ahead.max(NEAR),
            Width::Flat(_) => 1.0,
        };
        2.0 * up * far / size[1].max(1) as f32
    }
}
