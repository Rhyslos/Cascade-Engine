//! A sprite sheet's animations, made on its page: New animation, then a
//! click on each piece in turn numbers it as the next frame (a piece may
//! come twice; a right-click on a numbered piece, or Backspace, takes its
//! last frame out, Esc stops), while Properties plays it with its
//! settings (each frame's time, how it plays, where each painted cell
//! starts) and a player to step through it frame by frame either way.
//! Made, it's kept in the folder open with the Animation tag, and a tile
//! map painting with the sheet paints it as one tile that plays
//! (`tile_files.rs`).

use super::cut_picture::{Cutting, piece_rect};
use super::sheet_board::Board;
use crate::library::Piece;
use crate::sheet::{ANIMATION_SPEED, MOST_ANIMATIONS, MOST_FRAMES, SheetAnimation};
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Ui, vec2};
use game::tiles::Plays;

/// An animation being made or changed on the sheet's page.
#[derive(Debug, Clone)]
pub(super) struct Making {
    /// The animation changed, by its place; none for a new one.
    pub(super) editing: Option<usize>,
    /// Its frames so far, by the pieces' boxes, in order.
    pub(super) frames: Vec<[u32; 4]>,
    pub(super) name: String,
    /// Frames a second.
    pub(super) speed: f32,
    pub(super) plays: Plays,
    pub(super) random_start: bool,
    /// The folder it goes in.
    pub(super) folder: String,
    /// Whether the player is playing, when it began (in the ui's time),
    /// and the frame shown while it's stopped.
    playing: bool,
    started: f64,
    at: usize,
    /// Why it can't be made yet.
    said: Option<String>,
}

/// What the card asked for.
pub(super) enum Done {
    Keep,
    Cancel,
}

impl Making {
    /// A new animation for the folder at `folder`, named with the first
    /// name free among `taken` (Animation, Animation2…).
    pub(super) fn new(folder: &str, taken: &[String]) -> Self {
        let name = (1..)
            .map(|n| {
                if n == 1 {
                    "Animation".to_string()
                } else {
                    format!("Animation{n}")
                }
            })
            .find(|n| !taken.contains(n))
            .unwrap_or_default();
        Self {
            editing: None,
            frames: Vec::new(),
            name,
            speed: ANIMATION_SPEED,
            plays: Plays::Loop,
            random_start: false,
            folder: folder.to_string(),
            playing: true,
            started: 0.0,
            at: 0,
            said: None,
        }
    }

    /// Changing the sheet's animation `n`, as it is.
    pub(super) fn of(n: usize, animation: &SheetAnimation) -> Self {
        Self {
            editing: Some(n),
            frames: animation.frames.clone(),
            name: animation.name.clone(),
            speed: animation.speed,
            plays: animation.plays,
            random_start: animation.random_start,
            folder: animation.folder.clone(),
            playing: true,
            started: 0.0,
            at: 0,
            said: None,
        }
    }

    /// The frame shown at `now` (the ui's time), by its place in the
    /// frames.
    pub(super) fn shown(&self, now: f64) -> usize {
        let count = self.frames.len();
        if count == 0 {
            return 0;
        }
        if !self.playing {
            return self.at.min(count - 1);
        }
        let step = ((now - self.started) * f64::from(self.speed))
            .floor()
            .max(0.0) as usize;
        self.plays.frame(step, count)
    }

    /// Adds the piece with box `rect` as the next frame.
    pub(super) fn add(&mut self, rect: [u32; 4]) {
        if self.frames.len() < MOST_FRAMES {
            self.frames.push(rect);
        }
    }

    /// Takes out the last frame showing the piece with box `rect`.
    pub(super) fn take_out(&mut self, rect: [u32; 4]) {
        if let Some(at) = self.frames.iter().rposition(|r| *r == rect) {
            self.frames.remove(at);
        }
    }

    /// The animation as made, or why it can't be yet (and how to fix it):
    /// a name game code can use that no piece or other animation has, and
    /// two frames or more.
    pub(super) fn made(
        &self,
        pieces: &[Piece],
        others: &[SheetAnimation],
    ) -> Result<SheetAnimation, String> {
        if self.frames.len() < 2 {
            return Err(
                "Click two pieces or more on the sheet, in the order they play".to_string(),
            );
        }
        let name = self.name.trim();
        let taken = pieces.iter().map(|p| p.name.as_str()).chain(
            others
                .iter()
                .enumerate()
                .filter(|(n, _)| Some(*n) != self.editing)
                .map(|(_, a)| a.name.as_str()),
        );
        if let Some(why) = super::piece_names::name_trouble(name, taken) {
            return Err(why);
        }
        Ok(SheetAnimation {
            name: name.to_string(),
            frames: self.frames.clone(),
            speed: self.speed,
            plays: self.plays,
            random_start: self.random_start,
            folder: self.folder.clone(),
        })
    }
}

/// Keeps what `making` made in `cutting`: a new animation, or the one it
/// changed. Whether it was kept; when not, `making` says why.
pub(super) fn keep_made(making: &mut Making, cutting: &mut Cutting, pieces: &[Piece]) -> bool {
    match making.made(pieces, &cutting.animations) {
        Ok(animation) => match making.editing {
            Some(n) if n < cutting.animations.len() => {
                cutting.animations[n] = animation;
                true
            }
            _ if cutting.animations.len() >= MOST_ANIMATIONS => {
                making.said = Some(format!(
                    "A sheet holds at most {MOST_ANIMATIONS} animations"
                ));
                false
            }
            _ => {
                cutting.animations.push(animation);
                true
            }
        },
        Err(why) => {
            making.said = Some(why);
            false
        }
    }
}

/// While making: a click on a piece of the board drawn at `shown`
/// (`zoom` points a pixel) adds it as the next frame, a right-click on a
/// numbered one takes its last frame out, Backspace takes the last frame
/// out; each piece shows its frames' numbers. Whether Esc asked to stop.
pub(super) fn pick_on_board(
    ui: &Ui,
    response: &egui::Response,
    board: &Board,
    pieces: &[Piece],
    making: &mut Making,
    has_keys: bool,
) -> bool {
    let under = board.pointer();
    let hit = |at: egui::Pos2| {
        pieces
            .iter()
            .filter(|_| under.clip.contains(at))
            .rfind(|p| piece_rect(under.shown, under.zoom, p).contains(at))
            .map(Piece::rect)
    };
    if response.clicked()
        && let Some(rect) = response.interact_pointer_pos().and_then(hit)
    {
        making.add(rect);
    }
    if response.secondary_clicked()
        && let Some(rect) = response.interact_pointer_pos().and_then(hit)
    {
        making.take_out(rect);
    }
    let (back, stop) = if has_keys && !ui.ctx().text_edit_focused() {
        ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        })
    } else {
        (false, false)
    };
    if back {
        making.frames.pop();
    }
    // Each piece's numbers, in a dot at its top left.
    for (place, piece) in board
        .each(pieces)
        .flat_map(|(place, inside)| inside.map(move |piece| (place, piece)))
    {
        let painter = ui.painter().with_clip_rect(place.clip);
        let numbers: Vec<String> = making
            .frames
            .iter()
            .enumerate()
            .filter(|(_, r)| **r == piece.rect())
            .map(|(n, _)| (n + 1).to_string())
            .collect();
        if numbers.is_empty() {
            continue;
        }
        let rect = piece_rect(place.shown, place.zoom, piece);
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(2.0, colour::ANIMATION),
            egui::StrokeKind::Inside,
        );
        let words = numbers.join(", ");
        let font = text::small();
        let wide = widgets::width_of(ui, &words, font.clone()) + size::GAP * 1.5;
        let tag = Rect::from_min_size(rect.min + vec2(3.0, 3.0), vec2(wide.max(18.0), 18.0));
        painter.rect_filled(tag, 9.0, colour::ANIMATION);
        painter.text(
            tag.center(),
            Align2::CENTER_CENTER,
            words,
            font,
            colour::VIEWPORT,
        );
    }
    stop
}

/// The card making an animation, at the top of Properties: its player
/// (the frame playing, drawn from the sheet's picture, with step back,
/// play or pause and step on), its name, each frame's time, how it plays
/// and where painted cells start, and Cancel and Make (or Keep changes).
pub(super) fn making_card(ui: &mut Ui, making: &mut Making, cutting: &Cutting) -> Option<Done> {
    let mut done = None;
    let title = if making.editing.is_some() {
        "Tile animation"
    } else {
        "New tile animation"
    };
    let count = making.frames.len();
    fields::card_with_note(ui, title, &format!("{count} frames"), |ui| {
        let now = ui.input(|i| i.time);
        if making.started == 0.0 {
            making.started = now;
        }
        let at = making.shown(now);
        ui.horizontal(|ui| {
            let (spot, _) = ui.allocate_exact_size(vec2(72.0, 72.0), egui::Sense::hover());
            widgets::tile_back(ui, spot, false, false);
            if let Some(rect) = making.frames.get(at) {
                let size = [cutting.picture.width(), cutting.picture.height()];
                widgets::paint_piece(
                    ui,
                    spot.shrink(4.0),
                    cutting.texture.id(),
                    size,
                    *rect,
                    false,
                    false,
                );
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let step = |making: &mut Making, by: isize| {
                        if count > 0 {
                            making.at = (at as isize + by).rem_euclid(count as isize) as usize;
                        }
                        making.playing = false;
                    };
                    if fields::icon_button(ui, Icon::StepBack, "A frame back").clicked() {
                        step(making, -1);
                    }
                    let (icon, name) = if making.playing {
                        (Icon::Pause, "Pause")
                    } else {
                        (Icon::Play, "Play")
                    };
                    if fields::icon_button(ui, icon, name).clicked() {
                        if making.playing {
                            making.at = at;
                        } else {
                            making.started = now;
                        }
                        making.playing = !making.playing;
                    }
                    if fields::icon_button(ui, Icon::Step, "A frame on").clicked() {
                        step(making, 1);
                    }
                });
                let words = if count == 0 {
                    "No frames yet".to_string()
                } else {
                    format!("Frame {} of {count}", at + 1)
                };
                widgets::label(ui, &words, text::small(), colour::TEXT_META);
            });
        });
        if making.playing {
            ui.ctx().request_repaint();
        }
        fields::row(ui, "Name", |ui| {
            let was = making.name.clone();
            fields::text_box(
                ui,
                "Animation's name",
                &mut making.name,
                &was,
                f32::INFINITY,
            );
        });
        let mut seconds = 1.0 / f64::from(making.speed.max(f32::EPSILON));
        fields::row(ui, "Each frame", |ui| {
            let number = fields::Number {
                range: 0.02..=5.0,
                speed: 0.01,
                ..fields::Number::default()
            }
            .unit(" s");
            fields::number_box(ui, "Each frame", &mut seconds, &number, f32::INFINITY);
        });
        making.speed = (1.0 / seconds.max(0.02)) as f32;
        fields::row(ui, "Plays", |ui| {
            widgets::segmented(
                ui,
                "Plays",
                &mut making.plays,
                &[
                    (Plays::Loop, "Loop"),
                    (Plays::BackAndForth, "Back and forth"),
                    (Plays::Once, "Once"),
                ],
            );
        });
        fields::row(ui, "Start", |ui| {
            widgets::segmented(
                ui,
                "Start",
                &mut making.random_start,
                &[(false, "Together"), (true, "Random frame")],
            );
        });
        fields::tip_line(
            ui,
            "Click pieces on the sheet in the order they play; a piece can come twice. A right-click on a numbered piece, or Backspace, takes its last frame out.",
        );
        if let Some(why) = &making.said {
            fields::tip_line_in(ui, why, colour::ERROR);
        }
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let keep = if making.editing.is_some() {
                    "Keep changes"
                } else {
                    "Make tile animation"
                };
                if widgets::primary(ui, keep).clicked() {
                    done = Some(Done::Keep);
                }
                if widgets::plain(ui, "Cancel").clicked() {
                    done = Some(Done::Cancel);
                }
            });
        });
    });
    done
}

#[cfg(test)]
#[path = "sheet_animation_tests.rs"]
mod tests;
