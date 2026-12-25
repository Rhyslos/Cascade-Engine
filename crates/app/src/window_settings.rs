//! What a project says of its game's own window: how it opens, what it does
//! while another is in front, and what's shown as the game starts. Kept in
//! the project file's `[window]`.

use serde::{Deserialize, Serialize};

/// How the game's window opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Starts {
    /// A window of its size.
    #[default]
    Window,
    /// A window as big as the screen lets it.
    Maximised,
    /// Over the whole screen.
    FullScreen,
    /// Over the whole screen, with the screen to itself: for the oldest
    /// computers.
    Exclusive,
}

impl Starts {
    /// Whether it fills the screen, taskbar and all.
    pub(crate) fn fills(self) -> bool {
        matches!(self, Self::FullScreen | Self::Exclusive)
    }
}

/// What the game does while another window is in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Away {
    /// It plays on.
    #[default]
    GoesOn,
    /// It plays on without a sound.
    GoesQuiet,
    /// It waits, sound and all.
    Pauses,
}

/// What a project says of its game's window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub(crate) starts: Starts,
    /// The smallest it can be made, in the screen's pixels.
    pub(crate) smallest: [u32; 2],
    /// Whether Alt and Enter go to full screen and back.
    pub(crate) alt_enter: bool,
    /// Whether it opens where and as big as the player left it.
    pub(crate) remember_place: bool,
    /// Whether starting the game again brings the one running to the front.
    pub(crate) one_copy: bool,
    /// Whether the screen stays on while the game plays.
    pub(crate) stay_awake: bool,
    pub(crate) away: Away,
    /// The colour beside the picture, on a screen of another shape.
    pub(crate) bars: [f32; 3],
    /// The picture shown while the game loads, by its ID: none for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) picture: String,
    /// The colour round it.
    pub(crate) background: [f32; 3],
    /// How long it's shown at least, in seconds.
    pub(crate) at_least: f32,
    /// The picture for the window's corner and the exported game's file, by
    /// its ID: none for Cascade's own.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub(crate) icon: String,
}

/// The longest a picture is shown as a game starts, in seconds.
pub(crate) const MOST_SHOWN: f32 = 30.0;

impl Default for Settings {
    fn default() -> Self {
        Self {
            starts: Starts::default(),
            smallest: [320, 180],
            alt_enter: true,
            remember_place: true,
            one_copy: false,
            stay_awake: true,
            away: Away::default(),
            bars: [0.0; 3],
            picture: String::new(),
            background: [0.0; 3],
            at_least: 0.0,
            icon: String::new(),
        }
    }
}

impl Settings {
    /// Whether everything is as a new project has it.
    pub(crate) fn is_new(&self) -> bool {
        *self == Self::default()
    }

    /// Its numbers within reason, whatever its file says.
    pub(crate) fn tidy(&mut self) {
        self.smallest = self.smallest.map(|side| side.clamp(16, 3840));
        self.at_least = if self.at_least.is_finite() {
            self.at_least.clamp(0.0, MOST_SHOWN)
        } else {
            0.0
        };
        for part in self.bars.iter_mut().chain(&mut self.background) {
            *part = if part.is_finite() {
                part.clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
    }
}

/// Where the player left the window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Place {
    /// Its corner on the desktop, in pixels.
    pub(crate) at: [i32; 2],
    /// Its size inside, in pixels.
    pub(crate) size: [u32; 2],
    /// Whether it filled its screen as a window.
    #[serde(default)]
    pub(crate) maximised: bool,
}

/// The file it's kept in, beside the player's settings.
const FILE: &str = "window.toml";

impl Place {
    /// As it was left, by what's kept in `folder`.
    pub(crate) fn kept(folder: &std::path::Path) -> Option<Self> {
        let text = crate::files::read_text(&folder.join(FILE), 4096).ok()?;
        toml::from_str(&text).ok()
    }

    /// Keeps it in `folder`: one that can't be is only forgotten.
    pub(crate) fn keep(&self, folder: &std::path::Path) {
        if let Ok(text) = toml::to_string(self) {
            let _ = crate::files::write_whole(&folder.join(FILE), text);
        }
    }

    /// Whether enough of it is on one of `screens` (each a corner and a size)
    /// to be found and moved: one may have been unplugged since.
    pub(crate) fn is_seen(&self, screens: &[([i32; 2], [u32; 2])]) -> bool {
        const ENOUGH: i64 = 80;
        screens.iter().any(|(corner, size)| {
            (0..2).all(|n| {
                let (low, high) = (
                    i64::from(self.at[n]),
                    i64::from(self.at[n]) + i64::from(self.size[n]),
                );
                let (least, most) = (
                    i64::from(corner[n]),
                    i64::from(corner[n]) + i64::from(size[n]),
                );
                high.min(most) - low.max(least) >= ENOUGH.min(i64::from(self.size[n]))
            }) && self.at[1] >= corner[1] - 8
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_read_back_and_nonsense_comes_within_reason() {
        let mut mine = Settings {
            starts: Starts::Exclusive,
            away: Away::GoesQuiet,
            picture: "abc".into(),
            at_least: 2.0,
            ..Settings::default()
        };
        let text = toml::to_string(&mine).unwrap();
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), mine);
        assert!(toml::from_str::<Settings>("").unwrap().is_new());
        mine.smallest = [0, 90_000];
        mine.at_least = f32::NAN;
        mine.bars = [2.0, f32::NAN, -1.0];
        mine.tidy();
        assert_eq!(mine.smallest, [16, 3840]);
        assert_eq!((mine.at_least, mine.bars), (0.0, [1.0, 0.0, 0.0]));
    }

    #[test]
    fn a_window_is_put_back_only_where_it_can_be_seen() {
        let place = |x, y| Place {
            at: [x, y],
            size: [640, 360],
            maximised: false,
        };
        let one = [([0, 0], [1920, 1080])];
        assert!(place(100, 100).is_seen(&one));
        assert!(place(-500, 100).is_seen(&one), "partly off is still there");
        assert!(!place(-600, 100).is_seen(&one));
        assert!(!place(100, -200).is_seen(&one), "its top can't be reached");
        assert!(!place(2000, 100).is_seen(&one), "its screen is gone");
        let two = [one[0], ([1920, 0], [1920, 1080])];
        assert!(place(2000, 100).is_seen(&two));
        assert!(!place(0, 0).is_seen(&[]));
    }
}
