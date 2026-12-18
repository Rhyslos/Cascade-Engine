//! The graph editor, a shared part (Milestone 3.8): boxes joined by wires
//! on a grid that pans and zooms, for any page that edits a graph
//! (conversations first). The page gives it its nodes each frame and is
//! told what was done to them; it keeps no nodes of its own, only where the
//! view looks.
//!
//! Each node is a box headed by its kind and name, with a few lines of what
//! it holds, an input dot on its left edge, and an output dot for each way
//! out on its right edge, labelled with what leads that way ("hearts > 5",
//! "hearts ≤ 5", a choice's words): its wire leaves from its own dot, so
//! the lines can be followed at a glance.
//!
//! Its keys and mouse: a click picks a node, a drag moves it; a drag from
//! an output dot to a node joins them, and a drag off a joined dot unjoins
//! it; the middle or right button drags the view, and the wheel zooms
//! towards the pointer; right-click on nothing asks to add a node there;
//! F fits every node in view, and Delete takes away the picked one.
//!
//! A wire dragged from a dot and let go on nothing opens a search there
//! (`drop_search`): the page offers what fits that end (a new node of a
//! kind that can join it, or one already there), and the one picked is
//! made and joined where the wire was dropped. A wire can be dragged
//! backwards too, from a node's input dot, for something to lead into it.

use super::theme::colour;
use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2, vec2};

/// The width of a node, in graph units.
pub(crate) const NODE_W: f32 = 220.0;
/// The height of a node's head, its body's lines, and an output's row.
pub(crate) const HEAD_H: f32 = 26.0;
pub(crate) const LINE_H: f32 = 18.0;
pub(crate) const PORT_H: f32 = 22.0;
/// The radius of a port's dot.
pub(crate) const DOT_R: f32 = 5.0;
/// The nearest and furthest the view zooms.
pub(crate) const ZOOM: (f32, f32) = (0.25, 2.5);

/// Where the view looks: the graph point at the area's top left, and how
/// big a graph unit is on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GraphView {
    pub(crate) offset: Vec2,
    pub(crate) zoom: f32,
}

impl Default for GraphView {
    fn default() -> Self {
        Self {
            offset: vec2(-40.0, -40.0),
            zoom: 1.0,
        }
    }
}

impl GraphView {
    /// A graph point on the screen, in `area`.
    pub(crate) fn on_screen(&self, area: Rect, at: Pos2) -> Pos2 {
        area.min + (at.to_vec2() - self.offset) * self.zoom
    }

    /// A screen point in `area` in the graph.
    pub(crate) fn in_graph(&self, area: Rect, at: Pos2) -> Pos2 {
        pos2(0.0, 0.0) + (at - area.min) / self.zoom + self.offset
    }

    /// Looks at all of `boxes` (graph rects) in `area`, with a margin, no
    /// closer than 1:1.
    pub(crate) fn fit(&mut self, area: Rect, boxes: &[Rect]) {
        let Some(all) = boxes.iter().copied().reduce(|a, b| a.union(b)) else {
            *self = Self::default();
            return;
        };
        let all = all.expand(40.0);
        let zoom = (area.width() / all.width())
            .min(area.height() / all.height())
            .clamp(ZOOM.0, 1.0);
        self.zoom = zoom;
        let shown = area.size() / zoom;
        self.offset = all.center().to_vec2() - shown / 2.0;
    }
}

/// One way out of a node: what it's labelled with (empty for a plain
/// next), and the node it leads to, by its place in the list given.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Out {
    pub(crate) label: String,
    pub(crate) to: Option<usize>,
}

impl Out {
    /// Its row's height: a line for its label, more for each line its
    /// label wraps onto.
    pub(crate) fn height(&self) -> f32 {
        PORT_H + self.label.matches('\n').count() as f32 * LINE_H
    }
}

/// How many letters fit on a line of a node's body, and of a way out's
/// label (which leaves room for its dot).
pub(crate) const BODY_LETTERS: usize = 32;
pub(crate) const LABEL_LETTERS: usize = 28;
/// The most lines one text grows a node by; the rest is cut with "…".
pub(crate) const MOST_LINES: usize = 10;

/// `words` broken onto lines of at most `letters` letters, at spaces
/// where it can (a longer word is broken where it must), at most
/// [`MOST_LINES`], the last ending with "…" if there was more. A node
/// grows to hold every line, so what's in it is seen without picking it.
pub(crate) fn wrap(words: &str, letters: usize) -> Vec<String> {
    let letters = letters.max(4);
    let mut lines: Vec<String> = Vec::new();
    for part in words.split('\n') {
        let mut line = String::new();
        for word in part.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            while word.len() > letters {
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                lines.push(word.drain(..letters).collect());
            }
            let word: String = word.into_iter().collect();
            let fits = line.chars().count() + usize::from(!line.is_empty()) + word.chars().count();
            if fits > letters && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&word);
        }
        lines.push(line);
    }
    if lines.len() > MOST_LINES {
        lines.truncate(MOST_LINES);
        if let Some(last) = lines.last_mut() {
            let keep: String = last.chars().take(letters.saturating_sub(1)).collect();
            *last = format!("{keep}…");
        }
    }
    lines
}

/// A node as the page gives it: where it is in the graph, its head (kind
/// and name) and its colour, a few lines of what it holds, whether it can
/// be led to (an input dot) and its ways out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub(crate) at: Pos2,
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) tint: Color32,
    pub(crate) lines: Vec<String>,
    pub(crate) input: bool,
    pub(crate) outs: Vec<Out>,
    /// Marked as where the graph starts.
    pub(crate) start: bool,
    /// Marked as having a problem.
    pub(crate) trouble: bool,
}

impl Node {
    /// Its box in the graph.
    pub(crate) fn rect(&self) -> Rect {
        let body = self.lines.len().max(1) as f32 * LINE_H + 8.0;
        let outs: f32 = self.outs.iter().map(Out::height).sum();
        Rect::from_min_size(self.at, vec2(NODE_W, HEAD_H + body + outs + 6.0))
    }

    /// Its input dot, in the graph.
    pub(crate) fn input_dot(&self) -> Pos2 {
        pos2(self.at.x, self.at.y + HEAD_H / 2.0)
    }

    /// The output dot of its way out `n`, in the graph.
    pub(crate) fn out_dot(&self, n: usize) -> Pos2 {
        let body = self.lines.len().max(1) as f32 * LINE_H + 8.0;
        let above: f32 = self.outs.iter().take(n).map(Out::height).sum();
        pos2(
            self.at.x + NODE_W,
            self.at.y + HEAD_H + body + above + PORT_H / 2.0,
        )
    }
}

/// What was done in the graph this frame, for the page to make so.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Done {
    /// A node moved, by how much in graph units (once it's let go too).
    pub(crate) moved: Option<(usize, Vec2)>,
    /// Whether a move ended this frame (one undo step).
    pub(crate) let_go: bool,
    /// A node picked, or the background clicked (`Some(None)`).
    pub(crate) picked: Option<Option<usize>>,
    /// A way out joined to a node: (node, way out, node led to).
    pub(crate) joined: Option<(usize, usize, usize)>,
    /// A way out unjoined: (node, way out).
    pub(crate) unjoined: Option<(usize, usize)>,
    /// A node to add, asked for at this graph point.
    pub(crate) add_at: Option<Pos2>,
    /// The picked node to take away.
    pub(crate) delete: Option<usize>,
    /// A node right-clicked: picked, its menu opening.
    pub(crate) menu: Option<usize>,
    /// A node double-clicked, to change what it says.
    pub(crate) edit: Option<usize>,
    /// The nodes inside a box dragged on the background, to pick.
    pub(crate) boxed: Option<Vec<usize>>,
}

/// What the graph keeps between frames besides its view: a wire being
/// dragged from a way out, and a node being moved.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Dragging {
    /// From (node, way out), to where the pointer is, in the graph.
    pub(crate) wire: Option<(usize, usize, Pos2)>,
    /// Back from a node's input dot, to where the pointer is.
    pub(crate) into: Option<(usize, Pos2)>,
    /// The node being moved.
    pub(crate) node: Option<usize>,
    /// A wire let go on nothing, its search open.
    pub(crate) searching: Option<Searching>,
    /// A box being dragged on the background to pick what's in it: where
    /// it started, in the graph.
    pub(crate) boxing: Option<Pos2>,
    /// The node whose right-click menu is open.
    pub(crate) menu: Option<usize>,
}

/// The end a wire was dragged from: a node's way out, or its input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loose {
    Out(usize, usize),
    In(usize),
}

/// A wire let go on nothing: where, what's typed to find a node for it,
/// and which of the offers is chosen.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Searching {
    pub(crate) loose: Loose,
    /// Where it was let go, in the graph.
    pub(crate) at: Pos2,
    pub(crate) typed: String,
    pub(crate) chosen: usize,
    /// The box takes the keyboard on the frame it opens.
    focus: bool,
}

/// Something the page offers a loose wire: what it's called, and a quiet
/// word after (its kind).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Offer {
    pub(crate) label: String,
    pub(crate) detail: String,
}

/// Whether every word of `typed` is in `offer`'s words.
pub(crate) fn matches(offer: &Offer, typed: &str) -> bool {
    let words = format!("{} {}", offer.label, offer.detail).to_lowercase();
    typed
        .to_lowercase()
        .split_whitespace()
        .all(|w| words.contains(w))
}

/// The node whose input dot is under a graph point, within `reach`.
pub(crate) fn in_at(nodes: &[Node], at: Pos2, reach: f32) -> Option<usize> {
    nodes
        .iter()
        .rposition(|n| n.input && n.input_dot().distance(at) <= reach)
}

/// The node under a graph point, the top one (last given) first.
pub(crate) fn node_at(nodes: &[Node], at: Pos2) -> Option<usize> {
    nodes.iter().rposition(|n| n.rect().contains(at))
}

/// The way out whose dot is under a graph point, within `reach` units.
pub(crate) fn out_at(nodes: &[Node], at: Pos2, reach: f32) -> Option<(usize, usize)> {
    nodes.iter().enumerate().rev().find_map(|(i, n)| {
        (0..n.outs.len())
            .find(|o| n.out_dot(*o).distance(at) <= reach)
            .map(|o| (i, o))
    })
}

/// Draws the graph of `nodes` over `area`, the node `picked` outlined, and
/// says what was done this frame. `view` and `dragging` are the page's,
/// kept between frames.
#[cfg(test)]
pub(crate) fn graph(
    ui: &mut Ui,
    area: Rect,
    nodes: &[Node],
    picked: Option<usize>,
    view: &mut GraphView,
    dragging: &mut Dragging,
) -> Done {
    graph_with(ui, area, nodes, picked, &[], view, dragging).0
}

/// [`graph`] with more nodes picked besides `picked` (`also`, lit as it
/// is), giving the graph's response too, for a node's menu to hang on.
pub(crate) fn graph_with(
    ui: &mut Ui,
    area: Rect,
    nodes: &[Node],
    picked: Option<usize>,
    also: &[usize],
    view: &mut GraphView,
    dragging: &mut Dragging,
) -> (Done, Response) {
    let mut done = Done::default();
    let response = ui.interact(area, ui.id().with("graph"), Sense::click_and_drag());
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, colour::VIEWPORT);
    grid_lines(&painter, area, view);
    let pointer = ui.input(|i| i.pointer.latest_pos());

    // Panning and zooming.
    if response.dragged_by(egui::PointerButton::Middle)
        || response.dragged_by(egui::PointerButton::Secondary)
    {
        view.offset -= response.drag_delta() / view.zoom;
    }
    if response.hovered()
        && let Some(at) = pointer
    {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            let before = view.in_graph(area, at);
            view.zoom = (view.zoom * (1.0 + scroll * 0.0015)).clamp(ZOOM.0, ZOOM.1);
            let after = view.in_graph(area, at);
            view.offset += before - after;
        }
    }
    // Picking, moving, wiring.
    let reach = (DOT_R * 2.0) / view.zoom.max(0.1);
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        let at = view.in_graph(area, at);
        dragging.searching = None;
        if let Some((n, o)) = out_at(nodes, at, reach) {
            // A drag off a joined dot unjoins it, and carries the wire on.
            if nodes[n].outs[o].to.is_some() {
                done.unjoined = Some((n, o));
            }
            dragging.wire = Some((n, o, at));
        } else if let Some(n) = in_at(nodes, at, reach) {
            dragging.into = Some((n, at));
        } else if let Some(n) = node_at(nodes, at) {
            dragging.node = Some(n);
            // A node among several picked moves them all, still picked.
            if !also.contains(&n) {
                done.picked = Some(Some(n));
            }
        } else {
            dragging.boxing = Some(at);
        }
    }
    if response.dragged_by(egui::PointerButton::Primary) {
        let delta = response.drag_delta() / view.zoom;
        if let Some((n, o, _)) = dragging.wire
            && let Some(at) = pointer
        {
            dragging.wire = Some((n, o, view.in_graph(area, at)));
        } else if let Some((n, _)) = dragging.into
            && let Some(at) = pointer
        {
            dragging.into = Some((n, view.in_graph(area, at)));
        } else if let Some(n) = dragging.node {
            done.moved = Some((n, delta));
        }
    }
    if response.drag_stopped() {
        if let Some((n, o, at)) = dragging.wire.take() {
            match node_at(nodes, at) {
                Some(to) if to != n && nodes[to].input => done.joined = Some((n, o, to)),
                Some(_) => {}
                // Let go on nothing: a search for what to join there.
                None => dragging.searching = Some(Searching::new(Loose::Out(n, o), at)),
            }
        }
        if let Some((to, at)) = dragging.into.take() {
            match node_at(nodes, at) {
                // Onto a node: its first way out that leads nowhere yet.
                Some(n) if n != to => {
                    if let Some(o) = nodes[n].outs.iter().position(|out| out.to.is_none()) {
                        done.joined = Some((n, o, to));
                    }
                }
                Some(_) => {}
                None => dragging.searching = Some(Searching::new(Loose::In(to), at)),
            }
        }
        if dragging.node.take().is_some() {
            done.let_go = true;
        }
        if let (Some(from), Some(at)) = (dragging.boxing.take(), pointer) {
            let held = Rect::from_two_pos(from, view.in_graph(area, at));
            done.boxed = Some(
                nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| held.intersects(n.rect()))
                    .map(|(i, _)| i)
                    .collect(),
            );
        }
    }
    if response.clicked_by(egui::PointerButton::Primary)
        && let Some(at) = response.interact_pointer_pos()
    {
        done.picked = Some(node_at(nodes, view.in_graph(area, at)));
    }
    if response.secondary_clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        match node_at(nodes, view.in_graph(area, at)) {
            Some(n) => {
                if picked != Some(n) && !also.contains(&n) {
                    done.picked = Some(Some(n));
                }
                done.menu = Some(n);
            }
            None => done.add_at = Some(view.in_graph(area, at)),
        }
    }
    if response.double_clicked_by(egui::PointerButton::Primary)
        && let Some(at) = response.interact_pointer_pos()
    {
        done.edit = node_at(nodes, view.in_graph(area, at));
    }
    if response.hovered() || response.has_focus() {
        let (fit, delete) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::F) && !i.modifiers.any(),
                i.key_pressed(egui::Key::Delete),
            )
        });
        if fit && !ui.ctx().text_edit_focused() {
            let boxes: Vec<Rect> = nodes.iter().map(Node::rect).collect();
            view.fit(area, &boxes);
        }
        if delete && !ui.ctx().text_edit_focused() {
            done.delete = picked;
        }
    }

    // Wires, under the boxes.
    let zoom = view.zoom;
    for (i, node) in nodes.iter().enumerate() {
        for (o, out) in node.outs.iter().enumerate() {
            let Some(to) = out.to.and_then(|t| nodes.get(t)) else {
                continue;
            };
            let from = view.on_screen(area, node.out_dot(o));
            let into = view.on_screen(area, to.input_dot());
            let lit = picked == Some(i) || picked == out.to;
            let ink = if lit {
                colour::ACCENT
            } else {
                colour::TEXT_FAINT
            };
            wire(
                &painter,
                from,
                into,
                Stroke::new(if lit { 2.0 } else { 1.5 }, ink),
                zoom,
            );
        }
    }
    // The wire in hand, or let go and waiting for its search.
    let loose = dragging
        .wire
        .map(|(n, o, at)| (Loose::Out(n, o), at))
        .or(dragging.into.map(|(n, at)| (Loose::In(n), at)))
        .or(dragging.searching.as_ref().map(|s| (s.loose, s.at)));
    if let Some((loose, at)) = loose {
        let ink = Stroke::new(2.0, colour::ACCENT);
        match loose {
            Loose::Out(n, o) => {
                if let Some(node) = nodes.get(n).filter(|node| o < node.outs.len()) {
                    let from = view.on_screen(area, node.out_dot(o));
                    wire(&painter, from, view.on_screen(area, at), ink, zoom);
                }
            }
            Loose::In(n) => {
                if let Some(node) = nodes.get(n) {
                    let into = view.on_screen(area, node.input_dot());
                    wire(&painter, view.on_screen(area, at), into, ink, zoom);
                }
            }
        }
    }
    for (i, node) in nodes.iter().enumerate() {
        draw_node(
            &painter,
            area,
            view,
            node,
            picked == Some(i) || also.contains(&i),
        );
    }
    // The box being dragged, over everything.
    if let (Some(from), Some(at)) = (dragging.boxing, pointer) {
        let held = Rect::from_two_pos(view.on_screen(area, from), at);
        painter.rect_filled(held, 0.0, colour::ACCENT.gamma_multiply(0.12));
        painter.rect_stroke(
            held,
            0.0,
            Stroke::new(1.0, colour::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    (done, response)
}

impl Searching {
    fn new(loose: Loose, at: Pos2) -> Self {
        Self {
            loose,
            at,
            typed: String::new(),
            chosen: 0,
            focus: true,
        }
    }
}

/// The search for a wire let go on nothing, drawn where it was let go:
/// a box to type in over the `offers` that match, the chosen one lit.
/// Up and Down choose, Enter or a click takes one, Escape or a click
/// anywhere else lets the wire go. Gives the loose end, where it was let
/// go (in the graph) and the place in `offers` of the one taken.
pub(crate) fn drop_search(
    ui: &mut Ui,
    area: Rect,
    view: &GraphView,
    dragging: &mut Dragging,
    offers: &[Offer],
) -> Option<(Loose, Pos2, usize)> {
    use super::theme::size;
    let searching = dragging.searching.as_mut()?;
    let shown: Vec<usize> = (0..offers.len())
        .filter(|&n| matches(&offers[n], &searching.typed))
        .collect();
    let count = shown.len();
    let (up, down, enter, escape) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
        )
    });
    if down && count > 0 {
        searching.chosen = (searching.chosen + 1) % count;
    }
    if up && count > 0 {
        searching.chosen = (searching.chosen + count - 1) % count;
    }
    searching.chosen = searching.chosen.min(count.saturating_sub(1));
    let mut taken = if enter {
        shown.get(searching.chosen).copied()
    } else {
        None
    };
    let corner = view.on_screen(area, searching.at);
    let width = size::SEARCH_LIST_W * 0.6;
    let popup_id = ui.id().with("graph search");
    // Its whole height: as drawn last frame, or worked out before its
    // first.
    let height = ui
        .ctx()
        .memory(|m| m.area_rect(popup_id))
        .map_or(search_height(), |r| r.height());
    let corner = search_corner(area, corner, vec2(width, height));
    let popup = egui::Area::new(popup_id)
        .order(egui::Order::Foreground)
        .fixed_pos(corner)
        .show(ui.ctx(), |ui| {
            super::widgets::dialog_frame().show(ui, |ui| {
                ui.set_width(width);
                let field = super::fields::search_box(
                    ui,
                    "Find a node to join",
                    &mut searching.typed,
                    "Find a node to join",
                    f32::INFINITY,
                );
                if std::mem::take(&mut searching.focus) {
                    field.request_focus();
                }
                if field.changed() {
                    searching.chosen = 0;
                }
                ui.add_space(size::GAP);
                let rows: Vec<super::widgets::Result<'_>> = shown
                    .iter()
                    .map(|&n| super::widgets::Result {
                        icon: None,
                        name: &offers[n].label,
                        detail: &offers[n].detail,
                        right: "",
                    })
                    .collect();
                let clicked = super::widgets::result_list(
                    ui,
                    &rows,
                    &mut searching.chosen,
                    size::SEARCH_LIST_H * 0.75,
                    "Nothing fits.",
                );
                if let Some(row_at) = clicked {
                    taken = Some(shown[row_at]);
                }
            });
        });
    let clicked_away = ui.input(|i| i.pointer.any_pressed()) && !popup.response.contains_pointer();
    let loose = searching.loose;
    let at = searching.at;
    if escape || clicked_away || taken.is_some() {
        dragging.searching = None;
    }
    taken.map(|n| (loose, at, n))
}

/// How high the drop search is before it's first drawn: its box, the gap
/// and its list, in its frame.
fn search_height() -> f32 {
    use super::theme::size;
    size::FIELD_H + size::GAP + size::SEARCH_LIST_H * 0.75 + 2.0 * size::DIALOG_PAD
}

/// Where the drop search of `size` goes for a wire let go at `at`: under
/// it, or over it where there's no room under, always wholly inside the
/// graph's `area`.
pub(crate) fn search_corner(area: Rect, at: Pos2, size: egui::Vec2) -> Pos2 {
    let y = if at.y + size.y > area.bottom() {
        at.y - size.y
    } else {
        at.y
    };
    pos2(
        at.x.min(area.right() - size.x).max(area.left()),
        y.min(area.bottom() - size.y).max(area.top()),
    )
}

/// The grid behind the graph, a line every 40 units.
fn grid_lines(painter: &egui::Painter, area: Rect, view: &GraphView) {
    let step = 40.0 * view.zoom;
    if step < 8.0 {
        return;
    }
    let start = view.on_screen(area, pos2(0.0, 0.0));
    let ink = Stroke::new(1.0, colour::GROUP_GAP);
    let mut x = area.left() + (start.x - area.left()).rem_euclid(step);
    while x < area.right() {
        painter.vline(x, area.y_range(), ink);
        x += step;
    }
    let mut y = area.top() + (start.y - area.top()).rem_euclid(step);
    while y < area.bottom() {
        painter.hline(area.x_range(), y, ink);
        y += step;
    }
}

/// A wire from an output dot to an input dot: a curve leaving right and
/// arriving from the left.
fn wire(painter: &egui::Painter, from: Pos2, to: Pos2, stroke: Stroke, zoom: f32) {
    let pull = ((to.x - from.x).abs() * 0.5).max(60.0 * zoom);
    let shape = egui::epaint::CubicBezierShape::from_points_stroke(
        [from, from + vec2(pull, 0.0), to - vec2(pull, 0.0), to],
        false,
        Color32::TRANSPARENT,
        stroke,
    );
    painter.add(shape);
}

/// One node: its box, head, lines, dots and the labels of its ways out.
fn draw_node(painter: &egui::Painter, area: Rect, view: &GraphView, node: &Node, picked: bool) {
    let z = view.zoom;
    let rect = node.rect();
    let screen = Rect::from_min_max(
        view.on_screen(area, rect.min),
        view.on_screen(area, rect.max),
    );
    if !screen.intersects(area) {
        return;
    }
    let radius = 6.0 * z;
    painter.rect_filled(screen, radius, colour::CARD);
    let head = screen.with_max_y(screen.top() + HEAD_H * z);
    painter.rect_filled(
        head,
        egui::CornerRadius {
            nw: radius as u8,
            ne: radius as u8,
            sw: 0,
            se: 0,
        },
        node.tint.gamma_multiply(0.35),
    );
    let edge = if picked {
        Stroke::new(2.0, colour::ACCENT)
    } else if node.trouble {
        Stroke::new(1.5, colour::ERROR)
    } else {
        Stroke::new(1.0, colour::CARD_BORDER)
    };
    painter.rect_stroke(screen, radius, edge, egui::StrokeKind::Outside);
    let font = |px: f32| egui::FontId::proportional((px * z).max(1.0));
    if z >= 0.4 {
        let kind = format!("{}:", node.kind);
        let left = head.left_center() + vec2(8.0 * z, 0.0);
        let kind_galley = painter.layout_no_wrap(kind, font(12.0), node.tint);
        let kind_w = kind_galley.size().x;
        painter.galley(
            left - vec2(0.0, kind_galley.size().y / 2.0),
            kind_galley,
            node.tint,
        );
        painter.text(
            left + vec2(kind_w + 5.0 * z, 0.0),
            egui::Align2::LEFT_CENTER,
            &node.name,
            egui::FontId::monospace((12.0 * z).max(1.0)),
            colour::TEXT_PRIMARY,
        );
        if node.start {
            painter.text(
                head.right_center() - vec2(8.0 * z, 0.0),
                egui::Align2::RIGHT_CENTER,
                "Start",
                font(11.0),
                colour::SUCCESS_TEXT,
            );
        }
        for (n, line) in node.lines.iter().enumerate() {
            let at = pos2(
                screen.left() + 10.0 * z,
                head.bottom() + (6.0 + LINE_H * (n as f32 + 0.5)) * z,
            );
            let galley = painter.layout_no_wrap(line.clone(), font(12.0), colour::TEXT_BODY);
            painter.galley(
                at - vec2(0.0, galley.size().y / 2.0),
                galley,
                colour::TEXT_BODY,
            );
        }
    }
    // Its ways out: each a row, its label up to the dot on the right edge.
    for (o, out) in node.outs.iter().enumerate() {
        let dot = view.on_screen(area, node.out_dot(o));
        if z >= 0.4 {
            painter.hline(
                screen.left() + 6.0 * z..=screen.right() - 6.0 * z,
                dot.y - PORT_H * z / 2.0,
                Stroke::new(1.0, colour::LINE),
            );
            let label = if out.label.is_empty() {
                "next"
            } else {
                out.label.as_str()
            };
            let ink = if out.to.is_some() {
                colour::TEXT_BODY
            } else {
                colour::TEXT_META
            };
            // Its first line beside the dot, the rest under it.
            for (n, line) in label.split('\n').enumerate() {
                painter.text(
                    dot + vec2(-12.0 * z, LINE_H * n as f32 * z),
                    egui::Align2::RIGHT_CENTER,
                    line,
                    font(11.5),
                    ink,
                );
            }
        }
        let joined = out.to.is_some();
        painter.circle(
            dot,
            DOT_R * z,
            if joined { node.tint } else { colour::CARD },
            Stroke::new(1.5, node.tint),
        );
    }
    if node.input {
        let dot = view.on_screen(area, node.input_dot());
        painter.circle(
            dot,
            DOT_R * z,
            colour::CARD,
            Stroke::new(1.5, colour::TEXT_LABEL),
        );
    }
}

#[cfg(test)]
#[path = "graph_tests.rs"]
mod tests;
