//! A flow's page as the shared graph shows it: each node drawn from the one
//! list of nodes, what the menu offers, and what's done in the graph made
//! so in the flow.

use crate::ui::graph::{self, Choice, End, Given, Held, Look, Side};
use crate::ui::graph_menu::Offer;
use crate::ui::icons::Icon;
use crate::ui::theme::{node as head, value as ink};
use eframe::egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use game::flow::list::{self, Job, Row, Slot};
use game::flow::shape::View;
use game::flow::to_cas::FlowMistake;
use game::flow::types::{Kind, Type};
use game::flow::{Flow, Node, Page, Value};

/// The colour of a node's head, by its job.
pub(super) fn job_ink(job: Job) -> Color32 {
    match job {
        Job::Starts => head::STARTS,
        Job::Chooses => head::CHOOSES,
        Job::States => head::STATE,
        Job::Entities => head::ENTITY,
        Job::See => head::SEEN,
        Job::World => head::WORLD,
        Job::Sound => head::SOUND,
        Job::Values => head::VALUE,
        Job::Ops => head::OPERATOR,
        Job::Own => head::OWN,
    }
}

/// The icon a node's row names.
pub(super) fn icon_of(name: &str) -> Option<Icon> {
    Some(match name {
        "ask" => Icon::Fork,
        "bell" => Icon::Bell,
        "bone" => Icon::Bones,
        "cam" => Icon::Camera,
        "click" => Icon::Pointer,
        "clip" => Icon::Clips,
        "col" => Icon::ColliderBox,
        "cool" => Icon::Hourglass,
        "door" => Icon::Door,
        "ent" => Icon::Cube,
        "flag" => Icon::Flag,
        "fx" => Icon::Sparkle,
        "hit" => Icon::Struck,
        "jump" => Icon::Jump,
        "key" => Icon::Keyboard,
        "land" => Icon::Land,
        "lay" => Icon::Layers,
        "loop" => Icon::Loop,
        "move" => Icon::Move,
        "own" => Icon::Star,
        "path" => Icon::Route,
        "pause" => Icon::Pause,
        "play" => Icon::Play,
        "push" => Icon::Push,
        "save" => Icon::Disk,
        "screen" => Icon::Rectangle,
        "see" => Icon::Eye,
        "send" => Icon::Send,
        "sound" => Icon::Sound,
        "state" => Icon::State,
        "stop" => Icon::Stop,
        "sun" => Icon::Sun,
        "tag" => Icon::Tag,
        "talk" => Icon::Talk,
        "tiles" => Icon::TileMap,
        "time" => Icon::Clock,
        "txt" => Icon::Letter,
        "upd" => Icon::Again,
        "wall" => Icon::Wall,
        "zone" => Icon::Zone,
        _ => return None,
    })
}

/// A value's colour, by its type.
pub(super) fn type_ink(ty: &Type) -> Color32 {
    match ty.kind {
        Kind::Whole => ink::WHOLE,
        Kind::Number => ink::NUMBER,
        Kind::Bool => ink::BOOL,
        Kind::Choice => ink::CHOICE,
        Kind::Entity => ink::ENTITY,
        Kind::Words => ink::WORDS,
        Kind::Place => ink::PLACE,
        Kind::Colour => ink::COLOUR,
        Kind::Any | Kind::Item => ink::OPEN,
    }
}

/// A slot's end, by the type of its value.
fn look(ty: &Type) -> Look {
    if ty.many {
        Look::Squares(type_ink(ty))
    } else {
        Look::Ring(type_ink(ty))
    }
}

/// What one end of a node is in the flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Port {
    /// What runs next: into the node, or out by this way.
    Line(String),
    /// A value: into this slot, or out as this answer.
    Value(String),
}

/// A flow's page as the graph takes it, with what each slot is.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Shown {
    pub(super) nodes: Vec<graph::Node>,
    pub(super) wires: Vec<graph::Wire>,
    /// Each of the graph's lines' place in the page's list.
    pub(super) wire_of: Vec<usize>,
    pub(super) frames: Vec<graph::Frame>,
    ins: Vec<Vec<Port>>,
    outs: Vec<Vec<Port>>,
}

impl Shown {
    /// What an end of a node is.
    pub(super) fn port(&self, end: End) -> Option<&Port> {
        let of = match end.side {
            Side::In => &self.ins,
            Side::Out => &self.outs,
        };
        of.get(end.node)?.get(end.slot)
    }

    /// The end of node `n` that is `port`.
    pub(super) fn end(&self, n: usize, side: Side, port: &Port) -> Option<End> {
        let of = if side == Side::In {
            &self.ins
        } else {
            &self.outs
        };
        let slot = of.get(n)?.iter().position(|p| p == port)?;
        Some(End {
            node: n,
            side,
            slot,
        })
    }
}

/// Whether what comes out of a node starts beside what goes in.
fn side_by_side(row: &Row) -> bool {
    row.job == Job::Chooses && row.key != "check"
}

/// Whether a slot is a sign, shown before the box after it.
fn is_sign(slot: &Slot) -> bool {
    matches!(slot.ty.of.as_str(), "FlowSign" | "FlowSet")
}

/// The page `view` looks at, for the graph.
pub(super) fn shown(view: &View<'_>, mistakes: &[FlowMistake]) -> Shown {
    let page = view.page();
    let joined = game::flow::shape::Joined::of(page);
    let view = &View {
        joined: Some(&joined),
        ..*view
    };
    let inside = view.inside.map(|o| o.name.as_str());
    let mut shown = Shown::default();
    for node in &page.nodes {
        let (drawn, ins, outs) = one(view, node, mistakes, inside);
        shown.nodes.push(drawn);
        shown.ins.push(ins);
        shown.outs.push(outs);
    }
    let places: std::collections::HashMap<&str, usize> = page
        .nodes
        .iter()
        .enumerate()
        .map(|(n, node)| (node.id.as_str(), n))
        .collect();
    for (w, wire) in page.wires.iter().enumerate() {
        let (from, way) = wire.leaves();
        let (to, slot) = wire.goes();
        let (Some(&from), Some(&to)) = (places.get(from), places.get(to)) else {
            continue;
        };
        let (out, into) = match slot {
            Some(slot) => (Port::Value(way.to_string()), Port::Value(slot.to_string())),
            None => (Port::Line(way.to_string()), Port::Line(String::new())),
        };
        let ends = shown
            .end(from, Side::Out, &out)
            .zip(shown.end(to, Side::In, &into));
        if let Some((from, to)) = ends {
            shown.wires.push(graph::Wire {
                from,
                to,
                bends: wire.bends.iter().map(|b| pos2(b[0], b[1])).collect(),
                flow: graph::Flow::Still,
            });
            shown.wire_of.push(w);
        }
    }
    shown.frames = page
        .frames
        .iter()
        .map(|f| graph::Frame {
            rect: Rect::from_min_size(pos2(f.x, f.y), vec2(f.w, f.h)),
            title: f.title.clone(),
        })
        .collect();
    shown
}

/// One node, and what its slots are.
fn one(
    view: &View<'_>,
    node: &Node,
    mistakes: &[FlowMistake],
    inside: Option<&str>,
) -> (graph::Node, Vec<Port>, Vec<Port>) {
    let at = pos2(node.x, node.y);
    let title = view.title(node);
    let trouble = mistakes
        .iter()
        .find(|m| m.node == node.id && m.inside.as_deref() == inside)
        .map(|m| m.words.clone());
    let Some(row) = view.row(node) else {
        // From a later Cascade, or by hand: kept as it is.
        let mut drawn = graph::Node::new(at, &title, head::VALUE);
        drawn.trouble = Some(
            trouble.unwrap_or_else(|| "This Cascade doesn't know this node. It's left out.".into()),
        );
        return (drawn, Vec::new(), Vec::new());
    };
    let mut drawn = graph::Node::new(at, &title, job_ink(row.job));
    drawn.icon = icon_of(&row.icon);
    drawn.trouble = trouble;
    drawn.off = node.off;
    drawn.note.clone_from(&node.note);
    drawn.sign.clone_from(&row.sign);
    // What only works a value out is grey; the signs are a lighter grey.
    if row.job == Job::Ops && row.sign.is_empty() {
        drawn.head = head::VALUE;
    }
    drawn.side_by_side = side_by_side(row);
    drawn.plus = plus_words(row);
    if matches!(node.kind.as_str(), "set") {
        drawn.dot = view.variable_type(&node.of).map(|t| type_ink(&t));
    }
    if node.kind == "state" && view.flow.first_state() == Some(&node.of) {
        drawn.quiet = "starts here".to_string();
    }
    let mut ins = Vec::new();
    let mut outs = Vec::new();
    if row.takes_line {
        let joined = view.led_to(&node.id);
        drawn.ins.push(graph::Slot::arrow(joined));
        ins.push(Port::Line(String::new()));
    }
    let slots: Vec<Slot> = view
        .slots(node)
        .into_iter()
        .filter(|s| view.shows(node, s))
        .collect();
    for slot in &slots {
        drawn.ins.push(slot_in(view, node, slot, row));
        ins.push(Port::Value(slot.key.clone()));
    }
    let ways = view.ways(node);
    let answers: Vec<_> = view
        .answers(node)
        .into_iter()
        .filter(|a| view.shows_answer(node, a))
        .collect();
    let way = |key: &str, label: &str| {
        let joined = view.line_out(&node.id, key);
        graph::Slot {
            in_head: label.is_empty(),
            ..graph::Slot::way(label, joined)
        }
    };
    let answer = |a: &list::Answer, in_head: bool| {
        let ty = view.answer_type(node, &a.key);
        let joined = view.line_out(&node.id, &a.key);
        graph::Slot {
            label: if in_head {
                String::new()
            } else {
                a.label.clone()
            },
            look: look(&ty),
            joined,
            in_head,
            held: None,
            beside: false,
            tip: tip(&a.label, &ty),
        }
    };
    // A node that repeats gives its values beside the way they're for.
    let first = if drawn.side_by_side { 1 } else { ways.len() };
    for w in ways.iter().take(first) {
        drawn.outs.push(way(&w.key, &w.label));
        outs.push(Port::Line(w.key.clone()));
    }
    // A grey node with one answer has it in its head.
    let alone = answers.len() == 1 && ways.is_empty() && row.sign.is_empty();
    for a in &answers {
        let in_head = alone && !matches!(node.kind.as_str(), "module" | "tableRow");
        drawn.outs.push(answer(a, in_head));
        outs.push(Port::Value(a.key.clone()));
    }
    for w in ways.iter().skip(first) {
        drawn.outs.push(way(&w.key, &w.label));
        outs.push(Port::Line(w.key.clone()));
    }
    (drawn, ins, outs)
}

/// What a node's small + adds, for one that grows.
pub(super) fn plus_words(row: &Row) -> &'static str {
    match row.key.as_str() {
        "is" => "+ or is",
        _ if row.grows => "+ Another",
        _ => "",
    }
}

/// What pointing at a slot says: its name and its type.
fn tip(label: &str, ty: &Type) -> String {
    if label.is_empty() {
        let name = ty.name();
        let mut letters = name.chars();
        letters.next().map_or(String::new(), |c| {
            c.to_uppercase().collect::<String>() + letters.as_str()
        })
    } else {
        format!("{label}: {}", ty.name())
    }
}

/// A slot on a node's left.
fn slot_in(view: &View<'_>, node: &Node, slot: &Slot, row: &Row) -> graph::Slot {
    let ty = view.slot_type(node, slot);
    let joined = view.line_into(&node.id, &slot.key).is_some();
    // Some say enough by their box, or by the sign beside it.
    let bare = matches!(
        (node.kind.as_str(), slot.key.as_str()),
        ("check" | "when" | "every", "value") | ("set" | "setModule", "to")
    ) || node.kind == "is"
        || !row.sign.is_empty();
    let from = view.joined(node, &slot.key);
    graph::Slot {
        label: if let (true, Some((from, answer))) = (bare && node.kind == "set", from) {
            // Nothing else on the row says what goes in.
            view.answers(from)
                .into_iter()
                .find(|a| a.key == answer && !a.label.is_empty())
                .map_or_else(|| view.title(from), |a| a.label)
        } else if bare {
            String::new()
        } else {
            slot.label.clone()
        },
        look: if slot.typed { Look::Bare } else { look(&ty) },
        joined,
        in_head: false,
        held: (!slot.needed || view.value(node, slot).variable().is_some())
            .then(|| held(view, node, slot, &ty)),
        beside: is_sign(slot),
        tip: tip(&slot.label, &ty),
    }
}

/// What a slot's box holds, as it's shown.
pub(super) fn held(view: &View<'_>, node: &Node, slot: &Slot, ty: &Type) -> Held {
    let value = view.value(node, slot);
    if let Some(name) = value.variable() {
        return Held::Choice(name.to_string(), "");
    }
    if ty.many {
        return match &value {
            Value::Numbers(n) if !n.is_empty() => {
                let all: Vec<String> = n.iter().map(|n| format!("{n}")).collect();
                Held::Choice(all.join(", "), "")
            }
            _ if slot.optional => Held::Choice(String::new(), "All"),
            _ => Held::Choice(String::new(), "Choose"),
        };
    }
    match ty.kind {
        Kind::Whole | Kind::Number => Held::Number(value.number().unwrap_or(0.0)),
        Kind::Bool => match value {
            Value::Bool(on) => Held::Tick(on),
            _ => Held::Choice(String::new(), "Choose"),
        },
        Kind::Words => Held::Words(words_of(&value)),
        Kind::Colour => {
            let mut rgba = [1.0; 4];
            if let Value::Numbers(n) = &value {
                for (to, from) in rgba.iter_mut().zip(n) {
                    *to = *from as f32;
                }
            }
            Held::Colour(rgba)
        }
        Kind::Place => match &value {
            Value::Numbers(n) if n.len() == 2 => Held::Place([n[0], n[1]]),
            _ => Held::Choice(no_place(node, slot).to_string(), "Choose"),
        },
        Kind::Entity => Held::Choice(entity_words(value.text(), slot), "Choose"),
        Kind::Choice => choice_held(slot, value.text()),
        Kind::Any | Kind::Item => match &value {
            Value::Int(_) | Value::Float(_) => Held::Number(value.number().unwrap_or(0.0)),
            Value::Bool(on) => Held::Tick(*on),
            Value::Text(t) if !t.is_empty() => Held::Words(t.clone()),
            _ => Held::Choice(String::new(), "Choose"),
        },
    }
}

/// A value as words, however it's kept.
pub(super) fn words_of(value: &Value) -> String {
    match value {
        Value::Text(t) => t.clone(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => crate::ui::graph_draw::number(*f),
        Value::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        Value::Numbers(n) => {
            let all: Vec<String> = n
                .iter()
                .map(|n| crate::ui::graph_draw::number(*n))
                .collect();
            all.join(", ")
        }
    }
}

/// What a place left empty means, by what the node does with it.
fn no_place(node: &Node, slot: &Slot) -> &'static str {
    match (node.kind.as_str(), slot.optional) {
        (_, false) => "Its place",
        ("playSound", true) => "Everywhere",
        (_, true) => "Nowhere",
    }
}

/// An entity that isn't a variable, as its box says it.
fn entity_words(text: &str, slot: &Slot) -> String {
    match text {
        "itself" => "Itself".to_string(),
        "nothing" => "Nothing".to_string(),
        "the first one" => "The first one".to_string(),
        "" if slot.optional => "Nobody".to_string(),
        other => other.to_string(),
    }
}

/// One of a list, as its box shows it.
fn choice_held(slot: &Slot, picked: &str) -> Held {
    let hint = match slot.key.as_str() {
        "while" => "Any state",
        "only" => "Anyone",
        _ if slot.optional => "None",
        _ => "Choose",
    };
    Held::Choice(picked.to_string(), hint)
}

/// What a sign on Set means, in a word.
fn sign_words(sign: &str) -> &'static str {
    match sign {
        ":" => "becomes",
        "+:" => "add",
        "-:" => "take away",
        "*:" => "multiply",
        "/:" => "divide",
        "==" => "the same as",
        "!=" => "not the same as",
        "<" => "less than",
        ">" => "more than",
        "<=" => "at most",
        ">=" => "at least",
        _ => "",
    }
}

/// The choices a slot's box offers, each with the value it puts there: the
/// variables that fit, then the type's own.
pub(super) fn choices(view: &View<'_>, node: &Node, slot: &Slot) -> Vec<(Choice, Value)> {
    let ty = view.slot_type(node, slot);
    let plain = |label: &str, value: Value| {
        (
            Choice {
                label: label.to_string(),
                ..Choice::default()
            },
            value,
        )
    };
    let text = |t: &str| Value::Text(t.to_string());
    let mut found = Vec::new();
    match ty.kind {
        _ if ty.many => {
            if slot.optional {
                found.push(plain("All", text("")));
            }
            if ty.kind == Kind::Whole {
                for n in 1..=16 {
                    let name = view
                        .options(&Type::choice("Layers"))
                        .get(n - 1)
                        .cloned()
                        .unwrap_or_else(|| format!("Layer {n}"));
                    found.push(plain(&name, Value::Numbers(vec![n as f64])));
                }
            }
        }
        Kind::Entity => {
            if slot.start.text() == "the first one" {
                found.push(plain("The first one", text("the first one")));
            }
            found.push(plain("Itself", text("itself")));
            if slot.optional || slot.start.text() == "nothing" {
                found.push(plain("Nothing", text("nothing")));
            }
        }
        Kind::Place => {
            found.push(plain(no_place(node, slot), text("")));
            found.push(plain("A place typed in", Value::Numbers(vec![0.0, 0.0])));
        }
        Kind::Bool => {
            found.push(plain("True", Value::Bool(true)));
            found.push(plain("False", Value::Bool(false)));
        }
        Kind::Choice => {
            if slot.optional || slot.key == "while" {
                let Held::Choice(_, hint) = choice_held(slot, "") else {
                    return found;
                };
                found.push(plain(hint, text("")));
            }
            for option in view.options(&ty) {
                let mut row = plain(&option, text(&option));
                if is_sign(slot) {
                    row.0.detail = sign_words(&option).to_string();
                }
                found.push(row);
            }
        }
        _ => {}
    }
    if !slot.typed {
        let taken = view.inside.map(|o| o.takes.as_slice()).unwrap_or_default();
        for variable in taken.iter().chain(&view.flow.variables) {
            if variable.typed().fits(&ty) {
                found.push((
                    Choice {
                        label: variable.name.clone(),
                        detail: "variable".to_string(),
                        dot: Some(type_ink(&variable.typed())),
                    },
                    Value::Text(format!("${}", variable.name)),
                ));
            }
        }
    }
    found
}

/// A slot's box given `given`: the value to keep.
pub(super) fn value_given(
    view: &View<'_>,
    node: &Node,
    slot: &Slot,
    given: &Given,
) -> Option<Value> {
    let ty = view.slot_type(node, slot);
    Some(match given {
        Given::Words(words) => Value::Text(words.clone()),
        Given::Number(n) if ty.kind == Kind::Whole => Value::Int(n.round() as i64),
        Given::Number(n) if ty.is_open() && n.fract() == 0.0 => Value::Int(*n as i64),
        Given::Number(n) => Value::Float(*n),
        Given::Tick(on) => Value::Bool(*on),
        Given::Colour(rgba) => Value::Numbers(rgba.iter().map(|c| f64::from(*c)).collect()),
        Given::Place(xy) => Value::Numbers(xy.to_vec()),
        Given::Pick(n) => {
            let picked = choices(view, node, slot).into_iter().nth(*n)?.1;
            // In a list of layers, a pick puts one in or takes it out.
            match (picked, view.value(node, slot)) {
                (Value::Numbers(one), Value::Numbers(mut all)) if ty.many => {
                    let n = one.first().copied()?;
                    if all.contains(&n) {
                        all.retain(|a| *a != n);
                    } else {
                        all.push(n);
                        all.sort_by(f64::total_cmp);
                    }
                    Value::Numbers(all)
                }
                (picked, _) => picked,
            }
        }
    })
}

/// Whether a line may go from `from` (a slot out) to `to` (a slot in).
pub(super) fn fits(view: &View<'_>, shown: &Shown, from: End, to: End) -> bool {
    let page = view.page();
    let (Some(a), Some(b)) = (page.nodes.get(from.node), page.nodes.get(to.node)) else {
        return false;
    };
    match (shown.port(from), shown.port(to)) {
        (Some(Port::Line(_)), Some(Port::Line(_))) => true,
        (Some(Port::Value(answer)), Some(Port::Value(slot))) => {
            let Some(slot) = view.slot(b, slot).filter(|s| !s.typed) else {
                return false;
            };
            view.answer_type(a, answer).fits(&view.slot_type(b, &slot))
                || (slot.ty.kind == Kind::Choice
                    && slot.ty.of.is_empty()
                    && view.answer_type(a, answer).kind == Kind::Choice)
        }
        _ => false,
    }
}

/// Joins two ends of the page's nodes.
pub(super) fn join(page: &mut Page, shown: &Shown, from: End, to: End) {
    let id = |n: usize| page.nodes.get(n).map(|n| n.id.clone());
    let (Some(a), Some(b)) = (id(from.node), id(to.node)) else {
        return;
    };
    match (shown.port(from), shown.port(to)) {
        (Some(Port::Line(way)), Some(Port::Line(_))) => page.join(&format!("{a}.{way}"), &b),
        (Some(Port::Value(answer)), Some(Port::Value(slot))) => {
            page.join(&format!("{a}.{answer}"), &format!("{b}.{slot}"));
        }
        _ => {}
    }
}

/// The slot of `node` a line from `end` goes to when it's let go on the
/// node itself, or of a node just made: the first that fits, one nothing is
/// joined to before one taken, and one on the node before one waiting in
/// Properties.
pub(super) fn port_for(view: &View<'_>, shown: &Shown, end: End, node: &Node) -> Option<Port> {
    let page = view.page();
    let other = page.nodes.get(end.node)?;
    let row = view.row(node)?;
    match (shown.port(end)?, end.side) {
        (Port::Line(_), Side::Out) => row.takes_line.then(|| Port::Line(String::new())),
        (Port::Line(_), Side::In) => {
            let ways = view.ways(node);
            let free = ways
                .iter()
                .find(|w| page.out_of(&node.id, &w.key).is_none());
            free.or(ways.first()).map(|w| Port::Line(w.key.clone()))
        }
        (Port::Value(answer), Side::Out) => {
            let ty = view.answer_type(other, answer);
            let mut slots: Vec<(u8, Slot)> = view
                .slots(node)
                .into_iter()
                .filter(|s| !s.typed)
                .map(|s| (fit(view, node, &s, &ty), s))
                .filter(|(how, _)| *how < 9)
                .collect();
            slots.sort_by_key(|(how, s)| {
                let taken = page.into_slot(&node.id, &s.key).is_some();
                (taken, !view.shows(node, s), *how)
            });
            slots.into_iter().next().map(|(_, s)| Port::Value(s.key))
        }
        (Port::Value(slot), Side::In) => {
            let slot = view.slot(other, slot)?;
            let ty = view.slot_type(other, &slot);
            view.answers(node)
                .into_iter()
                .filter(|a| view.answer_type(node, &a.key).fits(&ty))
                .min_by_key(|a| (view.answer_type(node, &a.key).kind != ty.kind, a.rare))
                .map(|a| Port::Value(a.key))
        }
    }
}

/// How well a value of `ty` fits a slot: 0 for its very type, 9 for not at
/// all.
fn fit(view: &View<'_>, node: &Node, slot: &Slot, ty: &Type) -> u8 {
    let takes = view.slot_type(node, slot);
    if !ty.fits(&takes) {
        9
    } else if takes.kind == ty.kind {
        0
    } else if takes.is_open() {
        1
    } else if takes.kind == Kind::Words {
        3
    } else {
        2
    }
}

/// Joins the line in hand from `end` to node `n`, or to nothing when none of
/// its slots fits: whether it was joined.
pub(super) fn join_onto(
    flow: &mut Flow,
    inside: Option<&str>,
    known: &game::flow::shape::Known,
    shown: &Shown,
    end: End,
    id: &str,
) -> bool {
    let view = View::inside(flow, inside, known);
    let Some(node) = view.page().node(id) else {
        return false;
    };
    let Some(port) = port_for(&view, shown, end, node) else {
        return false;
    };
    let Some(own) = view.page().nodes.get(end.node).map(|n| n.id.clone()) else {
        return false;
    };
    let Some(at) = shown.port(end) else {
        return false;
    };
    let name = |id: &str, port: &Port, to_line: bool| match port {
        Port::Line(_) if to_line => id.to_string(),
        Port::Line(key) | Port::Value(key) => format!("{id}.{key}"),
    };
    let (from, to) = if end.side == Side::Out {
        (name(&own, at, false), name(id, &port, true))
    } else {
        (name(id, &port, false), name(&own, at, true))
    };
    flow.page_in_mut(inside).join(&from, &to);
    true
}

/// What the menu of nodes makes, when picked.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Made {
    /// A node of the list, about something or about nothing yet.
    Node(Box<Node>),
    /// A new state, named first.
    NewState,
    /// A note round what's picked, or an empty one.
    Note,
}

/// Everything the menu offers on the page, or only what the line in hand
/// from `loose` can join.
pub(super) fn offers(view: &View<'_>, shown: &Shown, loose: Option<End>) -> Vec<(Made, Offer)> {
    let mut found: Vec<(Made, Offer)> = Vec::new();
    let mut add = |node: Node, label: String, group: &str, tint: Color32, icon: Option<Icon>| {
        if let Some(end) = loose
            && port_for(view, shown, end, &node).is_none()
        {
            return;
        }
        found.push((
            Made::Node(Box::new(node)),
            Offer {
                label,
                detail: String::new(),
                group: group.to_string(),
                icon,
                tint: Some(tint),
            },
        ));
    };
    // What this flow is about comes first, outside every group.
    let in_line = loose.is_some_and(|end| matches!(shown.port(end), Some(Port::Line(_))));
    let value_out = loose
        .filter(|end| end.side == Side::Out)
        .is_some_and(|_| !in_line);
    for (key, label) in common(loose.is_some(), in_line, value_out) {
        if let Some(row) = list::find(key) {
            add(
                plain(key),
                label.unwrap_or(&row.name).to_string(),
                "",
                job_ink(row.job),
                icon_of(&row.icon),
            );
        }
    }
    let taken = view.inside.map(|o| o.takes.as_slice()).unwrap_or_default();
    for variable in taken.iter().chain(&view.flow.variables) {
        let tint = type_ink(&variable.typed());
        add(
            about("get", &variable.name),
            variable.name.clone(),
            "Variables",
            tint,
            None,
        );
    }
    for variable in view.flow.variables.iter().filter(|v| !v.fixed) {
        let tint = type_ink(&variable.typed());
        add(
            about("set", &variable.name),
            format!("Set {}", variable.name),
            "Variables",
            tint,
            None,
        );
    }
    for state in &view.flow.states {
        add(
            about("state", state),
            state.clone(),
            "States",
            head::STATE,
            Some(Icon::State),
        );
    }
    let in_own = view.inside.is_some();
    for event in &view.flow.events {
        add(
            about("send", &event.name),
            format!("Send {}", event.name),
            "Your own events",
            head::STARTS,
            Some(Icon::Send),
        );
        // Nothing starts by itself inside a node of the flow's own.
        if in_own {
            continue;
        }
        add(
            about("hear", &event.name),
            format!("Hear {}", event.name),
            "Your own events",
            head::STARTS,
            Some(Icon::Bell),
        );
    }
    for own in &view.flow.own {
        if view.inside.is_some_and(|i| i.name == own.name) {
            continue;
        }
        add(
            about("own", &own.name),
            own.name.clone(),
            "Your nodes",
            head::OWN,
            Some(Icon::Star),
        );
    }
    for module in &view.known.modules {
        let node = Node {
            module: module.name.clone(),
            file: module.file.clone(),
            fields: fields_kept(&module.fields),
            ..plain("module")
        };
        add(
            node,
            module.name.clone(),
            "Other modules",
            head::VALUE,
            None,
        );
        for (name, ty) in &module.fields {
            let node = Node {
                of: name.clone(),
                module: module.name.clone(),
                file: module.file.clone(),
                fields: fields_kept(&module.fields),
                ..plain("setModule")
            };
            add(
                node,
                format!("Set {}'s {name}", module.name),
                "Other modules",
                type_ink(ty),
                None,
            );
        }
        for event in module.events.iter().filter(|_| !in_own) {
            let node = Node {
                module: module.name.clone(),
                file: module.file.clone(),
                ..about("hear", event)
            };
            add(
                node,
                format!("Hear {}'s {event}", module.name),
                "Other modules",
                head::STARTS,
                Some(Icon::Bell),
            );
        }
    }
    for (name, columns) in &view.known.tables {
        let node = Node {
            module: name.clone(),
            fields: fields_kept(columns),
            ..plain("tableRow")
        };
        add(
            node,
            name.clone(),
            "Data tables",
            head::VALUE,
            Some(Icon::Table),
        );
    }
    for row in list::rows().iter().filter(|r| !r.hidden) {
        if in_own && row.is_start() {
            continue;
        }
        let group = if row.job == Job::Values || row.job == Job::Ops || row.job == Job::Starts {
            row.menu.as_str()
        } else {
            row.job.name()
        };
        add(
            plain(&row.key),
            row.name.clone(),
            group,
            job_ink(row.job),
            icon_of(&row.icon),
        );
    }
    let state_fits = loose.is_none_or(|end| in_line && end.side == Side::Out);
    if state_fits {
        found.push((
            Made::NewState,
            Offer {
                label: "New state…".to_string(),
                group: "States".to_string(),
                icon: Some(Icon::State),
                tint: Some(head::STATE),
                ..Offer::default()
            },
        ));
    }
    if loose.is_none() {
        found.push((
            Made::Note,
            Offer {
                label: "Note".to_string(),
                icon: Some(Icon::ColliderBox),
                tint: Some(head::OPERATOR),
                ..Offer::default()
            },
        ));
    }
    found
}

/// The nodes used most, listed at once: for a page, for a line, for a value.
fn common(loose: bool, line: bool, value: bool) -> &'static [(&'static str, Option<&'static str>)] {
    match (loose, line, value) {
        (false, ..) => &[
            ("begin", None),
            ("input", None),
            ("update", None),
            ("is", None),
            ("print", None),
        ],
        (true, true, _) => &[
            ("is", None),
            ("when", None),
            ("wait", None),
            ("playSound", None),
            ("move", None),
            ("print", None),
        ],
        (true, false, true) => &[
            ("is", None),
            ("when", None),
            ("check", None),
            ("add", None),
            ("print", None),
        ],
        _ => &[("add", None), ("randomWhole", None)],
    }
}

/// A module's fields as a node keeps them.
fn fields_kept(fields: &[(String, Type)]) -> Vec<String> {
    fields
        .iter()
        .map(|(name, ty)| format!("{name}|{}", ty.write()))
        .collect()
}

/// A node of a kind, nothing set on it.
pub(super) fn plain(kind: &str) -> Node {
    Node {
        kind: kind.to_string(),
        ..Node::default()
    }
}

/// A node about a variable, a state, an event or one of the flow's own.
pub(super) fn about(kind: &str, of: &str) -> Node {
    Node {
        of: of.to_string(),
        ..plain(kind)
    }
}

/// The first line of the menu: what the line in hand is.
pub(super) fn offers_say(view: &View<'_>, shown: &Shown, loose: Option<End>) -> String {
    let Some(end) = loose else {
        return String::new();
    };
    let Some(node) = view.page().nodes.get(end.node) else {
        return String::new();
    };
    match (shown.port(end), end.side) {
        (Some(Port::Value(answer)), Side::Out) => {
            format!("Takes {}", with_a(&view.answer_type(node, answer)))
        }
        (Some(Port::Value(slot)), Side::In) => view.slot(node, slot).map_or(String::new(), |s| {
            format!("Gives {}", with_a(&view.slot_type(node, &s)))
        }),
        (Some(Port::Line(_)), Side::Out) => "What runs next".to_string(),
        (Some(Port::Line(_)), Side::In) => "What runs before".to_string(),
        (None, _) => String::new(),
    }
}

/// A type with its article: `a whole number`, `an entity`, `words`.
fn with_a(ty: &Type) -> String {
    let name = ty.name();
    if matches!(name.as_str(), "words" | "anything") {
        name
    } else if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
        format!("an {name}")
    } else {
        format!("a {name}")
    }
}

/// Adds `node` to the page at `at` (its head's left), on the grid and clear
/// of the nodes there; its ID.
pub(super) fn add(page: &mut Page, mut node: Node, at: Pos2) -> String {
    let grid = graph::GRID;
    let mut spot = pos2((at.x / grid).round() * grid, (at.y / grid).round() * grid);
    while page
        .nodes
        .iter()
        .any(|n| (n.x - spot.x).abs() < grid * 2.0 && (n.y - spot.y).abs() < grid * 2.0)
    {
        spot += Vec2::splat(grid * 2.0);
    }
    node.id = page.free_id();
    node.x = spot.x;
    node.y = spot.y;
    let id = node.id.clone();
    page.nodes.push(node);
    id
}
