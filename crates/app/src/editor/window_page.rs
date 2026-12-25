//! Project settings › Window and Starting: how the game's own window opens
//! and behaves, and what's shown as the game starts.

use super::Editor;
use super::code_cards::level_files;
use crate::ui::fields::{self, Number};
use crate::ui::widgets;
use crate::window_settings::{Away, MOST_SHOWN, Settings, Starts};
use eframe::egui::Ui;

impl Editor {
    /// The Window page's rows, each kept in the project file as it changes.
    pub(super) fn window_rows(&mut self, ui: &mut Ui) {
        self.keep_window(|editor, now| {
            let new = Settings::default();
            fields::section_caps(ui, "Window");
            if fields::setting_row(
                ui,
                "Starts as",
                "How the game's own window opens: in the editor it plays in its Game tab. Exclusive has the screen to itself, for the oldest computers.",
                now.starts != new.starts,
                |ui| {
                    let all = [Starts::Window, Starts::Maximised, Starts::FullScreen, Starts::Exclusive];
                    let names = ["Window", "Maximised window", "Full screen", "Exclusive full screen"];
                    let mut at = all.iter().position(|s| *s == now.starts).unwrap_or(0);
                    if fields::dropdown(ui, "Starts as", &mut at, &names, f32::INFINITY) {
                        now.starts = all[at];
                    }
                },
            ) {
                now.starts = new.starts;
            }
            editor.size_rows(ui);
            let sides = Number::whole(16.0, 3840.0).unit(" px");
            if fields::setting_row(
                ui,
                "Smallest size",
                "The player can't make it smaller.",
                now.smallest != new.smallest,
                |ui| {
                    let wide = fields::share_of(ui, 2);
                    fields::number_box(ui, "Smallest width", &mut now.smallest[0], &sides.clone().on(fields::Axis::W), wide);
                    fields::number_box(ui, "Smallest height", &mut now.smallest[1], &sides.on(fields::Axis::H), wide);
                },
            ) {
                now.smallest = new.smallest;
            }
            for (name, about, on, made) in [
                ("Alt + Enter", "Goes to full screen and back.", &mut now.alt_enter, new.alt_enter),
                ("Remember its place", "Opens where and as big as the player left it.", &mut now.remember_place, new.remember_place),
                ("One copy at a time", "Starting it again brings the one running to the front.", &mut now.one_copy, new.one_copy),
                ("Keep the screen awake", "No screen saver while playing with a gamepad.", &mut now.stay_awake, new.stay_awake),
            ] {
                if fields::setting_row(ui, name, about, *on != made, |ui| {
                    fields::checkbox(ui, name, on);
                }) {
                    *on = made;
                }
            }
            if fields::setting_row(
                ui,
                "When away",
                "What the game does while another window is in front: in the editor, while the editor isn't.",
                now.away != new.away,
                |ui| {
                    let choices = [
                        (Away::GoesOn, "Goes on"),
                        (Away::GoesQuiet, "Goes quiet"),
                        (Away::Pauses, "Pauses"),
                    ];
                    widgets::segmented(ui, "When away", &mut now.away, &choices);
                },
            ) {
                now.away = new.away;
            }
            colour_row(
                ui,
                "Colour of the bars",
                "Beside the picture, on a screen of another shape.",
                &mut now.bars,
            );
        });
    }

    /// The window's size at first, and whether the player can change it.
    fn size_rows(&mut self, ui: &mut Ui) {
        let Some(project) = &mut self.project else {
            return;
        };
        let new = crate::project::Game::default();
        let mut game = project.file.game;
        if fields::setting_row(
            ui,
            "Window size",
            "The window's size at first, as times the game's resolution.",
            game.window_times != new.window_times,
            |ui| {
                let (least, most) = crate::project::WINDOW_TIMES;
                let resolution = game.pixels().resolution;
                let names: Vec<String> = (least..=most)
                    .map(|n| format!("× {n} ({} × {})", resolution[0] * n, resolution[1] * n))
                    .collect();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                let mut at = (game.window_times.clamp(least, most) - least) as usize;
                if fields::dropdown(ui, "Window size", &mut at, &names, f32::INFINITY) {
                    game.window_times = least + u32::try_from(at).unwrap_or(0);
                }
            },
        ) {
            game.window_times = new.window_times;
        }
        if fields::setting_row(
            ui,
            "Player can resize",
            "Whether the player can make the window bigger or smaller.",
            game.resizable != new.resizable,
            |ui| {
                fields::checkbox(ui, "Player can resize", &mut game.resizable);
            },
        ) {
            game.resizable = new.resizable;
        }
        if game != project.file.game {
            project.file.game = game;
            if let Err(why) = project.save() {
                self.message = Some(format!("Couldn't keep the window's size: {why}"));
            }
        }
    }

    /// The Starting page's rows.
    pub(super) fn starting_rows(&mut self, ui: &mut Ui) {
        self.first_level_row(ui);
        self.keep_window(|editor, now| {
            let new = Settings::default();
            let pictures = editor.picture_choices();
            let none = |words| [("", words)];
            let picture = |ui: &mut Ui, name, about, kept: &mut String, words| {
                let changed = !kept.is_empty();
                if picture_row(ui, (name, about, changed), kept, &none(words), &pictures) {
                    kept.clear();
                }
            };
            picture(
                ui,
                "Picture while it loads",
                "Shown until the first level is ready, as big as fits in whole steps.",
                &mut now.picture,
                "None",
            );
            colour_row(ui, "Its background", "Round the picture, or all there is without one.", &mut now.background);
            if fields::setting_row(
                ui,
                "Shown at least",
                "A game often loads too fast for its picture to be seen. 0 starts as soon as it can.",
                now.at_least != new.at_least,
                |ui| {
                    let seconds = Number {
                        range: 0.0..=f64::from(MOST_SHOWN),
                        decimals: 1,
                        speed: 0.05,
                        ..Number::default()
                    }
                    .unit(" s");
                    fields::number_box(ui, "Shown at least", &mut now.at_least, &seconds, f32::INFINITY);
                },
            ) {
                now.at_least = new.at_least;
            }
            picture(
                ui,
                "Icon",
                "For the window, and the exported game. Square, 256 pixels or a size that goes into it.",
                &mut now.icon,
                "Cascade's own",
            );
        });
    }

    /// Lets `rows` change the window's settings, and keeps them if they did.
    fn keep_window(&mut self, rows: impl FnOnce(&mut Self, &mut Settings)) {
        let Some(project) = &self.project else {
            return;
        };
        let was = project.file.window.clone();
        let mut now = was.clone();
        rows(self, &mut now);
        if now != was
            && let Some(project) = &mut self.project
        {
            now.tidy();
            project.file.window = now;
            if let Err(why) = project.save() {
                self.message = Some(format!("Couldn't keep the window's settings: {why}"));
            }
        }
    }

    /// The level the game opens in.
    fn first_level_row(&mut self, ui: &mut Ui) {
        let (Some(project), Some(library)) = (&mut self.project, &self.library) else {
            return;
        };
        fields::section_caps(ui, "Starting");
        let levels = level_files(library);
        let mut names: Vec<&str> = levels.iter().map(|(name, _)| name.as_str()).collect();
        let mut at = levels
            .iter()
            .position(|(_, path)| *path == project.file.main);
        if at.is_none() {
            names.push("(a level that's gone)");
            at = Some(names.len() - 1);
        }
        let mut at = at.unwrap_or(0);
        let mut chosen = false;
        fields::setting_row(
            ui,
            "First level",
            "Where the game starts, and what opens with the project.",
            false,
            |ui| chosen = fields::dropdown(ui, "First level", &mut at, &names, f32::INFINITY),
        );
        if chosen && let Some((_, path)) = levels.get(at) {
            project.file.main.clone_from(path);
            if let Err(why) = project.save() {
                self.message = Some(format!("Couldn't keep the first level: {why}"));
            }
        }
    }
}

/// A row for a picture of the project's: its name, what it's for and whether
/// it isn't as a new project has it. `first` are the choices before the
/// `pictures` ([`Editor::picture_choices`]), each its key and its name.
/// Whether it's to be as in a new project.
pub(super) fn picture_row(
    ui: &mut Ui,
    (name, about, changed): (&str, &str, bool),
    kept: &mut String,
    first: &[(&str, &str)],
    pictures: &[(String, String)],
) -> bool {
    let was = kept.clone();
    // The first of the pictures is none.
    let pictures = pictures.iter().skip(1);
    let mut choices: Vec<(&str, &str)> = first.to_vec();
    choices.extend(pictures.map(|(key, name)| (key.as_str(), name.as_str())));
    fields::setting_row(ui, name, about, changed, |ui| {
        let mut at = choices.iter().position(|(key, _)| *key == was);
        // One that's gone from the project says so.
        if at.is_none() {
            choices.push((&was, "(a picture that's gone)"));
            at = Some(choices.len() - 1);
        }
        let mut at = at.unwrap_or(0);
        let names: Vec<&str> = choices.iter().map(|(_, name)| *name).collect();
        if fields::dropdown(ui, name, &mut at, &names, f32::INFINITY) {
            *kept = choices[at].0.to_string();
        }
    })
}

/// A row for a colour, black in a new project.
fn colour_row(ui: &mut Ui, name: &str, about: &str, kept: &mut [f32; 3]) {
    if fields::setting_row(ui, name, about, *kept != [0.0; 3], |ui| {
        let [r, g, b] = *kept;
        let mut rgba = [r, g, b, 1.0];
        if fields::colour_box(ui, name, &mut rgba, false).0 {
            // See-through means nothing beside a picture.
            *kept = [rgba[0], rgba[1], rgba[2]];
        }
    }) {
        *kept = [0.0; 3];
    }
}

#[cfg(test)]
#[path = "window_page_tests.rs"]
mod tests;
