//! How the graph editor looks: the grid, the notes, the lines and their
//! curves, and the nodes. [`super::graph`] says where everything is.

use super::graph::{
    ARROW, BACK, DOT_R, Dragging, End, FRAME_HEAD, Flow, Frame, Graph, GraphView, HEAD_H, Held,
    LINE_H, Laid, Look, Node, PAD, Side, Slot, ink, slot_of,
};
use super::icons::{self, Icon};
use super::theme::{colour, size, text};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind,
    Ui, Vec2, pos2, vec2,
};

/// How thick a white line and a coloured one are, at 1:1.
const THICK: f32 = 6.0;
const THIN: f32 = 2.25;
/// How many straight pieces a curve is drawn in, between two of its points.
const PIECES: usize = 20;
/// Under this zoom, words and boxes aren't drawn: too small to read.
const READABLE: f32 = 0.35;

/// A sign's font: large, in a node's middle.
pub(crate) fn sign_font(zoom: f32) -> FontId {
    FontId::monospace((17.0 * zoom).max(1.0))
}

fn scaled(font: FontId, zoom: f32) -> FontId {
    FontId::new((font.size * zoom).max(1.0), font.family)
}

/// A line as it's drawn: its points, in the graph, and which bend each
/// stretch comes before.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Path {
    points: Vec<Pos2>,
    /// How many bends of its own it has.
    bends: usize,
    thick: bool,
    tint: Color32,
}

impl Path {
    /// If the line passes within `reach` of `at`, which bend a new one
    /// there goes before.
    pub(crate) fn near(&self, at: Pos2, reach: f32) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (n, pair) in self.points.windows(2).enumerate() {
            let [a, b] = pair else { continue };
            let far = far_from(at, *a, *b);
            if far <= reach && best.is_none_or(|(f, _)| far < f) {
                best = Some((far, n / PIECES));
            }
        }
        best.map(|(_, bend)| bend.min(self.bends))
    }
}

/// How far `at` is from the straight piece `a` to `b`.
fn far_from(at: Pos2, a: Pos2, b: Pos2) -> f32 {
    let along = b - a;
    let share = ((at - a).dot(along) / along.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + along * share).distance(at)
}

/// A line's curve: leaving to the right, arriving from the left, and
/// flowing through each bend.
pub(crate) fn curve(from: Pos2, to: Pos2, bends: &[Pos2]) -> Vec<Pos2> {
    let mut stops = vec![from];
    let down = to.y - from.y;
    if bends.is_empty() && to.x < from.x && down.abs() > 24.0 {
        // Going back, it turns round beside each end, never to a point.
        let turn = (down / 2.0).clamp(-44.0, 44.0);
        stops.push(from + vec2(30.0, turn));
        stops.push(to + vec2(-30.0, -turn));
    } else {
        stops.extend(bends);
    }
    stops.push(to);
    let last = stops.len() - 1;
    let pull = |a: Pos2, b: Pos2| {
        let across = b.x - a.x;
        if across >= 0.0 {
            (across * 0.5).max((b.y - a.y).abs().min(60.0) * 0.5)
        } else {
            (40.0 - across * 0.75).clamp(80.0, 260.0)
        }
    };
    // Which way the line goes through each stop.
    let way: Vec<Vec2> = (0..=last)
        .map(|n| {
            if n == 0 || n == last {
                vec2(1.0, 0.0)
            } else {
                let through: Vec2 = stops[n + 1] - stops[n - 1];
                if through.length() > 1.0 {
                    through.normalized()
                } else {
                    vec2(1.0, 0.0)
                }
            }
        })
        .collect();
    let mut points = Vec::with_capacity(last * PIECES + 1);
    points.push(from);
    for n in 0..last {
        let (a, b) = (stops[n], stops[n + 1]);
        let reach = a.distance(b).min(400.0) * 0.36;
        // Beside a turn, only as far as the turn has room for.
        let turning = bends.is_empty() && last == 3;
        let end = |a, b| if turning { 26.0 } else { pull(a, b) };
        let out = if n == 0 { end(a, b) } else { reach };
        let back = if n + 1 == last { end(a, b) } else { reach };
        let (c, d) = (a + way[n] * out, b - way[n + 1] * back);
        for piece in 1..=PIECES {
            let t = piece as f32 / PIECES as f32;
            let u = 1.0 - t;
            let at = a.to_vec2() * (u * u * u)
                + c.to_vec2() * (3.0 * u * u * t)
                + d.to_vec2() * (3.0 * u * t * t)
                + b.to_vec2() * (t * t * t);
            points.push(at.to_pos2());
        }
    }
    points
}

/// Every line's curve, in the graph.
pub(crate) fn paths(graph: &Graph<'_>, laid: &[Laid], _view: &GraphView) -> Vec<Path> {
    graph
        .wires
        .iter()
        .map(|wire| {
            let ends = laid
                .get(wire.from.node)
                .and_then(|l| l.end(wire.from))
                .zip(laid.get(wire.to.node).and_then(|l| l.end(wire.to)));
            let Some((from, to)) = ends else {
                return Path::default();
            };
            let (thick, tint) = match slot_of(graph.nodes, wire.from).map(|s| s.look) {
                Some(Look::Ring(tint) | Look::Squares(tint)) => (false, tint),
                _ => (true, ink::RUNS),
            };
            Path {
                points: curve(from, to, &wire.bends),
                bends: wire.bends.len(),
                thick,
                tint,
            }
        })
        .collect()
}

/// What's in hand or pointed at, for the drawing to show.
pub(crate) struct Hand<'a> {
    pub(crate) dragging: &'a Dragging,
    /// Where the pointer is, in the graph.
    pub(crate) pointed: Option<Pos2>,
    /// The slot and the line under it.
    pub(crate) slot: Option<End>,
    pub(crate) wire: Option<(usize, usize)>,
    /// The box being dragged: its start in the graph, and the pointer.
    pub(crate) boxing: Option<(Pos2, Pos2)>,
}

/// Draws all of the graph.
pub(crate) fn everything(
    ui: &Ui,
    area: Rect,
    graph: &Graph<'_>,
    laid: &[Laid],
    paths: &[Path],
    view: &GraphView,
    hand: &Hand<'_>,
) {
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, BACK);
    grid(&painter, area, view);
    for (n, frame) in graph.frames.iter().enumerate() {
        note(&painter, area, view, frame, graph.frame == Some(n));
    }
    let time = ui.input(|i| i.time);
    for (wire, path) in graph.wires.iter().zip(paths) {
        line(&painter, area, view, path, wire.flow, time);
        if matches!(wire.flow, Flow::Running(_)) {
            ui.ctx().request_repaint();
        }
    }
    // Its bends show while a line is pointed at.
    if let Some((w, _)) = hand.wire
        && let Some(wire) = graph.wires.get(w)
    {
        for bend in &wire.bends {
            let at = view.on_screen(area, *bend);
            painter.circle(at, 5.0, BACK, Stroke::new(2.0, colour::ACCENT));
        }
    }
    let loose = hand.dragging.wire.or(hand
        .dragging
        .searching
        .as_ref()
        .and_then(|s| s.loose.zip(Some(s.at))));
    for (n, (node, laid)) in graph.nodes.iter().zip(laid).enumerate() {
        let picked = graph.picked == Some(n) || graph.also.contains(&n);
        draw_node(&painter, area, view, node, laid, picked);
    }
    // The line in hand, over the nodes.
    if let Some((end, at)) = loose
        && let Some(slot) = slot_of(graph.nodes, end)
        && let Some(from) = laid.get(end.node).and_then(|l| l.end(end))
    {
        let (thick, tint) = match slot.look {
            Look::Ring(tint) | Look::Squares(tint) => (false, tint),
            _ => (true, ink::RUNS),
        };
        let points = if end.side == Side::Out {
            curve(from, at, &[])
        } else {
            curve(at, from, &[])
        };
        let path = Path {
            points,
            bends: 0,
            thick,
            tint,
        };
        line(&painter, area, view, &path, Flow::Still, time);
        // Where it may go is ringed.
        if hand.dragging.wire.is_some() {
            for (n, (node, laid)) in graph.nodes.iter().zip(laid).enumerate() {
                if n != end.node {
                    ring_fitting(&painter, area, view, graph, end, n, node, laid);
                }
            }
        }
    }
    if let Some((from, at)) = hand.boxing {
        let held = Rect::from_two_pos(view.on_screen(area, from), at);
        painter.rect_filled(held, 0.0, colour::ACCENT.gamma_multiply(0.12));
        painter.rect_stroke(
            held,
            0.0,
            Stroke::new(1.0, colour::ACCENT),
            StrokeKind::Inside,
        );
    }
    // What's pointed at says what it is, or what's wrong.
    if hand.dragging.wire.is_none() && hand.dragging.editing.is_none() {
        tips(ui, area, graph, laid, view, hand);
    }
}

/// Rings each slot of a node the line in hand may go to.
#[allow(clippy::too_many_arguments)]
fn ring_fitting(
    painter: &Painter,
    area: Rect,
    view: &GraphView,
    graph: &Graph<'_>,
    end: End,
    n: usize,
    node: &Node,
    laid: &Laid,
) {
    let side = if end.side == Side::Out {
        Side::In
    } else {
        Side::Out
    };
    let slots = if side == Side::In {
        &node.ins
    } else {
        &node.outs
    };
    for (slot, s) in slots.iter().enumerate() {
        let to = End {
            node: n,
            side,
            slot,
        };
        let fits = if side == Side::In {
            (graph.fits)(end, to)
        } else {
            (graph.fits)(to, end)
        };
        if s.look == Look::Bare || !fits {
            continue;
        }
        if let Some(at) = laid.end(to) {
            let inward = match (s.look, side) {
                (Look::Arrow, Side::In) => ARROW.x / 2.0,
                (Look::Arrow, Side::Out) => -ARROW.x / 2.0,
                _ => 0.0,
            };
            let at = view.on_screen(area, at + vec2(inward, 0.0));
            let r = 10.0 * view.zoom;
            painter.circle(
                at,
                r,
                colour::ACCENT.gamma_multiply(0.18),
                Stroke::new(1.5, colour::ACCENT),
            );
        }
    }
}

/// The words beside what's pointed at: a mistake's, or a slot's.
fn tips(ui: &Ui, area: Rect, graph: &Graph<'_>, laid: &[Laid], view: &GraphView, hand: &Hand<'_>) {
    let Some(at) = hand.pointed else { return };
    if let Some(slot) = hand.slot.and_then(|end| slot_of(graph.nodes, end))
        && !slot.tip.is_empty()
        && let Some(end) = hand.slot
        && let Some(place) = laid.get(end.node).and_then(|l| l.end(end))
    {
        let spot = view.on_screen(area, place) + vec2(14.0, 12.0);
        words_beside(ui, area, spot, &slot.tip, None);
        return;
    }
    for (node, laid) in graph.nodes.iter().zip(laid).rev() {
        let Some(words) = &node.trouble else { continue };
        let corner = laid.rect.right_top();
        if laid.rect.contains(at) || corner.distance(at) < 12.0 {
            // Beside the node, never over it.
            let spot = view.on_screen(area, corner) + vec2(14.0, 6.0);
            words_beside(ui, area, spot, words, Some(ink::TROUBLE));
            return;
        }
    }
}

/// Words in a small box at `at`, kept inside `area`: its first sentence
/// bright, the rest quiet, when it's a mistake's.
fn words_beside(ui: &Ui, area: Rect, at: Pos2, words: &str, edge: Option<Color32>) {
    let layer = egui::LayerId::new(egui::Order::Tooltip, ui.id().with("graph words"));
    let painter = ui.ctx().layer_painter(layer);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = 260.0;
    let style = |ink| egui::TextFormat::simple(text::row(), ink);
    let cut = words.find(". ").map_or(words.len(), |n| n + 1);
    let (first, rest) = if edge.is_some() {
        words.split_at(cut)
    } else {
        (words, "")
    };
    job.append(first, 0.0, style(colour::TEXT_EMPHASIS));
    if !rest.is_empty() {
        job.append("\n", 0.0, style(colour::TEXT_BODY));
        job.append(rest.trim_start(), 0.0, style(colour::TEXT_BODY));
    }
    let galley = painter.layout_job(job);
    let room = galley.size() + vec2(20.0, 14.0);
    let at = pos2(
        at.x.min(area.right() - room.x).max(area.left()),
        at.y.min(area.bottom() - room.y).max(area.top()),
    );
    let rect = Rect::from_min_size(at, room);
    painter.rect(
        rect,
        CornerRadius::same(size::radius::CONTROL),
        colour::CARD,
        Stroke::new(1.0, edge.unwrap_or(ink::PLAIN_EDGE)),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + vec2(10.0, 7.0), galley, colour::TEXT_BODY);
}

/// The grid: a line every step, stronger every eighth.
pub(crate) fn grid(painter: &Painter, area: Rect, view: &GraphView) {
    let start = view.on_screen(area, pos2(0.0, 0.0));
    for (step, tint) in [(super::graph::GRID, ink::GRID), (128.0, ink::GRID_STRONG)] {
        let step = step * view.zoom;
        if step < 7.0 {
            continue;
        }
        let pen = Stroke::new(1.0, tint);
        let mut x = area.left() + (start.x - area.left()).rem_euclid(step);
        while x < area.right() {
            painter.vline(x, area.y_range(), pen);
            x += step;
        }
        let mut y = area.top() + (start.y - area.top()).rem_euclid(step);
        while y < area.bottom() {
            painter.hline(area.x_range(), y, pen);
            y += step;
        }
    }
}

/// A note round some nodes: its title bar, and its box behind them.
fn note(painter: &Painter, area: Rect, view: &GraphView, frame: &Frame, picked: bool) {
    let z = view.zoom;
    let rect = view.rect_on_screen(area, frame.rect);
    if !rect.intersects(area) {
        return;
    }
    let radius = CornerRadius::same((8.0 * z) as u8);
    painter.rect_filled(rect, radius, Color32::from_white_alpha(9));
    let head = rect.with_max_y(rect.top() + FRAME_HEAD * z);
    let top = CornerRadius {
        sw: 0,
        se: 0,
        ..radius
    };
    painter.rect_filled(head, top, Color32::from_white_alpha(18));
    let edge = if picked {
        Stroke::new(2.0, colour::ACCENT)
    } else {
        Stroke::new(1.5, ink::RESTING)
    };
    painter.rect_stroke(rect, radius, edge, StrokeKind::Inside);
    if z >= READABLE * 0.7 {
        let room = head.shrink2(vec2(12.0 * z, 0.0));
        cut_words(
            painter,
            room,
            &frame.title,
            scaled(text::card_name(), z),
            colour::TEXT_PRIMARY,
        );
        // The corner that sizes it.
        let corner = rect.max - Vec2::splat(4.0 * z);
        for n in 1..=2 {
            let far = 5.0 * z * n as f32;
            painter.line_segment(
                [corner - vec2(far, 0.0), corner - vec2(0.0, far)],
                Stroke::new(1.0, ink::RESTING),
            );
        }
    }
}

/// Words cut to fit `room`, ending with "…", in its middle at the left.
fn cut_words(painter: &Painter, room: Rect, words: &str, font: FontId, tint: Color32) {
    if room.width() <= 0.0 {
        return;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(words.to_string(), font, tint);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room.width());
    let galley = painter.layout_job(job);
    let at = pos2(room.left(), room.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, tint);
}

/// One line.
fn line(painter: &Painter, area: Rect, view: &GraphView, path: &Path, flow: Flow, time: f64) {
    if path.points.is_empty() {
        return;
    }
    let points: Vec<Pos2> = path
        .points
        .iter()
        .map(|p| view.on_screen(area, *p))
        .collect();
    if !Rect::from_points(&points).expand(8.0).intersects(area) {
        return;
    }
    let z = view.zoom;
    let wide = if path.thick { THICK } else { THIN } * z.max(0.35);
    let tint = match flow {
        Flow::Resting if path.thick => ink::RESTING,
        // Bright for a while, then fading.
        Flow::Running(lit) if path.thick => {
            ink::RESTING.lerp_to_gamma(ink::RUNS, (lit * 1.6).min(1.0))
        }
        _ => path.tint,
    };
    painter.add(Shape::line(points.clone(), Stroke::new(wide, tint)));
    // Grey stripes going the way it runs.
    if let Flow::Running(lit) = flow
        && path.thick
    {
        let stripe = 9.0 * z;
        let start = ((time * 60.0) as f32 * z).rem_euclid(stripe * 2.0);
        let pen = Stroke::new(wide, ink::STRIPE.gamma_multiply(lit));
        for piece in dashes(&points, stripe, start) {
            painter.add(Shape::line(piece, pen));
        }
    }
}

/// The most stripes drawn on one line.
const MOST_STRIPES: usize = 400;

/// The pieces of a line `long` long with as much between them, moved on by
/// `start` (0 to twice `long`).
pub(crate) fn dashes(points: &[Pos2], long: f32, start: f32) -> Vec<Vec<Pos2>> {
    // How far along the line each of its points is.
    let mut along = Vec::with_capacity(points.len());
    let mut whole = 0.0;
    for (n, at) in points.iter().enumerate() {
        if n > 0 {
            whole += points[n - 1].distance(*at);
        }
        along.push(whole);
    }
    if !(long.is_finite() && start.is_finite() && whole.is_finite()) || long < 1.0 || whole <= 0.0 {
        return Vec::new();
    }
    let at = |far: f32| {
        let n = along
            .partition_point(|a| *a < far)
            .clamp(1, points.len() - 1);
        let step = (along[n] - along[n - 1]).max(1e-6);
        points[n - 1].lerp(points[n], ((far - along[n - 1]) / step).clamp(0.0, 1.0))
    };
    (0..MOST_STRIPES)
        .map(|n| start - 2.0 * long + n as f32 * 2.0 * long)
        .take_while(|from| *from < whole)
        .filter(|from| from + long > 0.0)
        .map(|from| {
            let (from, to) = (from.max(0.0), (from + long).min(whole));
            let between = points.iter().zip(&along);
            let mut piece = vec![at(from)];
            piece.extend(
                between
                    .filter(|(_, a)| **a > from && **a < to)
                    .map(|(p, _)| *p),
            );
            piece.push(at(to));
            piece
        })
        .collect()
}

/// One node.
fn draw_node(
    painter: &Painter,
    area: Rect,
    view: &GraphView,
    node: &Node,
    laid: &Laid,
    picked: bool,
) {
    let z = view.zoom;
    let rect = view.rect_on_screen(area, laid.rect);
    if !rect.expand(30.0).intersects(area) {
        return;
    }
    let mut painter = painter.clone();
    if node.off {
        painter.set_opacity(0.4);
    }
    let radius = (6.0 * z) as u8;
    let round = CornerRadius::same(radius);
    painter.rect_filled(
        rect.translate(vec2(0.0, 2.0 * z)).expand(1.5 * z),
        round,
        Color32::from_black_alpha(70),
    );
    if node.lit {
        for n in 1..=4 {
            painter.rect_stroke(
                rect.expand(n as f32 * 1.6 * z),
                round,
                Stroke::new(1.8 * z, node.head.gamma_multiply(0.9 / n as f32)),
                StrokeKind::Outside,
            );
        }
    }
    painter.rect_filled(rect, round, colour::CARD);
    let head = rect.with_max_y(rect.top() + HEAD_H * z);
    let only_head = laid.rect.height() <= HEAD_H + 0.5;
    let head_round = if only_head {
        round
    } else {
        CornerRadius {
            sw: 0,
            se: 0,
            ..round
        }
    };
    let tint = if node.lit {
        node.head.lerp_to_gamma(Color32::WHITE, 0.2)
    } else {
        node.head
    };
    painter.rect_filled(head, head_round, tint);
    let edge = if picked {
        Stroke::new(2.0, colour::ACCENT)
    } else if node.trouble.is_some() {
        Stroke::new(2.0, ink::TROUBLE)
    } else {
        Stroke::new(1.0, ink::PLAIN_EDGE)
    };
    painter.rect_stroke(rect, round, edge, StrokeKind::Outside);
    if !node.note.is_empty() && z >= READABLE {
        painter.text(
            rect.left_top() - vec2(0.0, 5.0 * z),
            Align2::LEFT_BOTTOM,
            &node.note,
            scaled(text::row(), z),
            colour::TEXT_LABEL,
        );
    }
    if z >= READABLE {
        head_words(&painter, head, node, z);
        let mut y = rect.top() + (HEAD_H + PAD) * z;
        for words in &node.lines {
            painter.text(
                pos2(rect.left() + 12.0 * z, y + LINE_H * z / 2.0),
                Align2::LEFT_CENTER,
                words,
                scaled(text::row(), z),
                colour::TEXT_BODY,
            );
            y += LINE_H * z;
        }
        if !node.sign.is_empty() {
            painter.text(
                view.on_screen(area, laid.sign),
                Align2::CENTER_CENTER,
                &node.sign,
                sign_font(z),
                colour::TEXT_BODY,
            );
        }
    }
    for (slot, (place, held)) in node.ins.iter().zip(laid.ins.iter().zip(&laid.boxes)) {
        let at = view.on_screen(area, *place);
        draw_end(&painter, at, slot, Side::In, z);
        if z < READABLE {
            continue;
        }
        if !slot.in_head && !slot.beside {
            label(
                &painter,
                at + vec2(14.0 * z, 0.0),
                slot,
                Align2::LEFT_CENTER,
                z,
            );
        }
        if let (Some(room), Some(held)) = (held, &slot.held) {
            draw_box(&painter, view.rect_on_screen(area, *room), held, z);
        }
    }
    for (slot, place) in node.outs.iter().zip(&laid.outs) {
        let at = view.on_screen(area, *place);
        draw_end(&painter, at, slot, Side::Out, z);
        if z >= READABLE && !slot.in_head && node.sign.is_empty() {
            label(
                &painter,
                at - vec2(22.0 * z, 0.0),
                slot,
                Align2::RIGHT_CENTER,
                z,
            );
        }
    }
    if picked && !node.plus.is_empty() {
        let at = view.on_screen(area, super::graph::plus_at(laid));
        painter.circle(at, 8.0 * z, colour::CARD, Stroke::new(1.5, colour::ACCENT));
        let mark = Rect::from_center_size(at, Vec2::splat(10.0 * z));
        icons::icon(&painter, mark, Icon::Plus, colour::TEXT_EMPHASIS);
    }
    // The mark on a mistake's corner.
    if node.trouble.is_some() {
        let at = rect.right_top();
        let r = (8.0 * z).max(5.0);
        painter.circle_filled(at, r, ink::TROUBLE);
        painter.text(
            at,
            Align2::CENTER_CENTER,
            "!",
            FontId::new(r * 1.5, text::tab_active().family),
            Color32::WHITE,
        );
    }
}

/// A node's head: its mark or its dot, its name, and a quiet word.
fn head_words(painter: &Painter, head: Rect, node: &Node, z: f32) {
    let arrow = node.ins.iter().any(|s| s.in_head);
    let mut x = head.left() + (12.0 + if arrow { ARROW.x } else { 0.0 }) * z;
    let middle = head.center().y;
    if let Some(icon) = node.icon {
        let spot = Rect::from_center_size(pos2(x + 7.0 * z, middle), Vec2::splat(14.0 * z));
        icons::icon(painter, spot, icon, Color32::from_white_alpha(205));
        x += 21.0 * z;
    }
    if let Some(dot) = node.dot {
        painter.circle_filled(pos2(x + 4.5 * z, middle), 4.5 * z, dot);
        x += 15.0 * z;
    }
    let name = painter.text(
        pos2(x, middle),
        Align2::LEFT_CENTER,
        &node.title,
        scaled(text::tab_active(), z),
        colour::TEXT_EMPHASIS,
    );
    if !node.quiet.is_empty() {
        painter.text(
            pos2(name.right() + 10.0 * z, middle),
            Align2::LEFT_CENTER,
            &node.quiet,
            scaled(text::small(), z),
            Color32::from_white_alpha(170),
        );
    }
}

/// A slot's name, its first line beside its end and the rest under it.
fn label(painter: &Painter, at: Pos2, slot: &Slot, align: Align2, z: f32) {
    let tint = if align == Align2::LEFT_CENTER {
        colour::TEXT_LABEL
    } else {
        colour::TEXT_PRIMARY
    };
    for (n, words) in slot.label.split('\n').enumerate() {
        painter.text(
            at + vec2(0.0, LINE_H * n as f32 * z),
            align,
            words,
            scaled(text::row(), z),
            tint,
        );
    }
}

/// A slot's end at the node's edge: an arrow inside it, or a ring on it.
fn draw_end(painter: &Painter, at: Pos2, slot: &Slot, side: Side, z: f32) {
    let ring = |tint: Color32, square: bool| {
        if square {
            let one = 4.0 * z;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let spot = Rect::from_center_size(
                    at + vec2(dx, dy) * (2.7 * z),
                    Vec2::splat(if slot.joined { one + 0.6 * z } else { one }),
                );
                if slot.joined {
                    painter.rect_filled(spot, 1.0, tint);
                } else {
                    painter.rect(
                        spot,
                        1.0,
                        colour::CARD,
                        Stroke::new(z, tint),
                        StrokeKind::Inside,
                    );
                }
            }
            return;
        }
        let fill = if slot.joined { tint } else { colour::CARD };
        painter.circle(at, DOT_R * z, fill, Stroke::new((1.8 * z).max(1.0), tint));
    };
    match slot.look {
        Look::Bare => {}
        Look::Ring(tint) => ring(tint, false),
        Look::Squares(tint) => ring(tint, true),
        Look::Arrow => {
            let (w, h) = (ARROW.x * z, ARROW.y * z / 2.0);
            let left = if side == Side::In {
                at.x
            } else {
                at.x - w - 1.0 * z
            };
            let points = vec![
                pos2(left, at.y - h),
                pos2(left + w, at.y),
                pos2(left, at.y + h),
            ];
            let pen = Stroke::new((1.5 * z).max(1.0), ink::RUNS);
            // Nothing goes into the head until it's joined there.
            if slot.joined || side == Side::In {
                painter.add(Shape::convex_polygon(points, ink::RUNS, Stroke::NONE));
            } else {
                painter.add(Shape::closed_line(points, pen));
            }
        }
    }
}

/// A slot's box, showing what it holds.
fn draw_box(painter: &Painter, rect: Rect, held: &Held, z: f32) {
    let round = CornerRadius::same((4.0 * z) as u8);
    let edge = Stroke::new(1.0, colour::FIELD_BORDER);
    let font = scaled(text::row(), z);
    let framed = |rect: Rect| {
        painter.rect(rect, round, colour::FIELD, edge, StrokeKind::Inside);
        rect.shrink2(vec2(7.0 * z, 0.0))
    };
    match held {
        Held::Words(words) => {
            let room = framed(rect);
            cut_words(painter, room, words, font, colour::TEXT_PRIMARY);
        }
        Held::Number(n) => {
            let room = framed(rect);
            cut_words(painter, room, &number(*n), font, colour::TEXT_PRIMARY);
        }
        Held::Choice(shown, hint) => {
            let mut room = framed(rect);
            let side = 11.0 * z;
            let arrow = Rect::from_center_size(
                pos2(room.right() - side / 2.0 + 2.0 * z, room.center().y),
                Vec2::splat(side),
            );
            icons::icon(painter, arrow, Icon::ChevronDown, colour::TEXT_META);
            room.max.x = arrow.left() - 2.0 * z;
            if shown.is_empty() {
                cut_words(painter, room, hint, font, colour::TEXT_META);
            } else {
                cut_words(painter, room, shown, font, colour::TEXT_PRIMARY);
            }
        }
        Held::Tick(on) => {
            let spot = Rect::from_center_size(rect.center(), Vec2::splat(15.0 * z));
            let fill = if *on { colour::ACCENT } else { colour::FIELD };
            painter.rect(spot, round, fill, edge, StrokeKind::Inside);
            if *on {
                icons::icon(painter, spot.shrink(2.5 * z), Icon::Check, Color32::WHITE);
            }
        }
        Held::Colour(rgba) => {
            let room = framed(rect);
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let tint = Color32::from_rgba_unmultiplied(
                byte(rgba[0]),
                byte(rgba[1]),
                byte(rgba[2]),
                byte(rgba[3]),
            );
            painter.rect_filled(room.shrink2(vec2(0.0, 5.0 * z)), 2.0, tint);
        }
        Held::Place(xy) => {
            for (n, room) in halves(rect).into_iter().enumerate() {
                let room = framed(room);
                cut_words(
                    painter,
                    room,
                    &number(xy[n]),
                    font.clone(),
                    colour::TEXT_PRIMARY,
                );
            }
        }
    }
}

/// A place's two boxes in the room of one.
pub(crate) fn halves(rect: Rect) -> [Rect; 2] {
    let gap = rect.height() * 0.2;
    let half = (rect.width() - gap) / 2.0;
    [
        rect.with_max_x(rect.left() + half),
        rect.with_min_x(rect.right() - half),
    ]
}

/// A number as a box shows it: at most three decimals, none it doesn't need.
pub(crate) fn number(n: f64) -> String {
    let shown = format!("{n:.3}");
    let shown = shown.trim_end_matches('0').trim_end_matches('.');
    if shown == "-0" {
        "0".to_string()
    } else {
        shown.to_string()
    }
}

/// Notes where a node's slots and boxes are, for tests to click them.
#[cfg(test)]
pub(crate) fn note_places(ui: &Ui, area: Rect, view: &GraphView, node: &Node, laid: &Laid) {
    let say = |name: String, rect: Rect| {
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new(("field named", name)), rect));
    };
    let spot = |at: Pos2| Rect::from_center_size(view.on_screen(area, at), Vec2::splat(4.0));
    let title = &node.title;
    say(title.clone(), view.rect_on_screen(area, laid.rect));
    for (slot, (at, held)) in node.ins.iter().zip(laid.ins.iter().zip(&laid.boxes)) {
        say(format!("{title} in {}", slot.label), spot(*at));
        if let Some(held) = held {
            say(
                format!("{title} box {}", slot.label),
                view.rect_on_screen(area, *held),
            );
        }
    }
    for (slot, at) in node.outs.iter().zip(&laid.outs) {
        say(format!("{title} out {}", slot.label), spot(*at));
    }
}
