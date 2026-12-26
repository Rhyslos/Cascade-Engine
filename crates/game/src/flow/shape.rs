//! What one node on a page looks like: its row in the list, with the slots,
//! answers and ways out that follow what it's about (a variable's type, a
//! list's choices, a node of the flow's own), and the types things have
//! once they're joined.

use super::list::{self, Answer, Row, Slot, Way};
use super::types::{Kind, Type};
use super::{Flow, Node, Own, Page, Value};
use std::collections::{BTreeMap, BTreeSet};

/// A module of the game's code, as flows see it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KnownModule {
    /// Its name.
    pub name: String,
    /// Its file, as Cas imports it (`code/farmer`).
    pub file: String,
    /// Its variables other code may use, with their types.
    pub fields: Vec<(String, Type)>,
    /// Its own events that carry nothing.
    pub events: Vec<String>,
}

/// What's known of the game a flow is in: its names, and its other code.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Known {
    /// Each list of choices' options, by its name (`Action`).
    pub options: BTreeMap<String, Vec<String>>,
    /// The file each of the game's own lists of choices is in, as Cas
    /// imports it, by the list's name.
    pub lists: BTreeMap<String, String>,
    /// Everything the game's code files make for others, by name.
    pub code: BTreeSet<String>,
    /// The game's modules.
    pub modules: Vec<KnownModule>,
    /// The game's data tables: each one's state (`Item`), and its columns.
    pub tables: Vec<(String, Vec<(String, Type)>)>,
    /// The values tile maps' cells keep, by name.
    pub cells: Vec<(String, Kind)>,
    /// What the screens' buttons are heard as.
    pub buttons: Vec<String>,
    /// What the words of the screens' text boxes are heard as.
    pub boxes: Vec<String>,
    /// Everything the engine's library exports, by name.
    pub library: BTreeSet<String>,
}

impl Known {
    /// What's read from the text of the engine's library: every name it
    /// exports, and its states' options.
    pub fn from_library(library: &str) -> Self {
        let mut known = Self::default();
        for line in library.lines() {
            let Some(rest) = line.strip_prefix("export ") else {
                continue;
            };
            let words: Vec<&str> = rest.split_whitespace().collect();
            let at = usize::from(words.first() == Some(&"single")) + 1;
            let Some(name) = words.get(at) else { continue };
            let name: String = name
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if let Some(list) = rest.strip_prefix("state ")
                && let Some((_, options)) = list.split_once('=')
            {
                known.options.insert(name.clone(), options_in(options));
            }
            known.library.insert(name);
        }
        known
    }

    /// The module called `name`.
    pub fn module(&self, name: &str) -> Option<&KnownModule> {
        self.modules.iter().find(|m| m.name == name)
    }
}

/// The options written in a state's brackets, one inside another as
/// `Outer.Inner`; a group itself isn't one.
fn options_in(text: &str) -> Vec<String> {
    let mut path: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut found = Vec::new();
    let mut took = |path: &[String], word: &mut String| {
        if !word.is_empty() {
            let mut whole = path.to_vec();
            whole.push(std::mem::take(word));
            found.push(whole.join("."));
        }
    };
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' => {
                if depth > 0 {
                    path.push(std::mem::take(&mut word));
                }
                depth += 1;
            }
            ',' => took(&path, &mut word),
            ']' => {
                took(&path, &mut word);
                depth -= 1;
                if depth == 0 {
                    break;
                }
                path.pop();
            }
            c if c.is_alphanumeric() || c == '_' => word.push(c),
            _ => {}
        }
    }
    // The stand-in a list has while the game has none of its own.
    if let [one] = found.as_slice()
        && one.starts_with("No")
        && one.ends_with("Yet")
    {
        return Vec::new();
    }
    found
}

/// A field as a node keeps it: `gold|whole`.
pub fn field(text: &str) -> (String, Type) {
    let (name, ty) = text.split_once('|').unwrap_or((text, "any"));
    (
        name.to_string(),
        Type::read(ty).unwrap_or(Type::one(Kind::Any)),
    )
}

/// The names in braces in a Write words' pattern, each once, in order.
pub fn names_in(pattern: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for piece in pattern.split('{').skip(1) {
        if let Some((name, _)) = piece.split_once('}')
            && !name.is_empty()
            && name.chars().all(|c| c.is_alphanumeric() || c == '_')
            && !names.iter().any(|n| n == name)
        {
            names.push(name.to_string());
        }
    }
    names
}

/// The key of the `n`th question's slot or way (`a`, then `a2`).
pub fn nth(key: &str, n: usize) -> String {
    if n <= 1 {
        key.to_string()
    } else {
        format!("{key}{n}")
    }
}

/// How deep types are followed along lines.
const DEEPEST: usize = 64;

/// The types found so far while following lines, so each is worked out once
/// however many lines come to it.
#[derive(Default)]
struct Followed {
    types: BTreeMap<(String, String), Type>,
    deep: usize,
}

/// Which ends of a page's nodes have lines, found once: for looking at every
/// node of a big page.
#[derive(Debug, Default)]
pub struct Joined<'a> {
    /// The line into each slot, by its place in the page's list.
    into: std::collections::HashMap<(&'a str, &'a str), usize>,
    /// The line out of each way or answer, and the nodes a white line goes
    /// into.
    out: std::collections::HashMap<(&'a str, &'a str), usize>,
    led_to: std::collections::HashSet<&'a str>,
}

impl<'a> Joined<'a> {
    /// The ends joined on `page`.
    pub fn of(page: &'a Page) -> Self {
        let mut joined = Self::default();
        for (at, wire) in page.wires.iter().enumerate() {
            joined.out.entry(wire.leaves()).or_insert(at);
            match wire.goes() {
                (node, Some(slot)) => {
                    joined.into.entry((node, slot)).or_insert(at);
                }
                (node, None) => {
                    joined.led_to.insert(node);
                }
            }
        }
        joined
    }
}

/// A page being looked at, in its flow and its game.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    /// The flow.
    pub flow: &'a Flow,
    /// The flow's own node the page is inside, if it is.
    pub inside: Option<&'a Own>,
    /// The game.
    pub known: &'a Known,
    /// Its lines' ends, when they've been found once for all.
    pub joined: Option<&'a Joined<'a>>,
}

impl<'a> View<'a> {
    /// The flow's own page.
    pub fn new(flow: &'a Flow, known: &'a Known) -> Self {
        Self {
            flow,
            inside: None,
            known,
            joined: None,
        }
    }

    /// The page inside the own node called `name`, or the flow's own.
    pub fn inside(flow: &'a Flow, name: Option<&str>, known: &'a Known) -> Self {
        Self {
            flow,
            inside: name.and_then(|n| flow.own_node(n)),
            known,
            joined: None,
        }
    }

    /// The line into a node's slot, by its place in the page's list.
    pub fn line_into(&self, node: &str, slot: &str) -> Option<usize> {
        match self.joined {
            Some(joined) => joined.into.get(&(node, slot)).copied(),
            None => self.page().into_slot(node, slot),
        }
    }

    /// Whether a line leaves a node's way or answer.
    pub fn line_out(&self, node: &str, way: &str) -> bool {
        match self.joined {
            Some(joined) => joined.out.contains_key(&(node, way)),
            None => self.page().wires.iter().any(|w| w.leaves() == (node, way)),
        }
    }

    /// Whether a white line goes into a node.
    pub fn led_to(&self, node: &str) -> bool {
        match self.joined {
            Some(joined) => joined.led_to.contains(node),
            None => {
                let mut wires = self.page().wires.iter();
                wires.any(|w| w.goes() == (node, None))
            }
        }
    }

    /// The page.
    pub fn page(&self) -> &'a Page {
        self.inside.map_or(&self.flow.page, |own| &own.page)
    }

    /// The node's row in the list.
    pub fn row(&self, node: &Node) -> Option<&'static Row> {
        list::find(&node.kind)
    }

    /// The node's name in its top.
    pub fn title(&self, node: &Node) -> String {
        let of = &node.of;
        match node.kind.as_str() {
            "get" | "state" | "hear" | "own" => of.clone(),
            "ownStart" => self.inside.map_or(String::new(), |o| o.name.clone()),
            "set" | "setModule" => format!("Set {of}"),
            "send" => format!("Send {of}"),
            "module" | "tableRow" => node.module.clone(),
            _ => self
                .row(node)
                .map_or_else(|| node.kind.clone(), |r| r.name.clone()),
        }
    }

    /// A variable of the flow's, or something the own node it's in takes.
    pub fn variable_type(&self, name: &str) -> Option<Type> {
        self.inside
            .and_then(|own| own.takes.iter().find(|v| v.name == name))
            .or_else(|| self.flow.variable(name))
            .map(super::Variable::typed)
    }

    /// The node's slots, those that follow what it's about too.
    pub fn slots(&self, node: &Node) -> Vec<Slot> {
        let Some(row) = self.row(node) else {
            return Vec::new();
        };
        let mut slots = row.slots.clone();
        let open = |key: String, label: String, ty: Type| Slot {
            key,
            label,
            start: start_of(&ty),
            ty,
            rare: false,
            needed: false,
            typed: false,
            optional: false,
        };
        match node.kind.as_str() {
            "is" => {
                for n in 2..=node.more + 1 {
                    slots.extend(row.slots.iter().map(|s| Slot {
                        key: nth(&s.key, n),
                        ..s.clone()
                    }));
                }
            }
            "own" => {
                if let Some(own) = self.flow.own_node(&node.of) {
                    slots.extend(own.takes.iter().map(|v| Slot {
                        start: v.start.clone().unwrap_or(start_of(&v.typed())),
                        ..open(v.name.clone(), v.name.clone(), v.typed())
                    }));
                }
            }
            "end" => {
                if let Some(own) = self.inside {
                    slots.extend(
                        own.gives
                            .iter()
                            .map(|v| open(v.name.clone(), v.name.clone(), v.typed())),
                    );
                }
            }
            "writeWords" => {
                let pattern = self.value(node, &row.slots[0]);
                slots.extend(names_in(pattern.text()).into_iter().map(|name| Slot {
                    needed: true,
                    ..open(format!("w_{name}"), name, Type::one(Kind::Any))
                }));
            }
            "tableRow" => {
                for s in &mut slots {
                    s.ty = Type::choice(&node.module);
                }
            }
            _ if row.grows => {
                let last = row.slots.last().cloned();
                for n in 0..node.more.min(20) {
                    if let Some(s) = &last {
                        slots.push(Slot {
                            key: char::from(b'c' + n as u8).to_string(),
                            ..s.clone()
                        });
                    }
                }
            }
            _ => {}
        }
        if self.flow.states.is_empty() {
            slots.retain(|s| s.key != "while");
        } else if let Some(at) = slots.iter().position(|s| s.key == "while") {
            // Which state it's for comes first.
            let first = slots.remove(at);
            slots.insert(0, first);
        }
        // Only some types can be added to, and only some can slide.
        if matches!(node.kind.as_str(), "set" | "setModule") {
            let ty = match node.kind.as_str() {
                "set" => self.variable_type(&node.of),
                _ => self
                    .fields(node)
                    .into_iter()
                    .find(|(name, _)| *name == node.of)
                    .map(|(_, ty)| ty),
            };
            let one_of = |kinds: &[Kind]| {
                ty.as_ref()
                    .is_none_or(|ty| !ty.many && (ty.is_number() || kinds.contains(&ty.kind)))
            };
            if !one_of(&[Kind::Place, Kind::Words]) {
                slots.retain(|s| s.key != "sign");
            }
            if !one_of(&[Kind::Place, Kind::Colour]) {
                slots.retain(|s| s.key != "over" && s.key != "ease");
            }
        }
        slots
    }

    /// The slot called `key`.
    pub fn slot(&self, node: &Node, key: &str) -> Option<Slot> {
        self.slots(node).into_iter().find(|s| s.key == key)
    }

    /// What's in a slot's box.
    pub fn value(&self, node: &Node, slot: &Slot) -> Value {
        node.values
            .get(&slot.key)
            .cloned()
            .unwrap_or_else(|| slot.start.clone())
    }

    /// The line into a slot: the node and the answer it comes from.
    pub fn joined(&self, node: &Node, slot: &str) -> Option<(&'a Node, &'a str)> {
        let page = self.page();
        let at = self.line_into(&node.id, slot)?;
        let (from, answer) = page.wires[at].leaves();
        Some((page.node(from)?, answer))
    }

    /// Whether a slot shows on the node: always, unless it waits in
    /// Properties and nothing has been done with it.
    pub fn shows(&self, node: &Node, slot: &Slot) -> bool {
        let joined = self.line_into(&node.id, &slot.key).is_some();
        if node.folded && !joined {
            return false;
        }
        let who = matches!(slot.key.as_str(), "who" | "map" | "while");
        !slot.rare
            || joined
            || node.shown.contains(&slot.key)
            || (who
                && node
                    .values
                    .get(&slot.key)
                    .is_some_and(|v| *v != slot.start && !v.text().is_empty()))
    }

    /// Whether an answer shows on the node.
    pub fn shows_answer(&self, node: &Node, answer: &Answer) -> bool {
        let joined = self.line_out(&node.id, &answer.key);
        joined || (!node.folded && (!answer.rare || node.shown.contains(&answer.key)))
    }

    /// The node's answers.
    pub fn answers(&self, node: &Node) -> Vec<Answer> {
        let Some(row) = self.row(node) else {
            return Vec::new();
        };
        let named = |key: &str, label: &str, ty: Type| Answer {
            key: key.to_string(),
            label: label.to_string(),
            ty,
            cas: String::new(),
            rare: false,
            hidden: false,
        };
        match node.kind.as_str() {
            "get" => vec![named(
                "value",
                "",
                self.variable_type(&node.of).unwrap_or(Type::one(Kind::Any)),
            )],
            "module" | "tableRow" => self
                .fields(node)
                .into_iter()
                .map(|(name, ty)| named(&name, &name, ty))
                .collect(),
            "own" => self
                .flow
                .own_node(&node.of)
                .map(|own| {
                    own.gives
                        .iter()
                        .map(|v| named(&v.name, &v.name, v.typed()))
                        .collect()
                })
                .unwrap_or_default(),
            "ownStart" => self
                .inside
                .map(|own| {
                    own.takes
                        .iter()
                        .map(|v| named(&v.name, &v.name, v.typed()))
                        .collect()
                })
                .unwrap_or_default(),
            _ => {
                let shown = row.answers.iter().filter(|a| !a.hidden);
                shown.cloned().collect()
            }
        }
    }

    /// The variables of the module, or columns of the table, a node is
    /// about: as the game has them now, or as last seen.
    pub fn fields(&self, node: &Node) -> Vec<(String, Type)> {
        let now = if node.kind == "tableRow" {
            self.known
                .tables
                .iter()
                .find(|(name, _)| *name == node.module)
                .map(|(_, columns)| columns.clone())
        } else {
            self.known.module(&node.module).map(|m| m.fields.clone())
        };
        now.unwrap_or_else(|| node.fields.iter().map(|f| field(f)).collect())
    }

    /// The node's ways out.
    pub fn ways(&self, node: &Node) -> Vec<Way> {
        let Some(row) = self.row(node) else {
            return Vec::new();
        };
        let mut ways = row.ways.clone();
        if node.kind == "is" && node.more > 0 {
            let or = ways.pop();
            for n in 2..=node.more + 1 {
                ways.push(Way {
                    key: nth("then", n),
                    label: "then".to_string(),
                });
            }
            ways.extend(or);
        }
        if node.kind == "check" {
            let of = self
                .slot(node, "value")
                .map(|s| self.slot_type(node, &s))
                .unwrap_or(Type::one(Kind::Any));
            ways = self
                .options(&of)
                .into_iter()
                .map(|o| Way {
                    label: o.clone(),
                    key: o.replace('.', "_"),
                })
                .collect();
            // Ways joined to choices no longer there are kept, to be seen.
            for w in self.page().wires.iter().filter(|w| w.is_next()) {
                let (from, key) = w.leaves();
                if from == node.id && !ways.iter().any(|way| way.key == key) {
                    ways.push(Way {
                        key: key.to_string(),
                        label: key.to_string(),
                    });
                }
            }
        }
        ways
    }

    /// The options of a choice's type.
    pub fn options(&self, ty: &Type) -> Vec<String> {
        let of = ty.choices_name();
        if of == "FlowState" {
            return self.flow.states.clone();
        }
        if of == "FlowModule" {
            return self.known.modules.iter().map(|m| m.name.clone()).collect();
        }
        if of == "FlowButton" {
            return self.known.buttons.clone();
        }
        if of == "FlowBox" {
            return self.known.boxes.clone();
        }
        if of == "FlowCell" {
            return self.known.cells.iter().map(|(n, _)| n.clone()).collect();
        }
        if of == "FlowOnly" {
            let tags = self.known.options.get("Tag").cloned().unwrap_or_default();
            return tags
                .into_iter()
                .chain(self.known.modules.iter().map(|m| m.name.clone()))
                .collect();
        }
        if let Some(own) = list::own_options(of) {
            return own.iter().map(ToString::to_string).collect();
        }
        if let Some(own) = self.flow.choices.iter().find(|c| c.name == of) {
            return own.options.clone();
        }
        self.known.options.get(of).cloned().unwrap_or_default()
    }

    /// The type an answer gives, following what's joined to the node.
    pub fn answer_type(&self, node: &Node, key: &str) -> Type {
        self.answer_type_at(node, key, &mut Followed::default())
    }

    fn answer_type_at(&self, node: &Node, key: &str, followed: &mut Followed) -> Type {
        let at = (node.id.clone(), key.to_string());
        if let Some(ty) = followed.types.get(&at) {
            return ty.clone();
        }
        // Come back to in a circle, it says nothing.
        followed.types.insert(at.clone(), Type::one(Kind::Any));
        followed.deep += 1;
        let ty = self.answer_type_now(node, key, followed);
        followed.deep -= 1;
        followed.types.insert(at, ty.clone());
        ty
    }

    fn answer_type_now(&self, node: &Node, key: &str, followed: &mut Followed) -> Type {
        let any = Type::one(Kind::Any);
        let hidden = self.row(node).and_then(|r| {
            let mut hidden = r.answers.iter().filter(|a| a.hidden);
            hidden.find(|a| a.key == key).cloned()
        });
        let shown = || self.answers(node).into_iter().find(|a| a.key == key);
        let Some(answer) = hidden.or_else(shown) else {
            return any;
        };
        if !answer.ty.is_open() || followed.deep > DEEPEST {
            return answer.ty;
        }
        if node.kind == "forEach" || answer.ty.kind == Kind::Item {
            let list = self.slot(node, "list");
            return list
                .map_or(any, |s| self.given_type(node, &s, followed))
                .item();
        }
        if node.kind == "cellValue" {
            return self.cell_type(node);
        }
        // Worked out from what goes in: a number with a fraction if any
        // is, a place if any is, words if any is.
        let given: Vec<Type> = self
            .slots(node)
            .iter()
            .filter(|s| s.ty.is_open() && !s.ty.many)
            .map(|s| self.given_type(node, s, followed))
            .collect();
        let has = |kind: Kind| given.iter().any(|t| !t.many && t.kind == kind);
        let first = given.iter().find(|t| !t.is_open());
        if has(Kind::Words) {
            Type::one(Kind::Words)
        } else if has(Kind::Place) {
            Type::one(Kind::Place)
        } else if has(Kind::Number) || (node.kind == "divide" && first.is_some()) {
            Type::one(Kind::Number)
        } else {
            first.cloned().unwrap_or(any)
        }
    }

    /// The type of what's in a slot now: what's joined, picked or typed.
    fn given_type(&self, node: &Node, slot: &Slot, followed: &mut Followed) -> Type {
        if let Some((from, answer)) = self.joined(node, &slot.key) {
            return self.answer_type_at(from, answer, followed);
        }
        let value = self.value(node, slot);
        if let Some(name) = value.variable() {
            return self.variable_type(name).unwrap_or(slot.ty.clone());
        }
        if !slot.ty.is_open() {
            return slot.ty.clone();
        }
        // Only what's joined says what an operator is about; a 0 left in
        // its box doesn't.
        match value {
            Value::Float(_) => Type::one(Kind::Number),
            Value::Int(_) if node.values.contains_key(&slot.key) => Type::one(Kind::Whole),
            _ => slot.ty.clone(),
        }
    }

    /// The type a slot takes, following what the node is about and what's
    /// joined beside it.
    pub fn slot_type(&self, node: &Node, slot: &Slot) -> Type {
        let any = Type::one(Kind::Any);
        if !slot.ty.is_open() && !(slot.ty.kind == Kind::Choice && slot.ty.of.is_empty()) {
            return slot.ty.clone();
        }
        let beside = |key: &str| {
            self.slot(node, key).map_or(any.clone(), |s| {
                self.given_type(node, &s, &mut Followed::default())
            })
        };
        match (node.kind.as_str(), slot.key.as_str()) {
            ("set", "to") => self.variable_type(&node.of).unwrap_or(any),
            ("setModule", "to") => self
                .fields(node)
                .into_iter()
                .find(|(name, _)| *name == node.of)
                .map_or(any, |(_, ty)| ty),
            ("setCell", "to") => self.cell_type(node),
            (_, "thing") => beside("list").item(),
            ("check", "value") => self.given_type(node, slot, &mut Followed::default()),
            ("is", key) => {
                let n = key.trim_start_matches(['a', 'b']);
                let other = if key.starts_with('a') { "b" } else { "a" };
                let own = self.given_type(node, slot, &mut Followed::default());
                if own.is_open() {
                    beside(&format!("{other}{n}"))
                } else {
                    own
                }
            }
            _ if slot.ty.many => self.given_type(node, slot, &mut Followed::default()),
            (_, key) => {
                let own = self.given_type(node, slot, &mut Followed::default());
                if !own.is_open() {
                    return own;
                }
                self.slots(node)
                    .iter()
                    .filter(|s| s.key != key && s.ty.is_open() && !s.ty.many)
                    .map(|s| self.given_type(node, s, &mut Followed::default()))
                    .find(|t| !t.is_open())
                    .unwrap_or(any)
            }
        }
    }

    /// The type of the cell's value a node is about.
    fn cell_type(&self, node: &Node) -> Type {
        let name = node.values.get("value").map_or("", Value::text);
        self.known
            .cells
            .iter()
            .find(|(n, _)| n == name)
            .map_or(Type::one(Kind::Bool), |(_, kind)| Type::one(*kind))
    }
}

/// What a value of a type starts as, when nobody has said.
pub fn start_of(ty: &Type) -> Value {
    if ty.many {
        return Value::Text(String::new());
    }
    match ty.kind {
        Kind::Whole | Kind::Any | Kind::Item => Value::Int(0),
        Kind::Number => Value::Float(0.0),
        Kind::Bool => Value::Bool(false),
        Kind::Choice | Kind::Words => Value::Text(String::new()),
        Kind::Entity => Value::Text("nothing".to_string()),
        Kind::Place => Value::Numbers(vec![0.0, 0.0]),
        Kind::Colour => Value::Numbers(vec![1.0, 1.0, 1.0, 1.0]),
    }
}
