//! Blocks in a 3D level: shapes drawn out, cut and pulled about, each face made of a
//! material of its own if it's to be. The changing itself is the `blocks` crate's.

use crate::in3d::{Is3, Shape3, Triangles, V3, along, cross, dot};
use blocks::{Block, Face, Laid, Trouble};
use physics3d::maths::V3 as Way;
use serde::{Deserialize, Serialize};

/// How many materials one may have besides its own.
pub const MOST_WORN: usize = 64;

/// A face of a block, as a level has it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Face3 {
    /// The corners round it, and round each hole in it.
    round: Vec<Vec<u32>>,
    /// Which of the block's materials: 0 for the shape's own.
    #[serde(skip_serializing_if = "is_own")]
    wears: u16,
    /// How its picture lies: how many times as big, how far turned in degrees, and
    /// how far moved in metres.
    #[serde(with = "crate::short", skip_serializing_if = "is_whole")]
    big: f32,
    #[serde(with = "crate::short", skip_serializing_if = "is_none")]
    turned: f32,
    #[serde(with = "crate::short", skip_serializing_if = "is_still")]
    moved: [f32; 2],
    /// Lit as one with those beside it that bend too.
    #[serde(skip_serializing_if = "is_flat")]
    bends: bool,
}

impl Default for Face3 {
    fn default() -> Self {
        Self {
            round: Vec::new(),
            wears: 0,
            big: 1.0,
            turned: 0.0,
            moved: [0.0; 2],
            bends: false,
        }
    }
}

fn is_flat(bends: &bool) -> bool {
    !*bends
}

fn is_own(wears: &u16) -> bool {
    *wears == 0
}

fn is_whole(big: &f32) -> bool {
    *big == 1.0
}

fn is_none(turned: &f32) -> bool {
    *turned == 0.0
}

fn is_there(from: &V3) -> bool {
    *from == [0.0; 3]
}

fn is_still(moved: &[f32; 2]) -> bool {
    *moved == [0.0; 2]
}

/// A block's own corners and faces, as shares of how wide, high and deep the shape is:
/// from -0.5 to 0.5 across and forward, and from 0 to 1 up.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Block3 {
    #[serde(with = "crate::short")]
    corners: Vec<V3>,
    #[serde(rename = "face")]
    faces: Vec<Face3>,
    /// The materials its faces wear besides the shape's own, by their files' keys.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub worn: Vec<String>,
    /// Where the pictures on its faces are measured from, in metres from its place.
    #[serde(with = "crate::short", skip_serializing_if = "is_there")]
    from: V3,
}

/// Those of a block's triangles that wear the same.
#[derive(Debug, Clone, PartialEq)]
pub struct Part3 {
    /// Which of its materials: 0 for the shape's own.
    pub wears: u16,
    /// Where each corner is, which way it faces, and where on the picture it is, in
    /// metres right and up.
    pub corners: Vec<(V3, V3, [f32; 2])>,
    /// The corners each goes round.
    pub each: Vec<[u32; 3]>,
}

/// `block`, whose corners are where they are in metres, as a shape has it: how big it
/// is, and how far its new place is from where that was.
fn kept(block: &Block, worn: Vec<String>) -> (Block3, V3, V3) {
    let [low, high] = block.takes_up();
    let size = [0, 1, 2].map(|n| (high[n] - low[n]).max(f64::from(crate::in3d::SIZES[0])));
    let foot = [0.5 * (low[0] + high[0]), low[1], 0.5 * (low[2] + high[2])];
    let share = |at: &blocks::V3| [0, 1, 2].map(|n| ((at[n] - foot[n]) / size[n]) as f32);
    let face = |face: &Face| Face3 {
        round: face.rings.clone(),
        wears: face.wears,
        big: face.laid.size,
        turned: face.laid.turn,
        moved: face.laid.moved,
        bends: face.bends,
    };
    let made = Block3 {
        corners: block.corners.iter().map(share).collect(),
        faces: block.faces.iter().map(face).collect(),
        worn,
        from: [0, 1, 2].map(|n| (block.from[n] - foot[n]) as f32 + 0.0),
    };
    (made, size.map(|v| v as f32), foot.map(|v| v as f32))
}

impl Shape3 {
    /// It as a block, its corners where they are in metres from its place: none for a
    /// round one that isn't a pillar.
    pub fn block(&self) -> Option<Block> {
        let size = self.size.map(f64::from);
        Some(match (self.is, &self.block) {
            (Is3::Block, Some(own)) => {
                let corner = |at: &V3| [0, 1, 2].map(|n| f64::from(at[n]) * size[n]);
                let face = |face: &Face3| Face {
                    rings: face.round.clone(),
                    wears: face.wears,
                    laid: Laid {
                        size: face.big,
                        turn: face.turned,
                        moved: face.moved,
                    },
                    bends: face.bends,
                };
                Block {
                    corners: own.corners.iter().map(corner).collect(),
                    faces: own.faces.iter().map(face).collect(),
                    from: own.from.map(f64::from),
                }
            }
            (Is3::Box | Is3::Block, _) => Block::a_box(size),
            (Is3::Ramp, _) => Block::ramp(size),
            (Is3::Stairs, _) => Block::stairs(size, size[1] / f64::from(crate::in3d::STEPS)),
            (Is3::Cylinder, _) => Block::round(size, 32),
            (Is3::Ball | Is3::Pill | Is3::Drawn, _) => return None,
        })
    }

    /// Makes it `block`, whose corners are where they are in metres from its place: how
    /// far its place goes for that, or why it can't be. It's what it was if it can't.
    pub fn be_block(&mut self, block: &Block) -> Result<V3, Trouble> {
        block.check()?;
        let worn = self.block.as_ref().map(|own| own.worn.clone());
        let (made, size, by) = kept(block, worn.unwrap_or_default());
        self.is = Is3::Block;
        self.size = size;
        self.rounded = 0.0;
        self.points.clear();
        self.block = Some(Box::new(made.without_unworn()));
        Ok(by)
    }

    /// Has all of it wear the material `key`, its faces that had their own as well.
    pub fn wear_all(&mut self, key: &str) {
        self.wear(key);
        if let Some(own) = &mut self.block {
            own.faces.iter_mut().for_each(|face| face.wears = 0);
            own.worn.clear();
        }
    }

    /// The key of the material `wears` stands for on a block's faces: empty for none.
    pub fn worn(&self, wears: u16) -> &str {
        let own = self.block.as_ref().filter(|_| wears > 0);
        let key = own.map(|own| own.worn.get(usize::from(wears) - 1));
        key.map_or(self.material.as_str(), |key| key.map_or("", String::as_str))
    }

    /// Which number stands for the material `key` on its faces, one more if none does.
    pub fn number_of(&mut self, key: &str) -> Option<u16> {
        if key == self.material {
            return Some(0);
        }
        let own = self.block.as_mut()?;
        let at = own.worn.iter().position(|had| had == key).or_else(|| {
            (own.worn.len() < MOST_WORN).then(|| {
                own.worn.push(key.to_string());
                own.worn.len() - 1
            })
        });
        at.map(|n| n as u16 + 1)
    }
}

/// A block's triangles, those that wear the same together, as big as it is.
pub fn parts(block: &Block) -> Vec<Part3> {
    let mut all: Vec<Part3> = Vec::new();
    // Which part, and which corner of it, each corner of each face became.
    let mut had: std::collections::BTreeMap<[u32; 3], u32> = std::collections::BTreeMap::new();
    let lighting = block.lighting();
    for (own, piece) in (1..).zip(block.pieces()) {
        let face = &block.faces[piece.face as usize];
        let n = all.iter().position(|part| part.wears == face.wears);
        let n = n.unwrap_or_else(|| {
            all.push(Part3 {
                wears: face.wears,
                corners: Vec::new(),
                each: Vec::new(),
            });
            all.len() - 1
        });
        let part = &mut all[n];
        let flat = block.out(piece.face as usize).map(|v| v as f32);
        let [a, b, c] = piece
            .corners
            .map(|n| block.corners[n as usize].map(|v| v as f32));
        let bent = cross(along(b, a, -1.0), along(c, a, -1.0));
        let long = dot(bent, bent).sqrt();
        // One pulled out of flat is lit as the flat pieces it's of.
        let is_bent = long > 0.0 && dot(bent, flat) < 0.9999 * long;
        let (out, own) = if is_bent {
            (bent.map(|v| v / long), own)
        } else {
            (flat, 0)
        };
        let three = piece.corners.map(|corner| {
            *had.entry([piece.face, corner, own]).or_insert_with(|| {
                let at = block.corners[corner as usize];
                let on = block.lies(piece.face as usize, at);
                let out = if is_bent {
                    out
                } else {
                    let lit = block.lit(&lighting, piece.face as usize, corner);
                    lit.map(|v| v as f32)
                };
                part.corners.push((at.map(|v| v as f32), out, on));
                part.corners.len() as u32 - 1
            })
        });
        part.each.push(three);
    }
    all
}

impl Block3 {
    /// It without the materials no face of it wears any more.
    fn without_unworn(mut self) -> Self {
        let mut left = Vec::new();
        for face in self.faces.iter_mut().filter(|face| face.wears > 0) {
            let key = self.worn.get(usize::from(face.wears) - 1);
            let key = key.cloned().unwrap_or_default();
            let at = left.iter().position(|had| *had == key);
            let at = at.unwrap_or_else(|| {
                left.push(key);
                left.len() - 1
            });
            face.wears = at as u16 + 1;
        }
        self.worn = left;
        self
    }

    /// Its triangles, as shares of its size.
    pub(crate) fn triangles(&self) -> Triangles {
        let unit = Shape3 {
            is: Is3::Block,
            size: [1.0; 3],
            block: Some(Box::new(self.clone())),
            ..Shape3::default()
        };
        let mut made = Triangles::default();
        for part in parts(&unit.block().unwrap_or_default()) {
            let from = made.corners.len() as u32;
            made.corners
                .extend(part.corners.iter().map(|(at, out, _)| (*at, *out)));
            made.each
                .extend(part.each.iter().map(|three| three.map(|n| n + from)));
        }
        made
    }

    /// Why it can't be, if it can't.
    pub(crate) fn problem(&self, size: V3) -> Option<String> {
        if self.worn.len() > MOST_WORN || self.worn.iter().any(|key| key.chars().count() > 200) {
            return Some("its block has too many materials".into());
        }
        let is_laid = |face: &Face3| {
            let numbers = [face.big, face.turned, face.moved[0], face.moved[1]];
            face.big > 0.0 && numbers.iter().all(|v| v.is_finite() && v.abs() < 1.0e6)
        };
        let is_worn = |face: &Face3| usize::from(face.wears) <= self.worn.len();
        if !self.faces.iter().all(|face| is_laid(face) && is_worn(face)) {
            return Some("a face of its block isn't one it can have".into());
        }
        if self
            .corners
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > 1.001)
        {
            return Some("its block's corners are within its size".into());
        }
        let shape = Shape3 {
            is: Is3::Block,
            size,
            block: Some(Box::new(self.clone())),
            ..Shape3::default()
        };
        let trouble = shape.block()?.check().err()?;
        Some(trouble.words().to_string())
    }
}

/// The corners of each solid `shape`, a block, is made of, `by` times its size.
pub(crate) fn solids(shape: &Shape3, by: f32) -> Vec<Vec<Way>> {
    let solids = shape
        .block()
        .map(|block| block.solids())
        .unwrap_or_default();
    let one = |corners: Vec<blocks::V3>| {
        corners
            .iter()
            .map(|at| Way::of(at.map(|v| v as f32 * by)))
            .collect()
    };
    solids.into_iter().map(one).collect()
}

#[cfg(test)]
#[path = "blocks3_tests.rs"]
mod tests;
