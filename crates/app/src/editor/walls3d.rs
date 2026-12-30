//! Drawing walls in a 3D level, corner by corner: each wall clicked out from the last,
//! a piece of its own joining the two, all of them one block.

use super::Editor;
use super::block_tool3d::Sheet;
use super::handles3d::{plain, stepped, words_at};
use super::view3d::{View3, line3};
use crate::ui::fields::{self, Number};
use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use blocks::{Block, Corners, Trouble};
use eframe::egui::{self, PointerButton, Pos2, Rect, vec2};
use game::in3d::{Place3, Shape3, V3, along};
use game::world::EntityId;

/// How near the first corner, in points, the mouse closes them.
const NEAR: f32 = 14.0;
/// How low and how high walls can be drawn.
const HIGH: [f32; 2] = [0.05, 100.0];

/// How walls are drawn next.
#[derive(Debug, Clone)]
pub(super) struct NewWalls {
    high: f32,
    corners: Corners,
    /// The material of the pieces that join them: empty for the walls' own.
    corner_of: String,
    /// The turns they land on, in degrees: 0 for any.
    turning: f32,
    drawn: Option<Drawn>,
}

impl Default for NewWalls {
    fn default() -> Self {
        Self {
            high: 3.0,
            corners: Corners::Square,
            corner_of: String::new(),
            turning: 15.0,
            drawn: None,
        }
    }
}

/// Walls that are being drawn.
#[derive(Debug, Clone)]
struct Drawn {
    /// The level place they stand on.
    sheet: Sheet,
    /// Their corners on it.
    line: Vec<[f32; 2]>,
    /// The first wall's there, and how high it is is being said: where the mouse was as
    /// that began, and how high by then.
    rises: Option<(Pos2, f32)>,
    /// How it was after each wall: how many corners, whether it's closed, and it.
    made: Vec<Made>,
    id: Option<EntityId>,
}

#[derive(Debug, Clone, PartialEq)]
struct Made {
    corners: usize,
    shape: Shape3,
    at: V3,
}

impl NewWalls {
    /// Whether some are being drawn.
    #[cfg(test)]
    pub(super) fn is_drawing(&self) -> bool {
        self.drawn.is_some()
    }

    /// Stops there: what's drawn stays.
    pub(super) fn stop(&mut self) {
        self.drawn = None;
    }

    /// What the mouse does now.
    pub(super) fn hints(&self) -> &'static [(&'static str, &'static str)] {
        match &self.drawn {
            None => &[
                ("Click", "the first corner"),
                ("Ctrl", "off the grid"),
                ("Esc", "stop"),
            ],
            Some(drawn) if drawn.rises.is_some() => &[
                ("Up, down", "how high"),
                ("Click", "there"),
                ("Esc", "not these"),
            ],
            Some(drawn) if drawn.line.len() < 3 => &[
                ("Click", "each corner"),
                ("Alt", "any angle"),
                ("Ctrl", "off the grid"),
                ("Esc", "stops there"),
            ],
            Some(_) => &[
                ("Click", "each corner"),
                ("Click the first", "closes it"),
                ("Alt", "any angle"),
                ("Esc", "stops there"),
            ],
        }
    }
}

/// Where the corner after those of `line` lands for the mouse `at`: on steps this long,
/// and turned from right by so many degrees at a time, 0 for any.
fn lands(line: &[[f32; 2]], at: [f32; 2], step: f32, turning: f32) -> [f32; 2] {
    let Some(last) = line.last().filter(|_| turning > 0.0) else {
        return at.map(|v| stepped(v, step));
    };
    let by = [at[0] - last[0], at[1] - last[1]];
    let turns = (by[1].atan2(by[0]).to_degrees() / turning).round() * turning;
    let (sin, cos) = turns.to_radians().sin_cos();
    // Slanted halfway, the grid's corners are farther apart.
    let is_slanted = ((turns.rem_euclid(90.0)) - 45.0).abs() < 0.01;
    let step = if is_slanted {
        step * std::f32::consts::SQRT_2
    } else {
        step
    };
    let far = stepped(by[0] * cos + by[1] * sin, step).max(0.0);
    // Without the hair a turn's off by.
    let clean = |v: f32| (v * 1.0e4).round() / 1.0e4 + 0.0;
    [clean(last[0] + cos * far), clean(last[1] + sin * far)]
}

impl Editor {
    /// The mouse with walls to draw in hand. Whether it's theirs now.
    pub(super) fn draw_walls3(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view: &View3,
    ) -> bool {
        self.follow_walls3();
        let (now, pressed, keys) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.button_pressed(PointerButton::Primary),
                i.modifiers,
            )
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.stop_walls3();
            return true;
        }
        let Some(now) = now else {
            return true;
        };
        let is_over = response.hovered() || response.is_pointer_button_down_on();
        if is_over {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        ui.ctx().request_repaint();
        let clicked = pressed && is_over;
        let walls = &self.block_tool.new_walls;
        let Some(drawn) = &walls.drawn else {
            if clicked && !keys.alt {
                self.begin_walls3(view, now, keys.command);
            }
            return is_over && !keys.alt;
        };
        if let Some((began, was)) = drawn.rises {
            let first = drawn.line[1];
            let step = self.walls_step3(keys.command);
            let by = self.pulled_to(view, &drawn.sheet.clone(), first, (began, now));
            let high = stepped(was + by, step).clamp(HIGH[0], HIGH[1]);
            self.block_tool.new_walls.high = high;
            if clicked {
                if let Some(drawn) = &mut self.block_tool.new_walls.drawn {
                    drawn.rises = None;
                }
                self.make_walls3(false);
            }
            return true;
        }
        if !clicked {
            return true;
        }
        let Some((to, closes)) = self.next_corner3(view, now, keys) else {
            return true;
        };
        let Some(drawn) = &mut self.block_tool.new_walls.drawn else {
            return true;
        };
        if closes {
            if self.make_walls3(true) {
                self.block_tool.new_walls.stop();
            }
            return true;
        }
        if drawn.line.last() == Some(&to) {
            // Clicked where it is already: that's all of them.
            if drawn.line.len() > 1 {
                self.stop_walls3();
            }
            return true;
        }
        drawn.line.push(to);
        if drawn.id.is_none() {
            let high = self.block_tool.new_walls.high;
            if let Some(drawn) = &mut self.block_tool.new_walls.drawn {
                drawn.rises = Some((now, high));
            }
        } else if !self.make_walls3(false)
            && let Some(drawn) = &mut self.block_tool.new_walls.drawn
        {
            drawn.line.pop();
        }
        true
    }

    /// The steps their corners land on: none held free.
    fn walls_step3(&self, free: bool) -> f32 {
        if free {
            0.0
        } else {
            self.snapping.steps3().step
        }
    }

    /// The first corner, on what's under the window point `at`.
    fn begin_walls3(&mut self, view: &View3, at: Pos2, free: bool) {
        let Some((_, on)) = self.sheet_at(view, at) else {
            return;
        };
        let sheet = Sheet::new(on, [0.0, 1.0, 0.0], None);
        let line = vec![lands(&[], sheet.on(on), self.walls_step3(free), 0.0)];
        self.block_tool.new_walls.drawn = Some(Drawn {
            sheet,
            line,
            rises: None,
            made: Vec::new(),
            id: None,
        });
    }

    /// Where a click would put the next corner, and whether that closes them.
    fn next_corner3(
        &self,
        view: &View3,
        at: Pos2,
        keys: egui::Modifiers,
    ) -> Option<([f32; 2], bool)> {
        let drawn = self.block_tool.new_walls.drawn.as_ref()?;
        let first = drawn.line[0];
        let near = |high: f32| {
            let on = view.screen_of(drawn.sheet.point(first, high));
            on.is_some_and(|(on, _)| on.distance(at) < NEAR)
        };
        if drawn.line.len() > 2 && (near(0.0) || near(self.block_tool.new_walls.high)) {
            return Some((first, true));
        }
        let on = drawn.sheet.on(drawn.sheet.crossed(view.line(at))?);
        let turning = if keys.alt {
            0.0
        } else {
            self.block_tool.new_walls.turning
        };
        let step = self.walls_step3(keys.command);
        Some((lands(&drawn.line, on, step, turning), false))
    }

    /// Stops drawing them, what's there staying; with none begun, puts the tool down.
    fn stop_walls3(&mut self) {
        let Some(drawn) = self.block_tool.new_walls.drawn.take() else {
            self.block_tool.turn(false);
            return;
        };
        if let Some(made) = drawn.made.last() {
            self.message = Some(match made.corners {
                2 => "One wall drawn".to_string(),
                n => format!("Walls drawn, with {} corners", n),
            });
        }
    }

    /// Goes back to as many corners as there are walls for, as when one's undone.
    fn follow_walls3(&mut self) {
        let Some(drawn) = &mut self.block_tool.new_walls.drawn else {
            return;
        };
        let Some(id) = drawn.id else {
            return;
        };
        let shape = self.world.in3d(id).and_then(|is| is.shape.as_ref());
        let at = self.world.place3(id).map(|place| place.at);
        let is = |made: &Made| shape == Some(&made.shape) && at == Some(made.at);
        if drawn.made.last().is_some_and(is) {
            return;
        }
        while drawn.made.last().is_some_and(|made| !is(made)) {
            drawn.made.pop();
        }
        match drawn.made.last() {
            Some(made) => drawn.line.truncate(made.corners),
            None => self.block_tool.new_walls.stop(),
        }
    }

    /// The block they are, with corners on `line`, and the shape it is in a level.
    fn walls_of3(&self, line: &[[f32; 2]], closed: bool) -> Result<(Shape3, V3), Trouble> {
        let tool = &self.block_tool;
        let mut block = self.walls_block3(line, closed)?;
        let mut shape = Shape3::default();
        shape.wear(&tool.material);
        let joins: Vec<usize> = (0..block.faces.len())
            .filter(|n| block.faces[*n].wears > 0)
            .collect();
        block.faces.iter_mut().for_each(|face| face.wears = 0);
        let at = shape.be_block(&block)?;
        let of = &tool.new_walls.corner_of;
        if !of.is_empty()
            && let Some(number) = shape.number_of(of)
            && let Some(mut block) = shape.block()
        {
            for n in joins {
                block.faces[n].wears = number;
            }
            shape.be_block(&block)?;
        }
        Ok((shape, at))
    }

    fn walls_block3(&self, line: &[[f32; 2]], closed: bool) -> Result<Block, Trouble> {
        let tool = &self.block_tool;
        let line: Vec<[f64; 2]> = line.iter().map(|at| at.map(f64::from)).collect();
        let size = [tool.walls, tool.new_walls.high].map(f64::from);
        Block::walls(&line, closed, size, tool.new_walls.corners)
    }

    /// Has the level's walls be what's drawn: one undo step. Whether they can.
    fn make_walls3(&mut self, closed: bool) -> bool {
        let Some(drawn) = self.block_tool.new_walls.drawn.clone() else {
            return false;
        };
        let (shape, by) = match self.walls_of3(&drawn.line, closed) {
            Ok(made) => made,
            Err(why) => {
                self.message = Some(why.words().to_string());
                return false;
            }
        };
        let at = along(drawn.sheet.point([0.0; 2], 0.0), by, 1.0);
        let id = match drawn.id.filter(|id| self.world.get(*id).is_some()) {
            Some(id) => {
                let is = self.world.get_mut(id).and_then(|e| e.in3d.as_deref_mut());
                if let Some(is) = is {
                    is.shape = Some(shape);
                }
                if let Some(place) = self.world.place3(id) {
                    self.world.put3(id, &Place3 { at, ..place });
                }
                id
            }
            None => {
                let name = super::commands::free_name(&self.world, "Walls");
                self.stand_shape3(&name, shape, &game::in3d::In3d::at(at).place())
            }
        };
        let step = super::selection::step_name(&self.world, "Draw a wall of", &[id]);
        self.commit(&step);
        self.message = Some(step);
        self.selection.only(id);
        let is = self.world.in3d(id).and_then(|is| is.shape.clone());
        let at = self.world.place3(id).map(|place| place.at);
        if let Some(((shape, at), drawn)) = is.zip(at).zip(self.block_tool.new_walls.drawn.as_mut())
        {
            drawn.id = Some(id);
            drawn.made.push(Made {
                corners: drawn.line.len(),
                shape,
                at,
            });
        }
        true
    }

    /// The wall a click would add, how long it is and how far it turns, and the corners
    /// there are.
    pub(super) fn draw_new_walls3(&self, ui: &egui::Ui, view: &View3) {
        let walls = &self.block_tool.new_walls;
        let Some(drawn) = &walls.drawn else {
            return;
        };
        let painter = ui.painter().with_clip_rect(view.picture);
        let sheet = &drawn.sheet;
        let (at, keys) = ui.input(|i| (i.pointer.latest_pos(), i.modifiers));
        let next = at.and_then(|at| self.next_corner3(view, at, keys));
        let next = next.filter(|_| drawn.rises.is_none());
        let closes = next.is_some_and(|(_, closes)| closes);
        let mut line = drawn.line.clone();
        line.extend(next.filter(|(_, closes)| !closes).map(|(to, _)| to));
        let count = line.len();
        // The last wall and the one before it, for the corner between: that one's own
        // five sides come first.
        let from = count.saturating_sub(3);
        let (made, skips) = if closes {
            (self.walls_block3(&line, true), 0)
        } else {
            let all = self.walls_block3(&line, false).map(|_| ());
            let last = self.walls_block3(&line[from..], false);
            (all.and(last), if count > 2 { 5 } else { 0 })
        };
        let is_new = count > 1 && (closes || line[count - 1] != line[count - 2]);
        let screen = |at: V3| view.screen_of(at).map(|(at, _)| at);
        match made {
            Ok(block) if is_new => {
                let base = sheet.point([0.0; 2], 0.0);
                let own = |n: u32| along(base, block.corners[n as usize].map(|v| v as f32), 1.0);
                for piece in block.pieces() {
                    let three = piece.corners.map(|n| screen(own(n)));
                    if (piece.face as usize) >= skips
                        && let [Some(a), Some(b), Some(c)] = three
                    {
                        let fill = colour::ACCENT.gamma_multiply(0.12);
                        let none = egui::Stroke::NONE;
                        painter.add(egui::Shape::convex_polygon(vec![a, b, c], fill, none));
                    }
                }
                for face in block.faces.iter().skip(skips) {
                    for [a, b] in face.edges().filter(|[a, b]| a < b) {
                        line3(&painter, view, [own(a), own(b)], colour::ACCENT);
                    }
                }
            }
            Err(_) if is_new => {
                let ends = [line[count - 2], line[count - 1]].map(|at| sheet.point(at, 0.0));
                line3(&painter, view, ends, colour::ERROR);
            }
            _ => {}
        }
        let high = if drawn.id.is_some() || drawn.rises.is_some() {
            walls.high
        } else {
            0.0
        };
        for (n, at) in drawn.line.iter().enumerate() {
            if let Some(on) = screen(sheet.point(*at, high)) {
                let wide = if n == 0 && closes { 12.0 } else { 8.0 };
                let room = Rect::from_center_size(on, vec2(wide, wide));
                let edge = egui::Stroke::new(1.0, colour::VIEWPORT);
                let kind = egui::StrokeKind::Outside;
                painter.rect(room, 1.0, colour::ACCENT, edge, kind);
            }
        }
        if count < 2 || (!is_new && drawn.rises.is_none()) {
            return;
        }
        let [a, b] = if closes {
            [line[count - 1], line[0]]
        } else {
            [line[count - 2], line[count - 1]]
        };
        let by = [b[0] - a[0], b[1] - a[1]];
        let middle = sheet.point([0, 1].map(|n| 0.5 * (a[n] + b[n])), 0.0);
        if let Some(on) = screen(middle) {
            let words = format!("{} m", plain(by[0].hypot(by[1])));
            words_at(ui, &painter, on + vec2(10.0, 14.0), &words, true);
        }
        if drawn.rises.is_some()
            && let Some(on) = screen(sheet.point(b, 0.5 * walls.high))
        {
            let words = format!("{} m high", plain(walls.high));
            words_at(ui, &painter, on + vec2(14.0, 0.0), &words, true);
        }
        let before = if closes {
            count.checked_sub(2)
        } else {
            count.checked_sub(3)
        };
        if let Some(before) = before.map(|n| line[n])
            && let Some(on) = screen(sheet.point(a, high))
        {
            let was = [a[0] - before[0], a[1] - before[1]];
            let turned = (was[0] * by[1] - was[1] * by[0]).atan2(was[0] * by[0] + was[1] * by[1]);
            let turned = turned.to_degrees().abs().round();
            words_at(
                ui,
                &painter,
                on + vec2(-52.0, -6.0),
                &format!("{turned}°"),
                true,
            );
        }
    }

    /// How walls drawn next are.
    pub(super) fn new_walls_card(&mut self, ui: &mut egui::Ui) {
        let materials = self.material_file_choices();
        let tool = &mut self.block_tool;
        let metres = |ui: &mut egui::Ui, label: &str, value: &mut f32, [least, most]: [f32; 2]| {
            fields::row(ui, label, |ui| {
                let number = Number {
                    range: f64::from(least)..=f64::from(most),
                    speed: 0.01,
                    ..Number::default()
                };
                fields::number_box(ui, label, value, &number.unit(" m"), f32::INFINITY);
            });
        };
        fields::card(ui, "New walls", |ui| {
            super::materials::file_row(ui, "Made of", &mut tool.material, &materials);
            metres(ui, "Thick", &mut tool.walls, [0.01, 10.0]);
            metres(ui, "High", &mut tool.new_walls.high, HIGH);
            fields::row(ui, "Corners", |ui| {
                let choices = [
                    (Corners::Square, "Square"),
                    (Corners::Pointed, "Pointed"),
                    (Corners::Round, "Round"),
                ];
                widgets::segmented(ui, "Corners", &mut tool.new_walls.corners, &choices);
            });
            let same = "Same as the wall";
            let of = &mut tool.new_walls.corner_of;
            super::materials::file_row_or(ui, "Corner of", of, &materials, same);
            fields::tip_line(
                ui,
                "Two walls never run into each other: a piece of its own joins them, square where they meet square and angled where they don't. It can be made of something else, for posts.",
            );
        });
        ui.add_space(size::CARD_GAP);
        fields::card(ui, "Turning", |ui| {
            fields::row(ui, "Steps of", |ui| {
                let number = Number {
                    range: 0.0..=90.0,
                    speed: 1.0,
                    ..Number::default()
                };
                let turning = &mut tool.new_walls.turning;
                fields::number_box(ui, "Steps of", turning, &number.unit("°"), f32::INFINITY);
            });
            fields::tip_line(ui, "Hold Alt for any angle.");
        });
    }
}

#[cfg(test)]
#[path = "walls3d_tests.rs"]
mod tests;
