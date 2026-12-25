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

    /// The name of the folder the saves of the game `game` are in.
    pub(crate) fn saves_under(&self, game: &str) -> String {
        if !self.save_folder.is_empty() && self.save_folder_trouble().is_none() {
            return self.save_folder.clone();
        }
        // A project's name works as a file's.
        game.to_string()
    }
}

/// Where the player keeps games' saves: a folder each inside it.
pub(crate) fn saves_home() -> Option<std::path::PathBuf> {
    let from = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    if cfg!(windows) {
        return from("APPDATA").map(Into::into);
    }
    from("XDG_DATA_HOME")
        .map(Into::into)
        .or_else(|| from("HOME").map(|home| std::path::Path::new(&home).join(".local/share")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_stay_where_they_were_when_the_game_is_renamed() {
        let mut about = About::default();
        assert_eq!(about.saves_under("Hollow"), "Hollow");
        about.save_folder = "Hollow".into();
        assert_eq!(about.saves_under("Hollow Deeper"), "Hollow");
        about.save_folder = "What?".into();
        assert_eq!(
            about.saves_under("Hollow"),
            "Hollow",
            "never one that can't be"
        );
    }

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
