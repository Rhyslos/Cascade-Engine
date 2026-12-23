//! The Conversation page (Milestone 3.9b): a conversation file open on a
//! tab of its own, drawn on the shared graph editor (`ui/graph.rs`), as
//! Solis's design lays it out. Down the left, the project's conversations
//! (a click opens one) and its speakers (a click shows one in the right
//! column, where its name and portrait change). In the middle, a row of
//! tools (add a Line, Choice, Branch or End; Start here; Arrange; Fit) over
//! the graph, each node a box with a labelled dot for each way out. On the
//! right, the picked node's settings: its ID, its words and speaker, its
//! options or routes with their conditions, its effects and where each
//! leads. Every change is saved at once and is one undo step.

use super::Editor;
use super::doc_tabs::Front;
use super::steps::Steps;
use crate::ui::graph::{self, Dragging, GraphView};
use crate::ui::graph_menu::{self, Offer};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, node, size};
use crate::ui::{fields, frame, widgets};
use eframe::egui::{self, Color32, Pos2, Rect, Ui, pos2, vec2};
use game::conversations::{
    self as talk, Choosing, Conversation, Kind, Node, Route, Speaker, usable_id,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// About how wide a new node is, and how wide Arrange's columns are.
const NEW_W: f32 = 192.0;
const COLUMN_W: f32 = 240.0;

/// The space between nodes Arrange leaves, across and down.
const ARRANGE_GAP: (f32, f32) = (90.0, 36.0);

/// A conversation open on its page.
#[derive(Debug)]
pub(super) struct OpenConversation {
    /// Whether it has changes not saved yet (Ctrl + S saves them).
    pub(super) unsaved: bool,
    /// Its path in the project.
    pub(super) path: String,
    /// Its name: game code's `Conversation.<name>`.
    pub(super) name: String,
    pub(super) conversation: Conversation,
    /// The node picked, by its place in the list.
    pub(super) picked: Option<usize>,
    /// More nodes picked with it, by a box dragged round them: moved and
    /// taken away together.
    pub(super) also: Vec<usize>,
    /// Whether the picked node's card takes the keyboard next, at what it
    /// says (a double-click on it).
    edit_next: bool,
    /// The speaker picked on the left, shown in place of a node.
    pub(super) speaker: Option<usize>,
    pub(super) view: GraphView,
    pub(super) dragging: Dragging,
    pub(super) steps: Steps<Conversation>,
    /// A speaker's name being typed.
    speaker_typed: Option<String>,
    /// A node's ID being typed, and why it can't be that.
    typed: Option<(String, Option<String>)>,
    /// Whether the view has been fitted to the nodes yet.
    fitted: bool,
    /// A conversation or speaker renamed in the list: which, what's typed
    /// so far, and whether it started this frame.
    renaming: Option<(Renaming, String, bool)>,
}

/// What's renamed in place in the conversation page's list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Renaming {
    /// A conversation's file, by its place.
    File(String),
    /// A speaker, by its place in the project's list.
    Speaker(usize),
}

impl OpenConversation {
    pub(super) fn new(path: &str, name: &str, conversation: Conversation) -> Self {
        Self {
            unsaved: false,
            path: path.to_string(),
            name: name.to_string(),
            conversation,
            picked: None,
            also: Vec::new(),
            edit_next: false,
            speaker: None,
            view: GraphView::default(),
            dragging: Dragging::default(),
            steps: Steps::default(),
            typed: None,
            speaker_typed: None,
            fitted: false,
            renaming: None,
        }
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }

    /// Undoes (`back`) or redoes the last change; whether there was one.
    pub(super) fn step(&mut self, back: bool) -> bool {
        let done = self.steps.step(back, &mut self.conversation);
        if self
            .picked
            .is_some_and(|p| p >= self.conversation.nodes.len())
        {
            self.picked = None;
        }
        self.typed = None;
        done
    }
}

/// The four kinds of node, as the tools add them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NodeKind {
    Line,
    Choice,
    Branch,
    End,
}

impl NodeKind {
    pub(super) const ALL: [Self; 4] = [Self::Line, Self::Choice, Self::Branch, Self::End];

    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Line => "Line",
            Self::Choice => "Choice",
            Self::Branch => "Branch",
            Self::End => "End",
        }
    }

    fn of(kind: &Kind) -> Self {
        match kind {
            Kind::Line { .. } => Self::Line,
            Kind::Choice { .. } => Self::Choice,
            Kind::Branch { .. } => Self::Branch,
            Kind::End => Self::End,
        }
    }

    /// Its head's colour in the graph.
    fn tint(self) -> Color32 {
        match self {
            Self::Line => node::SEEN,
            Self::Choice | Self::Branch => node::CHOOSES,
            Self::End => node::STARTS,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Line => Icon::Talk,
            Self::Choice => Icon::Pointer,
            Self::Branch => Icon::Fork,
            Self::End => Icon::Stop,
        }
    }

    fn empty(self) -> Kind {
        match self {
            Self::Line => Kind::Line {
                speaker: String::new(),
                text: String::new(),
                next: String::new(),
            },
            Self::Choice => Kind::Choice {
                options: vec![Choosing {
                    text: String::new(),
                    condition: String::new(),
                    locked: false,
                    effects: Vec::new(),
                    to: String::new(),
                }],
            },
            Self::Branch => Kind::Branch {
                routes: vec![Route {
                    condition: String::new(),
                    to: String::new(),
                }],
                otherwise: String::new(),
            },
            Self::End => Kind::End,
        }
    }
}

/// A new conversation's text: one line, with nobody saying it yet.
pub(super) fn starter() -> Conversation {
    Conversation {
        start: "hello".to_string(),
        holds_game: true,
        nodes: vec![Node {
            id: "hello".to_string(),
            x: 0.0,
            y: 0.0,
            effects: Vec::new(),
            kind: Kind::Line {
                speaker: String::new(),
                text: "Hello!".to_string(),
                next: String::new(),
            },
        }],
    }
}

/// Every node's place, by its ID: built once where many links are
/// followed, so a big conversation isn't searched for each.
fn places_of(conversation: &Conversation) -> std::collections::HashMap<String, usize> {
    conversation
        .nodes
        .iter()
        .enumerate()
        .map(|(n, node)| (node.id.clone(), n))
        .collect()
}

/// The node `id` leads to, by its place, if it's there.
fn place(conversation: &Conversation, id: &str) -> Option<usize> {
    conversation.nodes.iter().position(|n| n.id == id)
}

/// Each node's ways out, as the IDs they lead to (empty for none), in
/// the order the graph shows their dots.
pub(super) fn ways_out(node: &Node) -> Vec<&str> {
    match &node.kind {
        Kind::Line { next, .. } => vec![next.as_str()],
        Kind::Choice { options } => options.iter().map(|o| o.to.as_str()).collect(),
        Kind::Branch { routes, otherwise } => routes
            .iter()
            .map(|r| r.to.as_str())
            .chain(std::iter::once(otherwise.as_str()))
            .collect(),
        Kind::End => Vec::new(),
    }
}

/// Sets node `node`'s way out `out` to lead to `to` (empty: nowhere).
pub(super) fn lead(conversation: &mut Conversation, node: usize, out: usize, to: &str) {
    let Some(node) = conversation.nodes.get_mut(node) else {
        return;
    };
    match &mut node.kind {
        Kind::Line { next, .. } if out == 0 => *next = to.to_string(),
        Kind::Choice { options } => {
            if let Some(o) = options.get_mut(out) {
                o.to = to.to_string();
            }
        }
        Kind::Branch { routes, otherwise } => {
            if let Some(r) = routes.get_mut(out) {
                r.to = to.to_string();
            } else if out == routes.len() {
                *otherwise = to.to_string();
            }
        }
        _ => {}
    }
}

/// What's wrong in a conversation, each by the node it's on (none for the
/// whole), in plain words.
pub(crate) fn problems(
    conversation: &Conversation,
    speakers: &[String],
) -> Vec<(Option<usize>, String)> {
    let places = places_of(conversation);
    let mut found = Vec::new();
    if places.get(conversation.start.as_str()).copied().is_none() {
        found.push((
            None,
            format!(
                "It starts at {}, a node it doesn't have. Pick a node and choose Start here.",
                if conversation.start.is_empty() {
                    "nothing"
                } else {
                    &conversation.start
                }
            ),
        ));
    }
    let reached = reached(conversation);
    for (at, node) in conversation.nodes.iter().enumerate() {
        let id = &node.id;
        for to in ways_out(node) {
            if !to.is_empty() && places.get(to).copied().is_none() {
                found.push((
                    Some(at),
                    format!("{id} leads to {to}, a node that isn't there."),
                ));
            }
        }
        match &node.kind {
            Kind::Line { speaker, text, .. } => {
                if text.trim().is_empty() {
                    found.push((Some(at), format!("{id} has no words yet.")));
                }
                if !speaker.is_empty() && !speakers.iter().any(|s| s == speaker) {
                    found.push((
                        Some(at),
                        format!("{id} is said by {speaker}, who isn't one of the speakers. Add them on the left, or pick another."),
                    ));
                }
            }
            Kind::Choice { options } => {
                if options.is_empty() {
                    found.push((Some(at), format!("{id} has no options to choose.")));
                }
                for (o, option) in options.iter().enumerate() {
                    if option.text.trim().is_empty() {
                        found.push((
                            Some(at),
                            format!("{id}'s option {} has no words yet.", o + 1),
                        ));
                    }
                }
            }
            Kind::Branch { routes, .. } => {
                // A route with no condition is always taken: only worth
                // saying when something after it can never be reached.
                if let Some(r) = routes
                    .iter()
                    .position(|route| route.condition.trim().is_empty())
                    .filter(|r| r + 1 < routes.len())
                {
                    found.push((
                        Some(at),
                        format!(
                            "{id}'s route {} has no condition, so it's always taken and the routes after it never are: give it a condition.",
                            r + 1
                        ),
                    ));
                }
            }
            Kind::End => {}
        }
        if !reached.contains(&at) {
            found.push((
                Some(at),
                format!("Nothing leads to {id}, so it's never reached."),
            ));
        }
    }
    found
}

/// The nodes reached from the start, by place.
fn reached(conversation: &Conversation) -> BTreeSet<usize> {
    let places = places_of(conversation);
    let mut seen = BTreeSet::new();
    let mut queue: VecDeque<usize> = places
        .get(conversation.start.as_str())
        .copied()
        .into_iter()
        .collect();
    while let Some(at) = queue.pop_front() {
        if !seen.insert(at) {
            continue;
        }
        for to in ways_out(&conversation.nodes[at]) {
            if let Some(next) = places.get(to).copied() {
                queue.push_back(next);
            }
        }
    }
    seen
}

/// The graph's nodes for `conversation`, in the same order.
pub(crate) fn graph_nodes(conversation: &Conversation, speakers: &[String]) -> Vec<graph::Node> {
    let places = places_of(conversation);
    let mut troubled: BTreeMap<usize, String> = BTreeMap::new();
    for (at, words) in problems(conversation, speakers) {
        if let Some(at) = at {
            troubled.entry(at).or_insert(words);
        }
    }
    conversation
        .nodes
        .iter()
        .enumerate()
        .map(|(at, node)| {
            let kind = NodeKind::of(&node.kind);
            let there = |id: &str| places.contains_key(id);
            let (lines, outs) = match &node.kind {
                Kind::Line {
                    speaker,
                    text,
                    next,
                } => {
                    let said = if text.trim().is_empty() {
                        "(no words yet)"
                    } else {
                        text.as_str()
                    };
                    let mut lines = Vec::new();
                    if !speaker.is_empty() {
                        lines.push(format!("{speaker}:"));
                    }
                    lines.extend(graph::wrap(said, graph::BODY_LETTERS));
                    (lines, vec![graph::Slot::arrow(there(next))])
                }
                Kind::Choice { options } => (
                    vec!["The player chooses:".to_string()],
                    options
                        .iter()
                        .enumerate()
                        .map(|(o, option)| {
                            let mut label = graph::wrap(
                                &format!("{}. {}", o + 1, option.text.trim()),
                                graph::LABEL_LETTERS,
                            );
                            if !option.condition.trim().is_empty() {
                                let when = if option.locked {
                                    "locked unless"
                                } else {
                                    "only if"
                                };
                                label.extend(graph::wrap(
                                    &format!("({when} {})", option.condition.trim()),
                                    graph::LABEL_LETTERS,
                                ));
                            }
                            graph::Slot::way(&label.join("\n"), there(&option.to))
                        })
                        .collect(),
                ),
                Kind::Branch { routes, otherwise } => (
                    vec!["Goes the first way met:".to_string()],
                    routes
                        .iter()
                        .map(|r| {
                            let label = if r.condition.trim().is_empty() {
                                "(no condition)".to_string()
                            } else {
                                graph::wrap(r.condition.trim(), graph::LABEL_LETTERS).join("\n")
                            };
                            graph::Slot::way(&label, there(&r.to))
                        })
                        .chain(std::iter::once(graph::Slot::way(
                            "Otherwise",
                            there(otherwise),
                        )))
                        .collect(),
                ),
                Kind::End => (vec!["The conversation ends.".to_string()], Vec::new()),
            };
            let mut lines = lines;
            // Its effects, each line of code as written.
            for effect in node.effects.iter().filter(|e| !e.trim().is_empty()) {
                lines.extend(graph::wrap(
                    &format!("Does: {}", effect.trim()),
                    graph::BODY_LETTERS,
                ));
            }
            graph::Node {
                quiet: if node.id == conversation.start {
                    "starts here".to_string()
                } else {
                    String::new()
                },
                icon: Some(kind.icon()),
                lines,
                ins: vec![graph::Slot::arrow(true)],
                outs,
                trouble: troubled.remove(&at),
                ..graph::Node::new(pos2(node.x, node.y), &node.id, kind.tint())
            }
        })
        .collect()
}

/// The graph's lines for `conversation`: from each way out that leads
/// somewhere.
pub(crate) fn graph_wires(conversation: &Conversation) -> Vec<graph::Wire> {
    let places = places_of(conversation);
    let mut wires = Vec::new();
    for (at, node) in conversation.nodes.iter().enumerate() {
        for (out, to) in ways_out(node).into_iter().enumerate() {
            if let Some(to) = places.get(to) {
                wires.push(graph::Wire {
                    from: graph::End::out(at, out),
                    to: graph::End::into(*to, 0),
                    bends: Vec::new(),
                    flow: graph::Flow::Still,
                });
            }
        }
    }
    wires
}

/// Adds a node of `kind` at graph point `at`, named after its kind; its
/// place. The first node is where the conversation starts.
pub(super) fn add_node(conversation: &mut Conversation, kind: NodeKind, at: Pos2) -> usize {
    let id = conversation.free_id(&kind.word().to_lowercase());
    conversation.nodes.push(Node {
        id: id.clone(),
        x: at.x.round(),
        y: at.y.round(),
        effects: Vec::new(),
        kind: kind.empty(),
    });
    if conversation.nodes.len() == 1 || place(conversation, &conversation.start).is_none() {
        conversation.start = id;
    }
    conversation.nodes.len() - 1
}

/// What a node's right-click menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeAct {
    Edit,
    StartHere,
    Duplicate,
    Delete,
}

/// A copy of node `at` under a free ID, a little down and to the right,
/// its ways out leading where its own do; the copy's place.
pub(super) fn duplicate_node(conversation: &mut Conversation, at: usize) -> Option<usize> {
    let mut copy = conversation.nodes.get(at)?.clone();
    let base = copy
        .id
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .to_string();
    copy.id = conversation.free_id(if base.is_empty() { "node" } else { &base });
    copy.x += 24.0;
    copy.y += 24.0;
    conversation.nodes.push(copy);
    Some(conversation.nodes.len() - 1)
}

/// `at`, or a step down and to the right of it, again and again, until
/// no node starts there: new nodes added in the same place never stack.
pub(super) fn free_spot(conversation: &Conversation, at: Pos2) -> Pos2 {
    // A node's room: its width, and a line node's height with a gap; a
    // spot whose room meets another node's is taken, and the next is
    // tried below it.
    let room = vec2(NEW_W, graph::HEAD_H + 3.0 * graph::LINE_H);
    let gap = 16.0;
    let mut spot = at;
    for _ in 0..conversation.nodes.len() + 1 {
        let taken = conversation
            .nodes
            .iter()
            .any(|n| (n.x - spot.x).abs() < room.x + gap && (n.y - spot.y).abs() < room.y + gap);
        if !taken {
            break;
        }
        spot.y += room.y + gap;
    }
    spot
}

/// Takes node `at` away, and every way that led to it.
pub(super) fn remove_node(conversation: &mut Conversation, at: usize) {
    if at >= conversation.nodes.len() {
        return;
    }
    let id = conversation.nodes.remove(at).id;
    for n in 0..conversation.nodes.len() {
        let outs = ways_out(&conversation.nodes[n]).len();
        for o in 0..outs {
            if ways_out(&conversation.nodes[n])[o] == id {
                lead(conversation, n, o, "");
            }
        }
    }
    if conversation.start == id {
        conversation.start = conversation
            .nodes
            .first()
            .map(|n| n.id.clone())
            .unwrap_or_default();
    }
}

/// Renames node `at` to `id`, and every way that led to it, and the start.
pub(super) fn rename_node(conversation: &mut Conversation, at: usize, id: &str) {
    let Some(was) = conversation.nodes.get(at).map(|n| n.id.clone()) else {
        return;
    };
    for n in 0..conversation.nodes.len() {
        let outs = ways_out(&conversation.nodes[n]).len();
        for o in 0..outs {
            if ways_out(&conversation.nodes[n])[o] == was {
                lead(conversation, n, o, id);
            }
        }
    }
    if conversation.start == was {
        conversation.start = id.to_string();
    }
    conversation.nodes[at].id = id.to_string();
}

/// Why `typed` can't be node `at`'s ID, if it can't.
pub(super) fn id_trouble(conversation: &Conversation, at: usize, typed: &str) -> Option<String> {
    if !usable_id(typed) {
        Some("Use letters, digits and _, starting with a letter.".to_string())
    } else if conversation
        .nodes
        .iter()
        .enumerate()
        .any(|(n, node)| n != at && node.id == typed)
    {
        Some(format!("There's a node called {typed} already."))
    } else {
        None
    }
}

/// Lays the nodes out in columns by how far they are from the start, in
/// the order they're reached; those never reached go in a column after.
pub(super) fn arrange(conversation: &mut Conversation, speakers: &[String]) {
    let places = places_of(conversation);
    let shown = graph_nodes(conversation, speakers);
    let mut column: BTreeMap<usize, usize> = BTreeMap::new();
    let mut queue: VecDeque<(usize, usize)> = places
        .get(conversation.start.as_str())
        .copied()
        .map(|s| (s, 0))
        .into_iter()
        .collect();
    while let Some((at, depth)) = queue.pop_front() {
        if column.contains_key(&at) {
            continue;
        }
        column.insert(at, depth);
        for to in ways_out(&conversation.nodes[at]) {
            if let Some(next) = places.get(to).copied()
                && !column.contains_key(&next)
            {
                queue.push_back((next, depth + 1));
            }
        }
    }
    let last = column.values().max().map_or(0, |d| d + 1);
    let mut order: Vec<usize> = column.keys().copied().collect();
    order.sort_by_key(|at| column[at]);
    // Keep the order they were reached in within a column.
    let mut reached_order = Vec::new();
    let mut seen = BTreeSet::new();
    let mut queue: VecDeque<usize> = places
        .get(conversation.start.as_str())
        .copied()
        .into_iter()
        .collect();
    while let Some(at) = queue.pop_front() {
        if !seen.insert(at) {
            continue;
        }
        reached_order.push(at);
        for to in ways_out(&conversation.nodes[at]) {
            if let Some(next) = places.get(to).copied() {
                queue.push_back(next);
            }
        }
    }
    let mut heights: BTreeMap<usize, f32> = BTreeMap::new();
    let mut lay = |at: usize, depth: usize, conversation: &mut Conversation| {
        let y = heights.entry(depth).or_insert(0.0);
        conversation.nodes[at].x = depth as f32 * (COLUMN_W + ARRANGE_GAP.0);
        conversation.nodes[at].y = *y;
        let high = graph::height(&shown[at]) + ARRANGE_GAP.1;
        *y += (high / graph::GRID).ceil() * graph::GRID;
    };
    for at in reached_order {
        lay(at, column[&at], conversation);
    }
    for at in 0..conversation.nodes.len() {
        if !column.contains_key(&at) {
            lay(at, last, conversation);
        }
    }
}

/// What a wire let go on nothing can be joined to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Offered {
    /// A new node of this kind, made where the wire was let go.
    New(NodeKind),
    /// A node already there, by its place.
    Existing(usize),
}

/// What the menu offers: a new node of each kind, and for a line let go
/// from a way out every other node to lead to; back from a node's arrow,
/// the kinds with a way out, and the nodes with one that leads nowhere yet.
pub(super) fn offers(
    conversation: &Conversation,
    loose: Option<graph::End>,
) -> Vec<(Offered, Offer)> {
    let mut found = Vec::new();
    let backwards = loose.is_some_and(|end| end.side == graph::Side::In);
    for kind in NodeKind::ALL {
        if backwards && kind == NodeKind::End {
            continue;
        }
        found.push((
            Offered::New(kind),
            Offer {
                label: format!("New {}", kind.word().to_lowercase()),
                icon: Some(kind.icon()),
                tint: Some(kind.tint()),
                ..Offer::default()
            },
        ));
    }
    let Some(from) = loose else {
        return found;
    };
    for (n, node) in conversation.nodes.iter().enumerate() {
        if n == from.node || (backwards && !ways_out(node).contains(&"")) {
            continue;
        }
        let kind = NodeKind::of(&node.kind);
        found.push((
            Offered::Existing(n),
            Offer {
                label: node.id.clone(),
                detail: kind.word().to_string(),
                icon: Some(kind.icon()),
                tint: Some(kind.tint()),
                ..Offer::default()
            },
        ));
    }
    found
}

/// Who said the line node `n` is, or for a choice or branch the line that
/// leads into it: who a line made after it speaks as. `None` for
/// narration, or when there's no line to go by.
pub(super) fn speaker_before(conversation: &Conversation, n: usize) -> Option<String> {
    let node = conversation.nodes.get(n)?;
    let speaker = match &node.kind {
        Kind::Line { speaker, .. } => speaker,
        _ => conversation
            .nodes
            .iter()
            .find_map(|other| match &other.kind {
                Kind::Line { speaker, next, .. } if *next == node.id => Some(speaker),
                _ => None,
            })?,
    };
    (!speaker.is_empty()).then(|| speaker.clone())
}

/// Makes what was picked from the menu so: a new node at `at` (a graph
/// point), joined to the loose end if a line was let go; the node to pick.
pub(super) fn join_offered(
    conversation: &mut Conversation,
    loose: Option<graph::End>,
    at: Pos2,
    offered: Offered,
) -> Option<usize> {
    let head = vec2(0.0, graph::HEAD_H / 2.0);
    match (loose, offered) {
        (None, Offered::New(kind)) => {
            let spot = free_spot(conversation, at);
            Some(add_node(conversation, kind, spot))
        }
        (None, Offered::Existing(n)) => Some(n),
        (Some(end), Offered::New(kind)) if end.side == graph::Side::Out => {
            // Its arrow where the line was let go.
            let made = add_node(conversation, kind, at - head);
            // A new line goes on in the voice of the line it follows.
            if let Some(who) = speaker_before(conversation, end.node)
                && let Kind::Line { speaker, .. } = &mut conversation.nodes[made].kind
            {
                *speaker = who;
            }
            let id = conversation.nodes[made].id.clone();
            lead(conversation, end.node, end.slot, &id);
            Some(made)
        }
        (Some(end), Offered::New(kind)) => {
            // Its way out where the line was let go.
            let id = conversation.nodes.get(end.node)?.id.clone();
            let made = add_node(conversation, kind, at - head - vec2(NEW_W, 0.0));
            lead(conversation, made, 0, &id);
            Some(made)
        }
        (Some(end), Offered::Existing(n)) => {
            onto(conversation, end, n);
            Some(n)
        }
    }
}

/// Joins a line from `end` to node `n`: a way out leads to it, or its first
/// way out that leads nowhere yet leads to the node `end` is on.
fn onto(conversation: &mut Conversation, end: graph::End, n: usize) {
    let id = |c: &Conversation, n: usize| c.nodes.get(n).map(|n| n.id.clone());
    if end.side == graph::Side::Out {
        if let Some(to) = id(conversation, n) {
            lead(conversation, end.node, end.slot, &to);
        }
    } else if let Some(to) = id(conversation, end.node)
        && let Some(free) = conversation
            .nodes
            .get(n)
            .and_then(|node| ways_out(node).iter().position(|w| w.is_empty()))
    {
        lead(conversation, n, free, &to);
    }
}

/// Makes what was done to the lines in the graph so, `wires` being those it
/// was given; whether anything changed.
pub(super) fn apply(
    conversation: &mut Conversation,
    done: &graph::Done,
    wires: &[graph::Wire],
) -> bool {
    let before = conversation.clone();
    if let Some(wire) = done.unjoined.and_then(|w| wires.get(w)) {
        lead(conversation, wire.from.node, wire.from.slot, "");
    }
    if let Some((from, to)) = done.joined {
        onto(conversation, from, to.node);
    }
    if let Some((end, n)) = done.onto {
        onto(conversation, end, n);
    }
    *conversation != before
}

/// A list of lines of game code (effects), each in a box with a ×, and a
/// button to add one; whether it changed.
fn effects_rows(ui: &mut Ui, label: &str, effects: &mut Vec<String>, hint: &str) {
    let mut gone = None;
    for (e, effect) in effects.iter_mut().enumerate() {
        fields::row(ui, if e == 0 { label } else { "" }, |ui| {
            let width = ui.available_width() - size::FIELD_H - size::GAP;
            fields::text_box(ui, label, effect, hint, width);
            if fields::icon_button(ui, crate::ui::icons::Icon::Close, "Take this effect away")
                .clicked()
            {
                gone = Some(e);
            }
        });
    }
    if let Some(e) = gone {
        effects.remove(e);
    }
    if effects.len() < talk::MOST_EFFECTS && widgets::dashed_button(ui, "+ Effect").clicked() {
        effects.push(String::new());
    }
}

/// A dropdown of where a way out leads: nowhere (the end) or a node.
fn goes_to(ui: &mut Ui, name: &str, to: &mut String, ids: &[String]) {
    fields::row(ui, "Goes to", |ui| {
        let mut words = vec!["Nowhere (it ends)"];
        words.extend(ids.iter().map(String::as_str));
        let mut chosen = ids.iter().position(|i| i == to).map_or(0, |n| n + 1);
        if fields::dropdown(ui, name, &mut chosen, &words, f32::INFINITY) {
            *to = chosen
                .checked_sub(1)
                .map(|n| ids[n].clone())
                .unwrap_or_default();
        }
    });
}

/// A box for a condition: one line of game code that says yes or no.
fn condition_row(ui: &mut Ui, label: &str, condition: &mut String) {
    fields::row(ui, label, |ui| {
        fields::text_box(ui, label, condition, "always", f32::INFINITY);
    });
}

/// The picked node's card; whether it asked to be taken away.
fn node_card(ui: &mut Ui, page: &mut OpenConversation, at: usize, speakers: &[String]) -> bool {
    let ids: Vec<String> = page
        .conversation
        .nodes
        .iter()
        .map(|n| n.id.clone())
        .collect();
    let name = page.name.clone();
    let title = ids[at].clone();
    let kind = NodeKind::of(&page.conversation.nodes[at].kind);
    let mut remove = false;
    let mut renamed = None;
    let mut start_here = false;
    let is_start = page.conversation.start == title;
    let typed_now = page.typed.take();
    // A double-click on the node: its words take the keyboard (a line's),
    // or its ID.
    let mut edit_next = std::mem::take(&mut page.edit_next);
    let is_line = matches!(page.conversation.nodes[at].kind, Kind::Line { .. });
    fields::card_with_menu(
        ui,
        &format!("{} · {title}", kind.word()),
        |ui| {
            if widgets::menu_row(ui, "Start here", "").clicked() {
                start_here = true;
                ui.close();
            }
            if widgets::menu_row(ui, "Take the node away", "Delete").clicked() {
                remove = true;
                ui.close();
            }
        },
        |ui| {
            let (mut typed, mut why) = typed_now.unwrap_or_else(|| (title.clone(), None));
            let done = fields::row(ui, "ID", |ui| {
                let field = fields::text_box(ui, "Node's ID", &mut typed, "hello", f32::INFINITY);
                if !is_line && std::mem::take(&mut edit_next) {
                    fields::choose_all(ui, &field, &typed);
                }
                if field.changed() {
                    let wanted = typed.trim();
                    why = if wanted == title {
                        None
                    } else {
                        id_trouble(&page.conversation, at, wanted)
                    };
                }
                field.lost_focus()
            });
            if let Some(why) = &why {
                fields::tip_line_in(ui, why, colour::ERROR_TEXT);
            }
            if done {
                if why.is_none() && typed.trim() != title {
                    renamed = Some(typed.trim().to_string());
                }
            } else {
                page.typed = Some((typed, why));
            }
            if is_start {
                fields::tip_line(ui, "The conversation starts here.");
            }
            let node = &mut page.conversation.nodes[at];
            match &mut node.kind {
                Kind::Line {
                    speaker,
                    text,
                    next,
                } => {
                    fields::row(ui, "Speaker", |ui| {
                        let mut words = vec!["Nobody (narration)"];
                        words.extend(speakers.iter().map(String::as_str));
                        let mut chosen = speakers
                            .iter()
                            .position(|s| s == speaker)
                            .map_or(0, |n| n + 1);
                        if fields::dropdown(ui, "Speaker", &mut chosen, &words, f32::INFINITY) {
                            *speaker = chosen
                                .checked_sub(1)
                                .map(|n| speakers[n].clone())
                                .unwrap_or_default();
                        }
                    });
                    fields::group_heading(ui, "Words");
                    let words = fields::text_area(
                        ui,
                        "Line's words",
                        text,
                        "What they say. [wave], [b] and [pause 0.5] work here.",
                        3,
                    );
                    if std::mem::take(&mut edit_next) {
                        words.request_focus();
                    }
                    fields::tip_line(
                        ui,
                        &format!("Translated as {}", talk::text_key(&name, &title, None)),
                    );
                    goes_to(ui, "Goes to", next, &ids);
                }
                Kind::Choice { options } => {
                    fields::tip_line(ui, "The line before stays on screen while these show.");
                    let mut gone = None;
                    for (o, option) in options.iter_mut().enumerate() {
                        if fields::heading_with_remove(
                            ui,
                            &format!("Option {}", o + 1),
                            "Take this option away",
                        ) {
                            gone = Some(o);
                        }
                        fields::row(ui, "Words", |ui| {
                            fields::text_box(
                                ui,
                                "Option's words",
                                &mut option.text,
                                "Tell me about the roses.",
                                f32::INFINITY,
                            );
                        });
                        condition_row(ui, "Only if", &mut option.condition);
                        if !option.condition.trim().is_empty() {
                            fields::row(ui, "When not met", |ui| {
                                let mut locked = option.locked;
                                widgets::segmented(
                                    ui,
                                    &format!("When not met {o}"),
                                    &mut locked,
                                    &[(false, "Hidden"), (true, "Locked")],
                                );
                                option.locked = locked;
                            });
                        }
                        effects_rows(ui, "Effects", &mut option.effects, "Quest.gaveSeeds();");
                        goes_to(ui, "Option goes to", &mut option.to, &ids);
                    }
                    if let Some(o) = gone {
                        options.remove(o);
                    }
                    if options.len() < talk::MOST_WAYS
                        && widgets::dashed_button(ui, "+ Option").clicked()
                    {
                        options.push(Choosing {
                            text: String::new(),
                            condition: String::new(),
                            locked: false,
                            effects: Vec::new(),
                            to: String::new(),
                        });
                    }
                    fields::tip_line(ui, "Locked: shown, but can't be chosen. Hidden: left out.");
                }
                Kind::Branch { routes, otherwise } => {
                    fields::tip_line(ui, "Goes the first way whose condition is met.");
                    let mut gone = None;
                    for (r, route) in routes.iter_mut().enumerate() {
                        if fields::heading_with_remove(
                            ui,
                            &format!("Route {}", r + 1),
                            "Take this route away",
                        ) {
                            gone = Some(r);
                        }
                        condition_row(ui, "If", &mut route.condition);
                        goes_to(ui, "Route goes to", &mut route.to, &ids);
                    }
                    if let Some(r) = gone {
                        routes.remove(r);
                    }
                    if routes.len() < talk::MOST_WAYS
                        && widgets::dashed_button(ui, "+ Route").clicked()
                    {
                        routes.push(Route {
                            condition: String::new(),
                            to: String::new(),
                        });
                    }
                    fields::group_heading(ui, "Otherwise");
                    goes_to(ui, "Otherwise goes to", otherwise, &ids);
                }
                Kind::End => {
                    widgets::sentence(ui, "The conversation ends here, letting go of the game.");
                }
            }
            fields::group_heading(ui, "Effects on reaching it");
            effects_rows(ui, "Effects", &mut node.effects, "Farm.met: true;");
        },
    );
    if start_here {
        page.conversation.start = title.clone();
    }
    if let Some(id) = renamed {
        rename_node(&mut page.conversation, at, &id);
    }
    remove
}

/// The conversation's own card, while no node is picked.
fn conversation_card(ui: &mut Ui, page: &mut OpenConversation, speakers: &[String]) {
    fields::card(ui, &page.name.clone(), |ui| {
        fields::row(ui, "Starts at", |ui| {
            let start = if page.conversation.start.is_empty() {
                "nothing"
            } else {
                page.conversation.start.as_str()
            };
            widgets::label(
                ui,
                start,
                crate::ui::theme::text::row(),
                colour::TEXT_PRIMARY,
            );
        });
        fields::checkbox_row(
            ui,
            "Holds the game while it runs",
            &mut page.conversation.holds_game,
        );
        fields::tip_line(
            ui,
            &format!(
                "Game code starts it with Dialogue.start(Conversation.{}).",
                page.name
            ),
        );
    });
    let found = problems(&page.conversation, speakers);
    if found.is_empty() {
        widgets::sentence(
            ui,
            "Pick a node to change it, or add one with the tools over the graph or by right-clicking it. Drag from an arrow to a node to join them.",
        );
        return;
    }
    fields::card(ui, &format!("Problems · {}", found.len()), |ui| {
        for (at, words) in found {
            let response = widgets::clickable_words(ui, &words, colour::WARNING);
            if response.clicked()
                && let Some(at) = at
            {
                page.picked = Some(at);
            }
        }
    });
}

/// A speaker's card: their name and portrait; whether they're to be
/// taken away.
fn speaker_card(
    ui: &mut Ui,
    speaker: &mut Speaker,
    others: &[String],
    pictures: &[(String, String)],
    thumbs: &[Option<(egui::TextureId, [u32; 2])>],
    typing: &mut Option<String>,
) -> bool {
    let mut remove = false;
    let title = speaker.name.clone();
    fields::card_with_menu(
        ui,
        &format!("Speaker · {title}"),
        |ui| {
            if widgets::menu_row(ui, "Take the speaker away", "").clicked() {
                remove = true;
                ui.close();
            }
        },
        |ui| {
            // The name is kept as it's typed, and taken once the field
            // lets go, if it can be a name.
            let mut typed = typing.take().unwrap_or_else(|| speaker.name.clone());
            let done = fields::row(ui, "Name", |ui| {
                fields::text_box(ui, "Speaker's name", &mut typed, "Mira", f32::INFINITY)
                    .lost_focus()
            });
            let wanted = typed.trim().to_string();
            let why = if wanted == speaker.name {
                None
            } else if !game::bridge::usable_action(&wanted) {
                Some("Use letters, digits and _, starting with a letter.".to_string())
            } else if others.contains(&wanted) {
                Some(format!("There's a speaker called {wanted} already."))
            } else {
                None
            };
            if let Some(why) = &why {
                fields::tip_line_in(ui, why, colour::ERROR_TEXT);
            }
            if done {
                if why.is_none() {
                    speaker.name = wanted;
                }
            } else if wanted != speaker.name || why.is_some() {
                *typing = Some(typed);
            }
            fields::row(ui, "Portrait", |ui| {
                let words: Vec<&str> = pictures.iter().map(|(_, n)| n.as_str()).collect();
                let mut chosen = pictures
                    .iter()
                    .position(|(id, _)| *id == speaker.portrait)
                    .unwrap_or(0);
                if fields::picture_dropdown(
                    ui,
                    "Portrait",
                    &mut chosen,
                    &words,
                    thumbs,
                    f32::INFINITY,
                ) {
                    speaker.portrait = pictures
                        .get(chosen)
                        .filter(|(id, _)| id != super::NO_PICTURE)
                        .map(|(id, _)| id.clone())
                        .unwrap_or_default();
                }
            });
            fields::tip_line(
                ui,
                &format!("Game code's Speaker.{title}; shown beside their lines."),
            );
        },
    );
    remove
}

impl Editor {
    /// Opens the conversation at `path` (in the project) on its page.
    pub(super) fn open_conversation(&mut self, path: &str) {
        // Open already in front: brought forward as it is.
        if self
            .conversation_page
            .as_ref()
            .is_some_and(|p| p.path == path)
        {
            self.bring_conversation_forward();
            return;
        }
        // The one in front goes behind, on its own tab, changes and undo
        // kept for when it comes back.
        if let Some(page) = self.conversation_page.take() {
            self.conversations_behind.push(page);
        }
        // One open behind comes forward as it was left.
        if let Some(at) = self
            .conversations_behind
            .iter()
            .position(|p| p.path == path)
        {
            self.conversation_page = Some(self.conversations_behind.remove(at));
            self.bring_conversation_forward();
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let full = library.full_path(entry);
        let name = entry.stem().to_string();
        match crate::files::read_text(&full, talk::MAX_BYTES)
            .and_then(|text| talk::read(&text).map_err(|e| e.0))
        {
            Ok(mut conversation) => {
                // A file written by hand, every node in one place, is laid
                // out as it opens (saved once something changes).
                let first = conversation.nodes.first().map(|n| (n.x, n.y));
                if conversation.nodes.len() > 1
                    && conversation.nodes.iter().all(|n| Some((n.x, n.y)) == first)
                {
                    let speakers: Vec<String> =
                        self.speakers().into_iter().map(|s| s.name).collect();
                    arrange(&mut conversation, &speakers);
                }
                self.conversation_page = Some(OpenConversation::new(path, &name, conversation));
                self.bring_conversation_forward();
            }
            Err(why) => self.message = Some(format!("Couldn't open {name}: {why}")),
        }
    }

    /// Puts the conversation's tab in front.
    pub(super) fn bring_conversation_forward(&mut self) {
        self.in_front = Front::Conversation;
    }

    /// Makes a new conversation in the folder asked for, "Talk" (or
    /// "Talk2" and so on), and opens it.
    pub(super) fn new_conversation_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let Some(library) = &mut self.library else {
            return;
        };
        let extension = talk::EXTENSION;
        let name = format!("{stem}.{extension}");
        let full = library.root().join(&folder).join(&name);
        if let Err(why) = crate::files::write_whole(&full, talk::write(&starter())) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        self.message = Some(format!("Made {name}"));
        self.open_conversation(&path);
    }

    /// Undoes (`back`) or redoes a change to the open conversation,
    /// saving it; what the status bar says.
    pub(super) fn step_conversation(&mut self, back: bool) -> String {
        let Some(page) = &mut self.conversation_page else {
            return String::new();
        };
        let done = page.step(back);
        let name = page.name.clone();
        if done {
            page.unsaved = true;
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the open conversation; whether it's saved.
    pub(super) fn save_conversation(&mut self) -> bool {
        let (Some(page), Some(library)) = (&mut self.conversation_page, &self.library) else {
            return false;
        };
        let full = library.root().join(&page.path);
        match crate::files::write_whole(&full, talk::write(&page.conversation)) {
            Ok(()) => {
                page.unsaved = false;
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", page.name));
                false
            }
        }
    }

    /// Every conversation's lines said by `was` said by `now`, saved;
    /// the open one is changed already.
    fn rename_speaker_in_files(&mut self, was: &str, now: &str) {
        let Some(library) = &self.library else {
            return;
        };
        let open = self.conversation_page.as_ref().map(|p| p.path.clone());
        let mut trouble = Vec::new();
        for (name, path) in super::code_cards::conversation_files(library) {
            if Some(&path) == open.as_ref() {
                continue;
            }
            let full = library.root().join(&path);
            let Ok(mut conversation) = crate::files::read_text(&full, talk::MAX_BYTES)
                .and_then(|text| talk::read(&text).map_err(|e| e.0))
            else {
                continue;
            };
            let mut changed = false;
            for node in &mut conversation.nodes {
                if let Kind::Line { speaker, .. } = &mut node.kind
                    && speaker == was
                {
                    *speaker = now.to_string();
                    changed = true;
                }
            }
            if changed && crate::files::write_whole(&full, talk::write(&conversation)).is_err() {
                trouble.push(name);
            }
        }
        if !trouble.is_empty() {
            self.message = Some(format!(
                "Couldn't give {} the new name: {}",
                now,
                trouble.join(", ")
            ));
        }
    }

    /// The project's speakers.
    fn speakers(&self) -> Vec<Speaker> {
        self.project
            .as_ref()
            .map(|p| p.file.speakers.clone())
            .unwrap_or_default()
    }

    /// Keeps the project's speakers, saving the project file.
    fn set_speakers(&mut self, speakers: Vec<Speaker>) {
        let Some(project) = &mut self.project else {
            return;
        };
        if project.file.speakers == speakers {
            return;
        }
        project.file.speakers = speakers;
        if let Err(why) = project.save() {
            self.message = Some(format!("Couldn't save the speakers: {why}"));
        }
    }

    /// Draws the Conversation page: its lists in the `left` slot, the
    /// graph in the `middle`, and what's picked in the `right` slot.
    pub(super) fn conversation_view(
        &mut self,
        ui: &mut Ui,
        list: Rect,
        middle: Rect,
        settings: Rect,
    ) {
        ui.painter().rect_filled(list, 0.0, colour::PANEL);
        ui.painter().rect_filled(settings, 0.0, colour::PANEL);
        let files: Vec<(String, String)> = self
            .library
            .as_ref()
            .map(super::code_cards::conversation_files)
            .unwrap_or_default();
        let pictures = self.picture_choices();
        let thumbs = self.picture_thumbs(ui.ctx(), &pictures);
        let mut speakers = self.speakers();
        let speaker_names: Vec<String> = speakers.iter().map(|s| s.name.clone()).collect();
        let line = egui::Stroke::new(size::LINE, colour::LINE);
        // The Delete key works on what was clicked in last: the list of
        // conversations (the one open), the speakers (the picked one) or
        // the graph (the picked node).
        let delete = widgets::delete_pressed(ui);
        let keys_on = self.keys_on;
        let mut claimed = None;
        let Some(page) = &mut self.conversation_page else {
            return;
        };
        let before = page.conversation.clone();
        // Down the left: the conversations, then the speakers.
        let mut open = None;
        let mut new_conversation = false;
        let mut new_speaker = false;
        let (head, add_conversation) = frame::column_head_add(
            ui,
            list,
            "Conversations",
            &files.len().to_string(),
            "New conversation",
        );
        new_conversation |= add_conversation;
        let mut side =
            ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
        side.spacing_mut().item_spacing.y = 0.0;
        let mut file_act: Option<(String, super::effects_tab::FileAct)> = None;
        let mut file_renamed: Option<(String, String)> = None;
        for (name, path) in &files {
            let picked = *path == page.path && page.speaker.is_none();
            let renaming = matches!(&page.renaming, Some((Renaming::File(p), ..)) if p == path);
            let (row, response) = frame::list_row(
                &mut side,
                None,
                if renaming { "" } else { name },
                "",
                0,
                picked,
            );
            if renaming {
                if let Some(kept) = rename_row(&mut side, row, name, &mut page.renaming) {
                    file_renamed = Some((path.clone(), kept));
                }
                continue;
            }
            if response.clicked() {
                claimed = Some(super::commands::KeysOn::Conversations);
                if *path == page.path {
                    page.speaker = None;
                } else {
                    open = Some(path.clone());
                }
            }
            if response.double_clicked() {
                file_act = Some((path.clone(), super::effects_tab::FileAct::Rename));
            }
            response.context_menu(|ui| {
                if let Some(act) = super::effects_tab::file_menu(ui) {
                    file_act = Some((path.clone(), act));
                }
            });
        }
        if delete && keys_on == super::commands::KeysOn::Conversations && page.speaker.is_none() {
            file_act = Some((page.path.clone(), super::effects_tab::FileAct::Delete));
        }
        side.add_space(size::GAP);
        if widgets::dashed_button(&mut side, "+ Conversation").clicked() {
            new_conversation = true;
        }
        side.add_space(size::GAP * 2.0);
        // The speakers' own head, with its + as every list's.
        let room = Rect::from_min_size(
            side.cursor().min,
            vec2(side.available_width(), size::COLUMN_HEADER_H),
        );
        side.allocate_rect(room, egui::Sense::hover());
        let (_, add_speaker) = frame::column_head_add(
            &mut side,
            room,
            "Speakers",
            &speakers.len().to_string(),
            "Add a speaker",
        );
        new_speaker |= add_speaker;
        side.add_space(size::GAP);
        let mut speaker_act: Option<(usize, SpeakerAct)> = None;
        for (s, speaker) in speakers.iter().enumerate() {
            let renaming = matches!(&page.renaming, Some((Renaming::Speaker(r), ..)) if *r == s);
            let (row, response) = frame::list_row(
                &mut side,
                None,
                if renaming { "" } else { &speaker.name },
                "",
                0,
                page.speaker == Some(s),
            );
            if renaming {
                if let Some(kept) = rename_row(&mut side, row, &speaker.name, &mut page.renaming) {
                    speaker_act = Some((s, SpeakerAct::Renamed(kept)));
                }
                continue;
            }
            if response.clicked() || response.secondary_clicked() {
                claimed = Some(super::commands::KeysOn::Speakers);
                page.speaker = Some(s);
                page.speaker_typed = None;
                page.picked = None;
            }
            if response.double_clicked() {
                page.renaming = Some((Renaming::Speaker(s), speaker.name.clone(), true));
            }
            response.context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                if widgets::menu_row(ui, "Rename", "").clicked() {
                    speaker_act = Some((s, SpeakerAct::Rename));
                    ui.close();
                }
                if widgets::menu_row(ui, "Duplicate", "").clicked() {
                    speaker_act = Some((s, SpeakerAct::Duplicate));
                    ui.close();
                }
                widgets::menu_line(ui);
                if widgets::menu_row(ui, "Delete", "").clicked() {
                    speaker_act = Some((s, SpeakerAct::Delete));
                    ui.close();
                }
            });
        }
        if delete
            && keys_on == super::commands::KeysOn::Speakers
            && let Some(s) = page.speaker
        {
            speaker_act = Some((s, SpeakerAct::Delete));
        }
        side.add_space(size::GAP);
        if widgets::dashed_button(&mut side, "+ Speaker").clicked() {
            new_speaker = true;
        }
        // The tools over the graph.
        let tools = Rect::from_min_size(
            middle.min,
            vec2(middle.width(), size::FIELD_H + size::GAP * 2.0),
        );
        let graph_area = Rect::from_min_max(pos2(middle.left(), tools.bottom()), middle.max);
        ui.painter().rect_filled(tools, 0.0, colour::RIBBON);
        ui.painter().hline(middle.x_range(), tools.bottom(), line);
        let mut bar = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(tools.shrink2(vec2(size::GAP, size::GAP)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let middle_point = page.view.in_graph(graph_area, graph_area.center());
        let mut add = None;
        for kind in NodeKind::ALL {
            if widgets::plain(&mut bar, &format!("+ {}", kind.word())).clicked() {
                add = Some((kind, middle_point));
            }
        }
        crate::ui::ribbon::divider(&mut bar);
        let mut arrange_now = false;
        let mut fit_now = !page.fitted;
        bar.add_enabled_ui(page.picked.is_some(), |ui| {
            if widgets::plain(ui, "Start here").clicked()
                && let Some(at) = page.picked
            {
                page.conversation.start = page.conversation.nodes[at].id.clone();
            }
        });
        if widgets::plain(&mut bar, "Arrange").clicked() {
            arrange_now = true;
        }
        if widgets::plain(&mut bar, "Fit").clicked() {
            fit_now = true;
        }
        // The graph.
        let nodes = graph_nodes(&page.conversation, &speaker_names);
        let wires = graph_wires(&page.conversation);
        if fit_now {
            let boxes: Vec<Rect> = nodes
                .iter()
                .map(|n| graph::lay(ui.ctx(), n).rect)
                .collect();
            page.view.fit(graph_area, &boxes);
            page.fitted = true;
        }
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(graph_area));
        inside.set_clip_rect(graph_area);
        let (mut done, response) = graph::graph(
            &mut inside,
            graph_area,
            &graph::Graph {
                nodes: &nodes,
                wires: &wires,
                frames: &[],
                picked: page.picked,
                also: &page.also,
                frame: None,
                fits: &|_, _| true,
                choices: &|_| Vec::new(),
            },
            &mut page.view,
            &mut page.dragging,
        );
        if super::commands::pressed_in(ui, graph_area) {
            claimed = Some(super::commands::KeysOn::Nodes);
        }
        // The graph's Delete only while it was clicked in last.
        if claimed.unwrap_or(keys_on) != super::commands::KeysOn::Nodes {
            done.delete = false;
        }
        if let Some(picked) = done.picked {
            page.picked = picked;
            page.also.clear();
            page.typed = None;
            if picked.is_some() {
                page.speaker = None;
            }
        }
        if let Some(n) = done.toggled {
            if page.picked == Some(n) {
                page.picked = page.also.pop();
            } else if let Some(at) = page.also.iter().position(|o| *o == n) {
                page.also.remove(at);
            } else {
                page.also.extend(page.picked.replace(n));
            }
            page.typed = None;
        }
        // A box round nodes picks them all: the first's card shows.
        if let Some(boxed) = &done.boxed {
            page.picked = boxed.first().copied();
            page.also = boxed.iter().skip(1).copied().collect();
            page.typed = None;
            if page.picked.is_some() {
                page.speaker = None;
            }
        }
        if let Some(n) = done.edit {
            page.picked = Some(n);
            page.also.clear();
            page.speaker = None;
            page.edit_next = true;
        }
        // A node's right-click menu.
        if done.menu.is_some() {
            page.dragging.menu = done.menu;
        }
        let mut node_act = None;
        if let Some(n) = page.dragging.menu {
            let shown = response.context_menu(|ui| {
                ui.set_width(size::FILE_MENU_W);
                if widgets::menu_row(ui, "Edit", "").clicked() {
                    node_act = Some((n, NodeAct::Edit));
                }
                if widgets::menu_row(ui, "Start here", "").clicked() {
                    node_act = Some((n, NodeAct::StartHere));
                }
                if widgets::menu_row(ui, "Duplicate", "").clicked() {
                    node_act = Some((n, NodeAct::Duplicate));
                }
                widgets::menu_line(ui);
                if widgets::menu_row(ui, "Delete", "Delete").clicked() {
                    node_act = Some((n, NodeAct::Delete));
                }
                if node_act.is_some() {
                    ui.close();
                }
            });
            if shown.is_none() {
                page.dragging.menu = None;
            }
        }
        // The menu: every kind of node, or what fits a line let go.
        let offered = page
            .dragging
            .searching
            .as_ref()
            .map(|s| offers(&page.conversation, s.loose))
            .unwrap_or_default();
        let shown: Vec<Offer> = offered.iter().map(|(_, o)| o.clone()).collect();
        if let Some((loose, at, n)) = graph_menu::menu(
            ui,
            graph_area,
            &page.view,
            &mut page.dragging,
            "",
            &shown,
        ) && let Some((what, _)) = offered.get(n)
            && let Some(made) = join_offered(&mut page.conversation, loose, at, *what)
        {
            page.picked = Some(made);
            page.speaker = None;
            page.typed = None;
        }
        // A node moved among several picked moves them all.
        if let Some((n, by)) = done.moved {
            let mut moved = vec![n];
            if page.picked == Some(n) || page.also.contains(&n) {
                moved.extend(page.picked.iter().chain(&page.also).filter(|o| **o != n));
            }
            for at in moved {
                if let Some(node) = page.conversation.nodes.get_mut(at) {
                    node.x += by.x;
                    node.y += by.y;
                }
            }
        }
        apply(&mut page.conversation, &done, &wires);
        if done.delete {
            // The last first, so the places hold.
            let mut gone: Vec<usize> = page.picked.take().into_iter().collect();
            gone.append(&mut page.also);
            gone.sort_unstable_by(|a, b| b.cmp(a));
            for at in gone {
                remove_node(&mut page.conversation, at);
            }
        }
        match node_act {
            Some((n, NodeAct::Edit)) => {
                page.picked = Some(n);
                page.speaker = None;
                page.edit_next = true;
            }
            Some((n, NodeAct::StartHere)) => {
                if let Some(node) = page.conversation.nodes.get(n) {
                    page.conversation.start = node.id.clone();
                }
            }
            Some((n, NodeAct::Duplicate)) => {
                if let Some(copy) = duplicate_node(&mut page.conversation, n) {
                    page.picked = Some(copy);
                    page.also.clear();
                }
            }
            Some((n, NodeAct::Delete)) => {
                remove_node(&mut page.conversation, n);
                page.picked = None;
                page.also.clear();
            }
            None => {}
        }
        if let Some((kind, at)) = add {
            let spot = free_spot(&page.conversation, at);
            let at = add_node(&mut page.conversation, kind, spot);
            page.picked = Some(at);
            page.also.clear();
            // The card shows the new node's own ID, not one typed before.
            page.typed = None;
            page.speaker = None;
        }
        if arrange_now {
            arrange(&mut page.conversation, &speaker_names);
        }
        // On the right: what's picked.
        let picked_word = match (page.speaker, page.picked) {
            (Some(_), _) => "Speaker".to_string(),
            (_, Some(at)) if at < page.conversation.nodes.len() => {
                NodeKind::of(&page.conversation.nodes[at].kind)
                    .word()
                    .to_string()
            }
            _ => "Conversation".to_string(),
        };
        let under = frame::column_head(ui, settings, "Properties", &picked_word, "");
        let mut card_side =
            ui.new_child(egui::UiBuilder::new().max_rect(under.shrink(size::CARD_GAP)));
        let mut speakers_changed = false;
        let mut renamed: Option<(String, String)> = None;
        egui::ScrollArea::vertical()
            .id_salt("conversation settings")
            .auto_shrink([false, false])
            .show(&mut card_side, |ui| {
                if let Some(s) = page.speaker.filter(|s| *s < speakers.len()) {
                    let others: Vec<String> = speakers
                        .iter()
                        .enumerate()
                        .filter(|(o, _)| *o != s)
                        .map(|(_, o)| o.name.clone())
                        .collect();
                    let was = speakers[s].clone();
                    if speaker_card(
                        ui,
                        &mut speakers[s],
                        &others,
                        &pictures,
                        &thumbs,
                        &mut page.speaker_typed,
                    ) {
                        speakers.remove(s);
                        page.speaker = None;
                        speakers_changed = true;
                    } else if speakers[s] != was {
                        speakers_changed = true;
                        // Their lines follow a new name, in every conversation.
                        if speakers[s].name != was.name {
                            renamed = Some((was.name.clone(), speakers[s].name.clone()));
                            for node in &mut page.conversation.nodes {
                                if let Kind::Line { speaker, .. } = &mut node.kind
                                    && *speaker == was.name
                                {
                                    *speaker = speakers[s].name.clone();
                                }
                            }
                        }
                    }
                } else if let Some(at) =
                    page.picked.filter(|at| *at < page.conversation.nodes.len())
                {
                    if node_card(ui, page, at, &speaker_names) {
                        remove_node(&mut page.conversation, at);
                        page.picked = None;
                    }
                } else {
                    conversation_card(ui, page, &speaker_names);
                }
            });
        // A drag or a field being typed in is one step, noted as it ends.
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let changed = page.conversation != before;
        page.steps.watch(before, &page.conversation, settled);
        if let Some((s, act)) = speaker_act {
            match act {
                SpeakerAct::Rename => {
                    let name = speakers[s].name.clone();
                    page.renaming = Some((Renaming::Speaker(s), name, true));
                }
                SpeakerAct::Renamed(wanted) => {
                    let others: Vec<String> = speakers
                        .iter()
                        .enumerate()
                        .filter(|(o, _)| *o != s)
                        .map(|(_, o)| o.name.clone())
                        .collect();
                    if game::bridge::usable_action(&wanted) && !others.contains(&wanted) {
                        let was = std::mem::replace(&mut speakers[s].name, wanted.clone());
                        for node in &mut page.conversation.nodes {
                            if let Kind::Line { speaker, .. } = &mut node.kind
                                && *speaker == was
                            {
                                speaker.clone_from(&wanted);
                            }
                        }
                        renamed = Some((was, wanted));
                        speakers_changed = true;
                    }
                }
                SpeakerAct::Duplicate => {
                    let mut copy = speakers[s].clone();
                    copy.name = free_speaker_name(&speakers, &copy.name);
                    speakers.insert(s + 1, copy);
                    page.speaker = Some(s + 1);
                    page.picked = None;
                    speakers_changed = true;
                }
                SpeakerAct::Delete => {
                    speakers.remove(s);
                    page.speaker = None;
                    speakers_changed = true;
                }
            }
        }
        if new_speaker {
            let mut n = 1;
            let name = loop {
                let name = if n == 1 {
                    "Speaker".to_string()
                } else {
                    format!("Speaker{n}")
                };
                if !speakers.iter().any(|s| s.name == name) {
                    break name;
                }
                n += 1;
            };
            speakers.push(Speaker {
                name,
                portrait: String::new(),
            });
            page.speaker = Some(speakers.len() - 1);
            page.picked = None;
            speakers_changed = true;
        }
        if changed {
            page.unsaved = true;
        }
        if speakers_changed {
            self.set_speakers(speakers);
        }
        if let Some((was, now)) = renamed {
            self.rename_speaker_in_files(&was, &now);
        }
        if let Some(path) = open {
            self.open_conversation(&path);
        }
        if new_conversation {
            self.ask_name(super::new_files::NewFile::Conversation);
        }
        if let Some((path, name)) = file_renamed {
            let file = format!("{name}.{}", game::conversations::EXTENSION);
            self.rename_file(&path, &file);
        }
        if let Some(on) = claimed {
            self.keys_on = on;
        }
        match file_act {
            Some((path, super::effects_tab::FileAct::Rename)) => {
                let name = files
                    .iter()
                    .find(|(_, p)| *p == path)
                    .map(|(n, _)| n.clone())
                    .unwrap_or_default();
                if let Some(page) = &mut self.conversation_page {
                    page.renaming = Some((Renaming::File(path), name, true));
                }
            }
            Some((path, super::effects_tab::FileAct::Duplicate)) => {
                if let Some(copy) = self.duplicate_file(&path) {
                    self.open_conversation(&copy);
                }
            }
            Some((path, super::effects_tab::FileAct::ShowInLibrary)) => {
                self.show_in_library(&path);
            }
            Some((path, super::effects_tab::FileAct::Delete)) => self.delete_file(&path),
            None => {}
        }
    }
}

/// What a speaker's menu in the list does.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SpeakerAct {
    Rename,
    /// Renamed in place to this.
    Renamed(String),
    Duplicate,
    Delete,
}

/// A speaker name not taken among `speakers`, from `wanted`: `wanted2`,
/// `wanted3` and on.
fn free_speaker_name(speakers: &[Speaker], wanted: &str) -> String {
    (2..)
        .map(|n| format!("{wanted}{n}"))
        .find(|name| !speakers.iter().any(|s| s.name == *name))
        .unwrap_or_default()
}

/// The field renaming a list row in place over `row`: the name kept, once
/// it's kept; `renaming` forgotten when it ends.
fn rename_row(
    ui: &mut Ui,
    row: Rect,
    was: &str,
    renaming: &mut Option<(Renaming, String, bool)>,
) -> Option<String> {
    let (which, typed, first) = renaming.as_mut()?;
    let field = Rect::from_min_max(
        pos2(row.left() + size::ROW_PAD - 3.0, row.top() + 1.0),
        pos2(row.right() - size::GAP, row.bottom() - 1.0),
    );
    let id = egui::Id::new(("rename in conversations", format!("{which:?}")));
    let answer = fields::rename_in(ui, field, id, was, typed, *first);
    *first = false;
    match answer {
        fields::Renamed::Typing => None,
        fields::Renamed::Leave => {
            *renaming = None;
            None
        }
        fields::Renamed::Keep(name) => {
            *renaming = None;
            Some(name)
        }
    }
}

#[cfg(test)]
#[path = "conversation_page_tests.rs"]
mod tests;
