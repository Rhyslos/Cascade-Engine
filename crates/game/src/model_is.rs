//! How a model from a file is in a project, for every one of it: its size, the
//! way it faces, what it stands on, the materials it wears in place of the
//! file's, and how it's solid. Kept beside its file.

use crate::animation_is::AnimationIs;
use crate::limbs3::LimpIs;
use crate::mixes::Mix;
use crate::reaching3::Reaches;
use crate::sways3::SwayIs;
use models::Model;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How small and big a model may be made.
pub const MODEL_SIZES: [f32; 2] = [0.001, 1_000.0];

/// Which of its sides is its front, as its file has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Faces {
    /// Forward, as most are.
    #[default]
    Forward,
    /// The way that's right.
    Right,
    /// Backward.
    Back,
    /// The way that's left.
    Left,
}

/// What of it is at its entity's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StandsOn {
    /// What its file has there.
    #[default]
    AsMade,
    /// The middle of its foot.
    Feet,
    /// Its middle.
    Middle,
}

/// How a model is, for every one of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ModelIs {
    /// How big, times what its file says.
    #[serde(with = "crate::short")]
    pub size: f32,
    /// Which way its front is in its file: turned forward from there.
    pub faces: Faces,
    /// What of it is at its place.
    pub stands: StandsOn,
    /// Into how many solids it's cut, 0 for as it looks and 1 for wrapped: none
    /// for as it looks, or wrapped where it falls.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pieces: Option<u8>,
    /// The material files it wears, by their keys, each in place of the file's
    /// own material of that name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub materials: BTreeMap<String, String>,
    /// How its animations are, by their files' names for them: one that isn't
    /// here is as its file has it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub animations: BTreeMap<String, AnimationIs>,
    /// The other models' files it has animations from too, by their keys.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<String>,
    /// The mixes of them, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub mixes: BTreeMap<String, Mix>,
    /// Which of its bones reach, and whether its feet follow the ground.
    #[serde(skip_serializing_if = "Reaches::is_as_made")]
    pub reaches: Reaches,
    /// How it goes limp.
    #[serde(skip_serializing_if = "LimpIs::is_as_made")]
    pub limp: LimpIs,
    /// The bones of it that sway, by their names.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sways: BTreeMap<String, SwayIs>,
}

impl Default for ModelIs {
    fn default() -> Self {
        Self {
            size: 1.0,
            faces: Faces::Forward,
            stands: StandsOn::AsMade,
            pieces: None,
            materials: BTreeMap::new(),
            animations: BTreeMap::new(),
            others: Vec::new(),
            mixes: BTreeMap::new(),
            reaches: Reaches::default(),
            limp: LimpIs::default(),
            sways: BTreeMap::new(),
        }
    }
}

impl ModelIs {
    /// Every number brought to one it can have, and what's worn that's nothing
    /// left out.
    pub fn tidy(&mut self) {
        self.size = if self.size.is_finite() {
            self.size.clamp(MODEL_SIZES[0], MODEL_SIZES[1])
        } else {
            1.0
        };
        self.pieces = self.pieces.map(|n| n.min(crate::solid3::MOST_PIECES));
        self.materials.retain(|_, key| !key.is_empty());
        self.animations.values_mut().for_each(AnimationIs::tidy);
        self.animations.retain(|_, is| !is.is_as_made());
        self.others.truncate(crate::borrowed::MOST_FILES);
        self.mixes.values_mut().for_each(Mix::tidy);
        self.limp.tidy();
        self.sways.values_mut().for_each(SwayIs::tidy);
    }

    /// The keys of all the files it names.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        let moments = self.animations.values().flat_map(|is| &is.moments);
        let moments = moments.map(|moment| &moment.moment);
        let all = self.materials.values().chain(moments).chain(&self.others);
        all.map(String::as_str).filter(|key| !key.is_empty())
    }

    /// Whether `other`'s triangles stand where its own do.
    pub fn stands_as(&self, other: &Self) -> bool {
        (self.size, self.faces, self.stands) == (other.size, other.faces, other.stands)
    }

    /// Puts `model`'s triangles where they are in the project.
    pub fn put(&self, model: &mut Model) {
        if self.stands_as(&Self::default()) {
            return;
        }
        let turn = |[x, y, z]: [f32; 3]| match self.faces {
            Faces::Forward => [x, y, z],
            Faces::Right => [-z, y, x],
            Faces::Back => [-x, y, -z],
            Faces::Left => [z, y, -x],
        };
        let ends = model.bounds.map(|end| turn(end).map(|v| v * self.size));
        let low = [0, 1, 2].map(|n| ends[0][n].min(ends[1][n]));
        let high = [0, 1, 2].map(|n| ends[0][n].max(ends[1][n]));
        let middle = [0, 1, 2].map(|n| 0.5 * (low[n] + high[n]));
        let by = match self.stands {
            StandsOn::AsMade => [0.0; 3],
            StandsOn::Feet => [middle[0], low[1], middle[2]],
            StandsOn::Middle => middle,
        };
        let less = |v: [f32; 3]| [0, 1, 2].map(|n| v[n] - by[n]);
        for corner in model.parts.iter_mut().flat_map(|p| &mut p.corners) {
            corner.at = less(turn(corner.at).map(|v| v * self.size));
            corner.out = turn(corner.out);
        }
        model.bounds = [less(low), less(high)];
        if let Some(skeleton) = &mut model.skeleton {
            // Where one unit along each of its own ways goes.
            let ways = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(turn);
            let whole = [0, 1, 2].map(|row| {
                let [x, y, z] = ways.map(|way| way[row] * self.size);
                [x, y, z, -by[row]]
            });
            skeleton.root = models::after(&whole, &skeleton.root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use models::{Corner, Part};

    /// A model of one triangle, a unit in front of its place and up to 2 high.
    fn one() -> Model {
        let corner = |at: [f32; 3]| Corner {
            at,
            out: [0.0, 0.0, 1.0],
            on: [0.0; 2],
            colour: [255; 4],
        };
        Model {
            parts: vec![Part {
                corners: vec![
                    corner([0.0, 1.0, 1.0]),
                    corner([1.0, 3.0, 1.0]),
                    corner([2.0, 1.0, 1.0]),
                ],
                triangles: vec![[0, 1, 2]],
                ..Part::default()
            }],
            bounds: [[0.0, 1.0, 1.0], [2.0, 3.0, 1.0]],
            ..Model::default()
        }
    }

    #[test]
    fn its_size_its_front_and_what_it_stands_on_put_it_where_it_is() {
        let put = |is: ModelIs| {
            let mut model = one();
            is.put(&mut model);
            (model.parts[0].corners[1], model.bounds)
        };
        let is = |faces, stands| ModelIs {
            size: 2.0,
            faces,
            stands,
            ..ModelIs::default()
        };
        assert_eq!(put(ModelIs::default()).0.at, [1.0, 3.0, 1.0]);
        let (corner, _) = put(is(Faces::Forward, StandsOn::Feet));
        assert_eq!((corner.at, corner.out), ([0.0, 4.0, 0.0], [0.0, 0.0, 1.0]));
        assert_eq!(
            put(is(Faces::Back, StandsOn::AsMade)).0.at,
            [-2.0, 6.0, -2.0]
        );
        // What its file has to the right comes to the front.
        let (corner, [low, high]) = put(is(Faces::Right, StandsOn::Middle));
        assert_eq!(corner.out, [-1.0, 0.0, 0.0]);
        assert_eq!((low, high), ([0.0, -2.0, -2.0], [0.0, 2.0, 2.0]));
    }

    #[test]
    fn its_skeleton_goes_with_it() {
        let mut model = one();
        model.skeleton = Some(models::Skeleton {
            bones: Vec::new(),
            hooks: Vec::new(),
            root: models::STRAIGHT,
        });
        let kept: Vec<_> = model.parts[0].corners.iter().map(|c| c.at).collect();
        for (faces, stands) in [
            (Faces::Right, StandsOn::Feet),
            (Faces::Back, StandsOn::Middle),
            (Faces::Left, StandsOn::AsMade),
        ] {
            let mut model = model.clone();
            let size = 1.5;
            let is = ModelIs {
                size,
                faces,
                stands,
                ..ModelIs::default()
            };
            is.put(&mut model);
            let root = model.skeleton.unwrap().root;
            for (corner, at) in model.parts[0].corners.iter().zip(&kept) {
                let there = models::put(&root, *at);
                let far = (0..3)
                    .map(|n| (there[n] - corner.at[n]).abs())
                    .fold(0.0, f32::max);
                assert!(far < 1.0e-5, "{faces:?}: {there:?} for {:?}", corner.at);
            }
        }
    }

    #[test]
    fn what_it_cant_be_is_brought_back() {
        let mut is = ModelIs {
            size: f32::NAN,
            pieces: Some(255),
            materials: [("Skin".to_string(), String::new())].into(),
            ..ModelIs::default()
        };
        is.tidy();
        assert_eq!(
            (is.size, is.pieces),
            (1.0, Some(crate::solid3::MOST_PIECES))
        );
        assert!(is.materials.is_empty());
        let text = toml::to_string(&is).unwrap();
        assert_eq!(toml::from_str::<ModelIs>(&text), Ok(is));
    }
}
