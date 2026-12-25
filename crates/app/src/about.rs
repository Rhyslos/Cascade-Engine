//! Who made a game, and what it's kept under: written once in the project
//! file's `[about]`, shown by Windows, and kept with the exported game.

use serde::{Deserialize, Serialize};

/// The longest each line of it is, in letters.
const MOST: usize = 200;

/// Who made a game.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct About {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) studio: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) website: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) copyright: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) description: String,
    /// The folder a player's saves and settings are in: empty for the game's
    /// name, which the first export keeps here.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) save_folder: String,
}

impl About {
    /// Whether nothing is written.
    pub(crate) fn is_new(&self) -> bool {
        *self == Self::default()
    }

    /// Each on one line, and not too long.
    pub(crate) fn tidy(&mut self) {
        for line in [
            &mut self.studio,
            &mut self.website,
            &mut self.copyright,
            &mut self.description,
            &mut self.save_folder,
        ] {
            if line.contains(char::is_control) || line.chars().count() > MOST {
                *line = line
                    .replace(char::is_control, " ")
                    .chars()
                    .take(MOST)
                    .collect();
            }
        }
    }

    /// What's wrong with the save folder's name, if anything is.
    pub(crate) fn save_folder_trouble(&self) -> Option<String> {
        let name = &self.save_folder;
        (!name.is_empty() && !crate::library::valid_name(name)).then(|| {
            format!(
                "\"{name}\" can't be a folder's name: leave out / \\ : * ? \" < > | and a dot or a space at its end."
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_folder_s_name_is_one_a_folder_can_have() {
        let mut about = About::default();
        assert_eq!(about.save_folder_trouble(), None);
        about.save_folder = "Hollow".into();
        assert_eq!(about.save_folder_trouble(), None);
        about.save_folder = "What?".into();
        assert!(about.save_folder_trouble().unwrap().contains("What?"));
    }

    #[test]
    fn each_is_one_line_and_not_too_long() {
        let mut about = About {
            studio: "Small\nFox".into(),
            description: "é".repeat(500),
            ..About::default()
        };
        about.tidy();
        assert_eq!(about.studio, "Small Fox");
        assert_eq!(about.description.chars().count(), MOST);
        let text = toml::to_string(&about).unwrap();
        assert_eq!(toml::from_str::<About>(&text).unwrap(), about);
    }
}
