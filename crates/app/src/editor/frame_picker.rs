//! Picking an animation's frames from its sheet: the whole sheet in the
//! middle of the Animations page, its frames picked by a click or a drag,
//! each row a direction if it says so, and the animation as it would play
//! facing every way. A picture not cut yet is cut here first, by how many
//! columns and rows it has.

use super::cut_picture::{grid_pieces, is_empty};
use crate::library::{Grid, Piece};
use crate::ui::fields::{self, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Rect, Sense, Ui, pos2, vec2};
use game::clips::{Clip, Facing, Ways};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The most columns or rows a picture is cut into here.
const MOST_LINES: u32 = 64;
/// The least and most a frame's square is wide.
const CELL: (f32, f32) = (36.0, 96.0);
/// The most a picture not cut yet is wide.
const WHOLE: f32 = 420.0;
/// What mirroring does, said when it's pointed at.
pub(super) const MIRRORS: &str = "Left shows the frames for right, mirrored. Leave it off for a \
     character that isn't the same on both sides.";
/// The room for a row's direction, before its frames.
const WAY_W: f32 = 116.0;

/// A picture that's to be cut, and how.
pub(super) struct Cut {
    pub(super) picture: image::RgbaImage,
    /// What its pieces' names start with.
    pub(super) names: String,
    pub(super) columns: u32,
    pub(super) rows: u32,
    /// The pieces cut that way, and what they were cut from.
    pieces: Vec<Piece>,
    cut: Option<(u32, u32)>,
}

/// The most parts `long` pixels share into evenly with nothing drawn on
/// either side of each line between them (`clear` says of a line of
/// pixels), each 8 pixels or more.
fn lines_between(long: u32, clear: impl Fn(u32) -> bool) -> u32 {
    let clear: Vec<bool> = (0..long).map(clear).collect();
    (2..=MOST_LINES.min(long / 8))
        .rev()
        .filter(|n| long.is_multiple_of(*n))
        .find(|n| {
            let part = long / n;
            (1..*n).all(|k| clear[(k * part) as usize] || clear[(k * part) as usize - 1])
        })
        .unwrap_or(1)
}

impl Cut {
    pub(super) fn new(picture: image::RgbaImage, names: String) -> Self {
        let (w, h) = (picture.width().max(1), picture.height().max(1));
        // By the see-through lines between its frames, else square frames
        // as high as the picture, or it all as one.
        let clear = |x: u32, y: u32| picture.get_pixel(x, y).0[3] == 0;
        let columns = lines_between(w, |x| (0..h).all(|y| clear(x, y)));
        let rows = lines_between(h, |y| (0..w).all(|x| clear(x, y)));
        let square = if w.is_multiple_of(h) { w / h } else { 1 };
        let columns = if (columns, rows) == (1, 1) {
            square.clamp(1, MOST_LINES)
        } else {
            columns
        };
        Self {
            picture,
            names,
            columns,
            rows,
            pieces: Vec::new(),
            cut: None,
        }
    }

    /// The grid it's cut by.
    pub(super) fn grid(&self) -> Grid {
        Grid {
            cell: [
                (self.picture.width() / self.columns.max(1)).max(1),
                (self.picture.height() / self.rows.max(1)).max(1),
            ],
            offset: [0, 0],
            gap: [0, 0],
        }
    }

    /// Its pieces, those with nothing in them left out.
    pub(super) fn pieces(&mut self) -> &[Piece] {
        let now = (self.columns, self.rows);
        if self.cut != Some(now) {
            let size = [self.picture.width(), self.picture.height()];
            self.pieces = grid_pieces(size, &self.grid(), &self.names, |rect| {
                is_empty(&self.picture, rect)
            });
            self.cut = Some(now);
        }
        &self.pieces
    }

    /// What's wrong with the columns and rows, if they don't fit.
    fn trouble(&self) -> Option<String> {
        let (w, h) = (self.picture.width(), self.picture.height());
        let off = |all: u32, by: u32, what: &str, long: &str| {
            (!all.is_multiple_of(by.max(1))).then(|| {
                format!("The picture is {all} pixels {long}, which {by} {what} don't share evenly.")
            })
        };
        off(w, self.columns, "columns", "wide").or_else(|| off(h, self.rows, "rows", "high"))
    }
}

/// A drag over the frames.
struct Drag {
    /// The row and column it began on.
    from: (usize, usize),
    /// Whether it picks, or lets go.
    on: bool,
    /// What was picked before it.
    before: Vec<[u32; 4]>,
}

/// Frames being picked.
pub(super) struct Picker {
    /// The pieces picked, by their boxes, in the order picked.
    picks: Vec<[u32; 4]>,
    /// Whether each row picked is a direction, the first row's, and
    /// whether they go clockwise from it.
    by_rows: bool,
    first: Facing,
    clockwise: bool,
    /// Directions given to rows by hand, by the row's place.
    given: BTreeMap<usize, Facing>,
    /// The way shown large, in the ring.
    shown: Facing,
    drag: Option<Drag>,
    /// The picture to cut, while it isn't cut yet.
    pub(super) cut: Option<Cut>,
    /// Whether Enter and Esc are its own now, not a field's or a list's.
    pub(super) keys: bool,
}

/// What the picker asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    /// Add what's picked, in place of the frames there or after them.
    Add { replace: bool },
    /// Leave without adding.
    Leave,
    /// Open the sheet, to cut it another way.
    OpenSheet,
}

/// The pieces' places in `pieces` in rows as they lie on the picture, each
/// from the left.
pub(super) fn rows_of(pieces: &[Piece]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    order.sort_by_key(|&n| (pieces[n].y, pieces[n].x));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    // A piece is on a row while its middle is above the row's foot.
    let mut foot = 0;
    for n in order {
        let piece = &pieces[n];
        match rows.last_mut() {
            Some(row) if piece.y + piece.h / 2 < foot => row.push(n),
            _ => {
                foot = piece.y + piece.h;
                rows.push(vec![n]);
            }
        }
    }
    for row in &mut rows {
        row.sort_by_key(|&n| pieces[n].x);
    }
    rows
}

/// The ways `count` rows show, in order from `first`: four of them for up
/// to four rows, else eight, without the left ones for one that mirrors.
fn ways_for(count: usize, first: Facing, clockwise: bool, mirrors: bool) -> (Ways, Vec<Facing>) {
    let ways = if count <= if mirrors { 3 } else { 4 } {
        Ways::Four
    } else {
        Ways::Eight
    };
    // The pad's order is clockwise as it's seen.
    let round = Facing::of(ways);
    let start = round.iter().position(|f| *f == first).unwrap_or(0);
    let order = (0..round.len())
        .map(|n| {
            let n = if clockwise { n } else { round.len() - n };
            round[(start + n) % round.len()]
        })
        .filter(|f| !(mirrors && f.is_left()))
        .collect();
    (ways, order)
}

impl Picker {
    pub(super) fn new(cut: Option<Cut>) -> Self {
        Self {
            picks: Vec::new(),
            by_rows: true,
            first: Facing::Down,
            clockwise: true,
            given: BTreeMap::new(),
            shown: Facing::Down,
            drag: None,
            cut,
            keys: true,
        }
    }

    /// The sheet was cut on its own page meanwhile: its frames are picked
    /// from as they are now.
    pub(super) fn cut_elsewhere(&mut self) {
        if self.cut.take().is_some() {
            self.picks.clear();
            self.given.clear();
            self.drag = None;
        }
    }

    /// Picks these pieces, by their boxes.
    #[cfg(test)]
    pub(super) fn pick_all(&mut self, rects: Vec<[u32; 4]>) {
        self.picks = rects;
    }

    /// Picks a piece, or lets go of it.
    fn toggle(&mut self, rect: [u32; 4]) {
        if let Some(at) = self.picks.iter().position(|p| *p == rect) {
            self.picks.remove(at);
        } else {
            self.picks.push(rect);
        }
    }

    /// The rows something's picked on, by their place among all.
    fn picked_rows(&self, rows: &[Vec<usize>], pieces: &[Piece]) -> Vec<usize> {
        let picks: HashSet<&[u32; 4]> = self.picks.iter().collect();
        (0..rows.len())
            .filter(|&r| rows[r].iter().any(|&n| picks.contains(&pieces[n].rect())))
            .collect()
    }

    /// Whether rows are directions now: said so, and more than one picked.
    fn directions(&self, picked_rows: &[usize]) -> bool {
        self.by_rows && picked_rows.len() > 1
    }

    /// The direction of each row picked, none for one too many.
    fn facings(&self, picked: &[usize], mirrors: bool) -> (Ways, Vec<(usize, Option<Facing>)>) {
        let (ways, order) = ways_for(picked.len(), self.first, self.clockwise, mirrors);
        let given = |row: &usize| self.given.get(row).copied().filter(|f| order.contains(f));
        let mut left: Vec<Facing> = order.clone();
        left.retain(|f| !picked.iter().any(|r| given(r) == Some(*f)));
        let mut left = left.into_iter();
        let found = picked
            .iter()
            .map(|r| (*r, given(r).or_else(|| left.next())))
            .collect();
        (ways, found)
    }

    /// Gives `row` the direction `facing`; the row that had it takes the
    /// one this row had.
    fn give(&mut self, row: usize, facing: Facing, picked: &[usize], mirrors: bool) {
        let now = self.facings(picked, mirrors).1;
        let had = now.iter().find(|(r, _)| *r == row).and_then(|(_, f)| *f);
        for (r, f) in now {
            if let Some(f) = f {
                self.given.insert(r, f);
            }
        }
        if let Some(other) = picked.iter().find(|r| self.given.get(r) == Some(&facing)) {
            match had {
                Some(had) => self.given.insert(*other, had),
                // This one was left out: now the other is.
                None => self.given.remove(other),
            };
        }
        self.given.insert(row, facing);
    }

    /// The frames picked as they'd be added to `clip`, showing `facing`:
    /// the ways it then has, and each way's frames.
    fn parts(
        &self,
        clip: &Clip,
        facing: Facing,
        pieces: &[Piece],
    ) -> (Ways, Vec<(Facing, Vec<String>)>) {
        let rows = rows_of(pieces);
        let picked = self.picked_rows(&rows, pieces);
        let names: HashMap<[u32; 4], &str> =
            pieces.iter().rev().map(|p| (p.rect(), &*p.name)).collect();
        let name = |rect: &[u32; 4]| names.get(rect).map(|name| name.to_string());
        if !self.directions(&picked) {
            let frames = self.picks.iter().filter_map(name).collect();
            return (clip.ways, vec![(clip.drawn_way(facing), frames)]);
        }
        let (ways, facings) = self.facings(&picked, clip.mirrors);
        let parts = facings
            .into_iter()
            .filter_map(|(row, facing)| {
                let row: HashSet<[u32; 4]> = rows[row].iter().map(|&n| pieces[n].rect()).collect();
                let on_row = |rect: &&[u32; 4]| row.contains(*rect);
                let frames = self.picks.iter().filter(on_row).filter_map(name).collect();
                Some((facing?, frames))
            })
            .collect();
        (ways, parts)
    }

    /// Puts the frames picked in `clip`, shown facing `facing`.
    pub(super) fn add_to(&self, clip: &mut Clip, facing: Facing, pieces: &[Piece], replace: bool) {
        let (ways, parts) = self.parts(clip, facing, pieces);
        clip.add_frames(ways, parts, replace);
    }
}

/// The picture frames are cut from, for drawing them.
pub(super) type Drawn = Option<(egui::TextureId, [u32; 2])>;

/// Draws the sheet over `middle` and what's chosen about it over `side`,
/// for `clip`, shown facing `facing`; what was asked for.
pub(super) fn picker(
    ui: &mut Ui,
    (middle, side): (Rect, Rect),
    picker: &mut Picker,
    clip: &mut Clip,
    facing: Facing,
    pieces: &[Piece],
    drawn: Drawn,
) -> Option<Asked> {
    let mut asked = None;
    let rows = rows_of(pieces);
    let picked = picker.picked_rows(&rows, pieces);
    let room = middle.shrink2(vec2(size::CARD_PAD, size::ROW_PAD * 2.0));
    let mut top = ui.new_child(egui::UiBuilder::new().max_rect(room));
    top.set_clip_rect(middle);
    top.spacing_mut().item_spacing.y = 4.0;
    let title = format!("Add frames to {}", clip.name);
    widgets::label(&mut top, &title, text::card_name(), colour::TEXT_EMPHASIS);
    let says = if pieces.len() <= 1 && picker.cut.is_some() {
        "Say how many columns and rows of frames the picture has."
    } else {
        "Click frames in the order they play, or drag over them. Again lets them go."
    };
    widgets::label(&mut top, says, text::row(), colour::TEXT_META);
    top.add_space(size::GAP);
    let board = Rect::from_min_max(pos2(room.left(), top.cursor().top()), room.max);
    let sheet = Sheet {
        pieces,
        rows: &rows,
        picked: &picked,
        drawn,
        mirrors: clip.mirrors,
    };
    sheet_board(ui, board, picker, &sheet);

    // The buttons stay in sight under what scrolls.
    let had = clip.directions.iter().any(|d| !d.frames.is_empty());
    let lines = if had { 2.0 } else { 1.0 };
    let foot = lines * (size::PAGE_BUTTON_H + size::GAP) + size::GAP;
    let (side, foot) = side.split_top_bottom_at_y(side.bottom() - foot);
    let mut at =
        ui.new_child(egui::UiBuilder::new().max_rect(foot.shrink2(vec2(size::GAP + 2.0, 0.0))));
    at.spacing_mut().item_spacing = vec2(size::GAP, size::GAP);
    asked = asked.or(buttons(&mut at, picker.picks.len(), had));
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(side.shrink(size::GAP + 2.0)));
    inside.set_clip_rect(side);
    egui::ScrollArea::vertical()
        .id_salt("frame picker settings")
        .auto_shrink([false, false])
        .show(&mut inside, |ui| {
            ui.spacing_mut().item_spacing.y = size::CARD_GAP;
            if let Some(what) = settings(ui, picker, clip, facing, &sheet) {
                asked = Some(what);
            }
        });
    let (escape, enter) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            i.key_pressed(egui::Key::Enter),
        )
    });
    if picker.keys && !ui.ctx().text_edit_focused() {
        if escape {
            asked = Some(Asked::Leave);
        } else if enter && !picker.picks.is_empty() {
            asked = Some(Asked::Add { replace: false });
        }
    }
    asked
}

/// The sheet as the picker shows it.
struct Sheet<'a> {
    pieces: &'a [Piece],
    rows: &'a [Vec<usize>],
    /// The rows something's picked on.
    picked: &'a [usize],
    drawn: Drawn,
    mirrors: bool,
}

/// The sheet's frames in rows, each picked by a click or a drag.
fn sheet_board(ui: &mut Ui, board: Rect, picker: &mut Picker, sheet: &Sheet<'_>) {
    let Sheet { pieces, rows, .. } = sheet;
    let across = rows.iter().map(Vec::len).max().unwrap_or(0);
    if across == 0 {
        return;
    }
    let gap = size::GAP;
    let ways = if picker.by_rows { WAY_W } else { 0.0 };
    let wide = (board.width() - ways - 12.0) / across as f32 - gap;
    let high = (board.height() - 12.0) / rows.len() as f32 - gap;
    let most = if pieces.len() == 1 { WHOLE } else { CELL.1 };
    let side = wide.min(high).clamp(CELL.0, most).floor();
    let directions = picker.directions(sheet.picked);
    let facings = picker.facings(sheet.picked, sheet.mirrors);
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(board));
    inside.set_clip_rect(board);
    egui::ScrollArea::both()
        .id_salt("frame picker sheet")
        .auto_shrink([false, false])
        .show(&mut inside, |ui| {
            let step = side + gap;
            let whole = vec2(ways + across as f32 * step, rows.len() as f32 * step);
            let (all, response) = ui.allocate_exact_size(whole, Sense::click_and_drag());
            let left = all.left() + ways;
            let cell_at = |at: egui::Pos2| {
                let (x, y) = ((at.x - left) / step, (at.y - all.top()) / step);
                (x >= 0.0 && y >= 0.0 && at.x < all.right() && at.y < all.bottom())
                    .then_some((y as usize, x as usize))
            };
            let piece_at = |(r, c): (usize, usize)| {
                let n = rows.get(r)?.get(c)?;
                Some(pieces[*n].rect())
            };
            // A click, or a drag over a box of them.
            if response.clicked()
                && let Some(rect) = response
                    .interact_pointer_pos()
                    .and_then(cell_at)
                    .and_then(piece_at)
            {
                picker.toggle(rect);
            }
            if response.drag_started_by(egui::PointerButton::Primary)
                && let Some(cell) = ui.input(|i| i.pointer.press_origin()).and_then(cell_at)
            {
                let on = piece_at(cell).is_none_or(|rect| !picker.picks.contains(&rect));
                picker.drag = Some(Drag {
                    from: cell,
                    on,
                    before: picker.picks.clone(),
                });
            }
            if let Some(Drag {
                from: (r0, c0),
                on,
                before,
            }) = &picker.drag
                && let Some(at) = ui.input(|i| i.pointer.latest_pos())
            {
                let at = pos2(
                    at.x.clamp(left, all.right() - 1.0),
                    at.y.clamp(all.top(), all.bottom() - 1.0),
                );
                if let Some((r1, c1)) = cell_at(at) {
                    let mut now = before.clone();
                    let mut there: HashSet<[u32; 4]> = now.iter().copied().collect();
                    let mut gone = HashSet::new();
                    for r in *r0.min(&r1)..=*r0.max(&r1) {
                        for c in *c0.min(&c1)..=*c0.max(&c1) {
                            let Some(rect) = piece_at((r, c)) else {
                                continue;
                            };
                            if !on {
                                gone.insert(rect);
                            } else if there.insert(rect) {
                                now.push(rect);
                            }
                        }
                    }
                    now.retain(|p| !gone.contains(p));
                    picker.picks = now;
                }
            }
            if response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                picker.drag = None;
            }
            let pointed = response.hover_pos().and_then(cell_at);
            // Each frame's number: along its row for directions, else as
            // they were picked.
            let mut numbers: BTreeMap<[u32; 4], usize> = BTreeMap::new();
            let mut along: BTreeMap<usize, usize> = BTreeMap::new();
            let row_of: BTreeMap<[u32; 4], usize> = rows
                .iter()
                .enumerate()
                .flat_map(|(r, row)| row.iter().map(move |&n| (pieces[n].rect(), r)))
                .collect();
            for rect in &picker.picks {
                let row = if directions {
                    row_of.get(rect).copied().unwrap_or(0)
                } else {
                    0
                };
                let count = along.entry(row).or_insert(0);
                *count += 1;
                numbers.insert(*rect, *count);
            }
            for (r, row) in rows.iter().enumerate() {
                let y = all.top() + r as f32 * step;
                let line = Rect::from_min_size(pos2(all.left(), y), vec2(whole.x, side));
                if !ui.is_rect_visible(line) {
                    continue;
                }
                for (c, &n) in row.iter().enumerate() {
                    let piece = &pieces[n];
                    let square =
                        Rect::from_min_size(pos2(left + c as f32 * step, y), vec2(side, side));
                    let number = numbers.get(&piece.rect());
                    widgets::tile_back(ui, square, number.is_some(), pointed == Some((r, c)));
                    if let Some((texture, whole)) = sheet.drawn {
                        let within = square.shrink(size::GAP * 0.7);
                        widgets::paint_piece(
                            ui,
                            within,
                            texture,
                            whole,
                            piece.rect(),
                            false,
                            false,
                        );
                    }
                    if let Some(number) = number {
                        let words = number.to_string();
                        let wide = widgets::width_of(ui, &words, text::small()) + 8.0;
                        let spot = Rect::from_min_size(
                            square.min + vec2(3.0, 3.0),
                            vec2(wide.max(16.0), 16.0),
                        );
                        ui.painter().rect_filled(spot, 8.0, colour::ACCENT);
                        let ink = colour::VIEWPORT;
                        widgets::words(ui, spot, Align2::CENTER_CENTER, &words, text::small(), ink);
                    }
                    #[cfg(test)]
                    crate::ui::test_window::note(
                        &response.clone().with_new_rect(square),
                        &format!("Frame {}", piece.name),
                    );
                }
                // Its direction, changed here.
                if let Some((_, facing)) = facings.1.iter().find(|(at, _)| *at == r)
                    && directions
                {
                    let spot = Rect::from_center_size(
                        pos2(all.left() + (WAY_W - gap) / 2.0, y + side / 2.0),
                        vec2(WAY_W - gap, size::FIELD_H),
                    );
                    let mut at = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(spot)
                            .id_salt(("way of row", r)),
                    );
                    let all: Vec<Facing> = Facing::of(facings.0)
                        .iter()
                        .copied()
                        .filter(|f| !(sheet.mirrors && f.is_left()))
                        .collect();
                    let mut words: Vec<&str> = all.iter().map(|f| f.word()).collect();
                    let was = facing.and_then(|f| all.iter().position(|a| *a == f));
                    words.extend(was.is_none().then_some("Left out"));
                    let mut chosen = was.unwrap_or(all.len());
                    let name = format!("Row {} faces", r + 1);
                    if fields::dropdown(&mut at, &name, &mut chosen, &words, WAY_W - gap)
                        && let Some(facing) = all.get(chosen)
                    {
                        picker.give(r, *facing, sheet.picked, sheet.mirrors);
                    }
                }
            }
        });
}

/// What's chosen about the frames picked, down the side.
fn settings(
    ui: &mut Ui,
    picker: &mut Picker,
    clip: &mut Clip,
    facing: Facing,
    sheet: &Sheet<'_>,
) -> Option<Asked> {
    let mut asked = None;
    fields::card(ui, "The sheet", |ui| {
        if let Some(cut) = &mut picker.cut {
            let mut changed = false;
            let lines = Number::whole(1.0, f64::from(MOST_LINES));
            for (label, n) in [("Columns", &mut cut.columns), ("Rows", &mut cut.rows)] {
                changed |= fields::row(ui, label, |ui| {
                    fields::number_box(ui, label, n, &lines, f32::INFINITY).changed()
                });
            }
            if let Some(why) = cut.trouble() {
                fields::tip_line_in(ui, &why, colour::WARNING);
            }
            if changed {
                picker.picks.clear();
                picker.given.clear();
            }
        } else {
            let across = sheet.rows.iter().map(Vec::len).max().unwrap_or(0);
            let rows = sheet.rows.len();
            let words = format!(
                "{} frames, up to {across} across and {rows} down.",
                sheet.pieces.len()
            );
            widgets::sentence(ui, &words);
            if widgets::plain(ui, "Cut it another way").clicked() {
                asked = Some(Asked::OpenSheet);
            }
        }
    });
    let directions = picker.directions(sheet.picked);
    fields::card(ui, "Directions", |ui| {
        fields::checkbox_row(ui, "Each row is a direction", &mut picker.by_rows);
        ui.add_enabled_ui(picker.by_rows, |ui| {
            fields::row(ui, "First row", |ui| {
                let all: Vec<Facing> = Facing::of(Ways::Eight).to_vec();
                let words: Vec<&str> = all.iter().map(|f| f.word()).collect();
                let mut chosen = all.iter().position(|f| *f == picker.first).unwrap_or(0);
                if fields::dropdown(ui, "First row", &mut chosen, &words, f32::INFINITY) {
                    picker.first = all[chosen];
                    picker.given.clear();
                }
            });
            fields::row(ui, "Then goes", |ui| {
                let mut chosen = usize::from(!picker.clockwise);
                let words = ["Clockwise", "The other way round"];
                if fields::dropdown(ui, "Then goes", &mut chosen, &words, f32::INFINITY) {
                    picker.clockwise = chosen == 0;
                    picker.given.clear();
                }
            });
            fields::checkbox_row(ui, "Mirror right for left", &mut clip.mirrors)
                .on_hover_text(MIRRORS);
        });
        let out = picker.facings(sheet.picked, clip.mirrors).1;
        let out = out.iter().filter(|(_, f)| f.is_none()).count();
        if directions && out > 0 {
            let words = format!(
                "{out} more rows than there are directions: {} left out.",
                if out == 1 { "it's" } else { "they're" }
            );
            fields::tip_line_in(ui, &words, colour::WARNING);
        } else if picker.by_rows && sheet.picked.len() == 1 {
            fields::tip_line_in(
                ui,
                &format!(
                    "One row picked: it's for {}.",
                    clip.drawn_way(facing).word()
                ),
                colour::TEXT_META,
            );
        }
    });
    // The animation with these frames alone.
    let mut would = clip.clone();
    would.directions.clear();
    if directions {
        would.ways = Ways::One;
    }
    picker.add_to(&mut would, facing, sheet.pieces, true);
    fields::card(ui, "How it plays", |ui| {
        let shown = if directions {
            picker.shown
        } else {
            would.drawn_way(facing)
        };
        if let Some(way) = ways_ring(ui, &would, shown, sheet.pieces, sheet.drawn) {
            picker.shown = way;
        }
    });
    asked
}

/// The buttons that add the `count` frames picked, in place of those there
/// too when it `had` any, and the one that leaves.
fn buttons(ui: &mut Ui, count: usize, had: bool) -> Option<Asked> {
    let mut asked = None;
    ui.horizontal(|ui| {
        ui.add_enabled_ui(count > 0, |ui| {
            let words = match count {
                0 => "Add frames".to_string(),
                1 => "Add 1 frame".to_string(),
                n => format!("Add {n} frames"),
            };
            if widgets::primary(ui, &words).clicked() {
                asked = Some(Asked::Add { replace: false });
            }
        });
        if widgets::plain(ui, "Cancel").clicked() {
            asked = Some(Asked::Leave);
        }
    });
    if had {
        ui.add_enabled_ui(count > 0, |ui| {
            if widgets::plain(ui, "Replace its frames")
                .on_hover_text(
                    "These take the place of the frames it has now, for the same directions",
                )
                .clicked()
            {
                asked = Some(Asked::Add { replace: true });
            }
        });
    }
    asked
}

/// `clip` playing every way it faces, in a ring as the ways point, or
/// alone when it faces one; the way clicked. `shown` is lit.
pub(super) fn ways_ring(
    ui: &mut Ui,
    clip: &Clip,
    shown: Facing,
    pieces: &[Piece],
    drawn: Drawn,
) -> Option<Facing> {
    let now = ui.input(|i| i.time);
    let ways = Facing::of(clip.ways);
    let alone = ways.len() == 1;
    let wide = ui.available_width().min(268.0);
    let tile = if alone { 96.0 } else { (wide * 0.21).floor() };
    let high = if alone { tile } else { wide };
    let (room, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    let mut clicked = None;
    for &way in ways {
        let frames = clip.own_frames(way);
        let middle = if alone {
            room.center()
        } else {
            // Eighths of a turn from the right, clockwise as seen.
            let all = Facing::of(Ways::Eight);
            let eighth = all.iter().position(|f| *f == way).unwrap_or(0) as f32;
            let turn = eighth * std::f32::consts::FRAC_PI_4;
            room.center() + vec2(turn.cos(), turn.sin()) * (wide - tile) / 2.0
        };
        let square = Rect::from_center_size(middle, vec2(tile, tile));
        let response = ui.interact(square, ui.id().with(("way", way)), Sense::click());
        widgets::tile_back(ui, square, way == shown && !alone, response.hovered());
        #[cfg(test)]
        crate::ui::test_window::note(&response, &format!("Way {}", way.word()));
        let frame = frames.get(clip.frame_at(now, frames.len()));
        let piece = frame.and_then(|name| pieces.iter().find(|p| p.name == *name));
        if let (Some(piece), Some((texture, whole))) = (piece, drawn) {
            let within = square.shrink(4.0);
            let flipped = clip.flips(way);
            let part = piece.rect();
            widgets::paint_piece_facing(ui, within, texture, whole, part, false, false, flipped);
        }
        if response.on_hover_text(way.word()).clicked() {
            clicked = Some(way);
        }
    }
    if !alone {
        let ink = colour::TEXT_PRIMARY;
        widgets::words(
            ui,
            room,
            Align2::CENTER_CENTER,
            shown.word(),
            text::row(),
            ink,
        );
    }
    let fps = f64::from(clip.fps.max(1.0));
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs_f64(1.0 / fps));
    clicked
}

#[cfg(test)]
#[path = "frame_picker_tests.rs"]
mod tests;
