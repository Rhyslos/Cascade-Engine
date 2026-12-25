//! The bottom panel's Pictures on a screen's page: the project's pictures,
//! and the picked one's pieces to drag onto the screen.

use super::Editor;
use super::screen_page::OpenScreen;
use super::screen_tools::{ScreenTool, pin_near};
use crate::library::{AssetId, Kind};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::{frame, widgets};
use eframe::egui::{self, Align2, Rect, Sense, Ui, pos2, vec2};
use game::screens::{self, Element, Screen, Shows};

/// A picture, or a piece of one, being dragged onto a screen.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DraggedPiece {
    /// The picture's key.
    pub(super) picture: String,
    pub(super) piece: Option<String>,
    /// Its size, in its own pixels.
    pub(super) size: [u32; 2],
    /// What a part made of it is called, if that's free.
    pub(super) name: String,
}

/// A piece's tile, square, and the room for its name under it.
const TILE: f32 = 58.0;
const TILE_NAME_H: f32 = 16.0;
/// How wide the list of pictures is.
const LIST_W: f32 = 180.0;

impl Editor {
    /// The Pictures tab, in `area`.
    pub(super) fn screen_pieces(&mut self, ui: &mut Ui, area: Rect) {
        let pictures: Vec<(String, String)> = self.picture_choices().into_iter().skip(1).collect();
        if pictures.is_empty() {
            let words = "This project has no pictures yet: File › Import… brings some in.";
            frame::empty_note(ui, area, words);
            return;
        }
        let known = |key: &String| pictures.iter().any(|(k, _)| k == key);
        if !self.screen_picture.as_ref().is_some_and(known) {
            self.screen_picture = pictures.first().map(|(key, _)| key.clone());
        }
        let split = area.left() + LIST_W.min(area.width() / 2.0);
        let list = Rect::from_min_max(area.min, pos2(split, area.bottom()));
        let rest = Rect::from_min_max(pos2(split, area.top()), area.max);
        let line = egui::Stroke::new(size::LINE, colour::LINE);
        ui.painter().vline(split, area.y_range(), line);
        let mut column = ui.new_child(egui::UiBuilder::new().max_rect(list));
        egui::ScrollArea::vertical()
            .id_salt("screen pictures")
            .auto_shrink([false, false])
            .show(&mut column, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (key, name) in &pictures {
                    let count = match self.pieces_of(key).len() {
                        0 => String::new(),
                        n => n.to_string(),
                    };
                    let picked = self.screen_picture.as_ref() == Some(key);
                    let icon = Some((Icon::Picture, colour::KIND_PICTURE));
                    let (_, row) = frame::list_row(ui, icon, name, &count, 0, picked);
                    if row.clicked() {
                        self.screen_picture = Some(key.clone());
                    }
                }
            });
        let Some((key, name)) = pictures
            .into_iter()
            .find(|(key, _)| Some(key) == self.screen_picture.as_ref())
        else {
            return;
        };
        let head = Rect::from_min_size(
            rest.min + vec2(size::ROW_PAD, 0.0),
            vec2(rest.width() - 2.0 * size::ROW_PAD, size::TREE_ROW_H),
        );
        let hint = "Drag one onto the screen, or pick one and draw with the picture tool";
        let (left, right) = (Align2::LEFT_CENTER, Align2::RIGHT_CENTER);
        widgets::words_cut(
            ui,
            head,
            left,
            &name,
            text::column_title(),
            colour::TEXT_PRIMARY,
        );
        widgets::words(ui, head, right, hint, text::small(), colour::TEXT_META);
        let grid = Rect::from_min_max(pos2(head.left(), head.bottom()), rest.max);
        let mut grid = ui.new_child(egui::UiBuilder::new().max_rect(grid));
        egui::ScrollArea::vertical()
            .id_salt("screen picture pieces")
            .auto_shrink([false, false])
            .show(&mut grid, |ui| self.piece_tiles(ui, &key, &name));
    }

    /// The pieces of the picture `key`, called `name`, each a tile; the
    /// whole of one that isn't cut.
    fn piece_tiles(&mut self, ui: &mut Ui, key: &str, name: &str) {
        let Some((texture, whole)) =
            AssetId::parse(key).and_then(|id| self.full_texture(ui.ctx(), &id))
        else {
            widgets::sentence(ui, "This picture can't be read.");
            return;
        };
        let mut tiles: Vec<(Option<String>, [u32; 4])> = self
            .pieces_of(key)
            .iter()
            .map(|p| (Some(p.name.clone()), p.rect()))
            .collect();
        if tiles.is_empty() {
            tiles.push((None, [0, 0, whole[0], whole[1]]));
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(size::GAP, size::GAP);
            for (piece, part) in tiles {
                let words = piece.as_deref().unwrap_or(name);
                let wanted = vec2(TILE, TILE + TILE_NAME_H);
                let (spot, response) = ui.allocate_exact_size(wanted, Sense::click_and_drag());
                #[cfg(test)]
                crate::ui::test_window::note(&response, words);
                if !ui.is_rect_visible(spot) {
                    continue;
                }
                let square = Rect::from_min_size(spot.min, vec2(TILE, TILE));
                let this = DraggedPiece {
                    picture: key.to_string(),
                    piece: piece.clone(),
                    size: [part[2], part[3]],
                    name: words.to_string(),
                };
                let picked = self.screen_piece.as_ref() == Some(&this);
                widgets::tile_back(ui, square, picked, response.hovered());
                let room = square.shrink(size::GAP);
                widgets::paint_piece(ui, room, texture, whole, part, false, true);
                let under = Rect::from_min_max(pos2(spot.left(), square.bottom()), spot.max);
                let ink = colour::TEXT_BODY;
                widgets::words_cut(ui, under, Align2::CENTER_CENTER, words, text::small(), ink);
                let response = response.on_hover_text(words);
                if response.drag_started_by(egui::PointerButton::Primary) {
                    egui::DragAndDrop::set_payload(ui.ctx(), this.clone());
                }
                // Picked, it's what the picture tool puts down.
                if response.clicked() {
                    self.screen_piece = Some(this);
                    self.screen_tool = ScreenTool::Picture;
                }
                if response.dragged()
                    && let Some(at) = ui.ctx().pointer_latest_pos()
                {
                    // Carried along with the pointer, over everything.
                    let layer = egui::LayerId::new(egui::Order::Tooltip, response.id);
                    let mut over = ui.new_child(egui::UiBuilder::new().layer_id(layer));
                    over.set_clip_rect(ui.ctx().content_rect());
                    let room = Rect::from_center_size(at, room.size());
                    widgets::paint_piece(&over, room, texture, whole, part, false, true);
                }
            }
        });
    }

    /// What's being dragged over a screen's page, if it's a picture: a
    /// piece from Pictures, or a whole one from the Library.
    pub(super) fn piece_let_go(&mut self, ui: &Ui, over: &egui::Response) -> Option<DraggedPiece> {
        if !ui.input(|i| i.pointer.any_released()) || !over.contains_pointer() {
            return None;
        }
        let ctx = ui.ctx();
        if let Some(piece) = egui::DragAndDrop::take_payload::<DraggedPiece>(ctx) {
            return Some((*piece).clone());
        }
        let file = egui::DragAndDrop::payload::<super::library_panel::Dragged>(ctx)
            .filter(|d| d.kind == Kind::Picture)?;
        egui::DragAndDrop::clear_payload(ctx);
        let id = file.id?;
        let (_, size) = self.full_texture(ctx, &id)?;
        Some(DraggedPiece {
            picture: id.as_str().to_string(),
            piece: None,
            size,
            name: file.name.clone(),
        })
    }
}

impl DraggedPiece {
    /// It as a part of `screen`, as big as its picture.
    pub(super) fn part(&self, screen: &Screen) -> Element {
        let base = if game::bridge::usable_action(&self.name) {
            self.name.as_str()
        } else {
            "Picture"
        };
        let mut element = Element::picture(&screen.free_name(base));
        element.size = self.size.map(|v| v.max(1) as f32);
        element.shows = Shows::Picture {
            picture: self.picture.clone(),
            piece: self.piece.clone(),
        };
        element
    }
}

/// Puts `piece` on the page's screen, `size` big, its middle at `at` (in
/// the screen's pixels), and picks it.
pub(super) fn drop_piece(
    page: &mut OpenScreen,
    piece: &DraggedPiece,
    at: [f32; 2],
    size: [f32; 2],
) {
    if page.screen.elements.len() >= screens::MOST_ELEMENTS {
        return;
    }
    let mut element = piece.part(&page.screen);
    let rect = Rect::from_center_size(at.into(), element.size.into());
    let whole = Rect::from_min_size(egui::Pos2::ZERO, size.into());
    pin_near(&mut element, rect, whole);
    page.screen.elements.push(element);
    page.picked = Some(page.screen.elements.len() - 1);
    page.typed = None;
}
