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
    /// The rumble going on, on the gamepad it was made for.
    #[cfg(windows)]
    rumbling: Option<Rumbling>,
}

/// A gamepad rumbling for as long as it's told to.
#[cfg(windows)]
struct Rumbling {
    effect: gilrs::ff::Effect,
    pad: gilrs::GamepadId,
    strength: f32,
}

impl Gamepads {
    /// The first connected gamepad as it is now, if any: a trigger is down
    /// from `trigger` of the way, 0 to 1.
    #[cfg(windows)]
    pub(crate) fn read(&mut self, trigger: f32) -> Option<PadNow> {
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
        for (button, name) in [(Button::LeftTrigger2, "LT"), (Button::RightTrigger2, "RT")] {
            if pad
                .button_data(button)
                .is_some_and(|d| d.value() >= trigger)
            {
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
    pub(crate) fn read(&mut self, _trigger: f32) -> Option<PadNow> {
        None
    }

    /// Has the first connected gamepad rumble this strongly from now on, 0
    /// to 1: 0 for not at all. One that can't doesn't.
    #[cfg(windows)]
    pub(crate) fn rumble(&mut self, strength: f32) {
        use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
        let was = self.rumbling.as_ref().map_or(0.0, |r| r.strength);
        // Small steps aren't felt, and each is sent to the gamepad.
        if strength == was || (strength > 0.0 && (strength - was).abs() < 0.02 && was > 0.0) {
            return;
        }
        let Some(gilrs) = self.gilrs.as_mut() else {
            return;
        };
        let pad = gilrs
            .gamepads()
            .find(|(_, p)| p.is_connected() && p.is_ff_supported())
            .map(|(id, _)| id);
        if self.rumbling.as_ref().is_some_and(|r| Some(r.pad) != pad) {
            self.rumbling = None;
        }
        let Some(pad) = pad else {
            return;
        };
        if self.rumbling.is_none() {
            // Both of its motors, over and over: how strongly is its gain.
            let scheduling = Replay {
                play_for: Ticks::from_ms(1000),
                ..Replay::default()
            };
            let magnitude = u16::MAX;
            let mut made = EffectBuilder::new();
            for kind in [
                BaseEffectType::Strong { magnitude },
                BaseEffectType::Weak { magnitude },
            ] {
                made.add_effect(BaseEffect {
                    kind,
                    scheduling,
                    ..BaseEffect::default()
                });
            }
            let Ok(effect) = made.gain(0.0).gamepads(&[pad]).finish(gilrs) else {
                return;
            };
            self.rumbling = Some(Rumbling {
                effect,
                pad,
                strength: 0.0,
            });
        }
        if let Some(rumbling) = &mut self.rumbling {
            let effect = &rumbling.effect;
            let _ = effect.set_gain(strength);
            let _ = match (strength > 0.0, was > 0.0) {
                (true, false) => effect.play(),
                (false, _) => effect.stop(),
                (true, true) => Ok(()),
            };
            rumbling.strength = strength;
        }
    }

    /// No gamepads here.
    #[cfg(not(windows))]
    pub(crate) fn rumble(&mut self, _strength: f32) {}
}
