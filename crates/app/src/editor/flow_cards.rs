//! What a flow's page shows in Properties: the node picked (what it does,
//! every setting, a note), the variable, event, state or own node picked in
//! its lists, or the flow itself while nothing is.

use super::Editor;
use super::flow_nodes as nodes;
use super::flow_page::{OpenFlow, rename};
use crate::ui::graph::{Given, Held};
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::{fields, frame, widgets};
use eframe::egui::{self, Rect, Sense, Ui, vec2};
use game::flow::list::Slot;
use game::flow::naming::Thing;
use game::flow::shape::{Known, View};
use game::flow::types::{Kind, Type};
use game::flow::{Choices, Value, Variable, usable_name};
use game::world::EntityId;

/// What a card asked for that its page can't do itself.
pub(super) enum CardAsked {
    /// Put the flow on this entity.
    PutOn(EntityId),
    /// Pick this entity in the level.
    GoTo(EntityId),
    /// Show the flow as Cas.
    ShowCas,
    /// Say this.
    Say(String),
}

/// An entity of the level in front, and whether the flow is on it.
pub(super) struct Holder {
    id: EntityId,
    name: String,
    has: bool,
}

impl Editor {
    /// The level's entities, each with whether the flow in front is on it.
    pub(super) fn flow_holders(&self) -> Vec<Holder> {
        let Some(page) = self.front_flow() else {
            return Vec::new();
        };
        self.world
            .iter()
            .filter(|(_, e)| !e.in_copy)
            .map(|(id, e)| Holder {
                id,
                name: e.name.clone(),
                has: e.code.iter().any(|c| c.module == page.name),
            })
            .collect()
    }

    /// Does what a flow's card asked for.
    pub(super) fn flow_asked(&mut self, asked: CardAsked) {
        match asked {
            CardAsked::PutOn(id) => {
                let Some(name) = self.front_flow().map(|p| p.name.clone()) else {
                    return;
                };
                self.add_component(id, &name);
            }
            CardAsked::GoTo(id) => {
                self.in_front = super::doc_tabs::Front::Level;
                self.selection.only(id);
                self.frame_selection();
            }
            CardAsked::ShowCas => self.show_flow_cas(),
            CardAsked::Say(words) => self.message = Some(words),
        }
    }
}

/// Properties while a flow is in front.
pub(super) fn cards(
    ui: &mut Ui,
    area: Rect,
    page: &mut OpenFlow,
    known: &Known,
    holders: &[Holder],
) -> Option<CardAsked> {
    let node = page
        .picked
        .last()
        .filter(|id| page.page().node(id).is_some())
        .cloned();
    let word = match (&page.thing, &node) {
        (Some(thing), _) => thing.name().to_string(),
        (_, Some(id)) => {
            let view = View::inside(&page.flow, page.inside.as_deref(), known);
            let title = page.page().node(id).map(|n| view.title(n));
            match page.picked.len() {
                1 => title.unwrap_or_default(),
                n => format!("{n} nodes"),
            }
        }
        _ => page.name.clone(),
    };
    let under = frame::column_head(ui, area, "Properties", &word, "");
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(under.shrink(size::CARD_GAP)));
    side.set_clip_rect(under);
    let mut asked = None;
    egui::ScrollArea::vertical()
        .id_salt(("flow properties", &word))
        .auto_shrink([false, false])
        .show(&mut side, |ui| {
            if let Some(thing) = page.thing.clone() {
                asked = thing_card(ui, page, &thing, known);
            } else if let Some(id) = node {
                node_cards(ui, page, &id, known);
            } else {
                asked = flow_card(ui, page, holders);
            }
        });
    asked
}

/// The node picked.
fn node_cards(ui: &mut Ui, page: &mut OpenFlow, id: &str, known: &Known) {
    let inside = page.inside.clone();
    let view = View::inside(&page.flow, inside.as_deref(), known);
    let Some(node) = view.page().node(id).cloned() else {
        return;
    };
    let title = view.title(&node);
    let row = view.row(&node);
    let slots = view.slots(&node);
    let trouble: Vec<String> = page
        .mistakes
        .iter()
        .filter(|m| m.node == id && m.inside == inside)
        .map(|m| m.words.clone())
        .collect();
    let mut changed = node.clone();
    fields::card(ui, &title, |ui| {
        if let Some(row) = row {
            widgets::sentence(ui, &row.says);
            ui.add_space(size::GAP);
        }
        for words in &trouble {
            fields::tip_line_in(ui, words, colour::ERROR_TEXT);
        }
        for slot in &slots {
            slot_row(ui, &view, &node, slot, &mut changed);
        }
        // What it gives that waits off the node.
        for answer in view.answers(&node).iter().filter(|a| a.rare) {
            let ty = view.answer_type(&node, &answer.key);
            let on = view.shows_answer(&node, answer);
            ui.horizontal(|ui| {
                ring(ui, &answer.label, &ty, on, &answer.key, &mut changed);
                widgets::label(
                    ui,
                    &format!("Gives {}", answer.label),
                    text::row(),
                    colour::TEXT_LABEL,
                );
            });
        }
        if let Some(row) = row {
            let plus = nodes::plus_words(row);
            if !plus.is_empty() {
                ui.horizontal(|ui| {
                    if widgets::dashed_button(ui, plus).clicked() {
                        changed.more = (changed.more + 1).min(20);
                    }
                    if changed.more > 0 && widgets::plain(ui, "Take one away").clicked() {
                        changed.more -= 1;
                    }
                });
            }
        }
    });
    fields::card(ui, "Note", |ui| {
        fields::text_area(
            ui,
            "Node's note",
            &mut changed.note,
            "Shown above the node",
            2,
        );
    });
    if changed != node
        && let Some(kept) = page.page_mut().node_mut(id)
    {
        *kept = changed;
    }
}

/// The ring before a setting: filled while it's on the node. For one that
/// waits here, a click puts it on the node, or takes it off.
fn ring(ui: &mut Ui, label: &str, ty: &Type, on: bool, key: &str, node: &mut game::flow::Node) {
    let (rect, response) = ui.allocate_exact_size(vec2(14.0, size::FIELD_H), Sense::click());
    let tint = nodes::type_ink(ty);
    let fill = if on { tint } else { colour::CARD };
    ui.painter()
        .circle(rect.center(), 4.0, fill, egui::Stroke::new(1.6, tint));
    #[cfg(test)]
    crate::ui::test_window::note(&response, &format!("ring {label}"));
    if response
        .on_hover_text(if on {
            format!("{label} is on the node: click to keep it here only")
        } else {
            format!("Put {label} on the node, to join a line to it")
        })
        .clicked()
    {
        if on {
            node.shown.retain(|s| s != key);
        } else {
            node.shown.push(key.to_string());
        }
    }
}

/// One setting of the node picked.
fn slot_row(
    ui: &mut Ui,
    view: &View<'_>,
    node: &game::flow::Node,
    slot: &Slot,
    changed: &mut game::flow::Node,
) {
    let ty = view.slot_type(node, slot);
    let label = match slot.label.as_str() {
        "" => slot.key.to_uppercase(),
        label => label.to_string(),
    };
    let joined = view.joined(node, &slot.key);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if slot.rare && !slot.typed {
            ring(ui, &label, &ty, view.shows(node, slot), &slot.key, changed);
        } else if slot.typed {
            ui.allocate_exact_size(vec2(14.0, size::FIELD_H), Sense::hover());
        } else {
            let (rect, _) = ui.allocate_exact_size(vec2(14.0, size::FIELD_H), Sense::hover());
            let tint = nodes::type_ink(&ty);
            let fill = if joined.is_some() { tint } else { colour::CARD };
            ui.painter()
                .circle(rect.center(), 4.0, fill, egui::Stroke::new(1.6, tint));
        }
        let (rect, response) = ui.allocate_exact_size(
            vec2(size::FIELD_LABEL_W - 14.0, size::FIELD_H),
            Sense::hover(),
        );
        response.on_hover_text(ty.name());
        widgets::words_cut(
            ui,
            rect,
            egui::Align2::LEFT_CENTER,
            &label,
            text::row(),
            colour::TEXT_LABEL,
        );
        if let Some((from, _)) = joined {
            widgets::label(
                ui,
                &format!("from {}", view.title(from)),
                text::row(),
                colour::TEXT_META,
            );
            return;
        }
        if slot.needed && view.value(node, slot).variable().is_none() {
            widgets::label(ui, "Join a line to it", text::row(), colour::TEXT_META);
            return;
        }
        if let Some(value) = value_field(ui, view, node, slot, &ty, &label) {
            changed.values.insert(slot.key.clone(), value);
        }
    });
}

/// A slot's value to change, as a field of its type; what it's now, once
/// changed.
fn value_field(
    ui: &mut Ui,
    view: &View<'_>,
    node: &game::flow::Node,
    slot: &Slot,
    ty: &Type,
    label: &str,
) -> Option<Value> {
    let name = format!("{label} of {}", node.id);
    let given = |given: Given| nodes::value_given(view, node, slot, &given);
    match nodes::held(view, node, slot, ty) {
        Held::Words(mut words) => fields::text_box(ui, &name, &mut words, "", f32::INFINITY)
            .changed()
            .then_some(Value::Text(words)),
        Held::Number(mut n) => {
            let whole = ty.kind == Kind::Whole;
            number(ui, &name, &mut n, whole).then(|| given(Given::Number(n)))?
        }
        Held::Tick(mut on) => fields::checkbox(ui, &name, &mut on)
            .changed()
            .then_some(Value::Bool(on)),
        Held::Colour(mut rgba) => {
            let (changed, _) = fields::colour_box(ui, &name, &mut rgba, false);
            changed.then(|| given(Given::Colour(rgba)))?
        }
        Held::Place(mut xy) => {
            let mut changed = false;
            let half = (ui.available_width() - size::GAP) / 2.0;
            for (n, axis) in ["x", "y"].into_iter().enumerate() {
                ui.allocate_ui(vec2(half, size::FIELD_H), |ui| {
                    changed |= number(ui, &format!("{name} {axis}"), &mut xy[n], false);
                });
            }
            changed.then(|| given(Given::Place(xy)))?
        }
        Held::Choice(shown, hint) => {
            let rows = nodes::choices(view, node, slot);
            let now = view.value(node, slot);
            let mut words: Vec<String> = rows
                .iter()
                .map(|(c, _)| {
                    if c.detail.is_empty() || c.detail == "variable" {
                        c.label.clone()
                    } else {
                        format!("{}  {}", c.label, c.detail)
                    }
                })
                .collect();
            // One picked that's no longer there still shows.
            let mut chosen = rows.iter().position(|(_, v)| *v == now).unwrap_or_else(|| {
                words.push(if shown.is_empty() {
                    hint.to_string()
                } else {
                    shown.clone()
                });
                words.len() - 1
            });
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            if fields::dropdown(ui, &name, &mut chosen, &words, f32::INFINITY) {
                return nodes::value_given(view, node, slot, &Given::Pick(chosen));
            }
            None
        }
    }
}

/// A box for a number, any size.
fn number(ui: &mut Ui, name: &str, n: &mut f64, whole: bool) -> bool {
    let kind = if whole {
        fields::Number::whole(-1e9, 1e9)
    } else {
        fields::Number {
            speed: 0.05,
            decimals: 2,
            ..fields::Number::whole(-1e9, 1e9)
        }
    };
    fields::number_box(ui, name, n, &kind, f32::INFINITY).changed()
}

/// What's picked in the lists on the left.
fn thing_card(ui: &mut Ui, page: &mut OpenFlow, thing: &Thing, known: &Known) -> Option<CardAsked> {
    let mut asked = None;
    let title = match thing {
        Thing::Variable(_) => "Variable",
        Thing::Event(_) => "Event",
        Thing::State(_) => "State",
        Thing::Own(_) => "Your node",
        Thing::Takes(..) => "Takes in",
        Thing::Gives(..) => "Gives back",
    };
    let mut open = None;
    fields::card(ui, title, |ui| {
        if let Some(why) = name_row(ui, page, thing) {
            asked = Some(CardAsked::Say(why));
        }
        match thing {
            Thing::Variable(name) => {
                variable_rows(ui, page, name, known, |flow| &mut flow.variables)
            }
            Thing::Takes(own, name) => variable_rows(ui, page, name, known, |flow| {
                flow.own
                    .iter_mut()
                    .find(|o| o.name == *own)
                    .map_or(&mut flow.variables, |o| &mut o.takes)
            }),
            Thing::Gives(own, name) => variable_rows(ui, page, name, known, |flow| {
                flow.own
                    .iter_mut()
                    .find(|o| o.name == *own)
                    .map_or(&mut flow.variables, |o| &mut o.gives)
            }),
            Thing::Event(_) => {
                widgets::sentence(
                    ui,
                    "Drag it onto the page to send it, or to hear it. Other flows and code can hear it too.",
                );
            }
            Thing::State(name) => {
                widgets::sentence(
                    ui,
                    "Drag it onto the page: a line into it changes to it. A node that starts a line can run only while in it.",
                );
                ui.add_space(size::GAP);
                let starts = page.flow.first_state() == Some(name);
                ui.add_enabled_ui(!starts, |ui| {
                    if widgets::plain(
                        ui,
                        if starts {
                            "It starts here"
                        } else {
                            "Start here"
                        },
                    )
                    .clicked()
                    {
                        page.flow.start.clone_from(name);
                    }
                });
            }
            Thing::Own(name) => {
                widgets::sentence(
                    ui,
                    "Drag it onto the page to use it, as often as you like. Open it to change what's inside, and what it takes in and gives back.",
                );
                ui.add_space(size::GAP);
                if widgets::plain(ui, "Open it").clicked() {
                    open = Some(name.clone());
                }
            }
        }
    });
    if let Some(own) = open {
        page.go_inside(Some(&own));
    }
    asked
}

/// The name of what's picked, kept once it's typed; why it can't be, if it
/// can't.
fn name_row(ui: &mut Ui, page: &mut OpenFlow, thing: &Thing) -> Option<String> {
    let id = ui.id().with(("flow thing's name", thing));
    let mut typed = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| thing.name().to_string());
    let done = fields::row(ui, "Name", |ui| {
        let field = fields::text_box(ui, "Its name", &mut typed, "", f32::INFINITY);
        field.lost_focus()
    });
    let wanted = typed.trim().to_string();
    let why = page.flow.name_trouble(thing, &wanted);
    if let Some(why) = &why {
        fields::tip_line_in(ui, why, colour::ERROR_TEXT);
    }
    if !done {
        ui.data_mut(|d| d.insert_temp(id, typed));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    if wanted == thing.name() {
        return None;
    }
    rename(page, thing, &wanted)
}

/// The types a variable can be, as its card lists them.
const KINDS: [(Kind, &str); 8] = [
    (Kind::Whole, "Whole number"),
    (Kind::Number, "Number"),
    (Kind::Bool, "True or false"),
    (Kind::Choice, "Choice"),
    (Kind::Entity, "Entity"),
    (Kind::Words, "Words"),
    (Kind::Place, "Place"),
    (Kind::Colour, "Colour"),
];

/// A variable's rows: its type, what it starts as, and who sees it.
fn variable_rows(
    ui: &mut Ui,
    page: &mut OpenFlow,
    name: &str,
    known: &Known,
    list: impl Fn(&mut game::flow::Flow) -> &mut Vec<Variable>,
) {
    let own = matches!(page.thing, Some(Thing::Variable(_)));
    let Some(was) = list(&mut page.flow)
        .iter()
        .find(|v| v.name == name)
        .cloned()
    else {
        return;
    };
    let mut now = was.clone();
    let mut ty = now.typed();
    let mut kind = KINDS.iter().position(|(k, _)| *k == ty.kind).unwrap_or(0);
    let words: Vec<&str> = KINDS.iter().map(|(_, w)| *w).collect();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP;
        let (rect, _) =
            ui.allocate_exact_size(vec2(size::FIELD_LABEL_W, size::FIELD_H), Sense::hover());
        widgets::words(
            ui,
            rect,
            egui::Align2::LEFT_CENTER,
            "Type",
            text::row(),
            colour::TEXT_LABEL,
        );
        let dot = egui::pos2(rect.right() - 8.0, rect.center().y);
        ui.painter().circle_filled(dot, 4.5, nodes::type_ink(&ty));
        if fields::dropdown(ui, "Variable's type", &mut kind, &words, f32::INFINITY) {
            let many = ty.many;
            ty = Type::one(KINDS[kind].0);
            ty.many = many;
            now.start = None;
            now.range = None;
        }
    });
    if ty.kind == Kind::Choice {
        choice_of(ui, page, &mut ty, &mut now, known);
    }
    if fields::checkbox_row(ui, "A list of them", &mut ty.many).changed() {
        now.start = None;
    }
    now.ty = ty.write();
    if !ty.many {
        start_row(ui, page, &mut now, &ty, known);
    }
    if own {
        fields::checkbox_row(ui, "Only this flow uses it", &mut now.private);
        fields::checkbox_row(ui, "Never changes", &mut now.fixed);
        if !now.private && !now.fixed {
            if ty.is_number() {
                range_rows(ui, &mut now);
            }
            fields::row(ui, "Tip", |ui| {
                fields::text_box(
                    ui,
                    "Variable's tip",
                    &mut now.tip,
                    "What it's for",
                    f32::INFINITY,
                );
            });
            fields::tip_line(
                ui,
                "Each entity with this flow can set its own in Properties.",
            );
        }
    }
    if now != was
        && let Some(kept) = list(&mut page.flow).iter_mut().find(|v| v.name == name)
    {
        // Its name is kept as it is: a list's rename may have changed it.
        now.name.clone_from(&kept.name);
        *kept = now;
    }
}

/// Which list a choice is one of, and the options of one the flow made.
fn choice_of(ui: &mut Ui, page: &mut OpenFlow, ty: &mut Type, now: &mut Variable, known: &Known) {
    let made: Vec<String> = page.flow.choices.iter().map(|c| c.name.clone()).collect();
    let mut lists: Vec<String> = made.clone();
    lists.extend(known.options.keys().filter(|k| !made.contains(k)).cloned());
    let mut words: Vec<&str> = lists.iter().map(String::as_str).collect();
    words.push("New list…");
    let mut chosen = lists
        .iter()
        .position(|l| *l == ty.choices_name())
        .unwrap_or(usize::MAX);
    let picked = fields::row(ui, "Of", |ui| {
        fields::dropdown(ui, "Which list", &mut chosen, &words, f32::INFINITY)
    });
    if picked {
        if chosen < lists.len() {
            *ty = Type {
                many: ty.many,
                ..Type::choice(&lists[chosen])
            };
        } else {
            let name = (1..)
                .map(|n| {
                    if n == 1 {
                        "Kind".to_string()
                    } else {
                        format!("Kind{n}")
                    }
                })
                .find(|n| !lists.contains(n) && !known.library.contains(n))
                .unwrap_or_default();
            page.flow.choices.push(Choices {
                name: name.clone(),
                options: vec!["One".into(), "Two".into()],
            });
            *ty = Type {
                many: ty.many,
                ..Type::choice(&name)
            };
        }
        now.start = None;
    }
    let of = ty.choices_name().to_string();
    let Some(at) = page.flow.choices.iter().position(|c| c.name == of) else {
        return;
    };
    // The flow's own list: its name and its options.
    let id = ui.id().with(("list's name", &of));
    let mut typed = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| of.clone());
    let done = fields::row(ui, "List's name", |ui| {
        fields::text_box(ui, "List's name", &mut typed, "", f32::INFINITY).lost_focus()
    });
    let wanted = typed.trim().to_string();
    let free = usable_name(&wanted)
        && (wanted == of || (!lists.contains(&wanted) && !known.library.contains(&wanted)));
    if !free {
        fields::tip_line_in(
            ui,
            "Another name: letters and digits, a letter first, and not one already used.",
            colour::ERROR_TEXT,
        );
    }
    if done {
        ui.data_mut(|d| d.remove::<String>(id));
        if free && wanted != of {
            rename_list(page, &of, &wanted);
            ty.of.clone_from(&wanted);
        }
    } else {
        ui.data_mut(|d| d.insert_temp(id, typed));
    }
    let mut gone = None;
    let options = &mut page.flow.choices[at].options;
    let several = options.len() > 1;
    for (n, option) in options.iter_mut().enumerate() {
        fields::row(ui, if n == 0 { "Options" } else { "" }, |ui| {
            let width = ui.available_width() - size::FIELD_H - size::GAP;
            fields::text_box(ui, &format!("Option {}", n + 1), option, "", width);
            option.retain(|c| c.is_ascii_alphanumeric() || c == '_');
            ui.add_enabled_ui(several, |ui| {
                if fields::icon_button(ui, Icon::Close, "Take this option away").clicked() {
                    gone = Some(n);
                }
            });
        });
    }
    if let Some(n) = gone {
        options.remove(n);
    }
    if widgets::dashed_button(ui, "+ Option").clicked() {
        let name = (options.len() + 1..)
            .map(|n| format!("Option{n}"))
            .find(|n| !options.contains(n))
            .unwrap_or_default();
        options.push(name);
    }
}

/// Calls a flow's own list of choices by another name, in every variable of
/// it.
fn rename_list(page: &mut OpenFlow, was: &str, now: &str) {
    let flow = &mut page.flow;
    for list in flow.choices.iter_mut().filter(|c| c.name == was) {
        list.name = now.to_string();
    }
    let own = flow
        .own
        .iter_mut()
        .flat_map(|o| o.takes.iter_mut().chain(&mut o.gives));
    for variable in flow.variables.iter_mut().chain(own) {
        let mut ty = variable.typed();
        if ty.kind == Kind::Choice && ty.of == was {
            ty.of = now.to_string();
            variable.ty = ty.write();
        }
    }
}

/// What a variable starts as.
fn start_row(ui: &mut Ui, page: &OpenFlow, now: &mut Variable, ty: &Type, known: &Known) {
    let start = now
        .start
        .clone()
        .unwrap_or_else(|| game::flow::shape::start_of(ty));
    fields::row(ui, "Starts as", |ui| {
        let changed = match ty.kind {
            Kind::Whole | Kind::Number => {
                let mut n = start.number().unwrap_or(0.0);
                let whole = ty.kind == Kind::Whole;
                number(ui, "Starts as", &mut n, whole).then_some(if whole {
                    Value::Int(n.round() as i64)
                } else {
                    Value::Float(n)
                })
            }
            Kind::Bool => {
                let mut on = start == Value::Bool(true);
                fields::checkbox(ui, "Starts as", &mut on)
                    .changed()
                    .then_some(Value::Bool(on))
            }
            Kind::Words => {
                let mut words = start.text().to_string();
                fields::text_box(ui, "Starts as", &mut words, "Nothing", f32::INFINITY)
                    .changed()
                    .then(|| Value::Text(words.clone()))
            }
            Kind::Choice => {
                let view = View::new(&page.flow, known);
                let options = view.options(ty);
                let words: Vec<&str> = options.iter().map(String::as_str).collect();
                let mut chosen = options.iter().position(|o| o == start.text()).unwrap_or(0);
                fields::dropdown(ui, "Starts as", &mut chosen, &words, f32::INFINITY)
                    .then(|| Value::Text(options.get(chosen).cloned().unwrap_or_default()))
            }
            Kind::Place => {
                let mut xy = match &start {
                    Value::Numbers(n) if n.len() == 2 => [n[0], n[1]],
                    _ => [0.0, 0.0],
                };
                let half = (ui.available_width() - size::GAP) / 2.0;
                let mut changed = false;
                for (n, axis) in ["x", "y"].into_iter().enumerate() {
                    ui.allocate_ui(vec2(half, size::FIELD_H), |ui| {
                        changed |= number(ui, &format!("Starts as {axis}"), &mut xy[n], false);
                    });
                }
                changed.then(|| Value::Numbers(xy.to_vec()))
            }
            Kind::Colour => {
                let mut rgba = [1.0; 4];
                if let Value::Numbers(n) = &start {
                    for (to, from) in rgba.iter_mut().zip(n) {
                        *to = *from as f32;
                    }
                }
                let (changed, _) = fields::colour_box(ui, "Starts as", &mut rgba, false);
                changed.then(|| Value::Numbers(rgba.iter().map(|c| f64::from(*c)).collect()))
            }
            Kind::Entity | Kind::Any | Kind::Item => {
                widgets::label(
                    ui,
                    "Nothing, until it's set",
                    text::row(),
                    colour::TEXT_META,
                );
                None
            }
        };
        if let Some(changed) = changed {
            now.start = Some(changed);
        }
    });
}

/// The lowest and highest a number's setting offers.
fn range_rows(ui: &mut Ui, now: &mut Variable) {
    let mut on = now.range.is_some();
    if fields::checkbox_row(ui, "A slider, from and to", &mut on).changed() {
        now.range = on.then_some([0.0, 10.0]);
    }
    if let Some([low, high]) = &mut now.range {
        fields::row(ui, "", |ui| {
            let half = (ui.available_width() - size::GAP) / 2.0;
            for (name, n) in [("Lowest", low), ("Highest", high)] {
                ui.allocate_ui(vec2(half, size::FIELD_H), |ui| {
                    number(ui, name, n, false);
                });
            }
        });
    }
}

/// The most mistakes a flow's card lists: the rest are on the page.
const MOST_SAID: usize = 12;

/// The flow itself: what it does, what's wrong, and who has it.
fn flow_card(ui: &mut Ui, page: &mut OpenFlow, holders: &[Holder]) -> Option<CardAsked> {
    let mut asked = None;
    fields::card(ui, &page.name.clone(), |ui| {
        fields::text_area(
            ui,
            "What the flow does",
            &mut page.flow.says,
            "What it does, in a line",
            2,
        );
        ui.add_space(size::GAP);
        let show = widgets::plain(ui, "Show as Cas");
        #[cfg(test)]
        crate::ui::test_window::note(&show, "Show as Cas");
        if show
            .on_hover_text("The code it becomes, to read, to copy, or to go on with instead")
            .clicked()
        {
            asked = Some(CardAsked::ShowCas);
        }
    });
    if !page.mistakes.is_empty() {
        let mut to = None;
        let title = format!("Problems · {}", page.mistakes.len());
        fields::card(ui, &title, |ui| {
            for mistake in page.mistakes.iter().take(MOST_SAID) {
                let ink = if mistake.warning {
                    colour::WARNING
                } else {
                    colour::ERROR_TEXT
                };
                if widgets::clickable_words(ui, &mistake.words, ink).clicked() {
                    to = Some(mistake.clone());
                }
            }
            if page.mistakes.len() > MOST_SAID {
                let more = page.mistakes.len() - MOST_SAID;
                fields::tip_line(ui, &format!("And {more} more, marked on the page."));
            }
        });
        if let Some(mistake) = to {
            if page.inside != mistake.inside {
                page.go_inside(mistake.inside.as_deref());
            }
            page.pick(Some(mistake.node));
        }
    }
    fields::card(ui, "On", |ui| {
        let on: Vec<&Holder> = holders.iter().filter(|h| h.has).collect();
        if on.is_empty() {
            widgets::sentence(
                ui,
                "No entity in this level has it yet, so nothing runs. Put it on one, or drag it from the Library onto one.",
            );
        }
        for holder in on {
            let (_, row) = frame::list_row(
                ui,
                Some((Icon::Empty, colour::TEXT_META)),
                &holder.name,
                "",
                0,
                false,
            );
            if row.on_hover_text("Show it in the level").clicked() {
                asked = Some(CardAsked::GoTo(holder.id));
            }
        }
        ui.add_space(size::GAP);
        let off: Vec<&Holder> = holders.iter().filter(|h| !h.has).collect();
        let button = ui
            .add_enabled_ui(!off.is_empty(), |ui| {
                widgets::menu_button(ui, "Put it on an entity")
            })
            .inner;
        #[cfg(test)]
        crate::ui::test_window::note(&button, "Put it on an entity");
        egui::Popup::menu(&button).show(|ui| {
            ui.set_width(size::FILE_MENU_W);
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .max_height(size::SEARCH_LIST_H)
                .show(ui, |ui| {
                    for holder in &off {
                        let row = widgets::menu_row(ui, &holder.name, "");
                        #[cfg(test)]
                        crate::ui::test_window::note(&row, &format!("put on {}", holder.name));
                        if row.clicked() {
                            asked = Some(CardAsked::PutOn(holder.id));
                            ui.close();
                        }
                    }
                });
        });
    });
    asked
}
