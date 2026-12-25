//! The Screen page's pen: drawing a shape point by point, and moving,
//! bending, adding and taking away the points of one that's drawn.

use super::screen_canvas::{Canvas, ends_moved};
use super::screen_draw::{Drawn, Ground, box_of, draw_shape};
use super::screen_page::OpenScreen;
use super::screen_tools::pin_near;
use crate::ui::theme::{colour, size};
use eframe::egui::{self, Color32, Rect, Ui, pos2};
use game::screens::{self, Element, Shows};
use game::shapes::{MOST_POINTS, Point, as_shares, in_place, is_on, outline, smooth, split};

/// What the pen is doing on a page.
#[derive(Debug, Default)]
pub(super) struct Pen {
    /// The points put down so far of a shape being drawn, in the screen's
    /// pixels.
    drawing: Vec<Point>,
    /// The point picked of the shape picked.
    pub(super) point: Option<usize>,
    /// What's being dragged, and the shape as it was when it was pressed.
    held: Option<Held>,
}

/// A press being dragged.
#[derive(Debug, Clone)]
enum Held {
    /// The bend of the point just put down.
    New,
    /// A point of the picked shape, or one of its bends.
    Old {
        part: Part,
        /// Where on the screen it was pressed.
        from: egui::Pos2,
        points: Vec<Point>,
        rect: Rect,
        offset: [f32; 2],
        size: [f32; 2],
    },
}

/// What of a point is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Point(usize),
    Before(usize),
    After(usize),
}

/// How near a point or a bend a press takes it, in points on the screen.
const REACH: f32 = 7.0;
/// How big a point is drawn, across.
const MARK: f32 = 8.0;

impl Pen {
    /// Lets go of the shape being drawn, or the point picked; whether there
    /// was one.
    pub(super) fn let_go(&mut self) -> bool {
        let had = !self.drawing.is_empty() || self.point.is_some();
        *self = Self::default();
        had
    }
}

/// The picked part of `page`, if it's a shape: its place in the list.
fn picked_shape(page: &OpenScreen) -> Option<usize> {
    let at = page.picked?;
    let element = page.screen.elements.get(at)?;
    matches!(element.shows, Shows::Shape { .. }).then_some(at)
}

/// Takes away the point picked of the shape picked; whether there was one.
/// A shape needs two.
pub(super) fn remove_point(page: &mut OpenScreen) -> bool {
    let (Some(at), Some(n)) = (picked_shape(page), page.pen.point) else {
        return false;
    };
    let element = &mut page.screen.elements[at];
    let Shows::Shape { points, .. } = &mut element.shows else {
        return false;
    };
    if n >= points.len() || points.len() <= 2 {
        return n < points.len();
    }
    points.remove(n);
    page.pen.point = None;
    true
}

/// Makes the point `n` of `points` sharp, or bends the line through it.
pub(super) fn bend(points: &mut [Point], n: usize, closed: bool, round: bool) {
    if round {
        smooth(points, n, closed);
    } else if let Some(point) = points.get_mut(n) {
        *point = Point::sharp(point.at);
    }
}

/// The pen in hand over the canvas: with a shape picked, its points; and
/// anywhere else, a new one drawn point by point.
pub(super) fn pen(
    ui: &Ui,
    page: &mut OpenScreen,
    on: &Canvas<'_>,
    boxes: &[Drawn],
    ground: &Ground,
) {
    if on.response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    let inside = |at: egui::Pos2| ((at - ground.origin) / ground.scale).to_pos2();
    let pressed = ui
        .input(|i| {
            let down = i
                .pointer
                .primary_pressed()
                .then(|| i.pointer.interact_pos());
            down.flatten()
        })
        .filter(|_| on.response.contains_pointer());
    let pointer = ui.ctx().pointer_latest_pos();
    let alt = ui.input(|i| i.modifiers.alt);
    let picked = picked_shape(page).filter(|_| page.pen.drawing.is_empty());
    let rect = picked.and_then(|at| boxes.iter().find(|d| d.element == at).map(|d| d.rect));
    if let Some(at) = pressed {
        let taken = picked
            .zip(rect)
            .is_some_and(|(shape, rect)| press_shape(page, shape, rect, ground, at, alt));
        if !taken {
            press_new(page, on, ground, at, inside(at).round());
        }
    }
    if let (Some(held), Some(now)) = (page.pen.held.clone(), pointer) {
        match held {
            Held::New => {
                if let Some(point) = page.pen.drawing.last_mut() {
                    let bend = (inside(now) - egui::Pos2::from(point.at)).round();
                    // A click that shook isn't a bend.
                    let bend = if bend.length() * ground.scale < REACH / 2.0 {
                        egui::Vec2::ZERO
                    } else {
                        bend
                    };
                    point.after = bend.into();
                    point.before = (-bend).into();
                }
            }
            Held::Old {
                part,
                from,
                points,
                rect,
                offset,
                size,
            } => {
                let moved = ((now - from) / ground.scale).round();
                if let Some(shape) = picked {
                    let element = &mut page.screen.elements[shape];
                    moved_point(element, part, &points, rect, (offset, size), moved);
                }
            }
        }
        ui.ctx().request_repaint();
    }
    if !ui.input(|i| i.pointer.primary_down()) {
        page.pen.held = None;
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
        finish(page, ground);
    }
    if !page.pen.drawing.is_empty() {
        draw_new(ui, page, ground, pointer.map(inside));
    } else if let Some((shape, rect)) = picked_shape(page).zip(rect) {
        draw_points(ui, page, shape, rect);
    }
}

/// A press with a shape picked, at `at` on the screen: takes a bend, a
/// point (made sharp or round with `alt`), or puts one on its line. Whether
/// it did any of those.
fn press_shape(
    page: &mut OpenScreen,
    shape: usize,
    rect: Rect,
    ground: &Ground,
    at: egui::Pos2,
    alt: bool,
) -> bool {
    let element = &mut page.screen.elements[shape];
    let (offset, size) = (element.offset, element.size);
    let Shows::Shape { points, closed, .. } = &mut element.shows else {
        return false;
    };
    let seen = in_place(points, box_of(rect));
    let near = |p: [f32; 2]| at.distance(p.into()) <= REACH;
    let add = |a: [f32; 2], b: [f32; 2]| [a[0] + b[0], a[1] + b[1]];
    // The picked point's bends are over the points.
    let bends = page.pen.point.filter(|n| *n < seen.len()).and_then(|n| {
        let point = seen[n];
        let ends = [
            (point.before, Part::Before(n)),
            (point.after, Part::After(n)),
        ];
        let held = |(bend, _): &([f32; 2], Part)| *bend != [0.0; 2] && near(add(point.at, *bend));
        ends.into_iter().find(held).map(|(_, part)| part)
    });
    let point = || seen.iter().position(|p| near(p.at)).map(Part::Point);
    let part = match bends.or_else(point) {
        Some(Part::Point(n)) if alt => {
            let round = !points[n].bends();
            // Even all ways where it's drawn, whatever its box's shape.
            let mut there = seen.clone();
            bend(&mut there, n, *closed, round);
            let share = |v: [f32; 2]| [v[0] / rect.width().max(1.0), v[1] / rect.height().max(1.0)];
            points[n].before = share(there[n].before);
            points[n].after = share(there[n].after);
            page.pen.point = Some(n);
            return true;
        }
        Some(part) => part,
        None => {
            let Some((n, share)) = on_line(&seen, *closed, at) else {
                page.pen.point = None;
                return false;
            };
            if points.len() >= MOST_POINTS {
                return true;
            }
            Part::Point(split(points, n, share))
        }
    };
    if let Part::Point(n) = part {
        page.pen.point = Some(n);
    }
    let corner = ((rect.min - ground.origin) / ground.scale).to_pos2();
    let rect = Rect::from_min_size(corner, rect.size() / ground.scale);
    page.pen.held = Some(Held::Old {
        part,
        from: at,
        points: in_place(points, box_of(rect)),
        rect,
        offset,
        size,
    });
    true
}

/// Which line between two of `points` (as they're seen) `at` is on, and how
/// far along it, if it's on one.
fn on_line(points: &[Point], closed: bool, at: egui::Pos2) -> Option<(usize, f32)> {
    const TRIES: usize = 48;
    let whole = [0.0, 0.0, 1.0, 1.0];
    if !is_on(&outline(points, closed, whole), false, at.into(), REACH) && !closed {
        return None;
    }
    let lines = if closed {
        points.len()
    } else {
        points.len().saturating_sub(1)
    };
    let mut best: Option<(f32, usize, f32)> = None;
    for n in 0..lines {
        for step in 1..TRIES {
            let share = step as f32 / TRIES as f32;
            let mut tried = points.to_vec();
            let made = split(&mut tried, n, share);
            let away = at.distance(tried[made].at.into());
            if best.is_none_or(|(least, ..)| away < least) {
                best = Some((away, n, share));
            }
        }
    }
    best.filter(|(away, ..)| *away <= REACH)
        .map(|(_, n, share)| (n, share))
}

/// Moves `part` of a shape's `points` (as they were in the box `rect`, when
/// its offset and size were `was`) by `moved`, and fits its box to it.
fn moved_point(
    element: &mut Element,
    part: Part,
    points: &[Point],
    rect: Rect,
    was: ([f32; 2], [f32; 2]),
    moved: egui::Vec2,
) {
    let Shows::Shape {
        points: now,
        closed,
        ..
    } = &mut element.shows
    else {
        return;
    };
    let mut points = points.to_vec();
    let by = |v: &mut [f32; 2]| {
        v[0] += moved.x;
        v[1] += moved.y;
    };
    match part {
        Part::Point(n) => by(&mut points[n].at),
        // The other side turns with it, so the line stays smooth.
        Part::Before(n) => {
            by(&mut points[n].before);
            points[n].after = turned(points[n].before, points[n].after);
        }
        Part::After(n) => {
            by(&mut points[n].after);
            points[n].before = turned(points[n].after, points[n].before);
        }
    }
    let (shares, [x, y, w, h]) = as_shares(&points, *closed);
    *now = shares;
    let start = [x - rect.left(), y - rect.top()];
    let end = [x + w - rect.right(), y + h - rect.bottom()];
    (element.offset, element.size) = ends_moved(element.pin, was.0, was.1, start, end);
}

/// `other`, a bend, turned to go straight on from `bend`, as long as it was.
fn turned(bend: [f32; 2], other: [f32; 2]) -> [f32; 2] {
    let long = bend[0].hypot(bend[1]);
    if long <= f32::EPSILON || other == [0.0; 2] {
        return other;
    }
    let keep = other[0].hypot(other[1]) / long;
    bend.map(|v| -v * keep)
}

/// A press where there's no shape's point or line: the next point of a new
/// shape at `at`, or its end, on its first point.
fn press_new(
    page: &mut OpenScreen,
    on: &Canvas<'_>,
    ground: &Ground,
    seen: egui::Pos2,
    at: egui::Pos2,
) {
    let first = page.pen.drawing.first().map(|p| p.at);
    if let Some([x, y]) = first
        && page.pen.drawing.len() > 1
        && seen.distance(ground.origin + pos2(x, y).to_vec2() * ground.scale) <= REACH
    {
        finish(page, ground);
        return;
    }
    if !on.room.contains(seen) || page.pen.drawing.len() >= MOST_POINTS {
        return;
    }
    page.picked = None;
    page.pen.point = None;
    page.pen.drawing.push(Point::sharp(at.into()));
    page.pen.held = Some(Held::New);
}

/// Makes the shape being drawn a part of the screen, and picks it: filled,
/// unless it's only a line. One point alone is nothing.
fn finish(page: &mut OpenScreen, ground: &Ground) {
    let drawn = std::mem::take(&mut page.pen.drawing);
    page.pen.held = None;
    if drawn.len() < 2 || page.screen.elements.len() >= screens::MOST_ELEMENTS {
        return;
    }
    let closed = drawn.len() > 2;
    let (points, [x, y, w, h]) = as_shares(&drawn, closed);
    let mut element = Element::shape(&page.screen.free_name("Shape"), points, closed);
    element.size = [w, h];
    let rect = Rect::from_min_size(pos2(x, y), egui::vec2(w, h));
    let whole = Rect::from_min_size(egui::Pos2::ZERO, ground.size.into());
    pin_near(&mut element, rect, whole);
    page.screen.elements.push(element);
    page.picked = Some(page.screen.elements.len() - 1);
    page.typed = None;
}

/// Draws the shape being drawn, and the line its next point would make.
fn draw_new(ui: &Ui, page: &OpenScreen, ground: &Ground, pointer: Option<egui::Pos2>) {
    let mut points = page.pen.drawing.clone();
    if page.pen.held.is_none()
        && let Some(at) = pointer
    {
        points.push(Point::sharp(at.into()));
    }
    let [x, y] = [ground.origin.x, ground.origin.y];
    let seen = in_place(&points, [x, y, ground.scale, ground.scale]);
    let whole = [0.0, 0.0, 1.0, 1.0];
    let stroke = egui::Stroke::new(1.5, colour::ACCENT);
    draw_shape(ui.painter(), &outline(&seen, false, whole), None, stroke);
    for (n, point) in seen.iter().take(page.pen.drawing.len()).enumerate() {
        let last = n + 1 == page.pen.drawing.len();
        draw_point(ui, point, last);
    }
}

/// Draws the outline and points of the shape picked, in its box `rect`.
fn draw_points(ui: &Ui, page: &OpenScreen, shape: usize, rect: Rect) {
    let Shows::Shape { points, closed, .. } = &page.screen.elements[shape].shows else {
        return;
    };
    let rect = box_of(rect);
    let line = outline(points, *closed, rect);
    let fill = closed.then_some(Color32::TRANSPARENT);
    let stroke = egui::Stroke::new(1.5, colour::ACCENT);
    draw_shape(ui.painter(), &line, fill, stroke);
    for (n, point) in in_place(points, rect).iter().enumerate() {
        draw_point(ui, point, page.pen.point == Some(n));
    }
}

/// Draws a point: a square, or while it's `picked` a lit dot with its bends.
fn draw_point(ui: &Ui, point: &Point, picked: bool) {
    let painter = ui.painter();
    let at: egui::Pos2 = point.at.into();
    let line = egui::Stroke::new(size::LINE, colour::ACCENT);
    if !picked {
        let mark = Rect::from_center_size(at, egui::vec2(MARK, MARK));
        let kind = egui::StrokeKind::Inside;
        painter.rect(mark, 1.0, colour::TEXT_EMPHASIS, line, kind);
        return;
    }
    for bend in [point.before, point.after] {
        if bend != [0.0; 2] {
            let end = at + egui::Vec2::from(bend);
            painter.line_segment([at, end], line);
            painter.circle(end, MARK / 2.0 - 0.5, colour::TEXT_EMPHASIS, line);
        }
    }
    let ring = egui::Stroke::new(1.5, colour::TEXT_EMPHASIS);
    painter.circle(at, MARK / 2.0 + 1.0, colour::ACCENT, ring);
}
