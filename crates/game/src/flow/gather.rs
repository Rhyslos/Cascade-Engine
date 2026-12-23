//! Making some nodes into one: they move inside a new node of the flow's
//! own, which takes in the values that came in to them, gives back those
//! that went out, and stands where they stood.

use super::naming::Thing;
use super::shape::{Known, View};
use super::types::{Kind, Type};
use super::{Flow, Node, Own, Page, Value, Variable, Wire, usable_name};
use std::collections::{BTreeMap, BTreeSet};

/// The ways out that run again and again, coming back after each.
const AGAIN: &[(&str, &str)] = &[("forEach", "each"), ("repeat", "each")];

/// A name code can use from words shown on a node (`How many` is
/// `howMany`), or `other` when nothing's left of them.
fn code_name(words: &str, other: &str) -> String {
    let mut name = String::new();
    for word in words.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut letters = word.chars();
        if let Some(first) = letters.next() {
            if name.is_empty() {
                name.push(first.to_ascii_lowercase());
            } else {
                name.push(first.to_ascii_uppercase());
            }
            name.push_str(letters.as_str());
        }
    }
    if usable_name(&name) {
        name
    } else {
        other.to_string()
    }
}

/// The type an own node keeps for a value: the one known, or whole numbers
/// for one nothing says anything of.
fn kept(ty: &Type) -> Type {
    if ty.is_open() {
        Type {
            many: ty.many,
            ..Type::one(Kind::Whole)
        }
    } else {
        ty.clone()
    }
}

/// `name`, or the first of `name2`, `name3`… not in `taken`; then taken.
fn free(taken: &mut BTreeSet<String>, name: &str) -> String {
    let found = std::iter::once(name.to_string())
        .chain((2..).map(|n| format!("{name}{n}")))
        .find(|n| !taken.contains(n))
        .unwrap_or_default();
    taken.insert(found.clone());
    found
}

/// Moves the nodes `ids` of a page (the flow's, or the own node `inside`'s)
/// into a new own node: its node's ID on the page, and its name. Or why
/// they can't be one node, and what to do.
pub fn into_one(
    flow: &mut Flow,
    inside: Option<&str>,
    ids: &[String],
    known: &Known,
) -> Result<(String, String), String> {
    super::with_room(|| gathered(flow, inside, ids, known))
}

fn gathered(
    flow: &mut Flow,
    inside: Option<&str>,
    ids: &[String],
    known: &Known,
) -> Result<(String, String), String> {
    let name = flow.free_name(&Thing::Own(String::new()), "MyNode");
    let view = View::inside(flow, inside, known);
    let page = view.page().clone();
    let has = |id: &str| ids.iter().any(|i| i == id);
    let nodes: Vec<&Node> = page.nodes.iter().filter(|n| has(&n.id)).collect();
    for node in &nodes {
        let row = view.row(node);
        if row.is_some_and(super::list::Row::is_start) || node.kind == "ownStart" {
            return Err(format!(
                "{} starts a line, so it stays outside. Pick only the nodes after it.",
                view.title(node)
            ));
        }
        if matches!(node.kind.as_str(), "state" | "end") {
            return Err(format!(
                "{} stays on its own page. Pick the nodes without it.",
                view.title(node)
            ));
        }
    }
    let takes_line = |n: &&&Node| view.row(n).is_some_and(|r| r.takes_line);
    if !nodes.iter().any(|n| takes_line(&n)) {
        return Err(
            "Nothing here runs: pick at least one node with a white line through it.".to_string(),
        );
    }
    // Where the line comes in, and where it goes on.
    let one = |wires: Vec<&Wire>, many: &str| -> Result<Option<String>, String> {
        let to: BTreeSet<&str> = wires.iter().map(|w| w.goes().0).collect();
        if to.len() > 1 {
            return Err(many.to_string());
        }
        Ok(to.first().map(ToString::to_string))
    };
    let crossing = |from_in: bool| {
        page.wires
            .iter()
            .filter(move |w| w.is_next())
            .filter(|w| has(w.leaves().0) == from_in && has(w.goes().0) != from_in)
            .collect::<Vec<_>>()
    };
    let (coming, going) = (crossing(false), crossing(true));
    let entry = one(
        coming,
        "White lines come in to these at more than one place, and one node has one way in. Pick \
         nodes that follow on from one of them.",
    )?;
    let exit = one(
        going.clone(),
        "White lines go on from these to more than one place, and one node has one way on. Pick \
         what follows too, or fewer.",
    )?;
    let entry = match entry {
        Some(id) => id,
        None => {
            let led_to = |id: &str| {
                page.wires
                    .iter()
                    .any(|w| w.is_next() && w.goes().0 == id && has(w.leaves().0))
            };
            let firsts: Vec<&&Node> = nodes
                .iter()
                .filter(|n| takes_line(n) && !led_to(&n.id))
                .collect();
            match firsts.as_slice() {
                [first] => first.id.clone(),
                _ => {
                    return Err(
                        "These aren't on one line: join them first, or pick fewer.".to_string()
                    );
                }
            }
        }
    };
    let mut ends = Ends::default();
    walk(&view, &entry, &has, &mut BTreeSet::new(), &mut ends);
    if exit.is_some() {
        if ends.out.len() < going.len() {
            return Err(
                "A line leaves from inside something that repeats. Pick what it leads to as well."
                    .to_string(),
            );
        }
        if let Some((node, way)) = ends.loose.first() {
            let title = page.node(node).map(|n| view.title(n)).unwrap_or_default();
            let way = if way == "next" { "" } else { way.as_str() };
            let at = format!("{title} {way}");
            return Err(format!(
                "One way through these stops, at {}, while another goes on; a node of your own \
                 always goes on. Pick everything to the end of the line, or join that way too.",
                at.trim()
            ));
        }
    }

    // A name of the flow's would hide it from the nodes inside.
    let mut taken: BTreeSet<String> = flow.variables.iter().map(|v| v.name.clone()).collect();
    let mut takes: Vec<Variable> = Vec::new();
    let mut gives: Vec<Variable> = Vec::new();
    let mut within = Page {
        nodes: nodes.iter().map(|n| (*n).clone()).collect(),
        ..Page::default()
    };
    let (start, end) = (free_id(&page, "start"), free_id(&page, "finish"));
    let mut around = Node {
        id: free_id(&page, "made"),
        kind: "own".to_string(),
        of: name.clone(),
        ..Node::default()
    };
    let mut outside: Vec<Wire> = Vec::new();
    // What the own node these are in takes, used in their boxes, is taken
    // in under the same name.
    if let Some(own) = view.inside {
        for take in &own.takes {
            let used = nodes.iter().any(|n| {
                (matches!(n.kind.as_str(), "get" | "set") && n.of == take.name)
                    || n.values.values().any(|v| v.variable() == Some(&take.name))
            });
            if used {
                taken.insert(take.name.clone());
                takes.push(take.clone());
                let value = Value::Text(format!("${}", take.name));
                around.values.insert(take.name.clone(), value);
            }
        }
    }
    let mut came: BTreeMap<String, String> = BTreeMap::new();
    let mut went: BTreeMap<String, String> = BTreeMap::new();
    for wire in &page.wires {
        let (from, way) = wire.leaves();
        let (to, slot) = wire.goes();
        match (has(from), has(to), slot) {
            (true, true, _) => within.wires.push(wire.clone()),
            (false, true, None) => outside.push(Wire {
                to: around.id.clone(),
                ..wire.clone()
            }),
            (true, false, None) => {
                within.wires.push(Wire {
                    to: end.clone(),
                    bends: Vec::new(),
                    ..wire.clone()
                });
            }
            (false, true, Some(slot)) => {
                let (Some(a), Some(b)) = (page.node(from), page.node(to)) else {
                    continue;
                };
                let named = came.entry(wire.from.clone()).or_insert_with(|| {
                    let given = view.answer_type(a, way);
                    let label = view
                        .answers(a)
                        .into_iter()
                        .find(|x| x.key == way)
                        .map(|x| x.label)
                        .filter(|l| !l.is_empty())
                        .unwrap_or_else(|| view.title(a));
                    let into = view.slot(b, slot).map(|s| view.slot_type(b, &s));
                    let ty = if given.is_open() {
                        into.unwrap_or(given)
                    } else {
                        given
                    };
                    let named = free(&mut taken, &code_name(&label, "value"));
                    takes.push(Variable::new(&named, &kept(&ty).write()));
                    outside.push(Wire {
                        to: format!("{}.{named}", around.id),
                        ..wire.clone()
                    });
                    named
                });
                within.wires.push(Wire {
                    from: format!("{start}.{named}"),
                    to: wire.to.clone(),
                    bends: Vec::new(),
                });
            }
            (true, false, Some(_)) => {
                let Some(a) = page.node(from) else { continue };
                let named = went.entry(wire.from.clone()).or_insert_with(|| {
                    let label = view
                        .answers(a)
                        .into_iter()
                        .find(|x| x.key == way)
                        .map(|x| x.label)
                        .filter(|l| !l.is_empty())
                        .unwrap_or_else(|| view.title(a));
                    let named = free(&mut taken, &code_name(&label, "answer"));
                    let ty = kept(&view.answer_type(a, way));
                    gives.push(Variable::new(&named, &ty.write()));
                    within.wires.push(Wire {
                        from: wire.from.clone(),
                        to: format!("{end}.{named}"),
                        bends: Vec::new(),
                    });
                    named
                });
                outside.push(Wire {
                    from: format!("{}.{named}", around.id),
                    ..wire.clone()
                });
            }
            (false, false, _) => outside.push(wire.clone()),
        }
    }
    if let Some(exit) = &exit {
        outside.push(Wire {
            from: format!("{}.next", around.id),
            to: exit.clone(),
            bends: Vec::new(),
        });
    } else {
        // Every way that stops comes to the end, which gives back.
        for (node, way) in &ends.loose {
            within.wires.push(Wire {
                from: format!("{node}.{way}"),
                to: end.clone(),
                bends: Vec::new(),
            });
        }
    }
    within.wires.push(Wire {
        from: format!("{start}.next"),
        to: entry.clone(),
        bends: Vec::new(),
    });
    // The start before them and the end after, on the entry's row.
    let (left, right) = nodes
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, r), n| (l.min(n.x), r.max(n.x)));
    let row = page.node(&entry).map_or(0.0, |n| n.y);
    let top = nodes.iter().map(|n| n.y).fold(f32::MAX, f32::min);
    let ends = [
        (&start, "ownStart", left - 240.0),
        (&end, "end", right + 272.0),
    ];
    for (id, kind, x) in ends {
        within.nodes.push(Node {
            id: id.clone(),
            kind: kind.to_string(),
            x,
            y: row,
            ..Node::default()
        });
    }
    (around.x, around.y) = (left, if takes.is_empty() { row } else { top });
    let made = around.id.clone();
    flow.own.push(Own {
        name: name.clone(),
        takes,
        gives,
        page: within,
    });
    let page = flow.page_in_mut(inside);
    page.nodes.retain(|n| !has(&n.id));
    page.nodes.push(around);
    page.wires = outside;
    Ok((made, name))
}

/// `base`, or `base2`, `base3`…: an ID no node has.
fn free_id(page: &Page, base: &str) -> String {
    std::iter::once(base.to_string())
        .chain((2..).map(|n| format!("{base}{n}")))
        .find(|id| page.node(id).is_none())
        .unwrap_or_default()
}

/// Where the lines through some nodes end.
#[derive(Default)]
struct Ends {
    /// The ways that lead out of them, each once.
    out: BTreeSet<(String, String)>,
    /// The ways that stop, joined to nothing.
    loose: Vec<(String, String)>,
}

/// Follows the lines from `id` through the nodes `has` holds, but not into
/// what repeats, whose end only comes back.
fn walk(
    view: &View<'_>,
    id: &str,
    has: &impl Fn(&str) -> bool,
    seen: &mut BTreeSet<String>,
    ends: &mut Ends,
) {
    if !seen.insert(id.to_string()) {
        return;
    }
    let page = view.page();
    let Some(node) = page.node(id) else { return };
    for way in view.ways(node) {
        if AGAIN.contains(&(node.kind.as_str(), way.key.as_str())) {
            continue;
        }
        match page.out_of(id, &way.key).map(|w| page.wires[w].goes().0) {
            Some(to) if has(to) => walk(view, to, has, seen, ends),
            Some(_) => {
                ends.out.insert((id.to_string(), way.key));
            }
            None => ends.loose.push((id.to_string(), way.key)),
        }
    }
}
