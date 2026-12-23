//! Cascade Flow (Milestone 6): game code made by joining nodes on a page.
//! A flow is a file (`Slime.cflow`, TOML) of nodes and the lines between
//! them, turned into a Cas module of the flow's name ([`to_cas`]) that's
//! loaded with the game's other code.
//!
//! - [`list`] is the one list of nodes: what each is called, its slots, and
//!   the Cas it becomes. The menu, the page and the Cas all read it.
//! - [`shape`] is what one node on a page looks like: its slots, answers and
//!   ways out, with those that follow what it's about (a variable, a list's
//!   choices).
//! - [`to_cas`] turns a flow into Cas, saying which node each line is from.
//! - [`project`] does it for all of a game's flows at once.

pub mod gather;
pub mod list;
pub mod naming;
pub mod project;
pub mod shape;
pub mod to_cas;
pub mod types;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The extension of a flow's file.
pub const EXTENSION: &str = "cflow";
/// The largest flow file read, in bytes.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// The most nodes a page has.
pub const MOST_NODES: usize = 5_000;
/// The longest words kept in a node, in characters.
pub const LONGEST_TEXT: usize = 10_000;

/// A value typed or chosen in a slot's box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    /// True or false.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A number.
    Float(f64),
    /// A place's two, a colour's four, or a list of layers.
    Numbers(Vec<f64>),
    /// Words, a choice's option, an entity (`itself`, `nothing`), or a
    /// variable picked in the box (`$damage`).
    Text(String),
}

impl Value {
    /// Its words, or empty for any other kind.
    pub fn text(&self) -> &str {
        match self {
            Value::Text(t) => t,
            _ => "",
        }
    }

    /// The variable picked in the box, if one is.
    pub fn variable(&self) -> Option<&str> {
        self.text().strip_prefix('$')
    }

    /// Its number, if it is one.
    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// A variable of a flow, or something a node of its own takes in or gives
/// back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    /// Its name, as Cas has it.
    pub name: String,
    /// Its type, as [`types::Type`] writes it (`whole`, `entity[]`).
    #[serde(rename = "type")]
    pub ty: String,
    /// What it starts as; none for the type's own start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Value>,
    /// Kept to this flow: no setting on an entity, and no other code sees it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub private: bool,
    /// Never changes.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fixed: bool,
    /// The lowest and highest its setting offers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 2]>,
    /// What it's for, shown beside its setting.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tip: String,
}

impl Variable {
    /// A new variable of this type, as made.
    pub fn new(name: &str, ty: &str) -> Self {
        Self {
            name: name.to_string(),
            ty: ty.to_string(),
            start: None,
            private: false,
            fixed: false,
            range: None,
            tip: String::new(),
        }
    }

    /// Its type; whole numbers when it's one this Cascade doesn't know.
    pub fn typed(&self) -> types::Type {
        types::Type::read(&self.ty).unwrap_or(types::Type::one(types::Kind::Whole))
    }
}

/// An event of the flow's own.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Event {
    /// Its name.
    pub name: String,
}

/// A list of choices made in the flow (`Tool`: Hoe, Seeds, Can).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Choices {
    /// Its name.
    pub name: String,
    /// Its options, in order.
    #[serde(default)]
    pub options: Vec<String>,
}

/// A node on a page.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Node {
    /// Its ID, unique on its page: a letter, then letters and digits.
    pub id: String,
    /// Which node it is: a key in [`list`].
    pub kind: String,
    /// Where it sits on the page.
    #[serde(default)]
    pub x: f32,
    /// Where it sits on the page.
    #[serde(default)]
    pub y: f32,
    /// What it's about: a variable, state, event, one of the flow's own
    /// nodes, or another module's variable.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub of: String,
    /// The module it's about, for one from another file, or a table's state.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub module: String,
    /// That module's file, as Cas imports it (`code/farmer`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
    /// What that module's variables, or the table's columns, were when last
    /// seen: each `name|type`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<String>,
    /// What's in its slots' boxes, by slot.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, Value>,
    /// Slots from Properties put on the node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<String>,
    /// How many slots, or questions, it has grown by.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: usize,
    /// Turned off: the line goes past it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
    /// Folded: only what's joined shows.
    #[serde(default, skip_serializing_if = "is_false")]
    pub folded: bool,
    /// The maker's own words about it, shown above it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// A line between two nodes.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Wire {
    /// Where it leaves: a node and its way out or answer (`n1.next`).
    pub from: String,
    /// Where it goes: a node (`n2`, what runs next), or its slot
    /// (`n2.sound`, a value).
    pub to: String,
    /// Where it bends, in the page's units.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bends: Vec<[f32; 2]>,
}

impl Wire {
    /// The node it leaves and the way out or answer.
    pub fn leaves(&self) -> (&str, &str) {
        self.from.split_once('.').unwrap_or((&self.from, ""))
    }

    /// The node it goes to, and the slot, if it carries a value.
    pub fn goes(&self) -> (&str, Option<&str>) {
        match self.to.split_once('.') {
            Some((node, slot)) => (node, Some(slot)),
            None => (&self.to, None),
        }
    }

    /// Whether it's what runs next, not a value.
    pub fn is_next(&self) -> bool {
        !self.to.contains('.')
    }
}

/// A frame with a title round some nodes. It changes nothing in the game.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Frame {
    /// Its title.
    #[serde(default)]
    pub title: String,
    /// Its left edge.
    pub x: f32,
    /// Its top.
    pub y: f32,
    /// How wide it is.
    pub w: f32,
    /// How tall it is.
    pub h: f32,
}

/// A page of nodes: the flow's own, or one inside a node of its own.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Page {
    /// Its nodes.
    #[serde(default, rename = "node", skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<Node>,
    /// The lines between them.
    #[serde(default, rename = "wire", skip_serializing_if = "Vec::is_empty")]
    pub wires: Vec<Wire>,
    /// Its notes.
    #[serde(default, rename = "note", skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<Frame>,
}

impl Page {
    /// The node with this ID.
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// The node with this ID, to change.
    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    /// The line into a slot, by its place in the list.
    pub fn into_slot(&self, node: &str, slot: &str) -> Option<usize> {
        self.wires
            .iter()
            .position(|w| w.goes() == (node, Some(slot)))
    }

    /// The line out of a node's way, by its place in the list.
    pub fn out_of(&self, node: &str, way: &str) -> Option<usize> {
        self.wires
            .iter()
            .position(|w| w.is_next() && w.leaves() == (node, way))
    }

    /// An ID no node here has.
    pub fn free_id(&self) -> String {
        (1..)
            .map(|n| format!("n{n}"))
            .find(|id| self.node(id).is_none())
            .unwrap_or_default()
    }

    /// Joins `from` (`n1.next`) to `to` (`n2`, or `n2.sound`), taking away
    /// the line it takes the place of: a way out leads one way, and a slot
    /// takes one value.
    pub fn join(&mut self, from: &str, to: &str) {
        let wire = Wire {
            from: from.to_string(),
            to: to.to_string(),
            bends: Vec::new(),
        };
        let next = wire.is_next();
        self.wires.retain(|w| {
            if next {
                !(w.is_next() && w.from == wire.from)
            } else {
                w.to != wire.to
            }
        });
        self.wires.push(wire);
    }

    /// Takes nodes away, with the lines to and from them.
    pub fn remove(&mut self, ids: &[String]) {
        self.nodes.retain(|n| !ids.contains(&n.id));
        self.wires
            .retain(|w| !ids.iter().any(|id| w.leaves().0 == id || w.goes().0 == id));
    }
}

/// A node of the flow's own, made once and used anywhere in it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Own {
    /// Its name.
    pub name: String,
    /// What it takes in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<Variable>,
    /// What it gives back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gives: Vec<Variable>,
    /// What's inside it.
    #[serde(flatten)]
    pub page: Page,
}

/// A flow.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Flow {
    /// What it does, in a line.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub says: String,
    /// The state it starts in: the first, when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub start: String,
    /// Its states, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<String>,
    /// Its variables.
    #[serde(default, rename = "variable", skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<Variable>,
    /// Its events.
    #[serde(default, rename = "event", skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Event>,
    /// Its lists of choices.
    #[serde(default, rename = "choices", skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choices>,
    /// Its page.
    #[serde(flatten)]
    pub page: Page,
    /// Its own nodes.
    #[serde(default, rename = "own", skip_serializing_if = "Vec::is_empty")]
    pub own: Vec<Own>,
}

impl Flow {
    /// Calls the module `was` by its new name `now` in the nodes about it.
    /// Whether any changed.
    pub fn rename_module(&mut self, was: &str, now: &str) -> bool {
        let mut changed = false;
        let pages = std::iter::once(&mut self.page).chain(self.own.iter_mut().map(|o| &mut o.page));
        for node in pages.flat_map(|p| &mut p.nodes) {
            if node.module == was {
                node.module = now.to_string();
                changed = true;
            }
            for key in ["only", "module"] {
                if let Some(Value::Text(text)) = node.values.get_mut(key)
                    && text == was
                {
                    *text = now.to_string();
                    changed = true;
                }
            }
        }
        changed
    }

    /// The variable called `name`.
    pub fn variable(&self, name: &str) -> Option<&Variable> {
        self.variables.iter().find(|v| v.name == name)
    }

    /// Its own node called `name`.
    pub fn own_node(&self, name: &str) -> Option<&Own> {
        self.own.iter().find(|o| o.name == name)
    }

    /// The state it starts in.
    pub fn first_state(&self) -> Option<&str> {
        self.states
            .iter()
            .find(|s| **s == self.start)
            .or(self.states.first())
            .map(String::as_str)
    }

    /// The page inside the own node `inside`, or the flow's own.
    pub fn page_in(&self, inside: Option<&str>) -> &Page {
        inside
            .and_then(|name| self.own_node(name))
            .map_or(&self.page, |o| &o.page)
    }

    /// As [`Flow::page_in`], to change.
    pub fn page_in_mut(&mut self, inside: Option<&str>) -> &mut Page {
        let at = inside.and_then(|name| self.own.iter().position(|o| o.name == name));
        match at {
            Some(at) => &mut self.own[at].page,
            None => &mut self.page,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct File {
    format: u32,
    #[serde(flatten)]
    flow: Flow,
}

const FORMAT: u32 = 1;

/// Why a flow's file couldn't be read, in plain words.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowError(pub String);

impl std::fmt::Display for FlowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether `id` can be a node's ID: a letter, then letters, digits and `_`.
fn usable_id(id: &str) -> bool {
    id.len() <= 64
        && id.starts_with(|c: char| c.is_ascii_alphabetic())
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether `name` can be a variable's, state's, event's or own node's name:
/// one Cas can use, and not one of its own words.
pub fn usable_name(name: &str) -> bool {
    usable_id(name) && !cas::words::is_reserved(name) && !cas::words::is_cas_word(name)
}

fn check_page(page: &Page) -> Result<(), FlowError> {
    if page.nodes.len() > MOST_NODES {
        return Err(FlowError(format!(
            "it has more than {MOST_NODES} nodes on a page"
        )));
    }
    let mut seen = std::collections::BTreeSet::new();
    for node in &page.nodes {
        if !usable_id(&node.id) || !seen.insert(node.id.as_str()) {
            return Err(FlowError(format!(
                "\"{}\" can't be a node's ID, or two nodes have it",
                node.id
            )));
        }
        let long = |v: &Value| v.text().chars().count() > LONGEST_TEXT;
        if node.values.values().any(long) || node.more > 32 {
            return Err(FlowError(format!("{} holds too much", node.id)));
        }
        if !node.x.is_finite() || !node.y.is_finite() {
            return Err(FlowError(format!("{} isn't anywhere on the page", node.id)));
        }
    }
    Ok(())
}

/// A flow's file's text, refused in plain words when damaged. Lines to
/// nodes that aren't there are left out.
pub fn read(text: &str) -> Result<Flow, FlowError> {
    if text.len() > MAX_BYTES {
        return Err(FlowError("it's too big to be a flow".to_string()));
    }
    let file: File = toml::from_str(text)
        .map_err(|why| FlowError(format!("it's damaged: {}", why.message())))?;
    if file.format > FORMAT {
        return Err(FlowError(
            "it was made by a newer Cascade Engine".to_string(),
        ));
    }
    let mut flow = file.flow;
    check_page(&flow.page)?;
    for own in &flow.own {
        check_page(&own.page)?;
    }
    let tidy = |page: &mut Page| {
        let ids: std::collections::BTreeSet<String> =
            page.nodes.iter().map(|n| n.id.clone()).collect();
        page.wires
            .retain(|w| ids.contains(w.leaves().0) && ids.contains(w.goes().0));
    };
    tidy(&mut flow.page);
    for own in &mut flow.own {
        tidy(&mut own.page);
    }
    Ok(flow)
}

/// The text of a flow's file.
pub fn write(flow: &Flow) -> String {
    toml::to_string(&File {
        format: FORMAT,
        flow: flow.clone(),
    })
    .unwrap_or_default()
}

/// A new flow, as New flow makes it: Begin play, ready to join.
pub fn starter() -> Flow {
    Flow {
        page: Page {
            nodes: vec![Node {
                id: "n1".to_string(),
                kind: "begin".to_string(),
                x: 64.0,
                y: 64.0,
                ..Node::default()
            }],
            ..Page::default()
        },
        ..Flow::default()
    }
}

/// Does `work` with room for the longest lines a page can have, which are
/// followed node after node: more than a thread has of its own.
#[allow(
    clippy::expect_used,
    reason = "without memory for a thread nothing else works either"
)]
fn with_room<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    const ROOM: usize = 256 * 1024 * 1024;
    std::thread::scope(|scope| {
        let there = std::thread::Builder::new()
            .stack_size(ROOM)
            .spawn_scoped(scope, work)
            .expect("a thread to follow a flow's lines on");
        match there.join() {
            Ok(done) => done,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

#[cfg(test)]
mod tests;
