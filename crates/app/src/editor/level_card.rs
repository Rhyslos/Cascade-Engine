//! The Level card, while nothing is picked: the screens and music the level
//! starts with.

use super::Editor;
use super::properties::Pending;
use crate::ui::fields::{self, Number};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self};

/// What the Level card's music rows asked for.
#[derive(Debug, Default)]
pub(super) struct MusicRows {
    /// A field still held (being dragged or typed in).
    pub(super) holding: bool,
    /// The path of the sound to hear now, its ▶ pressed.
    pub(super) hear: Option<String>,
}

/// The Level card's Music and Volume rows: the sound looped as the level
/// starts, picked from the project's `sounds` (by name, with its path), and
/// how loud. Changes are noted in `pending`.
pub(super) fn level_music_rows(
    ui: &mut egui::Ui,
    music: &mut Option<game::world::LevelMusic>,
    sounds: &[(String, String)],
    pending: &mut Pending,
) -> MusicRows {
    use game::world::LevelMusic;
    let mut asked = MusicRows::default();
    let mut names: Vec<&str> = vec!["None"];
    names.extend(sounds.iter().map(|(name, _)| name.as_str()));
    let was = music.as_ref().map(|m| m.sound.clone());
    // A sound that's gone from the project still shows, so the level
    // doesn't lose it without being told.
    let gone = was
        .as_deref()
        .filter(|name| !sounds.iter().any(|(n, _)| n == name))
        .map(|name| format!("{name} (missing)"));
    if let Some(gone) = &gone {
        names.push(gone);
    }
    let mut chosen = match &was {
        None => 0,
        Some(name) => sounds
            .iter()
            .position(|(n, _)| n == name)
            .map_or(names.len() - 1, |n| n + 1),
    };
    fields::row(ui, "Music", |ui| {
        let room = ui.available_width() - size::FIELD_H - size::GAP;
        if fields::dropdown(ui, "Music", &mut chosen, &names, room) {
            match chosen {
                0 => {
                    *music = None;
                    pending.step = Some("Take the level's music away".into());
                }
                n if n <= sounds.len() => {
                    let sound = sounds[n - 1].0.clone();
                    let volume = music.as_ref().map_or(1.0, |m| m.volume);
                    pending.step = Some(format!("Play {sound} as the level starts"));
                    *music = Some(LevelMusic { sound, volume });
                }
                _ => {}
            }
        }
        let path = music
            .as_ref()
            .and_then(|m| sounds.iter().find(|(n, _)| *n == m.sound))
            .map(|(_, path)| path.clone());
        let hear = ui.add_enabled_ui(path.is_some(), |ui| {
            fields::icon_button(ui, Icon::Play, "Hear the music")
        });
        if hear.inner.clicked() {
            asked.hear = path;
        }
    });
    if let Some(shown) = music {
        fields::row(ui, "Volume", |ui| {
            let mut volume = f64::from(shown.volume);
            let room = ui.available_width();
            let box_w = size::SLIDER_NUMBER_W.min(room / 2.0);
            let step = || "Change the level music's volume".to_string();
            ui.allocate_ui(egui::vec2(room - box_w - size::GAP, size::FIELD_H), |ui| {
                let r = fields::slider(
                    ui,
                    "Volume",
                    &mut volume,
                    0.0,
                    f64::from(LevelMusic::LOUDEST),
                );
                asked.holding |= pending.note(&r, step);
            });
            let number = Number {
                speed: 0.01,
                range: 0.0..=f64::from(LevelMusic::LOUDEST),
                decimals: 2,
                ..Number::default()
            };
            let r = fields::number_box(ui, "Volume", &mut volume, &number, box_w);
            asked.holding |= pending.note(&r, step);
            shown.volume = volume as f32;
        });
    }
    asked
}

impl Editor {
    /// The level's own settings, while nothing is picked: the screens and
    /// music it starts with, and its code.
    pub(super) fn level_card(&mut self, ui: &mut egui::Ui) {
        if let Some(library) = &self.library {
            let screens: Vec<String> = super::code_cards::screen_files(library)
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            let shown = self.world.screens.clone();
            let sounds = super::code_cards::sound_files(library);
            let mut music = self.world.music.clone();
            let mut music_rows = MusicRows::default();
            let mut change = None;
            let pending = &mut self.pending;
            fields::card(ui, "Level", |ui| {
                widgets::label(
                    ui,
                    "Screens shown as it starts",
                    text::row(),
                    colour::TEXT_LABEL,
                );
                change = super::tags::names_row(
                    ui,
                    &shown,
                    &screens,
                    "+ Screen",
                    "Make one with the Library's New screen",
                    None,
                );
                ui.add_space(size::ROW_GAP);
                music_rows = level_music_rows(ui, &mut music, &sounds, pending);
            });
            if music != self.world.music {
                self.world.music = music;
            }
            if let Some(path) = music_rows.hear {
                self.play_sound_file(&path);
            }
            if !music_rows.holding
                && let Some(step) = self.pending.take()
            {
                self.commit(&step);
                self.message = Some(step);
            }
            if let Some((screen, on)) = change {
                if on {
                    self.world.screens.push(screen.clone());
                } else {
                    self.world.screens.retain(|s| *s != screen);
                }
                let step = if on {
                    format!("Show {screen} as the level starts")
                } else {
                    format!("Don't show {screen} as the level starts")
                };
                self.commit(&step);
                self.message = Some(step);
            }
            self.level_code_cards(ui);
            self.game_code_card(ui);
        }
    }
}
