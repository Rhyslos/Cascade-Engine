//! Sounds on an animation's frames, on the Animations page: a row of cells
//! under the frames, one for each, where a sound is chosen or dropped, and
//! a card for how loud each is.

use super::library_panel::Dragged;
use crate::library::Kind;
use crate::ui::fields::{self, Number};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Sense, Ui, pos2, vec2};
use game::clips::{Clip, FrameSound, MOST_SOUNDS};

/// A cell's height, and the row's with the gap over it.
const CELL_H: f32 = 18.0;
pub(super) const ROW_H: f32 = CELL_H + 4.0;

/// The project's sounds, each by its key and name.
pub(super) type Names = [(String, String)];

/// The name of the sound `key`: words for one that's gone.
fn name_of<'a>(sounds: &'a Names, key: &str) -> &'a str {
    sounds
        .iter()
        .find(|(k, _)| k == key)
        .map_or("Gone", |(_, name)| name)
}

/// Puts the sound `key` on frame `n` (from 0) of `clip`, in place of what it
/// had, as loud.
fn put(clip: &mut Clip, n: usize, key: &str) {
    let frame = n as u32 + 1;
    if let Some(there) = clip.sounds.iter_mut().find(|s| s.frame == frame) {
        there.sound = key.to_string();
    } else if clip.sounds.len() < MOST_SOUNDS {
        clip.sounds.push(FrameSound {
            frame,
            sound: key.to_string(),
            volume: 1.0,
        });
        clip.sounds.sort_by_key(|s| s.frame);
    }
}

/// The cell under frame `n`, its top left at `at`: its sound, or room for
/// one. A click chooses one from a list; a sound dragged from the Library
/// is dropped on it.
pub(super) fn cell(ui: &mut Ui, at: egui::Pos2, n: usize, clip: &mut Clip, sounds: &Names) {
    let rect = Rect::from_min_size(at, vec2(size::CLIP_FRAME, CELL_H));
    let response = ui.interact(rect, ui.id().with(("frame sound", n)), Sense::click());
    let frame = n as u32 + 1;
    let has = clip.sounds.iter().find(|s| s.frame == frame).cloned();
    let dropped = egui::DragAndDrop::payload::<Dragged>(ui.ctx())
        .filter(|d| matches!(d.kind, Kind::MadeSound | Kind::Sound))
        .filter(|_| response.contains_pointer());
    let lit = response.hovered() || dropped.is_some();
    let fill = match (&has, lit) {
        (Some(_), _) => colour::CLASH_FILL,
        (None, true) => colour::STRONG_LINE,
        (None, false) => colour::HOVER,
    };
    ui.painter().rect_filled(rect, 2.0, fill);
    if dropped.is_some() || has.is_some() {
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(size::LINE, colour::KIND_SOUND),
            egui::StrokeKind::Inside,
        );
    }
    match &has {
        Some(sound) => widgets::words_cut(
            ui,
            rect.shrink2(vec2(4.0, 0.0)),
            Align2::LEFT_CENTER,
            name_of(sounds, &sound.sound),
            text::small(),
            colour::TEXT_PRIMARY,
        ),
        None if lit => icons::icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(size::ICON_SMALL, size::ICON_SMALL)),
            Icon::Sound,
            colour::TEXT_BODY,
        ),
        None => {}
    }
    if let Some(dragged) = dropped
        && ui.input(|i| i.pointer.any_released())
        && let Some(id) = dragged.id
    {
        egui::DragAndDrop::clear_payload(ui.ctx());
        put(clip, n, id.as_str());
    }
    #[cfg(test)]
    crate::ui::test_window::note(&response, &format!("Sound {n}"));
    let hint = match &has {
        Some(sound) => format!(
            "{} plays as frame {frame} shows, whichever way it faces",
            name_of(sounds, &sound.sound)
        ),
        None => format!("Choose a sound for frame {frame}, or drop one here"),
    };
    egui::Popup::menu(&response).show(|ui| {
        ui.set_width(size::FILE_MENU_W);
        ui.spacing_mut().item_spacing.y = 0.0;
        if has.is_some() {
            if widgets::menu_row(ui, "No sound", "").clicked() {
                clip.sounds.retain(|s| s.frame != frame);
                ui.close();
            }
            widgets::menu_line(ui);
        }
        widgets::popup_list(size::SEARCH_LIST_H).show(ui, |ui| {
            for (key, name) in sounds {
                let on = has.as_ref().is_some_and(|s| s.sound == *key);
                if widgets::menu_row(ui, name, if on { "✓" } else { "" }).clicked() {
                    put(clip, n, key);
                    ui.close();
                }
            }
            if sounds.is_empty() {
                widgets::sentence(ui, "No sounds in the project yet: New › Sound makes one.");
            }
        });
    });
    response.on_hover_text(hint);
}

/// The row's name, after the frames, its middle left at `at`.
pub(super) fn row_name(ui: &Ui, at: egui::Pos2) {
    let room = Rect::from_min_size(at, vec2(size::FIELD_LABEL_W, CELL_H));
    widgets::words_cut(
        ui,
        room,
        Align2::LEFT_CENTER,
        "Sounds",
        text::small(),
        colour::TEXT_META,
    );
}

/// The Sounds card: each frame's sound, how loud, and whether they're heard
/// here as it plays.
pub(super) fn card(ui: &mut Ui, clip: &mut Clip, sounds: &Names, heard: &mut bool) {
    fields::card(ui, "Sounds", |ui| {
        let mut remove = None;
        for (n, sound) in clip.sounds.iter_mut().enumerate() {
            fields::row(ui, &format!("Frame {}", sound.frame), |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if fields::icon_button(ui, Icon::Close, "Take the sound off").clicked() {
                        remove = Some(n);
                    }
                    let mut volume = f64::from(sound.volume) * 100.0;
                    let number = Number::whole(0.0, 200.0).unit("%");
                    let name = format!("Frame {}'s volume", sound.frame);
                    fields::number_box(ui, &name, &mut volume, &number, size::SLIDER_NUMBER_W);
                    sound.volume = (volume / 100.0) as f32;
                    widgets::shortened(
                        ui,
                        name_of(sounds, &sound.sound),
                        text::row(),
                        colour::TEXT_PRIMARY,
                    );
                });
            });
        }
        if let Some(n) = remove {
            clip.sounds.remove(n);
        }
        if clip.sounds.is_empty() {
            widgets::sentence(
                ui,
                "None yet: click under a frame to choose one, such as a footstep as the foot lands.",
            );
        } else {
            fields::checkbox_row(ui, "Hear them here", heard);
        }
    });
}

/// Where frame `was` (from 0) of a strip goes after `moved` says so: the
/// sounds follow their frames, one whose frame is gone going with it.
pub(super) fn follow_frames(clip: &mut Clip, moved: impl Fn(usize) -> Option<usize>) {
    clip.sounds
        .retain_mut(|s| match moved(s.frame.saturating_sub(1) as usize) {
            Some(to) => {
                s.frame = to as u32 + 1;
                true
            }
            None => false,
        });
    clip.sounds.sort_by_key(|s| s.frame);
}

/// The place under the frame tile `tile` its sound's cell goes, under
/// `bars` of hitbox bars.
pub(super) fn under(tile: Rect, bars: f32) -> egui::Pos2 {
    pos2(tile.left(), tile.bottom() + 2.0 + bars)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, click};

    fn clip() -> Clip {
        Clip::new("Walk", vec!["A".into(), "B".into(), "C".into()])
    }

    #[test]
    fn a_frame_has_one_sound_and_keeps_how_loud_it_is() {
        let mut clip = clip();
        put(&mut clip, 2, "k1");
        put(&mut clip, 0, "k1");
        clip.sounds[1].volume = 0.4;
        put(&mut clip, 2, "k2");
        assert_eq!(clip.sounds.len(), 2);
        assert_eq!(
            (clip.sounds[1].sound.as_str(), clip.sounds[1].volume),
            ("k2", 0.4)
        );
    }

    #[test]
    fn sounds_follow_their_frames_when_those_move_or_go() {
        let mut clip = clip();
        put(&mut clip, 0, "first");
        put(&mut clip, 2, "last");
        follow_frames(&mut clip, |n| n.checked_sub(1));
        assert_eq!(clip.sounds.len(), 1);
        assert_eq!(
            (clip.sounds[0].frame, clip.sounds[0].sound.as_str()),
            (2, "last")
        );
    }

    #[test]
    fn a_sound_is_chosen_from_the_list_under_its_frame() {
        let mut window = Window::new();
        let mut clip = clip();
        let sounds = [("k1".to_string(), "Footstep".to_string())];
        let mut draw = |ui: &mut Ui| cell(ui, pos2(20.0, 20.0), 1, &mut clip, &sounds);
        window.frame(vec![], &mut draw);
        let at = window.find("Sound 1").center();
        click(&mut window, at, &mut draw);
        window.frame(vec![], &mut draw);
        // The list opens under the cell, its first row the only sound.
        click(
            &mut window,
            pos2(at.x + 10.0, 20.0 + CELL_H + 20.0),
            &mut draw,
        );
        assert_eq!(clip.sounds.len(), 1);
        assert_eq!(
            (clip.sounds[0].frame, clip.sounds[0].sound.as_str()),
            (2, "k1")
        );
    }
}
