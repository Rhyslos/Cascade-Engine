use super::*;

#[test]
fn a_layer_name_game_code_cannot_use_or_taken_already_says_so() {
    let names: Vec<String> = ["Ground", "", "Fire ants", "Ground", "Enemies"]
        .iter()
        .map(|n| n.to_string())
        .collect();
    assert_eq!(layer_name_trouble(&names, 0), None);
    assert_eq!(layer_name_trouble(&names, 1), None);
    assert!(
        layer_name_trouble(&names, 2)
            .unwrap()
            .contains("can't use this name")
    );
    assert_eq!(
        layer_name_trouble(&names, 3).as_deref(),
        Some("Layer 1 is called Ground already, so Layer.Ground is that one.")
    );
    assert_eq!(layer_name_trouble(&names, 4), None);
    assert_eq!(layer_name_trouble(&names, 9), None);
}

#[test]
fn every_page_is_in_one_category_once() {
    let all = [
        SettingsPage::Identity,
        SettingsPage::Picture,
        SettingsPage::Window,
        SettingsPage::Time,
        SettingsPage::Pictures,
        SettingsPage::Graphics,
        SettingsPage::Starting,
        SettingsPage::Physics,
        SettingsPage::Layers,
        SettingsPage::Actions,
        SettingsPage::Gamepad,
        SettingsPage::Logs,
        SettingsPage::Mouse,
        SettingsPage::Tags,
        SettingsPage::Languages,
        SettingsPage::WhilePlaying,
    ];
    for page in all {
        let homes = CATEGORIES
            .iter()
            .filter(|(_, pages)| pages.contains(&page))
            .count();
        assert_eq!(homes, 1, "{}", page.name());
        assert!(!page.category().is_empty());
    }
    assert_eq!(SettingsPage::Pictures.category(), "Rendering");
}

#[test]
fn the_search_finds_pages_by_their_settings_in_any_case() {
    assert!(SettingsPage::Time.found_by("random SEED"));
    assert!(SettingsPage::Picture.found_by("resolution"));
    assert!(!SettingsPage::Picture.found_by("seed"));
    assert!(SettingsPage::Physics.found_by("moving"));
    // Nothing typed finds every page.
    assert!(SettingsPage::Tags.found_by("  "));
}

#[test]
fn a_version_must_be_short_plain_and_not_empty() {
    assert_eq!(version_trouble("1.0.0"), None);
    assert_eq!(version_trouble(" 1.2-beta+3 "), None);
    assert!(version_trouble("").is_some());
    assert!(version_trouble("1.0 final").is_some());
    assert!(version_trouble(&"9".repeat(40)).is_some());
}

#[test]
fn layers_are_said_by_name_where_they_have_one() {
    use crate::editor::viewport::layer_words;
    let names = vec!["Ground".to_string(), String::new(), " Crates ".to_string()];
    assert_eq!(layer_words(0b1, &names), "Layers: Ground");
    assert_eq!(layer_words(0b110, &names), "Layers: 2, Crates");
    assert_eq!(layer_words(1 << 15, &[]), "Layers: 16");
    assert_eq!(layer_words(0, &names), "No layers");
}

#[test]
fn a_code_mistake_pauses_the_game_when_asked_and_not_otherwise() {
    for pause in [true, false] {
        let inside = std::env::temp_dir().join(format!(
            "cas-pause-on-mistake-{pause}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&inside);
        std::fs::create_dir_all(&inside).unwrap();
        let mut project = crate::project::create(&inside, "Game").unwrap();
        project.file.debug.pause_on_mistake = pause;
        // Asking what's inside a zone of an entity with none is a mistake.
        std::fs::write(
            project.root.join("oops.cas"),
            "module Oops {\n    update {\n        int n: entity.inside().count();\n    }\n}\nend\n",
        )
        .unwrap();
        let mut editor = Editor::headless();
        editor.library = Some(crate::library::Library::open(&project.root));
        let main = project.main_level();
        editor.project = Some(project);
        editor.open(main, false);
        let id = editor.world.spawn("Box", game::world::Transform::default());
        editor
            .world
            .get_mut(id)
            .unwrap()
            .code
            .push(game::code::Component::new("Oops"));
        editor.play();
        assert!(editor.game.is_some(), "{:?}", editor.message);
        for tick in 1..=3 {
            editor.run_tick(tick);
        }
        editor.take_printed();
        assert_eq!(editor.clock.paused, pause, "paused: {pause}");
        let said = editor.message.clone().unwrap_or_default();
        assert_eq!(said.starts_with("Paused on a mistake"), pause, "{said}");
        let _ = std::fs::remove_dir_all(&inside);
    }
}
