//! The graph editor, a shared part: nodes joined by lines on a grid that
//! pans and zooms, for any page that edits a graph (flows, conversations).
//! The page gives it its nodes and lines each frame and is told what was
//! done to them ([`Done`]); it keeps none of its own, only where the view
//! looks and what's in hand ([`Dragging`]).
//!
//! - A node is a coloured head with its name, and a row for each slot: what
//!   goes in on its left edge, what comes out on its right, an arrow for
//!   what runs next and a ring for a value. An open slot may have a box.
//! - A click picks, a drag moves (on the grid), a box dragged round nodes
//!   picks them all, Shift adds. A drag from a slot joins; let go on
//!   nothing it opens the menu of what fits there, and a right-click on
//!   nothing opens the same menu with everything ([`super::graph_menu`]).
//! - A double-click on a line bends it; a bend is dragged, or right-clicked
//!   away. Lines are [`super::graph_draw`]'s to draw.
//! - The middle or right button drags the view, the wheel zooms, F fits
//!   everything, and Delete takes away what's picked.

use super::graph_draw as draw;
use super::icons::Icon;
use super::theme::{colour, text};
use eframe::egui::{self, Color32, Context, Pos2, Rect, Response, Sense, Ui, Vec2, pos2, vec2};

/// The height of a node's head, a slot's row, and a line of plain words.
pub(crate) const HEAD_H: f32 = 28.0;
pub(crate) const ROW_H: f32 = 24.0;
pub(crate) const LINE_H: f32 = 18.0;
/// The room over and under a node's rows.
pub(crate) const PAD: f32 = 6.0;
/// The least width of a node, and the step its width and place go by.
pub(crate) const NODE_W: f32 = 96.0;
pub(crate) const GRID: f32 = 16.0;
/// An arrow's size, and a ring's radius.
pub(crate) const ARROW: Vec2 = vec2(12.0, 15.0);
pub(crate) const DOT_R: f32 = 4.5;
/// A box's height, and the room beside a slot's edge for its ring.
const BOX_H: f32 = 20.0;
const EDGE: f32 = 14.0;
/// The nearest and furthest the view zooms.
pub(crate) const ZOOM: (f32, f32) = (0.2, 2.5);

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

    /// A graph box on the screen, in `area`.
    pub(crate) fn rect_on_screen(&self, area: Rect, rect: Rect) -> Rect {
        Rect::from_min_max(
            self.on_screen(area, rect.min),
            self.on_screen(area, rect.max),
        )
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
        self.zoom = (area.width() / all.width())
            .min(area.height() / all.height())
            .clamp(ZOOM.0, 1.0);
        self.offset = all.center().to_vec2() - area.size() / self.zoom / 2.0;
    }

    /// Zooms to `zoom`, the graph point under the screen's `at` staying
    /// under it.
    pub(crate) fn zoom_at(&mut self, area: Rect, at: Pos2, zoom: f32) {
        let before = self.in_graph(area, at);
        self.zoom = zoom.clamp(ZOOM.0, ZOOM.1);
        self.offset += before - self.in_graph(area, at);
    }
}

/// How a slot is drawn at the node's edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Look {
    /// An arrow: what runs next.
    Arrow,
    /// A ring: a value, in its type's colour.
    Ring(Color32),
    /// Four small squares: a list of values.
    Squares(Color32),
    /// Nothing: a setting no line goes into.
    Bare,
}

/// What an open slot's box holds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Held {
    /// Words typed in it.
    Words(String),
    /// A number typed in it.
    Number(f64),
    /// One of a list, as it's shown; the hint shown while none is chosen.
    Choice(String, &'static str),
    /// A tick.
    Tick(bool),
    /// A colour.
    Colour([f32; 4]),
    /// A place, or a direction.
    Place([f64; 2]),
}

/// What was put in a slot's box.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Given {
    Words(String),
    Number(f64),
    /// The choice at this place in the list given for it.
    Pick(usize),
    Tick(bool),
    Colour([f32; 4]),
    Place([f64; 2]),
}

/// One slot of a node.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slot {
    /// What it's called, on as many lines as it has.
    pub(crate) label: String,
    pub(crate) look: Look,
    /// Whether a line is joined to it.
    pub(crate) joined: bool,
    /// In the node's head rather than on a row.
    pub(crate) in_head: bool,
    /// Its box, shown while nothing is joined.
    pub(crate) held: Option<Held>,
    /// On the same row as the slot after it, before its box (a sign).
    pub(crate) beside: bool,
    /// What pointing at it says.
    pub(crate) tip: String,
}

impl Slot {
    /// An arrow in the node's head.
    pub(crate) fn arrow(joined: bool) -> Self {
        Self {
            in_head: true,
            ..Self::way("", joined)
        }
    }

    /// An arrow on a row of its own, called `label`.
    pub(crate) fn way(label: &str, joined: bool) -> Self {
        Self {
            label: label.to_string(),
            look: Look::Arrow,
            joined,
            in_head: false,
            held: None,
            beside: false,
            tip: String::new(),
        }
    }

    fn row_h(&self) -> f32 {
        ROW_H + self.label.matches('\n').count() as f32 * LINE_H
    }
}

/// A node as the page gives it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub(crate) at: Pos2,
    pub(crate) title: String,
    /// A quiet word after its name (`starts here`).
    pub(crate) quiet: String,
    pub(crate) icon: Option<Icon>,
    /// A dot before its name, in a type's colour.
    pub(crate) dot: Option<Color32>,
    /// Its head's colour.
    pub(crate) head: Color32,
    /// Plain words under its head.
    pub(crate) lines: Vec<String>,
    /// What goes in, and what comes out.
    pub(crate) ins: Vec<Slot>,
    pub(crate) outs: Vec<Slot>,
    /// Whether what comes out starts on the same row as what goes in.
    pub(crate) side_by_side: bool,
    /// A sign drawn large in it (`&&`).
    pub(crate) sign: String,
    /// What's wrong with it, if anything is.
    pub(crate) trouble: Option<String>,
    /// Turned off: drawn faint.
    pub(crate) off: bool,
    /// Lit, as where the game is now.
    pub(crate) lit: bool,
    /// A note over it.
    pub(crate) note: String,
    /// What its small + adds, shown while it's picked.
    pub(crate) plus: &'static str,
}

impl Node {
    /// A node with a name and a head's colour, nothing on it yet.
    pub(crate) fn new(at: Pos2, title: &str, head: Color32) -> Self {
        Self {
            at,
            title: title.to_string(),
            quiet: String::new(),
            icon: None,
            dot: None,
            head,
            lines: Vec::new(),
            ins: Vec::new(),
            outs: Vec::new(),
            side_by_side: false,
            sign: String::new(),
            trouble: None,
            off: false,
            lit: false,
            note: String::new(),
            plus: "",
        }
    }
}

/// Which side of a node a slot is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Side {
    In,
    Out,
}

/// A slot: its node, its side and its place there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct End {
    pub(crate) node: usize,
    pub(crate) side: Side,
    pub(crate) slot: usize,
}

impl End {
    pub(crate) fn into(node: usize, slot: usize) -> Self {
        Self {
            node,
            side: Side::In,
            slot,
        }
    }

    pub(crate) fn out(node: usize, slot: usize) -> Self {
        Self {
            node,
            side: Side::Out,
            slot,
        }
    }
}

/// How a line is drawn while a game is watched.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Flow {
    /// Nothing's watched: as it is.
    Still,
    /// Watched, and not running.
    Resting,
    /// Ran just now: 1 as it runs, fading to 0.
    Running(f32),
}

/// A line from a slot out to a slot in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wire {
    pub(crate) from: End,
    pub(crate) to: End,
    /// The points it bends through.
    pub(crate) bends: Vec<Pos2>,
    pub(crate) flow: Flow,
}

/// A note round some nodes: a titled box behind them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Frame {
    pub(crate) rect: Rect,
    pub(crate) title: String,
}

/// One of a box's choices, as its list shows it.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Choice {
    pub(crate) label: String,
    /// Quiet words after it.
    pub(crate) detail: String,
    /// A dot before it, in a type's colour.
    pub(crate) dot: Option<Color32>,
}

/// Everything the page gives the graph for a frame.
pub(crate) struct Graph<'a> {
    pub(crate) nodes: &'a [Node],
    pub(crate) wires: &'a [Wire],
    pub(crate) frames: &'a [Frame],
    /// The node picked, whose settings show, and the others picked with it.
    pub(crate) picked: Option<usize>,
    pub(crate) also: &'a [usize],
    /// The note picked.
    pub(crate) frame: Option<usize>,
    /// Whether a line may go from a slot out to a slot in.
    pub(crate) fits: &'a dyn Fn(End, End) -> bool,
    /// The choices of a slot's box.
    pub(crate) choices: &'a dyn Fn(End) -> Vec<Choice>,
}

impl Graph<'_> {
    fn is_picked(&self, n: usize) -> bool {
        self.picked == Some(n) || self.also.contains(&n)
    }
}

/// What was done in the graph this frame, for the page to make so.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Done {
    /// A node moved, by how much in graph units; every other one picked
    /// with it moves too.
    pub(crate) moved: Option<(usize, Vec2)>,
    /// A node picked, or the background clicked (`Some(None)`).
    pub(crate) picked: Option<Option<usize>>,
    /// A node to add to what's picked, or take out of it.
    pub(crate) toggled: Option<usize>,
    /// The nodes inside a box dragged on the background, to pick.
    pub(crate) boxed: Option<Vec<usize>>,
    /// A slot out joined to a slot in.
    pub(crate) joined: Option<(End, End)>,
    /// A line let go on a node, on none of its slots: the page finds one.
    pub(crate) onto: Option<(End, usize)>,
    /// The line at this place taken off.
    pub(crate) unjoined: Option<usize>,
    /// What's picked, to take away.
    pub(crate) delete: bool,
    /// A node right-clicked: its menu opening.
    pub(crate) menu: Option<usize>,
    /// A node double-clicked.
    pub(crate) edit: Option<usize>,
    /// A node's small + clicked.
    pub(crate) plus: Option<usize>,
    /// A slot's box given something new.
    pub(crate) given: Option<(End, Given)>,
    /// A line's bend: which line, which bend, and what happened to it.
    pub(crate) bend: Option<(usize, usize, Bend)>,
    /// A note: which, and what happened to it.
    pub(crate) frame: Option<(usize, FrameAct)>,
}

/// What happened to a line's bend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Bend {
    /// A new one, at this place in the graph.
    Add(Pos2),
    Move(Pos2),
    Remove,
}

/// What happened to a note round some nodes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FrameAct {
    Pick,
    /// Moved with everything in it.
    Move(Vec2),
    /// Its bottom right corner put here.
    Size(Pos2),
    Name(String),
    Menu,
}

/// What the graph keeps between frames besides its view: what's in hand,
/// and what's open.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Dragging {
    /// A line being dragged from a slot, to where the pointer is.
    pub(crate) wire: Option<(End, Pos2)>,
    /// The node being moved, how far the pointer went, and how far the
    /// node has gone by the grid's steps.
    node: Option<(usize, Vec2, Vec2)>,
    /// A line's bend being moved.
    bend: Option<(usize, usize)>,
    /// A note being moved (as a node is), or sized.
    frame: Option<(usize, Vec2, Vec2)>,
    sizing: Option<usize>,
    /// A box being dragged on the background: where it started.
    boxing: Option<Pos2>,
    /// The menu of nodes, open.
    pub(crate) searching: Option<super::graph_menu::Searching>,
    /// The node or note whose right-click menu is open.
    pub(crate) menu: Option<usize>,
    pub(crate) frame_menu: Option<usize>,
    /// The box being filled in.
    pub(crate) editing: Option<super::graph_menu::Editing>,
    /// The nodes as last laid out, so only those changed are again.
    laid: Vec<(Node, Laid)>,
}

impl Dragging {
    /// Lays `nodes` out, those that are as they were last time as they were
    /// laid out then.
    fn lay_out(&mut self, ctx: &Context, nodes: &[Node]) -> Vec<Laid> {
        self.laid.truncate(nodes.len());
        for (n, node) in nodes.iter().enumerate() {
            match self.laid.get_mut(n) {
                Some((was, _)) if was == node => {}
                Some(kept) => *kept = (node.clone(), lay(ctx, node)),
                None => self.laid.push((node.clone(), lay(ctx, node))),
            }
        }
        self.laid.iter().map(|(_, laid)| laid.clone()).collect()
    }

    /// Whether anything is in hand, so a change isn't finished yet.
    pub(crate) fn holding(&self) -> bool {
        self.node.is_some()
            || self.bend.is_some()
            || self.frame.is_some()
            || self.sizing.is_some()
            || self.editing.is_some()
    }
}

/// How many letters fit on a line of a node's words, and of a way out's
/// label.
pub(crate) const BODY_LETTERS: usize = 32;
pub(crate) const LABEL_LETTERS: usize = 28;
/// The most lines one text grows a node by; the rest is cut with "…".
pub(crate) const MOST_LINES: usize = 10;

/// `words` broken onto lines of at most `letters` letters, at spaces
/// where it can (a longer word is broken where it must), at most
/// [`MOST_LINES`], the last ending with "…" if there was more.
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

/// Where everything on a node is, in the graph.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Laid {
    pub(crate) rect: Rect,
    /// Each slot's middle at the node's edge, in and out.
    pub(crate) ins: Vec<Pos2>,
    pub(crate) outs: Vec<Pos2>,
    /// Each slot in's box, if it shows one.
    pub(crate) boxes: Vec<Option<Rect>>,
    /// Where its sign goes.
    pub(crate) sign: Pos2,
}

impl Laid {
    /// A slot's middle, at the node's edge.
    pub(crate) fn end(&self, end: End) -> Option<Pos2> {
        match end.side {
            Side::In => self.ins.get(end.slot).copied(),
            Side::Out => self.outs.get(end.slot).copied(),
        }
    }
}

/// How wide words are in a graph at 1:1.
fn width(ctx: &Context, words: &str, font: egui::FontId) -> f32 {
    if words.is_empty() {
        return 0.0;
    }
    words
        .split('\n')
        .map(|line| {
            ctx.fonts_mut(|f| {
                f.layout_no_wrap(line.to_string(), font.clone(), Color32::WHITE)
                    .size()
                    .x
            })
        })
        .fold(0.0, f32::max)
}

/// How wide a box is for what it holds.
fn box_width(ctx: &Context, held: &Held, sign: bool) -> f32 {
    match held {
        Held::Number(_) => 56.0,
        Held::Words(_) => 112.0,
        Held::Choice(shown, _) if sign => width(ctx, shown, text::row()) + 30.0,
        Held::Choice(shown, hint) => {
            let words = if shown.is_empty() {
                hint
            } else {
                shown.as_str()
            };
            (width(ctx, words, text::row()) + 32.0).clamp(80.0, 168.0)
        }
        Held::Tick(_) => 16.0,
        Held::Colour(_) => 72.0,
        Held::Place(_) => 104.0,
    }
}

/// How high a node is: its head and its rows, whatever its words' width.
pub(crate) fn height(node: &Node) -> f32 {
    let rows = |slots: &[Slot]| -> f32 {
        let on_rows = slots.iter().filter(|s| !s.in_head);
        on_rows
            .filter(|s| !(s.beside && s.held.is_some() && !s.joined))
            .map(Slot::row_h)
            .sum()
    };
    let outs = if node.sign.is_empty() {
        rows(&node.outs)
    } else {
        0.0
    };
    let body = if node.side_by_side {
        rows(&node.ins).max(outs)
    } else {
        rows(&node.ins) + outs
    } + node.lines.len() as f32 * LINE_H;
    if body > 0.0 {
        HEAD_H + body + 2.0 * PAD
    } else {
        HEAD_H
    }
}

/// Lays `node` out.
pub(crate) fn lay(ctx: &Context, node: &Node) -> Laid {
    let shown = |slot: &Slot| slot.held.is_some() && !slot.joined;
    // The head: an arrow or a ring at either end, its mark and its name.
    let arrow = |slots: &[Slot]| slots.iter().any(|s| s.in_head);
    let mut head = 12.0 + width(ctx, &node.title, text::tab_active());
    if arrow(&node.ins) {
        head += ARROW.x;
    }
    if node.icon.is_some() {
        head += 21.0;
    }
    if node.dot.is_some() {
        head += 15.0;
    }
    if !node.quiet.is_empty() {
        head += 10.0 + width(ctx, &node.quiet, text::small());
    }
    head += if arrow(&node.outs) {
        10.0 + ARROW.x
    } else {
        12.0
    };
    // What goes in: labels in a column, their boxes in another.
    let labels = node
        .ins
        .iter()
        .filter(|s| !s.in_head && shown(s) && !s.beside)
        .map(|s| width(ctx, &s.label, text::row()))
        .fold(0.0, f32::max);
    let gap = if labels > 0.0 { 8.0 } else { 0.0 };
    let mut ins_w: f32 = 0.0;
    let mut before = 0.0;
    for slot in node.ins.iter().filter(|s| !s.in_head) {
        let Some(held) = slot.held.as_ref().filter(|_| shown(slot)) else {
            let own = EDGE + before + width(ctx, &slot.label, text::row()) + 12.0;
            ins_w = ins_w.max(own);
            before = 0.0;
            continue;
        };
        if slot.beside {
            before = box_width(ctx, held, true) + 6.0;
            continue;
        }
        let from = if before > 0.0 { before } else { labels + gap };
        ins_w = ins_w.max(EDGE + from + box_width(ctx, held, false) + 12.0);
        before = 0.0;
    }
    let outs_w = node
        .outs
        .iter()
        .filter(|s| !s.in_head)
        .map(|s| width(ctx, &s.label, text::row()) + 34.0)
        .fold(0.0, f32::max);
    let lines_w = node
        .lines
        .iter()
        .map(|l| width(ctx, l, text::row()) + 24.0)
        .fold(0.0, f32::max);
    let sign_w = width(ctx, &node.sign, draw::sign_font(1.0));
    let body = if !node.sign.is_empty() {
        ins_w.max(EDGE) + sign_w + 34.0
    } else if node.side_by_side {
        ins_w + outs_w
    } else {
        ins_w.max(outs_w)
    };
    let wide = head.max(body).max(lines_w).max(NODE_W);
    let wide = (wide / GRID).ceil() * GRID;
    let ins_right = if node.side_by_side || !node.sign.is_empty() {
        node.at.x + ins_w
    } else {
        node.at.x + wide
    };

    // Down the rows.
    let top = node.at.y + HEAD_H + PAD;
    let after_lines = if node.lines.is_empty() {
        top
    } else {
        top + node.lines.len() as f32 * LINE_H
    };
    let head_y = node.at.y + HEAD_H / 2.0;
    let (left, right) = (node.at.x, node.at.x + wide);
    let mut y = after_lines;
    let mut ins = Vec::with_capacity(node.ins.len());
    let mut boxes = Vec::with_capacity(node.ins.len());
    let mut x = 0.0;
    for slot in &node.ins {
        if slot.in_head {
            ins.push(pos2(left, head_y));
            boxes.push(None);
            continue;
        }
        let middle = y + ROW_H / 2.0;
        ins.push(pos2(left, middle));
        let from = if x > 0.0 { x } else { labels + gap };
        let place = |from: f32, to: f32| {
            Rect::from_min_max(
                pos2(left + EDGE + from, middle - BOX_H / 2.0),
                pos2(to, middle + BOX_H / 2.0),
            )
        };
        if slot.beside && shown(slot) {
            let w = slot.held.as_ref().map_or(0.0, |h| box_width(ctx, h, true));
            boxes.push(Some(place(0.0, left + EDGE + w)));
            x = w + 6.0;
            continue;
        }
        boxes.push(shown(slot).then(|| {
            let to = match slot.held {
                Some(Held::Tick(_)) => left + EDGE + from + 16.0,
                _ => ins_right - 12.0,
            };
            place(from, to)
        }));
        x = 0.0;
        y += slot.row_h();
    }
    let ins_end = y;
    let mut y = if node.side_by_side {
        after_lines
    } else {
        ins_end
    };
    let sign = pos2(
        ins_right + sign_w / 2.0 + 8.0,
        (after_lines + ins_end) / 2.0,
    );
    let mut outs = Vec::with_capacity(node.outs.len());
    for slot in &node.outs {
        if slot.in_head {
            outs.push(pos2(right, head_y));
        } else if node.sign.is_empty() {
            outs.push(pos2(right, y + ROW_H / 2.0));
            y += slot.row_h();
        } else {
            outs.push(pos2(right, sign.y));
        }
    }
    Laid {
        rect: Rect::from_min_size(node.at, vec2(wide, height(node))),
        ins,
        outs,
        boxes,
        sign,
    }
}

/// The slot under a graph point, within `reach`: the nearest.
pub(crate) fn slot_at(nodes: &[Node], laid: &[Laid], at: Pos2, reach: f32) -> Option<End> {
    let mut best: Option<(f32, End)> = None;
    for (n, (node, laid)) in nodes.iter().zip(laid).enumerate() {
        if !laid.rect.expand(reach).contains(at) {
            continue;
        }
        let sides = [
            (Side::In, &node.ins, &laid.ins),
            (Side::Out, &node.outs, &laid.outs),
        ];
        for (side, slots, places) in sides {
            for (slot, (s, place)) in slots.iter().zip(places).enumerate() {
                if s.look == Look::Bare {
                    continue;
                }
                // An arrow is inside its node; a ring is on its edge.
                let middle = match (s.look, side) {
                    (Look::Arrow, Side::In) => *place + vec2(ARROW.x / 2.0, 0.0),
                    (Look::Arrow, Side::Out) => *place - vec2(ARROW.x / 2.0, 0.0),
                    _ => *place,
                };
                let far = middle.distance(at);
                if far <= reach && best.is_none_or(|(b, _)| far < b) {
                    best = Some((
                        far,
                        End {
                            node: n,
                            side,
                            slot,
                        },
                    ));
                }
            }
        }
    }
    best.map(|(_, end)| end)
}

/// Where a node's small + is: on its foot, at the left.
pub(crate) fn plus_at(laid: &Laid) -> Pos2 {
    laid.rect.left_bottom() + vec2(18.0, 0.0)
}

/// The node under a graph point, the top one (last given) first.
pub(crate) fn node_at(laid: &[Laid], at: Pos2) -> Option<usize> {
    laid.iter().rposition(|l| l.rect.contains(at))
}

/// The slot in whose box is under a graph point.
fn box_at(laid: &[Laid], at: Pos2) -> Option<End> {
    let node = node_at(laid, at)?;
    let slot = laid[node]
        .boxes
        .iter()
        .position(|b| b.is_some_and(|b| b.contains(at)))?;
    Some(End::into(node, slot))
}

/// The line under a graph point, and which bend of it a new one there goes
/// before.
fn wire_at(paths: &[draw::Path], at: Pos2, reach: f32) -> Option<(usize, usize)> {
    paths
        .iter()
        .enumerate()
        .rev()
        .find_map(|(w, path)| path.near(at, reach).map(|bend| (w, bend)))
}

/// The bend under a graph point: its line, and which.
fn bend_at(wires: &[Wire], at: Pos2, reach: f32) -> Option<(usize, usize)> {
    wires.iter().enumerate().rev().find_map(|(w, wire)| {
        wire.bends
            .iter()
            .position(|b| b.distance(at) <= reach)
            .map(|b| (w, b))
    })
}

/// How high a note's title bar is, and how big the corner that sizes it.
pub(crate) const FRAME_HEAD: f32 = 28.0;
const FRAME_CORNER: f32 = 14.0;

/// The line's step from one graph move to the next, on the grid: `gone` is
/// how far the pointer went, `given` how far the thing at `start` was moved.
fn step(start: Pos2, gone: Vec2, given: Vec2) -> Vec2 {
    let origin = start - given;
    let to = origin + gone;
    let snapped = pos2((to.x / GRID).round() * GRID, (to.y / GRID).round() * GRID);
    snapped - origin - given
}

/// Draws the graph over `area` and says what was done this frame, with its
/// response for a node's menu to hang on. `view` and `dragging` are the
/// page's, kept between frames.
pub(crate) fn graph(
    ui: &mut Ui,
    area: Rect,
    graph: &Graph<'_>,
    view: &mut GraphView,
    dragging: &mut Dragging,
) -> (Done, Response) {
    let mut done = Done::default();
    let response = ui.interact(area, ui.id().with("graph"), Sense::click_and_drag());
    let laid = dragging.lay_out(ui.ctx(), graph.nodes);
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
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        if scroll != 0.0 || pinch != 1.0 {
            view.zoom_at(area, at, view.zoom * (1.0 + scroll * 0.0015) * pinch);
        }
    }
    let reach = 11.0 / view.zoom.clamp(0.4, 1.5);
    let near = 6.0 / view.zoom.max(0.1);
    let paths = draw::paths(graph, &laid, view);
    let add = ui.input(|i| i.modifiers.shift || i.modifiers.command);
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        let at = view.in_graph(area, at);
        dragging.searching = None;
        dragging.editing = None;
        take_hold(graph, &laid, at, (reach, near), add, dragging, &mut done);
    }
    if response.dragged_by(egui::PointerButton::Primary) {
        let delta = response.drag_delta() / view.zoom;
        let at = pointer.map(|at| view.in_graph(area, at));
        if let (Some((_, to)), Some(at)) = (&mut dragging.wire, at) {
            *to = at;
        } else if let Some((n, gone, given)) = &mut dragging.node {
            *gone += delta;
            let by = graph
                .nodes
                .get(*n)
                .map_or(Vec2::ZERO, |node| step(node.at, *gone, *given));
            *given += by;
            if by != Vec2::ZERO {
                done.moved = Some((*n, by));
            }
        } else if let (Some((w, b)), Some(at)) = (dragging.bend, at) {
            done.bend = Some((w, b, Bend::Move(at)));
        } else if let Some((f, gone, given)) = &mut dragging.frame {
            *gone += delta;
            let by = graph
                .frames
                .get(*f)
                .map_or(Vec2::ZERO, |frame| step(frame.rect.min, *gone, *given));
            *given += by;
            if by != Vec2::ZERO {
                done.frame = Some((*f, FrameAct::Move(by)));
            }
        } else if let (Some(f), Some(at)) = (dragging.sizing, at) {
            done.frame = Some((f, FrameAct::Size(at)));
        }
    }
    if response.drag_stopped() {
        dragging.node = None;
        dragging.bend = None;
        dragging.frame = None;
        dragging.sizing = None;
        if let Some((end, at)) = dragging.wire.take() {
            let_go(graph, &laid, end, at, reach, dragging, &mut done);
        }
        if let (Some(from), Some(at)) = (dragging.boxing.take(), pointer) {
            let held = Rect::from_two_pos(from, view.in_graph(area, at));
            let inside = |(n, l): (usize, &Laid)| held.intersects(l.rect).then_some(n);
            let mut boxed: Vec<usize> = laid.iter().enumerate().filter_map(inside).collect();
            if add {
                let more = graph.picked.iter().chain(graph.also).copied();
                boxed.extend(more.collect::<Vec<_>>());
                boxed.sort_unstable();
                boxed.dedup();
            }
            done.boxed = Some(boxed);
        }
    }
    let clicked_at = response
        .interact_pointer_pos()
        .map(|at| view.in_graph(area, at));
    if response.double_clicked_by(egui::PointerButton::Primary)
        && let Some(at) = clicked_at.filter(|at| box_at(&laid, *at).is_none())
    {
        // Two quick clicks on boxes are only clicks.
        if let Some(n) = node_at(&laid, at) {
            done.edit = Some(n);
        } else if let Some((w, b)) = wire_at(&paths, at, near) {
            done.bend = Some((w, b, Bend::Add(at)));
        } else if let Some(f) = frame_head_at(graph.frames, at) {
            dragging.editing = Some(super::graph_menu::Editing::name(f, &graph.frames[f].title));
        }
    } else if response.clicked_by(egui::PointerButton::Primary)
        && let Some(at) = clicked_at
    {
        dragging.editing = None;
        let plus = graph.picked.filter(|&n| {
            graph.nodes.get(n).is_some_and(|node| !node.plus.is_empty())
                && plus_at(&laid[n]).distance(at) <= near.max(10.0)
        });
        if plus.is_some() {
            done.plus = plus;
        } else if let Some(end) = box_at(&laid, at).filter(|_| !add) {
            done.picked = (graph.picked != Some(end.node)).then_some(Some(end.node));
            super::graph_menu::open_box(graph, end, dragging, &mut done);
        } else if let Some(n) = node_at(&laid, at) {
            if add {
                done.toggled = Some(n);
            } else {
                done.picked = Some(Some(n));
            }
        } else if let Some(f) = frame_head_at(graph.frames, at) {
            done.frame = Some((f, FrameAct::Pick));
        } else if !add {
            done.picked = Some(None);
        }
    }
    if response.secondary_clicked()
        && let Some(at) = clicked_at
    {
        dragging.editing = None;
        dragging.menu = None;
        dragging.frame_menu = None;
        if let Some(n) = node_at(&laid, at) {
            if !graph.is_picked(n) {
                done.picked = Some(Some(n));
            }
            done.menu = Some(n);
        } else if let Some((w, b)) = bend_at(graph.wires, at, reach) {
            done.bend = Some((w, b, Bend::Remove));
        } else if let Some(f) = frame_head_at(graph.frames, at) {
            done.frame = Some((f, FrameAct::Menu));
        } else {
            dragging.searching = Some(super::graph_menu::Searching::new(None, at));
        }
    }
    if (response.hovered() || response.has_focus()) && !ui.ctx().text_edit_focused() {
        let (fit, delete) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::F) && !i.modifiers.any(),
                i.key_pressed(egui::Key::Delete),
            )
        });
        if fit {
            view.fit(area, &all_boxes(&laid, graph.frames));
        }
        done.delete = delete;
    }

    let pointed = pointer
        .filter(|_| response.hovered() && dragging.searching.is_none())
        .map(|at| view.in_graph(area, at));
    draw::everything(
        ui,
        area,
        graph,
        &laid,
        &paths,
        view,
        &draw::Hand {
            dragging,
            pointed,
            slot: pointed.and_then(|at| slot_at(graph.nodes, &laid, at, reach)),
            wire: pointed.and_then(|at| wire_at(&paths, at, near.max(reach))),
            boxing: dragging.boxing.zip(pointer),
        },
    );
    super::graph_menu::boxes(ui, area, graph, &laid, view, dragging, &mut done);
    #[cfg(test)]
    for (node, laid) in graph.nodes.iter().zip(&laid) {
        super::graph_draw::note_places(ui, area, view, node, laid);
    }
    (done, response)
}

/// Every node's and note's box, to look at all of them.
pub(crate) fn all_boxes(laid: &[Laid], frames: &[Frame]) -> Vec<Rect> {
    laid.iter()
        .map(|l| l.rect)
        .chain(frames.iter().map(|f| f.rect))
        .collect()
}

/// The note whose title bar is under a graph point: the smallest.
fn frame_head_at(frames: &[Frame], at: Pos2) -> Option<usize> {
    let head = |f: &Frame| Rect::from_min_size(f.rect.min, vec2(f.rect.width(), FRAME_HEAD));
    frames
        .iter()
        .enumerate()
        .filter(|(_, f)| head(f).contains(at))
        .min_by(|a, b| a.1.rect.area().total_cmp(&b.1.rect.area()))
        .map(|(n, _)| n)
}

/// What a drag starting at `at` takes hold of.
fn take_hold(
    graph: &Graph<'_>,
    laid: &[Laid],
    at: Pos2,
    (reach, near): (f32, f32),
    add: bool,
    dragging: &mut Dragging,
    done: &mut Done,
) {
    if let Some(end) = slot_at(graph.nodes, laid, at, reach) {
        let held = graph.wires.iter().position(|w| match end.side {
            Side::Out => w.from == end && is_arrow(graph, end),
            Side::In => w.to == end && !is_arrow(graph, end),
        });
        // A line already there comes along: off what it went into, or off
        // the arrow it left.
        dragging.wire = Some(match held {
            Some(w) => {
                done.unjoined = Some(w);
                (graph.wires[w].from, at)
            }
            None => (end, at),
        });
    } else if let Some(n) = node_at(laid, at) {
        dragging.node = Some((n, Vec2::ZERO, Vec2::ZERO));
        if !graph.is_picked(n) {
            if add {
                done.toggled = Some(n);
            } else {
                done.picked = Some(Some(n));
            }
        }
    } else if let Some(bend) = bend_at(graph.wires, at, near * 2.0) {
        dragging.bend = Some(bend);
    } else if let Some(f) = graph.frames.iter().position(|f| {
        Rect::from_center_size(f.rect.max, Vec2::splat(FRAME_CORNER * 2.0)).contains(at)
    }) {
        dragging.sizing = Some(f);
        done.frame = Some((f, FrameAct::Pick));
    } else if let Some(f) = frame_head_at(graph.frames, at) {
        dragging.frame = Some((f, Vec2::ZERO, Vec2::ZERO));
        done.frame = Some((f, FrameAct::Pick));
    } else {
        dragging.boxing = Some(at);
    }
}

/// Whether a slot is an arrow.
fn is_arrow(graph: &Graph<'_>, end: End) -> bool {
    slot_of(graph.nodes, end).is_some_and(|s| s.look == Look::Arrow)
}

/// The slot an end is.
pub(crate) fn slot_of(nodes: &[Node], end: End) -> Option<&Slot> {
    let node = nodes.get(end.node)?;
    match end.side {
        Side::In => node.ins.get(end.slot),
        Side::Out => node.outs.get(end.slot),
    }
}

/// A line dragged from `end` let go at `at`: onto a slot, a node, or
/// nothing, where the menu opens.
fn let_go(
    graph: &Graph<'_>,
    laid: &[Laid],
    end: End,
    at: Pos2,
    reach: f32,
    dragging: &mut Dragging,
    done: &mut Done,
) {
    let on = slot_at(graph.nodes, laid, at, reach * 1.4)
        .filter(|on| on.side != end.side && on.node != end.node);
    if let Some(on) = on {
        let (from, to) = if end.side == Side::Out {
            (end, on)
        } else {
            (on, end)
        };
        // One that doesn't fit is joined all the same when it's the same
        // kind of slot: the page says what's wrong.
        if (graph.fits)(from, to) || is_arrow(graph, from) == is_arrow(graph, to) {
            done.joined = Some((from, to));
            return;
        }
    }
    match node_at(laid, at) {
        Some(n) if n != end.node => done.onto = Some((end, n)),
        Some(_) => {}
        None => dragging.searching = Some(super::graph_menu::Searching::new(Some(end), at)),
    }
}

/// A graph's colours that aren't the theme's own: the white lines, at rest
/// and while watched, and a mistake's outline.
pub(crate) mod ink {
    use super::Color32;

    pub(crate) const RUNS: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
    pub(crate) const RESTING: Color32 = Color32::from_rgb(0x5a, 0x5a, 0x5a);
    pub(crate) const STRIPE: Color32 = Color32::from_rgb(0x7c, 0x7c, 0x7c);
    pub(crate) const TROUBLE: Color32 = Color32::from_rgb(0xff, 0x5c, 0x5c);
    pub(crate) const PLAIN_EDGE: Color32 = Color32::from_rgb(0x3b, 0x3b, 0x3b);
    pub(crate) const GRID: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
    pub(crate) const GRID_STRONG: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
}

/// The background behind the graph.
pub(crate) const BACK: Color32 = colour::VIEWPORT;

#[cfg(test)]
#[path = "graph_tests.rs"]
mod tests;
