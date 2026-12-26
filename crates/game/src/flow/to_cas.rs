//! Turning a flow into Cas: a module of the flow's name, as someone would
//! write it by hand, and which node each of its lines is from.
//!
//! - Each node that starts a line becomes a method, run by a `link`, by
//!   `update`, or as the game starts. What follows is written into it, node
//!   after node; a node several lines lead to is a method of its own.
//! - A grey node is worked out where it's used, each time it's used.
//! - What a node gives (`who`, a new copy) is a value of the method it's in,
//!   handed on to the methods it calls, so two runs at once never mix.
//! - A node with something wrong is left out and its line stops there, so
//!   the rest of the flow still runs.

use super::list::{Job, Row, Slot};
use super::shape::{Known, View, nth};
use super::types::{Kind, Type};
use super::{Flow, Node, Value, usable_name};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Something wrong with a node, in plain words that say how to fix it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowMistake {
    /// The flow's own node it's inside, if it is.
    pub inside: Option<String>,
    /// The node, or empty for the flow as a whole.
    pub node: String,
    /// What's wrong, and what to do.
    pub words: String,
    /// Whether it still runs: worth a look, not left out.
    pub warning: bool,
}

/// A place on a page: the own node it's inside, and the node.
pub type At = (Option<String>, String);

/// A flow as Cas.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Made {
    /// The Cas.
    pub text: String,
    /// The node each line is from, the first line first.
    pub lines: Vec<Option<At>>,
    /// What's wrong with its nodes.
    pub mistakes: Vec<FlowMistake>,
}

/// The helpers a flow's Cas brings along when it uses them.
const HELPERS: &[(&str, &str)] = &[
    (
        "flowPlace(",
        "method Vector2 flowPlace(float x, float y) { return [x, y]; }",
    ),
    (
        "flowDirection(",
        "method Vector2 flowDirection() { return Vector2.right.rotated(Random.range(0, 360)); }",
    ),
    (
        "flowHitWho(",
        "method Entity flowHitWho(Hit hit) { is hit == nothing? then { return nothing; } return hit.entity; }",
    ),
    (
        "flowHitWhere(",
        "method Vector2 flowHitWhere(Hit hit) { is hit == nothing? then { return [0, 0]; } return hit.point; }",
    ),
    (
        "flowHitFaces(",
        "method Vector2 flowHitFaces(Hit hit) { is hit == nothing? then { return [0, 0]; } return hit.normal; }",
    ),
    (
        "flowHitDistance(",
        "method float flowHitDistance(Hit hit) { is hit == nothing? then { return 0; } return hit.distance; }",
    ),
    (
        "flowHitMaterial(",
        "method Material flowHitMaterial(Hit hit) { is hit == nothing? then { return nothing; } return hit.material; }",
    ),
    (
        "flowHitAll(",
        "method Array(Entity) flowHitAll(Array(Hit) hits) { Array(Entity) all: []; loop (Hit hit in hits) { all.add(hit.entity); } return all; }",
    ),
    (
        "flowPress(",
        "method float flowPress(Array(Contact) places) { float all: 0; loop (Contact place in places) { all +: place.push; } return all; }",
    ),
    (
        "flowSide(",
        "method FlowSide flowSide(Entity who) { Vector2 away: who.position - entity.position; is Maths.abs(away.x) > Maths.abs(away.y)? then { is away.x < 0? then { return FlowSide.Left; } return FlowSide.Right; } is away.y < 0? then { return FlowSide.Below; } return FlowSide.Above; }",
    ),
];

/// The longest one value's Cas may be, in letters.
const LONGEST_VALUE: usize = 4_000;

/// The hidden value that holds the time of the last tick, for Move.
const TICK: &str = "tickSeconds";

#[derive(Debug, Clone)]
struct Line {
    depth: usize,
    text: String,
    at: Option<At>,
}

#[derive(Debug, Clone, Default)]
struct Method {
    name: String,
    says: String,
    params: Vec<(String, String)>,
    gives: Option<String>,
    lines: Vec<Line>,
}

/// A value a method has: what a node gave as it ran.
#[derive(Debug, Clone, PartialEq)]
struct Local {
    node: String,
    answer: String,
    name: String,
    ty: Type,
}

/// A piece of Cas that gives a value.
#[derive(Debug, Clone)]
struct Ex {
    text: String,
    ty: Type,
    /// A place written out (`[1, 2]`), which needs care beside a sign.
    bare: bool,
}

impl Ex {
    fn new(text: impl Into<String>, ty: Type) -> Self {
        Self {
            text: text.into(),
            ty,
            bare: false,
        }
    }
}

/// Where in a flow Cas is being written.
#[derive(Clone)]
struct Ctx<'a> {
    view: View<'a>,
    inside: Option<String>,
    locals: Vec<Local>,
    stack: Vec<String>,
    loops: usize,
    /// What started this line, for a mistake's words.
    from: String,
}

/// A line stops here: what's wrong has been written down.
struct Stop;

/// Marks a call that's waited for if the method it calls waits.
const CALL: char = '\u{1}';
/// Marks a line that waits.
const WAITS: char = '\u{2}';

struct Maker<'a> {
    flow: &'a Flow,
    name: &'a str,
    known: &'a Known,
    watch: bool,
    fields: Vec<String>,
    methods: Vec<Method>,
    shared: BTreeMap<At, (String, Vec<Local>)>,
    /// The shared methods begun and not finished yet: a line to one of them
    /// goes round.
    writing: Vec<At>,
    mistakes: Vec<FlowMistake>,
    imports: BTreeMap<String, String>,
    tables: BTreeSet<String>,
}

/// A flow called `name` as Cas, in the game `known`. With `watch`, each
/// white line says so as it runs, for the editor to light up.
pub fn to_cas(flow: &Flow, name: &str, known: &Known, watch: bool) -> Made {
    super::with_room(|| made(flow, name, known, watch))
}

fn made(flow: &Flow, name: &str, known: &Known, watch: bool) -> Made {
    let mut maker = Maker {
        flow,
        name,
        known,
        watch,
        fields: Vec::new(),
        methods: Vec::new(),
        shared: BTreeMap::new(),
        writing: Vec::new(),
        mistakes: Vec::new(),
        imports: BTreeMap::new(),
        tables: BTreeSet::new(),
    };
    maker.make()
}

fn capital(text: &str) -> String {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut letters = w.chars();
            letters
                .next()
                .map(|c| c.to_uppercase().collect::<String>() + letters.as_str())
                .unwrap_or_default()
        })
        .collect()
}

fn number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{n:.1}")
    } else {
        format!("{n}")
    }
}

/// Words as Cas writes them.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' | '"' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl<'a> Maker<'a> {
    fn cas_type(&mut self, ty: &Type) -> String {
        let one = match ty.kind {
            Kind::Whole => "int".to_string(),
            Kind::Number => "float".to_string(),
            Kind::Bool => "bool".to_string(),
            Kind::Entity => "Entity".to_string(),
            Kind::Words => "string".to_string(),
            Kind::Place => "Vector2".to_string(),
            Kind::Colour => "Colour".to_string(),
            Kind::Any | Kind::Item => "int".to_string(),
            Kind::Choice => self.choices(ty),
        };
        if ty.many {
            format!("Array({one})")
        } else {
            one
        }
    }

    /// A choice's list as Cas names it, brought in from its file.
    fn choices(&mut self, ty: &Type) -> String {
        let name = ty.choices_name();
        if name == "FlowState" {
            return format!("{}State", self.name);
        }
        if !self.flow.choices.iter().any(|c| c.name == name) {
            // Where it is now, however the file was called when it was picked.
            let now = self.known.lists.get(name).map(String::as_str);
            if let Some(file) = now.or(ty.choices_file()) {
                self.imports.insert(name.to_string(), file.to_string());
            }
        }
        name.to_string()
    }

    fn wrong(&mut self, ctx: &Ctx, node: &str, words: String) -> Stop {
        self.say(ctx, node, words, false);
        Stop
    }

    fn say(&mut self, ctx: &Ctx, node: &str, words: String, warning: bool) {
        let mistake = FlowMistake {
            inside: ctx.inside.clone(),
            node: node.to_string(),
            words,
            warning,
        };
        if !self.mistakes.contains(&mistake) {
            self.mistakes.push(mistake);
        }
    }

    fn whole(&mut self, words: String) {
        self.mistakes.push(FlowMistake {
            inside: None,
            node: String::new(),
            words,
            warning: false,
        });
    }

    /// What a slot is given, as Cas.
    fn slot(&mut self, ctx: &Ctx, node: &Node, key: &str) -> Result<Ex, Stop> {
        let Some(slot) = ctx.view.slot(node, key) else {
            return Ok(Ex::new("nothing", Type::one(Kind::Any)));
        };
        let ty = ctx.view.slot_type(node, &slot);
        let label = if slot.label.is_empty() {
            "slot".to_string()
        } else {
            slot.label.clone()
        };
        if let Some((from, answer)) = ctx.view.joined(node, key) {
            let ex = self.answer(ctx, node, from, answer)?;
            // A value used twice is written twice, so a chain of those
            // doubles at each step.
            if ex.text.len() > LONGEST_VALUE {
                return Err(self.wrong(
                    ctx,
                    &from.id,
                    "Too much is worked out here at once. Keep a part of it in a variable first, with a Set, and go on from that.".to_string(),
                ));
            }
            return self.fit(ctx, node, ex, &ty, &label);
        }
        if slot.needed {
            let what = match ty.kind {
                Kind::Any | Kind::Item if ty.many => "a list".to_string(),
                Kind::Any | Kind::Item => "something".to_string(),
                _ if ty.many => format!("a {}", ty.name()),
                Kind::Entity => "an entity".to_string(),
                Kind::Bool => "a true or false".to_string(),
                _ => format!("a {}", ty.name()),
            };
            return Err(self.wrong(
                ctx,
                &node.id,
                format!("{label} needs {what}. Drag a line from a node that gives one."),
            ));
        }
        let value = ctx.view.value(node, &slot);
        if let Some(name) = value.variable() {
            let Some(var) = ctx.view.variable_type(name) else {
                return Err(self.wrong(
                    ctx,
                    &node.id,
                    format!("There's no variable called {name} any more. Pick another in the {label} box."),
                ));
            };
            let ex = Ex::new(self.variable(ctx, name), var);
            return self.fit(ctx, node, ex, &ty, &label);
        }
        self.literal(ctx, node, &slot, &ty, &value)
    }

    /// A variable's Cas: one the own node takes in is handed to its method.
    fn variable(&self, ctx: &Ctx, name: &str) -> String {
        ctx.locals
            .iter()
            .find(|l| l.answer == name && l.name == name)
            .map_or(name, |l| &l.name)
            .to_string()
    }

    fn literal(
        &mut self,
        ctx: &Ctx,
        node: &Node,
        slot: &Slot,
        ty: &Type,
        value: &Value,
    ) -> Result<Ex, Stop> {
        let label = &slot.label;
        if ty.many {
            return Ok(match value {
                Value::Numbers(n) => {
                    let all: Vec<String> = n.iter().map(|n| format!("{}", *n as i64)).collect();
                    Ex::new(format!("[{}]", all.join(", ")), ty.clone())
                }
                _ if slot.optional => Ex::new("nothing", ty.clone()),
                _ => Ex::new("[]", ty.clone()),
            });
        }
        let text = match ty.kind {
            Kind::Whole => format!("{}", value.number().unwrap_or(0.0).round() as i64),
            Kind::Number => number(value.number().unwrap_or(0.0)),
            Kind::Bool => match value {
                Value::Bool(b) => b.to_string(),
                _ => {
                    return Err(self.wrong(
                        ctx,
                        &node.id,
                        format!("Nothing to ask about yet. Pick a true or false in the {label} box, or join a line to it."),
                    ));
                }
            },
            Kind::Words => quoted(&match value {
                Value::Text(t) => t.clone(),
                Value::Int(i) => i.to_string(),
                Value::Float(f) => f.to_string(),
                Value::Bool(b) => b.to_string(),
                Value::Numbers(_) => String::new(),
            }),
            Kind::Entity => match value.text() {
                "itself" => "entity".to_string(),
                "the first one" => "World.tileMap()".to_string(),
                "" if !slot.optional && slot.start.text().is_empty() => {
                    return Err(self.wrong(
                        ctx,
                        &node.id,
                        format!("{label} needs an entity. Pick a variable in its box, or join a line to it."),
                    ));
                }
                _ => "nothing".to_string(),
            },
            Kind::Place => match value {
                Value::Numbers(n) if n.len() == 2 => {
                    return Ok(Ex {
                        text: format!("[{}, {}]", number(n[0]), number(n[1])),
                        ty: ty.clone(),
                        bare: true,
                    });
                }
                _ if slot.optional => "nothing".to_string(),
                _ => "entity.position".to_string(),
            },
            Kind::Colour => {
                let mut n = match value {
                    Value::Numbers(n) => n.clone(),
                    _ => Vec::new(),
                };
                n.resize(4, 1.0);
                let all: Vec<String> = n.iter().map(|n| number(*n)).collect();
                format!("[{}]", all.join(", "))
            }
            Kind::Choice => return self.choice(ctx, node, slot, ty, value.text()),
            Kind::Any | Kind::Item => {
                match value {
                    Value::Int(i) => return Ok(Ex::new(i.to_string(), Type::one(Kind::Whole))),
                    Value::Float(f) => return Ok(Ex::new(number(*f), Type::one(Kind::Number))),
                    Value::Bool(b) => return Ok(Ex::new(b.to_string(), Type::one(Kind::Bool))),
                    Value::Text(t) if !t.is_empty() => {
                        return Ok(Ex::new(quoted(t), Type::one(Kind::Words)));
                    }
                    _ => {
                        return Err(self.wrong(
                        ctx,
                        &node.id,
                        format!("{label} is empty. Pick a variable in its box, or join a line to it."),
                    ));
                    }
                }
            }
        };
        Ok(Ex::new(text, ty.clone()))
    }

    fn choice(
        &mut self,
        ctx: &Ctx,
        node: &Node,
        slot: &Slot,
        ty: &Type,
        option: &str,
    ) -> Result<Ex, Stop> {
        let of = ty.choices_name();
        let label = &slot.label;
        if option.is_empty() {
            if slot.optional {
                return Ok(Ex::new("nothing", ty.clone()));
            }
            let what = label.to_lowercase();
            let words = if of.is_empty() {
                format!(
                    "Nothing to ask about yet. Pick a choice in the {label} box, or join a line to it."
                )
            } else {
                format!("No {what} chosen. Pick one in the {label} box.")
            };
            return Err(self.wrong(ctx, &node.id, words));
        }
        let there = ctx.view.options(ty);
        if of == "FlowModule" {
            let Some(module) = self.known.module(option) else {
                return Err(self.gone(ctx, node, option, label));
            };
            self.imports.insert(option.to_string(), module.file.clone());
            return Ok(Ex::new(option, ty.clone()));
        }
        if !there.is_empty() && !there.iter().any(|o| o == option) {
            return Err(self.gone(ctx, node, option, label));
        }
        let list = self.choices(ty);
        Ok(Ex::new(format!("{list}.{option}"), ty.clone()))
    }

    fn gone(&mut self, ctx: &Ctx, node: &Node, option: &str, label: &str) -> Stop {
        self.wrong(
            ctx,
            &node.id,
            format!("There's no {option} any more. Pick another in the {label} box."),
        )
    }

    /// `ex` as a value of type `to`.
    fn fit(&mut self, ctx: &Ctx, node: &Node, ex: Ex, to: &Type, label: &str) -> Result<Ex, Stop> {
        if !ex.ty.fits(to) {
            let words = if ex.ty.kind == Kind::Number && to.kind == Kind::Whole {
                format!(
                    "{label} takes a whole number, and what's joined can have a fraction. Put a Round node between them."
                )
            } else {
                format!(
                    "{label} takes {}, and what's joined is {}. Join something else to it.",
                    said(to),
                    said(&ex.ty)
                )
            };
            return Err(self.wrong(ctx, &node.id, words));
        }
        if to.kind == Kind::Words && !to.many && ex.ty.kind != Kind::Words {
            return Ok(Ex::new(format!("(\"\" + {})", ex.text), to.clone()));
        }
        if to.kind == Kind::Place && ex.ty.kind == Kind::Entity {
            return Ok(Ex::new(format!("{}.position", ex.text), to.clone()));
        }
        Ok(ex)
    }

    /// What the answer `key` of the node `from` is, as Cas, for `user`.
    fn answer(&mut self, ctx: &Ctx, user: &Node, from: &Node, key: &str) -> Result<Ex, Stop> {
        if let Some(local) = ctx
            .locals
            .iter()
            .find(|l| l.node == from.id && l.answer == key)
        {
            return Ok(Ex::new(local.name.clone(), local.ty.clone()));
        }
        let title = ctx.view.title(from);
        let Some(row) = ctx.view.row(from) else {
            return Err(self.wrong(ctx, &from.id, unknown(&from.kind)));
        };
        let mark = format!("={}", from.id);
        if ctx.stack.contains(&mark) {
            return Err(self.wrong(
                ctx,
                &from.id,
                "These values go round in a circle, each waiting for the next. Take one of the lines away.".to_string(),
            ));
        }
        let ty = ctx.view.answer_type(from, key);
        let mut ctx = ctx.clone();
        ctx.stack.push(mark);
        let ctx = &ctx;
        match from.kind.as_str() {
            "get" => {
                if ctx.view.variable_type(&from.of).is_none() {
                    return Err(self.wrong(
                        ctx,
                        &from.id,
                        format!("There's no variable called {} any more.", from.of),
                    ));
                }
                return Ok(Ex::new(self.variable(ctx, &from.of), ty));
            }
            "module" => {
                let module = self.module(ctx, from)?;
                return Ok(Ex::new(format!("{module}.{key}"), ty));
            }
            "tableRow" => {
                self.tables.insert(from.module.clone());
                let row = self.slot(ctx, from, "row")?;
                return Ok(Ex::new(format!("{}.{key}", row.text), ty));
            }
            "writeWords" => return self.words(ctx, from),
            "cellValue" => {
                let (map, cell) = (self.slot(ctx, from, "map")?, self.slot(ctx, from, "cell")?);
                let (kind, value) = self.cell(ctx, from)?;
                return Ok(Ex::new(
                    format!("{}.cell{kind}({}, {value})", map.text, cell.text),
                    ty,
                ));
            }
            _ => {}
        }
        if !row.sign.is_empty() {
            return self.sign(ctx, from, row, ty);
        }
        let given = ctx.view.answers(from).into_iter().find(|a| a.key == key);
        let cas = match (&row.value_with, given) {
            (Some((slot, cas)), _) if self.filled(ctx, from, slot) => cas.clone(),
            (_, Some(answer)) => answer.cas,
            _ => String::new(),
        };
        if cas.is_empty()
            || (row.is_start()
                && !cas.starts_with("entity")
                && ctx.locals.iter().all(|l| l.node != from.id))
        {
            let user_title = ctx.view.title(user);
            return Err(self.wrong(
                ctx,
                &user.id,
                format!(
                    "This line starts at {}, and {title} hasn't run by then, so {user_title} can't have what it gives. Join the white line from {title}, or keep the value in a variable.",
                    ctx.from
                ),
            ));
        }
        let text = self.fill(ctx, from, row, &cas)?;
        Ok(Ex::new(text, ty))
    }

    /// Whether something is in a slot that may be left empty.
    fn filled(&self, ctx: &Ctx, node: &Node, key: &str) -> bool {
        ctx.view.joined(node, key).is_some()
            || node
                .values
                .get(key)
                .is_some_and(|v| !matches!(v, Value::Text(t) if t.is_empty()))
    }

    /// The module a node is about, on the entity its Who says.
    fn module(&mut self, ctx: &Ctx, node: &Node) -> Result<String, Stop> {
        let name = &node.module;
        let file = self
            .known
            .module(name)
            .map(|m| m.file.clone())
            .unwrap_or_else(|| node.file.clone());
        if file.is_empty() || (!self.known.modules.is_empty() && self.known.module(name).is_none())
        {
            return Err(self.wrong(
                ctx,
                &node.id,
                format!(
                    "There's no module called {name} any more. Drag in another from the Library."
                ),
            ));
        }
        self.imports.insert(name.clone(), file);
        let first = ctx.view.joined(node, "who").is_none()
            && node
                .values
                .get("who")
                .is_none_or(|v| v.text() == "the first one" || v.text().is_empty());
        if first {
            return Ok(format!("the{name}()"));
        }
        let who = self.slot(ctx, node, "who")?;
        Ok(format!("{}.get({name})", who.text))
    }

    /// The kind of a cell's value (`Flag`), and its name in Cas.
    fn cell(&mut self, ctx: &Ctx, node: &Node) -> Result<(&'static str, String), Stop> {
        let name = node.values.get("value").map_or("", Value::text).to_string();
        if name.is_empty() {
            return Err(self.wrong(
                ctx,
                &node.id,
                "No value chosen. Pick one in the Value box. Values are made on the tile map's own page.".to_string(),
            ));
        }
        let kind = self
            .known
            .cells
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, k)| *k);
        let kind = match kind {
            Some(Kind::Bool) => "Flag",
            Some(Kind::Words) => "Word",
            Some(_) => "Number",
            None => return Err(self.gone(ctx, node, &name, "Value")),
        };
        Ok((kind, format!("Cell{kind}.{name}")))
    }

    fn words(&mut self, ctx: &Ctx, node: &Node) -> Result<Ex, Stop> {
        let pattern = ctx
            .view
            .slot(node, "pattern")
            .map(|s| ctx.view.value(node, &s).text().to_string())
            .unwrap_or_default();
        let mut parts = Vec::new();
        let mut rest = pattern.as_str();
        while let Some((before, after)) = rest.split_once('{') {
            let Some((name, after)) = after.split_once('}') else {
                break;
            };
            if ctx.view.slot(node, &format!("w_{name}")).is_none() {
                parts.push(quoted(&format!("{before}{{{name}}}")));
            } else {
                if !before.is_empty() {
                    parts.push(quoted(before));
                }
                parts.push(self.slot(ctx, node, &format!("w_{name}"))?.text);
            }
            rest = after;
        }
        if !rest.is_empty() {
            parts.push(quoted(rest));
        }
        if !parts.first().is_some_and(|p| p.starts_with('"')) {
            parts.insert(0, "\"\"".to_string());
        }
        Ok(Ex::new(
            format!("({})", parts.join(" + ")),
            Type::one(Kind::Words),
        ))
    }

    fn sign(&mut self, ctx: &Ctx, node: &Node, row: &Row, ty: Type) -> Result<Ex, Stop> {
        let mut parts = Vec::new();
        for slot in ctx.view.slots(node) {
            let ex = self.slot(ctx, node, &slot.key)?;
            let maths = matches!(row.sign.as_str(), "+" | "-" | "*" | "/" | "%");
            let ordered = matches!(row.sign.as_str(), "<" | ">" | "<=" | ">=");
            let works = match ex.ty.kind {
                Kind::Whole | Kind::Number | Kind::Any | Kind::Item => true,
                Kind::Place => maths,
                Kind::Words => row.sign == "+",
                _ => false,
            };
            if (maths || ordered) && (!works || ex.ty.many) {
                return Err(self.wrong(
                    ctx,
                    &node.id,
                    format!(
                        "{} works with numbers, and what's joined is {}.",
                        row.name,
                        said(&ex.ty)
                    ),
                ));
            }
            parts.push(beside(&ex));
        }
        let text = if row.sign == "not" {
            format!("(not {})", parts.join(""))
        } else {
            format!("({})", parts.join(&format!(" {} ", row.sign)))
        };
        Ok(Ex::new(text, ty))
    }

    /// A template from the list with its slots filled in.
    fn fill(&mut self, ctx: &Ctx, node: &Node, row: &Row, cas: &str) -> Result<String, Stop> {
        let mut out = String::new();
        let mut rest = cas;
        while let Some((before, after)) = rest.split_once('{') {
            let Some((key, after)) = after.split_once('}') else {
                break;
            };
            out.push_str(before);
            rest = after;
            if key == "call" {
                let call = self.fill(ctx, node, row, &row.call)?;
                out.push_str(&call);
                continue;
            }
            if let Some((key, ways)) = key.split_once('?') {
                let value = ctx
                    .view
                    .slot(node, key)
                    .map(|s| ctx.view.value(node, &s).text().to_string())
                    .unwrap_or_default();
                let way = ways
                    .split(';')
                    .filter_map(|w| w.split_once('='))
                    .find(|(name, _)| *name == value)
                    .or_else(|| ways.split(';').filter_map(|w| w.split_once('=')).next());
                out.push_str(way.map_or("", |(_, cas)| cas));
                continue;
            }
            // A starter's own answer (`{who}` in where it was).
            if let Some(local) = ctx
                .locals
                .iter()
                .find(|l| row.is_start() && l.node == node.id && l.answer == key)
            {
                out.push_str(&local.name);
                continue;
            }
            let ex = self.slot(ctx, node, key)?;
            let alone = matches!(before.trim_end().chars().last(), None | Some('(' | ','))
                && matches!(after.trim_start().chars().next(), None | Some(')' | ','));
            if alone {
                out.push_str(&ex.text);
            } else {
                out.push_str(&beside(&ex));
            }
        }
        out.push_str(rest);
        Ok(out)
    }

    // ----------------------------------------------------------- lines

    fn put(&self, ctx: &Ctx, node: &str, lines: &mut Vec<Line>, depth: usize, text: String) {
        lines.push(Line {
            depth,
            text,
            at: Some((ctx.inside.clone(), node.to_string())),
        });
    }

    /// What runs after `way` out of `node`.
    fn follow(
        &mut self,
        ctx: &Ctx<'a>,
        node: &str,
        way: &str,
        lines: &mut Vec<Line>,
        depth: usize,
    ) {
        let page = ctx.view.page();
        let (mut last, mut out) = (node.to_string(), way.to_string());
        let mut past: Vec<&str> = Vec::new();
        let mut several = false;
        // To the next node that's on: those turned off are gone past.
        let next = loop {
            let Some(at) = page.out_of(&last, &out) else {
                return;
            };
            let Some(next) = page.node(page.wires[at].goes().0) else {
                return;
            };
            if self.watch {
                let text = format!(
                    "Flow.ran(entity, {}, {}, {at});",
                    quoted(self.name),
                    quoted(ctx.inside.as_deref().unwrap_or_default())
                );
                self.put(ctx, node, lines, depth, text);
            }
            let into = |w: &&super::Wire| w.is_next() && w.goes().0 == next.id;
            several |= page.wires.iter().filter(into).count() > 1;
            if !next.off {
                break next;
            }
            if past.contains(&next.id.as_str()) {
                return;
            }
            past.push(&next.id);
            let ways = ctx.view.ways(next);
            out = ways.first().map_or("next", |w| w.key.as_str()).to_string();
            last.clone_from(&next.id);
        };
        // A state is only gone into, so it's written wherever it is.
        if next.kind == "state" || !several {
            let _ = self.node(ctx, next, lines, depth);
            return;
        }
        let at = (ctx.inside.clone(), next.id.clone());
        let round = ctx.stack.contains(&next.id) || self.writing.contains(&at);
        if round && !Self::pauses(ctx, node, way, &next.id) {
            let title = ctx.view.title(next);
            let _ = self.wrong(
                ctx,
                &next.id,
                format!("The white line goes round from {title} back to {title} without a pause, so it would never end. Use Repeat, or put a Wait in the circle."),
            );
            return;
        }
        let (name, needs) = self.share(ctx, next);
        let mut given = Vec::new();
        for need in &needs {
            let Some(local) = ctx
                .locals
                .iter()
                .find(|l| l.node == need.node && l.answer == need.answer)
            else {
                let from = page
                    .node(&need.node)
                    .map(|n| ctx.view.title(n))
                    .unwrap_or_default();
                let _ = self.wrong(
                    ctx,
                    &next.id,
                    format!(
                        "This line needs what {from} gives, but it can start at {} too, where {from} hasn't run. Keep the value in a variable, or join them apart.",
                        ctx.from
                    ),
                );
                return;
            };
            given.push(local.name.clone());
        }
        let call = format!("{name}({})", given.join(", "));
        // Going round, the line before has ended: it isn't waited for.
        let wait = if round {
            String::new()
        } else {
            format!("{CALL}{name}{CALL}")
        };
        let gives = self.gives(ctx);
        let text = if gives.is_some() && !round {
            format!("return {wait}{call};")
        } else {
            format!("{wait}{call};")
        };
        self.put(ctx, node, lines, depth, text);
    }

    /// What the own node being written gives back, as Cas's type.
    fn gives(&mut self, ctx: &Ctx) -> Option<String> {
        let own = ctx.view.inside?;
        match own.gives.as_slice() {
            [] => None,
            [one] => Some(self.cas_type(&one.typed())),
            _ => Some(format!("{}Gives", own.name)),
        }
    }

    /// Whether every circle through the line from `node`'s `way` to `next`
    /// has a pause in it.
    fn pauses(ctx: &Ctx, node: &str, way: &str, next: &str) -> bool {
        let page = ctx.view.page();
        // A Cooldown that isn't ready goes straight on.
        let pause = |id: &str, way: &str| {
            page.node(id).is_some_and(|n| match n.kind.as_str() {
                "wait" | "waitUntil" => !n.off,
                "cooldown" => !n.off && way == "ready",
                _ => false,
            })
        };
        if pause(node, way) {
            return true;
        }
        let mut seen = BTreeSet::new();
        let mut to_see = vec![next];
        while let Some(id) = to_see.pop() {
            if id == node {
                return false;
            }
            if !seen.insert(id) || page.node(id).is_some_and(|n| n.kind == "state") {
                continue;
            }
            let on = page.wires.iter().filter(|w| {
                let (from, way) = w.leaves();
                w.is_next() && from == id && !pause(id, way)
            });
            to_see.extend(on.map(|w| w.goes().0));
        }
        true
    }

    /// The nodes a white line from `node` can come to, itself too.
    fn reach(view: &View, node: &str) -> BTreeSet<String> {
        let page = view.page();
        let mut seen = BTreeSet::new();
        let mut next = vec![node.to_string()];
        while let Some(id) = next.pop() {
            if !seen.insert(id.clone()) || page.node(&id).is_some_and(|n| n.kind == "state") {
                continue;
            }
            next.extend(
                page.wires
                    .iter()
                    .filter(|w| w.is_next() && w.leaves().0 == id)
                    .map(|w| w.goes().0.to_string()),
            );
        }
        seen
    }

    /// The values from nodes that have run that `node` works with, through
    /// the grey nodes joined to it.
    fn uses(
        view: &View,
        node: &Node,
        found: &mut Vec<(String, String)>,
        seen: &mut BTreeSet<String>,
    ) {
        let take = |name: &str, found: &mut Vec<(String, String)>| {
            if let Some(own) = view.inside
                && own.takes.iter().any(|t| t.name == name)
                && let Some(start) = view.page().nodes.iter().find(|n| n.kind == "ownStart")
            {
                found.push((start.id.clone(), name.to_string()));
            }
        };
        for value in node.values.values() {
            if let Some(name) = value.variable() {
                take(name, found);
            }
        }
        if node.kind == "get" {
            take(&node.of, found);
        }
        for wire in view.page().wires.iter().filter(|w| !w.is_next()) {
            if wire.goes().0 != node.id {
                continue;
            }
            let (from, answer) = wire.leaves();
            let Some(from) = view.page().node(from) else {
                continue;
            };
            let is_value = view.row(from).is_some_and(Row::is_value);
            if is_value {
                if seen.insert(from.id.clone()) {
                    Self::uses(view, from, found, seen);
                }
            } else {
                let worked_out = view
                    .answers(from)
                    .iter()
                    .any(|a| a.key == answer && a.cas.contains("{who}"));
                let answer = if worked_out { "who" } else { answer };
                found.push((from.id.clone(), answer.to_string()));
            }
        }
    }

    /// The method a node several lines lead to has, and what it's handed.
    fn share(&mut self, ctx: &Ctx<'a>, node: &Node) -> (String, Vec<Local>) {
        let at = (ctx.inside.clone(), node.id.clone());
        if let Some(there) = self.shared.get(&at) {
            return there.clone();
        }
        let reach = Self::reach(&ctx.view, &node.id);
        let mut uses = Vec::new();
        for id in &reach {
            if let Some(n) = ctx.view.page().node(id) {
                Self::uses(&ctx.view, n, &mut uses, &mut BTreeSet::new());
            }
        }
        uses.sort();
        uses.dedup();
        let needs: Vec<Local> = uses
            .into_iter()
            .filter(|(from, _)| !reach.contains(from))
            .filter_map(|(from, answer)| {
                let n = ctx.view.page().node(&from)?;
                // Update's delta is the flow's own, always there.
                (n.kind != "update").then(|| self.local(&ctx.view, n, &answer))
            })
            .collect();
        let name = self.free_name(&format!("then{}", capital(&ctx.view.title(node))));
        self.shared
            .insert(at.clone(), (name.clone(), needs.clone()));
        self.writing.push(at);
        let mut inner = Ctx {
            locals: needs.clone(),
            stack: Vec::new(),
            loops: 0,
            ..ctx.clone()
        };
        if let Some(delta) = ctx.locals.iter().find(|l| l.name == TICK) {
            inner.locals.push(delta.clone());
        }
        let mut lines = Vec::new();
        let _ = self.node(&inner, node, &mut lines, 0);
        self.writing.pop();
        let gives = self.gives(ctx);
        self.add_method(ctx, name.clone(), &node.id, &needs, gives, lines);
        (name, needs)
    }

    fn free_name(&self, base: &str) -> String {
        let taken = |name: &str| {
            self.methods.iter().any(|m| m.name == name)
                || self.shared.values().any(|(n, _)| n == name)
                || self.flow.variables.iter().any(|v| v.name == name)
                || self.flow.events.iter().any(|e| e.name == name)
        };
        (1..)
            .map(|n| nth(base, n))
            .find(|name| !taken(name))
            .unwrap_or_default()
    }

    /// A hidden field for the node `id`, called `what` and it. Nodes inside
    /// the flow's own have the same IDs as those outside, so they say where
    /// they are.
    fn hidden(ctx: &Ctx, what: &str, id: &str) -> String {
        match &ctx.inside {
            Some(own) => format!("{what}_{own}_{id}"),
            None => format!("{what}_{id}"),
        }
    }

    fn local(&self, view: &View, node: &Node, answer: &str) -> Local {
        let name = if node.kind == "ownStart" {
            answer.to_string()
        } else {
            format!("{}_{answer}", node.id)
        };
        Local {
            node: node.id.clone(),
            answer: answer.to_string(),
            name,
            ty: view.answer_type(node, answer),
        }
    }

    fn add_method(
        &mut self,
        ctx: &Ctx,
        name: String,
        node: &str,
        takes: &[Local],
        gives: Option<String>,
        mut lines: Vec<Line>,
    ) {
        if gives.is_some() {
            let start = self.empty_answer(ctx);
            self.put(ctx, node, &mut lines, 0, format!("return {start};"));
        }
        let params = takes
            .iter()
            .map(|l| (self.cas_type(&l.ty), l.name.clone()))
            .collect();
        let says = ctx
            .view
            .page()
            .node(node)
            .map(|n| ctx.view.title(n))
            .unwrap_or_default();
        self.methods.push(Method {
            name,
            says,
            params,
            gives,
            lines,
        });
    }

    /// What an own node gives when its line ends before an End.
    fn empty_answer(&mut self, ctx: &Ctx) -> String {
        let Some(own) = ctx.view.inside else {
            return "nothing".to_string();
        };
        let empty = |ty: &Type| -> String {
            if ty.many {
                return "[]".to_string();
            }
            match ty.kind {
                Kind::Whole => "0".to_string(),
                Kind::Number => "0.0".to_string(),
                Kind::Bool => "false".to_string(),
                Kind::Words => "\"\"".to_string(),
                Kind::Place => "[0, 0]".to_string(),
                Kind::Colour => "[1, 1, 1]".to_string(),
                _ => "nothing".to_string(),
            }
        };
        match own.gives.as_slice() {
            [one] => empty(&one.typed()),
            many => {
                let all: Vec<String> = many
                    .iter()
                    .map(|v| format!("{}: {}", v.name, empty(&v.typed())))
                    .collect();
                format!("{{ {} }}", all.join(", "))
            }
        }
    }

    /// Writes a node and what follows it.
    fn node(
        &mut self,
        ctx: &Ctx<'a>,
        node: &Node,
        lines: &mut Vec<Line>,
        depth: usize,
    ) -> Result<(), Stop> {
        let Some(row) = ctx.view.row(node) else {
            return Err(self.wrong(ctx, &node.id, unknown(&node.kind)));
        };
        let mut ctx = ctx.clone();
        ctx.stack.push(node.id.clone());
        let id = &node.id;
        let kind = node.kind.as_str();
        match kind {
            "when" => {
                let value = self.slot(&ctx, node, "value")?;
                self.put(
                    &ctx,
                    id,
                    lines,
                    depth,
                    format!("is {}? then {{", value.text),
                );
                self.follow(&ctx, id, "true", lines, depth + 1);
                if ctx.view.page().out_of(id, "false").is_some() {
                    self.put(&ctx, id, lines, depth, "} or {".to_string());
                    self.follow(&ctx, id, "false", lines, depth + 1);
                }
                self.put(&ctx, id, lines, depth, "}".to_string());
                return Ok(());
            }
            "is" => return self.is(&ctx, node, lines, depth),
            "check" => return self.check(&ctx, node, lines, depth),
            "forEach" => return self.for_each(&ctx, node, lines, depth),
            "repeat" => {
                let times = self.slot(&ctx, node, "times")?;
                let local = self.local(&ctx.view, node, "count");
                let n = local.name.clone();
                self.put(
                    &ctx,
                    id,
                    lines,
                    depth,
                    format!("loop (int {n}: 1; {n} <= {}; {n} +: 1) {{", times.text),
                );
                let mut inner = ctx.clone();
                inner.locals.push(local);
                inner.loops += 1;
                self.follow(&inner, id, "each", lines, depth + 1);
                self.put(&ctx, id, lines, depth, "}".to_string());
                self.follow(&ctx, id, "after", lines, depth);
                return Ok(());
            }
            "stopRepeating" => {
                if ctx.loops == 0 {
                    return Err(self.wrong(
                        &ctx,
                        id,
                        "There's nothing to stop here. Stop repeating goes on the each line of a For each or a Repeat, with only that one line into it.".to_string(),
                    ));
                }
                self.put(&ctx, id, lines, depth, "stop;".to_string());
                return Ok(());
            }
            "wait" | "waitUntil" => return self.wait(&ctx, node, lines, depth),
            "cooldown" => {
                let seconds = self.slot(&ctx, node, "seconds")?;
                let name = Self::hidden(&ctx, "cooldown", id);
                let field = format!("private Cooldown {name}: {};", seconds.text);
                if !self.fields.contains(&field) {
                    self.fields.push(field);
                }
                self.put(
                    &ctx,
                    id,
                    lines,
                    depth,
                    format!("is {name}.ready()? then {{"),
                );
                self.put(&ctx, id, lines, depth + 1, format!("{name}.start();"));
                self.follow(&ctx, id, "ready", lines, depth + 1);
                if ctx.view.page().out_of(id, "notYet").is_some() {
                    self.put(&ctx, id, lines, depth, "} or {".to_string());
                    self.follow(&ctx, id, "notYet", lines, depth + 1);
                }
                self.put(&ctx, id, lines, depth, "}".to_string());
                return Ok(());
            }
            "state" => {
                if !self.flow.states.contains(&node.of) {
                    return Err(self.wrong(
                        &ctx,
                        id,
                        format!("There's no state called {} any more.", node.of),
                    ));
                }
                let text = format!("state: {}State.{};", self.name, node.of);
                self.put(&ctx, id, lines, depth, text);
                return Ok(());
            }
            "end" => return self.end(&ctx, node, lines, depth),
            "send" => {
                if !self.flow.events.iter().any(|e| e.name == node.of) {
                    return Err(self.wrong(
                        &ctx,
                        id,
                        format!("There's no event called {} any more.", node.of),
                    ));
                }
                self.put(&ctx, id, lines, depth, format!("send {}();", node.of));
            }
            "set" => {
                let Some(var) = self.flow.variable(&node.of) else {
                    return Err(self.wrong(
                        &ctx,
                        id,
                        format!("There's no variable called {} any more.", node.of),
                    ));
                };
                let takes = ctx.view.inside.map(|o| o.takes.as_slice());
                if takes.is_some_and(|t| t.iter().any(|t| t.name == node.of)) {
                    return Err(self.wrong(
                        &ctx,
                        id,
                        format!("{0} is also the name of what this node of your own takes in, so the flow's {0} can't be reached in here. Give one of them another name.", node.of),
                    ));
                }
                if var.fixed {
                    return Err(self.wrong(
                        &ctx,
                        id,
                        format!("{0} never changes. Untick Never changes in its Properties, or set another variable.", node.of),
                    ));
                }
                self.set(&ctx, node, &node.of.clone(), "to", lines, depth)?;
            }
            "setModule" => {
                let module = self.module(&ctx, node)?;
                let name = format!("{id}_module");
                self.put(
                    &ctx,
                    id,
                    lines,
                    depth,
                    format!("{} {name}: {module};", node.module),
                );
                self.set(
                    &ctx,
                    node,
                    &format!("{name}.{}", node.of),
                    "to",
                    lines,
                    depth,
                )?;
            }
            "setCell" => {
                let (map, cell) = (
                    self.slot(&ctx, node, "map")?,
                    self.slot(&ctx, node, "cell")?,
                );
                let (kind, value) = self.cell(&ctx, node)?;
                let to = self.slot(&ctx, node, "to")?;
                let text = format!(
                    "{}.setCell{kind}({}, {value}, {});",
                    map.text, cell.text, to.text
                );
                self.put(&ctx, id, lines, depth, text);
            }
            "own" => self.own(&mut ctx, node, lines, depth)?,
            _ if !row.sets.is_empty() => {
                for (target, slot) in &row.sets {
                    let target = self.fill(&ctx, node, row, target)?;
                    self.set(&ctx, node, &target, slot, lines, depth)?;
                }
            }
            _ => {
                let cas = match &row.cas_with {
                    Some((slot, cas)) if self.filled(&ctx, node, slot) => cas,
                    _ => &row.cas,
                };
                let text = self.fill(&ctx, node, row, cas)?;
                let used = row.answers.iter().find(|a| {
                    ctx.view
                        .page()
                        .wires
                        .iter()
                        .any(|w| !w.is_next() && w.leaves() == (id, &a.key))
                });
                match used {
                    Some(answer) => {
                        let local = self.local(&ctx.view, node, &answer.key);
                        let ty = self.cas_type(&local.ty);
                        self.put(
                            &ctx,
                            id,
                            lines,
                            depth,
                            format!("{ty} {}: {text};", local.name),
                        );
                        ctx.locals.push(local);
                    }
                    None => self.put(&ctx, id, lines, depth, format!("{text};")),
                }
            }
        }
        if let Some(way) = row.ways.first() {
            self.follow(&ctx, id, &way.key, lines, depth);
        }
        Ok(())
    }

    fn is(
        &mut self,
        ctx: &Ctx<'a>,
        node: &Node,
        lines: &mut Vec<Line>,
        depth: usize,
    ) -> Result<(), Stop> {
        let id = &node.id;
        for n in 1..=node.more + 1 {
            let a = self.slot(ctx, node, &nth("a", n))?;
            let b = self.slot(ctx, node, &nth("b", n))?;
            let sign = ctx
                .view
                .slot(node, &nth("sign", n))
                .map(|s| ctx.view.value(node, &s).text().to_string())
                .unwrap_or_else(|| "==".to_string());
            let number = |ex: &Ex| ex.ty.is_number() || ex.ty.is_open();
            if matches!(sign.as_str(), "<" | ">" | "<=" | ">=") && !(number(&a) && number(&b)) {
                return Err(self.wrong(
                    ctx,
                    id,
                    "Only numbers can be less or more. Choose \"the same as\", or use Check for a choice.".to_string(),
                ));
            }
            let open = if n == 1 { "is" } else { "} or is" };
            let text = format!("{open} {} {sign} {}? then {{", beside(&a), beside(&b));
            self.put(ctx, id, lines, depth, text);
            self.follow(ctx, id, &nth("then", n), lines, depth + 1);
        }
        if ctx.view.page().out_of(id, "or").is_some() {
            self.put(ctx, id, lines, depth, "} or {".to_string());
            self.follow(ctx, id, "or", lines, depth + 1);
        }
        self.put(ctx, id, lines, depth, "}".to_string());
        Ok(())
    }

    fn check(
        &mut self,
        ctx: &Ctx<'a>,
        node: &Node,
        lines: &mut Vec<Line>,
        depth: usize,
    ) -> Result<(), Stop> {
        let id = &node.id;
        let value = self.slot(ctx, node, "value")?;
        if value.ty.kind != Kind::Choice {
            return Err(self.wrong(
                ctx,
                id,
                format!("Check goes by a choice, and what's joined is {}. Use Is for numbers, or When for a true or false.", said(&value.ty)),
            ));
        }
        let list = self.choices(&value.ty);
        let options = ctx.view.options(&value.ty);
        // One picked by chance is picked once, not again for each way.
        let mut asked = value.text.clone();
        if asked.contains("Random.") {
            asked = format!("{id}_what");
            self.put(
                ctx,
                id,
                lines,
                depth,
                format!("{list} {asked}: {};", value.text),
            );
        }
        let mut open = "is";
        for way in ctx.view.ways(node) {
            if ctx.view.page().out_of(id, &way.key).is_none() {
                continue;
            }
            if !options.contains(&way.label) {
                self.say(
                    ctx,
                    id,
                    format!(
                        "There's no {} any more, so its way out never runs. Take its line away.",
                        way.label
                    ),
                    true,
                );
                continue;
            }
            let text = format!("{open} {asked} == {list}.{}? then {{", way.label);
            self.put(ctx, id, lines, depth, text);
            self.follow(ctx, id, &way.key, lines, depth + 1);
            open = "} or is";
        }
        if open != "is" {
            self.put(ctx, id, lines, depth, "}".to_string());
        }
        Ok(())
    }

    fn for_each(
        &mut self,
        ctx: &Ctx<'a>,
        node: &Node,
        lines: &mut Vec<Line>,
        depth: usize,
    ) -> Result<(), Stop> {
        let id = &node.id;
        let list = self.slot(ctx, node, "list")?;
        let item = self.local(&ctx.view, node, "item");
        let count = self.local(&ctx.view, node, "count");
        let counts = ctx
            .view
            .page()
            .wires
            .iter()
            .any(|w| !w.is_next() && w.leaves() == (id, "count"));
        if counts {
            self.put(ctx, id, lines, depth, format!("int {}: 0;", count.name));
        }
        let ty = self.cas_type(&item.ty);
        self.put(
            ctx,
            id,
            lines,
            depth,
            format!("loop ({ty} {} in {}) {{", item.name, list.text),
        );
        if counts {
            self.put(ctx, id, lines, depth + 1, format!("{} +: 1;", count.name));
        }
        let mut inner = ctx.clone();
        inner.locals.push(item);
        inner.locals.push(count);
        inner.loops += 1;
        self.follow(&inner, id, "each", lines, depth + 1);
        self.put(ctx, id, lines, depth, "}".to_string());
        self.follow(ctx, id, "after", lines, depth);
        Ok(())
    }

    fn wait(
        &mut self,
        ctx: &Ctx<'a>,
        node: &Node,
        lines: &mut Vec<Line>,
        depth: usize,
    ) -> Result<(), Stop> {
        let id = &node.id;
        let text = if node.kind == "wait" {
            let seconds = self.slot(ctx, node, "seconds")?;
            format!("{WAITS}wait {};", seconds.text)
        } else {
            let value = self.slot(ctx, node, "value")?;
            let limit = self.slot(ctx, node, "limit")?;
            if ctx.view.joined(node, "limit").is_none() && limit.text == "0.0" {
                format!("{WAITS}wait {{ is {}? }}", value.text)
            } else {
                format!(
                    "{WAITS}wait {{ is {}? }} or after {};",
                    value.text, limit.text
                )
            }
        };
        let again = node.values.get("again").map_or("", Value::text);
        match again {
            // Only the last one to start goes on past the wait.
            "Start over" => {
                let (turn, mine) = (Self::hidden(ctx, "turn", id), format!("{id}_mine"));
                self.fields.push(format!("private int {turn}: 0;"));
                self.put(ctx, id, lines, depth, format!("{turn} +: 1;"));
                self.put(ctx, id, lines, depth, format!("int {mine}: {turn};"));
                self.put(ctx, id, lines, depth, text);
                self.put(
                    ctx,
                    id,
                    lines,
                    depth,
                    format!("is {mine} == {turn}? then {{"),
                );
                self.follow(ctx, id, "next", lines, depth + 1);
                self.put(ctx, id, lines, depth, "}".to_string());
            }
            // Only the first one waits; the rest stop here.
            "Ignore it" => {
                let waiting = Self::hidden(ctx, "waiting", id);
                self.fields.push(format!("private bool {waiting}: false;"));
                self.put(ctx, id, lines, depth, format!("is not {waiting}? then {{"));
                self.put(ctx, id, lines, depth + 1, format!("{waiting}: true;"));
                self.put(ctx, id, lines, depth + 1, text);
                self.put(ctx, id, lines, depth + 1, format!("{waiting}: false;"));
                self.follow(ctx, id, "next", lines, depth + 1);
                self.put(ctx, id, lines, depth, "}".to_string());
            }
            _ => {
                self.put(ctx, id, lines, depth, text);
                self.follow(ctx, id, "next", lines, depth);
            }
        }
        Ok(())
    }

    fn end(
        &mut self,
        ctx: &Ctx<'a>,
        node: &Node,
        lines: &mut Vec<Line>,
        depth: usize,
    ) -> Result<(), Stop> {
        let id = &node.id;
        let own = ctx.view.inside;
        let gives = own.map(|o| o.gives.as_slice()).unwrap_or_default();
        let text = match gives {
            [] => "return;".to_string(),
            [one] => format!("return {};", self.slot(ctx, node, &one.name)?.text),
            many => {
                let mut all = Vec::new();
                for give in many {
                    let ex = self.slot(ctx, node, &give.name)?;
                    all.push(format!("{}: {}", give.name, ex.text));
                }
                format!("return {{ {} }};", all.join(", "))
            }
        };
        self.put(ctx, id, lines, depth, text);
        Ok(())
    }

    /// `target` given what's in `slot`: at once, or sliding there.
    fn set(
        &mut self,
        ctx: &Ctx<'a>,
        node: &Node,
        target: &str,
        slot: &str,
        lines: &mut Vec<Line>,
        depth: usize,
    ) -> Result<(), Stop> {
        let to = self.slot(ctx, node, slot)?;
        let sign = node
            .values
            .get("sign")
            .map(Value::text)
            .filter(|s| !s.is_empty())
            .unwrap_or(":")
            .to_string();
        if sign != ":"
            && !(to.ty.is_number() || matches!(to.ty.kind, Kind::Place | Kind::Words | Kind::Any))
        {
            return Err(self.wrong(
                ctx,
                &node.id,
                format!("Only numbers, places and words can be added to, and this is {}. Choose \"becomes\".", said(&to.ty)),
            ));
        }
        if sign == "/:" && to.ty.kind == Kind::Whole {
            let var = ctx
                .view
                .slot(node, "to")
                .map(|s| ctx.view.slot_type(node, &s));
            if var.is_none_or(|t| t.kind == Kind::Whole) {
                return Err(self.wrong(
                    ctx,
                    &node.id,
                    "Dividing can leave a fraction, which a whole number can't hold. Make the variable a number, or use Divide and Round.".to_string(),
                ));
            }
        }
        let over = match ctx.view.slot(node, "over") {
            Some(_) => {
                let over = self.slot(ctx, node, "over")?;
                (over.text != "0.0").then_some(over.text)
            }
            None => None,
        };
        let slides = matches!(
            to.ty.kind,
            Kind::Whole | Kind::Number | Kind::Place | Kind::Colour
        ) && !to.ty.many;
        let text = match over {
            Some(over) if slides => {
                let ease = node
                    .values
                    .get("ease")
                    .map(Value::text)
                    .filter(|e| !e.is_empty() && *e != "Linear")
                    .map(|e| format!(" ease Ease.{e}"))
                    .unwrap_or_default();
                let to = if sign == ":" {
                    to.text
                } else {
                    format!("{target} {} {}", sign.trim_end_matches(':'), beside(&to))
                };
                format!("tween {target}: {to} over {over}{ease};")
            }
            _ => format!(
                "{target}{} {};",
                if sign == ":" {
                    ":".to_string()
                } else {
                    format!(" {sign}")
                },
                to.text
            ),
        };
        self.put(ctx, &node.id, lines, depth, text);
        Ok(())
    }

    fn own(
        &mut self,
        ctx: &mut Ctx<'a>,
        node: &Node,
        lines: &mut Vec<Line>,
        depth: usize,
    ) -> Result<(), Stop> {
        let id = &node.id;
        let Some(own) = self.flow.own_node(&node.of) else {
            return Err(self.wrong(
                ctx,
                id,
                format!("There's no node of your own called {} any more.", node.of),
            ));
        };
        if let Some(inside) = &ctx.inside
            && self.holds(&own.name, inside)
        {
            return Err(self.wrong(
                ctx,
                id,
                format!("{0} is used inside itself here, so it would never end. Take this one away, or use Repeat round {0} where it's used.", own.name),
            ));
        }
        let mut given = Vec::new();
        for take in &own.takes {
            given.push(self.slot(ctx, node, &take.name)?.text);
        }
        let name = self.own_method(&own.name);
        let call = format!("{CALL}{name}{CALL}{name}({})", given.join(", "));
        if own.gives.is_empty() {
            self.put(ctx, id, lines, depth, format!("{call};"));
            return Ok(());
        }
        let used = ctx
            .view
            .page()
            .wires
            .iter()
            .any(|w| !w.is_next() && w.leaves().0 == id);
        if !used {
            self.put(ctx, id, lines, depth, format!("{call};"));
            return Ok(());
        }
        let many = own.gives.len() > 1;
        let whole = if many {
            format!("{id}_gave")
        } else {
            format!("{id}_{}", own.gives[0].name)
        };
        let ty = if many {
            format!("{}Gives", own.name)
        } else {
            self.cas_type(&own.gives[0].typed())
        };
        self.put(ctx, id, lines, depth, format!("{ty} {whole}: {call};"));
        for give in &own.gives {
            ctx.locals.push(Local {
                node: id.clone(),
                answer: give.name.clone(),
                name: if many {
                    format!("{whole}.{}", give.name)
                } else {
                    whole.clone()
                },
                ty: give.typed(),
            });
        }
        Ok(())
    }

    /// Whether the own node `name` is `other`, or has it somewhere inside.
    fn holds(&self, name: &str, other: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut to_see = vec![name];
        while let Some(name) = to_see.pop() {
            if name == other {
                return true;
            }
            if seen.insert(name)
                && let Some(own) = self.flow.own_node(name)
            {
                let within = own.page.nodes.iter().filter(|n| n.kind == "own");
                to_see.extend(within.map(|n| n.of.as_str()));
            }
        }
        false
    }

    /// An own node's method: its name with a small first letter, or with
    /// Node after it when something else has that.
    fn own_method(&self, name: &str) -> String {
        let mut letters = name.chars();
        let small = letters
            .next()
            .map(|c| c.to_lowercase().collect::<String>() + letters.as_str())
            .unwrap_or_default();
        let flow = self.flow;
        let taken = |method: &str| {
            matches!(method, "entity" | "begun" | TICK)
                || HELPERS
                    .iter()
                    .any(|(h, _)| h.trim_end_matches('(') == method)
                || flow.variables.iter().any(|v| v.name == method)
                || flow.events.iter().any(|e| e.name == method)
                || flow.own.iter().any(|o| o.name == method)
        };
        if usable_name(&small) && !taken(&small) {
            return small;
        }
        (1..)
            .map(|n| nth(&format!("{name}Node"), n))
            .find(|method| !taken(method))
            .unwrap_or_default()
    }

    // ----------------------------------------------------------- the whole

    /// The questions a starter asks before its line runs, and what's
    /// written down as it does.
    fn asks(&mut self, ctx: &Ctx, node: &Node) -> Result<(Vec<String>, Vec<String>), Stop> {
        let mut asks = Vec::new();
        let mut notes = Vec::new();
        let text = |key: &str| node.values.get(key).map_or("", Value::text).to_string();
        let state = text("while");
        if !state.is_empty() && !self.flow.states.is_empty() {
            if !self.flow.states.contains(&state) {
                return Err(self.gone(ctx, node, &state, "While"));
            }
            asks.push(format!("state == {}State.{state}", self.name));
        }
        let who = ctx
            .locals
            .iter()
            .find(|l| l.node == node.id && l.answer == "who")
            .map(|l| l.name.clone());
        let only = text("only");
        // Whoever it was may be gone by now: a coin picked up as it's touched.
        if let (Some(who), false) = (&who, only.is_empty()) {
            if let Some(var) = only.strip_prefix('$') {
                if ctx.view.variable_type(var).is_none() {
                    return Err(self.gone(ctx, node, var, "Only"));
                }
                asks.push(format!("{who} == {var}"));
            } else if let Some(module) = self.known.module(&only) {
                self.imports.insert(only.clone(), module.file.clone());
                asks.push(format!("{who} != nothing && {who}.has({only})"));
            } else {
                let tags = self.known.options.get("Tag");
                if tags.is_some_and(|t| !t.is_empty() && !t.contains(&only)) {
                    return Err(self.gone(ctx, node, &only, "Only"));
                }
                asks.push(format!("{who} != nothing && {who}.hasTag(Tag.{only})"));
            }
        }
        let wanted = text("match");
        if !wanted.is_empty()
            && let Some(slot) = ctx.view.slot(node, "match")
        {
            let ex = self.choice(ctx, node, &slot, &slot.ty, &wanted)?;
            asks.push(format!("{}_what == {}", node.id, ex.text));
        }
        match text("often").as_str() {
            "Only once" => {
                let once = format!("once_{}", node.id);
                self.fields.push(format!("private bool {once}: false;"));
                asks.push(format!("not {once}"));
                notes.push(format!("{once}: true;"));
            }
            "When it was empty" => asks.push("entity.inside().count() <= 1".to_string()),
            "When it's empty" => asks.push("entity.inside().count() == 0".to_string()),
            _ => {}
        }
        Ok((asks, notes))
    }

    /// A starter's method, and its call; none when nothing follows it.
    fn starter(&mut self, ctx: &Ctx<'a>, node: &Node, way: &str) -> Option<String> {
        ctx.view.page().out_of(&node.id, way)?;
        let title = if way == "next" {
            ctx.view.title(node)
        } else {
            format!("{} {way}", ctx.view.title(node))
        };
        let name = self.free_name(&format!("on{}", capital(&title)));
        // Kept before its body is written, so nothing in it takes the name.
        self.shared.insert(
            (ctx.inside.clone(), format!("{}.{way}", node.id)),
            (name.clone(), Vec::new()),
        );
        let answers: Vec<Local> = ctx
            .view
            .row(node)
            .map(|r| r.answers.as_slice())
            .unwrap_or_default()
            .iter()
            .filter(|a| a.cas.is_empty())
            .map(|a| {
                if node.kind == "update" {
                    Local {
                        node: node.id.clone(),
                        answer: a.key.clone(),
                        name: TICK.to_string(),
                        ty: a.ty.clone(),
                    }
                } else {
                    self.local(&ctx.view, node, &a.key)
                }
            })
            .collect();
        let inner = Ctx {
            locals: answers.clone(),
            stack: vec![node.id.clone()],
            loops: 0,
            from: title.clone(),
            ..ctx.clone()
        };
        let takes: Vec<Local> = answers.into_iter().filter(|l| l.name != TICK).collect();
        let mut lines = Vec::new();
        let (asks, notes) = if way == "next" {
            self.asks(&inner, node).ok()?
        } else {
            (Vec::new(), Vec::new())
        };
        let depth = usize::from(!asks.is_empty());
        if depth > 0 {
            let text = format!("is {}? then {{", asks.join(" && "));
            self.put(&inner, &node.id, &mut lines, 0, text);
        }
        for note in notes {
            self.put(&inner, &node.id, &mut lines, depth, note);
        }
        self.follow(&inner, &node.id, way, &mut lines, depth);
        if depth > 0 {
            self.put(&inner, &node.id, &mut lines, 0, "}".to_string());
        }
        let params = takes
            .iter()
            .map(|l| (self.cas_type(&l.ty), l.name.clone()))
            .collect();
        self.methods.push(Method {
            name: name.clone(),
            says: title,
            params,
            gives: None,
            lines,
        });
        Some(name)
    }

    fn field(&mut self, var: &super::Variable, ctx: &Ctx) -> Option<String> {
        let ty = var.typed();
        let node = Node::default();
        let slot = Slot {
            key: String::new(),
            label: var.name.clone(),
            ty: ty.clone(),
            start: Value::Text(String::new()),
            rare: false,
            needed: false,
            typed: true,
            optional: true,
        };
        let start = var
            .start
            .clone()
            .unwrap_or_else(|| super::shape::start_of(&ty));
        let value = if ty.many {
            "[]".to_string()
        } else if ty.kind == Kind::Choice && start.text().is_empty() {
            // A choice starts as the first one.
            let first = ctx.view.options(&ty).first().cloned().unwrap_or_default();
            self.choice(ctx, &node, &slot, &ty, &first).ok()?.text
        } else {
            self.literal(ctx, &node, &slot, &ty, &start).ok()?.text
        };
        let mut text = String::new();
        if var.private {
            text.push_str("private ");
        }
        if var.fixed {
            text.push_str("lock ");
        }
        let _ = write!(text, "{} {}: {value}", self.cas_type(&ty), var.name);
        let mut hints = Vec::new();
        if let (Some([low, high]), true, false) = (var.range, ty.is_number(), var.private)
            && low < high
        {
            let end = |n: f64| {
                if ty.kind == Kind::Whole {
                    format!("{}", n as i64)
                } else {
                    number(n)
                }
            };
            let first = start.number().unwrap_or(low);
            if (low..=high).contains(&first) {
                hints.push(format!("{}..{}", end(low), end(high)));
            }
        }
        let tip: String = var
            .tip
            .chars()
            .filter(|c| !matches!(c, '"' | '{' | '}' | '\\' | '\n'))
            .collect();
        if !tip.is_empty() && !var.private {
            hints.push(format!("\"{tip}\""));
        }
        if !hints.is_empty() {
            let _ = write!(text, " ({})", hints.join(", "));
        }
        text.push(';');
        Some(text)
    }

    /// Names that Cas can't use, or that two things have.
    fn names(&mut self) {
        if !usable_name(self.name) {
            self.whole(format!(
                "A flow can't be called {}. Rename its file: a letter first, then letters and digits.",
                self.name
            ));
        }
        let flow = self.flow;
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let all = flow
            .variables
            .iter()
            .map(|v| ("variable", v.name.as_str()))
            .chain(flow.events.iter().map(|e| ("event", e.name.as_str())))
            .chain(flow.choices.iter().map(|c| ("list", c.name.as_str())))
            .chain(flow.own.iter().map(|o| ("node", o.name.as_str())));
        let mut words = Vec::new();
        for (what, name) in all {
            if !usable_name(name) {
                words.push(format!(
                    "A {what} can't be called {name}. Give it another name: a letter first, then letters and digits, and not one of Cas's own words."
                ));
            }
            if !seen.insert(name) {
                words.push(format!(
                    "Two things in this flow are called {name}. Give one of them another name."
                ));
            }
        }
        for list in &flow.choices {
            let mut seen: BTreeSet<&str> = BTreeSet::new();
            for option in &list.options {
                let why = if option.is_empty() {
                    "has an empty choice"
                } else if !usable_name(option) {
                    "has a choice that can't be used"
                } else if !seen.insert(option) {
                    "has the same choice twice"
                } else {
                    continue;
                };
                words.push(format!(
                    "The list {} {why}: \"{option}\". Give it a name of its own in the list's Options: a letter first, then letters and digits.",
                    list.name
                ));
            }
        }
        for state in &flow.states {
            if !usable_name(state) {
                words.push(format!(
                    "A state can't be called {state}. Give it another name: a letter first, then letters and digits."
                ));
            }
        }
        for words in words {
            self.whole(words);
        }
    }

    fn make(&mut self) -> Made {
        self.names();
        let view = View::new(self.flow, self.known);
        let ctx = Ctx {
            view,
            inside: None,
            locals: Vec::new(),
            stack: Vec::new(),
            loops: 0,
            from: String::new(),
        };
        let mut variables = Vec::new();
        for var in &self.flow.variables {
            if let Some(field) = self.field(var, &ctx) {
                variables.push(field);
            }
        }
        // The flow's own nodes first, so calls to them know their names.
        for own in &self.flow.own {
            let inside = Ctx {
                view: View::inside(self.flow, Some(&own.name), self.known),
                inside: Some(own.name.clone()),
                from: own.name.clone(),
                ..ctx.clone()
            };
            let start = own.page.nodes.iter().find(|n| n.kind == "ownStart");
            let takes: Vec<Local> = own
                .takes
                .iter()
                .map(|t| Local {
                    node: start.map(|s| s.id.clone()).unwrap_or_default(),
                    answer: t.name.clone(),
                    name: t.name.clone(),
                    ty: t.typed(),
                })
                .collect();
            let inner = Ctx {
                locals: takes.clone(),
                ..inside
            };
            let mut lines = Vec::new();
            let id = start.map(|s| s.id.clone()).unwrap_or_default();
            self.follow(&inner, &id, "next", &mut lines, 0);
            for node in own.page.nodes.iter().filter(|n| !n.off) {
                let starts = ctx.view.row(node).is_some_and(|row| {
                    (row.is_start() && node.kind != "ownStart") || row.job == Job::States
                });
                let leads = |w: &super::Wire| w.is_next() && w.leaves().0 == node.id;
                if starts && own.page.wires.iter().any(leads) {
                    let title = inner.view.title(node);
                    self.say(
                        &inner,
                        &node.id,
                        format!("What follows {title} here never runs: nothing starts by itself inside a node of your own. Put {title} and what follows it on the flow's own page."),
                        true,
                    );
                }
            }
            let gives = self.gives(&inner);
            let name = self.own_method(&own.name);
            self.add_method(&inner, name, &id, &takes, gives, lines);
        }
        let mut links = Vec::new();
        let mut begins = Vec::new();
        let mut later = Vec::new();
        let mut everies = Vec::new();
        let mut updates = Vec::new();
        let mut enters = Vec::new();
        let mut exits = Vec::new();
        for node in self.flow.page.nodes.iter().filter(|n| !n.off) {
            let Some(row) = view.row(node) else {
                let _ = self.wrong(&ctx, &node.id, unknown(&node.kind));
                continue;
            };
            if row.job == Job::States {
                for (way, list) in [("begins", &mut enters), ("ends", &mut exits)] {
                    if let Some(name) = self.starter(&ctx, node, way) {
                        list.push((node, format!("{name}();")));
                    }
                }
                if let Some(name) = self.starter(&ctx, node, "during") {
                    let text = format!(
                        "is state == {}State.{}? then {{ {name}(); }}",
                        self.name, node.of
                    );
                    updates.push((node, text));
                }
                continue;
            }
            if !row.is_start() {
                continue;
            }
            let Some(name) = self.starter(&ctx, node, "next") else {
                continue;
            };
            match node.kind.as_str() {
                "begin" => begins.push((node, format!("{name}();"))),
                "update" => updates.push((node, format!("{name}();"))),
                "every" => {
                    if let Ok(seconds) = self.slot(&ctx, node, "seconds") {
                        everies.push((node, format!("every {} {{ {name}(); }}", seconds.text)));
                    }
                }
                "input" => {
                    if let Ok(cas) = self.fill(
                        &ctx,
                        node,
                        row,
                        "Input.{when?Pressed=isPressed;Held=isHeld;Released=isReleased}({action})",
                    ) {
                        updates.push((node, format!("is {cas}? then {{ {name}(); }}")));
                    }
                }
                "hear" if node.module.is_empty() => {
                    if self.flow.events.iter().any(|e| e.name == node.of) {
                        links.push((node, format!("link self.{}: {name};", node.of)));
                    } else {
                        let _ = self.wrong(
                            &ctx,
                            &node.id,
                            format!("There's no event called {} any more.", node.of),
                        );
                    }
                }
                "hear" => {
                    if self.module(&ctx, node).is_ok() {
                        let module = &node.module;
                        later.push((
                            node,
                            format!(
                                "loop (Entity one in World.having({module})) {{ link one.get({module}).{}: {name}; }}",
                                node.of
                            ),
                        ));
                    }
                }
                _ => {
                    let chosen = match row.link.as_str() {
                        "{button}" => Some((
                            "button",
                            "No button chosen. Pick one in the Button box. A button is here once Sends is filled in on its screen.",
                        )),
                        "{box}" => Some((
                            "box",
                            "No text box chosen. Pick one in the Text box box. One is here once When kept is filled in on its screen.",
                        )),
                        _ => None,
                    };
                    let event = match chosen {
                        Some((slot, none)) => {
                            let picked = node.values.get(slot).map_or("", Value::text);
                            if picked.is_empty() {
                                let _ = self.wrong(&ctx, &node.id, none.to_string());
                                continue;
                            }
                            picked.to_string()
                        }
                        None => row.link.clone(),
                    };
                    links.push((node, format!("link {event}: {name};")));
                }
            }
        }
        self.look_over(&ctx);
        self.write(
            &variables,
            [links, begins, later, everies, updates, enters, exits],
        )
    }

    /// Things that run, but hardly as meant.
    fn look_over(&mut self, ctx: &Ctx) {
        let page = &self.flow.page;
        let mut ticking = BTreeSet::new();
        let mut straight = BTreeSet::new();
        for node in &page.nodes {
            let ticks = match node.kind.as_str() {
                "update" => Some("next"),
                "state" => Some("during"),
                "input" if node.values.get("when").map_or("", Value::text) == "Held" => {
                    Some("next")
                }
                _ => None,
            };
            let Some(way) = ticks else { continue };
            let Some(at) = page.out_of(&node.id, way) else {
                continue;
            };
            let mut next = page.wires[at].goes().0.to_string();
            ticking.extend(Self::reach(&ctx.view, &next));
            // Straight down the line, with nothing choosing on the way.
            while straight.insert(next.clone()) {
                let plain = page
                    .node(&next)
                    .is_some_and(|n| ctx.view.row(n).is_some_and(|r| r.job != Job::Chooses));
                match page.out_of(&next, "next") {
                    Some(at) if plain => next = page.wires[at].goes().0.to_string(),
                    _ => break,
                }
            }
        }
        for node in &page.nodes {
            if node.off {
                continue;
            }
            let joined = page
                .wires
                .iter()
                .any(|w| w.is_next() && w.goes().0 == node.id);
            if node.kind == "move" && joined && !ticking.contains(&node.id) {
                let repeats = page
                    .nodes
                    .iter()
                    .filter(|n| matches!(n.kind.as_str(), "repeat" | "forEach"))
                    .any(|n| Self::reach(&ctx.view, &n.id).contains(&node.id));
                if !repeats {
                    self.say(ctx, &node.id, "Move takes one small step each time it runs. Join it to something that keeps running, like Update or a state's during, to keep moving.".to_string(), true);
                }
            }
            if node.kind == "wait" && straight.contains(&node.id) {
                self.say(ctx, &node.id, "This starts a new wait many times a second. Use Every, or put a Cooldown before it.".to_string(), true);
            }
        }
    }

    fn write(&mut self, variables: &[String], parts: [Vec<(&Node, String)>; 7]) -> Made {
        let [links, begins, later, everies, updates, enters, exits] = parts;
        let waits = self.waiting();
        let mut out = Writer::default();
        let mut body = Writer::default();
        let name = self.name;
        let flow = self.flow;
        if !flow.says.is_empty() {
            for line in flow.says.lines() {
                out.line(0, &format!("-- {line}"), None);
            }
        }
        // The module, its imports known once it's written.
        if !flow.states.is_empty() {
            body.line(
                0,
                &format!("export state {name}State = [{}];", flow.states.join(", ")),
                None,
            );
        }
        for list in &flow.choices {
            if list.options.is_empty() {
                self.whole(format!(
                    "The list {} has no choices yet. Add one in its Properties.",
                    list.name
                ));
                continue;
            }
            body.line(
                0,
                &format!(
                    "export state {} = [{}];",
                    list.name,
                    list.options.join(", ")
                ),
                None,
            );
        }
        for own in flow.own.iter().filter(|o| o.gives.len() > 1) {
            let all: Vec<String> = own
                .gives
                .iter()
                .map(|g| format!("{} {};", self.cas_type(&g.typed()), g.name))
                .collect();
            body.line(
                0,
                &format!("data {}Gives {{ {} }}", own.name, all.join(" ")),
                None,
            );
        }
        body.line(0, &format!("export module {name} {{"), None);
        for field in variables {
            body.line(1, field, None);
        }
        for event in &flow.events {
            body.line(1, &format!("event {}();", event.name), None);
        }
        for field in &self.fields {
            body.line(1, field, None);
        }
        if !begins.is_empty() {
            body.line(1, "private bool begun: false;", None);
        }
        let ticks = self.methods.iter().any(|m| {
            m.lines
                .iter()
                .any(|l| l.text.contains(TICK) || l.text.contains("* delta"))
        });
        if ticks {
            body.line(1, &format!("private float {TICK}: 0.0;"), None);
        }
        if let Some(first) = flow.first_state() {
            body.line(1, &format!("state: {name}State.{first};"), None);
        }
        for (node, link) in &links {
            body.line(1, link, Some(&(None, node.id.clone())));
        }
        if !(begins.is_empty() && later.is_empty() && everies.is_empty()) {
            body.line(1, "init {", None);
            // Everyone else in the level is there from the first tick on.
            if !(begins.is_empty() && later.is_empty()) {
                body.line(2, "after 0 {", None);
                for (node, text) in &later {
                    body.line(3, text, Some(&(None, node.id.clone())));
                }
                if !begins.is_empty() {
                    body.line(3, "is not begun? then {", None);
                    body.line(4, "begun: true;", None);
                    for (node, text) in &begins {
                        body.line(4, text, Some(&(None, node.id.clone())));
                    }
                    body.line(3, "}", None);
                }
                body.line(2, "}", None);
            }
            for (node, text) in &everies {
                body.line(2, text, Some(&(None, node.id.clone())));
            }
            body.line(1, "}", None);
        }
        if ticks || !updates.is_empty() {
            body.line(1, "update {", None);
            if ticks {
                body.line(2, &format!("{TICK}: delta;"), None);
            }
            for (node, text) in &updates {
                body.line(2, text, Some(&(None, node.id.clone())));
            }
            body.line(1, "}", None);
        }
        // A wait that ignores another start is let go of as a state ends,
        // which stops it.
        let resets: Vec<String> = self
            .fields
            .iter()
            .filter_map(|f| f.strip_prefix("private bool waiting_"))
            .filter_map(|f| f.split_once(':'))
            .map(|(id, _)| format!("waiting_{id}: false;"))
            .collect();
        for state in &flow.states {
            for (word, list, extra) in [("enter", &enters, false), ("exit", &exits, true)] {
                let mine: Vec<_> = list.iter().filter(|(n, _)| n.of == *state).collect();
                if mine.is_empty() && !(extra && !resets.is_empty()) {
                    continue;
                }
                body.line(1, &format!("{word} {state} {{"), None);
                if extra {
                    for reset in &resets {
                        body.line(2, reset, None);
                    }
                }
                for (node, text) in mine {
                    body.line(2, text, Some(&(None, node.id.clone())));
                }
                body.line(1, "}", None);
            }
        }
        let modules: Vec<String> = self
            .imports
            .keys()
            .filter(|m| self.known.module(m).is_some() || !self.known.options.contains_key(*m))
            .cloned()
            .collect();
        for method in &self.methods {
            let params: Vec<String> = method
                .params
                .iter()
                .map(|(ty, name)| format!("{ty} {name}"))
                .collect();
            let own = flow
                .own
                .iter()
                .any(|o| self.own_method(&o.name) == method.name);
            let mark = match (own, waits.contains(&method.name)) {
                (true, true) => "async ",
                (true, false) => "",
                (false, true) => "private async ",
                (false, false) => "private ",
            };
            let gives = method
                .gives
                .as_ref()
                .map(|g| format!("{g} "))
                .unwrap_or_default();
            body.line(1, &format!("-- {}", method.says), None);
            body.line(
                1,
                &format!(
                    "{mark}method {gives}{}({}) {{",
                    method.name,
                    params.join(", ")
                ),
                None,
            );
            for line in &method.lines {
                body.line(
                    2 + line.depth,
                    &said_out(&line.text, &waits),
                    line.at.as_ref(),
                );
            }
            body.line(1, "}", None);
        }
        for module in &modules {
            if body.text.contains(&format!("the{module}()")) {
                body.line(1, &format!("-- The first {module} in the level."), None);
                body.line(
                    1,
                    &format!("private method {module} the{module}() {{"),
                    None,
                );
                body.line(
                    2,
                    &format!("Array(Entity) all: World.having({module});"),
                    None,
                );
                body.line(2, &format!("assert all.count() > 0, \"There's no {module} in this level. Put one in, or join an entity to Who.\";"), None);
                body.line(2, &format!("return all[0].get({module});"), None);
                body.line(1, "}", None);
            }
        }
        for (used, cas) in HELPERS {
            if body.text.contains(used) {
                body.line(1, &format!("private {cas}"), None);
            }
        }
        body.line(0, "}", None);
        if body.text.contains("FlowSide") {
            out.line(0, "state FlowSide = [Left, Right, Above, Below];", None);
        }
        // Move's step: the time of the tick, wherever it's from.
        let text = body.text.replace("* delta)", &format!("* {TICK})"));
        let mut head = Writer::default();
        let library: Vec<&String> = self
            .known
            .library
            .iter()
            .filter(|n| names_word(&text, n) && !modules.contains(n))
            .chain(
                self.tables
                    .iter()
                    .filter(|t| !self.known.library.contains(*t)),
            )
            .collect();
        if !library.is_empty() {
            let all: Vec<&str> = library.iter().map(|n| n.as_str()).collect();
            head.line(
                0,
                &format!("import {} from \"game\";", all.join(", ")),
                None,
            );
        }
        for (what, file) in &self.imports {
            if names_word(&text, what) {
                head.line(0, &format!("import {what} from \"{file}\";"), None);
            }
        }
        let mut lines = out.lines;
        lines.extend(head.lines);
        lines.extend(body.lines);
        lines.push(None);
        Made {
            text: format!("{}{}{text}end\n", out.text, head.text),
            lines,
            mistakes: std::mem::take(&mut self.mistakes),
        }
    }

    /// The methods that wait, or wait for one that does.
    fn waiting(&self) -> BTreeSet<String> {
        let mut waits: BTreeSet<String> = self
            .methods
            .iter()
            .filter(|m| m.lines.iter().any(|l| l.text.contains(WAITS)))
            .map(|m| m.name.clone())
            .collect();
        loop {
            let more: Vec<String> = self
                .methods
                .iter()
                .filter(|m| !waits.contains(&m.name))
                .filter(|m| {
                    m.lines.iter().any(|l| {
                        l.text
                            .split(CALL)
                            .skip(1)
                            .step_by(2)
                            .any(|name| waits.contains(name))
                    })
                })
                .map(|m| m.name.clone())
                .collect();
            if more.is_empty() {
                return waits;
            }
            waits.extend(more);
        }
    }
}

/// A line with its marks turned into Cas.
fn said_out(text: &str, waits: &BTreeSet<String>) -> String {
    let mut out = String::new();
    for (n, piece) in text.split(CALL).enumerate() {
        if n % 2 == 0 {
            out.push_str(piece);
        } else if waits.contains(piece) {
            out.push_str("await ");
        }
    }
    out.replace(WAITS, "")
}

/// A value where a sign or a `.` follows it.
fn beside(ex: &Ex) -> String {
    if ex.bare {
        format!("flowPlace({})", ex.text.trim_matches(['[', ']']))
    } else if ex.text.starts_with('-') {
        format!("({})", ex.text)
    } else {
        ex.text.clone()
    }
}

/// A type in a sentence.
fn said(ty: &Type) -> String {
    match ty.kind {
        _ if ty.many => format!("a {}", ty.name()),
        Kind::Words | Kind::Any | Kind::Item => ty.name(),
        Kind::Entity => "an entity".to_string(),
        _ => format!("a {}", ty.name()),
    }
}

fn unknown(kind: &str) -> String {
    format!(
        "This Cascade doesn't know a node called {kind}. The flow was made with another version; update Cascade, or take the node away."
    )
}

/// Whether Cas `text` uses the name `word`, outside its words in quotes and
/// not as something's own (`Tag.Player`).
fn names_word(text: &str, word: &str) -> bool {
    text.lines().any(|line| {
        if line.trim_start().starts_with("--") {
            return false;
        }
        let mut quoted = false;
        let mut before = ' ';
        let mut start = None;
        let mut found = false;
        let mut escaped = false;
        for (at, c) in line.char_indices().chain([(line.len(), ' ')]) {
            let letter = c.is_alphanumeric() || c == '_';
            if quoted {
                if c == '"' && !escaped {
                    quoted = false;
                }
                escaped = c == '\\' && !escaped;
                before = c;
                continue;
            }
            match (letter, start) {
                (true, None) => start = Some((at, before)),
                (false, Some((from, prior))) => {
                    found |= &line[from..at] == word && prior != '.';
                    start = None;
                }
                _ => {}
            }
            quoted = c == '"';
            before = c;
        }
        found
    })
}

#[derive(Default)]
struct Writer {
    text: String,
    lines: Vec<Option<At>>,
}

impl Writer {
    fn line(&mut self, depth: usize, text: &str, at: Option<&At>) {
        for _ in 0..depth {
            self.text.push_str("    ");
        }
        self.text.push_str(text);
        self.text.push('\n');
        self.lines.push(at.cloned());
    }
}
