//! Components written in code: a plain `module` in a
//! project's `.cas` files, put on an entity with its fields' values chosen in
//! the editor and saved with the entity.
//!
//! - A [`Component`] is a module's name and the values saved for its fields,
//!   each kept loosely as a level file writes it ([`Saved`]) and read by the
//!   field's type when the game starts, so a value saved for a field since
//!   renamed, removed or changed to another type is kept, not lost
//!   ([`problems`] says which).
//! - A project's code is every `.cas` file in its folder, loaded together
//!   through a hidden first file that imports each ([`root`]), so every
//!   module in them, exported or not, can be put on an entity.
//! - What each module offers ([`Module`], [`Field`], [`Type`]) comes from
//!   Cas's own `cas info`, without running anything ([`modules`]).

use std::collections::{BTreeMap, BTreeSet};

/// A value saved for a field, as a level file writes it. Which of Cas's
/// types it is comes from the field it's for: a [`Saved::Text`] is words
/// for a `string` and an option's path for a state (`Idle`,
/// `Combat.Melee`); [`Saved::Numbers`] is a `Vector2`'s two or a
/// `Colour`'s four (red, green, blue, alpha, each 0 to 1).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Saved {
    /// A whole number.
    Int(i64),
    /// A number.
    Float(f64),
    /// True or false.
    Bool(bool),
    /// Words, or an option's path.
    Text(String),
    /// A vector's or a colour's numbers.
    Numbers(Vec<f64>),
}

/// A module written in code, put on an entity: the module's name and the
/// values chosen for its fields; a field with none starts as its code says.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Component {
    /// The module, as written in its file.
    pub module: String,
    /// Values chosen in the editor, by field name.
    pub values: BTreeMap<String, Saved>,
}

impl Component {
    /// The module `module`, every field as its code starts it.
    pub fn new(module: &str) -> Self {
        Self {
            module: module.to_string(),
            values: BTreeMap::new(),
        }
    }
}

/// The hidden first file a project's code is loaded through: it imports
/// everything each of the project's files exports, which loads them all.
pub const ROOT: &str = "(the project's code)";

/// The most `.cas` files a project's code is loaded from.
pub const MAX_FILES: usize = 1_000;

/// The folder a game keeps Cas libraries in, each a folder of its own.
pub const LIBRARIES: &str = "libraries/";

/// The text of the hidden first file for a project's `.cas` files, each
/// named as Cas names it (`player`, `enemies/goblin`). Files in the
/// `libraries` folder are left out: a game's files use a library by its
/// name (`import Button from "cas-kit";`), never by its files' paths.
pub fn root(files: &[String]) -> String {
    let mut text = String::new();
    for file in files.iter().filter(|f| !f.starts_with(LIBRARIES)) {
        text.push_str(&format!("import all from \"{file}\";\n"));
    }
    text.push_str("end\n");
    text
}

/// A `.cas` file's path in the project (`enemies/goblin.cas`) as Cas names
/// it (`enemies/goblin`), or `None` for a path Cas can't import: Cas's
/// own rule, letters, digits, `_`, `-`, spaces and `.` in each name, and no
/// `..` or empty folder.
pub fn cas_name(path: &str) -> Option<String> {
    let name = path.strip_suffix(".cas")?;
    let good = |part: &str| {
        !part.is_empty()
            && part != ".."
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' ' | '.'))
    };
    name.split('/').all(good).then(|| name.to_string())
}

/// A saved entity file's path (`enemies/slime.centity`) as Cas names its
/// built-in code (`enemies/slime.centity`), or `None` for a path Cas can't
/// import.
pub fn built_in_name(path: &str) -> Option<String> {
    path.ends_with(".centity")
        .then(|| cas_name(&format!("{path}.cas")))
        .flatten()
}

/// The saved entity file whose built-in code Cas shows as `shown`
/// (`enemies/slime.centity.cas` is `enemies/slime.centity`), if it's built-in
/// code.
pub fn built_in_file(shown: &str) -> Option<&str> {
    shown
        .strip_suffix(".cas")
        .filter(|path| path.ends_with(".centity"))
}

/// What a field holds, as the editor shows and saves it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Type {
    /// An `int`.
    Int,
    /// A `float`.
    Float,
    /// A `bool`.
    Bool,
    /// A `string`.
    Text,
    /// A `Vector2`.
    Vector2,
    /// A `Colour`.
    Colour,
    /// One of a state's options.
    Option {
        /// The state's name.
        state: String,
        /// Each option's path, in order.
        options: Vec<String>,
    },
    /// Anything else (an array, a module, an entity…), set in code only:
    /// its type as Cas writes it.
    Other(String),
}

impl Type {
    /// Whether `saved` is a value of this type.
    pub fn fits(&self, saved: &Saved) -> bool {
        match (self, saved) {
            (Type::Int, Saved::Int(_)) | (Type::Bool, Saved::Bool(_)) => true,
            (Type::Float, Saved::Float(x)) => x.is_finite(),
            (Type::Float, Saved::Int(_)) => true,
            (Type::Text, Saved::Text(_)) => true,
            (Type::Vector2, Saved::Numbers(n)) => n.len() == 2 && n.iter().all(|x| x.is_finite()),
            (Type::Colour, Saved::Numbers(n)) => {
                n.len() == 4 && n.iter().all(|x| (0.0..=1.0).contains(x))
            }
            (Type::Option { options, .. }, Saved::Text(path)) => options.contains(path),
            _ => false,
        }
    }

    /// The value a field of this type starts with when its code gives it
    /// none written out plainly: 0, false, no words, `[0, 0]`, white, the
    /// state's first option.
    pub fn plain_start(&self) -> Option<Saved> {
        Some(match self {
            Type::Int => Saved::Int(0),
            Type::Float => Saved::Float(0.0),
            Type::Bool => Saved::Bool(false),
            Type::Text => Saved::Text(String::new()),
            Type::Vector2 => Saved::Numbers(vec![0.0, 0.0]),
            Type::Colour => Saved::Numbers(vec![1.0, 1.0, 1.0, 1.0]),
            Type::Option { options, .. } => Saved::Text(options.first()?.clone()),
            Type::Other(_) => return None,
        })
    }

    /// Whether the editor can show and set it.
    pub fn is_shown(&self) -> bool {
        !matches!(self, Type::Other(_))
    }
}

/// A module's field, as Properties shows it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Field {
    /// Its name, as written.
    pub name: String,
    /// What it holds.
    pub ty: Type,
    /// Its starting value when its code writes it out plainly; `None` when
    /// it's worked out from other values.
    pub start: Option<Saved>,
    /// Its range, from its hints: a slider keeps a value inside it.
    pub range: Option<(f64, f64)>,
    /// What it's for, from its hints.
    pub tip: Option<String>,
    /// The heading it's under, from its hints.
    pub group: Option<String>,
}

/// A module that can be put on an entity: a plain `module` in one of the
/// project's files.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Module {
    /// Its name, as written.
    pub name: String,
    /// Its file, as shown (`player.cas`).
    pub file: String,
    /// Its line in that file.
    pub line: usize,
    /// Its fields Properties shows (not private or static), in the order
    /// written, those it gets with `like` first.
    pub fields: Vec<Field>,
    /// Its methods a link may run (not private or static), in the order
    /// written.
    pub methods: Vec<Signature>,
    /// Its events, in the order written.
    pub events: Vec<Signature>,
}

/// A method's or an event's name and the types of what it takes, in
/// order, as Cas writes them (`Entity`, `int`).
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Signature {
    /// Its name, as written.
    pub name: String,
    /// The type of each value it takes, in order.
    pub takes: Vec<String>,
}

impl Signature {
    /// As people read it: `open(Entity)`, `ring()`.
    pub fn shown(&self) -> String {
        format!("{}({})", self.name, self.takes.join(", "))
    }
}

/// What a method or event, of the type `ty` as `cas info` writes it
/// (`method int(int a, Entity who)`, `event(int times)`), takes: each
/// value's type, in order.
pub fn takes(ty: &str) -> Vec<String> {
    let Some(inside) = ty.strip_suffix(')') else {
        return Vec::new();
    };
    // The values' list is the last bracket's: find its opening.
    let mut depth = 0;
    let mut open = None;
    for (at, c) in inside.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' if depth == 0 => {
                open = Some(at);
                break;
            }
            '(' => depth -= 1,
            _ => {}
        }
    }
    let Some(open) = open else {
        return Vec::new();
    };
    let list = &inside[open + 1..];
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0, 0);
    for (at, c) in list.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&list[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&list[start..]);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| match p.rsplit_once(' ') {
            Some((ty, _name)) => ty.trim().to_string(),
            None => p.to_string(),
        })
        .collect()
}

impl Module {
    /// Its field called `name`.
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }
}

/// Every module the files numbered `ours` in `info` offer as components:
/// their plain (not `single`) modules, each with its fields, sorted by
/// name. The library's modules and the hidden first file's aren't among
/// them.
pub fn modules(info: &cas::info::Info, ours: &BTreeSet<usize>) -> Vec<Module> {
    let defs = &info.definitions;
    let by_id: BTreeMap<usize, &cas::info::Definition> = defs.iter().map(|d| (d.id, d)).collect();
    let mut found: Vec<Module> = defs
        .iter()
        .filter(|d| d.kind == "module" && !d.single && ours.contains(&d.at.file))
        .map(|d| Module {
            name: d.name.clone(),
            file: info.files.get(d.at.file).cloned().unwrap_or_default(),
            line: d.at.line,
            fields: d
                .members
                .iter()
                .filter(|m| m.kind == "field" && !m.private && !m.is_static)
                .filter_map(|m| by_id.get(&m.definition?))
                .map(|f| field_of(f, defs))
                .collect(),
            methods: signatures(d, "method", &by_id),
            events: signatures(d, "event", &by_id),
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name).then(a.file.cmp(&b.file)));
    found
}

/// A `single module` in one of the project's files: code for the whole
/// game, made once as the game starts, on no entity.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Single {
    /// Its name, as written.
    pub name: String,
    /// Its file, as shown (`score.cas`).
    pub file: String,
    /// Its line in that file.
    pub line: usize,
    /// The names of its fields that can change, in the order written.
    pub fields: Vec<String>,
    /// Those of the ones that can't: a `lock` whose value is written out. A
    /// saved game leaves them to the code, which may have others by then.
    pub fixed: Vec<String>,
}

/// Every `single module` in the files numbered `ours` in `info`, sorted
/// by name.
pub fn singles(info: &cas::info::Info, ours: &BTreeSet<usize>) -> Vec<Single> {
    let by_id: BTreeMap<usize, &cas::info::Definition> =
        info.definitions.iter().map(|d| (d.id, d)).collect();
    let mut found: Vec<Single> = info
        .definitions
        .iter()
        .filter(|d| d.kind == "module" && d.single && ours.contains(&d.at.file))
        .map(|d| {
            let is_fixed = |m: &&cas::info::Member| {
                let made = m.definition.and_then(|id| by_id.get(&id));
                made.is_some_and(|made| made.locked && matches!(made.start, Some(Some(_))))
            };
            let fields = d.members.iter().filter(|m| m.kind == "field");
            let (fixed, fields): (Vec<_>, Vec<_>) = fields.partition(is_fixed);
            let names =
                |of: Vec<&cas::info::Member>| of.into_iter().map(|m| m.name.clone()).collect();
            Single {
                name: d.name.clone(),
                file: info.files.get(d.at.file).cloned().unwrap_or_default(),
                line: d.at.line,
                fields: names(fields),
                fixed: names(fixed),
            }
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name).then(a.file.cmp(&b.file)));
    found
}

/// The module `module`'s members of the kind `kind` (`method`, `event`)
/// as signatures, in the order written: not private or static ones.
fn signatures(
    module: &cas::info::Definition,
    kind: &str,
    by_id: &BTreeMap<usize, &cas::info::Definition>,
) -> Vec<Signature> {
    module
        .members
        .iter()
        .filter(|m| m.kind == kind && !m.private && !m.is_static)
        .filter_map(|m| by_id.get(&m.definition?))
        .map(|d| Signature {
            name: d.name.clone(),
            takes: takes(&d.ty),
        })
        .collect()
}

/// The events of the library's `Entity` in `info`, which every entity
/// sends (`Entered`, `Landed`, `Frame`).
pub fn entity_events(info: &cas::info::Info) -> Vec<Signature> {
    let defs = &info.definitions;
    let by_id: BTreeMap<usize, &cas::info::Definition> = defs.iter().map(|d| (d.id, d)).collect();
    let library = info
        .files
        .iter()
        .position(|f| *f == format!("{}.cas", crate::bridge::LIBRARY));
    defs.iter()
        .find(|d| d.kind == "module" && d.name == "Entity" && Some(d.at.file) == library)
        .map(|entity| signatures(entity, "event", &by_id))
        .unwrap_or_default()
}

/// A field's definition as Properties shows it.
fn field_of(def: &cas::info::Definition, defs: &[cas::info::Definition]) -> Field {
    let ty = type_of(&def.ty, defs);
    let start = match &def.start {
        Some(Some(start)) => saved_start(start, &ty),
        _ => None,
    };
    let range = def.hints.range.as_ref().and_then(|(low, high)| {
        let low: f64 = low.parse().ok()?;
        let high: f64 = high.parse().ok()?;
        (low.is_finite() && high.is_finite() && low <= high).then_some((low, high))
    });
    Field {
        name: def.name.clone(),
        ty,
        start,
        range,
        tip: def.hints.tip.clone(),
        group: def.hints.group.clone(),
    }
}

/// A state's options' paths, in order.
fn options_of(state: &cas::info::Definition, defs: &[cas::info::Definition]) -> Vec<String> {
    defs.iter()
        .filter(|d| d.kind == "option" && d.inside == Some(state.id))
        .filter_map(|d| d.path.clone())
        .collect()
}

/// The type Cas writes as `ty`, for the editor.
fn type_of(ty: &str, defs: &[cas::info::Definition]) -> Type {
    match ty {
        "int" => return Type::Int,
        "float" => return Type::Float,
        "bool" => return Type::Bool,
        "string" => return Type::Text,
        "Vector2" => return Type::Vector2,
        "Colour" => return Type::Colour,
        _ => {}
    }
    let state = defs.iter().find(|d| d.kind == "state" && d.name == ty);
    match state {
        Some(state) => Type::Option {
            state: ty.to_string(),
            options: options_of(state, defs),
        },
        None => Type::Other(ty.to_string()),
    }
}

/// A plain starting value as the editor saves it, if it fits the type.
fn saved_start(start: &cas::info::start::Start, ty: &Type) -> Option<Saved> {
    use cas::info::start::Start;
    let saved = match start {
        Start::Int(digits) => match ty {
            Type::Float => Saved::Float(digits.parse().ok()?),
            _ => Saved::Int(digits.parse().ok()?),
        },
        Start::Float(x) => Saved::Float(*x),
        Start::Bool(b) => Saved::Bool(*b),
        Start::Text(t) => Saved::Text(t.clone()),
        Start::Vector2(v) => Saved::Numbers(v.to_vec()),
        Start::Colour(c) => Saved::Numbers(c.to_vec()),
        Start::Option { option, .. } => Saved::Text(option.clone()),
        Start::BigInt(_) | Start::Nothing | Start::Vector3(_) | Start::Rotation(_) => {
            return None;
        }
    };
    ty.fits(&saved).then_some(saved)
}

/// A mistake in the game's code, found before it runs: its file as shown
/// (`player.cas`, or [`ROOT`]), its line and what's wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeMistake {
    /// Its file, as shown.
    pub file: String,
    /// Its line in that file.
    pub line: usize,
    /// What's wrong, in Cas's words.
    pub words: String,
}

/// Checks a program whose first file is `text` (shown as `shown`: `scene.cas`,
/// or [`ROOT`] for a project's), with game code's `library` and the game's
/// `others` files (each named as Cas imports it, with its text), as the
/// game will run it: its mistakes, and the modules its files other than
/// the library and the hidden first file offer as components.
pub fn check(text: &str, shown: &str, others: &[(String, String)], library: &str) -> Found {
    let files = || {
        let mut files = cas::project::InMemory::default();
        files
            .files
            .insert(crate::bridge::LIBRARY.to_string(), library.to_string());
        for (name, text) in others {
            files.files.insert(name.clone(), text.clone());
        }
        files
    };
    let name = cas_main_name(shown);
    // Read as the engine runs it, as Cas's host, so `entity` is known and
    // every mistake found is a real one.
    let info = cas::info::gather_hosted(shown, name, text, &mut files(), &crate::bridge::host());
    let mistakes = info
        .mistakes
        .iter()
        .map(|m| CodeMistake {
            file: info.files.get(m.pos.file).cloned().unwrap_or_default(),
            line: m.pos.line,
            words: m.message.clone(),
        })
        .collect();
    let library_shown = format!("{}.cas", crate::bridge::LIBRARY);
    let ours = info
        .files
        .iter()
        .enumerate()
        .filter(|(_, f)| **f != library_shown && f.as_str() != ROOT)
        .map(|(n, _)| n)
        .collect();
    Found {
        mistakes,
        modules: modules(&info, &ours),
        singles: singles(&info, &ours),
        entity_events: entity_events(&info),
        links: code_links(&info, &ours),
        lists: lists(&info, &ours),
        states: info
            .definitions
            .iter()
            .filter(|d| d.kind == "state" && ours.contains(&d.at.file))
            .map(|d| CodeState {
                name: d.name.clone(),
                file: info.files.get(d.at.file).cloned().unwrap_or_default(),
                options: options_of(d, &info.definitions),
                exported: d.exported,
            })
            .collect(),
    }
}

/// What checking a game's code found ([`check`]).
#[derive(Debug, Clone, Default)]
pub struct Found {
    /// Its mistakes: none means it runs.
    pub mistakes: Vec<CodeMistake>,
    /// What each module offers as a component.
    pub modules: Vec<Module>,
    /// The code for the whole game: every `single module`, made once.
    pub singles: Vec<Single>,
    /// The events every entity sends itself (`Entered`, `Landed`).
    pub entity_events: Vec<Signature>,
    /// The links written in the game's files.
    pub links: Vec<CodeLink>,
    /// The states its files make.
    pub states: Vec<CodeState>,
    /// The lists its single modules keep.
    pub lists: Lists,
}

/// The game's own lists a screen's list can show.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lists {
    /// Each as game code names it (`Bag.slots`), and what each of its items
    /// is (`Slot`).
    pub kept: Vec<(String, String)>,
    /// The types an item can be: the data blocks, states and modules files
    /// export, sorted.
    pub types: Vec<String>,
}

/// The lists every exported single module in the files numbered `ours` keeps.
fn lists(info: &cas::info::Info, ours: &BTreeSet<usize>) -> Lists {
    let by_id: BTreeMap<usize, &cas::info::Definition> =
        info.definitions.iter().map(|d| (d.id, d)).collect();
    let mut found = Lists::default();
    let exported = |d: &&cas::info::Definition| d.exported && ours.contains(&d.at.file);
    for made in info.definitions.iter().filter(exported) {
        match made.kind {
            "data" | "state" => found.types.push(made.name.clone()),
            "module" if !made.single => found.types.push(made.name.clone()),
            "module" => {
                for field in made
                    .members
                    .iter()
                    .filter(|m| m.kind == "field" && !m.private)
                {
                    let ty = field
                        .definition
                        .and_then(|id| by_id.get(&id))
                        .map(|d| &d.ty);
                    let each = ty.and_then(|ty| ty.strip_prefix("Array(")?.strip_suffix(')'));
                    if let Some(each) = each {
                        let list = format!("{}.{}", made.name, field.name);
                        found.kept.push((list, each.to_string()));
                    }
                }
            }
            _ => {}
        }
    }
    found.types.sort();
    found.types.dedup();
    found
}

/// A state one of the game's files makes (`state Tool = [Hoe, Can];`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CodeState {
    /// Its name.
    pub name: String,
    /// Its file, as shown (`farmer.cas`).
    pub file: String,
    /// Each option's path, in order.
    pub options: Vec<String>,
    /// Whether other files can use it.
    pub exported: bool,
}

/// A `link` (or `unlink`) written in one of the game's files, as Cas's
/// checker placed it: for the Links tab.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CodeLink {
    /// `unlink` rather than `link`.
    pub unlink: bool,
    /// The event's name, as written.
    pub event: String,
    /// Where the event is from, as `cas info` says: `host` for the
    /// entity's own (`entity.Frame`), `self`, `field`, `game` (game-wide)
    /// and the rest, or `unknown`.
    pub from: String,
    /// What it's from, as written (`entity`, `door`), if anything.
    pub from_name: Option<String>,
    /// The method it runs.
    pub method: String,
    /// The module it's written in, if any (none at the top of a file).
    pub module: Option<String>,
    /// Its file, as shown (`zone.cas`).
    pub file: String,
    /// Its line in that file.
    pub line: usize,
}

impl CodeLink {
    /// Its event as written: `entity.Frame`, `door.Opened`, `Scored`.
    pub fn event_written(&self) -> String {
        match &self.from_name {
            Some(name) => format!("{name}.{}", self.event),
            None => self.event.clone(),
        }
    }
}

/// The links written in the files numbered `ours` in `info`.
fn code_links(info: &cas::info::Info, ours: &BTreeSet<usize>) -> Vec<CodeLink> {
    info.links
        .iter()
        .filter(|l| ours.contains(&l.at.file))
        .map(|l| CodeLink {
            unlink: l.unlink,
            event: l.event.clone(),
            from: l.from.to_string(),
            from_name: l.from_name.clone(),
            method: l.method.clone(),
            module: l.module.clone(),
            file: info.files.get(l.at.file).cloned().unwrap_or_default(),
            line: l.at.line,
        })
        .collect()
}

/// The name Cas is given for a program's first file, shown as `shown`.
pub fn cas_main_name(shown: &str) -> &str {
    if shown == ROOT {
        "(root)"
    } else {
        shown.strip_suffix(".cas").unwrap_or(shown)
    }
}

/// Something wrong with a component, for Problems.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// No module of its name is in the project's code.
    NoModule,
    /// A value is saved for a field the module no longer has.
    NoField(String),
    /// A value is saved that the field can no longer hold.
    Misfit(String),
}

impl Trouble {
    /// What's wrong in words, for the component `module` on `entity`.
    pub fn words(&self, entity: &str, module: &str) -> String {
        match self {
            Trouble::NoModule => format!(
                "{entity} has the component {module}, but no file of the game's code has a \
                 module called {module}: it isn't put on {entity} while playing. Rename it in \
                 the code back, or remove the component."
            ),
            Trouble::NoField(field) => format!(
                "{entity}'s {module} keeps a value for {field}, which {module} no longer has: \
                 the value waits, in case the field comes back. Forget it on the card if it \
                 was renamed or removed for good."
            ),
            Trouble::Misfit(field) => format!(
                "{entity}'s {module} keeps a value for {field} that {field} can no longer \
                 hold, so it starts as its code says. Set it again, or forget the old value \
                 on the card."
            ),
        }
    }
}

/// What's wrong with `component`, given the project's `modules`.
pub fn troubles(component: &Component, modules: &[Module]) -> Vec<Trouble> {
    let Some(module) = modules.iter().find(|m| m.name == component.module) else {
        return vec![Trouble::NoModule];
    };
    component
        .values
        .iter()
        .filter_map(|(name, saved)| match module.field(name) {
            None => Some(Trouble::NoField(name.clone())),
            Some(field) if !field.ty.fits(saved) => Some(Trouble::Misfit(name.clone())),
            Some(_) => None,
        })
        .collect()
}

/// The values to give `component` as its module is put on an entity: each
/// saved value its field can hold, by name, with the field's type.
pub fn values_for<'m>(component: &Component, module: &'m Module) -> Vec<(&'m Field, Saved)> {
    module
        .fields
        .iter()
        .filter_map(|field| {
            let saved = component.values.get(&field.name)?;
            field.ty.fits(saved).then(|| (field, saved.clone()))
        })
        .collect()
}

#[cfg(test)]
#[path = "code_tests.rs"]
mod tests;
