use super::super::graph_menu::{self, Offer, Searching};
use super::*;
use crate::ui::test_window::{self, Window};
use eframe::egui::{Event, Modifiers, PointerButton};

const RED: Color32 = Color32::RED;

fn ring(label: &str, held: Option<Held>) -> Slot {
    Slot {
        look: Look::Ring(RED),
        held,
        ..Slot::way(label, false)
    }
}

/// A branch with two ways out at the top left, and two nodes to the right,
/// the second with a value in and a box.
fn nodes() -> Vec<Node> {
    let at = |x, y, name: &str| Node::new(pos2(x, y), name, RED);
    vec![
        Node {
            ins: vec![Slot::arrow(false)],
            outs: vec![Slot::way("first", true), Slot::way("second", false)],
            ..at(0.0, 0.0, "Fork")
        },
        Node {
            ins: vec![Slot::arrow(true)],
            outs: vec![Slot::arrow(false)],
            ..at(304.0, 0.0, "Next")
        },
        Node {
            ins: vec![
                Slot::arrow(false),
                ring("Much", Some(Held::Number(2.0))),
                ring("Which", Some(Held::Choice("One".into(), "Choose"))),
                ring("Loud", Some(Held::Tick(false))),
            ],
            outs: vec![Slot::arrow(false), ring("gives", None)],
            ..at(304.0, 160.0, "Last")
        },
    ]
}

fn wires() -> Vec<Wire> {
    vec![Wire {
        from: End::out(0, 0),
        to: End::into(1, 0),
        bends: Vec::new(),
        flow: Flow::Still,
    }]
}

/// A graph in a window, and what's kept of it between frames.
struct Bench {
    window: Window,
    nodes: Vec<Node>,
    wires: Vec<Wire>,
    frames: Vec<Frame>,
    picked: Option<usize>,
    also: Vec<usize>,
    view: GraphView,
    dragging: Dragging,
    offers: Vec<Offer>,
    taken: Option<(Option<End>, Pos2, usize)>,
}

impl Bench {
    fn new() -> Self {
        let mut bench = Self {
            window: Window::new(),
            nodes: nodes(),
            wires: wires(),
            frames: Vec::new(),
            picked: None,
            also: Vec::new(),
            view: GraphView {
                offset: Vec2::ZERO,
                zoom: 1.0,
            },
            dragging: Dragging::default(),
            offers: Vec::new(),
            taken: None,
        };
        bench.frame(vec![]);
        bench
    }

    fn frame(&mut self, events: Vec<Event>) -> Done {
        let mut done = Done::default();
        let mut taken = None;
        let given = Graph {
            nodes: &self.nodes,
            wires: &self.wires,
            frames: &self.frames,
            picked: self.picked,
            also: &self.also,
            frame: None,
            fits: &|from, to| from.slot == 1 && to.slot == 1,
            choices: &|_| {
                ["One", "Two", "Three"]
                    .map(|label| Choice {
                        label: label.into(),
                        ..Choice::default()
                    })
                    .to_vec()
            },
        };
        let (view, dragging, offers) = (&mut self.view, &mut self.dragging, &self.offers);
        self.window.frame(events, |ui| {
            let area = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
            done = graph(ui, area, &given, view, dragging).0;
            taken = graph_menu::menu(ui, area, view, dragging, "Fits", offers);
        });
        self.taken = taken;
        done
    }

    fn at(&self, name: &str) -> Pos2 {
        let spot = self.window.find(name);
        assert!(spot.is_positive(), "{name} is drawn");
        spot.center()
    }

    /// A click, giving everything done over its frames.
    fn click(&mut self, at: Pos2, button: PointerButton) -> Vec<Done> {
        let press = |pressed| Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        vec![
            self.frame(vec![Event::PointerMoved(at), press(true)]),
            self.frame(vec![press(false)]),
        ]
    }

    /// A drag, giving everything done over its frames.
    fn drag(&mut self, from: Pos2, to: Pos2) -> Vec<Done> {
        let mut done = vec![self.frame(test_window::press(from))];
        for step in 1..=6 {
            let at = from + (to - from) * (step as f32 / 6.0);
            done.push(self.frame(vec![Event::PointerMoved(at)]));
        }
        done.push(self.frame(test_window::release(to)));
        done
    }
}

#[test]
fn a_node_grows_with_what_it_holds_and_its_slots_are_on_its_edges() {
    let bench = Bench::new();
    let mut all = nodes();
    let ctx = bench.window.ctx().clone();
    let laid = lay(&ctx, &all[2]);
    assert_eq!(laid.rect.width() % GRID, 0.0, "its width is on the grid");
    assert_eq!(laid.rect.height(), height(&all[2]));
    assert!(laid.ins.iter().all(|p| p.x == laid.rect.left()));
    assert!(laid.outs.iter().all(|p| p.x == laid.rect.right()));
    assert_eq!(laid.ins[2].y - laid.ins[1].y, ROW_H);
    let held = laid.boxes[1].expect("its box");
    assert!(laid.rect.contains_rect(held));
    // Joined, its box goes and its label stays.
    all[2].ins[1].joined = true;
    assert_eq!(lay(&ctx, &all[2]).boxes[1], None);
    // A label on three lines pushes the next one down by two.
    let before = lay(&ctx, &all[0]);
    all[0].outs[0].label = "one\nmore\nmore".into();
    let after = lay(&ctx, &all[0]);
    assert_eq!(after.outs[1].y - before.outs[1].y, 2.0 * LINE_H);
    assert_eq!(after.rect.height() - before.rect.height(), 2.0 * LINE_H);
    // One with nothing under its head is only its head.
    assert_eq!(height(&all[1]), HEAD_H);
}

#[test]
fn the_view_turns_points_both_ways_and_fits_everything() {
    let area = Rect::from_min_size(pos2(10.0, 20.0), vec2(600.0, 400.0));
    let mut view = GraphView {
        offset: vec2(100.0, 50.0),
        zoom: 2.0,
    };
    let at = pos2(140.0, 90.0);
    let screen = view.on_screen(area, at);
    assert_eq!(screen, pos2(90.0, 100.0));
    assert!((view.in_graph(area, screen) - at).length() < 1e-4);
    // Zooming keeps what's under the pointer there.
    view.zoom_at(area, screen, 0.5);
    assert!((view.on_screen(area, at) - screen).length() < 1e-3);
    let boxes = [
        Rect::from_min_size(pos2(-900.0, 0.0), vec2(100.0, 60.0)),
        Rect::from_min_size(pos2(800.0, 700.0), vec2(100.0, 60.0)),
    ];
    view.fit(area, &boxes);
    assert!(
        boxes
            .iter()
            .all(|b| area.contains_rect(view.rect_on_screen(area, *b)))
    );
    view.fit(area, &[]);
    assert_eq!(view, GraphView::default());
}

#[test]
fn words_wrap_onto_lines() {
    assert_eq!(
        wrap("Oh! A new face in the village.", 12),
        ["Oh! A new", "face in the", "village."]
    );
    assert_eq!(wrap("abcdefghijklmnop", 6), ["abcdef", "ghijkl", "mnop"]);
    assert_eq!(wrap("", 10), [""]);
    let long = wrap(&"word ".repeat(200), 10);
    assert_eq!(long.len(), MOST_LINES);
    assert!(long.last().unwrap().ends_with('…'));
}

#[test]
fn a_click_picks_and_a_drag_moves_on_the_grid() {
    let mut bench = Bench::new();
    let on = bench.at("Last") - vec2(0.0, 45.0);
    let done = bench.click(on, PointerButton::Primary);
    assert_eq!(done[1].picked, Some(Some(2)));
    let done = bench.click(pos2(100.0, 350.0), PointerButton::Primary);
    assert_eq!(done[1].picked, Some(None));
    let done = bench.drag(on, on + vec2(50.0, 0.0));
    let gone: Vec2 = done
        .iter()
        .filter_map(|d| d.moved)
        .fold(Vec2::ZERO, |all, (_, by)| all + by);
    assert_eq!(gone, vec2(48.0, 0.0), "the nearest step of the grid");
}

#[test]
fn a_drag_from_a_slot_joins_what_it_s_let_go_on() {
    let mut bench = Bench::new();
    let from = bench.at("Fork out second");
    // On a slot.
    let to = bench.at("Last in ");
    let done = bench.drag(from, to);
    assert_eq!(
        done.last().unwrap().joined,
        Some((End::out(0, 1), End::into(2, 0)))
    );
    // On the node: the page finds a slot.
    let done = bench.drag(from, bench.at("Last"));
    assert_eq!(done.last().unwrap().onto, Some((End::out(0, 1), 2)));
    // Backwards.
    let done = bench.drag(to, from);
    assert_eq!(
        done.last().unwrap().joined,
        Some((End::out(0, 1), End::into(2, 0)))
    );
    // A joined arrow's line comes off, and goes where it's let go.
    let done = bench.drag(bench.at("Fork out first"), to);
    assert!(done.iter().any(|d| d.unjoined == Some(0)));
    assert_eq!(
        done.last().unwrap().joined,
        Some((End::out(0, 0), End::into(2, 0)))
    );
}

#[test]
fn a_line_let_go_on_nothing_opens_the_menu_of_what_fits() {
    let mut bench = Bench::new();
    let offer = |label: &str, group: &str| Offer {
        label: label.into(),
        group: group.into(),
        ..Offer::default()
    };
    bench.offers = vec![
        offer("Print", ""),
        offer("Wait", "Choose"),
        offer("Wait until", "Choose"),
        offer("Play sound", "Sound"),
    ];
    let empty = pos2(150.0, 200.0);
    let from = bench.at("Fork out second");
    let done = bench.drag(from, empty);
    assert_eq!(done.last().unwrap().joined, None);
    let open = bench.dragging.searching.clone().expect("the menu opened");
    assert_eq!((open.loose, open.at), (Some(End::out(0, 1)), empty));
    // Typing finds across every group; Enter takes the first.
    bench.frame(vec![]);
    bench.frame(vec![Event::Text("unt".into())]);
    bench.frame(test_window::key(egui::Key::Enter));
    assert_eq!(bench.taken, Some((Some(End::out(0, 1)), empty, 2)));
    assert!(bench.dragging.searching.is_none());
    // A group opens on a click, its nodes listed.
    bench.dragging.searching = Some(Searching::new(None, empty));
    // It finds its place once its height is known.
    bench.frame(vec![]);
    bench.frame(vec![]);
    let group = bench.at("menu Choose ›");
    bench.click(group, PointerButton::Primary);
    bench.frame(vec![]);
    bench.frame(vec![]);
    let wait = bench.at("menu Wait");
    bench.click(wait, PointerButton::Primary);
    assert_eq!(bench.taken, Some((None, empty, 1)));
    // Esc closes it with nothing made.
    bench.dragging.searching = Some(Searching::new(None, empty));
    bench.frame(vec![]);
    bench.frame(test_window::key(egui::Key::Escape));
    assert_eq!(bench.taken, None);
    assert!(bench.dragging.searching.is_none());
}

#[test]
fn a_menu_that_got_small_grows_back() {
    let mut bench = Bench::new();
    let offer = |label: String, group: &str| Offer {
        label,
        group: group.to_string(),
        ..Offer::default()
    };
    bench.offers = (0..20).map(|n| offer(format!("Node {n}"), "")).collect();
    bench.offers.push(offer("Only".into(), "Few"));
    let open = |bench: &mut Bench, group: Option<&str>| {
        let mut searching = Searching::new(None, pos2(10.0, 10.0));
        searching.group = group.map(ToString::to_string);
        bench.dragging.searching = Some(searching);
        for _ in 0..3 {
            bench.frame(vec![]);
        }
        bench.window.find("graph menu").height()
    };
    let whole = open(&mut bench, None);
    let few = open(&mut bench, Some("Few"));
    assert!(few < whole / 2.0, "{few} of {whole}");
    assert_eq!(open(&mut bench, None), whole);
}

#[test]
fn a_right_click_opens_the_menu_or_a_node_s() {
    let mut bench = Bench::new();
    // Pressed and let go in one frame, it stays open.
    let empty = pos2(100.0, 250.0);
    let press = |pressed| Event::PointerButton {
        pos: empty,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    bench.frame(vec![Event::PointerMoved(empty), press(true), press(false)]);
    assert!(bench.dragging.searching.is_some());
    bench.dragging.searching = None;
    let on = bench.at("Last") - vec2(0.0, 45.0);
    let done = bench.click(on, PointerButton::Secondary);
    assert_eq!((done[1].menu, done[1].picked), (Some(2), Some(Some(2))));
    assert!(bench.dragging.searching.is_none());
}

#[test]
fn a_box_is_filled_in_where_it_is() {
    let mut bench = Bench::new();
    let end = End::into(2, 1);
    // A number: typed over, kept by Enter, left by Esc.
    let much = bench.at("Last box Much");
    bench.click(much, PointerButton::Primary);
    bench.frame(vec![]);
    bench.frame(vec![Event::Text("7,5".into())]);
    let done = bench.frame(test_window::key(egui::Key::Enter));
    assert_eq!(done.given, Some((end, Given::Number(7.5))));
    bench.click(much, PointerButton::Primary);
    bench.frame(vec![]);
    bench.frame(vec![Event::Text("9".into())]);
    let done = bench.frame(test_window::key(egui::Key::Escape));
    assert_eq!(done.given, None);
    assert!(bench.dragging.editing.is_none());
    // A choice: its list, a click taking one.
    let which = bench.at("Last box Which");
    bench.click(which, PointerButton::Primary);
    bench.frame(vec![]);
    let two = bench.at("choice Two");
    let done = bench.click(two, PointerButton::Primary);
    assert!(
        done.iter()
            .any(|d| d.given == Some((End::into(2, 2), Given::Pick(1))))
    );
    // A tick turns at once.
    bench.frame(vec![]);
    let done = bench.click(bench.at("Last box Loud"), PointerButton::Primary);
    assert_eq!(done[1].given, Some((End::into(2, 3), Given::Tick(true))));
}

#[test]
fn a_box_dragged_on_the_background_picks_what_it_touches() {
    let mut bench = Bench::new();
    let done = bench.drag(pos2(560.0, 390.0), pos2(290.0, 10.0));
    assert_eq!(done.last().unwrap().boxed, Some(vec![1, 2]));
}

#[test]
fn a_line_bends_and_a_note_moves() {
    let mut bench = Bench::new();
    let paths = draw::curve(pos2(0.0, 0.0), pos2(200.0, 100.0), &[pos2(50.0, 200.0)]);
    assert!(paths.iter().any(|p| p.distance(pos2(50.0, 200.0)) < 1e-3));
    let from = bench.at("Fork out first");
    let to = bench.at("Next in ");
    let straight = draw::curve(from, to, &[]);
    let middle = straight[straight.len() / 2];
    let mut bent = None;
    for _ in 0..2 {
        for done in bench.click(middle, PointerButton::Primary) {
            bent = bent.or(done.bend);
        }
    }
    assert!(matches!(bent, Some((0, 0, Bend::Add(_)))), "{bent:?}");
    bench.frames = vec![Frame {
        rect: Rect::from_min_size(pos2(16.0, 192.0), vec2(160.0, 96.0)),
        title: "Note".into(),
    }];
    let head = pos2(60.0, 204.0);
    let done = bench.drag(head, head + vec2(32.0, 16.0));
    let mut gone = Vec2::ZERO;
    for done in &done {
        if let Some((0, FrameAct::Move(by))) = &done.frame {
            gone += *by;
        }
    }
    assert_eq!(gone, vec2(32.0, 16.0));
}

#[test]
fn a_pop_up_opens_where_there_s_room() {
    let area = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
    let size = vec2(200.0, 250.0);
    let corner = |x, y| graph_menu::corner(area, pos2(x, y), size);
    assert_eq!(corner(100.0, 50.0), pos2(100.0, 50.0));
    assert_eq!(corner(100.0, 380.0), pos2(100.0, 130.0));
    assert_eq!(corner(550.0, 50.0).x, 400.0);
}

#[test]
fn stripes_cover_half_a_line_and_always_end() {
    let line = draw::curve(pos2(0.0, 0.0), pos2(300.0, 40.0), &[]);
    let length = |points: &[Pos2]| -> f32 { points.windows(2).map(|p| p[0].distance(p[1])).sum() };
    let whole = length(&line);
    let mut start = 0.0;
    while start < 18.0 {
        let striped: f32 = draw::dashes(&line, 9.0, start)
            .iter()
            .map(|p| length(p))
            .sum();
        assert!((striped - whole / 2.0).abs() < 10.0, "{striped} of {whole}");
        start += 0.037;
    }
    // Awkward ones: nothing to draw, one point, no length, no number.
    assert!(draw::dashes(&[], 9.0, 0.0).is_empty());
    assert!(draw::dashes(&line[..1], 9.0, 0.0).is_empty());
    assert!(draw::dashes(&[line[0], line[0]], 9.0, 0.0).is_empty());
    assert!(draw::dashes(&line, 0.0, 0.0).is_empty());
    assert!(draw::dashes(&line, f32::NAN, 0.0).is_empty());
}

#[test]
fn a_running_line_is_drawn_for_as_long_as_it_runs() {
    let mut bench = Bench::new();
    for n in 0..60 {
        bench.wires[0].flow = Flow::Running(1.0 - n as f32 / 60.0);
        bench.nodes[1].lit = n % 2 == 0;
        bench.frame(vec![]);
    }
    bench.wires[0].flow = Flow::Resting;
    bench.frame(vec![]);
}
