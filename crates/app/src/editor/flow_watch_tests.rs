use super::*;
use game::code::Component;
use game::flow::{Flow, Node, Value, Variable};

fn node(id: &str, kind: &str, values: &[(&str, Value)]) -> Node {
    Node {
        id: id.into(),
        kind: kind.into(),
        values: values
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        ..Node::default()
    }
}

/// An editor on a project whose level has a Slime with the flow `flow`.
fn editor(name: &str, flow: &Flow) -> Editor {
    let folder = std::env::temp_dir().join(format!("cas-watch-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let root = crate::project::create(&folder, "Farm")
        .expect("a project")
        .root;
    std::fs::write(root.join("Slime.cflow"), game::flow::write(flow)).expect("a flow");
    let mut world = game::World::default();
    let id = world.spawn("Slime", game::world::Transform::default());
    let on = &mut world.get_mut(id).expect("made").code;
    on.push(Component {
        module: "Slime".into(),
        ..Component::default()
    });
    crate::level_file::save(&root.join("main.clevel"), &world).expect("a level");
    let mut editor = Editor::headless();
    editor.open_project(&root).expect("it opens");
    editor.open_flow("Slime.cflow");
    editor
}

/// The code read as the editor's checker would, then played.
fn play(editor: &mut Editor, ticks: u32) {
    let input = editor.code_input();
    editor.code.last = Some(crate::code::check(&input));
    editor.play();
    for _ in 0..ticks {
        editor.clock.step();
        editor.run_ticks(1);
    }
}

#[test]
fn a_running_line_lights_up_and_its_state_glows() {
    let mut flow = Flow {
        states: vec!["Calm".into(), "Angry".into()],
        variables: vec![Variable::new("gold", "whole")],
        ..Flow::default()
    };
    flow.page.nodes = vec![
        node("n1", "begin", &[]),
        Node {
            of: "gold".into(),
            ..node("n2", "set", &[("to", Value::Int(7))])
        },
        Node {
            of: "Angry".into(),
            ..node("n3", "state", &[])
        },
        Node {
            of: "Calm".into(),
            ..node("n4", "state", &[])
        },
        Node {
            of: "gold".into(),
            ..node("n5", "get", &[])
        },
    ];
    flow.page.join("n1.next", "n2");
    flow.page.join("n2.next", "n3");
    flow.page.join("n3.ends", "n4");
    let mut editor = editor("lights", &flow);
    play(&mut editor, 3);
    editor.bring_flow_forward(0);
    let live = editor.live_flow().expect("it plays");
    let line = |from: &str, to: &str| live.lit.get(&(from.to_string(), to.to_string()));
    assert!(line("n1.next", "n2").is_some() && line("n2.next", "n3").is_some());
    assert!(line("n3.ends", "n4").is_none());
    assert_eq!(live.state.as_deref(), Some("Angry"));
    assert_eq!(live.values["gold"], "7");
    let known = game::flow::shape::Known::default();
    let view = game::flow::shape::View::new(&flow, &known);
    let mut shown = super::super::flow_nodes::shown(&view, &[]);
    light(&editor.flows[0], &mut shown, &live);
    assert!(shown.nodes[2].lit && !shown.nodes[3].lit);
    assert!(matches!(shown.wires[0].flow, Runs::Running(_)));
    assert_eq!(shown.wires[2].flow, Runs::Resting);
    assert_eq!(shown.nodes[4].quiet, "7");
}

#[test]
fn a_node_that_stops_the_flow_is_named_and_marked() {
    let mut flow = Flow {
        variables: vec![Variable::new("target", "entity")],
        ..Flow::default()
    };
    flow.page.nodes = vec![
        node("n1", "begin", &[]),
        node("n2", "remove", &[("who", Value::Text("$target".into()))]),
    ];
    flow.page.join("n1.next", "n2");
    let mut editor = editor("stops", &flow);
    play(&mut editor, 3);
    let said = editor.console.last_said.clone().unwrap_or_default();
    assert!(
        said.contains("Slime.cflow, at Remove: target is Nothing here."),
        "{said}"
    );
    let known = game::flow::shape::Known::default();
    let view = game::flow::shape::View::new(&flow, &known);
    let mut shown = super::super::flow_nodes::shown(&view, &[]);
    mark_stopped(&editor.flows[0], &mut shown, &editor.watching.stopped);
    assert!(shown.nodes[1].trouble.is_some());
}
