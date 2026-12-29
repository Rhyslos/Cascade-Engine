//! A model as it's read: its triangles by material, those materials and their
//! pictures, and what was left out.

use crate::animation::Animation;
use crate::skeleton::{Hung, Skeleton};

/// Three numbers: a place or a way.
pub(crate) type V3 = [f32; 3];

/// The most a model may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The bytes of its file and all it needs together.
    pub file_bytes: u64,
    /// Its corners, each time it shows a piece counted.
    pub corners: usize,
    /// Its triangles, counted so too.
    pub triangles: usize,
    /// Its materials.
    pub materials: usize,
    /// A picture's side: bigger ones are made smaller.
    pub picture_side: u32,
    /// The bytes of its pictures as they're drawn.
    pub picture_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            file_bytes: 512 << 20,
            corners: 4_000_000,
            triangles: 4_000_000,
            materials: 1_000,
            picture_side: 4_096,
            picture_bytes: 512 << 20,
        }
    }
}

/// Why a model can't be read, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble(pub String);

impl Trouble {
    pub(crate) fn new(words: impl Into<String>) -> Self {
        Self(words.into())
    }

    pub(crate) fn too_big(bytes: u64, limits: &Limits) -> Self {
        Self(format!(
            "It's {} MB, and a model may be {} MB at most.",
            bytes >> 20,
            limits.file_bytes >> 20
        ))
    }

    pub(crate) fn too_many(limits: &Limits) -> Self {
        Self(format!(
            "It has too many triangles: up to {} million fit.",
            limits.triangles / 1_000_000
        ))
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Trouble {}

/// A corner of a triangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// Where it is.
    pub at: V3,
    /// The way the skin faces there, one unit long.
    pub out: V3,
    /// Where on the picture it's from: across and down, 1 its whole size.
    pub on: [f32; 2],
    /// Its own colour, multiplied with its material's.
    pub colour: [u8; 4],
}

/// How the skin looks.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// Its name in the file.
    pub name: String,
    /// Its colour as it's written, and how solid it is: 1 is solid.
    pub colour: [f32; 4],
    /// Its picture, of the model's.
    pub picture: Option<usize>,
    /// The light it gives off by itself, as a colour is written, and how
    /// bright.
    pub glow: V3,
    /// The picture of where it glows.
    pub glow_picture: Option<usize>,
    /// How rough: 0 a mirror, 1 chalk.
    pub rough: f32,
    /// How much like metal: 0 or 1, mostly.
    pub metal: f32,
    /// The picture of both, multiplied with them: green says how rough, blue
    /// how much like metal.
    pub feel_picture: Option<usize>,
    /// Red in that picture says how much light gets there.
    pub has_dark: bool,
    /// The picture of its bumps: which way each place leans, right, up and out.
    pub bump_picture: Option<usize>,
    /// How far they lean: 1 as the picture has them.
    pub bumps: f32,
    /// Where it's less solid than this it's cut away: leaves, fences.
    pub cut: Option<f32>,
    /// What's behind it shines through: glass.
    pub is_clear: bool,
    /// Seen from behind too.
    pub both_sides: bool,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: String::new(),
            colour: [0.8, 0.8, 0.8, 1.0],
            picture: None,
            glow: [0.0; 3],
            glow_picture: None,
            rough: 0.9,
            metal: 0.0,
            feel_picture: None,
            has_dark: false,
            bump_picture: None,
            bumps: 1.0,
            cut: None,
            is_clear: false,
            both_sides: false,
        }
    }
}

/// A picture of a model's.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Across and down, in pixels.
    pub size: [u32; 2],
    /// Red, green, blue and how solid, a byte each, from the top left.
    pub pixels: Vec<u8>,
    /// Shown in sharp pixels, not smoothed.
    pub is_sharp: bool,
    /// Shown over and over past its edges, across and down.
    pub repeats: [bool; 2],
}

/// The triangles of a model that share a material.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Part {
    /// Which of the model's materials.
    pub material: usize,
    /// Their corners.
    pub corners: Vec<Corner>,
    /// The three corners of each.
    pub triangles: Vec<[u32; 3]>,
    /// For a model with a skeleton: each corner as it hangs on that.
    pub hung: Vec<Hung>,
}

/// One of the pieces its file has it in, by name: some of a part's triangles.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Piece {
    /// Its name in the file: empty if it has none.
    pub name: String,
    /// Which of the model's parts its triangles are in.
    pub part: usize,
    /// Which of that's triangles: from the first up to, not with, the second.
    pub triangles: [u32; 2],
}

/// The most pieces kept apart: those after them have no name.
pub(crate) const MOST_PIECES: usize = 4_096;

/// A model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    /// Its triangles by material.
    pub parts: Vec<Part>,
    /// The pieces its file has it in.
    pub pieces: Vec<Piece>,
    /// Its bones, if it has any.
    pub skeleton: Option<Skeleton>,
    /// Its animations.
    pub animations: Vec<Animation>,
    /// Its materials: at least one.
    pub materials: Vec<Material>,
    /// Its pictures.
    pub pictures: Vec<Picture>,
    /// Its least and its greatest corner.
    pub bounds: [V3; 2],
    /// The files it needs that aren't there or can't be read, in words.
    pub missing: Vec<String>,
    /// What it has that isn't shown, in words.
    pub left_out: Vec<String>,
}

impl Model {
    /// How many triangles it has.
    pub fn triangles(&self) -> usize {
        self.parts.iter().map(|p| p.triangles.len()).sum()
    }

    /// Notes that `part`'s triangles from `first` on are of the piece `name`.
    pub(crate) fn piece(&mut self, name: &str, part: usize, first: usize) {
        let last = self.parts.get(part).map_or(0, |p| p.triangles.len());
        let triangles = [first, last].map(|n| n as u32);
        let before = self.pieces.iter_mut().rev().find(|p| p.part == part);
        if let Some(before) = before
            && before.triangles[1] == triangles[0]
            && before.name == name
        {
            before.triangles[1] = triangles[1];
        } else if self.pieces.len() < MOST_PIECES {
            let name = name.to_string();
            self.pieces.push(Piece {
                name,
                part,
                triangles,
            });
        }
    }

    /// Looked over once it's read: empty parts left out, its bounds measured.
    pub(crate) fn finished(mut self) -> Result<Self, Trouble> {
        // Where each part comes once the empty ones are gone.
        let mut left = 0;
        let places: Vec<usize> = (self.parts.iter())
            .map(|p| {
                left += usize::from(!p.triangles.is_empty());
                left.saturating_sub(1)
            })
            .collect();
        self.parts.retain(|p| !p.triangles.is_empty());
        self.pieces.retain(|p| p.triangles[0] < p.triangles[1]);
        for piece in &mut self.pieces {
            piece.part = places.get(piece.part).copied().unwrap_or(0);
        }
        if self.materials.is_empty() {
            self.materials.push(Material::default());
        }
        let hangs = |p: &Part| {
            let is_fine = |h: &Hung| h.at.iter().chain(&h.out).all(|v| v.is_finite());
            p.hung.len() == p.corners.len() && p.hung.iter().all(is_fine)
        };
        if !self.parts.iter().all(hangs) || self.skeleton.as_ref().is_some_and(|s| !s.is_fine()) {
            self.skeleton = None;
        }
        if self.skeleton.is_none() {
            self.animations.clear();
            self.parts.iter_mut().for_each(|p| p.hung.clear());
        }
        let mut bounds: Option<[V3; 2]> = None;
        for corner in self.parts.iter().flat_map(|p| &p.corners) {
            if !corner.at.iter().all(|v| v.is_finite() && v.abs() < 1.0e7) {
                return Err(Trouble::new(
                    "It's damaged: one of its corners is farther off than anything can be.",
                ));
            }
            let [low, high] = bounds.get_or_insert([corner.at; 2]);
            for n in 0..3 {
                low[n] = low[n].min(corner.at[n]);
                high[n] = high[n].max(corner.at[n]);
            }
        }
        self.bounds = bounds.ok_or_else(|| Trouble::new("There's no shape in it to show."))?;
        self.left_out.sort();
        self.left_out.dedup();
        Ok(self)
    }
}

/// How far `a` goes along `b`.
pub(crate) fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `a` less `b`.
pub(crate) fn less(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The way at right angles to both.
pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `v` one unit long, or up.
pub(crate) fn unit(v: V3) -> V3 {
    let long = dot(v, v).sqrt();
    if long > 1.0e-20 && long.is_finite() {
        v.map(|n| n / long)
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Light as a colour's written.
pub(crate) fn written(light: f32) -> f32 {
    let light = if light.is_finite() {
        light.max(0.0)
    } else {
        0.0
    };
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}
