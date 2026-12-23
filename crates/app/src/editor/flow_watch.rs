//! Watching a flow while the game plays: which of its lines ran, and on
//! whom, for its page to light up; the state it's in; its variables' values
//! now; and a node that stopped it.

use super::Editor;
use super::flow_nodes::{Port, Shown};
use super::flow_page::OpenFlow;
use crate::ui::graph::{Flow as Runs, Side};
use crate::ui::{fields, ribbon};
use eframe::egui::Ui;
use game::bridge::CodeValue;
use game::flow::to_cas::FlowMistake;
use game::world::EntityId;
use std::collections::HashMap;

/// How long a line stays lit after it ran, in the game's seconds.
const FADES: f64 = 0.8;
/// How long ago a line may have run to light up again as its page comes
/// forward: long enough to press a key in the game and come to look.
const JUST_RAN: f64 = 4.0;

/// A line of a flow, by what it goes from and to: the flow, the own node
/// it's inside (or empty), and its two ends.
type Line = (String, String, String, String);

/// What's kept of the flows running.
#[derive(Debug, Default)]
pub(super) struct Watching {
    /// Whose flow is watched, by the flow's name; the first that has it
    /// when nobody's chosen.
    whose: HashMap<String, EntityId>,
    /// When each line last ran on whom, in the game's time.
    ran: HashMap<(EntityId, Line), f64>,
    /// When a flow was last looked at, in the game's time.
    looked: f64,
    /// The nodes that stopped their flow since Play: the flow's file and
    /// what's wrong.
    pub(super) stopped: Vec<(String, FlowMistake)>,
}

/// What's shown of a flow running on one entity.
#[derive(Debug, Default)]
pub(super) struct Live {
    /// How lit each line is, by its ends.
    lit: HashMap<(String, String), f32>,
    /// The state it's in.
    state: Option<String>,
    /// Its variables' values, as words.
    values: HashMap<String, String>,
}

impl Editor {
    /// Forgets what was watched, as Play starts.
    pub(super) fn start_watching(&mut self) {
        self.watching.ran.clear();
        self.watching.looked = 0.0;
        self.watching.stopped.clear();
    }

    /// Whether game code is to say which of its flows' lines run: while a
    /// flow is open to be watched.
    pub(super) fn flows_watched(&self) -> bool {
        !self.flows.is_empty()
    }

    /// Takes in which lines ran since the last frame.
    pub(super) fn keep_watching(&mut self) {
        let watched = self.flows_watched();
        let now = self.clock.time();
        let Some(bridge) = &mut self.game else {
            return;
        };
        bridge.watch_flows(watched);
        let runs = bridge.take_flow_runs();
        if runs.is_empty() {
            return;
        }
        // The lines are numbered as the flow was when it was last read.
        let Some(checked) = &self.code.last else {
            return;
        };
        for run in runs {
            let flow = checked
                .flows
                .iter()
                .find(|f| game::flow::project::module_name(&f.made.file) == run.flow);
            let inside = (!run.inside.is_empty()).then_some(run.inside.as_str());
            if let Some(wire) = flow.and_then(|f| f.flow.page_in(inside).wires.get(run.wire)) {
                let line = (run.flow, run.inside, wire.from.clone(), wire.to.clone());
                self.watching.ran.insert((run.entity, line), now);
            }
        }
    }

    /// The entities in the level the flow called `name` is on.
    fn who_has(&self, name: &str) -> Vec<(EntityId, String)> {
        self.world
            .iter()
            .filter(|(_, e)| e.code.iter().any(|c| c.module == name))
            .map(|(id, e)| (id, e.name.clone()))
            .collect()
    }

    /// Whose flow is watched: the one chosen, or the first that has it.
    fn watched_one(&self, name: &str) -> Option<EntityId> {
        let has = self.who_has(name);
        let chosen = self.watching.whose.get(name).copied();
        chosen
            .filter(|id| has.iter().any(|(h, _)| h == id))
            .or(has.first().map(|(id, _)| *id))
    }

    /// The bar's Watching, while the game plays: whose flow the page shows.
    pub(super) fn watching_ribbon(&mut self, row: &mut Ui) {
        let Some(name) = self.front_flow().map(|f| f.name.clone()) else {
            return;
        };
        if self.game.is_none() {
            return;
        }
        ribbon::divider(row);
        ribbon::part_name(row, "Watching");
        let has = self.who_has(&name);
        if has.is_empty() {
            crate::ui::widgets::label(
                row,
                "Nobody here has it",
                crate::ui::theme::text::row(),
                crate::ui::theme::colour::TEXT_META,
            );
            return;
        }
        let words: Vec<String> = has
            .iter()
            .enumerate()
            .map(|(n, (_, who))| {
                // Several of one name are told apart by their number.
                let before = has[..n].iter().filter(|(_, w)| w == who).count();
                if before > 0 {
                    format!("{who} · {}", before + 1)
                } else {
                    who.clone()
                }
            })
            .collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let now = self.watched_one(&name);
        let mut chosen = has.iter().position(|(id, _)| Some(*id) == now).unwrap_or(0);
        if fields::dropdown(row, "Watching", &mut chosen, &words, 150.0) {
            self.watching.whose.insert(name, has[chosen].0);
        }
    }

    /// The flow in front as it runs now, while the game plays.
    pub(super) fn live_flow(&mut self) -> Option<Live> {
        let (name, inside) = self
            .front_flow()
            .map(|f| (f.name.clone(), f.inside.clone().unwrap_or_default()))?;
        self.game.as_ref()?;
        let now = self.clock.time();
        // Come back to, it lights up what ran while nobody looked.
        let looked = std::mem::replace(&mut self.watching.looked, now);
        if now - looked > 0.5 {
            for at in self.watching.ran.values_mut() {
                if *at > looked && now - *at < JUST_RAN {
                    *at = now;
                }
            }
        }
        let mut live = Live::default();
        let Some(who) = self.watched_one(&name) else {
            return Some(live);
        };
        for ((id, (flow, own, from, to)), at) in &self.watching.ran {
            let left = 1.0 - (now - at) / FADES;
            if *id == who && *flow == name && *own == inside && left > 0.0 {
                live.lit
                    .insert((from.clone(), to.clone()), left.min(1.0) as f32);
            }
        }
        let bridge = self.game.as_ref()?;
        let modules = bridge.live_modules(who, &mut self.world);
        if let Some(module) = modules.into_iter().find(|m| m.name == name) {
            live.state = match &module.state {
                Some(CodeValue::Option { option, .. }) => Some(option.clone()),
                _ => None,
            };
            for field in module.fields {
                let value = super::live_cards::name_entities(field.value, &self.world);
                live.values
                    .insert(field.name, super::live_cards::shown(&value));
            }
        }
        Some(live)
    }

    /// `words` from the running game (`code/Slime.cas:15: …`), with a flow's
    /// place in it said as its node, which its page then marks; as they are
    /// when they're about no flow.
    pub(super) fn flow_words(&mut self, words: &str) -> String {
        let Some(checked) = &self.code.last else {
            return words.to_string();
        };
        for flow in &checked.flows {
            let shown = format!("{}.cas:", flow.made.file);
            let Some(at) = words.find(&shown) else {
                continue;
            };
            let after = &words[at + shown.len()..];
            let digits = after.chars().take_while(char::is_ascii_digit).count();
            let line: usize = after[..digits].parse().unwrap_or(0);
            let said = after[digits..].trim_start_matches(':').trim_start();
            let place = flow.made.lines.get(line.saturating_sub(1)).cloned();
            let (inside, node) = place.flatten().unwrap_or_default();
            let mistake = FlowMistake {
                inside,
                node,
                words: plainly(said, &flow.flow),
                warning: false,
            };
            let title = flow.place(&mistake);
            let title = title.split_once(", at ").map_or("", |(_, node)| node);
            let place = if title.is_empty() {
                flow.path.clone()
            } else {
                format!("{}, at {title}", flow.path)
            };
            let whole = format!("{}{place}: {}", &words[..at], mistake.words);
            let entry = (flow.path.clone(), mistake);
            if !self.watching.stopped.contains(&entry) {
                self.watching.stopped.push(entry);
            }
            return whole;
        }
        words.to_string()
    }
}

/// What Cas says of a running mistake, for someone who made nodes: a fix
/// written in code said as one made with nodes.
fn plainly(said: &str, flow: &game::flow::Flow) -> String {
    match said.split_once(" is nothing, so ") {
        Some((what, _)) if !what.contains(' ') => {
            // What a node gives is named after the node: say which it is.
            let known = game::flow::shape::Known::default();
            let from = what.split_once('_').and_then(|(id, answer)| {
                let node = flow.page.node(id)?;
                let title = game::flow::shape::View::new(flow, &known).title(node);
                Some(format!("The {answer} from {title}"))
            });
            let what = from.as_deref().unwrap_or(what);
            format!(
                "{what} is Nothing here. Give it a value first, or ask with an Is before this node \
             whether it is one."
            )
        }
        _ => said.to_string(),
    }
}

/// Lights the page's graph as the flow runs: its lines, its state, and its
/// variables' values on their slots.
pub(super) fn light(page: &OpenFlow, shown: &mut Shown, live: &Live) {
    let of = page.page();
    for (wire, w) in shown.wires.iter_mut().zip(&shown.wire_of) {
        let line = of.wires.get(*w);
        let lit = line.and_then(|w| live.lit.get(&(w.from.clone(), w.to.clone())));
        wire.flow = lit.map_or(Runs::Resting, |lit| Runs::Running(*lit));
    }
    for (n, node) in of.nodes.iter().enumerate() {
        let Some(drawn) = shown.nodes.get_mut(n) else {
            continue;
        };
        drawn.lit = node.kind == "state" && live.state.as_deref() == Some(node.of.as_str());
        if node.kind == "get"
            && let Some(value) = live.values.get(&node.of)
        {
            drawn.quiet.clone_from(value);
        }
    }
    // A slot joined to a variable says what it is now.
    let tips: Vec<(usize, usize, String)> = of
        .wires
        .iter()
        .filter_map(|w| {
            let from = of.node(w.leaves().0).filter(|n| n.kind == "get")?;
            let value = live.values.get(&from.of)?;
            let (to, slot) = w.goes();
            let n = of.nodes.iter().position(|n| n.id == to)?;
            let end = shown.end(n, Side::In, &Port::Value(slot?.to_string()))?;
            Some((n, end.slot, value.clone()))
        })
        .collect();
    for (n, slot, value) in tips {
        if let Some(slot) = shown.nodes.get_mut(n).and_then(|n| n.ins.get_mut(slot)) {
            slot.tip = format!("{}, now {value}", slot.tip);
        }
    }
}

/// Marks the nodes that stopped the flow while it played.
pub(super) fn mark_stopped(page: &OpenFlow, shown: &mut Shown, stopped: &[(String, FlowMistake)]) {
    for (path, mistake) in stopped {
        if *path != page.path || mistake.inside != page.inside {
            continue;
        }
        let nodes = &page.page().nodes;
        if let Some(n) = nodes.iter().position(|n| n.id == mistake.node)
            && let Some(drawn) = shown.nodes.get_mut(n)
        {
            drawn.trouble = Some(format!("It stopped here while playing. {}", mistake.words));
        }
    }
}

#[cfg(test)]
#[path = "flow_watch_tests.rs"]
mod tests;
