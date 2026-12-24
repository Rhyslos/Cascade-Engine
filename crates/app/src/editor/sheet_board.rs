//! Where a sprite sheet's picture is on its page's board: whole, or pulled
//! apart into the named parts of the `.rip` file beside it (`rip.rs`). Each
//! `Place` shows one box of the picture, so the page's tools work in the
//! picture's own pixels either way.

use super::cut_picture::{Cutting, overlap, piece_rect};
use crate::library::Piece;
use crate::rip::Rip;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

/// How the picture is shown, kept from frame to frame.
#[derive(Debug, Default)]
pub(super) struct Apart {
    /// The picture's `.rip` file, when it has one that fits it.
    pub(super) rip: Option<Rip>,
    /// Why the one it has isn't used.
    pub(super) trouble: Option<String>,
    /// Whether the whole picture is shown all the same.
    pub(super) plain: bool,
    held: Held,
}

/// The places the board's tools work in, which stay put while a button is
/// down, wherever the pointer goes.
#[derive(Debug, Clone, Copy, Default)]
struct Held {
    pointer: usize,
    marked: usize,
    grid: usize,
}

impl Apart {
    /// The parts to show, unless the whole picture is.
    pub(super) fn shown(&self) -> Option<&Rip> {
        self.rip.as_ref().filter(|_| !self.plain)
    }
}

/// One box of the picture on the board.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    /// The box: left, top, width, height in the picture's pixels.
    pub(super) area: [u32; 4],
    /// Where the whole picture would be, for its box to be where it is.
    pub(super) shown: Rect,
    /// Screen points a pixel.
    pub(super) zoom: f32,
    /// Where its box is, and the part of that on the board.
    pub(super) rect: Rect,
    pub(super) clip: Rect,
}

impl Place {
    fn new(area: [u32; 4], corner: Pos2, zoom: f32, picture: [u32; 2], board: Rect) -> Self {
        let [x, y, w, h] = area.map(|v| v as f32);
        let whole = vec2(picture[0] as f32, picture[1] as f32) * zoom;
        let rect = Rect::from_min_size(corner, vec2(w, h) * zoom);
        Self {
            area,
            shown: Rect::from_min_size(corner - vec2(x, y) * zoom, whole),
            zoom,
            rect,
            clip: rect.intersect(board),
        }
    }

    /// The picture's pixel at `at`, kept inside the box.
    pub(super) fn pixel(&self, at: Pos2) -> [u32; 2] {
        let along = (at - self.shown.min) / self.zoom.max(f32::EPSILON);
        let [x, y, w, h] = self.area;
        let inside = |v: f32, from: u32, long: u32| {
            (v.floor().max(0.0) as u32).clamp(from, from + long.max(1) - 1)
        };
        [inside(along.x, x, w), inside(along.y, y, h)]
    }

    fn holds(&self, [x, y]: [u32; 2]) -> bool {
        let [left, top, w, h] = self.area;
        x >= left && y >= top && x - left < w && y - top < h
    }
}

/// The board as drawn this frame.
pub(super) struct Board {
    pub(super) zoom: f32,
    pub(super) places: Vec<Place>,
    /// Which of the pieces reach into each place.
    inside: Vec<Vec<usize>>,
    held: Held,
}

impl Board {
    /// The places of `cutting`'s picture, its view's corner drawn at
    /// `corner`, `zoom` points a pixel.
    pub(super) fn new(
        ui: &Ui,
        board: Rect,
        corner: Pos2,
        zoom: f32,
        cutting: &mut Cutting,
        pieces: &[Piece],
    ) -> Self {
        let picture = [cutting.picture.width(), cutting.picture.height()];
        let places: Vec<Place> = match cutting.apart.shown() {
            None => {
                let whole = [0, 0, picture[0], picture[1]];
                vec![Place::new(whole, corner, zoom, picture, board)]
            }
            Some(rip) => rip
                .parts
                .iter()
                .map(|part| {
                    let at = corner + vec2(part.at[0] as f32, part.at[1] as f32) * zoom;
                    Place::new(part.area, at, zoom, picture, board)
                })
                .collect(),
        };
        let held = held_places(ui, &places, cutting);
        cutting.apart.held = held;
        Self {
            zoom,
            inside: pieces_inside(&places, pieces),
            places,
            held,
        }
    }

    /// The place under the pointer, or the nearest to it.
    pub(super) fn pointer(&self) -> Place {
        self.places[self.held.pointer]
    }

    /// The place showing the piece marked alone.
    pub(super) fn marked(&self) -> Place {
        self.places[self.held.marked]
    }

    /// The place showing where the grid starts.
    pub(super) fn grid(&self) -> Place {
        self.places[self.held.grid]
    }

    /// Each place on the board, with those of `pieces` reaching into it.
    pub(super) fn each<'a>(
        &'a self,
        pieces: &'a [Piece],
    ) -> impl Iterator<Item = (Place, impl Iterator<Item = &'a Piece> + Clone)> {
        self.places
            .iter()
            .zip(&self.inside)
            .filter(|(place, _)| place.clip.is_positive())
            .map(|(place, inside)| (*place, inside.iter().map(|n| &pieces[*n])))
    }

    /// How many pieces no place shows.
    pub(super) fn left_out(&self, pieces: &[Piece]) -> usize {
        let mut seen = vec![false; pieces.len()];
        for n in self.inside.iter().flatten() {
            seen[*n] = true;
        }
        seen.iter().filter(|s| !**s).count()
    }
}

fn held_places(ui: &Ui, places: &[Place], cutting: &Cutting) -> Held {
    let was = cutting.apart.held;
    let last = places.len() - 1;
    let was = Held {
        pointer: was.pointer.min(last),
        marked: was.marked.min(last),
        grid: was.grid.min(last),
    };
    let (still, at) = ui.input(|i| {
        let down = i.pointer.any_down() && !i.pointer.any_pressed();
        (down || i.pointer.any_released(), i.pointer.latest_pos())
    });
    if still {
        return was;
    }
    let nearest = |at: Pos2| {
        let far = |n: &usize| places[*n].rect.distance_sq_to_pos(at);
        (0..places.len()).min_by(|a, b| far(a).total_cmp(&far(b)))
    };
    let holding = |pixel: [u32; 2]| places.iter().position(|p| p.holds(pixel));
    let marked = cutting.marked.first().and_then(|rect| {
        holding([rect[0], rect[1]]).or_else(|| places.iter().position(|p| overlap(p.area, *rect)))
    });
    Held {
        pointer: at.and_then(nearest).unwrap_or(was.pointer),
        marked: marked.unwrap_or(0),
        grid: holding(cutting.grid.offset).unwrap_or(0),
    }
}

/// Which of `pieces` reach into each of `places`, looked for among those in
/// the same rows only: a sheet may have thousands of both.
fn pieces_inside(places: &[Place], pieces: &[Piece]) -> Vec<Vec<usize>> {
    if let [_] = places
        && pieces.iter().all(|p| overlap(places[0].area, p.rect()))
    {
        return vec![(0..pieces.len()).collect()];
    }
    const ROW: u32 = 64;
    let rows = |[_, y, _, h]: [u32; 4]| (y / ROW) as usize..=((y + h.max(1) - 1) / ROW) as usize;
    let mut by_row: Vec<Vec<usize>> = Vec::new();
    for (n, piece) in pieces.iter().enumerate() {
        for row in rows(piece.rect()) {
            if by_row.len() <= row {
                by_row.resize(row + 1, Vec::new());
            }
            by_row[row].push(n);
        }
    }
    places
        .iter()
        .map(|place| {
            let mut found: Vec<usize> = rows(place.area)
                .filter_map(|row| by_row.get(row))
                .flatten()
                .copied()
                .filter(|n| overlap(place.area, pieces[*n].rect()))
                .collect();
            found.sort_unstable();
            found.dedup();
            found
        })
        .collect()
}

/// Draws the picture in each of `board`'s places, and round the parts of
/// one pulled apart a frame and, above, their names.
pub(super) fn draw_places(ui: &Ui, room: Rect, board: &Board, cutting: &Cutting) {
    let painter = ui.painter().with_clip_rect(room);
    let [w, h] = [cutting.picture.width(), cutting.picture.height()].map(|v| v as f32);
    for place in &board.places {
        if !place.clip.is_positive() {
            continue;
        }
        let [x, y, pw, ph] = place.area.map(|v| v as f32);
        painter.image(
            cutting.texture.id(),
            place.rect,
            Rect::from_min_max(pos2(x / w, y / h), pos2((x + pw) / w, (y + ph) / h)),
            egui::Color32::WHITE,
        );
    }
    let Some(rip) = cutting.apart.shown() else {
        return;
    };
    // The room kept for a name, less a gap, whatever the zoom.
    let high = rip.label as f32 * board.zoom - 3.0;
    let font = text::row();
    let font = FontId::new(font.size.min(high * 0.8), font.family);
    for (n, (place, part)) in board.places.iter().zip(&rip.parts).enumerate() {
        let frame = Stroke::new(size::LINE, colour::TEXT_META);
        painter.rect_stroke(place.rect.expand(1.0), 0.0, frame, StrokeKind::Outside);
        let foot = place.rect.top() - 3.0;
        if font.size < SMALLEST_NAME || foot < room.top() || foot - high > room.bottom() {
            continue;
        }
        // From where it shows to the next part beside it, or the board's edge.
        let left = place.rect.left().max(room.left() + size::GAP);
        let right = board
            .places
            .iter()
            .enumerate()
            .filter(|(m, other)| {
                *m != n
                    && other.rect.left() > place.rect.left()
                    && other.rect.top() - high < foot
                    && other.rect.bottom() > foot - high
            })
            .map(|(_, other)| other.rect.left() - size::GAP)
            .fold(room.right(), f32::min);
        let above = Rect::from_min_max(pos2(left, foot - high), pos2(right, foot));
        if above.intersects(room) {
            let (name, ink) = (&part.name, colour::TEXT_EMPHASIS);
            widgets::words_cut_by(
                &painter,
                above,
                Align2::LEFT_BOTTOM,
                name,
                font.clone(),
                ink,
            );
        }
    }
}

/// The smallest a part's name is written, in points.
const SMALLEST_NAME: f32 = 6.0;

/// The switch at the board's top right between the parts pulled apart and
/// the whole picture, for a sheet whose picture has a `.rip` file.
pub(super) fn show_switch(ui: &mut Ui, room: Rect, cutting: &mut Cutting) {
    if cutting.apart.rip.is_none() {
        return;
    }
    let corner = room.shrink(size::GAP);
    let mut top = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(corner)
            .layout(egui::Layout::right_to_left(egui::Align::Min)),
    );
    let choices = [(false, "Ripped"), (true, "Plain")];
    if widgets::segmented(&mut top, "Show", &mut cutting.apart.plain, &choices) {
        cutting.fit_again();
        ui.ctx().request_repaint();
    }
}

/// The box `area` of the picture as it's placed in the whole view: moved
/// with the part it's in, or none if no part shows it.
pub(super) fn in_view(rip: &Rip, area: [u32; 4]) -> Option<[u32; 4]> {
    let part = rip.parts.iter().find(|p| overlap(p.area, area))?;
    let moved = |n: usize| (area[n] + part.at[n]).saturating_sub(part.area[n]);
    Some([moved(0), moved(1), area[2], area[3]])
}

/// `piece`'s outline in `place`, cut at the place's edges.
pub(super) fn outline(ui: &Ui, place: &Place, piece: &Piece, picked: bool) {
    let rect = piece_rect(place.shown, place.zoom, piece);
    if !rect.intersects(place.clip) {
        return;
    }
    let painter = ui.painter().with_clip_rect(place.clip);
    if picked {
        let fill = crate::ui::theme::mix(colour::ACCENT, colour::VIEWPORT, 0.25);
        painter.rect_filled(rect, 0.0, fill.gamma_multiply(0.6));
    }
    let stroke = if picked {
        Stroke::new(2.0, colour::TEXT_EMPHASIS)
    } else {
        Stroke::new(size::LINE, colour::ACCENT)
    };
    painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Inside);
}

#[cfg(test)]
#[path = "sheet_board_tests.rs"]
mod tests;
