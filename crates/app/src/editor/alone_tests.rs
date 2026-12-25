use super::*;

/// A project whose one level has an entity running `code`.
fn project(name: &str, code: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("cas-alone-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let root = crate::project::create(&folder, "Farm")
        .expect("a project")
        .root;
    let level = "format = 1\n[[entity]]\nname = \"Hen\"\nposition = [0.0, 0.0]\n[[entity.code]]\nmodule = \"Hen\"\n";
    std::fs::write(root.join("main.clevel"), level).expect("a level");
    std::fs::write(root.join("hen.cas"), code).expect("code");
    root
}

fn alone(root: &Path, saves: Option<PathBuf>) -> Editor {
    let mut game = Editor::headless();
    game.open_to_play(root, None, saves).expect("it opens");
    game.alone_starts();
    game.alone_is_seen();
    game
}

const COUNTS: &str = "module Hen {\n    update {\n        print(\"cluck\");\n    }\n}\nend\n";
const QUITS: &str =
    "module Hen {\n    init {\n        after 0.1 {\n            quit;\n        }\n    }\n}\nend\n";

#[test]
fn a_game_on_its_own_plays_from_its_first_level() {
    let root = project("plays", COUNTS);
    let mut game = alone(&root, None);
    for tick in 1..=3 {
        assert!(game.run_tick(tick));
    }
    game.take_printed();
    let clucks = game.heard().iter().filter(|(_, w)| w == "cluck").count();
    assert_eq!(clucks, 3);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn quitting_ends_a_game_on_its_own_and_stops_one_in_the_editor() {
    let root = project("quits", QUITS);
    let mut game = alone(&root, None);
    let ran = (1..=30).take_while(|tick| game.run_tick(*tick)).count();
    assert!((5..30).contains(&ran), "it quit after {ran} ticks");
    assert!(game.alone.as_ref().is_some_and(|a| a.quit));
    assert!(game.running(), "nothing is put back in a game closing");

    let mut editor = Editor::headless();
    editor.open_project(&root).expect("it opens");
    editor.play();
    while editor.running() {
        let next = editor.clock.ticks() + 1;
        editor.clock.paused = true;
        editor.clock.step();
        editor.run_tick(next);
        assert!(next < 40, "it stops by itself");
    }
    assert!(
        editor
            .message
            .as_deref()
            .is_some_and(|m| m.contains("quit"))
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn its_saves_go_where_it_s_told() {
    let root = project("saves", COUNTS);
    let saves = root.join("elsewhere");
    let game = alone(&root, Some(saves.clone()));
    assert_eq!(game.saves_folder(), Some(saves));
    let own = alone(&root, None);
    assert_eq!(own.saves_folder(), Some(root.join(".saves")));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_level_that_isn_t_there_says_so() {
    let root = project("missing", COUNTS);
    let mut game = Editor::headless();
    let why = game.open_to_play(&root, Some("cave.clevel"), None);
    assert!(why.unwrap_err().contains("cave.clevel"));
    let _ = std::fs::remove_dir_all(root);
}
