//! What a project says of its gamepad and its mouse, but for the actions:
//! kept in the project file's `[gamepad]` and `[mouse]`.

use serde::{Deserialize, Serialize};

/// The least and most a trigger is pressed before it counts.
pub(crate) const TRIGGER: (f32, f32) = (0.05, 0.95);
/// The longest the pointer stays while still, in seconds.
pub(crate) const MOST_STILL: f32 = 60.0;

/// What a project says of the gamepad.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Gamepad {
    /// How far a trigger is pressed before it counts, 0 to 1.
    pub(crate) trigger: f32,
    /// Whether the game may rumble it.
    pub(crate) rumble: bool,
    /// Whether it's heard while another window is in front.
    pub(crate) heard_away: bool,
}

impl Default for Gamepad {
    fn default() -> Self {
        Self {
            trigger: 0.3,
            rumble: true,
            heard_away: false,
        }
    }
}

/// What the mouse points with.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Pointer {
    /// The computer's own.
    #[default]
    Own,
    /// Nothing.
    None,
    /// The picture with this ID.
    Picture(String),
}

/// What a project says of the mouse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Mouse {
    pub(crate) pointer: Pointer,
    /// Whether its picture points with its middle, not its top left corner.
    pub(crate) middle: bool,
    /// How long it's seen while still, in seconds: 0 for always. Gone at once
    /// when a gamepad is used.
    pub(crate) hide_after: f32,
    /// Whether it's kept inside the window over the whole screen.
    pub(crate) keep_inside: bool,
}

impl Default for Mouse {
    fn default() -> Self {
        Self {
            pointer: Pointer::Own,
            middle: false,
            hide_after: 3.0,
            keep_inside: true,
        }
    }
}

impl Gamepad {
    /// Whether everything is as a new project has it.
    pub(crate) fn is_new(&self) -> bool {
        *self == Self::default()
    }

    /// Its numbers within reason, whatever its file says.
    pub(crate) fn tidy(&mut self) {
        self.trigger = if self.trigger.is_finite() {
            self.trigger.clamp(TRIGGER.0, TRIGGER.1)
        } else {
            Self::default().trigger
        };
    }
}

impl Mouse {
    /// Whether everything is as a new project has it.
    pub(crate) fn is_new(&self) -> bool {
        *self == Self::default()
    }

    /// Its numbers within reason, whatever its file says.
    pub(crate) fn tidy(&mut self) {
        self.hide_after = if self.hide_after.is_finite() {
            self.hide_after.clamp(0.0, MOST_STILL)
        } else {
            Self::default().hide_after
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_read_back_and_nonsense_comes_within_reason() {
        let mouse = Mouse {
            pointer: Pointer::Picture("abc".into()),
            ..Mouse::default()
        };
        let text = toml::to_string(&mouse).unwrap();
        assert_eq!(toml::from_str::<Mouse>(&text).unwrap(), mouse);
        assert!(toml::from_str::<Mouse>("").unwrap().is_new());
        let mut mouse = toml::from_str::<Mouse>("hide_after = nan\npointer = \"none\"").unwrap();
        mouse.tidy();
        assert_eq!((mouse.hide_after, mouse.pointer), (3.0, Pointer::None));
        let mut pad = toml::from_str::<Gamepad>("trigger = 7.0").unwrap();
        pad.tidy();
        assert_eq!(pad.trigger, TRIGGER.1);
        assert!(toml::from_str::<Gamepad>("").unwrap().is_new());
    }
}
