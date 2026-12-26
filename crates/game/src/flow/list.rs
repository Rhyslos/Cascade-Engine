//! The one list of nodes (`nodes.toml`): every node Cascade Flow has, each
//! once. A node made any other way would look or act differently from the
//! rest, so there is no other way.

use super::Value;
use super::types::{Kind, Type};
use serde::Deserialize;
use std::sync::OnceLock;

/// What a node does, which is its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Job {
    /// Starts a line, or ends it.
    Starts,
    /// Chooses where a line goes, and when.
    Chooses,
    /// A state.
    States,
    /// Acts on entities.
    Entities,
    /// Changes what the player sees.
    See,
    /// Tiles, levels, and the game as a whole.
    World,
    /// Sound and music.
    Sound,
    /// Gives a value, or sets a variable.
    Values,
    /// Works something out.
    Ops,
    /// One of the flow's own.
    Own,
}

impl Job {
    /// Every job, in the menu's order.
    pub const ALL: [(Job, &'static str, &'static str); 10] = [
        (Job::Starts, "starts", "Start"),
        (Job::Chooses, "chooses", "Choose"),
        (Job::States, "states", "States"),
        (Job::Entities, "entities", "Entities"),
        (Job::See, "see", "What you see"),
        (Job::World, "world", "The world"),
        (Job::Sound, "sound", "Sound"),
        (Job::Values, "values", "Values"),
        (Job::Ops, "ops", "Maths, words and lists"),
        (Job::Own, "own", "Your nodes"),
    ];

    fn read(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n, _)| *n == name).map(|j| j.0)
    }

    /// What it's called in the menu.
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(j, _, _)| *j == self)
            .map_or("", |j| j.2)
    }
}

/// A slot on a node's left: a value it takes.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    /// Its name in the file.
    pub key: String,
    /// What's written beside it.
    pub label: String,
    /// What it takes.
    pub ty: Type,
    /// What its box starts with.
    pub start: Value,
    /// Waits in Properties until it's wanted.
    pub rare: bool,
    /// Nothing can be typed: a line has to be joined.
    pub needed: bool,
    /// No line can be joined: it's typed or chosen.
    pub typed: bool,
    /// May be left empty.
    pub optional: bool,
}

/// An answer on a node's right.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// Its name in the file.
    pub key: String,
    /// What's written beside it.
    pub label: String,
    /// What it gives.
    pub ty: Type,
    /// The Cas that gives it, for one that's worked out.
    pub cas: String,
    /// Waits in Properties until it's wanted.
    pub rare: bool,
    /// Never shown: what an event carries that its other answers are read
    /// from.
    pub hidden: bool,
}

/// A way out: where a white line leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    /// Its name in the file.
    pub key: String,
    /// What's written beside it; empty for a plain next, in the node's top.
    pub label: String,
}

/// A node in the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Its name in files.
    pub key: String,
    /// Its name on the page.
    pub name: String,
    /// What it does.
    pub job: Job,
    /// Its place in the menu, inside its job.
    pub menu: String,
    /// The picture in its top; empty for none.
    pub icon: String,
    /// What it does, in a sentence or two.
    pub says: String,
    /// Its slots.
    pub slots: Vec<Slot>,
    /// Its answers.
    pub answers: Vec<Answer>,
    /// Its ways out.
    pub ways: Vec<Way>,
    /// Whether a white line goes into it.
    pub takes_line: bool,
    /// The Cas it runs.
    pub cas: String,
    /// Other Cas it runs when a slot is filled in: the slot, and the Cas.
    pub cas_with: Option<(String, String)>,
    /// What it sets: each the Cas, and the slot with its new value.
    pub sets: Vec<(String, String)>,
    /// The event that starts it.
    pub link: String,
    /// The one call its answers are read from.
    pub call: String,
    /// Other Cas for its one answer when a slot is filled in.
    pub value_with: Option<(String, String)>,
    /// The sign it works out with, for an operator.
    pub sign: String,
    /// Whether the small + gives it another slot.
    pub grows: bool,
    /// Never in the menu by itself: it's made from a variable, a state, an
    /// event or another module.
    pub hidden: bool,
}

impl Row {
    /// Whether it only gives a value: no white lines at all.
    pub fn is_value(&self) -> bool {
        !self.takes_line && self.ways.is_empty()
    }

    /// Whether it starts a line.
    pub fn is_start(&self) -> bool {
        !self.takes_line && !self.ways.is_empty()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    key: String,
    name: String,
    job: String,
    menu: String,
    #[serde(default)]
    icon: String,
    says: String,
    #[serde(default, rename = "in")]
    slots: Vec<String>,
    #[serde(default)]
    out: Vec<String>,
    #[serde(default)]
    value: Vec<String>,
    #[serde(default)]
    ways: Vec<String>,
    #[serde(default)]
    who: bool,
    #[serde(default)]
    map: bool,
    next: Option<bool>,
    #[serde(default)]
    cas: String,
    cas_with: Option<(String, String)>,
    #[serde(default)]
    set: Vec<String>,
    #[serde(default)]
    twin: String,
    #[serde(default)]
    read: String,
    #[serde(default)]
    link: String,
    #[serde(default)]
    call: String,
    value_with: Option<(String, String)>,
    #[serde(default)]
    sign: String,
    #[serde(default)]
    grows: bool,
    #[serde(default)]
    hidden: bool,
}

#[derive(Deserialize)]
struct RawList {
    node: Vec<Raw>,
}

/// A slot's start as the list writes it.
fn start(text: &str, ty: &Type) -> Value {
    let numbers = || {
        text.split(',')
            .filter_map(|n| n.trim().parse::<f64>().ok())
            .collect::<Vec<_>>()
    };
    if ty.many {
        return if text.is_empty() {
            Value::Text(String::new())
        } else {
            Value::Numbers(numbers())
        };
    }
    match ty.kind {
        Kind::Whole => Value::Int(text.parse().unwrap_or(0)),
        Kind::Number => Value::Float(text.parse().unwrap_or(0.0)),
        Kind::Place | Kind::Colour if text.contains(',') => Value::Numbers(numbers()),
        Kind::Any if text == "true" => Value::Bool(true),
        Kind::Any => match text.parse() {
            Ok(n) => Value::Int(n),
            Err(_) => Value::Text(text.to_string()),
        },
        Kind::Bool => match text {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ => Value::Text(String::new()),
        },
        _ => Value::Text(text.to_string()),
    }
}

fn slot(text: &str) -> Slot {
    let mut parts = text.split('|').map(str::trim);
    let mut next = || parts.next().unwrap_or_default().to_string();
    let (key, label, ty, first, flags) = (next(), next(), next(), next(), next());
    let ty = Type::read(&ty).unwrap_or(Type::one(Kind::Any));
    let has = |flag: &str| flags.split(',').any(|f| f == flag);
    Slot {
        start: start(&first, &ty),
        rare: has("rare"),
        needed: has("needed"),
        typed: has("typed"),
        optional: has("optional"),
        key,
        label,
        ty,
    }
}

fn answer(text: &str) -> Answer {
    // The Cas may have `|` in it, so only the first three are split off.
    let mut parts = text.splitn(4, '|');
    let mut next = || parts.next().unwrap_or_default().to_string();
    let (key, label, ty, rest) = (next(), next(), next(), next());
    let hidden = rest == "|hidden";
    let (cas, rare) = match rest.strip_suffix(if hidden { "|hidden" } else { "|rare" }) {
        Some(cas) => (cas.to_string(), true),
        None => (rest, false),
    };
    Answer {
        ty: Type::read(&ty).unwrap_or(Type::one(Kind::Any)),
        key,
        label,
        cas,
        rare,
        hidden,
    }
}

fn row(raw: Raw) -> Vec<Row> {
    let job = Job::read(&raw.job).unwrap_or(Job::Values);
    let mut slots: Vec<Slot> = Vec::new();
    if raw.who {
        slots.push(slot("who|Who|entity|itself|rare"));
    }
    if raw.map {
        slots.push(slot("map|Map|entity|the first one|rare"));
    }
    slots.extend(raw.slots.iter().map(|s| slot(s)));
    let is_value = !raw.value.is_empty()
        || raw.key == "cellValue"
        || raw.key == "writeWords"
        || !raw.sign.is_empty()
        || matches!(raw.key.as_str(), "get" | "module" | "tableRow");
    let starts = job == Job::Starts && !matches!(raw.key.as_str(), "send" | "end");
    let ways = if !raw.ways.is_empty() {
        raw.ways
            .iter()
            .map(|w| {
                let (key, label) = w.split_once('|').unwrap_or((w, w));
                Way {
                    key: key.to_string(),
                    label: label.to_string(),
                }
            })
            .collect()
    } else if is_value || raw.next == Some(false) || raw.key == "check" {
        Vec::new()
    } else {
        vec![Way {
            key: "next".to_string(),
            label: String::new(),
        }]
    };
    let sets: Vec<(String, String)> = raw
        .set
        .iter()
        .filter_map(|s| s.rsplit_once('='))
        .map(|(cas, slot)| (cas.to_string(), slot.to_string()))
        .collect();
    // A number, a place or a colour can slide to its new value.
    let slides = !sets.is_empty()
        && sets.iter().all(|(_, key)| {
            slots.iter().any(|s| {
                s.key == *key
                    && !s.ty.many
                    && matches!(
                        s.ty.kind,
                        Kind::Whole | Kind::Number | Kind::Place | Kind::Colour
                    )
            })
        });
    if slides {
        slots.push(slot("over|Slide for|number|0.0|rare"));
        slots.push(slot("ease|Ease|choice:Ease|Linear|typed,rare"));
    }
    let answers: Vec<Answer> = raw
        .out
        .iter()
        .chain(&raw.value)
        .map(|o| answer(o))
        .collect();
    let mut rows = vec![Row {
        key: raw.key.clone(),
        name: raw.name.clone(),
        job,
        menu: raw.menu.clone(),
        icon: raw.icon,
        says: raw.says.clone(),
        answers,
        ways,
        takes_line: !is_value && !starts,
        cas: raw.cas,
        cas_with: raw.cas_with,
        sets: sets.clone(),
        link: raw.link,
        call: raw.call,
        value_with: raw.value_with,
        sign: raw.sign,
        grows: raw.grows,
        hidden: raw.hidden,
        slots: slots.clone(),
    }];
    if !raw.twin.is_empty() {
        let given = sets.first().map_or(raw.read, |(cas, _)| cas.clone());
        let ty = slots
            .iter()
            .find(|s| s.key == "to")
            .map_or(Type::one(Kind::Any), |s| s.ty.clone());
        rows.push(Row {
            key: twin_key(&raw.key),
            name: raw.twin,
            job: Job::Values,
            menu: raw.menu,
            icon: String::new(),
            says: format!("What {} sets, as it is now. {}", raw.name, raw.says),
            answers: vec![Answer {
                key: "value".to_string(),
                label: String::new(),
                ty,
                cas: given,
                rare: false,
                hidden: false,
            }],
            ways: Vec::new(),
            takes_line: false,
            cas: String::new(),
            cas_with: None,
            sets: Vec::new(),
            link: String::new(),
            call: String::new(),
            value_with: None,
            sign: String::new(),
            grows: false,
            hidden: false,
            slots: slots.into_iter().filter(|s| s.key == "who").collect(),
        });
    }
    rows
}

/// The key of the node that reads what a Set node sets: `size` for
/// `setSize`.
fn twin_key(key: &str) -> String {
    let rest = key.strip_prefix("set").unwrap_or(key);
    let mut letters = rest.chars();
    letters
        .next()
        .map(|c| c.to_lowercase().collect::<String>() + letters.as_str())
        .unwrap_or_default()
}

/// Every node, in the menu's order.
pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let raw: RawList = match toml::from_str(include_str!("nodes.toml")) {
            Ok(raw) => raw,
            // The list is checked by a test, so it's never damaged.
            Err(_) => RawList { node: Vec::new() },
        };
        raw.node.into_iter().flat_map(row).collect()
    })
}

/// The node with this key.
pub fn find(key: &str) -> Option<&'static Row> {
    rows().iter().find(|r| r.key == key)
}

/// The options of the lists of choices flows have of their own, which are
/// settings of nodes rather than states in the game.
pub fn own_options(of: &str) -> Option<&'static [&'static str]> {
    Some(match of {
        "FlowPress" => &["Pressed", "Held", "Released"],
        "FlowOften" => &["Every time", "Only once", "When it was empty"],
        "FlowOftenOut" => &["Every time", "Only once", "When it's empty"],
        "FlowSide" => &["Left", "Right", "Above", "Below"],
        "FlowSign" => &["==", "!=", "<", ">", "<=", ">="],
        "FlowSet" => &[":", "+:", "-:", "*:", "/:"],
        "FlowAgain" => &["Run both", "Start over", "Ignore it"],
        "FlowRound" => &["Nearest", "Down", "Up"],
        "Ease" => &["Linear", "In", "Out", "InOut", "Bounce", "Elastic", "Back"],
        _ => return None,
    })
}
