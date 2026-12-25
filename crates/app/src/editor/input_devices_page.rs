//! Project settings › Gamepad and Mouse, but for the sticks' dead zone; and
//! what the game does with them as it plays: its rumble, and hearing the
//! gamepad while another window is in front.

use super::Editor;
use super::window_page::picture_row;
use crate::input_settings::{Gamepad, MOST_STILL, Mouse, Pointer, TRIGGER};
use crate::ui::fields::{self, Number};
use crate::ui::widgets;
use eframe::egui::Ui;

impl Editor {
    /// How far a gamepad's trigger is pressed before it counts.
    pub(super) fn trigger_counts(&self) -> f32 {
        self.gamepad_settings().trigger
    }

    /// Whether the gamepad is heard while another window is in front: only a
    /// game on its own, as the editor is another's way back.
    pub(super) fn hears_gamepad_away(&self) -> bool {
        self.is_alone() && self.gamepad_settings().heard_away
    }

    fn gamepad_settings(&self) -> Gamepad {
        self.project
            .as_ref()
            .map(|p| p.file.gamepad)
            .unwrap_or_default()
    }

    /// Rumbles the gamepad as the game has it, and never when it isn't
    /// playing or its window isn't in front.
    pub(super) fn keep_rumbling(&mut self, focused: bool) {
        let playing = self.running()
            && !self.clock.paused
            && (focused || self.hears_gamepad_away())
            && self.gamepad_settings().rumble;
        let strength = match &self.game {
            Some(game) if playing => game.rumble(),
            _ => 0.0,
        };
        self.gamepads.rumble(strength);
    }

    /// The Gamepad page's rows under Sticks.
    pub(super) fn gamepad_rows(&mut self, ui: &mut Ui) {
        let was = self.gamepad_settings();
        let mut now = was;
        let new = Gamepad::default();
        fields::section_caps(ui, "Triggers, rumble and being away");
        if fields::setting_row(
            ui,
            "Trigger counts from",
            "How far a trigger is pressed before it counts as a button down.",
            now.trigger != new.trigger,
            |ui| {
                let number = Number {
                    range: f64::from(TRIGGER.0)..=f64::from(TRIGGER.1),
                    decimals: 2,
                    speed: 0.01,
                    ..Number::default()
                };
                fields::number_box(
                    ui,
                    "Trigger counts from",
                    &mut now.trigger,
                    &number,
                    f32::INFINITY,
                );
            },
        ) {
            now.trigger = new.trigger;
        }
        for (name, about, on, made) in [
            (
                "Rumble",
                "Lets moments and Input.rumble shake the gamepad. Players can turn it off with Settings.setRumble.",
                &mut now.rumble,
                new.rumble,
            ),
            (
                "Heard when away",
                "The gamepad is heard while another window is in front, when the game is in a window of its own.",
                &mut now.heard_away,
                new.heard_away,
            ),
        ] {
            if fields::setting_row(ui, name, about, *on != made, |ui| {
                fields::checkbox(ui, name, on);
            }) {
                *on = made;
            }
        }
        if now != was
            && let Some(project) = &mut self.project
        {
            now.tidy();
            project.file.gamepad = now;
            if let Err(why) = project.save() {
                self.message = Some(format!("Couldn't keep the gamepad's settings: {why}"));
            }
        }
    }

    /// The Mouse page's rows.
    pub(super) fn mouse_rows(&mut self, ui: &mut Ui) {
        let Some(project) = &self.project else {
            return;
        };
        let was = project.file.mouse.clone();
        let mut now = was.clone();
        let new = Mouse::default();
        fields::section_caps(ui, "Mouse");
        // The first two aren't pictures: told apart by what no ID is.
        let own = [("own", "The computer's own"), ("none", "None")];
        let mut pointer = match &now.pointer {
            Pointer::Own => own[0].0.to_string(),
            Pointer::None => own[1].0.to_string(),
            Pointer::Picture(id) => id.clone(),
        };
        let pictures = self.picture_choices();
        let changed = now.pointer != new.pointer;
        let about =
            "The computer's own, one of your pictures as big as the game's pixels are, or none.";
        if picture_row(
            ui,
            ("Pointer", about, changed),
            &mut pointer,
            &own,
            &pictures,
        ) {
            pointer = own[0].0.to_string();
        }
        now.pointer = match pointer.as_str() {
            "own" => Pointer::Own,
            "none" => Pointer::None,
            _ => Pointer::Picture(pointer),
        };
        if fields::setting_row(
            ui,
            "Its picture points with",
            "The corner for an arrow or a hand, the middle for a sight.",
            now.middle != new.middle,
            |ui| {
                let choices = [(false, "Top left corner"), (true, "Middle")];
                widgets::segmented(ui, "Its picture points with", &mut now.middle, &choices);
            },
        ) {
            now.middle = new.middle;
        }
        if fields::setting_row(
            ui,
            "Hide it after",
            "Still for this long it goes, and at once when a gamepad is used; it's back as it moves. 0 never hides it.",
            now.hide_after != new.hide_after,
            |ui| {
                let seconds = Number {
                    range: 0.0..=f64::from(MOST_STILL),
                    decimals: 1,
                    speed: 0.05,
                    ..Number::default()
                }
                .unit(" s");
                fields::number_box(
                    ui,
                    "Hide it after",
                    &mut now.hide_after,
                    &seconds,
                    f32::INFINITY,
                );
            },
        ) {
            now.hide_after = new.hide_after;
        }
        if fields::setting_row(
            ui,
            "Keep it inside the window",
            "In full screen with two screens, so a quick move never clicks on the other.",
            now.keep_inside != new.keep_inside,
            |ui| {
                fields::checkbox(ui, "Keep it inside the window", &mut now.keep_inside);
            },
        ) {
            now.keep_inside = new.keep_inside;
        }
        if now != was
            && let Some(project) = &mut self.project
        {
            now.tidy();
            project.file.mouse = now;
            if let Err(why) = project.save() {
                self.message = Some(format!("Couldn't keep the mouse's settings: {why}"));
            }
        }
    }
}

#[cfg(test)]
#[path = "input_devices_page_tests.rs"]
mod tests;
