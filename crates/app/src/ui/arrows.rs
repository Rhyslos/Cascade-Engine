//! Boxes joined by arrows with words on them, on a grid that pans and zooms: for
//! a page of states, or anything else that goes from one to another. The page
//! gives it its boxes and arrows each frame, and is told what was asked of them.
//!
//! - A click picks a box or an arrow, and a drag moves a box.
//! - The dot at a box's side, dragged to another box, joins them; let go on
//!   nothing, it asks for a new box there.
//! - A right-click on nothing asks for one too, or a menu on a box or an arrow.
//! - The middle or right button drags the view, the wheel zooms, F fits it all.

use super::graph::{GRID, GraphView};
use super::graph_draw;
use super::icons::{self, Icon};
use super::theme::{colour, size, text};
use super::widgets;
use eframe::egui::{
    self, Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2, pos2, vec2,
};

/// How big a box is.
pub(crate) const BOX: Vec2 = vec2(152.0, 52.0);
/// How far an arrow bows out, and more for each beside it.
const BOWS: f32 = 18.0;
const APART: f32 = 30.0;
/// How long an arrow's head is.
const HEAD: f32 = 11.0;
/// How near the pointer has to be to an arrow, in points.
const NEAR: f32 = 7.0;
/// The dot that's dragged to join.
const DOT: f32 = 5.0;
/// How many straight pieces an arrow's curve is.
const PIECES: usize = 24;
/// Where an arrow from any box starts, from the middle of the one it goes to.
const ANY: Vec2 = vec2(-30.0, 104.0);
/// Words smaller than this aren't drawn.
const READABLE: f32 = 0.35;

/// A box.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    /// Its top left.
    pub(crate) at: Pos2,
    pub(crate) name: String,
    /// What's written under its name.
    pub(crate) under: String,
    pub(crate) icon: (Icon, Color32),
    pub(crate) picked: bool,
    /// It's where things are now.
    pub(crate) lit: bool,
    /// Something's wrong with it.
    pub(crate) wrong: bool,
}

/// An arrow between two of them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Arrow {
    /// Which it goes from: none for any.
    pub(crate) from: Option<usize>,
    pub(crate) to: usize,
    pub(crate) words: String,
    pub(crate) picked: bool,
}

/// All of it.
pub(crate) struct Arrows<'a> {
    pub(crate) nodes: &'a [Node],
    pub(crate) arrows: &'a [Arrow],
    /// Where it starts.
    pub(crate) starts: Option<usize>,
    /// What tells this one from others in the window.
    pub(crate) id: &'a str,
}

/// What was asked of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Asked {
    PicksNode(usize),
    PicksArrow(usize),
    PicksNothing,
    /// A box is somewhere else.
    Moves(usize, Pos2),
    Joins(usize, usize),
    /// A new box at a place, joined from one if it's dragged out of that.
    Adds(Option<usize>, Pos2),
    /// Things in the menus.
    StartsAt(usize),
    CopiesNode(usize),
    DeletesNode(usize),
    /// An arrow looked at sooner, or later.
    Sooner(usize),
    Later(usize),
    DeletesArrow(usize),
}

/// What's kept of it between frames.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Kept {
    pub(crate) view: GraphView,
    /// It has been fitted to its room once.
    fitted: bool,
    /// A box being moved: which, and how far from its corner it's held.
    moving: Option<(usize, Vec2)>,
    /// The box an arrow's being dragged out of.
    joining: Option<usize>,
    /// What the menu that's open is for.
    menu: Option<On>,
}

/// What's under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum On {
    Node(usize),
    Arrow(usize),
    Nothing(Pos2),
}

fn rect_of(node: &Node) -> Rect {
    Rect::from_min_size(node.at, BOX)
}

/// Where the line from the middle of `rect` towards `to` leaves it.
fn edge(rect: Rect, to: Pos2) -> Pos2 {
    let by = to - rect.center();
    let half = rect.size() * 0.5;
    let share = (half.x / by.x.abs().max(1.0e-3)).min(half.y / by.y.abs().max(1.0e-3));
    rect.center() + by * share.min(1.0)
}

/// Where an arrow goes, in the graph: along a bow, those of the same two beside
/// each other.
fn curve(arrows: &Arrows<'_>, n: usize) -> Vec<Pos2> {
    let arrow = &arrows.arrows[n];
    let Some(to) = arrows.nodes.get(arrow.to).map(rect_of) else {
        return Vec::new();
    };
    let ends = (arrow.from, arrow.to);
    let before = arrows.arrows[..n].iter().filter(|a| (a.from, a.to) == ends);
    let nth = before.count() as f32;
    let (a, b) = match arrow.from {
        Some(from) => {
            let Some(from) = arrows.nodes.get(from).map(rect_of) else {
                return Vec::new();
            };
            (from, to)
        }
        None => {
            let from = to.center() + ANY + vec2(nth * 5.0 * APART, 0.0);
            (Rect::from_center_size(from, vec2(2.0, 2.0)), to)
        }
    };
    let by = b.center() - a.center();
    let aside = vec2(by.y, -by.x) / by.length().max(1.0);
    let out = BOWS + nth * APART;
    let middle = a.center() + by * 0.5 + aside * 2.0 * out;
    // They leave a little to their own side, so two that go to and fro don't meet.
    let shift = aside * out.min(BOX.y * 0.35);
    let [from, to] = [(a, middle), (b, middle)].map(|(rect, middle)| {
        let to = middle + shift;
        edge(rect, to)
    });
    (0..=PIECES)
        .map(|n| {
            let t = n as f32 / PIECES as f32;
            let u = 1.0 - t;
            let at = from.to_vec2() * u * u + middle.to_vec2() * 2.0 * u * t + to.to_vec2() * t * t;
            at.to_pos2()
        })
        .collect()
}

/// How far `at` is from the line through `points`.
fn far_from(points: &[Pos2], at: Pos2) -> f32 {
    let far = points.windows(2).map(|two| {
        let along = two[1] - two[0];
        let share = ((at - two[0]).dot(along) / along.length_sq().max(1.0e-6)).clamp(0.0, 1.0);
        (two[0] + along * share).distance(at)
    });
    far.fold(f32::MAX, f32::min)
}

fn scaled(font: FontId, zoom: f32) -> FontId {
    FontId::new((font.size * zoom).max(1.0), font.family)
}

/// The room the words of an arrow take, on the screen, round the middle of its
/// `curve`.
fn words_at(ui: &Ui, words: &str, curve: &[Pos2], zoom: f32) -> Option<Rect> {
    let middle = curve.get(curve.len() / 2)?;
    let wide = widgets::width_of(ui, words, scaled(text::small(), zoom));
    let room = vec2(wide + 16.0 * zoom, 20.0 * zoom);
    Some(Rect::from_center_size(*middle, room))
}

/// Draws it over `area`, and says what was asked of it.
pub(crate) fn arrows(ui: &mut Ui, area: Rect, all: &Arrows<'_>, kept: &mut Kept) -> Option<Asked> {
    let response = ui.interact(area, ui.id().with(all.id), Sense::click_and_drag());
    #[cfg(test)]
    super::test_window::note(&response, all.id);
    if !kept.fitted && area.width() > 1.0 {
        fit(all, area, kept);
        kept.fitted = true;
    }
    steer(ui, area, &response, all, kept);
    let view = kept.view;
    let curves: Vec<Vec<Pos2>> = (0..all.arrows.len())
        .map(|n| {
            let curve = curve(all, n);
            curve.iter().map(|at| view.on_screen(area, *at)).collect()
        })
        .collect();
    let words: Vec<Option<Rect>> = all
        .arrows
        .iter()
        .zip(&curves)
        .map(|(arrow, curve)| words_at(ui, &arrow.words, curve, view.zoom))
        .collect();
    let rects: Vec<Rect> = all
        .nodes
        .iter()
        .map(|node| view.rect_on_screen(area, rect_of(node)))
        .collect();
    #[cfg(test)]
    for (node, rect) in all.nodes.iter().zip(&rects) {
        super::test_window::note_at(ui.ctx(), &node.name, *rect);
        super::test_window::note_at(ui.ctx(), &format!("{}'s dot", node.name), dot(*rect));
    }
    #[cfg(test)]
    for (arrow, rect) in all.arrows.iter().zip(&words) {
        super::test_window::note_at(ui.ctx(), &arrow.words, rect.unwrap_or(Rect::NOTHING));
    }
    let on = |at: Pos2| {
        // What's drawn last is on top.
        if let Some(n) = rects.iter().rposition(|rect| rect.contains(at)) {
            return On::Node(n);
        }
        let has = |n: &usize| {
            words[*n].is_some_and(|rect| rect.contains(at)) || far_from(&curves[*n], at) <= NEAR
        };
        match (0..curves.len()).rev().find(has) {
            Some(n) => On::Arrow(n),
            None => On::Nothing(at),
        }
    };
    let pointer = response.hover_pos().or(response.interact_pointer_pos());
    let over_dot = |at: Pos2| rects.iter().position(|rect| dot(*rect).contains(at));
    let mut asked = None;
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        if let Some(n) = over_dot(at) {
            kept.joining = Some(n);
        } else if let On::Node(n) = on(at) {
            kept.moving = Some((n, view.in_graph(area, at) - all.nodes[n].at));
            asked = Some(Asked::PicksNode(n));
        }
    }
    if response.dragged_by(egui::PointerButton::Primary)
        && asked.is_none()
        && let (Some((n, held)), Some(at)) = (kept.moving, response.interact_pointer_pos())
    {
        let to = view.in_graph(area, at) - held;
        let step = |v: f32| (v / GRID).round() * GRID;
        asked = Some(Asked::Moves(n, pos2(step(to.x), step(to.y))));
    }
    if response.drag_stopped() {
        kept.moving = None;
        if let Some((from, at)) = kept.joining.take().zip(response.interact_pointer_pos()) {
            asked = match on(at) {
                On::Node(to) if to != from => Some(Asked::Joins(from, to)),
                On::Node(_) => None,
                _ => {
                    let at = view.in_graph(area, at) - vec2(0.0, BOX.y * 0.5);
                    Some(Asked::Adds(Some(from), at))
                }
            };
        }
    }
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        asked = Some(match on(at) {
            On::Node(n) => Asked::PicksNode(n),
            On::Arrow(n) => Asked::PicksArrow(n),
            On::Nothing(_) => Asked::PicksNothing,
        });
    }
    if response.secondary_clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        let on = on(at);
        kept.menu = Some(on);
        asked = match on {
            On::Node(n) => Some(Asked::PicksNode(n)),
            On::Arrow(n) => Some(Asked::PicksArrow(n)),
            On::Nothing(_) => None,
        };
    }
    let pointed = pointer.filter(|_| response.hovered()).map(on);
    draw(ui, area, all, &view, (&rects, &curves, &words), pointed);
    let near = pointer.filter(|_| response.hovered());
    let shows_dot = |n: usize| match pointed {
        Some(On::Node(own)) => own == n,
        _ => near.and_then(over_dot) == Some(n),
    };
    let painter = ui.painter().with_clip_rect(area);
    for (n, rect) in rects.iter().enumerate() {
        if shows_dot(n) || kept.joining == Some(n) {
            painter.circle_filled(dot(*rect).center(), DOT, colour::ACCENT);
        }
    }
    if let Some((from, at)) = kept.joining.zip(response.interact_pointer_pos()) {
        let from = edge(rects[from], at);
        painter.line_segment([from, at], Stroke::new(2.0, colour::ACCENT));
        head(&painter, from, at, view.zoom, colour::ACCENT);
    }
    let cursor = match pointed {
        _ if near.and_then(over_dot).is_some() => Some(egui::CursorIcon::Crosshair),
        Some(On::Node(_)) => Some(egui::CursorIcon::Grab),
        Some(On::Arrow(_)) => Some(egui::CursorIcon::PointingHand),
        _ => None,
    };
    if let Some(cursor) = cursor {
        ui.ctx().set_cursor_icon(cursor);
    }
    let on = kept.menu;
    response.context_menu(|ui| {
        ui.set_width(size::FILE_MENU_W);
        let rows: &[(&str, Asked)] = &match on {
            Some(On::Node(n)) => vec![
                ("Starts here", Asked::StartsAt(n)),
                ("Duplicate", Asked::CopiesNode(n)),
                ("Delete", Asked::DeletesNode(n)),
            ],
            Some(On::Arrow(n)) => vec![
                ("Look at it sooner", Asked::Sooner(n)),
                ("Look at it later", Asked::Later(n)),
                ("Delete", Asked::DeletesArrow(n)),
            ],
            Some(On::Nothing(at)) => {
                let at = view.in_graph(area, at);
                vec![("A state here", Asked::Adds(None, at))]
            }
            None => Vec::new(),
        };
        for (words, what) in rows {
            if widgets::menu_row(ui, words, "").clicked() {
                asked = Some(*what);
                ui.close();
            }
        }
    });
    asked
}

/// The dot a box is joined by, at the right of `rect`.
fn dot(rect: Rect) -> Rect {
    Rect::from_center_size(rect.right_center(), vec2(16.0, 16.0))
}

/// Has all of it be seen in `area`.
fn fit(all: &Arrows<'_>, area: Rect, kept: &mut Kept) {
    let mut boxes: Vec<Rect> = all.nodes.iter().map(rect_of).collect();
    for n in 0..all.arrows.len() {
        boxes.push(Rect::from_points(&curve(all, n)));
    }
    boxes.retain(|rect| rect.is_finite() && rect.is_positive());
    if let Some(n) = all.starts {
        boxes.extend(all.nodes.get(n).map(|node| rect_of(node).translate(STARTS)));
    }
    kept.view.fit(area, &boxes);
}

/// Pans, zooms and fits as the mouse and the keys say.
fn steer(ui: &Ui, area: Rect, response: &Response, all: &Arrows<'_>, kept: &mut Kept) {
    let pans = [egui::PointerButton::Middle, egui::PointerButton::Secondary];
    if pans.into_iter().any(|button| response.dragged_by(button)) {
        kept.view.offset -= response.drag_delta() / kept.view.zoom;
    }
    if !response.hovered() {
        return;
    }
    if let Some(at) = response.hover_pos() {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
        if scroll != 0.0 || pinch != 1.0 {
            let zoom = kept.view.zoom * (1.0 + scroll * 0.0015) * pinch;
            kept.view.zoom_at(area, at, zoom);
        }
    }
    let fits = ui.input(|i| i.key_pressed(egui::Key::F) && !i.modifiers.any());
    if fits && !ui.ctx().text_edit_focused() {
        fit(all, area, kept);
    }
}

/// Where the words that it starts there are, from the box it starts in.
const STARTS: Vec2 = vec2(-16.0, -68.0);

/// An arrow's head at `to`, coming from `from`.
fn head(painter: &Painter, from: Pos2, to: Pos2, zoom: f32, ink: Color32) {
    let way = (to - from).normalized();
    let aside = vec2(way.y, -way.x) * HEAD * 0.45 * zoom;
    let back = to - way * HEAD * zoom;
    let points = vec![to, back + aside, back - aside];
    painter.add(Shape::convex_polygon(points, ink, Stroke::NONE));
}

/// Draws the grid, the arrows and the boxes.
fn draw(
    ui: &Ui,
    area: Rect,
    all: &Arrows<'_>,
    view: &GraphView,
    (rects, curves, words): (&[Rect], &[Vec<Pos2>], &[Option<Rect>]),
    pointed: Option<On>,
) {
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(area, 0.0, colour::VIEWPORT);
    graph_draw::grid(&painter, area, view);
    let zoom = view.zoom;
    let is_read = zoom >= READABLE;
    let small = scaled(text::small(), zoom);
    if let Some(rect) = all.starts.and_then(|n| rects.get(n)) {
        let at = rect.min + (STARTS + vec2(60.0, 34.0)) * zoom;
        let chip = Rect::from_center_size(at, vec2(88.0, 22.0) * zoom);
        painter.rect_filled(chip, 11.0 * zoom, colour::HOVER);
        if is_read {
            let ink = colour::SUCCESS_TEXT;
            painter.text(at, Align2::CENTER_CENTER, "Starts here", small.clone(), ink);
        }
        let to = edge(*rect, chip.center_bottom());
        let from = chip.center_bottom();
        painter.line_segment([from, to], Stroke::new(1.5, colour::TEXT_FAINT));
        head(&painter, from, to, zoom, colour::TEXT_FAINT);
    }
    for (n, (arrow, curve)) in all.arrows.iter().zip(curves).enumerate() {
        let is_pointed = pointed == Some(On::Arrow(n));
        let ink = if arrow.picked {
            colour::ACCENT
        } else if is_pointed {
            colour::TEXT_BODY
        } else {
            colour::TEXT_FAINT
        };
        let Some([before, end]) = curve.last_chunk::<2>() else {
            continue;
        };
        painter.add(Shape::line(curve.clone(), Stroke::new(1.8, ink)));
        head(&painter, *before, *end, zoom, ink);
        let Some(room) = words[n].filter(|_| is_read) else {
            continue;
        };
        let (back, line) = if arrow.picked {
            (colour::SELECT_ROW, colour::ACCENT)
        } else {
            (colour::CARD, colour::STRONG_LINE)
        };
        painter.rect_filled(room, 0.5 * room.height(), back);
        let line = Stroke::new(1.0, line);
        painter.rect_stroke(room, 0.5 * room.height(), line, StrokeKind::Inside);
        let ink = if arrow.words.is_empty() {
            colour::WARNING
        } else {
            colour::TEXT_BODY
        };
        let middle = room.center();
        painter.text(
            middle,
            Align2::CENTER_CENTER,
            &arrow.words,
            small.clone(),
            ink,
        );
    }
    for (n, (node, rect)) in all.nodes.iter().zip(rects).enumerate() {
        let is_pointed = pointed == Some(On::Node(n));
        let round = 6.0 * zoom;
        if node.lit {
            painter.rect_filled(rect.expand(4.0 * zoom), round * 1.4, colour::CLASH_FILL);
            let glow = colour::SUCCESS.gamma_multiply(0.25);
            painter.rect_filled(rect.expand(4.0 * zoom), round * 1.4, glow);
        }
        painter.rect_filled(*rect, round, colour::CARD);
        let ink = if node.picked {
            colour::ACCENT
        } else if node.lit {
            colour::SUCCESS
        } else if node.wrong {
            colour::WARNING
        } else if is_pointed {
            colour::TEXT_FAINT
        } else {
            colour::STRONG_LINE
        };
        let line = Stroke::new(if node.picked || node.lit { 1.8 } else { 1.0 }, ink);
        painter.rect_stroke(*rect, round, line, StrokeKind::Inside);
        if !is_read {
            continue;
        }
        let left = rect.left() + 12.0 * zoom;
        let up = rect.top() + 17.0 * zoom;
        let side = 12.0 * zoom;
        let spot = Rect::from_center_size(pos2(left + 0.5 * side, up), vec2(side, side));
        icons::icon(&painter, spot, node.icon.0, node.icon.1);
        let room = Rect::from_min_max(
            pos2(spot.right() + 7.0 * zoom, up - 8.0 * zoom),
            pos2(rect.right() - 8.0 * zoom, up + 8.0 * zoom),
        );
        let clipped = |room: Rect| painter.with_clip_rect(room.intersect(area));
        let font = scaled(text::row(), zoom);
        let ink = colour::TEXT_PRIMARY;
        clipped(room).text(
            room.left_center(),
            Align2::LEFT_CENTER,
            &node.name,
            font,
            ink,
        );
        let under = pos2(left, rect.top() + 37.0 * zoom);
        let room = Rect::from_min_max(
            under - vec2(0.0, 8.0 * zoom),
            pos2(rect.right() - 8.0 * zoom, under.y + 8.0 * zoom),
        );
        let ink = if node.wrong {
            colour::WARNING
        } else {
            colour::TEXT_META
        };
        let small = small.clone();
        clipped(room).text(under, Align2::LEFT_CENTER, &node.under, small, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, press, release};
    use eframe::egui::Event;

    fn two() -> ([Node; 2], [Arrow; 2]) {
        let node = |name: &str, x: f32| Node {
            at: pos2(x, 80.0),
            name: name.into(),
            under: String::new(),
            icon: (Icon::Play, Color32::WHITE),
            picked: false,
            lit: false,
            wrong: false,
        };
        let arrow = |from: usize, to: usize, words: &str| Arrow {
            from: Some(from),
            to,
            words: words.into(),
            picked: false,
        };
        (
            [node("Walk", 16.0), node("Jump", 320.0)],
            [arrow(0, 1, "up"), arrow(1, 0, "down")],
        )
    }

    /// What's asked as the pointer presses at `from`, goes to `to` and lets go.
    fn drag(from: &str, to: Option<Pos2>) -> Vec<Asked> {
        let (nodes, arrows_) = two();
        let mut window = Window::new();
        let mut kept = Kept {
            fitted: true,
            view: GraphView {
                offset: Vec2::ZERO,
                zoom: 1.0,
            },
            ..Kept::default()
        };
        let mut asked = Vec::new();
        let mut draw = |window: &mut Window, events| {
            window.frame(events, |ui| {
                let all = Arrows {
                    nodes: &nodes,
                    arrows: &arrows_,
                    starts: Some(0),
                    id: "states",
                };
                let area = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 300.0));
                asked.extend(arrows(ui, area, &all, &mut kept));
            });
        };
        draw(&mut window, vec![]);
        let at = window.find(from).center();
        draw(&mut window, press(at));
        if let Some(to) = to {
            for share in [0.5, 1.0] {
                draw(
                    &mut window,
                    vec![Event::PointerMoved(at + (to - at) * share)],
                );
            }
        }
        draw(&mut window, release(to.unwrap_or(at)));
        asked
    }

    #[test]
    fn a_click_picks_whats_under_it() {
        assert_eq!(drag("Jump", None), [Asked::PicksNode(1)]);
        assert_eq!(drag("up", None), [Asked::PicksArrow(0)]);
        assert_eq!(
            drag("down", None),
            [Asked::PicksArrow(1)],
            "beside the other"
        );
    }

    #[test]
    fn a_drag_moves_a_box_on_the_grid() {
        let asked = drag("Walk", Some(pos2(16.0 + 76.0 + 33.0, 80.0 + 26.0 + 47.0)));
        assert_eq!(asked[0], Asked::PicksNode(0));
        assert_eq!(asked.last(), Some(&Asked::Moves(0, pos2(48.0, 128.0))));
    }

    #[test]
    fn its_dot_joins_it_to_another_or_to_a_new_one() {
        let asked = drag("Walk's dot", Some(pos2(400.0, 110.0)));
        assert_eq!(asked, [Asked::Joins(0, 1)]);
        let asked = drag("Walk's dot", Some(pos2(250.0, 250.0)));
        assert_eq!(asked, [Asked::Adds(Some(0), pos2(250.0, 224.0))]);
    }

    #[test]
    fn arrows_to_and_fro_and_beside_each_other_are_apart() {
        let (nodes, arrows) = two();
        let mut arrows = arrows.to_vec();
        arrows.push(arrows[0].clone());
        let all = Arrows {
            nodes: &nodes,
            arrows: &arrows,
            starts: None,
            id: "states",
        };
        let middles: Vec<Pos2> = (0..3).map(|n| curve(&all, n)[PIECES / 2]).collect();
        for (n, a) in middles.iter().enumerate() {
            for b in &middles[n + 1..] {
                assert!(a.distance(*b) > 20.0, "{middles:?}");
            }
        }
    }
}
