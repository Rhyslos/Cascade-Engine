//! A model's skeleton: its bones, how each stands in the one it's on, what
//! hangs on them, and how that's all put for a pose.

use crate::model::V3;

/// Where something's put, as three rows: each the shares of right, up and
/// forward, and what's added.
pub type Rows = [[f32; 4]; 3];

/// What changes nothing.
pub const STRAIGHT: Rows = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];

/// `a` after `b`.
pub fn after(a: &Rows, b: &Rows) -> Rows {
    a.map(|row| {
        [0, 1, 2, 3].map(|n| {
            let last = if n == 3 { row[3] } else { 0.0 };
            row[0] * b[0][n] + row[1] * b[1][n] + row[2] * b[2][n] + last
        })
    })
}

/// Where `rows` puts the place `at`.
pub fn put(rows: &Rows, at: V3) -> V3 {
    rows.map(|[x, y, z, more]| x * at[0] + y * at[1] + z * at[2] + more)
}

/// A turn, as a quaternion: x, y, z and w.
pub type Spin = [f32; 4];

/// How far `a` is like `b`.
fn like(a: Spin, b: Spin) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// `spin` one long, or none.
pub(crate) fn tidy(spin: Spin) -> Spin {
    let long = like(spin, spin).sqrt();
    if long > 1.0e-12 && long.is_finite() {
        spin.map(|v| v / long)
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// `share` of the way from `a` to `b`, the short way round.
pub fn turned(a: Spin, b: Spin, share: f32) -> Spin {
    let alike = like(a, b);
    let b = if alike < 0.0 { b.map(|v| -v) } else { b };
    let alike = alike.abs();
    let (of_a, of_b) = if alike > 0.995 {
        (1.0 - share, share)
    } else {
        let angle = alike.min(1.0).acos();
        let all = angle.sin();
        let of = |part: f32| (part * angle).sin() / all;
        (of(1.0 - share), of(share))
    };
    tidy([0, 1, 2, 3].map(|n| a[n] * of_a + b[n] * of_b))
}

/// How a bone stands in the one it's on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    /// Where.
    pub at: V3,
    /// How it's turned.
    pub turn: Spin,
    /// How big it is, each way.
    pub size: V3,
}

impl Default for Stand {
    fn default() -> Self {
        Self {
            at: [0.0; 3],
            turn: [0.0, 0.0, 0.0, 1.0],
            size: [1.0; 3],
        }
    }
}

impl Stand {
    /// The same as rows.
    pub fn rows(&self) -> Rows {
        let [x, y, z, w] = self.turn;
        let turn = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let [a, b, c] = self.size;
        [0, 1, 2].map(|n| {
            let [x, y, z] = turn[n];
            [x * a, y * b, z * c, self.at[n]]
        })
    }

    /// `share` of the way from it to `other`.
    pub fn towards(&self, other: &Self, share: f32) -> Self {
        let mix = |a: V3, b: V3| [0, 1, 2].map(|n| a[n] + (b[n] - a[n]) * share);
        Self {
            at: mix(self.at, other.at),
            turn: turned(self.turn, other.turn, share),
            size: mix(self.size, other.size),
        }
    }
}

/// One bone.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bone {
    /// Its name in the file.
    pub name: String,
    /// Which one it's on: always one before it.
    pub on: Option<usize>,
    /// How it stands on that with nothing done to it.
    pub stands: Stand,
}

/// Something corners hang on: a bone, or the whole of the model for none, and
/// where a corner is in that's own ways.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hook {
    /// The bone.
    pub bone: Option<usize>,
    /// From where corners are kept to where they are on the bone.
    pub own: Rows,
}

/// A corner as it's kept to hang on bones: where, and the way it faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hung {
    /// Where it's kept.
    pub at: V3,
    /// The way the skin faces there, one unit long.
    pub out: V3,
    /// Up to four of the skeleton's hooks.
    pub hooks: [u16; 4],
    /// How much of each, of 255 in all.
    pub shares: [u8; 4],
}

/// How every bone stands, each on the one it's on.
pub type Pose = Vec<Stand>;

/// A model's skeleton.
#[derive(Debug, Clone, PartialEq)]
pub struct Skeleton {
    /// Its bones, each after the one it's on.
    pub bones: Vec<Bone>,
    /// What its corners hang on.
    pub hooks: Vec<Hook>,
    /// How the whole model is put in the project.
    pub root: Rows,
}

impl Skeleton {
    /// How it stands with nothing done to it.
    pub fn rest(&self) -> Pose {
        self.bones.iter().map(|bone| bone.stands).collect()
    }

    /// Whether all of it is somewhere, as it stands with nothing done to it.
    pub(crate) fn is_fine(&self) -> bool {
        const FAR: f32 = 1.0e12;
        let hooks = self.hooks.iter().map(|hook| hook.own);
        let mut all = self.places(&self.rest()).into_iter().chain(hooks);
        all.all(|rows| rows.iter().flatten().all(|v| v.abs() < FAR))
    }

    /// Where each bone is in the model, in `pose`.
    pub fn places(&self, pose: &[Stand]) -> Vec<Rows> {
        let mut places: Vec<Rows> = Vec::with_capacity(self.bones.len());
        for (n, bone) in self.bones.iter().enumerate() {
            let on = bone.on.and_then(|on| places.get(on));
            let own = pose.get(n).unwrap_or(&bone.stands).rows();
            places.push(after(on.unwrap_or(&self.root), &own));
        }
        places
    }

    /// What puts the corners on each of its hooks where the bones, at `places`,
    /// have them.
    pub fn hung<'a>(&'a self, places: &'a [Rows]) -> impl Iterator<Item = Rows> + 'a {
        self.hooks.iter().map(|hook| {
            let bone = hook.bone.and_then(|n| places.get(n));
            after(bone.unwrap_or(&self.root), &hook.own)
        })
    }
}

/// Shares of a corner as bytes that make 255 together.
pub(crate) fn shares_of(shares: [f32; 4]) -> [u8; 4] {
    let fine = shares.map(|v| if v.is_finite() { v.max(0.0) } else { 0.0 });
    let all: f32 = fine.iter().sum();
    if all <= 1.0e-6 {
        return [255, 0, 0, 0];
    }
    let mut made = fine.map(|v| (v / all * 255.0).round() as i32);
    // What rounding left goes on the biggest.
    let left = 255 - made.iter().sum::<i32>();
    let most = (0..4).fold(0, |m, n| if made[n] > made[m] { n } else { m });
    made[most] += left;
    made.map(|v| v.clamp(0, 255) as u8)
}
