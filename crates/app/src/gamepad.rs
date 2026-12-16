//! Gamepads: the first connected one, read each frame on Windows, the
//! system Cascade is made for. Elsewhere (the Linux machines the checks run
//! on) there's no gamepad.

use game::input::Sticks;
use std::collections::BTreeSet;

/// A gamepad as it is now: its buttons down, by the names inputs use
/// after `Pad ` (`A`, `LB`, `Up`…), and its sticks.
#[derive(Debug, Clone, Default)]
pub(crate) struct PadNow {
    pub(crate) buttons: BTreeSet<&'static str>,
    pub(crate) sticks: Sticks,
}

/// Reads the gamepad, if the system can.
#[derive(Default)]
pub(crate) struct Gamepads {
    #[cfg(windows)]
    gilrs: Option<gilrs::Gilrs>,
    #[cfg(windows)]
    tried: bool,
}

impl Gamepads {
    /// The first connected gamepad as it is now, if any.
    #[cfg(windows)]
    pub(crate) fn read(&mut self) -> Option<PadNow> {
        use gilrs::{Axis, Button};
        if !self.tried {
            self.tried = true;
            self.gilrs = gilrs::Gilrs::new().ok();
        }
        let gilrs = self.gilrs.as_mut()?;
        // Its events keep its own idea of each pad up to date.
        while gilrs.next_event().is_some() {}
        let (_, pad) = gilrs.gamepads().find(|(_, p)| p.is_connected())?;
        let mut now = PadNow::default();
        for (button, name) in [
            (Button::South, "A"),
            (Button::East, "B"),
            (Button::West, "X"),
            (Button::North, "Y"),
            (Button::LeftTrigger, "LB"),
            (Button::RightTrigger, "RB"),
            (Button::Select, "Back"),
            (Button::Start, "Start"),
            (Button::LeftThumb, "LeftStick"),
            (Button::RightThumb, "RightStick"),
            (Button::DPadUp, "Up"),
            (Button::DPadDown, "Down"),
            (Button::DPadLeft, "Left"),
            (Button::DPadRight, "Right"),
        ] {
            if pad.is_pressed(button) {
                now.buttons.insert(name);
            }
        }
        // Triggers count as pressed past half way.
        for (button, name) in [(Button::LeftTrigger2, "LT"), (Button::RightTrigger2, "RT")] {
            if pad.button_data(button).is_some_and(|d| d.value() > 0.5) {
                now.buttons.insert(name);
            }
        }
        let stick = |x: Axis, y: Axis| [pad.value(x), pad.value(y)];
        now.sticks = Sticks {
            left: stick(Axis::LeftStickX, Axis::LeftStickY),
            right: stick(Axis::RightStickX, Axis::RightStickY),
        };
        Some(now)
    }

    /// No gamepads here.
    #[cfg(not(windows))]
    pub(crate) fn read(&mut self) -> Option<PadNow> {
        None
    }
}
