use super::*;
use crate::scene;
use game::world::Transform;

#[test]
fn stopping_gives_back_the_level_exactly_as_it_was_when_play_was_pressed() {
    let mut world = scene::test_level();
    let before = game::level::write(&world);
    let mut play = PlayState::default();
    assert!(!play.running());
    assert!(play.stop().is_none(), "nothing to stop");
    play.start(&world);
    assert!(play.running());
    // The game moves things, adds and removes them.
    let player = world
        .iter()
        .find(|(_, e)| e.name == scene::PLAYER)
        .unwrap()
        .0;
    *world.parts_mut(player).unwrap().1 = Transform::at([9.0, 9.0]);
    world.spawn("Made by the game", Transform::default());
    let first = world.iter().next().unwrap().0;
    world.despawn(first);
    let back = play.stop().unwrap();
    assert!(!play.running());
    assert_eq!(game::level::write(&back), before);
}

#[test]
fn a_stopped_clock_is_held_at_its_start() {
    let mut clock = stopped_clock();
    assert!(clock.paused);
    assert_eq!(clock.ticks(), 0);
    assert_eq!(clock.advance(1.0), 0, "nothing runs while stopped");
}

#[test]
fn the_level_s_own_code_runs_on_an_entity_of_its_own_and_stop_gives_it_back() {
    let folder = std::env::temp_dir().join(format!("cas-level-code-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("DayNight.cas"),
        "module DayNight {\n    int ticks: 0;\n    update {\n        ticks +: 1;\n        is ticks == 2? then {\n            print(\"a day goes by\");\n        }\n    }\n}\nend\n",
    )
    .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.world = World::default();
    editor
        .world
        .level_code
        .push(game::code::Component::new("DayNight"));
    editor.console.echo();
    editor.play();
    assert!(editor.game.is_some(), "{:?}", editor.console.take_heard());
    let holders: Vec<_> = editor
        .world
        .iter()
        .filter(|(_, e)| e.name == game::world::LEVEL_CODE)
        .collect();
    assert_eq!(holders.len(), 1);
    assert_eq!(holders[0].1.code[0].module, "DayNight");
    for tick in 1..=4 {
        assert!(editor.run_tick(tick));
        editor.take_printed();
    }
    let heard = editor.console.take_heard();
    assert!(
        heard
            .iter()
            .any(|(_, words)| words.contains("a day goes by")),
        "{heard:?}"
    );
    assert!(
        editor.review.changes.is_empty(),
        "putting it on isn't a change"
    );
    editor.stop();
    assert_eq!(editor.world.level_code.len(), 1);
    assert_eq!(editor.world.len(), 0);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn play_brings_the_game_forward_from_any_page() {
    use crate::editor::doc_tabs::Front;
    for page in [
        Front::Clips,
        Front::Conversation,
        Front::Translations,
        Front::Sheet,
        Front::Table(0),
    ] {
        let mut editor = Editor::headless();
        editor.in_front = page;
        editor.play();
        assert_eq!(editor.front(), Front::Game, "from {page:?}");
        editor.stop();
        assert_eq!(editor.front(), Front::Level);
    }
}
