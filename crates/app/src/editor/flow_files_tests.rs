use super::*;
use game::code::Component;
use game::flow::{Flow, Node, Value, read, starter, write};

/// A new project's folder, the test's own.
fn project(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("cas-flow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("code")).expect("a folder");
    let root = crate::project::create(&folder, "Farm")
        .expect("a project")
        .root;
    std::fs::create_dir_all(root.join("code")).expect("a folder");
    root
}

/// A flow saying `words` as the game starts.
fn says(words: &str) -> Flow {
    let mut flow = starter();
    let begin = flow.page.nodes[0].id.clone();
    let id = flow.page.free_id();
    flow.page.nodes.push(Node {
        id: id.clone(),
        kind: "print".into(),
        values: [("words".to_string(), Value::Text(words.into()))].into(),
        ..Node::default()
    });
    flow.page.join(&format!("{begin}.next"), &id);
    flow
}

/// The project's level with one entity, `modules` on it.
fn level(root: &std::path::Path, modules: &[&str]) {
    let mut world = game::World::default();
    let id = world.spawn("Slime", game::world::Transform::default());
    for module in modules {
        let component = Component {
            module: module.to_string(),
            ..Component::default()
        };
        world.get_mut(id).expect("made").code.push(component);
    }
    crate::level_file::save(&root.join("main.clevel"), &world).expect("a level");
}

fn played(root: &std::path::Path) -> (super::super::headless::Played, Vec<String>) {
    let playing = super::super::headless::Playing {
        ticks: Some(3),
        ..Default::default()
    };
    let mut said = Vec::new();
    let played = Editor::play_project(root, &playing, &mut |l| said.push(l)).expect("it plays");
    (played, said)
}

#[test]
fn a_flow_on_an_entity_plays() {
    let root = project("plays");
    std::fs::write(root.join("code/Slime.cflow"), write(&says("hello"))).expect("a flow");
    level(&root, &["Slime"]);
    let (played, said) = played(&root);
    assert_eq!(played.errors, 0, "{said:?}");
    assert!(said.iter().any(|l| l.ends_with("INFO  hello")), "{said:?}");
}

#[test]
fn a_broken_node_is_said_and_the_rest_still_plays() {
    let root = project("broken");
    let mut slime = says("hello");
    let id = slime.page.free_id();
    slime.page.nodes.push(Node {
        id: id.clone(),
        kind: "playSound".into(),
        ..Node::default()
    });
    slime.page.join("n2.next", &id);
    std::fs::write(root.join("code/Slime.cflow"), write(&slime)).expect("a flow");
    std::fs::write(root.join("code/Bad.cflow"), "this isn't one").expect("a file");
    level(&root, &["Slime"]);
    let report = Editor::check_project(&root).expect("it opens");
    let text = report.text();
    assert!(
        text.contains("Slime, at Play sound: No sound chosen"),
        "{text}"
    );
    assert!(text.contains("Bad.cflow is left out"), "{text}");
    let (_, said) = played(&root);
    assert!(said.iter().any(|l| l.ends_with("INFO  hello")), "{said:?}");
}

#[test]
fn a_renamed_flow_is_followed_everywhere() {
    let root = project("renamed");
    std::fs::write(root.join("code/Slime.cflow"), write(&says("hello"))).expect("a flow");
    let mut other = starter();
    other.page.nodes.push(Node {
        id: "n9".into(),
        kind: "module".into(),
        module: "Slime".into(),
        ..Node::default()
    });
    std::fs::write(root.join("code/Other.cflow"), write(&other)).expect("a flow");
    level(&root, &["Slime"]);
    std::fs::copy(root.join("main.clevel"), root.join("cave.clevel")).expect("another");
    let mut editor = Editor::headless();
    editor.open_project(&root).expect("it opens");
    editor
        .rename_file("code/Slime.cflow", "Blob.cflow")
        .expect("renamed");
    let on = |world: &game::World| world.iter().next().expect("one").1.code[0].module.clone();
    assert_eq!(on(&editor.world), "Blob");
    let cave = crate::level_file::read(&root.join("cave.clevel")).expect("a level");
    assert_eq!(on(&cave), "Blob");
    let text = std::fs::read_to_string(root.join("code/Other.cflow")).expect("there");
    assert_eq!(
        read(&text)
            .expect("a flow")
            .page
            .nodes
            .last()
            .expect("one")
            .module,
        "Blob"
    );
}

#[test]
fn a_variable_and_an_event_renamed_are_followed_once_saved() {
    use game::flow::naming::Thing;
    use game::flow::{Event, Variable, Wire};
    let root = project("renamed-in");
    let mut slime = says("hello");
    slime.variables = vec![Variable::new("gold", "whole")];
    slime.events = vec![Event {
        name: "Paid".into(),
    }];
    std::fs::write(root.join("code/Slime.cflow"), write(&slime)).expect("a flow");
    let mut other = starter();
    let of = |id: &str, kind: &str, of: &str| Node {
        id: id.into(),
        kind: kind.into(),
        of: of.into(),
        module: "Slime".into(),
        ..Node::default()
    };
    other.page.nodes.extend([
        of("n7", "module", ""),
        of("n8", "setModule", "gold"),
        of("n9", "hear", "Paid"),
    ]);
    other.page.wires.push(Wire {
        from: "n7.gold".into(),
        to: "n8.to".into(),
        ..Wire::default()
    });
    std::fs::write(root.join("code/Other.cflow"), write(&other)).expect("a flow");
    level(&root, &["Slime"]);
    let mut cave = crate::level_file::read(&root.join("main.clevel")).expect("a level");
    let id = cave.iter().next().expect("one").0;
    let on = cave.get_mut(id).expect("there");
    on.code[0]
        .values
        .insert("gold".into(), game::code::Saved::Int(5));
    on.links = vec![game::links::Link {
        from: "Slime".into(),
        event: "Paid".into(),
        to: id,
        module: "Slime".into(),
        method: "hello".into(),
    }];
    crate::level_file::save(&root.join("cave.clevel"), &cave).expect("saved");
    let mut editor = Editor::headless();
    editor.open_project(&root).expect("it opens");
    editor.open_flow("code/Slime.cflow");
    let page = &mut editor.flows[0];
    let gold = Thing::Variable("gold".into());
    for (thing, now) in [
        (gold.clone(), "money"),
        (Thing::Variable("money".into()), "coins"),
        (Thing::Event("Paid".into()), "Done"),
    ] {
        assert_eq!(super::super::flow_page::rename(page, &thing, now), None);
    }
    let file = || read(&std::fs::read_to_string(root.join("code/Other.cflow")).unwrap()).unwrap();
    assert_eq!(file().page.node("n8").unwrap().of, "gold", "not yet");
    assert!(editor.save_flow());
    let now = file();
    assert_eq!(now.page.node("n8").unwrap().of, "coins");
    assert_eq!(now.page.node("n9").unwrap().of, "Done");
    assert_eq!(now.page.wires.last().unwrap().from, "n7.coins");
    let cave = crate::level_file::read(&root.join("cave.clevel")).expect("a level");
    let on = cave.iter().next().expect("one").1;
    assert_eq!(on.code[0].values["coins"], game::code::Saved::Int(5));
    assert_eq!(on.links[0].event, "Done");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_new_flow_is_made_and_goes_on_the_entity_it_s_for() {
    let root = project("new");
    level(&root, &[]);
    let mut editor = Editor::headless();
    editor.open_project(&root).expect("it opens");
    let id = editor.world.iter().next().expect("one").0;
    editor.ask_code_for(
        super::super::new_files::NewFile::Flow,
        super::super::new_files::CodeFor::Entity(id),
    );
    let naming = editor.library_panel.naming.take().expect("asked");
    assert_eq!(
        (naming.typed.as_str(), naming.folder.as_str()),
        ("Slime", "code")
    );
    editor.making_in = Some(naming.folder);
    assert_eq!(
        editor.new_flow_file(&naming.typed).as_deref(),
        Some("Slime")
    );
    editor.add_component(id, "Slime");
    assert!(root.join("code/Slime.cflow").exists());
    assert_eq!(editor.world.get(id).expect("there").code[0].module, "Slime");
    let twice = super::super::new_files::check_name(
        super::super::new_files::NewFile::Flow,
        "my slime",
        &|_| false,
    );
    assert!(twice.is_err(), "game code uses its name");
}

#[test]
fn an_open_flow_follows_its_file_to_another_name() {
    let root = project("moved");
    std::fs::write(root.join("code/Slime.cflow"), write(&says("hello"))).expect("a flow");
    level(&root, &["Slime"]);
    let mut editor = Editor::headless();
    editor.open_project(&root).expect("it opens");
    editor.open_flow("code/Slime.cflow");
    editor
        .rename_file("code/Slime.cflow", "Blob.cflow")
        .expect("renamed");
    assert_eq!(editor.flows[0].path, "code/Blob.cflow");
    assert_eq!(editor.flows[0].name, "Blob");
    editor.flows[0].flow.says = "changed".into();
    assert!(editor.save_flow());
    assert!(!root.join("code/Slime.cflow").exists());
    let text = std::fs::read_to_string(root.join("code/Blob.cflow")).expect("there");
    assert!(text.contains("changed"));
}

#[test]
fn a_flow_turned_into_code_plays_the_same() {
    let root = project("into code");
    let mut slime = says("hello");
    slime.variables = vec![game::flow::Variable::new("gold", "whole")];
    std::fs::write(root.join("code/Slime.cflow"), write(&slime)).expect("a flow");
    level(&root, &["Slime"]);
    let mut editor = Editor::headless();
    editor.open_project(&root).expect("it opens");
    editor.open_flow("code/Slime.cflow");
    editor.show_flow_cas();
    assert!(editor.flow_cas.is_some());
    // One there already isn't written over.
    std::fs::write(root.join("code/Slime.cas"), "mine").expect("a file");
    editor.turn_flow_into_code();
    assert!(root.join("code/Slime.cflow").exists());
    std::fs::remove_file(root.join("code/Slime.cas")).expect("gone");
    editor.show_flow_cas();
    editor.turn_flow_into_code();
    if root.join("code/Slime.cflow").exists() {
        // A computer with no bin to put it in: nothing's changed.
        assert!(!root.join("code/Slime.cas").exists());
        return;
    }
    assert!(editor.flows.is_empty());
    let (played, said) = played(&root);
    assert_eq!(played.errors, 0, "{said:?}");
    assert!(said.iter().any(|l| l.ends_with("INFO  hello")), "{said:?}");
}
