//! What an animation's frames do, on the Animations page: two rows of cells
//! under the frames, one for sounds and one for moments, where one is chosen
//! or dropped, with a card for each saying how loud or how strong, and a
//! third to tick the frames a trail is on for.

use super::library_panel::Dragged;
use crate::library::Kind;
use crate::ui::fields::{self, Number};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use game::clips::{Clip, FrameMoment, FrameSound, MOST_MOMENTS, MOST_SOUNDS};

/// A cell's height, a row's with the gap over it, and every row's.
const CELL_H: f32 = 18.0;
const ROW_H: f32 = CELL_H + 4.0;
pub(super) const ROWS_H: f32 = ROW_H * 3.0;

/// The project's sounds and moments, each by its key and name.
pub(super) struct Choices {
    pub(super) sounds: Vec<(String, String)>,
    pub(super) moments: Vec<(String, String)>,
}

/// What a row of cells is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plays {
    Sounds,
    Moments,
}

impl Plays {
    const ALL: [Self; 2] = [Self::Sounds, Self::Moments];

    fn title(self) -> &'static str {
        match self {
            Self::Sounds => "Sounds",
            Self::Moments => "Moments",
        }
    }

    /// One of them, as a word.
    fn one(self) -> &'static str {
        match self {
            Self::Sounds => "sound",
            Self::Moments => "moment",
        }
    }

    fn look(self) -> (Icon, Color32) {
        match self {
            Self::Sounds => (Icon::Sound, colour::KIND_SOUND),
            Self::Moments => (Icon::Moment, colour::KIND_MOMENT),
        }
    }

    /// Whether a file of this kind can be dropped on a cell.
    fn takes(self, kind: Kind) -> bool {
        match self {
            Self::Sounds => matches!(kind, Kind::MadeSound | Kind::Sound),
            Self::Moments => kind == Kind::Moment,
        }
    }

    fn choices(self, all: &Choices) -> &[(String, String)] {
        match self {
            Self::Sounds => &all.sounds,
            Self::Moments => &all.moments,
        }
    }

    /// The key of the one on frame `frame` (from 1).
    fn on(self, clip: &Clip, frame: u32) -> Option<String> {
        match self {
            Self::Sounds => clip
                .sounds
                .iter()
                .find(|s| s.frame == frame)
                .map(|s| s.sound.clone()),
            Self::Moments => clip
                .moments
                .iter()
                .find(|m| m.frame == frame)
                .map(|m| m.moment.clone()),
        }
    }

    /// Puts the one with `key` on frame `frame`, in place of what it had,
    /// as loud or as strong.
    fn put(self, clip: &mut Clip, frame: u32, key: &str) {
        let key = key.to_string();
        match self {
            Self::Sounds => {
                if let Some(there) = clip.sounds.iter_mut().find(|s| s.frame == frame) {
                    there.sound = key;
                } else if clip.sounds.len() < MOST_SOUNDS {
                    clip.sounds.push(FrameSound {
                        frame,
                        sound: key,
                        volume: 1.0,
                    });
                    clip.sounds.sort_by_key(|s| s.frame);
                }
            }
            Self::Moments => {
                if let Some(there) = clip.moments.iter_mut().find(|m| m.frame == frame) {
                    there.moment = key;
                } else if clip.moments.len() < MOST_MOMENTS {
                    clip.moments.push(FrameMoment {
                        frame,
                        moment: key,
                        strength: 1.0,
                    });
                    clip.moments.sort_by_key(|m| m.frame);
                }
            }
        }
    }

    /// Takes the one on frame `frame` off.
    fn take(self, clip: &mut Clip, frame: u32) {
        match self {
            Self::Sounds => clip.sounds.retain(|s| s.frame != frame),
            Self::Moments => clip.moments.retain(|m| m.frame != frame),
        }
    }

    /// Each one: its frame, its key, and how loud or strong it is.
    fn each(self, clip: &mut Clip) -> Vec<(u32, String, &mut f32)> {
        match self {
            Self::Sounds => clip
                .sounds
                .iter_mut()
                .map(|s| (s.frame, s.sound.clone(), &mut s.volume))
                .collect(),
            Self::Moments => clip
                .moments
                .iter_mut()
                .map(|m| (m.frame, m.moment.clone(), &mut m.strength))
                .collect(),
        }
    }
}

/// The name of the one with `key` among `choices`: a word for one that's
/// gone.
fn name_of<'a>(choices: &'a [(String, String)], key: &str) -> &'a str {
    choices
        .iter()
        .find(|(k, _)| k == key)
        .map_or("Gone", |(_, name)| name)
}

/// The cells under frame `n`, their top left at `at`.
pub(super) fn cells(ui: &mut Ui, at: egui::Pos2, n: usize, clip: &mut Clip, all: &Choices) {
    for (row, plays) in Plays::ALL.into_iter().enumerate() {
        let at = at + vec2(0.0, row as f32 * ROW_H);
        cell(ui, at, n, clip, plays, plays.choices(all));
    }
    trail_cell(ui, at + vec2(0.0, 2.0 * ROW_H), n, clip);
}

/// The cell that ticks frame `n` for a trail, its top left at `at`.
fn trail_cell(ui: &mut Ui, at: egui::Pos2, n: usize, clip: &mut Clip) {
    let rect = Rect::from_min_size(at, vec2(size::CLIP_FRAME, CELL_H));
    let response = ui.interact(rect, ui.id().with(("frame trail", n)), Sense::click());
    let frame = n as u32 + 1;
    let on = clip.trail.contains(&frame);
    if response.clicked() {
        match on {
            true => clip.trail.retain(|f| *f != frame),
            false => {
                clip.trail.push(frame);
                clip.trail.sort_unstable();
            }
        }
    }
    let fill = match (on, response.hovered()) {
        (true, _) => colour::ACCENT.gamma_multiply(0.6),
        (false, true) => colour::STRONG_LINE,
        (false, false) => colour::HOVER,
    };
    ui.painter().rect_filled(rect, 2.0, fill);
    #[cfg(test)]
    crate::ui::test_window::note(&response, &format!("Trail {n}"));
    response.on_hover_text(
        "Click to turn the trail on as this frame shows: the entity's own, and those of what's on it, such as a sword (+ Component › Trail)",
    );
}

/// The cell under frame `n`, its top left at `at`: what the frame plays, or
/// room for it. A click chooses one from a list; one dragged from the
/// Library is dropped on it.
fn cell(
    ui: &mut Ui,
    at: egui::Pos2,
    n: usize,
    clip: &mut Clip,
    plays: Plays,
    choices: &[(String, String)],
) {
    let (icon, ink) = plays.look();
    let one = plays.one();
    let rect = Rect::from_min_size(at, vec2(size::CLIP_FRAME, CELL_H));
    let response = ui.interact(
        rect,
        ui.id().with(("frame plays", plays.title(), n)),
        Sense::click(),
    );
    let frame = n as u32 + 1;
    let has = plays.on(clip, frame);
    let dropped = egui::DragAndDrop::payload::<Dragged>(ui.ctx())
        .filter(|d| plays.takes(d.kind))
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
            egui::Stroke::new(size::LINE, ink),
            egui::StrokeKind::Inside,
        );
    }
    match &has {
        Some(key) => widgets::words_cut(
            ui,
            rect.shrink2(vec2(4.0, 0.0)),
            Align2::LEFT_CENTER,
            name_of(choices, key),
            text::small(),
            colour::TEXT_PRIMARY,
        ),
        None if lit => icons::icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(size::ICON_SMALL, size::ICON_SMALL)),
            icon,
            colour::TEXT_BODY,
        ),
        None => {}
    }
    if let Some(dragged) = dropped
        && ui.input(|i| i.pointer.any_released())
        && let Some(id) = dragged.id
    {
        egui::DragAndDrop::clear_payload(ui.ctx());
        plays.put(clip, frame, id.as_str());
    }
    #[cfg(test)]
    crate::ui::test_window::note(&response, &format!("{} {n}", plays.title()));
    let hint = match &has {
        Some(key) => format!(
            "{} plays as frame {frame} shows, whichever way it faces",
            name_of(choices, key)
        ),
        None => format!("Choose a {one} for frame {frame}, or drop one here"),
    };
    egui::Popup::menu(&response).show(|ui| {
        ui.set_width(size::FILE_MENU_W);
        ui.spacing_mut().item_spacing.y = 0.0;
        if has.is_some() {
            if widgets::menu_row(ui, &format!("No {one}"), "").clicked() {
                plays.take(clip, frame);
                ui.close();
            }
            widgets::menu_line(ui);
        }
        widgets::popup_list(size::SEARCH_LIST_H).show(ui, |ui| {
            for (key, name) in choices {
                let on = has.as_ref() == Some(key);
                if widgets::menu_row(ui, name, if on { "✓" } else { "" }).clicked() {
                    plays.put(clip, frame, key);
                    ui.close();
                }
            }
            if choices.is_empty() {
                widgets::sentence(
                    ui,
                    &format!("No {one}s in the project yet: File › New {one}… makes one."),
                );
            }
        });
    });
    response.on_hover_text(hint);
}

/// The rows' names, after the frames, their middle left at `at`.
pub(super) fn row_names(ui: &Ui, at: egui::Pos2) {
    let names = Plays::ALL.map(Plays::title).into_iter().chain(["Trail"]);
    for (row, name) in names.enumerate() {
        let at = at + vec2(0.0, row as f32 * ROW_H);
        let room = Rect::from_min_size(at, vec2(size::FIELD_LABEL_W, CELL_H));
        let (font, ink) = (text::small(), colour::TEXT_META);
        widgets::words_cut(ui, room, Align2::LEFT_CENTER, name, font, ink);
    }
}

/// The Sounds and Moments cards: what each frame plays, how loud or strong,
/// and whether the sounds are heard here as it plays.
pub(super) fn cards(ui: &mut Ui, clip: &mut Clip, all: &Choices, heard: &mut bool) {
    for plays in Plays::ALL {
        card(ui, clip, plays, plays.choices(all), heard);
    }
}

fn card(
    ui: &mut Ui,
    clip: &mut Clip,
    plays: Plays,
    choices: &[(String, String)],
    heard: &mut bool,
) {
    fields::card(ui, plays.title(), |ui| {
        let one = plays.one();
        let (how, most) = match plays {
            Plays::Sounds => ("volume", 200.0),
            Plays::Moments => ("strength", f64::from(game::moments::STRONGEST) * 100.0),
        };
        let mut remove = None;
        let each = plays.each(clip);
        let none = each.is_empty();
        for (frame, key, share) in each {
            fields::row(ui, &format!("Frame {frame}"), |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if fields::icon_button(ui, Icon::Close, &format!("Take the {one} off"))
                        .clicked()
                    {
                        remove = Some(frame);
                    }
                    let mut value = f64::from(*share) * 100.0;
                    let number = Number::whole(0.0, most).unit("%");
                    let name = format!("Frame {frame}'s {how}");
                    fields::number_box(ui, &name, &mut value, &number, size::SLIDER_NUMBER_W);
                    *share = (value / 100.0) as f32;
                    let name = name_of(choices, &key);
                    widgets::shortened(ui, name, text::row(), colour::TEXT_PRIMARY);
                });
            });
        }
        if let Some(frame) = remove {
            plays.take(clip, frame);
        }
        match (none, plays) {
            (true, Plays::Sounds) => widgets::sentence(
                ui,
                "None yet: click under a frame to choose one, such as a footstep as the foot lands.",
            ),
            (true, Plays::Moments) => widgets::sentence(
                ui,
                "None yet: click under a frame to choose one, such as a shake as something heavy lands. It's played on whoever is animated.",
            ),
            (false, Plays::Sounds) => {
                fields::checkbox_row(ui, "Hear them here", heard);
            }
            (false, Plays::Moments) => {}
        }
    });
}

/// Where frame `was` (from 0) of a strip goes after `moved` says so: what
/// the frames play follows them, one whose frame is gone going with it.
pub(super) fn follow_frames(clip: &mut Clip, moved: impl Fn(usize) -> Option<usize>) {
    let to = |frame: &mut u32| match moved(frame.saturating_sub(1) as usize) {
        Some(to) => {
            *frame = to as u32 + 1;
            true
        }
        None => false,
    };
    clip.sounds.retain_mut(|s| to(&mut s.frame));
    clip.sounds.sort_by_key(|s| s.frame);
    clip.moments.retain_mut(|m| to(&mut m.frame));
    clip.moments.sort_by_key(|m| m.frame);
    clip.trail.retain_mut(to);
    clip.trail.sort_unstable();
}

/// The place under the frame tile `tile` its cells go, under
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
        Plays::Sounds.put(&mut clip, 3, "k1");
        Plays::Sounds.put(&mut clip, 1, "k1");
        clip.sounds[1].volume = 0.4;
        Plays::Sounds.put(&mut clip, 3, "k2");
        assert_eq!(clip.sounds.len(), 2);
        assert_eq!(
            (clip.sounds[1].sound.as_str(), clip.sounds[1].volume),
            ("k2", 0.4)
        );
    }

    #[test]
    fn sounds_follow_their_frames_when_those_move_or_go() {
        let mut clip = clip();
        Plays::Sounds.put(&mut clip, 1, "first");
        Plays::Sounds.put(&mut clip, 3, "last");
        follow_frames(&mut clip, |n| n.checked_sub(1));
        assert_eq!(clip.sounds.len(), 1);
        assert_eq!(
            (clip.sounds[0].frame, clip.sounds[0].sound.as_str()),
            (2, "last")
        );
        Plays::Moments.put(&mut clip, 1, "shake");
        follow_frames(&mut clip, |n| Some(n + 1));
        assert_eq!((clip.moments[0].frame, clip.sounds[0].frame), (2, 3));
    }

    #[test]
    fn a_sound_is_chosen_from_the_list_under_its_frame() {
        let mut window = Window::new();
        let mut clip = clip();
        let sounds = [("k1".to_string(), "Footstep".to_string())];
        let mut draw =
            |ui: &mut Ui| cell(ui, pos2(20.0, 20.0), 1, &mut clip, Plays::Sounds, &sounds);
        window.frame(vec![], &mut draw);
        let at = window.find("Sounds 1").center();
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

    #[test]
    fn a_click_under_a_frame_turns_its_trail_on_and_off_and_it_follows_its_frame() {
        let mut window = Window::new();
        let clip = std::cell::RefCell::new(clip());
        let mut draw = |ui: &mut Ui| trail_cell(ui, pos2(20.0, 20.0), 1, &mut clip.borrow_mut());
        window.frame(vec![], &mut draw);
        let at = window.find("Trail 1").center();
        click(&mut window, at, &mut draw);
        assert_eq!(clip.borrow().trail, [2]);
        follow_frames(&mut clip.borrow_mut(), |n| Some(n + 1));
        assert_eq!(clip.borrow().trail, [3]);
        clip.borrow_mut().trail = vec![2];
        click(&mut window, at, &mut draw);
        assert!(clip.borrow().trail.is_empty());
    }
}
