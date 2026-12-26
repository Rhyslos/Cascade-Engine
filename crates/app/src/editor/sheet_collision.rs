//! A sprite sheet's collision: the Collision card in Properties, whose
//! Off / Edit switch lays a see-through blue over every piece that
//! collides, in its shape (its whole box, or its outline), so what
//! collides and what doesn't is seen at a glance. While editing, the
//! picture only marks pieces (a click, Ctrl + click, a drag), and the
//! card sets their collision for every marked piece at once; the other
//! cards stay.

use super::cut_picture::{Cutting, piece_rect};
use super::sheet_board::Place;
use super::tile_map_page::OpenTileMap;
use crate::library::Piece;
use crate::ui::fields;
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::{self, Rect, Ui, vec2};
use std::sync::Arc;

/// The blue laid over a colliding piece.
fn blue() -> egui::Color32 {
    colour::COLLISION_VIEW.gamma_multiply(0.45)
}

/// The rows of a piece `size` pixels big an `outline` (points in its
/// pixels) covers: for each pixel row, the spans across it inside the
/// shape, as left and right edges, by the even-odd rule at the row's
/// middle.
pub(super) fn outline_rows(outline: &[[f32; 2]], size: [u32; 2]) -> Vec<(u32, Vec<[f32; 2]>)> {
    let mut rows = Vec::new();
    if outline.len() < 3 {
        return rows;
    }
    for row in 0..size[1] {
        let y = row as f32 + 0.5;
        let mut crossings: Vec<f32> = Vec::new();
        for k in 0..outline.len() {
            let [ax, ay] = outline[k];
            let [bx, by] = outline[(k + 1) % outline.len()];
            if (ay <= y) != (by <= y) {
                crossings.push(ax + (y - ay) / (by - ay) * (bx - ax));
            }
        }
        crossings.sort_by(f32::total_cmp);
        let spans: Vec<[f32; 2]> = crossings
            .chunks_exact(2)
            .map(|pair| {
                [
                    pair[0].clamp(0.0, size[0] as f32),
                    pair[1].clamp(0.0, size[0] as f32),
                ]
            })
            .filter(|[a, b]| b > a)
            .collect();
        if !spans.is_empty() {
            rows.push((row, spans));
        }
    }
    rows
}

/// Lays the blue over every piece of `pieces` that collides, as `tiles`
/// says (solid, whole or outlined), in `place` on the board. Pieces out of sight are passed over.
pub(super) fn draw_collision<'a>(
    ui: &Ui,
    place: &Place,
    pieces: impl Iterator<Item = &'a Piece>,
    tiles: Option<&OpenTileMap>,
) {
    let Some(tiles) = tiles else {
        return;
    };
    let (shown, zoom, board) = (place.shown, place.zoom, place.clip);
    let painter = ui.painter().with_clip_rect(board);
    let fill = blue();
    let edge = egui::Stroke::new(1.0, colour::COLLISION_VIEW);
    for piece in pieces {
        let rect = piece_rect(shown, zoom, piece);
        if !rect.intersects(board) {
            continue;
        }
        let Some(tile) = tiles
            .map
            .tiles
            .iter()
            .find(|t| t.part == Some(piece.rect()))
        else {
            continue;
        };
        if !tile.solid {
            if tile.kept_off {
                painter.rect_filled(rect, 0.0, colour::WARNING.gamma_multiply(0.4));
                let edge = egui::Stroke::new(1.0, colour::WARNING);
                painter.rect_stroke(rect, 0.0, edge, egui::StrokeKind::Inside);
            }
            continue;
        }
        if tile.outline.len() < 3 {
            // Of one standing up, only its foot blocks.
            let rect = match tile.stands {
                0 => rect,
                rows => {
                    let foot = f32::from(rows) * tiles.map.cell[1] as f32 * zoom;
                    rect.with_min_y(rect.top().max(rect.bottom() - foot))
                }
            };
            painter.rect_filled(rect, 0.0, fill);
            painter.rect_stroke(rect, 0.0, edge, egui::StrokeKind::Inside);
            continue;
        }
        for outline in tile.outlines() {
            for (row, spans) in outline_rows(outline, [piece.w, piece.h]) {
                for [a, b] in spans {
                    painter.rect_filled(
                        Rect::from_min_max(
                            rect.min + vec2(a * zoom, row as f32 * zoom),
                            rect.min + vec2(b * zoom, (row + 1) as f32 * zoom),
                        ),
                        0.0,
                        fill,
                    );
                }
            }
            let place = |p: &[f32; 2]| rect.min + vec2(p[0], p[1]) * zoom;
            let points: Vec<egui::Pos2> = outline.iter().map(place).collect();
            painter.add(egui::Shape::closed_line(points, edge));
        }
    }
}

/// The places among `open`'s tiles of the marked pieces.
pub(super) fn marked_tiles(cutting: &Cutting, open: &OpenTileMap) -> Vec<usize> {
    open.map
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, t)| t.part.is_some_and(|r| cutting.marked.contains(&r)))
        .map(|(n, _)| n)
        .collect()
}

/// Moves the round shape (a circle or capsule) of the one piece marked
/// alone by a drag that began over it on the board drawn at `shown`,
/// `zoom` screen points a pixel, kept inside its piece. Whether a drag is
/// holding it, so the board's marking leaves that drag alone.
pub(super) fn drag_round(
    ui: &Ui,
    response: &egui::Response,
    shown: Rect,
    zoom: f32,
    cutting: &Cutting,
    open: Option<&mut OpenTileMap>,
) -> bool {
    let held_id = ui.id().with("round shape held");
    let Some(open) = open else {
        return false;
    };
    let [n] = marked_tiles(cutting, open)[..] else {
        return false;
    };
    let Some(tile) = open.map.tiles.get(n) else {
        return false;
    };
    let (Some(round), Some([x, y, w, h])) = (tile.round, tile.part) else {
        return false;
    };
    let corner = shown.min + vec2(x as f32, y as f32) * zoom;
    let spot = Rect::from_center_size(
        corner + vec2(round.centre[0], round.centre[1]) * zoom,
        vec2(round.size[0], round.size[1]) * zoom,
    );
    if spot.contains(
        ui.input(|i| i.pointer.hover_pos())
            .unwrap_or(egui::Pos2::NAN),
    ) || ui.data(|d| d.get_temp::<bool>(held_id)).unwrap_or(false)
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if response.drag_started()
        && ui
            .input(|i| i.pointer.press_origin())
            .is_some_and(|at| spot.contains(at))
    {
        ui.data_mut(|d| d.insert_temp(held_id, true));
    }
    let held = ui.data(|d| d.get_temp::<bool>(held_id)).unwrap_or(false);
    if !held {
        return false;
    }
    if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
        // Its middle under the pointer, on whole or half pixels.
        let local = (at - corner) / zoom.max(f32::EPSILON);
        let mut moved = round;
        moved.centre = [(local.x * 2.0).round() / 2.0, (local.y * 2.0).round() / 2.0];
        let moved = moved.fitted([w as f32, h as f32]);
        if moved != round {
            let mut kept = open.map.tiles.to_vec();
            kept[n].round = Some(moved);
            kept[n].outline = moved.outline();
            open.map.tiles = Arc::new(kept);
        }
    }
    if !response.dragged() || response.drag_stopped() {
        ui.data_mut(|d| d.remove::<bool>(held_id));
    }
    true
}

/// The Collision card, its switch turning editing on and off (`editing`);
/// while editing, the marked pieces' collision, set for all of them at
/// once: Solid, and Trace from picture or Whole cell for each;
/// one marked alone also has its shape's own settings.
pub(super) fn collision_card(
    ui: &mut Ui,
    cutting: &Cutting,
    open: &mut OpenTileMap,
    editing: &mut bool,
    materials: &[String],
) {
    let marked = marked_tiles(cutting, open);
    let on = *editing;
    fields::card_with_switch(ui, "Collision", editing, ["Off", "Edit"], |ui| {
        if !on {
            fields::tip_line(
                ui,
                "Edit shows what collides in blue over the sheet; click pieces to set theirs.",
            );
            return;
        }
        if marked.is_empty() {
            fields::tip_line(
                ui,
                "Blue shows what collides. Click a piece to set its collision, Ctrl + click or drag to set several at once.",
            );
            return;
        }
        let solids = marked.iter().filter(|n| open.map.tiles[**n].solid).count();
        let mixed = solids != 0 && solids != marked.len();
        let mut solid = solids == marked.len();
        let words = match marked.len() {
            1 => "Collides".to_string(),
            n => format!("All {n} collide"),
        };
        let changed = fields::row(ui, "Solid", |ui| {
            let changed = fields::checkbox_of(ui, &words, &mut solid, mixed).changed();
            widgets::label(ui, &words, crate::ui::theme::text::row(), colour::TEXT_BODY);
            changed
        });
        if changed {
            let mut kept = open.map.tiles.to_vec();
            for n in &marked {
                kept[*n].solid = solid;
            }
            open.map.tiles = Arc::new(kept);
        }
        if solid || mixed {
            let above = marked.iter().filter(|n| open.map.tiles[**n].one_way);
            let above = above.count();
            let some = above != 0 && above != marked.len();
            let mut one_way = above == marked.len();
            let changed = fields::row(ui, "One-way", |ui| {
                let words = "Only from above";
                let changed = fields::checkbox_of(ui, words, &mut one_way, some).changed();
                widgets::label(ui, words, crate::ui::theme::text::row(), colour::TEXT_BODY);
                changed
            });
            if changed {
                let mut kept = open.map.tiles.to_vec();
                for n in &marked {
                    kept[*n].one_way = one_way;
                }
                open.map.tiles = Arc::new(kept);
            }
        }
        let first = open.map.tiles[marked[0]].material.clone();
        let same = marked.iter().all(|n| open.map.tiles[*n].material == first);
        let mut material = if same { first } else { String::new() };
        let none = if same { "Its map's own" } else { "Several" };
        if super::materials::material_row(ui, &mut material, materials, none) {
            let mut kept = open.map.tiles.to_vec();
            for n in &marked {
                kept[*n].material.clone_from(&material);
            }
            open.map.tiles = Arc::new(kept);
        }
        let mut strength = open.map.tiles[marked[0]].strength;
        let same = marked
            .iter()
            .all(|n| open.map.tiles[*n].strength == strength);
        let changed = fields::row(ui, "Breaks at", |ui| {
            let number = fields::Number {
                range: 0.0..=f64::from(game::body::HEAVIEST),
                speed: 0.2,
                ..fields::Number::default()
            }
            .unit(" strong")
            .mixed(!same);
            fields::number_box(ui, "Tile breaks at", &mut strength, &number, f32::INFINITY)
                .changed()
        });
        if changed {
            let mut kept = open.map.tiles.to_vec();
            for n in &marked {
                kept[*n].strength = strength;
            }
            open.map.tiles = Arc::new(kept);
        }
        fields::tip_line(
            ui,
            "0 never breaks. Broken out, what's left holding on to nothing comes down.",
        );
        let stopping = marked.iter().filter(|n| open.map.tiles[**n].stops_light);
        let stopping = stopping.count();
        let some = stopping != 0 && stopping != marked.len();
        let mut stops = stopping == marked.len();
        let changed = fields::row(ui, "Light", |ui| {
            let changed = fields::checkbox_of(ui, "Stopped by it", &mut stops, some).changed();
            let words = crate::ui::theme::text::row();
            widgets::label(ui, "Stopped by it", words, colour::TEXT_BODY);
            changed
        });
        if changed {
            let mut kept = open.map.tiles.to_vec();
            for n in &marked {
                kept[*n].stops_light = stops;
            }
            open.map.tiles = Arc::new(kept);
        }
        if !solid && !mixed {
            fields::tip_line(ui, "Walked over: a floor.");
            let off = marked.iter().filter(|n| open.map.tiles[**n].kept_off);
            let off = off.count();
            let mixed = off != 0 && off != marked.len();
            let mut walk = off == 0;
            let changed = fields::row(ui, "Villagers", |ui| {
                let changed = fields::checkbox_of(ui, "Walk on it", &mut walk, mixed).changed();
                let words = crate::ui::theme::text::row();
                widgets::label(ui, "Walk on it", words, colour::TEXT_BODY);
                changed
            });
            if changed {
                let mut kept = open.map.tiles.to_vec();
                for n in &marked {
                    kept[*n].kept_off = !walk;
                }
                open.map.tiles = Arc::new(kept);
            }
            if !walk && !mixed {
                fields::tip_line(
                    ui,
                    "Sent somewhere, they go round it (yellow in the sheet). The player can still cross it.",
                );
            }
            return;
        }
        if let [n] = marked[..] {
            super::tile_map_page::collision_settings(ui, open, n);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if widgets::dashed_button(ui, "Trace each from picture").clicked() {
                open.trace_asked = marked.clone();
            }
            if widgets::dashed_button(ui, "Whole cell, all").clicked() {
                let mut kept = open.map.tiles.to_vec();
                for n in &marked {
                    kept[*n].outline.clear();
                    kept[*n].others.clear();
                    kept[*n].round = None;
                }
                open.map.tiles = Arc::new(kept);
            }
        });
        fields::tip_line(ui, "Pick one piece alone to change its shape's points.");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_s_rows_cover_what_it_holds() {
        // A slope: the bottom left triangle of a 4 × 4 piece.
        let rows = outline_rows(&[[0.0, 4.0], [4.0, 0.0], [4.0, 4.0]], [4, 4]);
        assert_eq!(rows.len(), 4);
        let widths: Vec<f32> = rows.iter().map(|(_, s)| s[0][1] - s[0][0]).collect();
        assert_eq!(widths, vec![0.5, 1.5, 2.5, 3.5], "wider row by row down");
        // Fewer than three points is no shape.
        assert!(outline_rows(&[[0.0, 0.0], [4.0, 4.0]], [4, 4]).is_empty());
        // A U shape has two spans on its open rows.
        let u = [
            [0.0, 0.0],
            [1.0, 0.0],
            [1.0, 3.0],
            [3.0, 3.0],
            [3.0, 0.0],
            [4.0, 0.0],
            [4.0, 4.0],
            [0.0, 4.0],
        ];
        let rows = outline_rows(&u, [4, 4]);
        assert_eq!(rows[0].1.len(), 2);
        assert_eq!(rows[3].1.len(), 1);
    }
}
