//! Project settings › Sound: how loud the game is made, what its music does
//! while someone talks or the game is held still, how far sounds are heard;
//! and a ready-made options screen where the player turns it down.

use super::Editor;
use crate::project::{GameSound, MusicDoes, SOUND_RATES};
use crate::ui::fields::{self, Number};
use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use eframe::egui::{self, Ui};
use game::screens::{Element, Pin, Screen, Shows};
use sound::Wait;

/// The ready-made options screen's name, and its code's.
const OPTIONS: &str = "Options";
const OPTIONS_CODE: &str = "OptionsScreen";

/// The volumes the options screen has: what each is called there, how code
/// reads it, how code sets it, and what its buttons' events start with.
const VOLUMES: [(&str, &str, &str, &str); 3] = [
    ("Everything", "volume", "setVolume", "Everything"),
    ("Music", "musicVolume", "setMusicVolume", "Music"),
    ("Sounds", "soundsVolume", "setSoundsVolume", "Sounds"),
];

/// The switches it has: what each is called there, how code reads it, how
/// code sets it, and what its button's event starts with.
const SWITCHES: [(&str, &str, &str, &str); 5] = [
    ("Shaking", "shaking", "setShaking", "Shaking"),
    ("Flashes", "flashes", "setFlashes", "Flashes"),
    ("Rumble", "rumble", "setRumble", "Rumble"),
    ("Full screen", "fullScreen", "setFullScreen", "FullScreen"),
    (
        "Vertical sync",
        "verticalSync",
        "setVerticalSync",
        "VerticalSync",
    ),
];

/// What it has that goes round a few choices, one a press: what each is
/// called there, what its button's event starts with, its words now, and the
/// line that goes to the next.
const ROUNDS: [(&str, &str, &str, &str); 2] = [
    (
        "Most frames",
        "MostFrames",
        "either Settings.mostFrames() == 0? \"No limit\" or \"{Settings.mostFrames()} a second\"",
        "Settings.setMostFrames(check Settings.mostFrames() { when 0 => 30; when 30 => 60; when 60 => 120; when 120 => 144; or => 0; });",
    ),
    (
        "Graphics",
        "GraphicsMode",
        "Settings.graphicsMode() is? Automatic: \"Best graphics\" | DirectX12: \"DirectX 12\" | Vulkan: \"Vulkan\" | OpenGL: \"OpenGL\" | Compatibility: \"Compatibility\"",
        "Settings.setGraphicsMode(Settings.graphicsMode() is? Automatic: GraphicsMode.DirectX12 | DirectX12: GraphicsMode.Vulkan | Vulkan: GraphicsMode.OpenGL | OpenGL: GraphicsMode.Compatibility | Compatibility: GraphicsMode.Automatic);",
    ),
];

/// How far apart its rows are, and where the first one is.
const ROW: f32 = 13.0;
const FIRST_ROW: f32 = 26.0;

/// The options screen: a panel with a row for each volume, its bar between
/// a button down and one up, one for each switch, and Close.
fn options_screen() -> Screen {
    let ink = [1.0, 1.0, 1.0, 1.0];
    let inside = |name: String, offset: [f32; 2], size: [f32; 2], shows: Shows| Element {
        pin: Pin::TopLeft,
        offset,
        size,
        parent: Some("Box".to_string()),
        shows,
        ..Element::text(&name)
    };
    let words = |words: &str, text_size: f32| {
        let mut shows = Element::text("Words").shows;
        if let Shows::Text {
            words: said,
            text_size: tall,
            colour,
            ..
        } = &mut shows
        {
            *said = words.to_string();
            *tall = text_size;
            *colour = ink;
        }
        shows
    };
    let button = |words: &str, heard: String| Shows::Button {
        words: words.to_string(),
        text_size: 9.0,
        colour: ink,
        font: String::new(),
        fill: [0.24, 0.24, 0.28, 1.0],
        pointed: [0.36, 0.36, 0.42, 1.0],
        corners: 2.0,
        heard,
    };
    let mut elements = vec![
        Element {
            pin: Pin::Middle,
            offset: [0.0, 0.0],
            size: [200.0, 176.0],
            shows: Shows::Panel {
                fill: [0.09, 0.09, 0.11, 0.95],
                edge: [0.3, 0.3, 0.35, 1.0],
                edge_width: 1.0,
                corners: 4.0,
            },
            ..Element::text("Box")
        },
        inside(
            "Title".into(),
            [12.0, 8.0],
            [80.0, 12.0],
            words("Options", 12.0),
        ),
        inside(
            "Note".into(),
            [82.0, 14.0],
            [106.0, 8.0],
            words("Graphics change at the next start", 6.0),
        ),
    ];
    for (n, (name, reads, _, event)) in VOLUMES.iter().enumerate() {
        let top = FIRST_ROW + n as f32 * ROW;
        elements.push(inside(
            format!("{event}Name"),
            [12.0, top + 1.0],
            [60.0, 10.0],
            words(name, 9.0),
        ));
        elements.push(inside(
            format!("{event}Less"),
            [82.0, top],
            [14.0, 12.0],
            button("-", format!("{event}Down")),
        ));
        elements.push(inside(
            format!("{event}Bar"),
            [100.0, top + 3.0],
            [66.0, 6.0],
            Shows::Bar {
                value: format!("Settings.{reads}()"),
                most: "1".to_string(),
                fill: [0.36, 0.61, 1.0, 1.0],
                back: [0.2, 0.2, 0.24, 1.0],
            },
        ));
        elements.push(inside(
            format!("{event}More"),
            [170.0, top],
            [14.0, 12.0],
            button("+", format!("{event}Up")),
        ));
    }
    let switches = SWITCHES.iter().map(|(name, .., event)| (name, event));
    let rounds = ROUNDS.iter().map(|(name, event, ..)| (name, event));
    for (n, (name, event)) in switches.chain(rounds).enumerate() {
        let top = FIRST_ROW + (VOLUMES.len() + n) as f32 * ROW;
        elements.push(inside(
            format!("{event}Name"),
            [12.0, top + 1.0],
            [60.0, 10.0],
            words(name, 9.0),
        ));
        elements.push(inside(
            format!("{event}Switch"),
            [82.0, top],
            [102.0, 12.0],
            button("On", format!("{event}Pressed")),
        ));
    }
    elements.push(inside(
        "Close".into(),
        [70.0, 158.0],
        [60.0, 14.0],
        button("Close", "OptionsClosed".to_string()),
    ));
    Screen {
        design: Some([320, 180]),
        stays: false,
        keys: false,
        elements,
    }
}

/// The options screen's code: what its buttons do, and opening it.
fn options_code() -> String {
    let events: Vec<String> = VOLUMES
        .iter()
        .flat_map(|(.., event)| [format!("{event}Down"), format!("{event}Up")])
        .chain(SWITCHES.iter().map(|(.., event)| format!("{event}Pressed")))
        .chain(
            ROUNDS
                .iter()
                .map(|(_, event, ..)| format!("{event}Pressed")),
        )
        .collect();
    let mut code = format!(
        "import Screens, ScreenFile, ScreenPart, Settings, GraphicsMode, OptionsClosed, {} from \"game\";\n\n\
         -- The options screen. Open it with {OPTIONS_CODE}.open(), from a menu or a key.\n\
         export single module {OPTIONS_CODE} {{\n    link OptionsClosed: close;\n",
        events.join(", ")
    );
    for (.., event) in VOLUMES {
        let method = event.to_lowercase();
        code.push_str(&format!(
            "    link {event}Down: {method}Down;\n    link {event}Up: {method}Up;\n"
        ));
    }
    for (_, reads, _, event) in SWITCHES {
        code.push_str(&format!("    link {event}Pressed: {reads}Pressed;\n"));
    }
    for (_, event, ..) in ROUNDS {
        code.push_str(&format!("    link {event}Pressed: next{event};\n"));
    }
    code.push_str(&format!(
        "\n    method open() {{\n        Screens.show(ScreenFile.{OPTIONS});\n        showSwitches();\n    }}\n\n    \
         method close(int item, string words) {{\n        Screens.hide(ScreenFile.{OPTIONS});\n    }}\n"
    ));
    for (_, reads, sets, event) in VOLUMES {
        let method = event.to_lowercase();
        for (way, sign) in [("Down", "-"), ("Up", "+")] {
            code.push_str(&format!(
                "\n    method {method}{way}(int item, string words) {{\n        \
                 Settings.{sets}(Settings.{reads}() {sign} 0.1);\n    }}\n"
            ));
        }
    }
    code.push_str("\n    method showSwitches() {\n");
    for (_, reads, _, event) in SWITCHES {
        code.push_str(&format!(
            "        Screens.setText(ScreenPart.{OPTIONS}.{event}Switch, either Settings.{reads}()? \"On\" or \"Off\");\n"
        ));
    }
    for (_, event, words, _) in ROUNDS {
        code.push_str(&format!(
            "        Screens.setText(ScreenPart.{OPTIONS}.{event}Switch, {words});\n"
        ));
    }
    code.push_str("    }\n");
    for (_, event, _, next) in ROUNDS {
        code.push_str(&format!(
            "\n    method next{event}(int item, string words) {{\n        {next}\n        showSwitches();\n    }}\n"
        ));
    }
    for (_, reads, sets, _) in SWITCHES {
        code.push_str(&format!(
            "\n    method {reads}Pressed(int item, string words) {{\n        \
             Settings.{sets}(not Settings.{reads}());\n        showSwitches();\n    }}\n"
        ));
    }
    code.push_str("}\nend\n");
    code
}

/// A volume's slider, with its number beside it.
fn volume(ui: &mut Ui, name: &str, share: &mut f32) {
    let mut value = f64::from(*share) * 100.0;
    let number = Number::whole(0.0, 100.0).unit("%");
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        fields::number_box(ui, name, &mut value, &number, size::SLIDER_NUMBER_W);
        fields::slider(ui, name, &mut value, 0.0, 100.0);
    });
    *share = (value / 100.0) as f32;
}

/// How the sound card is used.
fn output_rows(ui: &mut Ui, sound: &mut GameSound) {
    let new = GameSound::default();
    fields::section_caps(ui, "Output");
    if fields::setting_row(
        ui,
        "Samples a second",
        "Follows the player's own sound card, or a fixed one where the card can.",
        sound.rate != new.rate,
        |ui| {
            let names = ["Automatic", "44.1", "48 kHz"];
            let choices: Vec<_> = SOUND_RATES.into_iter().zip(names).collect();
            widgets::segmented(ui, "Samples a second", &mut sound.rate, &choices);
        },
    ) {
        sound.rate = new.rate;
    }
    if fields::setting_row(
        ui,
        "Wait before a sound",
        "Shorter answers sooner. Longer never crackles on slow computers.",
        sound.wait != new.wait,
        |ui| {
            let choices = [
                (Wait::Short, "Short"),
                (Wait::Normal, "Normal"),
                (Wait::Long, "Long"),
            ];
            widgets::segmented(ui, "Wait before a sound", &mut sound.wait, &choices);
        },
    ) {
        sound.wait = new.wait;
    }
    if fields::setting_row(
        ui,
        "Go on without headphones",
        "Pulled out, the sound goes on in what's left, by itself. If not, it's quiet until they're back.",
        sound.goes_on != new.goes_on,
        |ui| {
            fields::checkbox(ui, "Go on without headphones", &mut sound.goes_on);
        },
    ) {
        sound.goes_on = new.goes_on;
    }
}

impl Editor {
    /// Project settings › Sound.
    pub(super) fn sound_settings(&mut self, ui: &mut Ui) {
        let new = GameSound::default();
        let before = self.game_sound();
        let mut sound = before;
        let mut make = false;
        let room = egui::vec2(
            size::SETTINGS_PAGE_W.min(ui.available_width()),
            ui.available_height(),
        );
        ui.allocate_ui_with_layout(room, egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    fields::section_caps(ui, "How loud the game is made");
                    for (name, about, value, new) in [
                        (
                            "Everything",
                            "The whole game. The player's own volumes are under these.",
                            &mut sound.everything,
                            new.everything,
                        ),
                        (
                            "Music",
                            "Every sound that counts as music.",
                            &mut sound.music,
                            new.music,
                        ),
                        (
                            "Sounds",
                            "Everything else.",
                            &mut sound.sounds,
                            new.sounds,
                        ),
                    ] {
                        if fields::setting_row(ui, name, about, *value != new, |ui| {
                            volume(ui, name, value);
                        }) {
                            *value = new;
                        }
                    }
                    fields::setting_row(
                        ui,
                        "Options screen",
                        "A screen where players set these for themselves, ready to use and yours to change.",
                        false,
                        |ui| make = widgets::plain(ui, "Make the screen").clicked(),
                    );
                    fields::section_caps(ui, "Music");
                    if fields::setting_row(
                        ui,
                        "Changing music",
                        "How long a level's music takes to take over from the last one's.",
                        sound.fade != new.fade,
                        |ui| {
                            let number = Number {
                                range: 0.0..=30.0,
                                decimals: 1,
                                unit: " s",
                                ..Number::default()
                            };
                            fields::number_box(
                                ui,
                                "Changing music",
                                &mut sound.fade,
                                &number,
                                f32::INFINITY,
                            );
                        },
                    ) {
                        sound.fade = new.fade;
                    }
                    let does = [
                        (MusicDoes::GoesOn, "Goes on"),
                        (MusicDoes::Quieter, "Quieter"),
                        (MusicDoes::Stops, "Waits"),
                    ];
                    for (name, about, value, new) in [
                        (
                            "While someone talks",
                            "What the music does during a conversation.",
                            &mut sound.talking,
                            new.talking,
                        ),
                        (
                            "While the game is held",
                            "What it does while a menu holds the game still with World.hold.",
                            &mut sound.held,
                            new.held,
                        ),
                    ] {
                        if fields::setting_row(ui, name, about, *value != new, |ui| {
                            widgets::segmented(ui, name, value, &does);
                        }) {
                            *value = new;
                        }
                    }
                    fields::section_caps(ui, "Hearing");
                    if fields::setting_row(
                        ui,
                        "Heard up to",
                        "How far off a sound in the world fades to nothing, in widths of the view.",
                        sound.heard != new.heard,
                        |ui| {
                            let number = Number {
                                range: 0.1..=10.0,
                                decimals: 1,
                                unit: " views",
                                ..Number::default()
                            };
                            fields::number_box(
                                ui,
                                "Heard up to",
                                &mut sound.heard,
                                &number,
                                f32::INFINITY,
                            );
                        },
                    ) {
                        sound.heard = new.heard;
                    }
                    if fields::setting_row(
                        ui,
                        "Speakers",
                        "Stereo has left and right; Mono plays both the same, for one speaker or one ear.",
                        sound.mono != new.mono,
                        |ui| {
                            let choices = [(false, "Stereo"), (true, "Mono")];
                            widgets::segmented(ui, "Speakers", &mut sound.mono, &choices);
                        },
                    ) {
                        sound.mono = new.mono;
                    }
                    output_rows(ui, &mut sound);
                    fields::tip_line_in(
                        ui,
                        "Changes are heard at once while the game plays.",
                        colour::TEXT_META,
                    );
                });
        });
        if sound != before
            && let Some(project) = &mut self.project
        {
            project.file.sound = sound;
        }
        // Written once a slider is let go, not on each step of a drag.
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        self.sound_unkept |= sound != before;
        if settled && std::mem::take(&mut self.sound_unkept) {
            self.keep_game_sound();
        }
        if make {
            self.make_options_screen();
        }
    }

    /// Writes the sound settings to the project file.
    fn keep_game_sound(&mut self) {
        if let Some(project) = &mut self.project
            && let Err(why) = project.save()
        {
            self.message = Some(format!("Couldn't keep the sound settings: {why}"));
        }
    }

    /// Makes the options screen and its code in the project, or opens the
    /// one there is.
    pub(super) fn make_options_screen(&mut self) {
        let screens = self.home_folder(crate::library::Kind::Screen);
        let code = self.home_folder(crate::library::Kind::Code);
        let Some(library) = &mut self.library else {
            return;
        };
        let place = |folder: &str, name: String| {
            if folder.is_empty() {
                name
            } else {
                format!("{folder}/{name}")
            }
        };
        let screen = place(&screens, format!("{OPTIONS}.{}", game::screens::EXTENSION));
        let files = [
            (screen.clone(), game::screens::write(&options_screen())),
            (place(&code, format!("{OPTIONS_CODE}.cas")), options_code()),
        ];
        let mut made = 0;
        for (path, text) in files {
            let full = library.root().join(&path);
            if full.exists() {
                continue;
            }
            if let Err(why) = crate::files::write_whole(&full, text) {
                self.message = Some(format!("Couldn't make {path}: {why}"));
                return;
            }
            made += 1;
        }
        library.rescan();
        self.open_screen(&screen);
        self.message = Some(if made == 0 {
            "The options screen is made already: here it is".to_string()
        } else {
            format!("Made the options screen: {OPTIONS_CODE}.open() shows it")
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::sounds::tests::sounding;

    #[test]
    fn the_ready_made_options_screen_and_its_code_have_no_mistakes() {
        let (mut editor, inside) = sounding("options", &[]);
        editor.make_options_screen();
        let checked = crate::code::check(&editor.code_input());
        assert!(checked.mistakes.is_empty(), "{:?}", checked.mistakes);
        // Everything in it is inside its box.
        let screen = options_screen();
        let tall = screen.elements[0].size[1];
        assert!(
            screen.elements[1..]
                .iter()
                .all(|e| e.offset[1] + e.size[1] <= tall)
        );
        let library = editor.library.as_ref().unwrap();
        assert!(
            library
                .entries()
                .iter()
                .any(|e| e.name() == "Options.cscreen")
        );
        // Asked for again, what's been changed since is left alone.
        let code = library.root().join("OptionsScreen.cas");
        let code = if code.exists() {
            code
        } else {
            library.root().join("code/OptionsScreen.cas")
        };
        std::fs::write(&code, "-- mine\n").unwrap();
        editor.make_options_screen();
        assert_eq!(std::fs::read_to_string(&code).unwrap(), "-- mine\n");
        let _ = std::fs::remove_dir_all(inside);
    }

    #[test]
    fn sound_settings_are_kept_in_the_project_and_within_reason() {
        let (mut editor, inside) = sounding("settings", &[]);
        assert_eq!(editor.game_sound(), GameSound::default());
        let project = editor.project.as_mut().unwrap();
        project.file.sound = GameSound {
            music: 7.0,
            heard: f32::NAN,
            mono: true,
            ..GameSound::default()
        };
        let sound = editor.game_sound();
        assert_eq!((sound.music, sound.heard, sound.mono), (1.0, 1.0, true));
        let _ = std::fs::remove_dir_all(inside);
    }
}
