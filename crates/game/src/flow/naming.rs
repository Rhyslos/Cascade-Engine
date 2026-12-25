//! A flow's own things by name: what they are, a name none has yet, and
//! renaming, copying and taking one away, with everything on its pages that
//! names it following.

use super::types::Kind;
use super::{Flow, Page, Value, list, usable_name};
use std::collections::BTreeSet;

/// Something a flow has a list of.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Thing {
    /// A variable.
    Variable(String),
    /// An event.
    Event(String),
    /// A state.
    State(String),
    /// A node of its own.
    Own(String),
    /// Something the own node (first) takes in.
    Takes(String, String),
    /// Something the own node (first) gives back.
    Gives(String, String),
}

impl Thing {
    /// Its name.
    pub fn name(&self) -> &str {
        match self {
            Thing::Variable(n) | Thing::Event(n) | Thing::State(n) | Thing::Own(n) => n,
            Thing::Takes(_, n) | Thing::Gives(_, n) => n,
        }
    }

    /// The same thing under another name.
    pub fn called(&self, name: &str) -> Self {
        let name = name.to_string();
        match self {
            Thing::Variable(_) => Thing::Variable(name),
            Thing::Event(_) => Thing::Event(name),
            Thing::State(_) => Thing::State(name),
            Thing::Own(_) => Thing::Own(name),
            Thing::Takes(own, _) => Thing::Takes(own.clone(), name),
            Thing::Gives(own, _) => Thing::Gives(own.clone(), name),
        }
    }
}

impl Flow {
    /// Every name the things of the same list as `thing` can't share with
    /// it: variables, events and own nodes all become names in one module.
    fn names_beside(&self, thing: &Thing) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        match thing {
            Thing::State(_) => names.extend(self.states.iter().cloned()),
            Thing::Takes(own, _) | Thing::Gives(own, _) => {
                if let Some(own) = self.own_node(own) {
                    let all = own.takes.iter().chain(&own.gives);
                    names.extend(all.map(|v| v.name.clone()));
                }
            }
            _ => {
                names.extend(self.variables.iter().map(|v| v.name.clone()));
                names.extend(self.events.iter().map(|e| e.name.clone()));
                names.extend(self.own.iter().map(|o| o.name.clone()));
            }
        }
        names
    }

    /// Why `thing` can't be called `name`, if it can't.
    pub fn name_trouble(&self, thing: &Thing, name: &str) -> Option<String> {
        if name == thing.name() {
            return None;
        }
        if name.is_empty() {
            return Some("Give it a name.".to_string());
        }
        if !usable_name(name) || matches!(name, "entity" | "state" | "begun") {
            return Some(format!(
                "{name} can't be a name here: use a letter first, then letters and digits, and \
                 not a word Cas has already."
            ));
        }
        self.names_beside(thing)
            .contains(name)
            .then(|| format!("There's a {name} here already."))
    }

    /// `base`, or the first of `base2`, `base3`… that `thing`'s list hasn't.
    pub fn free_name(&self, thing: &Thing, base: &str) -> String {
        let taken = self.names_beside(thing);
        let base = crate::names::stem(base);
        let base = if base.is_empty() { "thing" } else { base };
        crate::names::free(base, |name| taken.contains(name))
    }

    /// Calls `thing` `now`, with every node, box and line that names it.
    pub fn rename(&mut self, thing: &Thing, now: &str) {
        let was = thing.name().to_string();
        match thing {
            Thing::Variable(_) => {
                for v in self.variables.iter_mut().filter(|v| v.name == was) {
                    v.name = now.to_string();
                }
                // A name an own node takes in hides the flow's.
                rename_variable(&mut self.page, &was, now);
                for own in &mut self.own {
                    if !own.takes.iter().any(|t| t.name == was) {
                        rename_variable(&mut own.page, &was, now);
                    }
                }
            }
            Thing::Event(_) => {
                for e in self.events.iter_mut().filter(|e| e.name == was) {
                    e.name = now.to_string();
                }
                self.nodes_about(&["send", "hear"], &was, now);
            }
            Thing::State(_) => {
                for s in self.states.iter_mut().filter(|s| **s == was) {
                    *s = now.to_string();
                }
                if self.start == was {
                    self.start = now.to_string();
                }
                self.nodes_about(&["state"], &was, now);
                self.each_page(|page| rename_state(page, &was, now));
            }
            Thing::Own(_) => {
                for o in self.own.iter_mut().filter(|o| o.name == was) {
                    o.name = now.to_string();
                }
                self.nodes_about(&["own"], &was, now);
            }
            Thing::Takes(own, _) => {
                let own = own.clone();
                if let Some(o) = self.own.iter_mut().find(|o| o.name == own) {
                    for v in o.takes.iter_mut().filter(|v| v.name == was) {
                        v.name = now.to_string();
                    }
                    rename_variable(&mut o.page, &was, now);
                    rename_end(&mut o.page, "ownStart", None, End::Out, &was, now);
                }
                self.each_page(|p| rename_end(p, "own", Some(&own), End::In, &was, now));
            }
            Thing::Gives(own, _) => {
                let own = own.clone();
                if let Some(o) = self.own.iter_mut().find(|o| o.name == own) {
                    for v in o.gives.iter_mut().filter(|v| v.name == was) {
                        v.name = now.to_string();
                    }
                    rename_end(&mut o.page, "end", None, End::In, &was, now);
                }
                self.each_page(|p| rename_end(p, "own", Some(&own), End::Out, &was, now));
            }
        }
    }

    /// Calls `thing` of another flow, `module`, `now` in the nodes about it.
    /// Whether any changed.
    pub fn rename_of(&mut self, module: &str, thing: &Thing, now: &str) -> bool {
        let kinds: &[&str] = match thing {
            Thing::Variable(_) => &["setModule"],
            Thing::Event(_) => &["hear", "send"],
            _ => return false,
        };
        let was = thing.name();
        let mut changed = false;
        self.each_page(|page| {
            let mut giving = Vec::new();
            for node in page.nodes.iter_mut().filter(|n| n.module == module) {
                if node.of == was && kinds.contains(&node.kind.as_str()) {
                    node.of = now.to_string();
                    changed = true;
                } else if node.kind == "module" {
                    giving.push(node.id.clone());
                }
            }
            if !matches!(thing, Thing::Variable(_)) {
                return;
            }
            // A Module node gives each variable by its name.
            for wire in page.wires.iter_mut().filter(|w| !w.is_next()) {
                let (id, answer) = wire.leaves();
                if answer == was && giving.iter().any(|g| g == id) {
                    wire.from = format!("{id}.{now}");
                    changed = true;
                }
            }
        });
        changed
    }

    /// What each variable and event of `before` is called now, for those
    /// called something else since, by the renames `made` in order: ones
    /// undone since are passed over.
    pub fn renamed_since(&self, before: &Self, made: &[(Thing, String)]) -> Vec<(Thing, String)> {
        let has = |flow: &Self, thing: &Thing| match thing {
            Thing::Variable(name) => flow.variable(name).is_some(),
            Thing::Event(name) => flow.events.iter().any(|e| e.name == *name),
            _ => false,
        };
        let variables = before.variables.iter();
        let variables = variables.map(|v| Thing::Variable(v.name.clone()));
        let events = before.events.iter().map(|e| Thing::Event(e.name.clone()));
        variables
            .chain(events)
            .filter(|was| !has(self, was))
            .filter_map(|was| {
                let mut now = was.clone();
                for (thing, name) in made {
                    if *thing == now {
                        now = now.called(name);
                    }
                    if has(self, &now) {
                        return Some((was, now.name().to_string()));
                    }
                }
                None
            })
            .collect()
    }

    /// Takes `thing` out of its list. The nodes about it stay, and say it's
    /// gone, so nothing on the page is lost by surprise.
    pub fn take_away(&mut self, thing: &Thing) {
        let name = thing.name();
        match thing {
            Thing::Variable(_) => self.variables.retain(|v| v.name != name),
            Thing::Event(_) => self.events.retain(|e| e.name != name),
            Thing::State(_) => {
                self.states.retain(|s| s != name);
                if self.start == name {
                    self.start.clear();
                }
            }
            Thing::Own(_) => self.own.retain(|o| o.name != name),
            Thing::Takes(own, _) => {
                if let Some(o) = self.own.iter_mut().find(|o| o.name == *own) {
                    o.takes.retain(|v| v.name != name);
                }
            }
            Thing::Gives(own, _) => {
                if let Some(o) = self.own.iter_mut().find(|o| o.name == *own) {
                    o.gives.retain(|v| v.name != name);
                }
            }
        }
    }

    /// Copies `thing` after itself under a free name: the copy.
    pub fn duplicate(&mut self, thing: &Thing) -> Thing {
        let copy = thing.called(&self.free_name(thing, thing.name()));
        let name = copy.name().to_string();
        match thing {
            Thing::Variable(was) => after(
                &mut self.variables,
                |v| v.name == *was,
                |v| {
                    v.name.clone_from(&name);
                },
            ),
            Thing::Event(was) => after(
                &mut self.events,
                |e| e.name == *was,
                |e| {
                    e.name.clone_from(&name);
                },
            ),
            Thing::State(was) => after(&mut self.states, |s| s == was, |s| s.clone_from(&name)),
            Thing::Own(was) => after(
                &mut self.own,
                |o| o.name == *was,
                |o| {
                    o.name.clone_from(&name);
                },
            ),
            Thing::Takes(own, was) | Thing::Gives(own, was) => {
                if let Some(o) = self.own.iter_mut().find(|o| o.name == *own) {
                    let list = if matches!(thing, Thing::Takes(..)) {
                        &mut o.takes
                    } else {
                        &mut o.gives
                    };
                    after(list, |v| v.name == *was, |v| v.name.clone_from(&name));
                }
            }
        }
        copy
    }

    /// Moves `thing` to before the one called `before` in its list, or to
    /// its end.
    pub fn reorder(&mut self, thing: &Thing, before: Option<&str>) {
        let name = thing.name();
        match thing {
            Thing::Variable(_) => shift(&mut self.variables, |v| &v.name, name, before),
            Thing::Event(_) => shift(&mut self.events, |e| &e.name, name, before),
            Thing::State(_) => {
                // The first state is where it starts unless another's said:
                // moving one never changes that.
                if self.start.is_empty() {
                    self.start = self.states.first().cloned().unwrap_or_default();
                }
                shift(&mut self.states, |s| s, name, before);
            }
            Thing::Own(_) => shift(&mut self.own, |o| &o.name, name, before),
            Thing::Takes(own, _) | Thing::Gives(own, _) => {
                if let Some(o) = self.own.iter_mut().find(|o| o.name == *own) {
                    let list = if matches!(thing, Thing::Takes(..)) {
                        &mut o.takes
                    } else {
                        &mut o.gives
                    };
                    shift(list, |v| &v.name, name, before);
                }
            }
        }
    }

    fn each_page(&mut self, mut change: impl FnMut(&mut Page)) {
        change(&mut self.page);
        for own in &mut self.own {
            change(&mut own.page);
        }
    }

    /// The nodes of these kinds about `was`, of this flow's own, now about
    /// `now`.
    fn nodes_about(&mut self, kinds: &[&str], was: &str, now: &str) {
        self.each_page(|page| {
            for node in &mut page.nodes {
                if kinds.contains(&node.kind.as_str()) && node.of == was && node.module.is_empty() {
                    node.of = now.to_string();
                }
            }
        });
    }
}

/// Which side of a node a line's end is on.
#[derive(Clone, Copy, PartialEq)]
enum End {
    In,
    Out,
}

/// A copy of the one `is` finds, changed by `change`, put after it.
fn after<T: Clone>(list: &mut Vec<T>, is: impl Fn(&T) -> bool, change: impl FnOnce(&mut T)) {
    if let Some(at) = list.iter().position(is) {
        let mut copy = list[at].clone();
        change(&mut copy);
        list.insert(at + 1, copy);
    }
}

fn shift<T>(list: &mut Vec<T>, name_of: impl Fn(&T) -> &String, name: &str, before: Option<&str>) {
    if before == Some(name) {
        return;
    }
    let Some(from) = list.iter().position(|t| name_of(t) == name) else {
        return;
    };
    let moved = list.remove(from);
    let to = before
        .and_then(|b| list.iter().position(|t| name_of(t) == b))
        .unwrap_or(list.len());
    list.insert(to, moved);
}

/// A variable's nodes, and the boxes it's picked in.
fn rename_variable(page: &mut Page, was: &str, now: &str) {
    for node in &mut page.nodes {
        if matches!(node.kind.as_str(), "get" | "set") && node.of == was {
            node.of = now.to_string();
        }
        for value in node.values.values_mut() {
            if value.variable() == Some(was) {
                *value = Value::Text(format!("${now}"));
            }
        }
    }
}

/// A state picked in a node's boxes, and the ways out of a Check of it.
fn rename_state(page: &mut Page, was: &str, now: &str) {
    let mut checks = Vec::new();
    let states: BTreeSet<String> = page
        .nodes
        .iter()
        .filter(|n| n.kind == "stateNow")
        .map(|n| n.id.clone())
        .collect();
    for node in &mut page.nodes {
        let slots = list::find(&node.kind).map_or(&[][..], |r| &r.slots);
        for slot in slots {
            if slot.ty.kind == Kind::Choice
                && slot.ty.of == "FlowState"
                && let Some(value) = node.values.get_mut(&slot.key)
                && value.text() == was
            {
                *value = Value::Text(now.to_string());
            }
        }
        let asks = page.wires.iter().any(|w| {
            let from = w.leaves().0;
            w.goes().0 == node.id && w.goes().1.is_some() && states.contains(from)
        });
        if asks {
            checks.push((node.id.clone(), node.kind.clone()));
            // An Is comparing the state with one picked in its box.
            for value in node.values.values_mut() {
                if node.kind == "is" && value.text() == was {
                    *value = Value::Text(now.to_string());
                }
            }
        }
    }
    for (id, kind) in checks {
        if kind == "check" {
            rename_way(page, &id, was, now);
        }
    }
}

fn rename_way(page: &mut Page, id: &str, was: &str, now: &str) {
    for wire in &mut page.wires {
        if wire.is_next() && wire.leaves() == (id, was) {
            wire.from = format!("{id}.{now}");
        }
    }
}

/// The slot or answer `was` of the nodes of `kind` (about `of`): its value,
/// and its lines.
fn rename_end(page: &mut Page, kind: &str, of: Option<&str>, end: End, was: &str, now: &str) {
    let mut ids = Vec::new();
    for node in &mut page.nodes {
        if node.kind == kind && of.is_none_or(|of| node.of == of) {
            if end == End::In
                && let Some(value) = node.values.remove(was)
            {
                node.values.insert(now.to_string(), value);
            }
            ids.push(node.id.clone());
        }
    }
    for wire in &mut page.wires {
        if end == End::In {
            let (id, slot) = wire.goes();
            if slot == Some(was) && ids.iter().any(|i| i == id) {
                wire.to = format!("{id}.{now}");
            }
        } else if !wire.is_next() {
            let (id, answer) = wire.leaves();
            if answer == was && ids.iter().any(|i| i == id) {
                wire.from = format!("{id}.{now}");
            }
        }
    }
}
