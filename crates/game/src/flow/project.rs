//! All of a game's flows at once: what they know of the game and of each
//! other, and each one's Cas, ready to load beside the game's code.

use super::shape::{Known, KnownModule};
use super::to_cas::{At, FlowMistake, to_cas};
use super::types::{Kind, Type};
use super::{EXTENSION, Flow, usable_name};
use crate::bridge::Names;
use std::collections::BTreeSet;

/// A flow of the game, by its file's name as Cas imports it (`code/Slime`).
#[derive(Debug, Clone, PartialEq)]
pub struct GameFlow {
    /// Its file, as Cas imports it: its path without `.cflow`.
    pub file: String,
    /// The flow.
    pub flow: Flow,
}

/// A flow made into Cas.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MadeFlow {
    /// Its file, as Cas imports it.
    pub file: String,
    /// The Cas; empty when the flow is left out of the game.
    pub text: String,
    /// The node each line is from.
    pub lines: Vec<Option<At>>,
    /// What's wrong with it.
    pub mistakes: Vec<FlowMistake>,
}

/// A flow's module's name: its file's, without its folders.
pub fn module_name(file: &str) -> &str {
    file.rsplit('/').next().unwrap_or(file)
}

/// A flow's file's path (`code/Slime.cflow`) as Cas imports it
/// (`code/Slime`), or `None` for a path Cas can't import.
pub fn cas_name(path: &str) -> Option<String> {
    let name = path.strip_suffix(EXTENSION)?.strip_suffix('.')?;
    crate::code::cas_name(&format!("{name}.cas"))
}

/// What flows know of the game: its library's text, its names, its tables,
/// its code files (each named as Cas imports it, with its text) and the
/// other flows.
pub fn known(
    library: &str,
    names: &Names,
    tables: &[(String, crate::tables::Table)],
    code: &[(String, String)],
    flows: &[GameFlow],
) -> Known {
    let mut known = Known::from_library(library);
    known.buttons = names.screen_events.clone();
    known.cells = names
        .cell_values
        .iter()
        .map(|(name, kind)| {
            let kind = match kind {
                crate::tiles::ValueKind::YesNo => Kind::Bool,
                crate::tiles::ValueKind::Number => Kind::Number,
                crate::tiles::ValueKind::Words => Kind::Words,
            };
            (name.clone(), kind)
        })
        .collect();
    known.tables = tables
        .iter()
        .filter(|(_, t)| known.library.contains(&t.row_name))
        .map(|(_, table)| {
            let columns = table
                .columns
                .iter()
                .map(|c| {
                    let ty = match c.kind {
                        crate::tables::Kind::Whole => Type::one(Kind::Whole),
                        crate::tables::Kind::Number => Type::one(Kind::Number),
                        crate::tables::Kind::Words => Type::one(Kind::Words),
                        crate::tables::Kind::Clip => Type::choice("Clip"),
                    };
                    (c.name.clone(), ty)
                })
                .collect();
            (table.row_name.clone(), columns)
        })
        .collect();
    from_code(&mut known, library, code);
    for GameFlow { file, flow } in flows {
        from_flow(&mut known, file, flow);
    }
    known
}

/// Adds the game's code files' modules and states.
fn from_code(known: &mut Known, library: &str, code: &[(String, String)]) {
    if code.is_empty() {
        return;
    }
    let files: Vec<String> = code.iter().map(|(n, _)| n.clone()).collect();
    let found = crate::code::check(&crate::code::root(&files), crate::code::ROOT, code, library);
    let imported = |shown: &str| shown.strip_suffix(".cas").unwrap_or(shown).to_string();
    for state in &found.states {
        known
            .options
            .entry(state.name.clone())
            .or_insert_with(|| state.options.clone());
    }
    for module in &found.modules {
        if module.file.starts_with(crate::code::LIBRARIES) {
            continue;
        }
        let fields = module
            .fields
            .iter()
            .filter_map(|field| {
                let ty = match &field.ty {
                    crate::code::Type::Int => Type::one(Kind::Whole),
                    crate::code::Type::Float => Type::one(Kind::Number),
                    crate::code::Type::Bool => Type::one(Kind::Bool),
                    crate::code::Type::Text => Type::one(Kind::Words),
                    crate::code::Type::Vector2 => Type::one(Kind::Place),
                    crate::code::Type::Colour => Type::one(Kind::Colour),
                    crate::code::Type::Option { state, .. } => {
                        match found.states.iter().find(|s| s.name == *state) {
                            Some(own) => Type::choice(&format!("{state}@{}", imported(&own.file))),
                            None => Type::choice(state),
                        }
                    }
                    crate::code::Type::Other(ty) => {
                        Type::from_cas(ty, |name| known.options.contains_key(name))?
                    }
                };
                Some((field.name.clone(), ty))
            })
            .collect();
        known.modules.push(KnownModule {
            name: module.name.clone(),
            file: imported(&module.file),
            fields,
            events: module
                .events
                .iter()
                .filter(|e| e.takes.is_empty())
                .map(|e| e.name.clone())
                .collect(),
        });
    }
}

/// Adds what a flow offers the others: its variables, events and lists.
fn from_flow(known: &mut Known, file: &str, flow: &Flow) {
    let name = module_name(file).to_string();
    for list in &flow.choices {
        known
            .options
            .entry(list.name.clone())
            .or_insert_with(|| list.options.clone());
    }
    let fields = flow
        .variables
        .iter()
        .filter(|v| !v.private)
        .map(|v| {
            let mut ty = v.typed();
            if flow.choices.iter().any(|c| c.name == ty.of) {
                ty.of = format!("{}@{file}", ty.of);
            }
            (v.name.clone(), ty)
        })
        .collect();
    known.modules.push(KnownModule {
        name,
        file: file.to_string(),
        fields,
        events: flow.events.iter().map(|e| e.name.clone()).collect(),
    });
}

/// Every flow as Cas. One whose name something else already has is left
/// out, with a mistake saying so. With `watch`, each white line tells the
/// editor as it runs.
pub fn make(flows: &[GameFlow], known: &Known, watch: bool) -> Vec<MadeFlow> {
    let mut taken: BTreeSet<&str> = known.library.iter().map(String::as_str).collect();
    taken.insert("Flow");
    let ours: BTreeSet<&str> = flows.iter().map(|f| f.file.as_str()).collect();
    let code: BTreeSet<&str> = known
        .modules
        .iter()
        .filter(|m| !ours.contains(m.file.as_str()))
        .map(|m| m.name.as_str())
        .collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    flows
        .iter()
        .map(|GameFlow { file, flow }| {
            let name = module_name(file);
            let why = if !usable_name(name) {
                Some(format!(
                    "A flow can't be called {name}, so it's left out of the game. Rename its \
                     file: a letter first, then letters and digits."
                ))
            } else if taken.contains(name) {
                Some(format!(
                    "The engine has something called {name} already, so this flow is left out \
                     of the game. Rename its file."
                ))
            } else if code.contains(name) {
                Some(format!(
                    "A code file makes a module called {name} too, so this flow is left out of \
                     the game. Rename one of them."
                ))
            } else if !seen.insert(name.to_string()) {
                Some(format!(
                    "Another flow is called {name} too, so this one is left out of the game. \
                     Rename one of them."
                ))
            } else {
                None
            };
            if let Some(words) = why {
                return MadeFlow {
                    file: file.clone(),
                    mistakes: vec![FlowMistake {
                        inside: None,
                        node: String::new(),
                        words,
                        warning: false,
                    }],
                    ..MadeFlow::default()
                };
            }
            let made = to_cas(flow, name, known, watch);
            MadeFlow {
                file: file.clone(),
                text: made.text,
                lines: made.lines,
                mistakes: made.mistakes,
            }
        })
        .collect()
}
