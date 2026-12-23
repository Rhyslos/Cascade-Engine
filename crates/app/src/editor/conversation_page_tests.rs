use super::*;

/// A way out of a node, for a line let go.
fn out(n: usize, o: usize) -> Option<graph::End> {
    Some(graph::End::out(n, o))
}

/// A node's arrow in, for a line dragged back.
fn into(n: usize) -> Option<graph::End> {
    Some(graph::End::into(n, 0))
}

fn sample() -> Conversation {
    talk::read(
        r#"format = 1
start = "check"

[[node]]
id = "check"
kind = "branch"
otherwise = "hello"
[[node.route]]
condition = "hearts > 5"
to = "fond"

[[node]]
id = "hello"
kind = "line"
speaker = "Mira"
text = "Oh! A new face."
next = "menu"

[[node]]
id = "fond"
kind = "line"
speaker = "Mira"
text = "There you are!"

[[node]]
id = "menu"
kind = "choice"
[[node.option]]
text = "Tell me about the roses."
to = "fond"
[[node.option]]
text = "I brought your seeds."
condition = "Quest.hasSeeds"
locked = true
to = "gone"

[[node]]
id = "lost"
kind = "end"
"#,
    )
    .unwrap()
}

fn speakers() -> Vec<String> {
    vec!["Mira".to_string()]
}

#[test]
fn each_way_out_is_a_labelled_dot_joined_to_where_it_leads() {
    let nodes = graph_nodes(&sample(), &speakers());
    assert_eq!(nodes.len(), 5);
    let check = &nodes[0];
    assert_eq!(check.quiet, "starts here");
    let labels: Vec<&str> = check.outs.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(labels, ["hearts > 5", "Otherwise"]);
    let leads = |from: usize, way: usize| {
        let end = graph::End::out(from, way);
        let wires = graph_wires(&sample());
        wires.iter().find(|w| w.from == end).map(|w| w.to.node)
    };
    assert_eq!((leads(0, 0), leads(0, 1)), (Some(2), Some(1)));
    let menu = &nodes[3];
    assert_eq!(
        menu.outs[1].label,
        "2. I brought your seeds.\n(locked unless\nQuest.hasSeeds)"
    );
    // A way to a node that isn't there leads nowhere, and is trouble.
    assert_eq!(leads(3, 1), None);
    assert!(!menu.outs[1].joined && menu.trouble.is_some());
    assert_eq!(nodes[1].lines, ["Mira:", "Oh! A new face."]);
}

#[test]
fn problems_name_the_node_and_say_what_s_wrong() {
    let found = problems(&sample(), &speakers());
    let words: Vec<&str> = found.iter().map(|(_, w)| w.as_str()).collect();
    assert!(
        words.contains(&"menu leads to gone, a node that isn't there."),
        "{words:?}"
    );
    assert!(
        words.contains(&"Nothing leads to lost, so it's never reached."),
        "{words:?}"
    );
    assert_eq!(found.len(), 2, "{words:?}");
    // A speaker the project doesn't have.
    let found = problems(&sample(), &[]);
    assert!(
        found
            .iter()
            .any(|(at, w)| *at == Some(1) && w.contains("isn't one of the speakers"))
    );
}

#[test]
fn joining_unjoining_and_taking_away_change_the_links() {
    let mut c = sample();
    let done = graph::Done {
        joined: Some((graph::End::out(3, 1), graph::End::into(4, 0))),
        ..Default::default()
    };
    assert!(apply(&mut c, &done, &[]));
    assert!(matches!(&c.nodes[3].kind, Kind::Choice { options } if options[1].to == "lost"));
    let wires = graph_wires(&c);
    let otherwise = wires.iter().position(|w| w.from == graph::End::out(0, 1));
    let done = graph::Done {
        unjoined: otherwise,
        ..Default::default()
    };
    apply(&mut c, &done, &wires);
    assert!(matches!(&c.nodes[0].kind, Kind::Branch { otherwise, .. } if otherwise.is_empty()));
    // Taking away fond clears every way to it.
    remove_node(&mut c, 2);
    assert_eq!(c.nodes.len(), 4);
    assert!(matches!(&c.nodes[0].kind, Kind::Branch { routes, .. } if routes[0].to.is_empty()));
    // Nothing done changes nothing.
    assert!(!apply(&mut c, &graph::Done::default(), &[]));
}

#[test]
fn renaming_a_node_follows_every_link_and_the_start() {
    let mut c = sample();
    assert_eq!(
        id_trouble(&c, 0, "hello").as_deref(),
        Some("There's a node called hello already.")
    );
    assert!(id_trouble(&c, 0, "2fast").is_some());
    assert_eq!(id_trouble(&c, 0, "check"), None);
    rename_node(&mut c, 0, "first");
    assert_eq!(c.start, "first");
    rename_node(&mut c, 2, "glad");
    assert!(matches!(&c.nodes[0].kind, Kind::Branch { routes, .. } if routes[0].to == "glad"));
    assert!(matches!(&c.nodes[3].kind, Kind::Choice { options } if options[0].to == "glad"));
}

#[test]
fn new_nodes_get_free_ids_and_the_first_is_the_start() {
    let mut c = Conversation {
        start: String::new(),
        holds_game: true,
        nodes: Vec::new(),
    };
    let a = add_node(&mut c, NodeKind::Choice, pos2(3.4, 5.6));
    let b = add_node(&mut c, NodeKind::Choice, pos2(0.0, 0.0));
    assert_eq!(c.nodes[a].id, "choice");
    assert_ne!(c.nodes[b].id, "choice");
    assert_eq!(c.start, "choice");
    assert_eq!((c.nodes[a].x, c.nodes[a].y), (3.0, 6.0));
    // What the page makes reads back.
    assert_eq!(talk::read(&talk::write(&c)).unwrap(), c);
    assert_eq!(talk::read(&talk::write(&starter())).unwrap(), starter());
}

#[test]
fn arrange_lays_columns_by_distance_from_the_start() {
    let mut c = sample();
    arrange(&mut c, &speakers());
    let x = |id: &str| c.nodes[place(&c, id).unwrap()].x;
    let y = |id: &str| c.nodes[place(&c, id).unwrap()].y;
    assert_eq!(x("check"), 0.0);
    assert!(x("hello") > 0.0);
    assert_eq!(x("hello"), x("fond"));
    assert!(x("menu") > x("hello"));
    // Never reached: a column after the rest.
    assert!(x("lost") > x("menu"));
    // Nodes in a column don't overlap.
    let shown = graph_nodes(&c, &speakers());
    let (h, f) = (place(&c, "hello").unwrap(), place(&c, "fond").unwrap());
    assert!(
        (y("hello") - y("fond")).abs() >= graph::height(&shown[h]).min(graph::height(&shown[f])),
        "{} {}",
        y("hello"),
        y("fond")
    );
}

#[test]
fn a_dropped_wire_is_offered_what_fits_its_end() {
    let c = sample();
    let labels = |loose| {
        offers(&c, loose)
            .into_iter()
            .map(|(_, o)| o.label)
            .collect::<Vec<_>>()
    };
    // From a way out: every kind, then every other node.
    assert_eq!(
        labels(out(1, 0)),
        [
            "New line",
            "New choice",
            "New branch",
            "New end",
            "check",
            "fond",
            "menu",
            "lost"
        ]
    );
    // Back into a node: no End (it has no way out), and only nodes with a
    // way out leading nowhere yet (fond's, and lost has none).
    assert_eq!(
        labels(into(1)),
        ["New line", "New choice", "New branch", "fond"]
    );
}

/// Whether node `n` is just left of `at`.
fn shown_left_of(c: &Conversation, n: usize, at: Pos2) -> bool {
    let node = &c.nodes[n];
    node.x < at.x && at.x - node.x < 260.0 && (at.y - node.y).abs() < 40.0
}

#[test]
fn a_pick_from_the_search_makes_and_joins_the_node() {
    let mut c = sample();
    let at = pos2(500.0, 300.0);
    // A new choice from hello's way out, its input where the wire was let go.
    let made = join_offered(&mut c, out(1, 0), at, Offered::New(NodeKind::Choice)).unwrap();
    assert!(matches!(&c.nodes[1].kind, Kind::Line { next, .. } if *next == c.nodes[made].id));
    let shown = graph_nodes(&c, &speakers());
    assert!((shown[made].at + vec2(0.0, graph::HEAD_H / 2.0)).distance(at) < 1.0);
    // A new line leading back into menu, its way out where it was let go.
    let made = join_offered(&mut c, into(3), at, Offered::New(NodeKind::Line)).unwrap();
    assert!(matches!(&c.nodes[made].kind, Kind::Line { next, .. } if next == "menu"));
    assert!(shown_left_of(&c, made, at));
    // An existing node: fond leads to lost.
    join_offered(&mut c, into(4), at, Offered::Existing(2));
    assert!(matches!(&c.nodes[2].kind, Kind::Line { next, .. } if next == "lost"));
}

#[test]
fn a_new_line_off_a_wire_speaks_as_the_line_before_it() {
    let mut c = sample();
    let at = pos2(500.0, 300.0);
    // Off fond, Mira's line: Mira goes on.
    let made = join_offered(&mut c, out(2, 0), at, Offered::New(NodeKind::Line)).unwrap();
    assert!(matches!(&c.nodes[made].kind, Kind::Line { speaker, .. } if speaker == "Mira"));
    // Off the choice menu, which Mira's hello leads into: Mira answers.
    assert_eq!(speaker_before(&c, 3).as_deref(), Some("Mira"));
    // Off the branch, with no line before it: narration.
    assert_eq!(speaker_before(&c, 0), None);
}

#[test]
fn a_node_shows_all_its_words_and_effects() {
    let mut c = sample();
    if let Kind::Line { text, .. } = &mut c.nodes[1].kind {
        *text = "A long line of words that will not fit on a single line of the box.".into();
    }
    c.nodes[1].effects = vec!["Village.metMira: true;".into()];
    let shown = graph_nodes(&c, &speakers());
    let all = shown[1].lines.join(" ");
    assert!(
        all.contains("A long line of words that will not fit on a single line of the box."),
        "{all}"
    );
    assert!(all.contains("Does: Village.metMira: true;"), "{all}");
    assert!(shown[1].lines.len() >= 4);
    // A choice's condition is on its way out's label.
    let label = shown[3].outs[1].label.replace('\n', " ");
    assert!(label.contains("locked unless Quest.hasSeeds"), "{label}");
}

mod card_tests {
    use super::*;
    use crate::ui::test_window::{self, Window};

    fn draw(window: &mut Window, page: &mut OpenConversation, at: usize, events: Vec<egui::Event>) {
        window.frame(events, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                node_card(ui, page, at, &speakers());
            });
        });
    }

    #[test]
    fn every_kind_of_node_draws_its_card() {
        let mut window = Window::new();
        let mut page = OpenConversation::new("Gardener.cconv", "Gardener", sample());
        for at in 0..page.conversation.nodes.len() {
            draw(&mut window, &mut page, at, vec![]);
        }
        assert_eq!(page.conversation, sample(), "drawing changes nothing");
    }

    #[test]
    fn a_click_on_add_option_adds_one() {
        let mut window = Window::high(1000.0);
        let mut page = OpenConversation::new("Gardener.cconv", "Gardener", sample());
        let count = |page: &OpenConversation| match &page.conversation.nodes[3].kind {
            Kind::Choice { options } => options.len(),
            _ => 0,
        };
        draw(&mut window, &mut page, 3, vec![]);
        let mut found = false;
        for y in (200..990).step_by(4) {
            let at = pos2(40.0, y as f32);
            draw(&mut window, &mut page, 3, test_window::press(at));
            draw(&mut window, &mut page, 3, test_window::release(at));
            if count(&page) == 3 {
                found = true;
                break;
            }
            assert_eq!(count(&page), 2, "a click at {y} changed the options");
            // Whatever else a click did (an effect added), undone.
            page.conversation = sample();
        }
        assert!(found, "no click reached + Option");
    }
}

#[test]
fn a_speaker_s_copy_takes_the_next_free_name() {
    let speakers = vec![
        Speaker {
            name: "Mira".to_string(),
            portrait: String::new(),
        },
        Speaker {
            name: "Mira2".to_string(),
            portrait: String::new(),
        },
    ];
    assert_eq!(free_speaker_name(&speakers, "Mira"), "Mira3");
    assert_eq!(free_speaker_name(&speakers, "Tom"), "Tom2");
}

#[test]
fn a_list_row_renamed_in_place_gives_its_new_name_once_kept() {
    use crate::ui::test_window::{Window, key};
    let renaming = std::cell::RefCell::new(Some((Renaming::Speaker(0), "Mira".to_string(), true)));
    let kept = std::cell::RefCell::new(None);
    let mut window = Window::high(200.0);
    let mut draw = |ui: &mut Ui| {
        let row = Rect::from_min_size(ui.max_rect().min, vec2(200.0, 24.0));
        if let Some(name) = rename_row(ui, row, "Mira", &mut renaming.borrow_mut()) {
            *kept.borrow_mut() = Some(name);
        }
    };
    window.frame(vec![], &mut draw);
    window.frame(vec![egui::Event::Text("Tess".to_string())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(kept.borrow().as_deref(), Some("Tess"));
    assert!(renaming.borrow().is_none());
}

#[test]
fn a_node_s_copy_gets_a_free_id_beside_it() {
    let mut conversation = sample();
    let count = conversation.nodes.len();
    let copy = duplicate_node(&mut conversation, 0).unwrap();
    assert_eq!(copy, count);
    let (first, made) = (&conversation.nodes[0], &conversation.nodes[copy]);
    assert_ne!(made.id, first.id);
    assert_eq!((made.x, made.y), (first.x + 24.0, first.y + 24.0));
    assert!(duplicate_node(&mut conversation, 99).is_none());
}

#[test]
fn nodes_added_in_one_place_never_stack() {
    let mut conversation = Conversation::default();
    let at = Pos2::new(100.0, 50.0);
    let spot = free_spot(&conversation, at);
    let first = add_node(&mut conversation, NodeKind::Line, spot);
    let spot = free_spot(&conversation, at);
    let second = add_node(&mut conversation, NodeKind::Line, spot);
    let spot = free_spot(&conversation, at);
    let third = add_node(&mut conversation, NodeKind::Line, spot);
    let place = |n: usize| (conversation.nodes[n].x, conversation.nodes[n].y);
    assert_eq!(place(first), (100.0, 50.0));
    assert_ne!(place(second), place(first));
    // Clear of each other: never overlapping, as a node is drawn.
    let apart = |a: usize, b: usize| {
        let (pa, pb) = (place(a), place(b));
        (pa.0 - pb.0).abs() >= graph::NODE_W
            || (pa.1 - pb.1).abs() >= graph::HEAD_H + 2.0 * graph::LINE_H
    };
    assert!(apart(first, second) && apart(second, third) && apart(first, third));
    assert_ne!(place(third), place(second));
    assert_ne!(place(third), place(first));
}
