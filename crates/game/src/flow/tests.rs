//! Tests of flows: the list of nodes against the engine, every node as Cas,
//! and flows played.

use super::list;
use super::shape::{Known, KnownModule, View};
use super::to_cas::{Made, to_cas};
use super::types::{Kind, Type};
use super::*;
use crate::bridge::{Bridge, ClipNames, Names};
use crate::input::Frame;
use crate::world::{Transform, World};

/// Engine calls that have no node, and why.
const NO_NODE: &[(&str, &str)] = &[
    (
        "Entity.all",
        "every module of one kind on one entity: very rare",
    ),
    ("Dialogue.when", "the editor's own"),
    ("Dialogue.does", "the editor's own"),
    ("Dialogue.says", "the editor's own"),
    ("Flow.ran", "the editor's own"),
    (
        "Screens.setItemsShown",
        "Shown while, on a part in a list, does it",
    ),
    (
        "Screens.setItemColours",
        "Colour, on a part in a list, does it",
    ),
    ("World.tileMap", "every tile node's Map starts on it"),
];

fn names() -> Names {
    Names {
        tags: vec!["Player".into(), "Rock".into()],
        things: vec!["Coin".into()],
        levels: vec!["Farm".into()],
        screens: vec![("Hud".into(), vec!["Clock".into(), "Health".into()])],
        screen_events: vec!["Picked".into()],
        kept_events: vec!["Named".into()],
        text_keys: vec!["Welcome".into()],
        languages: vec!["en".into()],
        bones: vec![("Soldier".into(), vec!["Arm".into()])],
        bone_clips: vec![("Soldier".into(), vec!["Run".into()])],
        pieces: vec!["Ore".into()],
        palettes: vec!["Frost".into()],
        materials: vec!["Wood".into()],
        looks: vec!["Winter".into()],
        clips_files: vec![("Farmer".into(), "1".into())],
        sounds: vec!["Dig".into()],
        effects: vec!["Splash".into()],
        moments: vec!["Hit".into()],
        conversations: vec!["Mira".into()],
        speakers: vec!["Mira".into()],
        features: vec!["Demo".into()],
        draw_layers: vec!["Default".into()],
        cell_values: vec![
            ("Watered".into(), crate::tiles::ValueKind::YesNo),
            ("Days".into(), crate::tiles::ValueKind::Number),
            ("Crop".into(), crate::tiles::ValueKind::Words),
        ],
        ..Names::default()
    }
}

fn clips() -> ClipNames {
    ClipNames {
        clips: vec!["Walk".into()],
        looks: vec!["Red".into()],
        events: vec!["Hit".into()],
        hitboxes: vec!["Sword".into()],
    }
}

const FARMER: &str = "export module Farmer { int gold: 7; bool met: false; event Paid(); }\nend\n";

fn library() -> String {
    crate::bridge::library_with_tables(
        &["Use".into(), "Move".into()],
        &clips(),
        &["Soil".into()],
        &names(),
        &[],
    )
    .0
}

fn known() -> Known {
    Known {
        modules: vec![KnownModule {
            name: "Farmer".into(),
            file: "code/farmer".into(),
            fields: vec![
                ("gold".into(), Type::one(Kind::Whole)),
                ("met".into(), Type::one(Kind::Bool)),
            ],
            events: vec!["Paid".into()],
        }],
        cells: vec![
            ("Watered".into(), Kind::Bool),
            ("Days".into(), Kind::Number),
            ("Crop".into(), Kind::Words),
        ],
        buttons: vec!["Picked".into()],
        boxes: vec!["Named".into()],
        ..Known::from_library(&library())
    }
}

/// The mistakes Cas finds in a flow's code.
fn cas_says(made: &Made) -> Vec<String> {
    let others = vec![
        ("code/farmer".to_string(), FARMER.to_string()),
        ("Slime".to_string(), made.text.clone()),
    ];
    let files: Vec<String> = others.iter().map(|(n, _)| n.clone()).collect();
    crate::code::check(
        &crate::code::root(&files),
        crate::code::ROOT,
        &others,
        &library(),
    )
    .mistakes
    .into_iter()
    .map(|m| format!("{}:{}: {}", m.file, m.line, m.words))
    .collect()
}

fn fine(flow: &Flow) -> Made {
    let made = to_cas(flow, "Slime", &known(), false);
    assert_eq!(made.mistakes, vec![], "{}", made.text);
    let says = cas_says(&made);
    assert!(says.is_empty(), "{says:#?}\n{}", made.text);
    assert_eq!(made.text.lines().count(), made.lines.len());
    // Watched, it's as sound.
    let watched = to_cas(flow, "Slime", &known(), true);
    assert_eq!(cas_says(&watched), Vec::<String>::new(), "{}", watched.text);
    made
}

/// A node written short: its ID, its kind and its boxes.
type Short<'a> = (&'a str, &'a str, &'a [(&'a str, Value)]);

/// A page written short: `id kind slot=value …`, and lines `n1.next>n2`.
fn flow(nodes: &[Short], wires: &[&str]) -> Flow {
    Flow {
        page: page(nodes, wires),
        ..Flow::default()
    }
}

fn page(nodes: &[Short], wires: &[&str]) -> Page {
    Page {
        nodes: nodes
            .iter()
            .map(|(id, kind, values)| {
                let (kind, of) = kind.split_once(':').unwrap_or((kind, ""));
                Node {
                    id: id.to_string(),
                    kind: kind.to_string(),
                    of: of.to_string(),
                    values: values
                        .iter()
                        .map(|(k, v)| (k.to_string(), v.clone()))
                        .collect(),
                    ..Node::default()
                }
            })
            .collect(),
        wires: wires
            .iter()
            .map(|w| {
                let (from, to) = w.split_once('>').unwrap();
                Wire {
                    from: from.into(),
                    to: to.into(),
                    bends: Vec::new(),
                }
            })
            .collect(),
        frames: Vec::new(),
    }
}

fn text(t: &str) -> Value {
    Value::Text(t.to_string())
}

#[test]
fn the_list_is_whole_and_each_key_is_there_once() {
    let rows = list::rows();
    assert!(rows.len() > 200, "{}", rows.len());
    let mut seen = std::collections::BTreeSet::new();
    for row in rows {
        assert!(seen.insert(&row.key), "{} is there twice", row.key);
        assert!(
            !row.says.is_empty() && row.says.ends_with('.'),
            "{}",
            row.key
        );
        assert!(!row.name.is_empty());
        for slot in &row.slots {
            assert!(Type::read(&slot.ty.write()) == Some(slot.ty.clone()));
        }
    }
}

#[test]
fn everything_the_engine_offers_has_a_node() {
    let list = include_str!("nodes.toml");
    let code = include_str!("to_cas.rs");
    let mut module = String::new();
    let mut missing = Vec::new();
    for line in library().lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if line.starts_with("export ") && words.contains(&"module") {
            let at = words.iter().position(|w| *w == "module").unwrap();
            module = words[at + 1].to_string();
            continue;
        }
        if line.starts_with('}') || line.trim_start().starts_with("--") {
            continue;
        }
        let name = if line.starts_with("    event ") || line.starts_with("export event ") {
            line.split('(')
                .next()
                .and_then(|l| l.split_whitespace().last())
        } else if line.starts_with("    method ") {
            line.split('(').find_map(|part| {
                let last = part.split_whitespace().last()?;
                (last != "Array" && last != "method" && !last.starts_with(')')).then_some(last)
            })
        } else if line.starts_with("    ") && line.contains(": ") && !module.is_empty() {
            line.split(':')
                .next()
                .and_then(|l| l.split_whitespace().last())
        } else {
            None
        };
        let Some(name) = name else { continue };
        let whole = format!("{module}.{name}");
        let there = list.contains(&format!(".{name}"))
            || list.contains(&format!("={name}"))
            || list.contains(&format!("\"{name}\""))
            || code.contains(&format!("hit.{name}"))
            || (name == "Picked" && list.contains("{button}"))
            || (name == "Named" && list.contains("{box}"))
            || (name.starts_with("cell") && code.contains("cell{kind}"))
            || (name.starts_with("setCell") && code.contains("setCell{kind}"));
        if !there && !NO_NODE.iter().any(|(n, _)| *n == whole) {
            missing.push(whole);
        }
    }
    assert!(
        missing.is_empty(),
        "the engine offers these, and no node in nodes.toml does them: {missing:?}"
    );
}

/// What a line into a slot of this type can come from.
fn giver(ty: &Type) -> (&'static str, &'static str) {
    if ty.many {
        return match ty.kind {
            Kind::Words => ("savedGames", "value"),
            Kind::Place => ("paintedCells", "value"),
            _ => ("allTagged", "value"),
        };
    }
    match ty.kind {
        Kind::Place => ("mousePlace", "value"),
        Kind::Bool => ("isTalking", "value"),
        Kind::Words => ("theTalk", "words"),
        Kind::Number => ("timeInState", "value"),
        Kind::Whole => ("randomWhole", "value"),
        Kind::Any => ("randomWhole", "value"),
        _ => ("nearest", "value"),
    }
}

#[test]
fn every_node_becomes_cas_that_works() {
    let known = known();
    let mut wrong = Vec::new();
    for row in list::rows() {
        if row.hidden || matches!(row.key.as_str(), "stopRepeating" | "end") {
            continue;
        }
        for joined in [false, true] {
            let mut flow = Flow {
                states: vec!["Calm".into(), "Angry".into()],
                variables: vec![Variable::new("alive", "bool")],
                ..Flow::default()
            };
            let node = Node {
                id: "n2".into(),
                kind: row.key.clone(),
                ..Node::default()
            };
            flow.page.nodes = vec![
                Node {
                    id: "n1".into(),
                    kind: if row.is_start() {
                        row.key.clone()
                    } else {
                        "begin".into()
                    },
                    ..Node::default()
                },
                node.clone(),
            ];
            let me = if row.is_start() { 0 } else { 1 };
            let slots = View::new(&flow, &known).slots(&flow.page.nodes[me]);
            for (n, slot) in slots.iter().enumerate() {
                let ty = View::new(&flow, &known).slot_type(&flow.page.nodes[me], slot);
                let layers = ty.many && ty.kind == Kind::Whole;
                let joins = joined && !slot.typed && !layers;
                if slot.needed || (joins && ty.kind != Kind::Choice && ty.kind != Kind::Colour) {
                    let (kind, answer) = giver(&ty);
                    let id = format!("g{n}");
                    let mut from = Node {
                        id: id.clone(),
                        kind: kind.into(),
                        ..Node::default()
                    };
                    from.values.insert("tag".into(), text("Rock"));
                    flow.page.nodes.push(from);
                    let to = format!("{}.{}", flow.page.nodes[me].id, slot.key);
                    flow.page.join(&format!("{id}.{answer}"), &to);
                    continue;
                }
                let options = View::new(&flow, &known).options(&ty);
                let value = if ty.kind == Kind::Choice {
                    options.last().map(|o| text(o))
                } else if ty.kind == Kind::Bool && slot.start.text().is_empty() {
                    Some(text("$alive"))
                } else if ty.kind == Kind::Entity && slot.start.text().is_empty() {
                    Some(text("itself"))
                } else if ty.is_open() && slot.start == Value::Text(String::new()) {
                    Some(text("$alive"))
                } else {
                    None
                };
                if ty.kind == Kind::Choice && options.is_empty() && !ty.of.is_empty() {
                    wrong.push(format!("{}: no options for {}", row.key, ty.of));
                }
                if let Some(value) = value {
                    flow.page.nodes[me].values.insert(slot.key.clone(), value);
                }
            }
            if row.key == "is" {
                flow.page.nodes[me].values.insert("sign".into(), text("=="));
                flow.page.nodes[me]
                    .values
                    .insert("b".into(), Value::Bool(true));
                flow.page.wires.retain(|w| w.to != "n2.b" && w.to != "n2.a");
                flow.page.nodes[me]
                    .values
                    .insert("a".into(), text("$alive"));
            }
            if row.key == "check" {
                flow.page.nodes.push(Node {
                    id: "s".into(),
                    kind: "stateNow".into(),
                    ..Node::default()
                });
                flow.page.join("s.value", "n2.value");
                flow.page.nodes.push(Node {
                    id: "p".into(),
                    kind: "print".into(),
                    ..Node::default()
                });
                flow.page.join("n2.Calm", "p");
            }
            if row.is_value() {
                // Each answer written in words.
                let answers = View::new(&flow, &known).answers(&node);
                let mut last = "n1".to_string();
                for (n, answer) in answers.iter().enumerate() {
                    let id = format!("p{n}");
                    flow.page.nodes.push(Node {
                        id: id.clone(),
                        kind: "print".into(),
                        ..Node::default()
                    });
                    let ty = View::new(&flow, &known).answer_type(&node, &answer.key);
                    if ty.many {
                        flow.page.nodes.push(Node {
                            id: format!("c{n}"),
                            kind: "howMany".into(),
                            ..Node::default()
                        });
                        flow.page
                            .join(&format!("n2.{}", answer.key), &format!("c{n}.list"));
                        flow.page
                            .join(&format!("c{n}.value"), &format!("{id}.words"));
                    } else {
                        flow.page
                            .join(&format!("n2.{}", answer.key), &format!("{id}.words"));
                    }
                    flow.page.join(&format!("{last}.next"), &id);
                    last = id;
                }
            } else if row.is_start() {
                flow.page.nodes[1].kind = "print".into();
                flow.page.join("n1.next", "n2");
                if let Some(answer) = row.answers.first() {
                    flow.page.join(&format!("n1.{}", answer.key), "n2.words");
                }
                if joined && row.answers.len() > 1 {
                    let mut last = "n2".to_string();
                    for (n, answer) in row.answers.iter().enumerate().skip(1) {
                        let id = format!("p{n}");
                        flow.page.nodes.push(Node {
                            id: id.clone(),
                            kind: "print".into(),
                            ..Node::default()
                        });
                        flow.page
                            .join(&format!("n1.{}", answer.key), &format!("{id}.words"));
                        flow.page.join(&format!("{last}.next"), &id);
                        last = id;
                    }
                }
            } else {
                flow.page.join("n1.next", "n2");
                for (n, way) in row.ways.iter().enumerate() {
                    let id = format!("w{n}");
                    flow.page.nodes.push(Node {
                        id: id.clone(),
                        kind: "print".into(),
                        ..Node::default()
                    });
                    flow.page.join(&format!("n2.{}", way.key), &id);
                    if let Some(answer) = row.answers.first()
                        && (row.key != "forEach" && row.key != "repeat" || way.key == "each")
                    {
                        flow.page
                            .join(&format!("n2.{}", answer.key), &format!("{id}.words"));
                    }
                }
            }
            // Read back from its file, it's the same.
            assert_eq!(read(&write(&flow)).unwrap(), flow, "{}", row.key);
            let made = to_cas(&flow, "Slime", &known, false);
            let mistakes: Vec<_> = made.mistakes.iter().filter(|m| !m.warning).collect();
            if !mistakes.is_empty() {
                wrong.push(format!("{} ({joined}): {mistakes:?}", row.key));
            }
            let says = cas_says(&made);
            if !says.is_empty() {
                wrong.push(format!("{} ({joined}): {says:?}\n{}", row.key, made.text));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A level with one entity with the flow on it, played, and what was
/// printed.
fn play(flow: &Flow, ticks: u32, mut each: impl FnMut(u32, &mut World, &mut Frame)) -> Vec<String> {
    let made = fine(flow);
    let others = vec![
        ("code/farmer".to_string(), FARMER.to_string()),
        ("Slime".to_string(), made.text.clone()),
    ];
    let files: Vec<String> = others.iter().map(|(n, _)| n.clone()).collect();
    let mut bridge = Bridge::cas_with_tables(
        &crate::code::root(&files),
        crate::code::ROOT,
        1,
        &["Use".into(), "Move".into()],
        std::collections::BTreeMap::new(),
        &["Soil".into()],
        &names(),
        &[],
        &others,
    )
    .unwrap_or_else(|e| panic!("{e}\n{}", made.text));
    let mut world = World::default();
    let slime = world.spawn("Slime", Transform::default());
    let farmer = world.spawn("Farmer", Transform::default());
    world.get_mut(farmer).unwrap().tags.push("Player".into());
    bridge.put_on(slime, "Slime");
    bridge.put_on(farmer, "Farmer");
    let mut said = Vec::new();
    for tick in 0..ticks {
        let mut input = Frame::default();
        each(tick, &mut world, &mut input);
        bridge
            .tick(&mut world, &input, u64::from(tick) + 1)
            .unwrap_or_else(|e| panic!("{e:?}\n{}", made.text));
        said.extend(bridge.take_printed());
    }
    said
}

#[test]
fn a_first_flow_runs() {
    let first = flow(
        &[
            ("n1", "begin", &[]),
            ("n2", "print", &[("words", text("Hello {you}"))]),
        ],
        &["n1.next>n2"],
    );
    assert_eq!(play(&first, 3, |_, _, _| {}), ["Hello {you}"]);
}

/// Whether Use is pressed, as an input frame.
fn using(down: bool) -> Frame {
    use crate::input::{Action, Actions, Devices};
    let mut actions = Actions::default();
    actions
        .0
        .insert("Use".into(), Action::Button(vec!["E".into()]));
    let mut devices = Devices::default();
    devices.set("E", down);
    devices.sample(&actions)
}

#[test]
fn a_slime_with_states_waits_and_repeats() {
    let mut slime = flow(
        &[
            ("n1", "begin", &[]),
            ("n2", "state:Angry", &[]),
            ("n3", "print", &[("words", text("grr"))]),
            ("n4", "wait", &[("seconds", Value::Float(0.1))]),
            ("n5", "state:Calm", &[]),
            ("n6", "print", &[("words", text("calm"))]),
            ("n7", "repeat", &[("times", Value::Int(3))]),
            ("n8", "print", &[]),
            ("n9", "wait", &[("seconds", Value::Float(0.05))]),
            ("n10", "print", &[("words", text("done"))]),
            ("n11", "print", &[("words", text("over"))]),
        ],
        &[
            "n1.next>n2",
            "n2.begins>n3",
            "n3.next>n4",
            "n4.next>n5",
            "n2.ends>n11",
            "n5.begins>n6",
            "n6.next>n7",
            "n7.each>n8",
            "n7.count>n8.words",
            "n8.next>n9",
            "n7.after>n10",
        ],
    );
    slime.states = vec!["Asleep".into(), "Calm".into(), "Angry".into()];
    slime.start = "Asleep".into();
    let said = play(&slime, 60, |_, _, _| {});
    assert_eq!(said, ["grr", "over", "calm", "1", "2", "3", "done"]);
}

#[test]
fn check_asks_the_state_and_two_lines_go_into_one_node() {
    let mut slime = flow(
        &[
            ("n1", "input", &[("action", text("Use"))]),
            ("n2", "check", &[]),
            ("n3", "stateNow", &[]),
            ("n4", "state:Angry", &[]),
            ("n5", "print", &[("words", text("growl"))]),
            ("n6", "print", &[("words", text("struck"))]),
        ],
        &[
            "n1.next>n2",
            "n3.value>n2.value",
            "n2.Calm>n6",
            "n2.Asleep>n6",
            "n6.next>n4",
            "n2.Angry>n5",
        ],
    );
    slime.states = vec!["Calm".into(), "Asleep".into(), "Angry".into()];
    let said = play(&slime, 6, |tick, _, input| *input = using(tick % 2 == 1));
    assert_eq!(said, ["struck", "growl", "growl"]);
}

#[test]
fn variables_modules_and_a_node_of_its_own_work_together() {
    let mut slime = flow(
        &[
            ("n1", "begin", &[]),
            (
                "n2",
                "set:seeds",
                &[("sign", text("+:")), ("to", Value::Int(2))],
            ),
            ("n3", "own:Pay", &[("much", text("$seeds"))]),
            ("n4", "print", &[]),
            ("n5", "print", &[]),
            ("n6", "writeWords", &[("pattern", text("Gold: {gold}!"))]),
            ("n7", "module", &[]),
            (
                "n8",
                "is",
                &[
                    ("a", text("$seeds")),
                    ("sign", text(">=")),
                    ("b", Value::Int(5)),
                ],
            ),
            ("n9", "print", &[("words", text("rich"))]),
        ],
        &[
            "n1.next>n2",
            "n2.next>n3",
            "n3.next>n4",
            "n3.twice>n4.words",
            "n4.next>n5",
            "n7.gold>n6.w_gold",
            "n6.value>n5.words",
            "n5.next>n8",
            "n8.then>n9",
        ],
    );
    slime.page.node_mut("n7").unwrap().module = "Farmer".into();
    slime.variables = vec![Variable {
        start: Some(Value::Int(3)),
        range: Some([0.0, 9.0]),
        tip: "How many it has".into(),
        ..Variable::new("seeds", "whole")
    }];
    let mut pay = Own {
        name: "Pay".into(),
        takes: vec![Variable::new("much", "whole")],
        gives: vec![
            Variable::new("twice", "whole"),
            Variable::new("paid", "bool"),
        ],
        page: page(
            &[
                ("n1", "ownStart", &[]),
                (
                    "n2",
                    "setModule:gold",
                    &[("sign", text("+:")), ("to", text("$much"))],
                ),
                ("n3", "wait", &[("seconds", Value::Float(0.05))]),
                ("n4", "end", &[("paid", Value::Bool(true))]),
                ("n5", "multiply", &[("b", Value::Int(2))]),
            ],
            &[
                "n1.next>n2",
                "n2.next>n3",
                "n3.next>n4",
                "n1.much>n5.a",
                "n5.value>n4.twice",
            ],
        ),
    };
    let set = pay.page.node_mut("n2").unwrap();
    set.module = "Farmer".into();
    slime.own = vec![pay];
    let said = play(&slime, 20, |_, _, _| {});
    assert_eq!(said, ["10", "Gold: 12!", "rich"]);
}

#[test]
fn a_flow_hears_its_own_events_and_goes_through_everyone() {
    let mut slime = flow(
        &[
            ("n1", "begin", &[]),
            ("n2", "forEach", &[]),
            ("n3", "allWith", &[("module", text("Farmer"))]),
            ("n4", "hasTag", &[("tag", text("Player"))]),
            ("n5", "when", &[]),
            ("n6", "remove", &[]),
            ("n7", "send:Gone", &[]),
            ("n8", "hear:Gone", &[]),
            ("n9", "print", &[("words", text("gone"))]),
        ],
        &[
            "n1.next>n2",
            "n3.value>n2.list",
            "n2.each>n5",
            "n2.item>n4.who",
            "n4.value>n5.value",
            "n5.true>n6",
            "n2.item>n6.who",
            "n2.after>n7",
            "n8.next>n9",
        ],
    );
    slime.events = vec![Event {
        name: "Gone".into(),
    }];
    let mut left = 0;
    let said = play(&slime, 10, |_, world, _| left = world.iter().count());
    assert_eq!(said, ["gone"]);
    assert_eq!(left, 1, "the farmer was removed");
}

#[test]
fn waiting_again_starts_over_or_is_ignored() {
    for (again, wanted) in [("Run both", 2), ("Start over", 1), ("Ignore it", 1)] {
        let slime = flow(
            &[
                ("n1", "input", &[("action", text("Use"))]),
                (
                    "n2",
                    "wait",
                    &[("seconds", Value::Float(0.1)), ("again", text(again))],
                ),
                ("n3", "print", &[("words", text("shut"))]),
            ],
            &["n1.next>n2", "n2.next>n3"],
        );
        let said = play(&slime, 40, |tick, _, input| {
            *input = using(tick == 2 || tick == 5);
        });
        assert_eq!(said.len(), wanted, "{again}");
    }
}

#[test]
fn a_line_that_goes_round_with_a_pause_works_and_without_one_is_a_mistake() {
    let nodes: &[Short] = &[
        ("n1", "begin", &[]),
        ("n2", "print", &[("words", text("tick"))]),
        ("n3", "wait", &[("seconds", Value::Float(0.1))]),
    ];
    let round = flow(nodes, &["n1.next>n2", "n2.next>n3", "n3.next>n2"]);
    assert_eq!(play(&round, 20, |_, _, _| {}).len(), 4);
    let mut endless = round.clone();
    endless.page.nodes[2].kind = "print".into();
    let made = to_cas(&endless, "Slime", &known(), false);
    assert_eq!(made.mistakes.len(), 1);
    assert!(made.mistakes[0].words.contains("without a pause"));
    assert!(cas_says(&made).is_empty(), "the rest still runs");
}

#[test]
fn mistakes_name_the_node_and_say_what_to_do() {
    let one = |nodes: &[Short], wires: &[&str]| {
        let made = to_cas(&flow(nodes, wires), "Slime", &known(), false);
        assert!(cas_says(&made).is_empty(), "{}", made.text);
        let [m] = made.mistakes.as_slice() else {
            panic!("{:?}", made.mistakes)
        };
        (m.node.clone(), m.words.clone())
    };
    let (node, words) = one(
        &[("n1", "begin", &[]), ("n2", "playSound", &[])],
        &["n1.next>n2"],
    );
    assert_eq!(node, "n2");
    assert_eq!(words, "No sound chosen. Pick one in the Sound box.");
    let (node, words) = one(
        &[
            ("n1", "begin", &[]),
            ("n2", "repeat", &[]),
            ("n3", "timeInState", &[]),
        ],
        &["n1.next>n2", "n3.value>n2.times"],
    );
    assert_eq!(node, "n2");
    assert!(words.contains("Put a Round node between them"), "{words}");
    // What a node gives is only there once it has run.
    let (node, words) = one(
        &[
            ("n1", "entered", &[]),
            ("n2", "begin", &[]),
            ("n3", "remove", &[]),
        ],
        &["n2.next>n3", "n1.who>n3.who"],
    );
    assert_eq!(node, "n3");
    assert!(words.contains("Entered hasn't run by then"), "{words}");
    let (_, words) = one(
        &[
            ("n1", "clicked", &[]),
            ("n2", "move", &[]),
            ("n3", "mousePlace", &[]),
        ],
        &["n1.next>n2", "n3.value>n2.direction"],
    );
    assert!(words.starts_with("Move takes one small step"), "{words}");
}

#[test]
fn a_node_turned_off_is_gone_past() {
    let mut first = flow(
        &[
            ("n1", "begin", &[]),
            ("n2", "print", &[("words", text("one"))]),
            ("n3", "print", &[("words", text("two"))]),
        ],
        &["n1.next>n2", "n2.next>n3"],
    );
    first.page.nodes[1].off = true;
    assert_eq!(play(&first, 3, |_, _, _| {}), ["two"]);
}

#[test]
fn what_ran_is_known_while_it_s_watched() {
    let first = flow(
        &[("n1", "begin", &[]), ("n2", "print", &[])],
        &["n1.next>n2"],
    );
    let made = to_cas(&first, "Slime", &known(), true);
    let others = vec![
        ("code/farmer".to_string(), FARMER.to_string()),
        ("Slime".to_string(), made.text),
    ];
    let mut bridge = Bridge::cas_with_tables(
        &crate::code::root(&["code/farmer".into(), "Slime".into()]),
        crate::code::ROOT,
        1,
        &["Use".into(), "Move".into()],
        std::collections::BTreeMap::new(),
        &["Soil".into()],
        &names(),
        &[],
        &others,
    )
    .unwrap();
    let mut world = World::default();
    let slime = world.spawn("Slime", Transform::default());
    bridge.put_on(slime, "Slime");
    bridge.watch_flows(true);
    let mut ran = std::collections::BTreeSet::new();
    for tick in 1..4 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        ran.extend(bridge.take_flow_runs());
    }
    let ran: Vec<_> = ran.into_iter().collect();
    assert_eq!(ran.len(), 1);
    assert_eq!(
        (ran[0].entity, ran[0].flow.as_str(), ran[0].wire),
        (slime, "Slime", 0)
    );
}

#[test]
fn a_games_flows_know_its_code_and_each_other() {
    use super::project::{GameFlow, cas_name, known, make};
    assert_eq!(cas_name("code/Slime.cflow").as_deref(), Some("code/Slime"));
    let code = vec![(
        "code/farmer".to_string(),
        "import Entity from \"game\";\nexport state Tool = [Hoe, Can];\nexport module Farmer { int gold: 7; Tool tool: Tool.Hoe; \
         Entity friend: nothing; event Paid(); }\nend\n"
            .to_string(),
    )];
    let mut slime = flow(
        &[
            ("n1", "begin", &[]),
            ("n2", "print", &[]),
            ("n3", "module", &[]),
            ("n4", "module", &[]),
            ("n5", "print", &[]),
            ("n6", "setModule:tool", &[("to", text("Can"))]),
        ],
        &[
            "n1.next>n2",
            "n3.tool>n2.words",
            "n2.next>n6",
            "n6.next>n5",
            "n4.open>n5.words",
        ],
    );
    slime.page.node_mut("n3").unwrap().module = "Farmer".into();
    slime.page.node_mut("n6").unwrap().module = "Farmer".into();
    slime.page.node_mut("n4").unwrap().module = "Door".into();
    let door = Flow {
        variables: vec![Variable::new("open", "bool")],
        ..Flow::default()
    };
    let game = |file: &str, flow: &Flow| GameFlow {
        file: file.into(),
        flow: flow.clone(),
    };
    let flows = vec![
        game("code/Slime", &slime),
        game("code/Door", &door),
        game("old/Door", &door),
        game("code/Farmer", &door),
        game("World", &door),
        game("my door", &door),
    ];
    let found = crate::code::check(
        &crate::code::root(&["code/farmer".into()]),
        crate::code::ROOT,
        &code,
        &library(),
    );
    let known = known(&library(), &names(), &[], &found, &flows);
    let made = make(&flows, &known, false);
    assert_eq!(made[0].mistakes, vec![], "{}", made[0].text);
    assert_eq!(made[1].mistakes, vec![]);
    for left in &made[2..] {
        assert!(left.text.is_empty() && left.mistakes[0].words.contains("Rename"));
    }
    let mut others = code;
    others.extend(made[..2].iter().map(|m| (m.file.clone(), m.text.clone())));
    let files: Vec<String> = others.iter().map(|(n, _)| n.clone()).collect();
    let found = crate::code::check(
        &crate::code::root(&files),
        crate::code::ROOT,
        &others,
        &library(),
    );
    assert_eq!(found.mistakes, vec![], "{}", made[0].text);
}

#[test]
fn renaming_and_taking_away_a_flow_s_own_things_is_followed() {
    use super::naming::Thing;
    let mut slime = flow(
        &[
            ("n1", "state:Calm", &[]),
            ("n2", "input", &[("while", text("Calm"))]),
            ("n3", "check", &[]),
            ("n4", "stateNow", &[]),
            ("n5", "set:gold", &[("to", text("$gold"))]),
            ("n6", "own:Pay", &[("much", Value::Int(2))]),
            ("n7", "send:Paid", &[]),
            ("n8", "print", &[]),
        ],
        &["n4.value>n3.value", "n3.Calm>n5", "n6.left>n8.words"],
    );
    slime.states = vec!["Calm".into(), "Angry".into()];
    slime.variables = vec![Variable::new("gold", "whole")];
    slime.events = vec![Event {
        name: "Paid".into(),
    }];
    slime.own = vec![Own {
        name: "Pay".into(),
        takes: vec![Variable::new("much", "whole")],
        gives: vec![Variable::new("left", "whole")],
        page: page(
            &[
                ("n1", "ownStart", &[]),
                ("n2", "end", &[]),
                ("n3", "get:much", &[]),
            ],
            &["n1.much>n2.left"],
        ),
    }];
    slime.rename(&Thing::State("Calm".into()), "Quiet");
    slime.rename(&Thing::Variable("gold".into()), "coins");
    slime.rename(&Thing::Event("Paid".into()), "Done");
    slime.rename(&Thing::Takes("Pay".into(), "much".into()), "price");
    slime.rename(&Thing::Gives("Pay".into(), "left".into()), "rest");
    slime.rename(&Thing::Own("Pay".into()), "Buy");
    let node = |id: &str| slime.page.node(id).unwrap();
    assert_eq!(node("n1").of, "Quiet");
    assert_eq!(node("n2").values["while"], text("Quiet"));
    assert!(slime.page.out_of("n3", "Quiet").is_some());
    assert_eq!(node("n5").of, "coins");
    assert_eq!(node("n5").values["to"], text("$coins"));
    assert_eq!(node("n6").of, "Buy");
    assert_eq!(node("n6").values["price"], Value::Int(2));
    assert_eq!(node("n7").of, "Done");
    assert_eq!(slime.page.wires[2].from, "n6.rest");
    let buy = slime.own_node("Buy").unwrap();
    assert_eq!(buy.page.wires[0].from, "n1.price");
    assert_eq!(buy.page.wires[0].to, "n2.rest");
    assert_eq!(buy.page.node("n3").unwrap().of, "price");
    // Copied, moved, and names that can't be.
    let copy = slime.duplicate(&Thing::Variable("coins".into()));
    assert_eq!(copy.name(), "coins2");
    slime.reorder(&copy, Some("coins"));
    assert_eq!(slime.variables[0].name, "coins2");
    assert!(slime.name_trouble(&copy, "coins").is_some(), "taken");
    assert!(slime.name_trouble(&copy, "is").is_some(), "Cas's own word");
    assert!(slime.name_trouble(&copy, "my coins").is_some());
    assert_eq!(slime.name_trouble(&copy, "seeds"), None);
    slime.take_away(&copy);
    assert_eq!(slime.variables.len(), 1);
}

#[test]
fn some_nodes_become_one_and_the_flow_does_the_same() {
    use super::gather::into_one;
    let mut slime = flow(
        &[
            ("n1", "begin", &[]),
            ("n2", "print", &[("words", text("start"))]),
            ("n3", "set:gold", &[("sign", text("+:"))]),
            ("n4", "wait", &[("seconds", Value::Float(0.05))]),
            ("n5", "print", &[]),
            (
                "n6",
                "multiply",
                &[("a", text("$gold")), ("b", Value::Int(2))],
            ),
            ("n7", "add", &[("a", Value::Int(2)), ("b", Value::Int(3))]),
        ],
        &[
            "n1.next>n2",
            "n2.next>n3",
            "n3.next>n4",
            "n4.next>n5",
            "n7.value>n3.to",
            "n6.value>n5.words",
        ],
    );
    slime.variables = vec![Variable::new("gold", "whole")];
    let before = play(&slime, 20, |_, _, _| {});
    assert_eq!(before, ["start", "10"]);
    let ids = |all: &[&str]| all.iter().map(|i| i.to_string()).collect::<Vec<_>>();
    let mut one = slime.clone();
    let (made, name) = into_one(&mut one, None, &ids(&["n3", "n4", "n6"]), &known()).unwrap();
    let own = one.own_node(&name).unwrap();
    assert_eq!((own.takes.len(), own.gives.len()), (1, 1));
    assert_eq!(one.page.nodes.len(), 5);
    assert_eq!(
        one.page.wires[one.page.out_of("n2", "next").unwrap()].to,
        made
    );
    assert_eq!(play(&one, 20, |_, _, _| {}), before);
    // To the end of the line, with nothing after it.
    let mut one = slime.clone();
    into_one(
        &mut one,
        None,
        &ids(&["n2", "n3", "n4", "n5", "n6", "n7"]),
        &known(),
    )
    .unwrap();
    assert_eq!(play(&one, 20, |_, _, _| {}), before);
    // What can't be one says why, and changes nothing.
    let why = |all: &[&str]| {
        let mut one = slime.clone();
        let why = into_one(&mut one, None, &ids(all), &known()).unwrap_err();
        assert_eq!(one, slime);
        why
    };
    assert!(why(&["n1", "n2"]).contains("starts a line"));
    assert!(why(&["n6"]).contains("Nothing here runs"));
    assert!(why(&["n2", "n5"]).contains("more than one place"));
}

#[test]
fn a_way_that_stops_isn_t_made_to_go_on() {
    use super::gather::into_one;
    let slime = flow(
        &[
            ("n1", "begin", &[]),
            ("n2", "when", &[("value", Value::Bool(false))]),
            ("n3", "print", &[("words", text("yes"))]),
            ("n4", "print", &[("words", text("after"))]),
        ],
        &["n1.next>n2", "n2.true>n3", "n3.next>n4"],
    );
    let ids: Vec<String> = ["n2", "n3"].map(String::from).to_vec();
    let mut one = slime.clone();
    let why = into_one(&mut one, None, &ids, &known()).unwrap_err();
    assert!(why.contains("stops, at When false"), "{why}");
}

/// A flow, and the code someone would write for the same, on 1,000 entities.
#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_flow_costs_what_its_code_costs() {
    let mut slime = flow(
        &[
            ("n1", "update", &[]),
            (
                "n2",
                "is",
                &[
                    ("a", text("$count")),
                    ("sign", text(">")),
                    ("b", Value::Int(100)),
                ],
            ),
            ("n3", "set:count", &[("to", Value::Int(0))]),
            (
                "n4",
                "set:count",
                &[("sign", text("+:")), ("to", Value::Int(1))],
            ),
            ("n5", "turnBy", &[]),
        ],
        &["n1.next>n2", "n2.then>n3", "n2.or>n4"],
    );
    slime.page.nodes.pop();
    slime.variables = vec![Variable::new("count", "whole")];
    let by_hand = "export module Slime {\n    int count: 0;\n    update {\n        \
                   is count > 100? then {\n            count: 0;\n        } or {\n            \
                   count +: 1;\n        }\n    }\n}\nend\n";
    let time = |code: String, watched: bool| {
        let others = vec![("Slime".to_string(), code)];
        let mut bridge = Bridge::cas_with_tables(
            &crate::code::root(&["Slime".into()]),
            crate::code::ROOT,
            1,
            &["Use".into(), "Move".into()],
            std::collections::BTreeMap::new(),
            &["Soil".into()],
            &names(),
            &[],
            &others,
        )
        .unwrap();
        bridge.watch_flows(watched);
        let mut world = World::default();
        for _ in 0..1_000 {
            let id = world.spawn("Slime", Transform::default());
            bridge.put_on(id, "Slime");
        }
        let input = Frame::default();
        bridge.tick(&mut world, &input, 1).unwrap();
        let start = std::time::Instant::now();
        for tick in 2..=121 {
            bridge.tick(&mut world, &input, tick).unwrap();
            bridge.take_flow_runs();
        }
        start.elapsed().as_secs_f64() * 1000.0 / 120.0
    };
    let made = |watch| to_cas(&slime, "Slime", &known(), watch).text;
    let (hand, flow) = (time(by_hand.to_string(), false), time(made(false), false));
    let watched = time(made(true), true);
    println!(
        "scale | 1,000 by hand: {hand:.2} ms a tick, as a flow: {flow:.2} ms, watched: {watched:.2} ms"
    );
}

/// A node of its own called `name`, with this inside.
fn own(name: &str, page: Page) -> Own {
    Own {
        name: name.into(),
        page,
        ..Own::default()
    }
}

/// The words of what's wrong with a flow that Cas has nothing against.
fn trouble(flow: &Flow) -> String {
    let made = to_cas(flow, "Slime", &known(), false);
    assert_eq!(cas_says(&made), Vec::<String>::new(), "{}", made.text);
    let words: Vec<String> = made.mistakes.into_iter().map(|m| m.words).collect();
    words.join("\n")
}

#[test]
fn nodes_inside_and_outside_with_the_same_id_keep_their_own_time() {
    let wait = ("n2", "wait", &[("again", text("Start over"))][..]);
    let ignore = ("n3", "wait", &[("again", text("Ignore it"))][..]);
    let cool = |s: f64| [("seconds", Value::Float(s))];
    let (long, short) = (cool(9.0), cool(1.0));
    let mut both = flow(
        &[
            ("n1", "begin", &[]),
            wait,
            ignore,
            ("n4", "cooldown", &long),
            ("n5", "own:Splash", &[]),
        ],
        &["n1.next>n2", "n2.next>n3", "n3.next>n4", "n4.ready>n5"],
    );
    let inside = page(
        &[
            ("n1", "ownStart", &[]),
            wait,
            ignore,
            ("n4", "cooldown", &short),
        ],
        &["n1.next>n2", "n2.next>n3", "n3.next>n4"],
    );
    both.own.push(own("Splash", inside));
    fine(&both);
}

#[test]
fn a_node_after_one_turned_off_with_two_lines_in_is_made_once() {
    let mut two = flow(
        &[
            ("n1", "begin", &[]),
            ("n9", "landed", &[]),
            ("n2", "print", &[]),
            ("n3", "wait", &[("again", text("Start over"))]),
            ("n4", "print", &[("words", text("once"))]),
        ],
        &["n1.next>n2", "n9.next>n2", "n2.next>n3", "n3.next>n4"],
    );
    two.page.node_mut("n2").unwrap().off = true;
    let made = fine(&two);
    assert_eq!(made.text.matches("\"once\"").count(), 1, "{}", made.text);
}

#[test]
fn names_of_own_nodes_never_run_into_others() {
    for name in ["Splash", "Entity", "Begun", "FlowPlace", "TickSeconds"] {
        let mut named = flow(
            &[("n1", "begin", &[]), ("n2", &format!("own:{name}"), &[])],
            &["n1.next>n2"],
        );
        named.variables.push(Variable::new("splash", "whole"));
        named.variables.push(Variable::new("SplashNode", "whole"));
        let inside = page(
            &[("s", "ownStart", &[]), ("p", "print", &[])],
            &["s.next>p"],
        );
        named.own.push(own(name, inside));
        fine(&named);
    }
}

#[test]
fn circles_through_several_nodes_are_found() {
    // Two starts into one circle, each at another node of it.
    let nodes: &[Short] = &[
        ("n1", "begin", &[]),
        ("n2", "landed", &[]),
        ("a", "print", &[]),
        ("b", "print", &[]),
        ("w", "wait", &[("seconds", Value::Float(0.1))]),
    ];
    let round = flow(nodes, &["n1.next>a", "n2.next>b", "a.next>b", "b.next>a"]);
    assert!(trouble(&round).contains("without a pause"));
    let paused = flow(
        nodes,
        &["n1.next>a", "n2.next>b", "a.next>b", "b.next>w", "w.next>a"],
    );
    assert!(play(&paused, 60, |_, _, _| {}).len() > 10);
    // A Cooldown that isn't ready goes straight on: no pause.
    let cool = flow(
        &[("n1", "begin", &[]), ("c", "cooldown", &[])],
        &["n1.next>c", "c.notYet>c"],
    );
    assert!(trouble(&cool).contains("without a pause"));
}

#[test]
fn an_own_node_inside_itself_is_a_mistake() {
    let inside = |other: &str| {
        page(
            &[("s", "ownStart", &[]), ("o", &format!("own:{other}"), &[])],
            &["s.next>o"],
        )
    };
    let mut two = flow(
        &[("n1", "begin", &[]), ("n2", "own:One", &[])],
        &["n1.next>n2"],
    );
    two.own = vec![own("One", inside("Two")), own("Two", inside("One"))];
    assert!(trouble(&two).contains("inside itself"));
}

#[test]
fn what_never_runs_inside_an_own_node_is_said() {
    let mut lost = flow(
        &[("n1", "begin", &[]), ("n2", "own:Go", &[])],
        &["n1.next>n2"],
    );
    lost.states = vec!["Calm".into(), "Mad".into()];
    let inside = page(
        &[
            ("s", "ownStart", &[]),
            ("t", "state:Mad", &[]),
            ("u", "update", &[]),
            ("p", "print", &[]),
            ("q", "print", &[]),
        ],
        &["s.next>t", "t.begins>p", "u.next>q"],
    );
    lost.own.push(own("Go", inside));
    let words = trouble(&lost);
    assert!(
        words.contains("What follows Mad here never runs"),
        "{words}"
    );
    assert!(words.contains("What follows Update here never runs"));
}

#[test]
fn making_one_node_never_hides_the_flow_s_variables() {
    let mut hearts = flow(
        &[
            ("n1", "begin", &[]),
            ("g", "get:hearts", &[]),
            ("p", "print", &[]),
            ("s", "set:hearts", &[("to", Value::Int(3))]),
            ("q", "print", &[("words", text("$hearts"))]),
        ],
        &["n1.next>p", "p.next>s", "s.next>q", "g.value>p.words"],
    );
    hearts.variables.push(Variable::new("hearts", "whole"));
    let before = play(&hearts, 2, |_, _, _| {});
    assert_eq!(before, ["0", "3"]);
    gather::into_one(&mut hearts, None, &["p".into(), "s".into()], &known()).unwrap();
    assert_eq!(play(&hearts, 2, |_, _, _| {}), before);
    // One made by hand that does hide it says so.
    let was = hearts.own[0].takes[0].name.clone();
    let take = super::naming::Thing::Takes(hearts.own[0].name.clone(), was);
    hearts.rename(&take, "hearts");
    assert!(trouble(&hearts).contains("can't be reached in here"));
}

#[test]
fn a_check_of_one_picked_by_chance_picks_once() {
    let mut pick = flow(
        &[
            ("n1", "begin", &[]),
            ("g", "get:kinds", &[]),
            ("r", "randomPick", &[]),
            ("c", "check", &[]),
            ("x", "print", &[]),
            ("y", "print", &[]),
        ],
        &[
            "n1.next>c",
            "g.value>r.list",
            "r.value>c.value",
            "c.One>x",
            "c.Two>y",
        ],
    );
    pick.choices.push(Choices {
        name: "Kind".into(),
        options: vec!["One".into(), "Two".into()],
    });
    pick.variables.push(Variable::new("kinds", "choice:Kind[]"));
    let made = fine(&pick);
    assert_eq!(made.text.matches("Random.pick").count(), 1, "{}", made.text);
    pick.choices[0].options = vec!["One".into(), String::new(), "One".into()];
    let made = to_cas(&pick, "Slime", &known(), false);
    assert!(
        made.mistakes
            .iter()
            .any(|m| m.words.contains("empty choice"))
    );
}

#[test]
fn values_in_a_circle_and_long_chains_never_hang() {
    let answer = list::find("add").unwrap().answers[0].key.clone();
    let mut chain = flow(&[("n1", "begin", &[]), ("p", "print", &[])], &["n1.next>p"]);
    let add = |page: &mut Page, n: usize| {
        page.nodes.push(Node {
            id: format!("a{n}"),
            kind: "add".into(),
            ..Node::default()
        });
    };
    add(&mut chain.page, 0);
    for n in 1..60 {
        add(&mut chain.page, n);
        for slot in ["a", "b"] {
            let from = format!("a{}.{answer}", n - 1);
            chain.page.join(&from, &format!("a{n}.{slot}"));
        }
    }
    chain.page.join(&format!("a59.{answer}"), "p.words");
    let started = std::time::Instant::now();
    assert!(trouble(&chain).contains("Too much is worked out"));
    for slot in ["a", "b"] {
        chain
            .page
            .join(&format!("a59.{answer}"), &format!("a0.{slot}"));
    }
    assert!(trouble(&chain).contains("round in a circle"));
    let took = started.elapsed().as_secs();
    assert!(took < 10, "{took} s");
}

#[test]
fn a_line_of_thousands_of_nodes_is_followed() {
    let mut long = flow(&[("n0", "begin", &[])], &[]);
    for n in 1..2_000 {
        long.page.nodes.push(Node {
            id: format!("n{n}"),
            kind: "print".into(),
            ..Node::default()
        });
        long.page.wires.push(Wire {
            from: format!("n{}.next", n - 1),
            to: format!("n{n}"),
            bends: Vec::new(),
        });
    }
    let made = to_cas(&long, "Slime", &known(), false);
    assert_eq!(made.text.matches("print(").count(), 1_999);
}

#[test]
fn lists_of_choices_are_one_flow_s_and_others_may_use_them() {
    use super::project::{GameFlow, known, make};
    let mut maker = flow(&[("n1", "begin", &[])], &[]);
    maker.choices.push(Choices {
        name: "Mood".into(),
        options: vec!["Happy".into(), "Sad".into()],
    });
    let mut user = flow(&[("n1", "begin", &[])], &[]);
    user.variables.push(Variable::new("mood", "choice:Mood"));
    // As it was called when it was picked, before its file moved.
    let mut moved = user.clone();
    moved.variables[0].ty = "choice:Mood@old/Place".into();
    let game = |file: &str, flow: &Flow| GameFlow {
        file: file.into(),
        flow: flow.clone(),
    };
    let flows = [
        game("code/Maker", &maker),
        game("code/User", &user),
        game("code/Moved", &moved),
        game("code/Copy", &maker),
    ];
    let known = known(&library(), &names(), &[], &Default::default(), &flows);
    let made = make(&flows, &known, false);
    assert!(made[3].text.is_empty() && made[3].mistakes[0].words.contains("Mood"));
    let others: Vec<(String, String)> = made[..3]
        .iter()
        .map(|m| (m.file.clone(), m.text.clone()))
        .collect();
    let files: Vec<String> = others.iter().map(|(n, _)| n.clone()).collect();
    let root = crate::code::root(&files);
    let found = crate::code::check(&root, crate::code::ROOT, &others, &library());
    assert_eq!(found.mistakes, vec![]);
}
