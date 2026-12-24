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
use super::sheet_board::{Board, Place, draw_places, in_view, outline};
use crate::library::{Grid, MOST_PIECES, Piece};
use crate::ui::fields;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Stroke, vec2};
use std::collections::BTreeMap;

/// What the grid's own pieces are worked out from: the grid, the start of
/// their names, and whether empty cells are left out.
type GridKey = (Grid, String, bool);

/// The colour behind the picture when Contrast is first ticked: a light
/// grey, against which dark pixel art stands out.
pub(super) const FIRST_BACKDROP: [f32; 4] = [0.8, 0.8, 0.8, 1.0];

/// What's drawn behind the picture on the board: the chosen colour with
/// Contrast ticked, the view's dark grey otherwise.
pub(super) fn backdrop_of(cutting: &Cutting) -> egui::Color32 {
    if !cutting.contrast {
        return colour::VIEWPORT;
    }
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [r, g, b, _] = cutting.backdrop;
    egui::Color32::from_rgb(byte(r), byte(g), byte(b))
}

/// A picture being cut on a sprite sheet's page.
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
    /// The picture's size on screen (screen points a pixel) and where its
    /// fitted box starts from the board's top left, chosen once as it
    /// first shows and again only when F fits it: so a panel growing or
    /// shrinking round the board never zooms the picture.
    pub(super) settled_fit: Option<(f32, egui::Vec2)>,
    /// Whether it's shown pulled apart, as the `.rip` file beside it says.
    pub(super) apart: super::sheet_board::Apart,
    /// Whether boxes drawn by hand snap to the grid's cells.
    pub(super) snap_to_grid: bool,
    /// Cut by grid: pieces of their own beside the grid's cells, drawn
    /// freehand (New cell) or made by joining cells. A grid cell one
    /// covers isn't a piece.
    pub(super) extra: Vec<Piece>,
    /// Cut by grid: the grid's cells taken away, by their box.
    pub(super) removed: std::collections::BTreeSet<[u32; 4]>,
    /// Cut by grid: the pieces marked by a click or a drag, by their box,
    /// to join or take away.
    pub(super) marked: std::collections::BTreeSet<[u32; 4]>,
    /// Cut by grid: whether the next drag draws a new cell (New cell).
    pub(super) new_cell: bool,
    /// Whether the board shows the picture on `backdrop`, a colour chosen
    /// to see its pieces against, rather than the view's dark grey.
    pub(super) contrast: bool,
    /// The colour behind the picture while `contrast` is on, red, green,
    /// blue and see-through from 0 to 1; kept while it's off.
    pub(super) backdrop: [f32; 4],
    /// Where a drag marking pieces began, in pixels.
    marking: Option<[u32; 2]>,
    /// Areas whose warnings were marked Confirmed (`sheet_checks.rs`).
    pub(super) confirmed: Vec<[u32; 4]>,
    /// Pieces sorted by hand into Cells or Assets, by their boxes
    /// (`is_cell`).
    pub(super) as_cells: std::collections::BTreeSet<[u32; 4]>,
    pub(super) as_assets: std::collections::BTreeSet<[u32; 4]>,
    /// The sheet's tags, each with the pieces it's on, by their boxes.
    pub(super) tags: Vec<crate::sheet::PieceTag>,
    /// The sheet's looks: other pictures cut the same way.
    pub(super) looks: Vec<game::clips::ClipLook>,
    /// The sheet's folders, each with the pieces in it, by their boxes.
    pub(super) folders: Vec<crate::sheet::PieceFolder>,
    /// The sheet's animations, their frames by the pieces' boxes.
    pub(super) animations: Vec<crate::sheet::SheetAnimation>,
    /// An area to bring into view next time the board is drawn (a
    /// warning's Take me there), and the area shown so, outlined.
    pub(super) go_to: Option<[u32; 4]>,
    pub(super) shown_area: Option<[u32; 4]>,
    /// The grid's own pieces, worked out once for a grid, a start of
    /// names and empty cells left out or not: finding the empty cells
    /// looks at every pixel, too slow to do every frame.
    grid_cache: std::cell::RefCell<Option<(GridKey, Vec<Piece>)>>,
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
            settled_fit: None,
            apart: super::sheet_board::Apart::default(),
            snap_to_grid: false,
            extra: Vec::new(),
            removed: std::collections::BTreeSet::new(),
            marked: std::collections::BTreeSet::new(),
            new_cell: false,
            contrast: false,
            backdrop: FIRST_BACKDROP,
            marking: None,
            confirmed: Vec::new(),
            as_cells: std::collections::BTreeSet::new(),
            as_assets: std::collections::BTreeSet::new(),
            tags: Vec::new(),
            looks: Vec::new(),
            folders: Vec::new(),
            animations: Vec::new(),
            go_to: None,
            shown_area: None,
            grid_cache: std::cell::RefCell::new(None),
        }
    }

    /// Fits the view to the board again, when next drawn.
    pub(super) fn fit_again(&mut self) {
        self.settled_fit = None;
        self.look = crate::ui::look_around::Look::default();
    }

    /// Finds the empty cells again, the picture having been drawn on.
    pub(super) fn forget_cells(&self) {
        *self.grid_cache.borrow_mut() = None;
    }

    /// The grid's own pieces, every cell named in reading order, empty
    /// ones left out when asked: worked out again only when the grid, the
    /// names' start or that choice changes.
    pub(super) fn grid_cells(&self) -> Vec<Piece> {
        let key = (self.grid, self.prefix.clone(), self.skip_empty);
        if let Some((had, pieces)) = self.grid_cache.borrow().as_ref()
            && *had == key
        {
            return pieces.clone();
        }
        let picture = &self.picture;
        let size = [picture.width(), picture.height()];
        let pieces = grid_pieces(size, &self.grid, &self.prefix, |rect| {
            self.skip_empty && is_empty(picture, rect)
        });
        *self.grid_cache.borrow_mut() = Some((key, pieces.clone()));
        pieces
    }
}

/// The picture, or its parts pulled apart, as large as fits on the board in
/// whole steps, with the pieces outlined over it (the picked brighter).
/// Where each part of it is drawn.
pub(super) fn draw_board(
    ui: &egui::Ui,
    board: Rect,
    cutting: &mut Cutting,
    pieces: &[Piece],
) -> Board {
    let painter = ui.painter().with_clip_rect(board);
    painter.rect_filled(
        board,
        egui::CornerRadius::same(size::radius::TAB),
        backdrop_of(cutting),
    );
    // An area to be taken to that no part shows is seen on the whole picture.
    if let (Some(area), Some(rip)) = (cutting.go_to, cutting.apart.shown())
        && in_view(rip, area).is_none()
    {
        cutting.apart.plain = true;
        cutting.fit_again();
    }
    let [w, h] = match cutting.apart.shown() {
        Some(rip) => rip.size,
        None => [cutting.picture.width(), cutting.picture.height()],
    }
    .map(|v| v as f32);
    let (fit, offset) = *cutting.settled_fit.get_or_insert_with(|| {
        let fit = ((board.width() - 16.0) / w).min((board.height() - 16.0) / h);
        let fit = if fit >= 1.0 {
            fit.floor()
        } else {
            fit.max(f32::EPSILON)
        };
        (fit, (board.size() - vec2(w, h) * fit) / 2.0)
    });
    let fitted = Rect::from_min_size(board.min + offset, vec2(w, h) * fit);
    if let Some(area) = cutting.go_to.take() {
        let shown = cutting.apart.shown();
        let there = shown.and_then(|rip| in_view(rip, area)).unwrap_or(area);
        cutting.look = look_at(board, fitted, fit, there);
        cutting.shown_area = Some(area);
    }
    let corner = cutting.look.rect(board, fitted).min;
    let zoom = fit * cutting.look.zoom;
    let drawn = Board::new(ui, board, corner, zoom, cutting, pieces);
    draw_places(ui, board, &drawn, cutting);
    let own = cutting.picked.and_then(|n| pieces.get(n)).map(Piece::rect);
    for (place, inside) in drawn.each(pieces) {
        for piece in inside {
            let rect = piece.rect();
            let picked = if cutting.by_hand {
                own == Some(rect)
            } else {
                cutting.picked_cell == Some(rect) || cutting.marked.contains(&rect)
            };
            outline(ui, &place, piece, picked);
        }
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
    drawn
}

/// Whether `piece` is one of the sheet's Cells (otherwise an Asset): as
/// sorted by hand, or else whether it's the grid's cell size.
pub(super) fn is_cell(cutting: &Cutting, piece: &Piece) -> bool {
    let rect = piece.rect();
    if cutting.as_assets.contains(&rect) {
        return false;
    }
    cutting.as_cells.contains(&rect) || [piece.w, piece.h] == cutting.grid.cell
}

/// The least a shown area is counted across and up, in pixels, so a few
/// stray pixels are shown with what's round them.
const CONTEXT: f32 = 32.0;

/// The look at the board that shows `area` of the picture (fitted into
/// `fitted`, `fit` points a pixel) in the middle, a third of the board
/// across or up, whichever is less; zoomed out no further than fitted.
fn look_at(board: Rect, fitted: Rect, fit: f32, area: [u32; 4]) -> crate::ui::look_around::Look {
    let [x, y, w, h] = area.map(|v| v as f32);
    let middle = fitted.min + vec2(x + w / 2.0, y + h / 2.0) * fit;
    // A small area is shown with room round it, to see where it is.
    let wide = (w.max(CONTEXT) * fit).max(f32::EPSILON);
    let high = (h.max(CONTEXT) * fit).max(f32::EPSILON);
    let (least, most) = crate::ui::look_around::ZOOM;
    let zoom = (board.width() / 3.0 / wide)
        .min(board.height() / 3.0 / high)
        .clamp(1.0_f32.max(least), most);
    crate::ui::look_around::Look {
        pan: -(middle - board.center()) * zoom,
        zoom,
    }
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

/// The next piece name not among `taken`: `Knight1`, `Knight2`…
fn next_name_from(taken: &[String], prefix: &str) -> String {
    (1..)
        .map(|n| format!("{prefix}{n}"))
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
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
    /// Cut by grid: the piece marked alone, by the `edges` it's held at,
    /// with its box and the board point as the drag began; once moved,
    /// it's the piece of its own `extra[n]`.
    Piece {
        edges: [i8; 2],
        before: [u32; 4],
        from: egui::Pos2,
        extra: Option<usize>,
    },
}

/// How near the pointer must be to an edge or line, in board points.
const REACH: f32 = 5.0;

/// How big a marked piece's edge handles are, in board points.
const HANDLE: f32 = 7.0;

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

/// Cut by grid: resizes the piece marked alone by a drag on one of its
/// edges or corners (shown with the pointer's resize look), the grid's
/// lines and marking leaving that drag alone. A grid cell dragged so
/// becomes a piece of its own, keeping its name, and an Asset unless
/// kept as a Cell; its tags and sorting follow its new box once let go.
/// Whether a drag is holding it.
pub(super) fn resize_marked(
    ui: &egui::Ui,
    response: &egui::Response,
    place: &Place,
    cutting: &mut Cutting,
) -> bool {
    let (shown, zoom) = (place.shown, place.zoom);
    let size = [cutting.picture.width(), cutting.picture.height()];
    let marked = (cutting.marked.len() == 1)
        .then(|| cutting.marked.first().copied())
        .flatten();
    let pieces = pieces_of(cutting);
    let piece = marked.and_then(|rect| pieces.iter().find(|p| p.rect() == rect).cloned());
    // Its handles: a small square at each corner and in the middle of its
    // sides and top. Its bottom middle is left to its pivot's dot; the
    // bottom edge drags anywhere else along it.
    if let Some(piece) = &piece {
        let rect = piece_rect(shown, zoom, piece);
        let room = place.rect.expand(HANDLE).intersect(response.rect);
        let painter = ui.painter().with_clip_rect(room);
        for spot in [
            rect.left_top(),
            rect.right_top(),
            rect.left_bottom(),
            rect.right_bottom(),
            rect.left_center(),
            rect.right_center(),
            rect.center_top(),
        ] {
            let handle = Rect::from_center_size(spot, vec2(HANDLE, HANDLE));
            painter.rect_filled(handle, 1.0, colour::ACCENT);
            painter.rect_stroke(
                handle,
                1.0,
                Stroke::new(1.0, colour::VIEWPORT),
                egui::StrokeKind::Outside,
            );
        }
    }
    if let (Some(piece), None, Some(at)) = (&piece, &cutting.held, response.hover_pos())
        && place.rect.expand(REACH).contains(at)
        && let Some(edges) = edges_at(piece_rect(shown, zoom, piece), at)
    {
        ui.ctx().set_cursor_icon(edges_cursor(edges));
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && cutting.held.is_none()
        && !cutting.new_cell
        && let Some(piece) = &piece
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
        && place.rect.expand(REACH).contains(at)
        && let Some(edges) = edges_at(piece_rect(shown, zoom, piece), at)
    {
        cutting.held = Some(Held::Piece {
            edges,
            before: piece.rect(),
            from: at,
            extra: cutting.extra.iter().position(|e| e.rect() == piece.rect()),
        });
    }
    let Some(Held::Piece {
        edges,
        before,
        from,
        mut extra,
    }) = cutting.held
    else {
        return false;
    };
    ui.ctx().set_cursor_icon(edges_cursor(edges));
    if let Some(now) = ui.input(|i| i.pointer.latest_pos()) {
        let moved = (place.rect.clamp(now) - from) / zoom.max(f32::EPSILON);
        let moved = [moved.x.round() as i64, moved.y.round() as i64];
        let rect = box_moved(before, edges, moved, size);
        let rect = if cutting.snap_to_grid {
            snapped(rect, &cutting.grid, size)
        } else {
            rect
        };
        let now_rect = extra
            .and_then(|n| cutting.extra.get(n))
            .map_or(before, Piece::rect);
        if rect != now_rect {
            let name = pieces
                .iter()
                .find(|p| p.rect() == now_rect)
                .map_or_else(|| cutting.prefix.clone(), |p| p.name.clone());
            let [x, y, w, h] = rect;
            let made = Piece { name, x, y, w, h };
            match extra.and_then(|n| cutting.extra.get_mut(n)) {
                Some(own) => *own = made,
                None => {
                    cutting.extra.push(made);
                    extra = Some(cutting.extra.len() - 1);
                }
            }
            cutting.marked = [rect].into_iter().collect();
            cutting.picked_cell = Some(rect);
            cutting.held = Some(Held::Piece {
                edges,
                before,
                from,
                extra,
            });
        }
    }
    if !response.dragged() {
        // Let go: what was kept about its old box follows it.
        if let Some(after) = extra.and_then(|n| cutting.extra.get(n)).map(Piece::rect)
            && after != before
        {
            follow_box(cutting, before, after);
        }
        cutting.held = None;
    }
    true
}

/// What's kept about a piece by its box (tags, a name of its own, being
/// kept as a Cell or an Asset) moved from box `before` to `after`.
fn follow_box(cutting: &mut Cutting, before: [u32; 4], after: [u32; 4]) {
    for rect in cutting
        .tags
        .iter_mut()
        .flat_map(|t| t.pieces.iter_mut())
        .chain(cutting.folders.iter_mut().flat_map(|f| f.pieces.iter_mut()))
        .chain(
            cutting
                .animations
                .iter_mut()
                .flat_map(|a| a.frames.iter_mut()),
        )
    {
        if *rect == before {
            *rect = after;
        }
    }
    if cutting.as_cells.remove(&before) {
        cutting.as_cells.insert(after);
    }
    cutting.as_assets.remove(&before);
    if let Some(name) = cutting.renamed.remove(&before) {
        cutting.renamed.insert(after, name);
    }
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
    // Only along the first cell itself: its edges, not the lines' whole
    // length across the picture, so the rest of the board (empty space
    // included) marks pieces.
    let cell = grid.cell.map(|v| v.max(1) as f32);
    let beside = |way: usize| {
        let other = 1 - way;
        at[other] >= off[other] - reach && at[other] <= off[other] + cell[other] + reach
    };
    let mut best: Option<(f32, GridHold)> = None;
    for way in 0..2 {
        let (cell, gap) = (grid.cell[way].max(1) as f32, grid.gap[way] as f32);
        let mut k = 0u32;
        loop {
            let start = off[way] + k as f32 * (cell + gap);
            if start > size[way] as f32 + reach || k > MOST_PIECES as u32 {
                break;
            }
            // Only the first cell's lines: the rest of the board marks
            // pieces.
            if k > 0 {
                break;
            }
            for (x, line) in [(start, Line::Start(k)), (start + cell, Line::End(k))] {
                let far = (at[way] - x).abs();
                if far <= reach && beside(way) && best.is_none_or(|(b, _)| far < b) {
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
    place: &Place,
    cutting: &mut Cutting,
) {
    let size = [cutting.picture.width(), cutting.picture.height()];
    let shown = place.shown;
    let zoom = place.zoom.max(f32::EPSILON);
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
    let mut pieces: Vec<Piece> = cutting
        .grid_cells()
        .into_iter()
        .filter(|p| {
            !cutting.removed.contains(&p.rect())
                && !cutting.extra.iter().any(|e| overlap(e.rect(), p.rect()))
        })
        .collect();
    for piece in &mut pieces {
        if let Some(name) = cutting.renamed.get(&piece.rect()) {
            piece.name.clone_from(name);
        }
    }
    pieces.extend(cutting.extra.iter().cloned());
    pieces
}

/// Whether boxes `a` and `b` (left, top, width, height) share a pixel.
pub(super) fn overlap(a: [u32; 4], b: [u32; 4]) -> bool {
    let end = |at: u32, long: u32| u64::from(at) + u64::from(long);
    u64::from(a[0]) < end(b[0], b[2])
        && u64::from(b[0]) < end(a[0], a[2])
        && u64::from(a[1]) < end(b[1], b[3])
        && u64::from(b[1]) < end(a[1], a[3])
}

/// Whether `pieces` (two or more) all join up, each touching another
/// within `reach` pixels (the grid's gap), so a piece made of them leaves
/// no space between them in it.
pub(super) fn all_bordering(pieces: &[[u32; 4]], reach: u32) -> bool {
    if pieces.len() < 2 {
        return true;
    }
    let near = |a: [u32; 4], b: [u32; 4]| {
        // Grown a pixel past the gap, so an edge right against another
        // counts.
        let reach = reach + 1;
        let grown = [
            a[0].saturating_sub(reach),
            a[1].saturating_sub(reach),
            a[2] + 2 * reach,
            a[3] + 2 * reach,
        ];
        // Touching along an edge, not only at a corner.
        let side = |g: [u32; 4]| {
            let across = u64::from(g[0]) < u64::from(b[0]) + u64::from(b[2])
                && u64::from(b[0]) < u64::from(g[0]) + u64::from(g[2]);
            let down = u64::from(g[1]) < u64::from(b[1]) + u64::from(b[3])
                && u64::from(b[1]) < u64::from(g[1]) + u64::from(g[3]);
            across && down
        };
        side([grown[0], a[1], grown[2], a[3]]) || side([a[0], grown[1], a[2], grown[3]])
    };
    let mut reached = vec![false; pieces.len()];
    reached[0] = true;
    let mut queue = vec![0];
    while let Some(at) = queue.pop() {
        for (n, other) in pieces.iter().enumerate() {
            if !reached[n] && near(pieces[at], *other) {
                reached[n] = true;
                queue.push(n);
            }
        }
    }
    reached.into_iter().all(|r| r)
}

/// The box round all of `pieces`.
pub(super) fn box_round(pieces: &[[u32; 4]]) -> Option<[u32; 4]> {
    let x0 = pieces.iter().map(|r| r[0]).min()?;
    let y0 = pieces.iter().map(|r| r[1]).min()?;
    let x1 = pieces.iter().map(|r| r[0] + r[2]).max()?;
    let y1 = pieces.iter().map(|r| r[1] + r[3]).max()?;
    Some([x0, y0, x1 - x0, y1 - y0])
}

/// Cut by grid, on the board: a click marks the piece under it (to
/// rename, join or take away), a drag from anywhere but the grid's start
/// point or first lines marks every piece it touches, and with New cell
/// on, the next drag draws a new cell instead (on whole pixels, and on
/// the grid's cells with snapping on). Delete takes the marked pieces
/// away while the board has the key.
pub(super) fn mark_on_grid(
    ui: &egui::Ui,
    response: &egui::Response,
    place: &Place,
    cutting: &mut Cutting,
    has_keys: bool,
) {
    let (shown, zoom) = (place.shown, place.zoom);
    let size = [cutting.picture.width(), cutting.picture.height()];
    if size[0] == 0 || size[1] == 0 {
        return;
    }
    let pieces = pieces_of(cutting);
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        let hit = pieces
            .iter()
            .rfind(|p| place.clip.contains(at) && piece_rect(shown, zoom, p).contains(at))
            .map(Piece::rect);
        if ui.input(|i| i.modifiers.command) {
            // Ctrl + click adds a piece to the marked ones, or takes it off.
            if let Some(rect) = hit
                && !cutting.marked.remove(&rect)
            {
                cutting.marked.insert(rect);
            }
            cutting.picked_cell = (cutting.marked.len() == 1)
                .then(|| cutting.marked.first().copied())
                .flatten();
        } else {
            cutting.marked = hit.into_iter().collect();
            cutting.picked_cell = hit;
        }
    }
    // A right-click puts New cell down.
    if response.secondary_clicked() {
        cutting.new_cell = false;
        cutting.drawing = None;
    }
    if response.drag_started_by(egui::PointerButton::Primary)
        && cutting.held.is_none()
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        let from = place.pixel(at);
        if cutting.new_cell {
            cutting.drawing = Some(from);
        } else {
            cutting.marking = Some(from);
        }
    }
    let now = ui.input(|i| i.pointer.latest_pos());
    if let (Some(from), Some(now)) = (cutting.drawing, now) {
        let rect = box_between(from, place.pixel(now));
        let [x, y, w, h] = if cutting.snap_to_grid {
            snapped(rect, &cutting.grid, size)
        } else {
            rect
        };
        let ghost = Piece {
            name: String::new(),
            x,
            y,
            w,
            h,
        };
        ui.painter().rect_stroke(
            piece_rect(shown, zoom, &ghost),
            0.0,
            Stroke::new(1.5, colour::TEXT_EMPHASIS),
            egui::StrokeKind::Inside,
        );
        if !response.dragged() {
            if pieces.len() < MOST_PIECES {
                let name = next_name(&pieces, &cutting.prefix);
                cutting.extra.push(Piece { name, x, y, w, h });
                cutting.marked = std::iter::once([x, y, w, h]).collect();
                cutting.picked_cell = Some([x, y, w, h]);
            }
            // New cell stays up for the next one, until clicked again,
            // right-clicked away or Esc.
            cutting.drawing = None;
        }
    }
    if let (Some(from), Some(now)) = (cutting.marking, now) {
        let area = box_between(from, place.pixel(now));
        let [x, y, w, h] = area;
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
        ui.painter()
            .rect_filled(ghost, 0.0, colour::ACCENT.gamma_multiply(0.12));
        ui.painter().rect_stroke(
            ghost,
            0.0,
            Stroke::new(1.0, colour::ACCENT),
            egui::StrokeKind::Inside,
        );
        if !response.dragged() {
            cutting.marked = pieces
                .iter()
                .map(Piece::rect)
                .filter(|r| overlap(*r, area))
                .collect();
            cutting.picked_cell = (cutting.marked.len() == 1)
                .then(|| cutting.marked.first().copied())
                .flatten();
            cutting.marking = None;
        }
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        cutting.new_cell = false;
        cutting.drawing = None;
        cutting.marking = None;
    }
    if has_keys && !ui.ctx().text_edit_focused() {
        let alone = |key| ui.input(|i| widgets::pressed_alone(i, key));
        if alone(egui::Key::Delete) {
            take_marked(cutting);
        }
        if alone(egui::Key::J) && cutting.marked.len() >= 2 {
            join_marked(cutting);
        }
        if alone(egui::Key::Backspace) {
            split_marked(cutting);
        }
    }
}

/// Splits the marked pieces into the grid's cells they cover: a piece of
/// its own (drawn or joined) goes, and every cell under it is a piece
/// again, those taken away before brought back. A grid cell is one already.
pub(super) fn split_marked(cutting: &mut Cutting) {
    let marked = std::mem::take(&mut cutting.marked);
    let mut split = Vec::new();
    for rect in &marked {
        if let Some(n) = cutting.extra.iter().position(|e| e.rect() == *rect) {
            cutting.extra.remove(n);
            split.push(*rect);
        }
    }
    if split.is_empty() {
        cutting.marked = marked;
        return;
    }
    let cells: Vec<[u32; 4]> = cutting
        .grid_cells()
        .iter()
        .map(Piece::rect)
        .filter(|cell| split.iter().any(|s| overlap(*s, *cell)))
        .collect();
    for cell in &cells {
        cutting.removed.remove(cell);
    }
    // Cells still under another piece of its own stay hidden by it.
    cutting.marked = cells
        .into_iter()
        .filter(|cell| !cutting.extra.iter().any(|e| overlap(e.rect(), *cell)))
        .collect();
    cutting.picked_cell = (cutting.marked.len() == 1)
        .then(|| cutting.marked.first().copied())
        .flatten();
}

/// Takes the marked pieces away: a grid cell is left out, a piece of its
/// own goes.
pub(super) fn take_marked(cutting: &mut Cutting) {
    let marked = std::mem::take(&mut cutting.marked);
    for rect in &marked {
        if let Some(n) = cutting.extra.iter().position(|e| e.rect() == *rect) {
            cutting.extra.remove(n);
        } else {
            cutting.removed.insert(*rect);
        }
    }
    cutting.picked_cell = None;
}

/// Joins the marked pieces into one, the box round them all, named as the
/// next new piece; the cells it covers stop being pieces.
pub(super) fn join_marked(cutting: &mut Cutting) {
    let marked: Vec<[u32; 4]> = cutting.marked.iter().copied().collect();
    let Some([x, y, w, h]) = box_round(&marked) else {
        return;
    };
    cutting.extra.retain(|e| !marked.contains(&e.rect()));
    let pieces = pieces_of(cutting);
    let name = next_name(&pieces, &cutting.prefix);
    cutting.extra.push(Piece { name, x, y, w, h });
    cutting.marked = std::iter::once([x, y, w, h]).collect();
    cutting.picked_cell = Some([x, y, w, h]);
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
    // A grid's own names (`Knight12`) are usable when their start is:
    // checked once, not by game code's whole check for each of thousands.
    let start_ok = piece_names::usable(&format!("{}1", cutting.prefix));
    let numbered = |name: &str| {
        start_ok
            && name
                .strip_prefix(cutting.prefix.as_str())
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let unusable = pieces
        .iter()
        .filter(|p| !numbered(&p.name) && !piece_names::usable(&p.name))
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
pub(super) fn set_name(cutting: &mut Cutting, rect: [u32; 4], name: String) {
    if cutting.by_hand {
        if let Some(piece) = cutting.boxes.iter_mut().find(|p| p.rect() == rect) {
            piece.name = name.clone();
        }
    } else if let Some(piece) = cutting.extra.iter_mut().find(|p| p.rect() == rect) {
        piece.name = name.clone();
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
        let mut taken: Vec<String> = pieces
            .iter()
            .filter(|p| piece_names::usable(&p.name))
            .map(|p| p.name.clone())
            .collect();
        for piece in &mut cutting.extra {
            if !piece_names::usable(&piece.name) {
                piece.name = next_name_from(&taken, &cutting.prefix);
                taken.push(piece.name.clone());
            }
        }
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
