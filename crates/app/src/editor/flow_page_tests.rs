use super::*;
use crate::ui::test_window::{self, Window};
use eframe::egui::{Event as Input, Modifiers, PointerButton};
use game::flow::list;
use game::flow::{Node, Value};

/// An editor with one flow open, in a window, its lists at the left and its
/// nodes beside them.
struct Bench {
    window: Window,
    editor: Editor,
}

const LISTS: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(150.0, 700.0));
const NODES: Rect = Rect::from_min_max(pos2(150.0, 0.0), pos2(600.0, 700.0));
const CARDS: Rect = Rect::from_min_max(pos2(700.0, 0.0), pos2(1000.0, 700.0));

impl Bench {
    fn new(flow: Flow) -> Self {
        let mut editor = Editor::headless();
        let mut page = OpenFlow::new("code/Slime.cflow", flow);
        page.fitted = true;
        page.view = GraphView {
            offset: vec2(0.0, 0.0),
            zoom: 1.0,
        };
        editor.flows.push(page);
        editor.bring_flow_forward(0);
        let mut bench = Self {
            window: Window::high(700.0),
            editor,
        };
        bench.frame(vec![]);
        bench
    }

    fn frame(&mut self, events: Vec<Input>) {
        let editor = &mut self.editor;
        self.window
            .frame(events, |ui| editor.flow_view(ui, LISTS, NODES, CARDS));
    }

    fn at(&self, name: &str) -> Pos2 {
        let spot = self.window.find(name);
        assert!(spot.is_positive(), "{name} is drawn");
        spot.center()
    }

    fn click(&mut self, at: Pos2, button: PointerButton) {
        let press = |pressed| Input::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Input::PointerMoved(at), press(true)]);
        self.frame(vec![press(false)]);
        self.frame(vec![]);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(test_window::press(from));
        for step in 1..=6 {
            let at = from + (to - from) * (step as f32 / 6.0);
            self.frame(vec![Input::PointerMoved(at)]);
        }
        self.frame(test_window::release(to));
        self.frame(vec![]);
    }

    fn page(&self) -> &OpenFlow {
        &self.editor.flows[0]
    }

    fn page_mut(&mut self) -> &mut OpenFlow {
        &mut self.editor.flows[0]
    }

    /// Whether a line goes from `from` to `to`.
    fn joined(&self, from: &str, to: &str) -> bool {
        let wires = &self.page().page().wires;
        wires.iter().any(|w| w.from == from && w.to == to)
    }
}

fn node(id: &str, kind: &str, x: f32, y: f32) -> Node {
    Node {
        id: id.into(),
        x,
        y,
        ..nodes::plain(kind)
    }
}

fn flow(nodes: Vec<Node>) -> Flow {
    Flow {
        page: Page {
            nodes,
            ..Page::default()
        },
        ..Flow::default()
    }
}

#[test]
fn every_node_there_is_can_be_drawn_and_offered() {
    let known = Known::default();
    let mut all = Vec::new();
    for (n, row) in list::rows().iter().enumerate() {
        all.push(node(&format!("n{n}"), &row.key, 0.0, 0.0));
        assert!(
            row.icon.is_empty() || nodes::icon_of(&row.icon).is_some(),
            "{} has the icon {}, which the editor doesn't",
            row.key,
            row.icon
        );
    }
    let flow = flow(all);
    let view = View::new(&flow, &known);
    let shown = nodes::shown(&view, &[]);
    for (row, drawn) in list::rows().iter().zip(&shown.nodes) {
        let arrow = drawn.ins.iter().any(|s| s.in_head);
        assert_eq!(arrow, row.takes_line, "{}", row.key);
    }
    let offered = nodes::offers(&view, &shown, None);
    for row in list::rows().iter().filter(|r| !r.hidden) {
        assert!(
            offered.iter().any(|(_, o)| o.label == row.name),
            "{} is in the menu",
            row.name
        );
    }
}

#[test]
fn a_line_dragged_out_offers_what_fits_and_joins_it() {
    let mut bench = Bench::new(flow(vec![node("n1", "begin", 16.0, 16.0)]));
    let from = bench.at("Begin play out ");
    bench.drag(from, pos2(400.0, 300.0));
    assert!(bench.page().dragging.searching.is_some());
    bench.frame(vec![Input::Text("print".into())]);
    bench.frame(test_window::key(egui::Key::Enter));
    bench.frame(vec![]);
    let made = bench.page().page().nodes.last().expect("made").clone();
    assert_eq!(made.kind, "print");
    assert!(bench.joined("n1.next", &made.id));
    assert_eq!(bench.page().picked, vec![made.id.clone()]);
    assert!(bench.page().unsaved);
    // Its words, typed on the node.
    bench.frame(vec![]);
    bench.frame(vec![]);
    let held = bench.at("Print box Words");
    bench.click(held, PointerButton::Primary);
    bench.frame(vec![Input::Text("hello".into())]);
    bench.frame(test_window::key(egui::Key::Enter));
    let words = &bench.page().page().nodes[1].values["words"];
    assert_eq!(*words, Value::Text("hello".into()));
    // One undo takes the typing back, and the next the node.
    bench.frame(vec![]);
    bench.editor.step_flow(true);
    assert!(bench.page().page().nodes[1].values.is_empty());
    bench.editor.step_flow(true);
    assert_eq!(bench.page().page().nodes.len(), 1);
    assert!(bench.page().page().wires.is_empty());
}

#[test]
fn a_value_goes_only_where_it_fits() {
    let mut bench = Bench::new(flow(vec![
        node("n1", "randomWhole", 16.0, 16.0),
        node("n2", "wait", 240.0, 160.0),
        node("n3", "remove", 240.0, 320.0),
    ]));
    let from = bench.at("Random whole number out ");
    bench.drag(from, bench.at("Wait"));
    assert!(
        bench.joined("n1.value", "n2.seconds"),
        "a whole one is a number"
    );
    bench.drag(from, bench.at("Remove"));
    let said = bench.editor.message.clone().unwrap_or_default();
    assert!(said.contains("Nothing on Remove fits"), "{said}");
    assert_eq!(bench.page().page().wires.len(), 1);
    // Off again, let go on nothing, the menu says what it takes.
    bench.drag(bench.at("Wait in Seconds"), pos2(200.0, 500.0));
    assert!(bench.page().page().wires.is_empty());
}

#[test]
fn who_comes_onto_the_node_when_an_entity_is_dropped_on_it() {
    let mut bench = Bench::new(flow(vec![
        node("n1", "clicked", 16.0, 16.0),
        node("n2", "entered", 16.0, 160.0),
        node("n3", "remove", 280.0, 160.0),
    ]));
    let from = bench.at("Entered out who");
    bench.drag(from, bench.at("Remove"));
    assert!(bench.joined("n2.who", "n3.who"));
    let drawn = &bench.page().shown.nodes[2];
    assert!(drawn.ins.iter().any(|s| s.label == "Who" && s.joined));
}

#[test]
fn the_lists_make_rename_and_drag_onto_the_page() {
    let mut bench = Bench::new(flow(vec![node("n1", "begin", 16.0, 400.0)]));
    let make = |bench: &mut Bench, new| {
        answer_list(bench.page_mut(), Asked::New(new), &mut None);
        bench.frame(vec![]);
    };
    // A new variable takes its name straight away.
    make(&mut bench, NewThing::Variable);
    bench.frame(vec![Input::Text("gold".into())]);
    bench.frame(test_window::key(egui::Key::Enter));
    bench.frame(vec![]);
    assert_eq!(bench.page().flow.variables[0].name, "gold");
    // Dragged in, it asks whether to get or set it.
    bench.drag(bench.at("list gold"), pos2(300.0, 200.0));
    bench.frame(vec![]);
    bench.click(bench.at("drop Set"), PointerButton::Primary);
    let made = bench.page().page().nodes.last().expect("made");
    assert_eq!((made.kind.as_str(), made.of.as_str()), ("set", "gold"));
    // Renamed, the node follows.
    let thing = Thing::Variable("gold".into());
    assert!(rename(bench.page_mut(), &thing, "my gold").is_some());
    assert_eq!(rename(bench.page_mut(), &thing, "coins"), None);
    assert_eq!(bench.page().page().nodes[1].of, "coins");
    // Deleted, the node stays and says what's wrong.
    let mut said = None;
    let coins = Thing::Variable("coins".into());
    answer_list(bench.page_mut(), Asked::Delete(coins), &mut said);
    assert!(said.unwrap_or_default().contains("1 node"));
    // A state goes on the page as it's dropped.
    make(&mut bench, NewThing::State);
    bench.frame(test_window::key(egui::Key::Enter));
    bench.frame(vec![]);
    bench.drag(bench.at("list Calm"), pos2(300.0, 550.0));
    assert_eq!(
        bench.page().page().nodes.last().expect("made").kind,
        "state"
    );
}

#[test]
fn copies_keep_the_lines_between_them() {
    let mut flow = flow(vec![
        node("n1", "begin", 16.0, 16.0),
        node("n2", "print", 240.0, 16.0),
        node("n3", "print", 464.0, 16.0),
    ]);
    flow.page.join("n1.next", "n2");
    flow.page.join("n2.next", "n3");
    let mut bench = Bench::new(flow);
    bench.page_mut().picked = vec!["n2".into(), "n3".into()];
    duplicate(bench.page_mut());
    let page = bench.page().page();
    assert_eq!((page.nodes.len(), page.wires.len()), (5, 3));
    assert_eq!(bench.page().picked, ["n4", "n5"]);
    assert!(bench.joined("n4.next", "n5"));
    assert_eq!((page.nodes[3].x, page.nodes[3].y), (272.0, 48.0));
}

#[test]
fn a_note_goes_round_what_s_picked_and_moves_it() {
    let mut bench = Bench::new(flow(vec![
        node("n1", "begin", 64.0, 64.0),
        node("n2", "print", 64.0, 400.0),
    ]));
    bench.page_mut().picked = vec!["n1".into()];
    add_note(bench.page_mut(), pos2(0.0, 0.0));
    let frame = bench.page().page().frames[0].clone();
    assert!(frame.x < 64.0 && frame.y < 64.0 && frame.y + frame.h > 92.0);
    bench.page_mut().dragging.editing = None;
    bench.frame(vec![]);
    let head = NODES.min + vec2(frame.x + 60.0, frame.y + 10.0);
    bench.drag(head, head + vec2(32.0, 32.0));
    let page = bench.page().page();
    assert_eq!((page.nodes[0].x, page.nodes[0].y), (96.0, 96.0));
    assert_eq!(page.nodes[1].y, 400.0, "one outside stays");
}

#[test]
fn an_own_node_opens_and_what_it_takes_shows_on_it() {
    let mut bench = Bench::new(flow(vec![node("n1", "begin", 16.0, 16.0)]));
    let thing = make(bench.page_mut(), NewThing::Own);
    bench.page_mut().go_inside(Some(thing.name()));
    make(bench.page_mut(), NewThing::Takes);
    bench.frame(vec![]);
    assert_eq!(bench.page().title(), "Slime › MyNode");
    let start = &bench.page().shown.nodes[0];
    assert!(start.outs.iter().any(|s| s.label == "value"));
    bench.page_mut().go_inside(None);
    bench.page_mut().page_mut().nodes.push(Node {
        of: "MyNode".into(),
        ..node("n2", "own", 200.0, 16.0)
    });
    bench.frame(vec![]);
    let own = &bench.page().shown.nodes[1];
    assert!(own.ins.iter().any(|s| s.label == "value"));
}

#[test]
fn several_nodes_become_one_from_their_menu() {
    let mut flow = flow(vec![
        node("n1", "begin", 16.0, 16.0),
        node("n2", "print", 240.0, 16.0),
        node("n3", "wait", 240.0, 160.0),
    ]);
    flow.page.join("n1.next", "n2");
    flow.page.join("n2.next", "n3");
    let mut bench = Bench::new(flow);
    bench.page_mut().picked = vec!["n2".into(), "n3".into()];
    bench.frame(vec![]);
    bench.click(bench.at("Wait") - vec2(0.0, 12.0), PointerButton::Secondary);
    bench.frame(vec![]);
    bench.click(
        bench.at("node menu Make into one node"),
        PointerButton::Primary,
    );
    let page = bench.page();
    assert_eq!(page.flow.own.len(), 1);
    assert_eq!(page.page().nodes.len(), 2);
    assert!(page.renaming.is_some(), "its name is asked for");
    // With a start among them, it says why not.
    bench.page_mut().renaming = None;
    bench.page_mut().picked = vec!["n1".into(), page_last(&bench)];
    let known = Known::default();
    let why = into_one(bench.page_mut(), &known).unwrap_or_default();
    assert!(why.contains("starts a line"), "{why}");
}

fn page_last(bench: &Bench) -> String {
    let nodes = &bench.page().page().nodes;
    nodes.last().map(|n| n.id.clone()).unwrap_or_default()
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_a_page_of_a_thousand_nodes() {
    let mut nodes = vec![node("n0", "begin", 0.0, 0.0)];
    for n in 1..1_000 {
        let (x, y) = ((n % 40) as f32 * 240.0, (n / 40) as f32 * 128.0);
        nodes.push(node(&format!("n{n}"), "playSound", x, y));
    }
    let mut flow = flow(nodes);
    for n in 0..999 {
        flow.page
            .join(&format!("n{n}.next"), &format!("n{}", n + 1));
    }
    let mut bench = Bench::new(flow);
    for zoom in [1.0, 0.2] {
        bench.page_mut().view.zoom = zoom;
        let start = std::time::Instant::now();
        for _ in 0..30 {
            bench.frame(vec![]);
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0 / 30.0;
        println!("scale | 1,000 nodes at {zoom}: {ms:.1} ms a frame");
    }
    let start = std::time::Instant::now();
    bench.page_mut().page_mut().nodes[5].x += 16.0;
    bench.frame(vec![]);
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    println!("scale | a change to it: {ms:.1} ms");
}
