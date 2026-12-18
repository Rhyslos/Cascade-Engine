use super::*;
use crate::ui::test_window::{self, Window};
use eframe::egui::Event;

fn node(at: Pos2, outs: &[(&str, Option<usize>)]) -> Node {
    Node {
        at,
        kind: "Line".into(),
        name: "hello".into(),
        tint: colour::ACCENT,
        lines: vec!["Mira: Hello!".into()],
        input: true,
        outs: outs
            .iter()
            .map(|(label, to)| Out {
                label: label.to_string(),
                to: *to,
            })
            .collect(),
        start: false,
        trouble: false,
    }
}

/// A branch at the top left with two ways out, labelled by what leads
/// each way, and two lines to the right.
fn nodes() -> Vec<Node> {
    vec![
        node(
            pos2(0.0, 0.0),
            &[("hearts > 5", Some(1)), ("hearts ≤ 5", None)],
        ),
        node(pos2(300.0, 0.0), &[("", None)]),
        node(pos2(300.0, 200.0), &[("", None)]),
    ]
}

#[test]
fn each_way_out_has_its_own_dot_on_the_right_edge() {
    let n = &nodes()[0];
    let a = n.out_dot(0);
    let b = n.out_dot(1);
    assert_eq!(a.x, NODE_W);
    assert_eq!(b.x, NODE_W);
    assert_eq!(b.y - a.y, PORT_H);
    // Below the head and the body, inside the box.
    assert!(a.y > HEAD_H && b.y < n.rect().bottom());
    assert_eq!(n.input_dot(), pos2(0.0, HEAD_H / 2.0));
    let all = nodes();
    assert_eq!(out_at(&all, b + vec2(2.0, 1.0), 5.0), Some((0, 1)));
    assert_eq!(out_at(&all, pos2(-50.0, -50.0), 5.0), None);
    assert_eq!(node_at(&all, pos2(310.0, 210.0)), Some(2));
    assert_eq!(node_at(&all, pos2(260.0, 150.0)), None);
}

#[test]
fn the_view_turns_points_both_ways_and_fits_every_node() {
    let area = Rect::from_min_size(pos2(10.0, 20.0), vec2(600.0, 400.0));
    let mut view = GraphView {
        offset: vec2(100.0, 50.0),
        zoom: 2.0,
    };
    let at = pos2(140.0, 90.0);
    let screen = view.on_screen(area, at);
    assert_eq!(screen, pos2(10.0 + 80.0, 20.0 + 80.0));
    assert!((view.in_graph(area, screen) - at).length() < 1e-4);
    let boxes: Vec<Rect> = nodes().iter().map(Node::rect).collect();
    view.fit(area, &boxes);
    for b in &boxes {
        let shown = Rect::from_min_max(view.on_screen(area, b.min), view.on_screen(area, b.max));
        assert!(area.contains_rect(shown), "{b:?} isn't in view");
    }
    assert!(view.zoom <= 1.0);
    view.fit(area, &[]);
    assert_eq!(view, GraphView::default());
}

fn draw(
    window: &mut Window,
    nodes: &[Node],
    view: &mut GraphView,
    dragging: &mut Dragging,
    events: Vec<Event>,
) -> Done {
    let mut done = Done::default();
    window.frame(events, |ui| {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0));
        done = graph(ui, area, nodes, None, view, dragging);
    });
    done
}

fn moved(at: Pos2) -> Vec<Event> {
    vec![Event::PointerMoved(at)]
}

#[test]
fn a_click_picks_a_drag_from_a_dot_joins_and_right_click_adds() {
    let mut window = Window::new();
    let all = nodes();
    let mut view = GraphView {
        offset: vec2(0.0, 0.0),
        zoom: 1.0,
    };
    let mut dragging = Dragging::default();
    draw(&mut window, &all, &mut view, &mut dragging, vec![]);
    // A click on the third node picks it.
    let on = pos2(320.0, 215.0);
    draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::press(on),
    );
    let done = draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::release(on),
    );
    assert_eq!(done.picked, Some(Some(2)));
    // A drag from the branch's second dot to the third node joins them.
    let dot = all[0].out_dot(1);
    draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::press(dot),
    );
    for step in 1..=6 {
        let at = dot + (on - dot) * (step as f32 / 6.0);
        draw(&mut window, &all, &mut view, &mut dragging, moved(at));
    }
    let done = draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::release(on),
    );
    assert_eq!(done.joined, Some((0, 1, 2)));
    // A drag off the joined first dot unjoins it.
    let dot = all[0].out_dot(0);
    draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::press(dot),
    );
    let mut unjoined = None;
    for step in 1..=4 {
        let done = draw(
            &mut window,
            &all,
            &mut view,
            &mut dragging,
            moved(dot + vec2(0.0, 30.0 * step as f32)),
        );
        unjoined = unjoined.or(done.unjoined);
    }
    let done = draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::release(dot + vec2(0.0, 120.0)),
    );
    assert_eq!(unjoined, Some((0, 0)));
    assert_eq!(done.joined, None);
    // A right-click on nothing asks for a node there.
    let empty = pos2(100.0, 350.0);
    let right = vec![
        Event::PointerMoved(empty),
        Event::PointerButton {
            pos: empty,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    draw(&mut window, &all, &mut view, &mut dragging, right);
    let done = draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        vec![Event::PointerButton {
            pos: empty,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(done.add_at, Some(empty));
}

#[test]
fn a_drag_on_a_node_moves_it_and_letting_go_is_one_step() {
    let mut window = Window::new();
    let all = nodes();
    let mut view = GraphView {
        offset: vec2(0.0, 0.0),
        zoom: 1.0,
    };
    let mut dragging = Dragging::default();
    draw(&mut window, &all, &mut view, &mut dragging, vec![]);
    let on = pos2(320.0, 215.0);
    draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::press(on),
    );
    let mut total = Vec2::ZERO;
    for step in 1..=5 {
        let done = draw(
            &mut window,
            &all,
            &mut view,
            &mut dragging,
            moved(on + vec2(10.0 * step as f32, 0.0)),
        );
        if let Some((n, by)) = done.moved {
            assert_eq!(n, 2);
            total += by;
        }
    }
    let done = draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::release(on + vec2(50.0, 0.0)),
    );
    assert!(done.let_go);
    assert!((total.x - 50.0).abs() < 11.0, "{total:?}");
}

#[test]
fn words_wrap_onto_lines_and_a_node_grows_to_hold_them() {
    assert_eq!(
        wrap("Oh! A new face in the village.", 12),
        ["Oh! A new", "face in the", "village."]
    );
    assert_eq!(wrap("abcdefghijklmnop", 6), ["abcdef", "ghijkl", "mnop"]);
    assert_eq!(wrap("", 10), [""]);
    let long = wrap(&"word ".repeat(200), 10);
    assert_eq!(long.len(), MOST_LINES);
    assert!(long.last().unwrap().ends_with('…'));
    // A way out whose label takes three lines pushes the next one down,
    // and the node grows by as much.
    let short = node(pos2(0.0, 0.0), &[("one", None), ("two", None)]);
    let tall = node(pos2(0.0, 0.0), &[("one\nmore\nmore", None), ("two", None)]);
    assert_eq!(tall.out_dot(1).y - short.out_dot(1).y, 2.0 * LINE_H);
    assert_eq!(tall.rect().height() - short.rect().height(), 2.0 * LINE_H);
    assert_eq!(tall.out_dot(0), short.out_dot(0));
}

fn draw_searching(
    window: &mut Window,
    nodes: &[Node],
    view: &mut GraphView,
    dragging: &mut Dragging,
    offers: &[Offer],
    events: Vec<Event>,
) -> (Done, Option<(Loose, Pos2, usize)>) {
    let mut done = Done::default();
    let mut taken = None;
    window.frame(events, |ui| {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0));
        done = graph(ui, area, nodes, None, view, dragging);
        taken = drop_search(ui, area, view, dragging, offers);
    });
    (done, taken)
}

#[test]
fn a_wire_let_go_on_nothing_searches_for_what_to_join_there() {
    let mut window = Window::new();
    let all = nodes();
    let mut view = GraphView {
        offset: vec2(0.0, 0.0),
        zoom: 1.0,
    };
    let mut dragging = Dragging::default();
    let offers = vec![
        Offer {
            label: "New line".into(),
            detail: "Line".into(),
        },
        Offer {
            label: "New choice".into(),
            detail: "Choice".into(),
        },
        Offer {
            label: "menu".into(),
            detail: "Choice".into(),
        },
    ];
    let mut step = |events: Vec<Event>, dragging: &mut Dragging| {
        draw_searching(&mut window, &all, &mut view, dragging, &offers, events)
    };
    step(vec![], &mut dragging);
    // From the branch's free second dot out to nothing.
    let dot = all[0].out_dot(1);
    let empty = pos2(150.0, 300.0);
    step(test_window::press(dot), &mut dragging);
    for n in 1..=5 {
        step(moved(dot + (empty - dot) * (n as f32 / 5.0)), &mut dragging);
    }
    let (done, _) = step(test_window::release(empty), &mut dragging);
    assert_eq!(done.joined, None);
    let open = dragging.searching.clone().expect("a search opened");
    assert_eq!((open.loose, open.at), (Loose::Out(0, 1), empty));
    // Its box takes the keyboard; typing finds "New choice", Enter takes it.
    step(vec![], &mut dragging);
    step(vec![Event::Text("cho".into())], &mut dragging);
    let (_, taken) = step(test_window::key(egui::Key::Enter), &mut dragging);
    assert_eq!(taken, Some((Loose::Out(0, 1), empty, 1)));
    assert!(dragging.searching.is_none());
    // Escape lets a wire go with nothing made.
    dragging.searching = Some(Searching::new(Loose::In(2), empty));
    step(vec![], &mut dragging);
    let (_, taken) = step(test_window::key(egui::Key::Escape), &mut dragging);
    assert_eq!(taken, None);
    assert!(dragging.searching.is_none());
}

#[test]
fn a_wire_dragged_back_from_an_input_onto_a_node_joins_its_free_way_out() {
    let mut window = Window::new();
    let all = nodes();
    let mut view = GraphView {
        offset: vec2(0.0, 0.0),
        zoom: 1.0,
    };
    let mut dragging = Dragging::default();
    draw(&mut window, &all, &mut view, &mut dragging, vec![]);
    let dot = all[2].input_dot();
    let onto = pos2(60.0, 15.0);
    draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::press(dot),
    );
    for n in 1..=5 {
        draw(
            &mut window,
            &all,
            &mut view,
            &mut dragging,
            moved(dot + (onto - dot) * (n as f32 / 5.0)),
        );
    }
    let done = draw(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::release(onto),
    );
    // The branch's first way out is joined already: its second, free, is.
    assert_eq!(done.joined, Some((0, 1, 2)));
}

fn draw_with(
    window: &mut Window,
    nodes: &[Node],
    view: &mut GraphView,
    dragging: &mut Dragging,
    events: Vec<Event>,
) -> Done {
    let mut done = Done::default();
    window.frame(events, |ui| {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0));
        done = graph_with(ui, area, nodes, None, &[], view, dragging).0;
    });
    done
}

#[test]
fn a_box_dragged_on_the_background_picks_what_it_touches() {
    let mut window = Window::new();
    let all = nodes();
    let mut view = GraphView {
        offset: vec2(0.0, 0.0),
        zoom: 1.0,
    };
    let mut dragging = Dragging::default();
    draw_with(&mut window, &all, &mut view, &mut dragging, vec![]);
    let from = pos2(560.0, 390.0);
    let to = pos2(290.0, 10.0);
    draw_with(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::press(from),
    );
    for step in 1..=4 {
        let at = from + (to - from) * (step as f32 / 4.0);
        draw_with(&mut window, &all, &mut view, &mut dragging, moved(at));
    }
    assert!(dragging.boxing.is_some(), "a box while it's held");
    let done = draw_with(
        &mut window,
        &all,
        &mut view,
        &mut dragging,
        test_window::release(to),
    );
    assert_eq!(done.boxed, Some(vec![1, 2]));
    assert_eq!(dragging.boxing, None);
}

#[test]
fn a_node_right_clicked_opens_its_menu_and_double_clicked_is_edited() {
    let mut window = Window::new();
    let all = nodes();
    let mut view = GraphView {
        offset: vec2(0.0, 0.0),
        zoom: 1.0,
    };
    let mut dragging = Dragging::default();
    draw_with(&mut window, &all, &mut view, &mut dragging, vec![]);
    let on = pos2(320.0, 215.0);
    let right = |pressed| {
        vec![Event::PointerButton {
            pos: on,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }]
    };
    draw_with(&mut window, &all, &mut view, &mut dragging, right(true));
    let done = draw_with(&mut window, &all, &mut view, &mut dragging, right(false));
    assert_eq!(done.menu, Some(2));
    assert_eq!(done.picked, Some(Some(2)));
    assert_eq!(done.add_at, None, "a node's right-click adds nothing");
    let mut edited = None;
    for events in [
        test_window::press(on),
        test_window::release(on),
        test_window::press(on),
        test_window::release(on),
    ] {
        let done = draw_with(&mut window, &all, &mut view, &mut dragging, events);
        edited = edited.or(done.edit);
    }
    assert_eq!(edited, Some(2));
}

#[test]
fn the_drop_search_opens_over_the_point_where_there_s_no_room_under_it() {
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0));
    let size = vec2(200.0, 250.0);
    // Room under: it opens there.
    assert_eq!(
        search_corner(area, pos2(100.0, 50.0), size),
        pos2(100.0, 50.0)
    );
    // Near the foot: over the point, wholly inside.
    let corner = search_corner(area, pos2(100.0, 380.0), size);
    assert_eq!(corner, pos2(100.0, 130.0));
    // Near the right edge: pulled in.
    assert_eq!(search_corner(area, pos2(550.0, 50.0), size).x, 400.0);
}
