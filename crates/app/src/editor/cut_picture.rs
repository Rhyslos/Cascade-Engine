//! Cutting a picture into pieces, the parts a sprite sheet's page
//! (`sheet_page.rs`) is made of: the picture, cut either by a grid (each cell's size, where the first
//! starts, the gap between cells), named in reading order from a start
//! game code can use (`Knight1`, `Knight2`…, the start made from the
//! picture's name) and leaving out empty cells, or by hand: a box drawn
//! round each piece, for pieces of different sizes. A click picks a piece,
//! and its name can be changed; names game code can't use (from before)
//! can be made usable at once. Keep puts the pieces in the picture's
//! sidecar, renaming any renamed piece wherever it's shown
//! (`piece_names.rs`); a look can then show one piece instead of the whole
//! picture.

use super::piece_names::{self, Renames};
use crate::library::{Grid, MOST_PIECES, Piece};
use crate::ui::fields;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Stroke, vec2};
use std::collections::BTreeMap;

/// A picture being cut, while the pop-up is open.
pub(super) struct Cutting {
    /// The picture's name without its extension (each piece is named
    /// after it).
    pub(super) stem: String,
    /// The picture, to draw and to tell which cells are empty.
    pub(super) picture: image::RgbaImage,
    pub(super) texture: egui::TextureHandle,
    /// The grid as set so far.
    pub(super) grid: Grid,
    /// Whether cells with nothing in them are left out.
    pub(super) skip_empty: bool,
    /// Whether the pieces are drawn by hand rather than cut by the grid.
    pub(super) by_hand: bool,
    /// The pieces drawn by hand so far.
    pub(super) boxes: Vec<Piece>,
    /// What the grid's pieces' names start with, followed by their number.
    pub(super) prefix: String,
    /// Grid pieces given names of their own, by their box.
    pub(super) renamed: BTreeMap<[u32; 4], String>,
    /// The grid's piece picked, by its box, to rename.
    pub(super) picked_cell: Option<[u32; 4]>,
    /// The picked piece's name as it's being typed, and the box it's for.
    pub(super) naming: Option<([u32; 4], String)>,
    /// The box picked, to remove.
    pub(super) picked: Option<usize>,
    /// Where in the picture a box being drawn started, in pixels.
    drawing: Option<[u32; 2]>,
    /// A box or a grid line being dragged.
    held: Option<Held>,
    /// How the picture is looked at over its fit: moved and zoomed.
    pub(super) look: crate::ui::look_around::Look,
    /// Whether boxes drawn by hand snap to the grid's cells.
    pub(super) snap_to_grid: bool,
}

impl Cutting {
    /// `picture` (shown by `texture`, named `stem`) ready to cut by a
    /// grid fitted to it, its pieces' names starting with `prefix`.
    pub(super) fn new(
        stem: &str,
        picture: image::RgbaImage,
        texture: egui::TextureHandle,
        prefix: String,
    ) -> Self {
        let grid = first_grid([picture.width(), picture.height()]);
        Self {
            stem: stem.to_string(),
            picture,
            texture,
            grid,
            skip_empty: true,
            by_hand: false,
            boxes: Vec::new(),
            prefix,
            renamed: BTreeMap::new(),
            picked_cell: None,
            naming: None,
            picked: None,
            drawing: None,
            held: None,
            look: crate::ui::look_around::Look::default(),
            snap_to_grid: false,
        }
    }
}

/// The picture, as large as fits on the board in whole steps, with the
/// pieces outlined over it (the picked box brighter). Where the picture
/// is drawn, and how many points a pixel takes.
pub(super) fn draw_board(
    ui: &egui::Ui,
    board: Rect,
    cutting: &Cutting,
    pieces: &[Piece],
) -> (Rect, f32) {
    let painter = ui.painter().with_clip_rect(board);
    painter.rect_filled(
        board,
        egui::CornerRadius::same(size::radius::TAB),
        colour::VIEWPORT,
    );
    let (w, h) = (
        cutting.picture.width() as f32,
        cutting.picture.height() as f32,
    );
    let fit = ((board.width() - 16.0) / w).min((board.height() - 16.0) / h);
    let fit = if fit >= 1.0 { fit.floor() } else { fit };
    let fitted = Rect::from_center_size(board.center(), vec2(w, h) * fit);
    let shown = cutting.look.rect(board, fitted);
    let zoom = fit * cutting.look.zoom;
    // Drawn within the board, however far it's zoomed in.
    painter.image(
        cutting.texture.id(),
        shown,
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    let line = Stroke::new(size::LINE, colour::ACCENT);
    for (n, piece) in pieces.iter().enumerate() {
        let rect = piece_rect(shown, zoom, piece);
        let picked = if cutting.by_hand {
            cutting.picked == Some(n)
        } else {
            cutting.picked_cell == Some(piece.rect())
        };
        if picked {
            painter.rect_filled(
                rect,
                0.0,
                crate::ui::theme::mix(colour::ACCENT, colour::VIEWPORT, 0.25).gamma_multiply(0.6),
            );
        }
        let stroke = if picked {
            Stroke::new(2.0, colour::TEXT_EMPHASIS)
        } else {
            line
        };
        painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
    }
    let count = format!(
        "{} × {} px",
        cutting.picture.width(),
        cutting.picture.height()
    );
    let corner = Rect::from_min_size(board.min + vec2(8.0, 4.0), vec2(board.width(), 16.0));
    widgets::words(
        ui,
        corner,
        egui::Align2::LEFT_CENTER,
        &count,
        text::small(),
        colour::TEXT_META,
    );
    (shown, zoom)
}

/// Where `piece` is drawn on the board.
pub(super) fn piece_rect(shown: Rect, zoom: f32, piece: &Piece) -> Rect {
    Rect::from_min_size(
        shown.min + vec2(piece.x as f32, piece.y as f32) * zoom,
        vec2(piece.w as f32, piece.h as f32) * zoom,
    )
}

/// The picture's pixel under board point `at`, kept inside the picture;
/// `corner` rounds to the nearest pixel edge instead (for a box's far
/// corner).
fn pixel_at(shown: Rect, zoom: f32, size: [u32; 2], at: egui::Pos2, corner: bool) -> [u32; 2] {
    let along = (at - shown.min) / zoom.max(f32::EPSILON);
    let round = |v: f32, most: u32| {
        let v = if corner { v.round() } else { v.floor() };
        (v.max(0.0) as u32).min(most)
    };
    [round(along.x, size[0]), round(along.y, size[1])]
}

/// The box from pixel `a` to pixel `b`, both inside it: left, top, width,
/// height.
pub(super) fn box_between(a: [u32; 2], b: [u32; 2]) -> [u32; 4] {
    let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
    let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
    [x0, y0, x1 - x0 + 1, y1 - y0 + 1]
}

/// The next piece name not taken: `Knight1`, `Knight2`…
pub(super) fn next_name(boxes: &[Piece], prefix: &str) -> String {
    let mut n = boxes.len() + 1;
    loop {
        let name = format!("{prefix}{n}");
        if !boxes.iter().any(|b| b.name == name) {
            return name;
        }
        n += 1;
    }
}

/// Drawing boxes by hand on the board: a drag draws one, a click picks
/// one, Delete removes the picked.
pub(super) fn draw_by_hand(
    ui: &egui::Ui,
    response: &egui::Response,
    shown: Rect,
    zoom: f32,
    cutting: &mut Cutting,
    has_keys: bool,
) {
    let size = [cutting.picture.width(), cutting.picture.height()];
    if size[0] == 0 || size[1] == 0 {
        return;
    }
    let last = [size[0] - 1, size[1] - 1];
    let box_under = |at: egui::Pos2| {
        cutting
            .boxes
            .iter()
            .rposition(|piece| piece_rect(shown, zoom, piece).contains(at))
    };
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        cutting.picked = box_under(at);
    }
    // The picked box's edge or corner under the pointer, to resize it.
    let edge_under = |at: egui::Pos2| {
        let n = cutting.picked?;
        edges_at(piece_rect(shown, zoom, cutting.boxes.get(n)?), at).map(|edges| (n, edges))
    };
    if let Some(at) = response.hover_pos()
        && cutting.held.is_none()
        && cutting.drawing.is_none()
    {
        if let Some((_, edges)) = edge_under(at) {
            ui.ctx().set_cursor_icon(edges_cursor(edges));
        } else if box_under(at).is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
        }
    }
    // A press on the picked box's edge resizes it, on a box moves it, and
    // anywhere else draws a new one.
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        let held = edge_under(at).or_else(|| box_under(at).map(|n| (n, [0, 0])));
        if let Some((n, edges)) = held {
            cutting.picked = Some(n);
            cutting.held = Some(Held::Box {
                n,
                edges,
                before: cutting.boxes[n].rect(),
                from: at,
            });
        } else {
            cutting.drawing = Some(pixel_at(shown, zoom, last, at, false));
        }
    }
    if let Some(Held::Box {
        n,
        edges,
        before,
        from,
    }) = cutting.held
    {
        ui.ctx().set_cursor_icon(edges_cursor(edges));
        if let Some(now) = ui.input(|i| i.pointer.latest_pos())
            && let Some(piece) = cutting.boxes.get_mut(n)
        {
            let moved = (now - from) / zoom.max(f32::EPSILON);
            let moved = [moved.x.round() as i64, moved.y.round() as i64];
            let rect = box_moved(before, edges, moved, size);
            [piece.x, piece.y, piece.w, piece.h] = if cutting.snap_to_grid {
                snapped(rect, &cutting.grid, size)
            } else {
                rect
            };
        }
        if !response.dragged() {
            cutting.held = None;
        }
    }
    if let (Some(from), Some(now)) = (cutting.drawing, ui.input(|i| i.pointer.latest_pos())) {
        let to = pixel_at(shown, zoom, last, now, false);
        let rect = box_between(from, to);
        let [x, y, w, h] = if cutting.snap_to_grid {
            snapped(rect, &cutting.grid, size)
        } else {
            rect
        };
        let ghost = piece_rect(
            shown,
            zoom,
            &Piece {
                name: String::new(),
                x,
                y,
                w,
                h,
            },
        );
        ui.painter().rect_stroke(
            ghost,
            0.0,
            Stroke::new(1.5, colour::TEXT_EMPHASIS),
            egui::StrokeKind::Inside,
        );
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            if cutting.boxes.len() < MOST_PIECES {
                let name = next_name(&cutting.boxes, &cutting.prefix);
                cutting.boxes.push(Piece { name, x, y, w, h });
                cutting.picked = Some(cutting.boxes.len() - 1);
            }
            cutting.drawing = None;
        }
    }
    if has_keys && widgets::delete_pressed(ui) {
        remove_picked(cutting);
    }
}

/// `rect` (left, top, width, height in pixels) grown out to the edges of
/// the grid's cells it touches, kept inside a picture `size` big: a box
/// snapped to the grid covers whole cells.
pub(super) fn snapped(rect: [u32; 4], grid: &Grid, size: [u32; 2]) -> [u32; 4] {
    let axis = |at: u32, long: u32, n: usize| {
        let cell = u64::from(grid.cell[n].max(1));
        let step = cell + u64::from(grid.gap[n]);
        let offset = u64::from(grid.offset[n]);
        let (at, end) = (u64::from(at), u64::from(at) + u64::from(long.max(1)));
        // The cells the box touches, from the first to the last.
        let first = at.saturating_sub(offset) / step;
        let last = end.saturating_sub(1).saturating_sub(offset) / step;
        let start = (offset + first * step).min(u64::from(size[n]).saturating_sub(1));
        let stop = (offset + last * step + cell)
            .min(u64::from(size[n]))
            .max(start + 1);
        (start as u32, (stop - start) as u32)
    };
    let (x, w) = axis(rect[0], rect[2], 0);
    let (y, h) = axis(rect[1], rect[3], 1);
    [x, y, w, h]
}

/// What's being dragged on the board.
#[derive(Debug, Clone, Copy)]
enum Held {
    /// A box drawn by hand, `n`: by the `edges` it's held at (as
    /// `box_moved` takes them), with its box and the board point as the
    /// drag began.
    Box {
        n: usize,
        edges: [i8; 2],
        before: [u32; 4],
        from: egui::Pos2,
    },
    /// The grid, by one of its lines or its start point.
    Grid(GridHold),
}

/// How near the pointer must be to an edge or line, in board points.
const REACH: f32 = 5.0;

/// Which edges of a box drawn at `rect` are within reach of `at`: across
/// (-1 left, 1 right, 0 neither) and down (-1 top, 1 bottom); none when
/// neither is.
fn edges_at(rect: Rect, at: egui::Pos2) -> Option<[i8; 2]> {
    if !rect.expand(REACH).contains(at) {
        return None;
    }
    let near = |p: f32, low: f32, high: f32| {
        if (p - low).abs() <= REACH {
            -1
        } else if (p - high).abs() <= REACH {
            1
        } else {
            0
        }
    };
    let edges = [
        near(at.x, rect.left(), rect.right()),
        near(at.y, rect.top(), rect.bottom()),
    ];
    (edges != [0, 0]).then_some(edges)
}

/// The pointer's look for holding `edges` (none: moving the whole box).
fn edges_cursor(edges: [i8; 2]) -> egui::CursorIcon {
    match edges {
        [0, 0] => egui::CursorIcon::Move,
        [_, 0] => egui::CursorIcon::ResizeHorizontal,
        [0, _] => egui::CursorIcon::ResizeVertical,
        [a, b] if a == b => egui::CursorIcon::ResizeNwSe,
        _ => egui::CursorIcon::ResizeNeSw,
    }
}

/// A box (`before`: left, top, width, height) held by `edges` and moved
/// `moved` pixels, in a picture `size` pixels: held by no edge it moves
/// whole, staying inside the picture; by an edge, that edge moves, at
/// least a pixel from the opposite one and inside the picture.
fn box_moved(before: [u32; 4], edges: [i8; 2], moved: [i64; 2], size: [u32; 2]) -> [u32; 4] {
    let mut out = before;
    for way in 0..2 {
        let (start, length, most) = (
            i64::from(before[way]),
            i64::from(before[way + 2]),
            i64::from(size[way]),
        );
        let (start, length) = match edges {
            [0, 0] => (
                (start + moved[way]).clamp(0, (most - length).max(0)),
                length,
            ),
            _ => match edges[way] {
                -1 => {
                    let end = start + length;
                    let new = (start + moved[way]).clamp(0, end - 1);
                    (new, end - new)
                }
                1 => (start, (length + moved[way]).clamp(1, (most - start).max(1))),
                _ => (start, length),
            },
        };
        out[way] = start as u32;
        out[way + 2] = length as u32;
    }
    out
}

/// What of the grid is held: its start point, or a line across or down,
/// counted along that way: `Start(k)` the left (or top) of cell `k`,
/// `End(k)` its right (or bottom).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GridHold {
    Start,
    Line { way: usize, line: Line },
}

/// A grid line along one way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Start(u32),
    End(u32),
}

/// The part of `grid`, on a picture `size` pixels, within `reach` pixels
/// of pixel point `at`: its start point first, then the nearest line.
fn grid_hold_at(grid: &Grid, size: [u32; 2], at: [f32; 2], reach: f32) -> Option<GridHold> {
    let off = grid.offset.map(|v| v as f32);
    if (at[0] - off[0]).abs() <= reach && (at[1] - off[1]).abs() <= reach {
        return Some(GridHold::Start);
    }
    let mut best: Option<(f32, GridHold)> = None;
    for way in 0..2 {
        let (cell, gap) = (grid.cell[way].max(1) as f32, grid.gap[way] as f32);
        let mut k = 0u32;
        loop {
            let start = off[way] + k as f32 * (cell + gap);
            if start > size[way] as f32 + reach || k > MOST_PIECES as u32 {
                break;
            }
            for (x, line) in [(start, Line::Start(k)), (start + cell, Line::End(k))] {
                let far = (at[way] - x).abs();
                if far <= reach && best.is_none_or(|(b, _)| far < b) {
                    best = Some((far, GridHold::Line { way, line }));
                }
            }
            k += 1;
        }
    }
    best.map(|(_, hold)| hold)
}

/// `grid` with `hold` dragged to pixel point `to`: the start point or the
/// first line moves the start; another line sizes the cells so it lands
/// there (at least a pixel).
fn grid_dragged(grid: Grid, hold: GridHold, to: [f32; 2]) -> Grid {
    let mut grid = grid;
    let whole = |v: f32| v.round().max(0.0) as u32;
    match hold {
        GridHold::Start => grid.offset = to.map(whole),
        GridHold::Line {
            way,
            line: Line::Start(0),
        } => grid.offset[way] = whole(to[way]),
        GridHold::Line { way, line } => {
            let (off, gap) = (grid.offset[way] as f32, grid.gap[way] as f32);
            let cell = match line {
                Line::Start(k) => (to[way] - off) / k as f32 - gap,
                Line::End(k) => (to[way] - off - k as f32 * gap) / (k as f32 + 1.0),
            };
            grid.cell[way] = whole(cell).max(1);
        }
    }
    grid
}

/// Dragging the grid's start point or its lines on the board; the start
/// point is drawn as a small ring.
pub(super) fn drag_grid(
    ui: &egui::Ui,
    response: &egui::Response,
    shown: Rect,
    zoom: f32,
    cutting: &mut Cutting,
) {
    let size = [cutting.picture.width(), cutting.picture.height()];
    let zoom = zoom.max(f32::EPSILON);
    let pixels = |at: egui::Pos2| {
        let along = (at - shown.min) / zoom;
        [along.x, along.y]
    };
    let reach = REACH / zoom;
    let start =
        shown.min + vec2(cutting.grid.offset[0] as f32, cutting.grid.offset[1] as f32) * zoom;
    ui.painter().with_clip_rect(response.rect).circle(
        start,
        4.0,
        colour::VIEWPORT,
        Stroke::new(2.0, colour::TEXT_EMPHASIS),
    );
    let cursor = |hold: GridHold| match hold {
        GridHold::Start => egui::CursorIcon::Move,
        GridHold::Line { way: 0, .. } => egui::CursorIcon::ResizeHorizontal,
        GridHold::Line { .. } => egui::CursorIcon::ResizeVertical,
    };
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
        && let Some(hold) = grid_hold_at(&cutting.grid, size, pixels(at), reach)
    {
        cutting.held = Some(Held::Grid(hold));
    }
    if let Some(Held::Grid(hold)) = cutting.held {
        ui.ctx().set_cursor_icon(cursor(hold));
        if let Some(now) = ui.input(|i| i.pointer.latest_pos()) {
            cutting.grid = grid_dragged(cutting.grid, hold, pixels(now));
        }
        if !response.dragged() {
            cutting.held = None;
        }
    } else if let Some(at) = response.hover_pos()
        && let Some(hold) = grid_hold_at(&cutting.grid, size, pixels(at), reach)
    {
        ui.ctx().set_cursor_icon(cursor(hold));
    }
}

/// Takes the picked box away.
pub(super) fn remove_picked(cutting: &mut Cutting) {
    if let Some(n) = cutting.picked.take()
        && n < cutting.boxes.len()
    {
        cutting.boxes.remove(n);
    }
}

/// The pieces the picture is marked out into now: the boxes drawn by
/// hand, or the grid's.
pub(super) fn pieces_of(cutting: &Cutting) -> Vec<Piece> {
    if cutting.by_hand {
        return cutting.boxes.clone();
    }
    grid_pieces_of(cutting)
}

/// The pieces the grid cuts the picture into now.
pub(super) fn grid_pieces_of(cutting: &Cutting) -> Vec<Piece> {
    let picture = &cutting.picture;
    let size = [picture.width(), picture.height()];
    let mut pieces = grid_pieces(size, &cutting.grid, &cutting.prefix, |rect| {
        cutting.skip_empty && is_empty(picture, rect)
    });
    for piece in &mut pieces {
        if let Some(name) = cutting.renamed.get(&piece.rect()) {
            piece.name.clone_from(name);
        }
    }
    pieces
}

/// The picked piece's name, to change (Enter or a click elsewhere keeps
/// it, if game code can use it and no other piece has it), and, when some
/// names can't be used by game code, a button making them all usable.
pub(super) fn name_rows(ui: &mut egui::Ui, cutting: &mut Cutting, pieces: &[Piece]) {
    let picked = if cutting.by_hand {
        cutting
            .picked
            .and_then(|n| cutting.boxes.get(n))
            .map(Piece::rect)
    } else {
        cutting
            .picked_cell
            .filter(|r| pieces.iter().any(|p| p.rect() == *r))
    };
    if let Some(rect) = picked {
        let name = pieces
            .iter()
            .find(|p| p.rect() == rect)
            .map(|p| p.name.clone())
            .unwrap_or_default();
        if cutting.naming.as_ref().is_none_or(|(r, _)| *r != rect) {
            cutting.naming = Some((rect, name.clone()));
        }
        let mut keep = None;
        let mut trouble = None;
        if let Some((_, typed)) = &mut cutting.naming {
            fields::row(ui, "Piece's name", |ui| {
                let r = fields::text_box(ui, "Piece's name", typed, &name, f32::INFINITY);
                let others = pieces
                    .iter()
                    .filter(|p| p.rect() != rect)
                    .map(|p| p.name.as_str());
                trouble = piece_names::name_trouble(typed.trim(), others);
                if r.lost_focus() && trouble.is_none() && typed.trim() != name {
                    keep = Some(typed.trim().to_string());
                }
            });
            if let Some(why) = trouble.as_ref().filter(|_| typed.trim() != name) {
                fields::tip_line_in(ui, why, colour::ERROR);
            }
        }
        if let Some(now) = keep {
            set_name(cutting, rect, now);
        }
    } else {
        widgets::label(
            ui,
            "Click a piece to rename it.",
            text::small(),
            colour::TEXT_META,
        );
    }
    let unusable = pieces
        .iter()
        .filter(|p| !piece_names::usable(&p.name))
        .count();
    if unusable > 0 {
        ui.horizontal(|ui| {
            widgets::label(
                ui,
                &match unusable {
                    1 => "1 piece has a name game code can't use.".to_string(),
                    n => format!("{n} pieces have names game code can't use."),
                },
                text::row(),
                colour::WARNING,
            );
            if widgets::plain(ui, "Rename them for code").clicked() {
                make_usable(cutting, pieces);
            }
        });
    }
}

/// Names the piece with box `rect` `name`.
fn set_name(cutting: &mut Cutting, rect: [u32; 4], name: String) {
    if cutting.by_hand {
        if let Some(piece) = cutting.boxes.iter_mut().find(|p| p.rect() == rect) {
            piece.name = name.clone();
        }
    } else {
        cutting.renamed.insert(rect, name.clone());
    }
    cutting.naming = Some((rect, name));
}

/// Gives every piece whose name game code can't use one it can: a grid's
/// own names again (`Knight3`), or for a box drawn by hand its name made
/// usable (`knight hat` is `KnightHat`), numbered if that's taken.
fn make_usable(cutting: &mut Cutting, pieces: &[Piece]) {
    if !piece_names::usable(&format!("{}1", cutting.prefix)) {
        cutting.prefix = piece_names::code_name(&cutting.stem);
    }
    if !cutting.by_hand {
        cutting.renamed.retain(|_, name| piece_names::usable(name));
        cutting.naming = None;
        return;
    }
    let mut taken: Vec<String> = pieces
        .iter()
        .filter(|p| piece_names::usable(&p.name))
        .map(|p| p.name.clone())
        .collect();
    for piece in &mut cutting.boxes {
        if piece_names::usable(&piece.name) {
            continue;
        }
        let start = piece_names::code_name(&piece.name);
        let name = std::iter::once(start.clone())
            .chain((2..).map(|n| format!("{start}{n}")))
            .find(|n| !taken.contains(n) && piece_names::usable(n))
            .unwrap_or_default();
        taken.push(name.clone());
        piece.name = name;
    }
    cutting.naming = None;
}

/// The names that changed from `before` to `after`, the same box keeping
/// its piece: old name to new.
pub(super) fn renames_between(before: &[Piece], after: &[Piece]) -> Renames {
    before
        .iter()
        .filter_map(|old| {
            let new = after.iter().find(|p| p.rect() == old.rect())?;
            (new.name != old.name).then(|| (old.name.clone(), new.name.clone()))
        })
        .collect()
}

/// A grid to start with: 16-pixel cells where the picture is a whole
/// number of them, otherwise the whole picture as one cell.
pub(super) fn first_grid(size: [u32; 2]) -> Grid {
    let cell =
        if size[0].is_multiple_of(16) && size[1].is_multiple_of(16) && size[0] > 0 && size[1] > 0 {
            [16, 16]
        } else {
            [size[0].max(1), size[1].max(1)]
        };
    Grid {
        cell,
        offset: [0, 0],
        gap: [0, 0],
    }
}

/// The pieces `grid` cuts a picture `size` pixels into: every whole cell
/// inside the picture, row by row from the top, named `prefix1`, `prefix2`
/// and on, leaving out those `skip` says to. At most [`MOST_PIECES`] + 1,
/// so too many can be told apart from just enough.
pub(super) fn grid_pieces(
    size: [u32; 2],
    grid: &Grid,
    prefix: &str,
    skip: impl Fn([u32; 4]) -> bool,
) -> Vec<Piece> {
    let [cw, ch] = grid.cell;
    if cw == 0 || ch == 0 {
        return Vec::new();
    }
    let step_x = u64::from(cw) + u64::from(grid.gap[0]);
    let step_y = u64::from(ch) + u64::from(grid.gap[1]);
    let mut pieces = Vec::new();
    let mut y = u64::from(grid.offset[1]);
    while y + u64::from(ch) <= u64::from(size[1]) {
        let mut x = u64::from(grid.offset[0]);
        while x + u64::from(cw) <= u64::from(size[0]) {
            let rect = [x as u32, y as u32, cw, ch];
            if !skip(rect) {
                pieces.push(Piece {
                    name: format!("{prefix}{}", pieces.len() + 1),
                    x: rect[0],
                    y: rect[1],
                    w: cw,
                    h: ch,
                });
                if pieces.len() > MOST_PIECES {
                    return pieces;
                }
            }
            x += step_x;
        }
        y += step_y;
    }
    pieces
}

/// Whether every pixel of `rect` in `picture` is wholly see-through.
pub(super) fn is_empty(picture: &image::RgbaImage, rect: [u32; 4]) -> bool {
    let [x, y, w, h] = rect;
    (y..y.saturating_add(h).min(picture.height())).all(|py| {
        (x..x.saturating_add(w).min(picture.width())).all(|px| picture.get_pixel(px, py).0[3] == 0)
    })
}

#[cfg(test)]
#[path = "cut_picture_tests.rs"]
mod tests;
