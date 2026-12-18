//! The pills along the view's top, as Solis's: "2D · zoom" (a menu of
//! the zoom's steps) and Show (what's drawn over the level: the grid,
//! every collider) at the left, and the game's state at the right: Idle,
//! or Playing or Paused with the game's time.

use super::Editor;
use super::viewport::game_time;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, CornerRadius, Rect, pos2, vec2};

/// The zoom as Solis shows it: `100%`.
pub(crate) fn zoom_words(zoom: f32) -> String {
    format!("{}%", (zoom * 100.0).round() as i64)
}

impl Editor {
    /// The pills along the view's top, in `area`, the view.
    pub(super) fn view_pills(&mut self, ui: &mut egui::Ui, area: Rect) {
        let inset = size::OVERLAY_INSET;
        let top = area.top() + inset;
        let mut x = area.left() + inset;

        let zoom = format!("2D · {}", zoom_words(self.camera.zoom));
        let spot = pill_at(ui, x, top, &zoom);
        let response = widgets::pill(ui, spot, &zoom, true, false, "zoom pill")
            .on_hover_text("The view's zoom");
        egui::Popup::menu(&response).show(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(size::FILE_MENU_W);
            for step in render::ZOOMS {
                let mark = if step == self.camera.zoom { "✓" } else { "" };
                if widgets::menu_row(ui, &zoom_words(step), mark).clicked() {
                    self.camera.zoom = step;
                    ui.close();
                }
            }
            widgets::menu_line(ui);
            if widgets::menu_row(ui, "Frame what's picked", "F").clicked() {
                self.asked_command = Some(super::Command::Frame);
                ui.close();
            }
        });
        x = spot.right() + size::GAP;

        let show = "Show";
        let spot = pill_at(ui, x, top, show);
        let response = widgets::pill(ui, spot, show, true, false, "show pill")
            .on_hover_text("What's drawn over the level");
        egui::Popup::menu(&response)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(size::FILE_MENU_W);
                for (name, on) in [
                    ("Grid", &mut self.snapping.show_grid),
                    ("Every collider", &mut self.show_colliders),
                    ("Line traces", &mut self.show_traces),
                ] {
                    let mark = if *on { "✓" } else { "" };
                    if widgets::menu_row(ui, name, mark).clicked() {
                        *on = !*on;
                    }
                }
            });
        let mut left_end = spot.right();
        // A picked tile map's grid, shown in the grid's place, hidden and
        // shown again here.
        if self.tile_grid().is_some() {
            let words = "Tile grid";
            let spot = pill_at(ui, left_end + size::GAP, top, words);
            let response = widgets::pill(
                ui,
                spot,
                words,
                false,
                !self.tile_grid_hidden,
                "tile grid pill",
            )
            .on_hover_text(if self.tile_grid_hidden {
                "Show the tile map's grid"
            } else {
                "Hide the tile map's grid, to see the painting without it"
            });
            if response.clicked() {
                self.tile_grid_hidden = !self.tile_grid_hidden;
            }
            left_end = spot.right();
        }

        // The game's state, at the right, in the mono type as Solis's:
        // never over the pills at the left.
        let (state, dot) = if !self.running() {
            ("Idle".to_string(), None)
        } else if self.clock.paused {
            (
                format!("Paused {}", game_time(self.clock.time())),
                Some(colour::WARNING),
            )
        } else {
            (
                format!("Playing {}", game_time(self.clock.time())),
                Some(colour::SUCCESS),
            )
        };
        let dot_w = if dot.is_some() {
            size::STATUS_DOT + size::GAP
        } else {
            0.0
        };
        let width = widgets::width_of(ui, &state, text::mono()) + 2.0 * size::PILL_PAD + dot_w;
        let spot = Rect::from_min_size(
            pos2(area.right() - inset - width, top),
            vec2(width, size::PILL_H),
        );
        if spot.left() > left_end + size::GAP {
            // A click plays, pauses or carries on, as the play strip does.
            let (what, asked) = if !self.running() {
                ("Play", super::Command::Play)
            } else if self.clock.paused {
                ("Carry on", super::Command::Pause)
            } else {
                ("Pause", super::Command::Pause)
            };
            let click = ui
                .interact(spot, egui::Id::new("game state pill"), egui::Sense::click())
                .on_hover_text(what);
            if click.clicked() {
                self.asked_command = Some(asked);
            }
            let painter = ui.painter();
            painter.rect_filled(
                spot,
                CornerRadius::same(size::radius::CONTROL),
                if click.hovered() {
                    colour::HOVER
                } else {
                    colour::PILL
                },
            );
            let mut x = spot.left() + size::PILL_PAD;
            if let Some(dot) = dot {
                painter.circle_filled(
                    pos2(x + size::STATUS_DOT / 2.0, spot.center().y),
                    size::STATUS_DOT / 2.0,
                    dot,
                );
                x += dot_w;
            }
            painter.text(
                pos2(x, spot.center().y),
                Align2::LEFT_CENTER,
                state,
                text::mono(),
                colour::TEXT_BODY,
            );
        }
        self.editing_pill(ui, area);
    }
}

impl Editor {
    /// The Game tab's pill, at its top right: that the game has the mouse
    /// and keys, and how to let go.
    pub(super) fn game_pill(&self, ui: &egui::Ui, area: Rect) {
        // Said as it is: a field typed in elsewhere has the keys until the
        // game is clicked.
        let words = if ui.ctx().text_edit_focused() {
            "Typing outside the game · click the game to give it the mouse and keys"
        } else {
            "The game has the mouse and keys · Shift + Esc to let go"
        };
        hint_pill(ui, area, 0, words);
    }

    /// The level's view while the game runs: that it's for editing, and
    /// how to play again; under the game's state.
    fn editing_pill(&mut self, ui: &egui::Ui, area: Rect) {
        if self.running() && self.game_tab {
            let words = "Editing while it runs · click here or the Game tab to play";
            if let Some(spot) = hint_pill(ui, area, 1, words) {
                // A click brings the Game tab forward, as its tab does.
                if ui
                    .interact(spot, egui::Id::new("editing pill"), egui::Sense::click())
                    .on_hover_text("Play in the Game tab")
                    .clicked()
                {
                    self.show_game();
                }
            }
        }
    }
}

/// A pill of quiet `words` at `area`'s top right, on `row` (0 the top).
fn hint_pill(ui: &egui::Ui, area: Rect, row: usize, words: &str) -> Option<Rect> {
    let inset = size::OVERLAY_INSET;
    let width = widgets::width_of(ui, words, text::row()) + 2.0 * size::PILL_PAD;
    let top = area.top() + inset + row as f32 * (size::PILL_H + size::GAP);
    let spot = Rect::from_min_size(
        pos2(area.right() - inset - width, top),
        vec2(width, size::PILL_H),
    );
    if spot.left() < area.left() + inset {
        return None;
    }
    let painter = ui.painter();
    painter.rect_filled(
        spot,
        CornerRadius::same(size::radius::CONTROL),
        colour::PILL,
    );
    painter.text(
        spot.center(),
        Align2::CENTER_CENTER,
        words,
        text::row(),
        colour::TEXT_BODY,
    );
    Some(spot)
}

/// Where a pill with `words` and a menu's arrow goes, its left edge at `x`.
fn pill_at(ui: &egui::Ui, x: f32, top: f32, words: &str) -> Rect {
    Rect::from_min_size(
        pos2(x, top),
        vec2(widgets::pill_width(ui, words, true), size::PILL_H),
    )
}

#[cfg(test)]
#[path = "view_pills_tests.rs"]
mod tests;
