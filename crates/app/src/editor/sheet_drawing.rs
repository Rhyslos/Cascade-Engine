//! Drawing on a sprite sheet's picture: a pencil, a fill, picking a colour
//! and an eraser, for a stray pixel or a recolour, on the sheet's own page.
//! The Draw card's switch turns it on; a stroke is one undo step among the
//! sheet's, and the picture is written as the sheet is saved.

use super::cut_picture::Cutting;
use super::sheet_board::Place;
use super::tile_paint::cells_between;
use crate::library::Piece;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::tool_bar::{ToolButton, tool_bar};
use crate::ui::widgets;
use eframe::egui::{self, Color32, Key, PointerButton, Rect, Sense, Stroke, StrokeKind, Ui, vec2};
use game::palettes::{Rgb, colours_of};
use image::Rgba;
use std::collections::HashMap;

/// The most of the picture's colours offered.
const MOST_COLOURS: usize = 64;
/// How big a pixel is shown before the one under the pointer is outlined.
const OUTLINED_FROM: f32 = 3.0;
/// The eraser's colour: nothing.
const CLEAR: Rgba<u8> = Rgba([0; 4]);

/// What a press on the picture does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tool {
    #[default]
    Pencil,
    Fill,
    Pick,
    Erase,
}

impl Tool {
    /// Every tool in the bar's order, its icon, words and key: the painting
    /// tools' keys where they do the same.
    const ALL: [(Self, Icon, &'static str, Key); 4] = [
        (Self::Pencil, Icon::Pencil, "Pencil", Key::B),
        (
            Self::Fill,
            Icon::Fill,
            "Fill, inside the piece clicked: with Shift, every pixel of that colour in it",
            Key::G,
        ),
        (
            Self::Pick,
            Icon::Eyedropper,
            "Pick a colour from the picture",
            Key::I,
        ),
        (Self::Erase, Icon::Eraser, "Erase", Key::E),
    ];
}

/// One pixel a stroke changed.
#[derive(Debug, Clone, Copy)]
struct Change {
    at: [u32; 2],
    was: Rgba<u8>,
    now: Rgba<u8>,
}

/// A stroke going on: what its pixels were, and where it last was.
#[derive(Debug)]
struct Going {
    tool: Tool,
    was: HashMap<[u32; 2], Rgba<u8>>,
    last: Option<(i32, i32)>,
}

/// The drawing on a sheet's picture: the tool in hand, and the strokes made,
/// to go back and forth through.
#[derive(Debug)]
pub(super) struct Drawing {
    /// Whether the page is for drawing now.
    pub(super) on: bool,
    tool: Tool,
    colour: [f32; 4],
    /// The picture's colours, the most used first, then those drawn with.
    colours: Vec<Rgb>,
    going: Option<Going>,
    /// The strokes since the picture was read, those undone after `drawn`.
    strokes: Vec<Vec<Change>>,
    /// How many strokes had been made when the picture was read, how many
    /// are on it now, and how many were when it was saved; none when those
    /// can't be come back to.
    read_at: usize,
    drawn: usize,
    saved: Option<usize>,
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            on: false,
            tool: Tool::default(),
            colour: [0.0, 0.0, 0.0, 1.0],
            colours: Vec::new(),
            going: None,
            strokes: Vec::new(),
            read_at: 0,
            drawn: 0,
            saved: Some(0),
        }
    }
}

/// `pixel` as a colour box has it.
fn shares(pixel: Rgba<u8>) -> [f32; 4] {
    pixel.0.map(|v| f32::from(v) / 255.0)
}

/// Whether two pixels look the same: wholly see-through ones all do.
fn alike(a: Rgba<u8>, b: Rgba<u8>) -> bool {
    a == b || (a.0[3] == 0 && b.0[3] == 0)
}

/// The pixels a fill at `at` changes, inside `area` (left, top, width,
/// height): those alike and joined to it by their sides, or with
/// `everywhere` all those alike.
fn filled(
    picture: &image::RgbaImage,
    at: [u32; 2],
    area: [u32; 4],
    everywhere: bool,
) -> Vec<[u32; 2]> {
    let [left, top, w, h] = area;
    let from = *picture.get_pixel(at[0], at[1]);
    let like = |[x, y]: [u32; 2]| alike(*picture.get_pixel(x, y), from);
    if everywhere {
        return (top..top + h)
            .flat_map(|y| (left..left + w).map(move |x| [x, y]))
            .filter(|p| like(*p))
            .collect();
    }
    let mut seen = vec![false; w as usize * h as usize];
    let mut found = Vec::new();
    let mut next = vec![at];
    while let Some([x, y]) = next.pop() {
        let spot = (y - top) as usize * w as usize + (x - left) as usize;
        if std::mem::replace(&mut seen[spot], true) || !like([x, y]) {
            continue;
        }
        found.push([x, y]);
        if x > left {
            next.push([x - 1, y]);
        }
        if x + 1 < left + w {
            next.push([x + 1, y]);
        }
        if y > top {
            next.push([x, y - 1]);
        }
        if y + 1 < top + h {
            next.push([x, y + 1]);
        }
    }
    found
}

/// Whether the box `area` (left, top, width, height) holds the pixel `at`.
fn holds(area: [u32; 4], at: [u32; 2]) -> bool {
    (0..2).all(|n| at[n] >= area[n] && at[n] - area[n] < area[n + 2])
}

/// The box boxes `a` and `b`, which share a pixel, have in common.
fn both(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    let from = [a[0].max(b[0]), a[1].max(b[1])];
    let to = |n: usize| (a[n] + a[n + 2]).min(b[n] + b[n + 2]);
    [from[0], from[1], to(0) - from[0], to(1) - from[1]]
}

/// Shows `cutting`'s picture anew where its `pixels` changed.
fn show_anew(cutting: &mut Cutting, pixels: impl Iterator<Item = [u32; 2]> + Clone) {
    let (Some(left), Some(right)) = (
        pixels.clone().map(|p| p[0]).min(),
        pixels.clone().map(|p| p[0]).max(),
    ) else {
        return;
    };
    let top = pixels.clone().map(|p| p[1]).min().unwrap_or(0);
    let bottom = pixels.map(|p| p[1]).max().unwrap_or(0);
    let [w, h] = [right - left + 1, bottom - top + 1];
    let part = image::imageops::crop_imm(&cutting.picture, left, top, w, h).to_image();
    cutting.texture.set_partial(
        [left as usize, top as usize],
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], part.as_raw()),
        egui::TextureOptions::NEAREST,
    );
}

impl Drawing {
    /// How many strokes are on the picture: a place among the undo steps.
    pub(super) fn drawn(&self) -> usize {
        self.drawn
    }

    /// Whether the picture differs from its file.
    pub(super) fn unsaved(&self) -> bool {
        self.saved != Some(self.drawn)
    }

    /// Notes the picture as it is now as its file's.
    pub(super) fn saved(&mut self) {
        self.saved = Some(self.drawn);
    }

    /// Starts again on a `picture` just read: earlier strokes can't be come
    /// back to.
    pub(super) fn start_on(&mut self, picture: &image::RgbaImage) {
        self.going = None;
        self.strokes.clear();
        self.read_at = self.drawn;
        self.saved();
        self.colours = colours_of(picture);
        self.colours.truncate(MOST_COLOURS);
        if let Some([r, g, b]) = self.colours.first() {
            self.colour = shares(Rgba([*r, *g, *b, 255]));
        }
    }

    /// Goes back or on to when `drawn` strokes were on the picture, as far
    /// as they're still known.
    pub(super) fn go_to(&mut self, drawn: usize, cutting: &mut Cutting) {
        let target = drawn.clamp(self.read_at, self.read_at + self.strokes.len());
        while self.drawn != target {
            let back = self.drawn > target;
            let at = if back { self.drawn - 1 } else { self.drawn };
            let stroke = &self.strokes[at - self.read_at];
            for change in stroke {
                let pixel = if back { change.was } else { change.now };
                cutting.picture.put_pixel(change.at[0], change.at[1], pixel);
            }
            show_anew(cutting, stroke.iter().map(|c| c.at));
            self.drawn = if back { at } else { at + 1 };
        }
    }

    /// Sets `pixels` to `to`, as part of the stroke going on.
    fn put(&mut self, cutting: &mut Cutting, pixels: &[[u32; 2]], to: Rgba<u8>) {
        let Some(going) = &mut self.going else {
            return;
        };
        for [x, y] in pixels {
            let pixel = cutting.picture.get_pixel_mut(*x, *y);
            going.was.entry([*x, *y]).or_insert(*pixel);
            *pixel = to;
        }
        show_anew(cutting, pixels.iter().copied());
    }

    /// Ends the stroke going on, if one is: whether it changed the picture.
    pub(super) fn end_stroke(&mut self, cutting: &Cutting) -> bool {
        let Some(going) = self.going.take() else {
            return false;
        };
        let changes: Vec<Change> = going
            .was
            .into_iter()
            .map(|([x, y], was)| Change {
                at: [x, y],
                was,
                now: *cutting.picture.get_pixel(x, y),
            })
            .filter(|c| !alike(c.was, c.now))
            .collect();
        if changes.is_empty() {
            return false;
        }
        if self.saved.is_some_and(|saved| saved > self.drawn) {
            self.saved = None;
        }
        self.strokes.truncate(self.drawn - self.read_at);
        self.strokes.push(changes);
        self.drawn += 1;
        let [r, g, b, a] = self.pixel().0;
        if going.tool != Tool::Erase && a > 0 && !self.colours.contains(&[r, g, b]) {
            self.colours.push([r, g, b]);
        }
        true
    }

    /// The colour in hand, as a pixel.
    fn pixel(&self) -> Rgba<u8> {
        Rgba(
            self.colour
                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8),
        )
    }

    /// Presses or drags the `tool` to pixel `at` of the picture, which may be
    /// off it. Nothing outside the box `room` changes, and a fill stays inside
    /// the one of `pieces` it's on.
    fn press(
        &mut self,
        cutting: &mut Cutting,
        pieces: &[Piece],
        room: [u32; 4],
        at: (i32, i32),
        tool: Tool,
        everywhere: bool,
    ) {
        let first = self.going.is_none();
        let going = self.going.get_or_insert_with(|| Going {
            tool,
            was: HashMap::new(),
            last: None,
        });
        let tool = going.tool;
        let from = going.last.replace(at).unwrap_or(at);
        let on_it = |(x, y): (i32, i32)| {
            let at = [u32::try_from(x).ok()?, u32::try_from(y).ok()?];
            holds(room, at).then_some(at)
        };
        let to = if tool == Tool::Erase {
            CLEAR
        } else {
            self.pixel()
        };
        match (tool, on_it(at)) {
            (Tool::Pencil | Tool::Erase, _) => {
                let line = cells_between(from, at).into_iter();
                let pixels: Vec<[u32; 2]> = line.filter_map(on_it).collect();
                self.put(cutting, &pixels, to);
            }
            (Tool::Fill, Some([x, y])) if first => {
                let inside = pieces.iter().map(Piece::rect).find(|r| holds(*r, [x, y]));
                let area = inside.map_or(room, |r| both(r, room));
                let pixels = filled(&cutting.picture, [x, y], area, everywhere);
                self.put(cutting, &pixels, to);
            }
            (Tool::Pick, Some([x, y])) => {
                let pixel = *cutting.picture.get_pixel(x, y);
                if pixel.0[3] > 0 {
                    self.colour = shares(pixel);
                }
            }
            _ => {}
        }
    }

    /// Draws in `place` on the board: the tool in hand with the left button, the eraser with the
    /// right. Whether a stroke that changed the picture just ended.
    pub(super) fn on_board(
        &mut self,
        ui: &mut Ui,
        response: &egui::Response,
        place: &Place,
        cutting: &mut Cutting,
        pieces: &[Piece],
    ) -> bool {
        let (shown, zoom) = (place.shown, place.zoom);
        self.tools(ui, response.rect);
        let (right, shift, pointer) = ui.input(|i| {
            (
                i.pointer.button_down(PointerButton::Secondary),
                i.modifiers.shift,
                i.pointer.latest_pos(),
            )
        });
        let pixel = pointer.map(|at| {
            let [x, y]: [f32; 2] = ((at - shown.min) / zoom.max(f32::EPSILON)).into();
            (x.floor() as i32, y.floor() as i32)
        });
        let middle = ui.input(|i| i.pointer.middle_down());
        let pressed = response.is_pointer_button_down_on() && !middle;
        if pressed && let Some(at) = pixel {
            let tool = if right { Tool::Erase } else { self.tool };
            self.press(cutting, pieces, place.area, at, tool, shift);
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if let (Some((x, y)), true) = (pixel, zoom >= OUTLINED_FROM) {
                let corner = shown.min + vec2(x as f32, y as f32) * zoom;
                let under = Rect::from_min_size(corner, vec2(zoom, zoom)).intersect(place.rect);
                let line = Stroke::new(1.0, colour::TEXT_EMPHASIS);
                let painter = ui.painter().with_clip_rect(response.rect);
                painter.rect_stroke(under, 0.0, line, StrokeKind::Outside);
            }
        }
        !pressed && self.end_stroke(cutting)
    }

    /// The tools' bar at the board's foot, and their keys; Esc stops drawing.
    fn tools(&mut self, ui: &mut Ui, board: Rect) {
        if !ui.ctx().text_edit_focused() {
            for (tool, _, _, key) in Tool::ALL {
                if ui.input(|i| i.modifiers.is_none() && widgets::pressed_alone(i, key)) {
                    self.tool = tool;
                }
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) && !egui::Popup::is_any_open(ui.ctx()) {
                self.on = false;
            }
        }
        let buttons = Tool::ALL.map(|(tool, icon, name, key)| ToolButton {
            icon,
            name,
            key: Some(key),
            on: self.tool == tool,
        });
        let foot = board.bottom() - size::TOOL_BAR_GAP - size::GAP * 3.0;
        let (_, clicked, _) = tool_bar(ui, board, foot, "sheet drawing", &buttons);
        if let Some(n) = clicked {
            self.tool = Tool::ALL[n].0;
        }
    }

    /// The Draw card: its switch, the colour in hand and the picture's
    /// colours. Whether drawing was just turned on.
    pub(super) fn card(&mut self, ui: &mut Ui) -> bool {
        let mut on = self.on;
        let (flipped, ()) = fields::card_with_switch(ui, "Draw", &mut on, ["Off", "Draw"], |ui| {
            if !self.on {
                fields::tip_line(
                    ui,
                    "Fix a stray pixel or recolour a piece on the picture itself: a pencil, a fill and the picture's colours.",
                );
                return;
            }
            fields::row(ui, "Colour", |ui| {
                fields::colour_box(ui, "Colour", &mut self.colour, false);
            });
            self.swatches(ui);
            fields::tip_line(
                ui,
                "Click a colour to draw with it. The right button erases. A fill stays inside the piece clicked; with Shift it changes every pixel of that colour in it. Ctrl + S saves the picture with the sheet.",
            );
        });
        self.on = on;
        flipped && on
    }

    /// The picture's colours, a click taking one up.
    fn swatches(&mut self, ui: &mut Ui) {
        let [r, g, b, _] = self.pixel().0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
            for colour_at in self.colours.clone() {
                let side = size::SWATCH + 4.0;
                let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
                let [cr, cg, cb] = colour_at;
                let hex = format!("#{cr:02X}{cg:02X}{cb:02X}");
                #[cfg(test)]
                crate::ui::test_window::note(&response, &hex);
                let round = size::radius::SMALL - 1;
                let painter = ui.painter();
                painter.rect_filled(rect.shrink(2.0), round, Color32::from_rgb(cr, cg, cb));
                if colour_at == [r, g, b] {
                    let line = Stroke::new(1.5, colour::TEXT_EMPHASIS);
                    painter.rect_stroke(rect, round, line, StrokeKind::Inside);
                }
                if response.on_hover_text(hex).clicked() {
                    self.colour = shares(Rgba([cr, cg, cb, 255]));
                }
            }
        });
        if self.colours.is_empty() {
            widgets::label(ui, "Nothing drawn yet", text::small(), colour::TEXT_META);
        }
    }
}

/// `picture` as a PNG file's bytes.
pub(super) fn png_of(picture: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(bytes.into_inner())
}

#[cfg(test)]
#[path = "sheet_drawing_tests.rs"]
mod tests;
