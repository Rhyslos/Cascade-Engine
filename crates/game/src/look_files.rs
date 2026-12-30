//! Look files (`LitWindows.clook`, TOML): how a 3D level's picture is finished, all
//! in one. Whether its brightness settles as eyes do, what glows, and its colours.
//! Levels share them, and code goes from one to another.

use crate::world::World;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A look file's extension.
pub const EXTENSION: &str = "clook";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a look file may have.
pub const MAX_BYTES: usize = 1 << 16;
/// The most it glows.
pub const MOST_GLOW: f32 = 3.0;
/// How grey and how colourful, and how soft and how strong its colours may be.
pub const COLOURS: [f32; 2] = [0.0, 2.0];
/// The longest going from one look to another takes, in seconds.
pub const LONGEST: f32 = 600.0;

/// A look, as its file has it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LookFile {
    /// The format its file has.
    pub format: u32,
    /// Its brightness settles, as eyes get used to light and dark. Otherwise it stays.
    pub settles: bool,
    /// How much what's bright glows: 0 not at all.
    #[serde(with = "crate::short")]
    pub glow: f32,
    /// How warm: -1 cold, 1 warm.
    #[serde(with = "crate::short")]
    pub warmth: f32,
    /// How colourful: 0 grey, 1 as it is.
    #[serde(with = "crate::short")]
    pub colourful: f32,
    /// How far apart dark and bright are: 1 as they are.
    #[serde(with = "crate::short")]
    pub contrast: f32,
    /// The colour its dark parts lean to: grey for none.
    #[serde(with = "crate::short")]
    pub dark: [f32; 3],
    /// The colour its bright parts lean to: grey for none.
    #[serde(with = "crate::short")]
    pub bright: [f32; 3],
    /// How much darker its edges are, from 0 to 1.
    #[serde(with = "crate::short")]
    pub edges: f32,
}

impl Default for LookFile {
    /// One that changes nothing.
    fn default() -> Self {
        Self {
            format: FORMAT,
            settles: false,
            glow: 0.0,
            warmth: 0.0,
            colourful: 1.0,
            contrast: 1.0,
            dark: [0.5; 3],
            bright: [0.5; 3],
            edges: 0.0,
        }
    }
}

impl LookFile {
    /// Every number within what it may be.
    fn tidy(&mut self) {
        let usual = Self::default();
        let within = |value: &mut f32, [least, most]: [f32; 2], usual: f32| {
            *value = if value.is_finite() {
                value.clamp(least, most)
            } else {
                usual
            };
        };
        within(&mut self.glow, [0.0, MOST_GLOW], usual.glow);
        within(&mut self.warmth, [-1.0, 1.0], usual.warmth);
        within(&mut self.colourful, COLOURS, usual.colourful);
        within(&mut self.contrast, COLOURS, usual.contrast);
        within(&mut self.edges, [0.0, 1.0], usual.edges);
        for part in self.dark.iter_mut().chain(&mut self.bright) {
            within(part, [0.0, 1.0], 0.5);
        }
    }

    /// `share` of the way from this one to `to`.
    fn towards(&self, to: &Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        let mixed = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|n| mix(a[n], b[n]));
        Self {
            format: FORMAT,
            settles: to.settles,
            glow: mix(self.glow, to.glow),
            warmth: mix(self.warmth, to.warmth),
            colourful: mix(self.colourful, to.colourful),
            contrast: mix(self.contrast, to.contrast),
            dark: mixed(self.dark, to.dark),
            bright: mixed(self.bright, to.bright),
            edges: mix(self.edges, to.edges),
        }
    }
}

/// Reads a look's file: in words why not, if it can't be.
pub fn read(text: &str) -> Result<LookFile, String> {
    if text.len() > MAX_BYTES {
        return Err("it's too big to be a look's file".into());
    }
    let mut look: LookFile =
        toml::from_str(text).map_err(|why| format!("it can't be read: {}", why.message()))?;
    if look.format > FORMAT {
        return Err("it was made by a newer Cascade Engine: update to open it".into());
    }
    look.tidy();
    Ok(look)
}

/// A look as its file has it.
pub fn write(look: &LookFile) -> String {
    // Numbers always become text.
    toml::to_string(look).unwrap_or_default()
}

/// The looks there are to start from, each with its name.
pub fn ready_made() -> Vec<(&'static str, LookFile)> {
    let usual = LookFile {
        settles: true,
        glow: 0.35,
        contrast: 1.04,
        ..LookFile::default()
    };
    vec![
        ("Clear", usual),
        (
            "WarmEvening",
            LookFile {
                glow: 0.6,
                warmth: 0.35,
                colourful: 1.05,
                contrast: 1.06,
                dark: [0.42, 0.38, 0.5],
                bright: [1.0, 0.92, 0.78],
                edges: 0.2,
                ..usual
            },
        ),
        (
            "LitWindows",
            LookFile {
                glow: 1.15,
                warmth: -0.12,
                colourful: 1.1,
                contrast: 1.08,
                dark: [0.36, 0.38, 0.52],
                bright: [1.0, 0.9, 0.75],
                edges: 0.3,
                ..usual
            },
        ),
        (
            "ColdMorning",
            LookFile {
                glow: 0.5,
                warmth: -0.35,
                colourful: 0.88,
                contrast: 0.97,
                dark: [0.42, 0.48, 0.56],
                bright: [0.92, 0.97, 1.0],
                edges: 0.12,
                ..usual
            },
        ),
        (
            "Underground",
            LookFile {
                glow: 0.9,
                colourful: 0.9,
                contrast: 1.15,
                dark: [0.4, 0.5, 0.5],
                bright: [1.0, 0.94, 0.84],
                edges: 0.5,
                ..usual
            },
        ),
        (
            "Memory",
            LookFile {
                settles: false,
                glow: 0.8,
                warmth: 0.5,
                colourful: 0.3,
                contrast: 0.92,
                dark: [0.52, 0.46, 0.42],
                bright: [1.0, 0.94, 0.82],
                edges: 0.6,
                ..usual
            },
        ),
    ]
}

/// A level's look.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelLook {
    /// Its file's key.
    pub key: String,
    /// As it was changed here, if it was since its file was kept.
    pub changed: Option<LookFile>,
}

/// One of a project's look files.
#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    /// What code calls it.
    pub name: String,
    /// Its file's key.
    pub key: String,
    /// What's in it.
    pub look: LookFile,
}

/// All of a project's looks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Looks(Arc<Vec<Named>>);

impl Looks {
    /// These.
    pub fn new(all: Vec<Named>) -> Self {
        Self(Arc::new(all))
    }

    /// Each of them.
    pub fn iter(&self) -> impl Iterator<Item = &Named> {
        self.0.iter()
    }

    /// The one with the key `key`.
    pub fn keyed(&self, key: &str) -> Option<&Named> {
        self.iter().find(|one| one.key == key)
    }

    fn called(&self, name: &str) -> Option<&Named> {
        self.iter().find(|one| one.name == name)
    }
}

/// The look game code gave the picture, on its way there.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Going {
    from: LookFile,
    /// The look's name: none for no look.
    to: Option<String>,
    /// When it set off, on the clock wind and waves go by, and how long it takes.
    at: f64,
    lasts: f32,
}

impl World {
    /// The project's looks, as they are now.
    pub fn set_looks(&mut self, looks: &Looks) {
        if self.looks != *looks {
            self.looks = looks.clone();
        }
    }

    /// Whether the project has any.
    pub fn has_looks(&self) -> bool {
        self.looks.iter().next().is_some()
    }

    /// How the level's own look is, if it has one that's there.
    pub fn level_look(&self) -> Option<LookFile> {
        let own = self.look.as_ref()?;
        let kept = || self.looks.keyed(&own.key).map(|one| one.look);
        own.changed.or_else(kept)
    }

    /// What the look the picture has, or is on its way to, is called.
    pub fn look_name(&self) -> Option<&str> {
        if let Some(going) = &self.look_going {
            return going.to.as_deref();
        }
        let key = &self.look.as_ref()?.key;
        Some(&self.looks.keyed(key)?.name)
    }

    /// How the picture's finished now: none for as it's drawn.
    pub fn look_now(&self) -> Option<LookFile> {
        let Some(going) = &self.look_going else {
            return self.level_look();
        };
        let to = going.to.as_ref().and_then(|name| self.look_called(name));
        let passed = (self.area_time - going.at).max(0.0) as f32;
        if passed >= going.lasts {
            return to;
        }
        let share = passed / going.lasts;
        let share = share * share * (3.0 - 2.0 * share);
        Some(going.from.towards(&to.unwrap_or_default(), share))
    }

    fn look_called(&self, name: &str) -> Option<LookFile> {
        let found = self.looks.called(name)?;
        let own = self.look.as_ref().filter(|own| own.key == found.key);
        Some(own.and_then(|own| own.changed).unwrap_or(found.look))
    }

    /// Gives the picture the look called `name`, or none, over `seconds`.
    pub fn set_look(&mut self, name: Option<String>, seconds: f32) {
        let from = self.look_now().unwrap_or_default();
        self.look_going = Some(Going {
            from,
            to: name,
            at: self.area_time,
            lasts: seconds.clamp(0.0, LONGEST),
        });
    }

    /// The look game code gave the picture, for a saved game: empty for none.
    pub(crate) fn look_by_code(&self) -> Option<String> {
        let going = self.look_going.as_ref()?;
        Some(going.to.clone().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looks() -> Looks {
        let named = |(name, look): (&str, LookFile)| Named {
            name: name.into(),
            key: format!("key of {name}"),
            look,
        };
        Looks::new(ready_made().into_iter().map(named).collect())
    }

    #[test]
    fn a_look_is_read_as_it_was_written_and_odd_numbers_are_put_right() {
        for (name, look) in ready_made() {
            assert_eq!(read(&write(&look)), Ok(look), "{name}");
        }
        assert_eq!(read(""), Ok(LookFile::default()));
        let odd = read("glow = 900\nwarmth = nan\nedges = -4\ndark = [2, 0, 0.5]").unwrap();
        assert_eq!((odd.glow, odd.warmth, odd.edges), (MOST_GLOW, 0.0, 0.0));
        assert_eq!(odd.dark, [1.0, 0.0, 0.5]);
        assert!(read("format = 99").unwrap_err().contains("newer"));
        assert!(read("glows = 1").is_err());
        assert!(read(&" ".repeat(MAX_BYTES + 1)).is_err());
    }

    #[test]
    fn a_level_has_its_own_look_till_code_goes_to_another() {
        let mut world = World::default();
        assert_eq!((world.look_now(), world.look_name()), (None, None));
        world.set_looks(&looks());
        world.look = Some(LevelLook {
            key: "key of Clear".into(),
            changed: None,
        });
        assert_eq!(world.look_name(), Some("Clear"));
        assert_eq!(world.look_now().unwrap().glow, 0.35);

        world.set_look(Some("LitWindows".into()), 2.0);
        assert_eq!(world.look_name(), Some("LitWindows"));
        assert_eq!(world.look_now().unwrap().glow, 0.35);
        world.area_time += 1.0;
        let half = world.look_now().unwrap();
        assert!((half.glow - 0.75).abs() < 1.0e-5, "{half:?}");
        world.area_time += 1.0;
        assert_eq!(world.look_now().unwrap().glow, 1.15);

        // To none and back at once.
        world.set_look(None, 1.0);
        world.area_time += 0.5;
        assert!((world.look_now().unwrap().glow - 0.575).abs() < 1.0e-5);
        world.area_time += 0.5;
        assert_eq!(world.look_now(), None);
        world.set_look(Some("Clear".into()), 0.0);
        assert_eq!(world.look_now().unwrap().glow, 0.35);
    }

    #[test]
    fn what_was_changed_on_the_level_is_what_shows() {
        let mut world = World::default();
        world.set_looks(&looks());
        let changed = LookFile {
            glow: 2.0,
            ..LookFile::default()
        };
        world.look = Some(LevelLook {
            key: "key of Clear".into(),
            changed: Some(changed),
        });
        assert_eq!(world.look_now(), Some(changed));
        world.set_look(Some("Clear".into()), 0.0);
        assert_eq!(world.look_now(), Some(changed));
        // One whose file's gone does nothing.
        world.look = Some(LevelLook {
            key: "gone".into(),
            changed: None,
        });
        world.look_going = None;
        assert_eq!(world.look_now(), None);
    }
}
