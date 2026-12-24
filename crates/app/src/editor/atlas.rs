//! A sprite's Atlas: a pop-up showing its picture whole, where one box is
//! drawn round the shape it should show (`Atlas`, `atlas_dialog`). Kept,
//! the box becomes the look's cut (`Look::cut`): only that part of the
//! picture is drawn, the picture itself loaded once and shared. Nothing new
//! goes into the Library, since the sprite is the file.

use super::Editor;
use super::cut_picture::{Cutting, draw_board, draw_by_hand, pieces_of};
use crate::library::{AssetId, Grid, Piece};
use crate::ui::theme::{colour, size, text};
use crate::ui::{fields, widgets};
use eframe::egui::{self, Align2, Rect, Sense, vec2};
use game::world::EntityId;

/// The name the one box is known by while it's drawn: never seen.
const BOX: &str = "Cut";

/// An Atlas open: the entity whose look is cut, and its picture ready to
/// cut, with at most one box.
pub(super) struct Atlas {
    id: EntityId,
    name: String,
    pub(super) cutting: Cutting,
}

/// How a pop-up's Atlas ended this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    Open,
    Cancel,
    Keep,
    Whole,
}

/// The cut `boxes` make: the one box, if there is one.
fn cut_of(boxes: &[Piece]) -> Option<[u32; 4]> {
    boxes.last().map(Piece::rect)
}

/// Keeps only the newest of `boxes`, picked: a sprite shows one shape, so a
/// new box drawn takes the old one's place.
fn one_box(cutting: &mut Cutting) {
    if cutting.boxes.len() > 1 {
        let newest = cutting.boxes.pop();
        cutting.boxes.clear();
        cutting.boxes.extend(newest);
    }
    cutting.picked = (!cutting.boxes.is_empty()).then_some(0);
}

impl Editor {
    /// Opens the Atlas for entity `id`'s look: its picture whole, its cut
    /// as the box. Says why when the picture can't be read.
    pub(super) fn open_atlas(&mut self, ctx: &egui::Context, id: EntityId) {
        let Some(entity) = self.world.get(id) else {
            return;
        };
        let name = entity.name.clone();
        let Some(look) = entity.look.clone() else {
            return;
        };
        let read = self.library.as_ref().and_then(|library| {
            let entry = AssetId::parse(&look.picture).and_then(|key| library.get(&key))?;
            let picture = super::library_panel::read_picture(&library.pixels_path(entry)).ok()?;
            Some((entry.stem().to_string(), picture))
        });
        let Some((stem, picture)) = read else {
            self.message = Some(format!(
                "{name} has no picture to cut yet: choose its Picture first, then Atlas…"
            ));
            return;
        };
        let texture = ctx.load_texture(
            format!("atlas {stem}"),
            egui::ColorImage::from_rgba_unmultiplied(
                [picture.width() as usize, picture.height() as usize],
                picture.as_raw(),
            ),
            egui::TextureOptions::NEAREST,
        );
        let cell = (self.pixels.per_unit.round() as u32).max(1);
        let mut cutting = Cutting::new(&stem, picture, texture, BOX.to_string());
        cutting.by_hand = true;
        cutting.grid = Grid {
            cell: [cell, cell],
            offset: [0, 0],
            gap: [0, 0],
        };
        if let Some([x, y, w, h]) = look.cut_part() {
            cutting.boxes.push(Piece {
                name: BOX.to_string(),
                x,
                y,
                w,
                h,
            });
            cutting.picked = Some(0);
        }
        self.atlas = Some(Atlas { id, name, cutting });
    }

    /// The Atlas pop-up, while one is open: the picture with the box drawn
    /// on it, snapping, and Whole picture, Cancel and Keep.
    pub(super) fn atlas_dialog(&mut self, ctx: &egui::Context) {
        if let Some(id) = self.atlas_asked.take() {
            self.open_atlas(ctx, id);
        }
        let Some(mut atlas) = self.atlas.take() else {
            return;
        };
        let mut ended = Ended::Open;
        let modal = egui::Modal::new(egui::Id::new("atlas"))
            .frame(widgets::dialog_frame())
            .show(ctx, |ui| {
                ui.set_width(size::DIALOG_W * 1.4);
                ui.spacing_mut().item_spacing.y = size::GAP;
                widgets::label(
                    ui,
                    &format!("{}: the shape it shows", atlas.name),
                    text::card_name(),
                    colour::TEXT_EMPHASIS,
                );
                let cutting = &mut atlas.cutting;
                let (board, response) = ui.allocate_exact_size(
                    vec2(ui.available_width(), size::DIALOG_W * 0.8),
                    Sense::click_and_drag(),
                );
                cutting.look.steer(ui, &response, board, true);
        if crate::ui::look_around::fit_asked(ui, &response) {
            // F: fitted to the board as it is now.
            cutting.settled_fit = None;
        }
                let pieces = pieces_of(cutting);
                let place = draw_board(ui, board, cutting, &pieces).pointer();
                draw_by_hand(ui, &response, place.shown, place.zoom, cutting, true);
                one_box(cutting);
                let said = match cut_of(&cutting.boxes) {
                    Some([x, y, w, h]) => format!("x {x}, y {y} · {w} × {h} px"),
                    None => "Drag a box round the shape; without one, the whole picture".into(),
                };
                widgets::words(
                    ui,
                    Rect::from_min_max(
                        board.left_bottom() + vec2(size::GAP, -size::GAP * 5.0),
                        board.right_bottom() - vec2(size::GAP, size::GAP),
                    ),
                    Align2::LEFT_CENTER,
                    &said,
                    text::small(),
                    colour::TEXT_META,
                );
                let cell = cutting.grid.cell[0];
                ui.horizontal(|ui| {
                    fields::checkbox_words(
                        ui,
                        "Snap to the grid",
                        &format!("Snap to {cell} px"),
                        &mut cutting.snap_to_grid,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::primary(ui, "Keep").clicked() {
                            ended = Ended::Keep;
                        }
                        if widgets::plain(ui, "Cancel").clicked() {
                            ended = Ended::Cancel;
                        }
                        if widgets::plain(ui, "Whole picture")
                            .on_hover_text("Show the whole picture again, uncut")
                            .clicked()
                        {
                            ended = Ended::Whole;
                        }
                    });
                });
                widgets::sentence(
                    ui,
                    "Drag a box round the shape this sprite shows; drag its edges to fit it. The wheel zooms, the middle button drags. Only the part in the box is drawn in the game.",
                );
            });
        if modal.should_close() && ended == Ended::Open {
            ended = Ended::Cancel;
        }
        let cut = match ended {
            Ended::Open => {
                self.atlas = Some(atlas);
                return;
            }
            Ended::Cancel => return,
            Ended::Keep => cut_of(&atlas.cutting.boxes),
            Ended::Whole => None,
        };
        self.set_cut(atlas.id, cut);
    }
}

impl Editor {
    /// Sets entity `id`'s look to show `cut` of its picture (the whole
    /// picture for none), as one undo step, said.
    pub(super) fn set_cut(&mut self, id: EntityId, cut: Option<[u32; 4]>) {
        let Some(entity) = self.world.get_mut(id) else {
            return;
        };
        let name = entity.name.clone();
        let Some(look) = entity.look.as_mut() else {
            return;
        };
        if look.cut_part() == cut {
            return;
        }
        look.set_cut(cut);
        // The cut and a piece both choose a part: the cut is the one now.
        look.piece = None;
        let step = match cut {
            Some(_) => format!("Cut {name}'s picture"),
            None => format!("Show {name}'s whole picture"),
        };
        self.commit(&step);
        self.message = Some(step);
    }
}

#[cfg(test)]
#[path = "atlas_tests.rs"]
mod tests;
