//! Material files (`Brick.cmaterial`, TOML): what a thing's made of, all in one.
//! How it looks (its picture and colour, how rough, how much like metal, its
//! bumps, its glow), how its pictures are laid, how it feels and sounds as it's
//! touched, and how it is inside. Used in 3D, and named for its file.

use crate::materials::{Material, material_problem};
use serde::{Deserialize, Serialize};

/// A material file's extension.
pub const EXTENSION: &str = "cmaterial";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a material file may have.
pub const MAX_BYTES: usize = 1 << 20;
/// The brightest one glows, and the farthest its bumps lean.
pub const MOST_GLOW: f32 = 20.0;
/// The farthest its bumps are leant.
pub const MOST_BUMPS: f32 = 4.0;
/// How big one of its pictures may lie, in metres.
pub const LAID: [f32; 2] = [0.01, 1_000.0];

/// Whether what's behind something shines through it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Through {
    /// It doesn't.
    #[default]
    Solid,
    /// Where its picture's see-through there's nothing: leaves, a fence.
    Holes,
    /// All of it does: glass.
    Clear,
}

/// A material, as its file has it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct MaterialFile {
    /// The format its file has.
    pub format: u32,
    /// How it looks.
    pub look: Look,
    /// How it feels and sounds. Its name's the file's, and isn't kept in it.
    pub touch: Material,
}

/// How a material looks. Its pictures are files, by their keys; empty for none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Look {
    /// Its colour, multiplied with its picture's.
    #[serde(with = "crate::short")]
    pub colour: [f32; 3],
    /// Its picture.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// How rough: 0 a mirror, 1 chalk.
    #[serde(with = "crate::short")]
    pub rough: f32,
    /// How rough from place to place: white as rough as that, black polished.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub rough_picture: String,
    /// How much like metal: 0 or 1, mostly.
    #[serde(with = "crate::short")]
    pub metal: f32,
    /// Where it's metal: white where it is.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub metal_picture: String,
    /// Its bumps: how high each place is, white the highest, or the blue kind
    /// that says which way each leans.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bump_picture: String,
    /// How deep they are: 1 as the picture has them.
    #[serde(with = "crate::short")]
    pub bumps: f32,
    /// Where little light gets: black for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dark_picture: String,
    /// The colour it glows in.
    #[serde(with = "crate::short")]
    pub glow_colour: [f32; 3],
    /// How brightly: 0 not at all.
    #[serde(with = "crate::short")]
    pub glow: f32,
    /// Where it glows.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub glow_picture: String,
    /// Whether what's behind it shines through.
    pub through: Through,
    /// How solid what shines through is: 1 can't be seen through.
    #[serde(with = "crate::short")]
    pub solid: f32,
    /// Seen from behind too: a leaf, a flag.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub both_sides: bool,
    /// How big one of its pictures lies, in metres, on whatever wears it: 0 to
    /// lie as a model's own do.
    #[serde(with = "crate::short")]
    pub size: f32,
    /// Its colour inside, as it breaks: none for its own.
    #[serde(with = "crate::short", skip_serializing_if = "Option::is_none")]
    pub inside: Option<[f32; 3]>,
    /// The material it's made of inside, by its key, in place of a colour: empty for
    /// none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub inside_like: String,
}

impl Default for MaterialFile {
    fn default() -> Self {
        Self {
            format: FORMAT,
            look: Look::default(),
            touch: Material::default(),
        }
    }
}

impl Default for Look {
    fn default() -> Self {
        Self {
            colour: [1.0; 3],
            picture: String::new(),
            rough: 0.9,
            rough_picture: String::new(),
            metal: 0.0,
            metal_picture: String::new(),
            bump_picture: String::new(),
            bumps: 1.0,
            dark_picture: String::new(),
            glow_colour: [1.0; 3],
            glow: 0.0,
            glow_picture: String::new(),
            through: Through::Solid,
            solid: 1.0,
            both_sides: false,
            size: 1.0,
            inside: None,
            inside_like: String::new(),
        }
    }
}

impl Look {
    /// Every picture it has, by its key.
    pub fn pictures(&self) -> impl Iterator<Item = &str> {
        [
            &self.picture,
            &self.rough_picture,
            &self.metal_picture,
            &self.bump_picture,
            &self.dark_picture,
            &self.glow_picture,
        ]
        .into_iter()
        .map(String::as_str)
        .filter(|key| !key.is_empty())
    }

    /// Every number brought to one it can have.
    fn tidy(&mut self) {
        let within = |v: &mut f32, least: f32, most: f32, or: f32| {
            *v = if v.is_finite() {
                v.clamp(least, most)
            } else {
                or
            };
        };
        for v in [&mut self.rough, &mut self.metal, &mut self.solid] {
            within(v, 0.0, 1.0, 1.0);
        }
        within(&mut self.bumps, 0.0, MOST_BUMPS, 1.0);
        within(&mut self.glow, 0.0, MOST_GLOW, 0.0);
        let inside = self.inside.iter_mut().flatten();
        let colours = self.colour.iter_mut().chain(&mut self.glow_colour);
        for v in colours.chain(inside) {
            within(v, 0.0, 1.0, 1.0);
        }
        let least = if self.size == 0.0 { 0.0 } else { LAID[0] };
        within(&mut self.size, least, LAID[1], 1.0);
    }
}

/// Whether `material` is the key of a material's file, not a name.
pub fn is_key(material: &str) -> bool {
    material.len() == 16 && material.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Reads a material's file: in words why not, if it can't be.
pub fn read(text: &str) -> Result<MaterialFile, String> {
    if text.len() > MAX_BYTES {
        return Err("it's too big to be a material's file".into());
    }
    let mut file: MaterialFile =
        toml::from_str(text).map_err(|why| format!("it can't be read: {}", why.message()))?;
    if file.format > FORMAT {
        return Err("it was made by a newer Cascade Engine: update to open it".into());
    }
    file.look.tidy();
    file.touch.name.clear();
    if material_problem(&file.touch).is_some() {
        return Err("the numbers of how it feels aren't ones it can have".into());
    }
    Ok(file)
}

/// A material as its file has it.
pub fn write(file: &MaterialFile) -> String {
    let mut file = file.clone();
    file.touch.name.clear();
    // Numbers and words always become text.
    toml::to_string(&file).unwrap_or_default()
}

/// The materials every 3D project can start from, each with its name.
pub fn ready_made() -> Vec<(&'static str, MaterialFile)> {
    let touch = Material::ready_made();
    let made = |name: &'static str, look: Look| {
        let of = |touch: &&Material| touch.name == name;
        let touch = touch.iter().find(of).cloned().unwrap_or_default();
        let file = MaterialFile {
            look,
            touch,
            ..MaterialFile::default()
        };
        (name, file)
    };
    let plain = |colour: [f32; 3], rough: f32, metal: f32| Look {
        colour,
        rough,
        metal,
        ..Look::default()
    };
    vec![
        made(
            "Ice",
            Look {
                through: Through::Clear,
                solid: 0.8,
                ..plain([0.72, 0.87, 0.94], 0.08, 0.0)
            },
        ),
        made("Metal", plain([0.62, 0.64, 0.67], 0.32, 1.0)),
        made("Rubber", plain([0.13, 0.13, 0.14], 0.85, 0.0)),
        made("Stone", plain([0.52, 0.51, 0.49], 0.92, 0.0)),
        made("Wood", plain([0.58, 0.41, 0.25], 0.7, 0.0)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_materials_file_is_read_back_as_it_was_written() {
        let mut all: Vec<MaterialFile> = ready_made().into_iter().map(|(_, f)| f).collect();
        all.push(MaterialFile {
            look: Look {
                picture: "0011223344556677".into(),
                bump_picture: "8899aabbccddeeff".into(),
                size: 0.0,
                inside: Some([0.5, 0.25, 0.0]),
                inside_like: "0123456789abcdef".into(),
                ..Look::default()
            },
            ..MaterialFile::default()
        });
        for mut file in all {
            let text = write(&file);
            assert!(
                !text.contains("name"),
                "it's called what its file is: {text}"
            );
            file.touch.name.clear();
            assert_eq!(read(&text), Ok(file));
        }
        assert_eq!(read(""), Ok(MaterialFile::default()));
    }

    #[test]
    fn numbers_it_cant_have_are_brought_back_and_newer_files_refused() {
        let file = read("[look]\nrough = 7.0\nglow = -3.0\nsize = -2.0\nbumps = nan\n").unwrap();
        assert_eq!((file.look.rough, file.look.glow), (1.0, 0.0));
        assert_eq!((file.look.size, file.look.bumps), (LAID[0], 1.0));
        assert!(read("format = 99").unwrap_err().contains("newer"));
        assert!(read("[touch]\ngrip = -1.0\n").is_err());
        assert!(read("wood").is_err());
    }
}
