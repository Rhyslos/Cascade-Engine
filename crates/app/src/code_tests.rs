use super::*;
use game::code::{Saved, Type};

fn scene() -> Checked {
    check(&crate::scene::code_input(
        &["Move".to_string(), "Jump".to_string()],
        game::bridge::ClipNames::default(),
        &[],
    ))
}

/// A project folder holding `files` (path, text), made fresh for `name`.
fn project(name: &str, files: &[(&str, &str)]) -> (std::path::PathBuf, Input) {
    let folder = std::env::temp_dir().join(format!("cas-code-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut listed = Vec::new();
    for (path, text) in files {
        let full = folder.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, text).unwrap();
        listed.push((path.to_string(), full));
    }
    let input = Input {
        watch: false,
        whose: Whose::Project(listed),
        folder: None,
        actions: vec!["Move".to_string(), "Jump".to_string()],
        clips: game::bridge::ClipNames::default(),
        tiles: Vec::new(),
        names: game::bridge::Names {
            look_files: Vec::new(),
            in_3d: false,
            stops: false,
            features: Vec::new(),
            features_on: Vec::new(),
            cell_values: Vec::new(),
            tags: vec!["Enemy".to_string()],
            layers: Vec::new(),
            draw_layers: Vec::new(),
            things: Vec::new(),
            levels: Vec::new(),
            screens: Vec::new(),
            screen_events: Vec::new(),
            kept_events: Vec::new(),
            text_keys: Vec::new(),
            languages: Vec::new(),
            bones: Vec::new(),
            bone_clips: Vec::new(),
            models: Default::default(),
            asks: Vec::new(),
            palettes: Vec::new(),
            materials: Vec::new(),
            looks: Vec::new(),
            pieces: Vec::new(),
            clips_files: Vec::new(),
            sounds: Vec::new(),
            effects: Vec::new(),
            moments: Vec::new(),
            saves: None,
            window: Default::default(),
            conversations: Vec::new(),
            speakers: Vec::new(),
        },
        screen_files: Vec::new(),
        conversation_files: Vec::new(),
        lines_files: Vec::new(),
        skeleton_files: Vec::new(),
        tables: Vec::new(),
    };
    (folder, input)
}

#[test]
fn the_test_scene_s_code_reads_with_its_modules_as_components() {
    let checked = scene();
    assert_eq!(checked.mistakes, vec![], "{:?}", checked.notes);
    let names: Vec<&str> = checked.modules.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["Lift", "Patrol", "Player", "Sign"]);
    let lift = checked.module("Lift").unwrap();
    let reach = lift.field("reach").unwrap();
    assert_eq!(
        (reach.ty.clone(), reach.range),
        (Type::Float, Some((0.0, 20.0)))
    );
    assert_eq!(reach.group.as_deref(), Some("Swing"));
    assert!(
        lift.field("angle").is_none(),
        "private fields aren't settings"
    );
    assert_eq!(
        checked
            .module("Player")
            .unwrap()
            .field("hardLanding")
            .unwrap()
            .start,
        Some(Saved::Float(14.0))
    );
    // The test level carries them.
    let world = crate::scene::test_level();
    let on: Vec<String> = world
        .iter()
        .flat_map(|(_, e)| e.code.iter().map(|c| c.module.clone()))
        .collect();
    assert_eq!(on.len(), 4, "{on:?}");
}

#[test]
fn a_project_s_files_are_read_together_and_their_modules_offered() {
    let (folder, input) = project(
        "read",
        &[
            (
                "player.cas",
                "module Walker {\n    float speed: 2;\n}\nend\n",
            ),
            (
                "enemies/goblin.cas",
                "export module Goblin {\n    int hp: 3;\n}\nend\n",
            ),
            ("bad#name.cas", "end\n"),
        ],
    );
    let checked = check(&input);
    assert_eq!(checked.mistakes, vec![]);
    let names: Vec<(&str, &str)> = checked
        .modules
        .iter()
        .map(|m| (m.name.as_str(), m.file.as_str()))
        .collect();
    assert_eq!(
        names,
        [("Goblin", "enemies/goblin.cas"), ("Walker", "player.cas")]
    );
    assert!(
        checked.notes.iter().any(|n| n.contains("bad#name.cas")),
        "{:?}",
        checked.notes
    );
    // And they run: a component's value reaches it.
    let mut world = game::world::World::default();
    let id = world.spawn("Hero", game::world::Transform::default());
    let mut walker = game::code::Component::new("Walker");
    walker.values.insert("speed".to_string(), Saved::Float(4.0));
    world.get_mut(id).unwrap().code = vec![walker];
    let text =
        "module Walker {\n    float speed: 2;\n    init {\n        print(speed);\n    }\n}\nend\n";
    std::fs::write(folder.join("player.cas"), text).unwrap();
    let checked = check(&input);
    let mut bridge = ready(
        &checked,
        crate::scene::SEED,
        &world,
        &input.actions,
        Default::default(),
        &[],
        Default::default(),
    )
    .unwrap();
    bridge
        .tick(&mut world, &game::input::Frame::default(), 1)
        .unwrap();
    assert_eq!(bridge.take_printed(), vec!["4.0"]);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn two_files_exporting_one_name_are_told_plainly() {
    let (folder, input) = project(
        "clash",
        &[
            ("a.cas", "export module Same { }\nend\n"),
            ("b.cas", "export module Same { }\nend\n"),
        ],
    );
    let checked = check(&input);
    let root = checked.mistakes.iter().find(|m| m.file.is_empty());
    let words = &root.expect("a mistake in the hidden first file").words;
    assert!(
        words.contains("Two of the game's files export `Same`"),
        "{words}"
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn new_code_starts_with_a_module_named_after_its_file_with_or_without_an_example() {
    assert_eq!(module_name("Code"), "Code");
    assert_eq!(module_name("my walker"), "MyWalker");
    assert_eq!(module_name("2d"), "Code");
    for example in [false, true] {
        let (folder, input) = project(
            &format!("starter-{example}"),
            &[("Hero.cas", &starter("Hero", example))],
        );
        let checked = check(&input);
        assert_eq!(checked.mistakes, vec![], "with an example: {example}");
        let hero = checked.module("Hero").unwrap();
        assert_eq!(hero.field("speed").is_some(), example);
        let _ = std::fs::remove_dir_all(folder);
    }
}

#[test]
fn new_code_for_the_whole_game_is_used_from_other_files_and_screens_as_its_comment_says() {
    let score = single_starter("Score", "rules/score");
    assert!(
        score.contains("import Score from \"rules/score\";"),
        "{score}"
    );
    let score = score.replace("    init {", "    int coins: 0;\n    init {");
    // The comment's import line, as another file writes it.
    let coin = "import Score from \"rules/score\";\n\nmodule Coin {\n    init {\n        print(\"{Score.coins}\");\n    }\n}\nend\n";
    let (folder, mut input) = project(
        "single-starter",
        &[("rules/score.cas", &score), ("coin.cas", coin)],
    );
    let mut hud = game::screens::Screen::default();
    let mut shown = game::screens::Element::text("Shown");
    if let game::screens::Shows::Text { words, .. } = &mut shown.shows {
        *words = "{Score.coins}".to_string();
    }
    hud.elements = vec![shown];
    let path = folder.join("Hud.cscreen");
    std::fs::write(&path, game::screens::write(&hud)).unwrap();
    input.screen_files = vec![("Hud".to_string(), path)];
    let checked = check(&input);
    assert_eq!(checked.mistakes, vec![], "{:?}", checked.main.0);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_screen_uses_the_engine_s_library_by_name_without_an_import_of_its_own() {
    let (folder, mut input) = project("screen-library", &[]);
    std::fs::create_dir_all(&folder).unwrap();
    let mut hud = game::screens::Screen::default();
    let mut volume = game::screens::Element::bar("Volume");
    if let game::screens::Shows::Bar { value, most, .. } = &mut volume.shows {
        *value = "Settings.volume()".to_string();
        *most = "1".to_string();
    }
    let mut speed = game::screens::Element::text("Speed");
    if let game::screens::Shows::Text { words, .. } = &mut speed.shows {
        *words = "Text speed {Settings.textSpeed()}\nWorld".to_string();
    }
    hud.elements = vec![volume, speed];
    let path = folder.join("Hud.cscreen");
    std::fs::write(&path, game::screens::write(&hud)).unwrap();
    input.screen_files = vec![("Hud".to_string(), path)];
    let checked = check(&input);
    assert_eq!(checked.mistakes, vec![], "{:?}", checked.main.0);
    assert!(checked.main.0.starts_with("import "), "{}", checked.main.0);
    // A mistake on a screen is still said as its element's.
    let mut broken = game::screens::Screen::default();
    let mut bad = game::screens::Element::text("Bad");
    if let game::screens::Shows::Text { words, .. } = &mut bad.shows {
        *words = "{Settings.nope()}".to_string();
    }
    broken.elements = vec![bad];
    std::fs::write(folder.join("Hud.cscreen"), game::screens::write(&broken)).unwrap();
    let checked = check(&input);
    assert!(
        checked.mistakes.iter().any(|m| m.words.starts_with("Bad:")),
        "{:?}",
        checked.mistakes
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn only_the_library_names_used_and_not_imported_are_brought_in() {
    let library = "export single module Settings {\n}\nexport state Tag = [Enemy];\nexport module Entity {\n}\n";
    let root = "import all from \"player\";\nimport Screens from \"game\";\nsingle module ScreenValues {\n    update {\n        Screens.setText(ScreenPart.Hud.A, \"{Settings.volume()} {Tag.Enemy}\");\n    }\n}\nend\n";
    assert_eq!(
        library_import(root, library).as_deref(),
        Some("import Settings, Tag from \"game\";")
    );
    assert_eq!(library_import("end\n", library), None);
}

#[test]
fn problems_name_mistakes_and_components_that_lost_their_module_or_field() {
    let (folder, input) = project(
        "problems",
        &[(
            "walker.cas",
            "module Walker {\n    float speed: 2;\n}\nend\n",
        )],
    );
    let checked = check(&input);
    let mut world = game::world::World::default();
    let id = world.spawn("Hero", game::world::Transform::default());
    let mut walker = game::code::Component::new("Walker");
    walker.values.insert("jump".to_string(), Saved::Float(3.0));
    world.get_mut(id).unwrap().code = vec![walker, game::code::Component::new("Gone")];
    let found = crate::editor::code_problems(&checked, &world);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found
            .iter()
            .any(|p| p.words.contains("keeps a value for jump"))
    );
    assert!(found.iter().any(|p| p.words.contains("module called Gone")));
    // A mistake points at its file and line.
    std::fs::write(
        folder.join("walker.cas"),
        "module Walker {\n    nope;\n}\nend\n",
    )
    .unwrap();
    let checked = check(&input);
    let found = crate::editor::code_problems(&checked, &world);
    assert!(
        found
            .iter()
            .any(|p| p.words.starts_with("walker.cas, line 2: ")),
        "{found:?}"
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_file_saved_while_playing_goes_into_the_running_game_keeping_values() {
    let before = "module Counter {\n    int n: 0;\n    update {\n        n +: 1;\n        print(n);\n    }\n}\nend\n";
    let (folder, input) = project("reload", &[("counter.cas", before)]);
    let mut world = game::world::World::default();
    let id = world.spawn("Hero", game::world::Transform::default());
    world.get_mut(id).unwrap().code = vec![game::code::Component::new("Counter")];
    let checked = check(&input);
    let mut bridge = ready(
        &checked,
        crate::scene::SEED,
        &world,
        &input.actions,
        Default::default(),
        &[],
        Default::default(),
    )
    .unwrap();
    let frame = game::input::Frame::default();
    bridge.tick(&mut world, &frame, 1).unwrap();
    bridge.tick(&mut world, &frame, 2).unwrap();
    assert_eq!(bridge.take_printed(), vec!["1", "2"]);
    assert!(bridge.runs(&checked.main.0, &checked.others));
    // Saved: counting by a hundred now.
    std::fs::write(
        folder.join("counter.cas"),
        before.replace("n +: 1;", "n +: 100;"),
    )
    .unwrap();
    let checked = check(&input);
    assert!(
        !bridge.runs(&checked.main.0, &checked.others),
        "the files changed"
    );
    let reloaded = bridge
        .reload(&checked.main.0, &checked.main.1, &checked.others)
        .unwrap();
    assert!(
        matches!(reloaded, game::bridge::Reloaded::In { .. }),
        "{reloaded:?}"
    );
    assert!(bridge.runs(&checked.main.0, &checked.others));
    bridge.tick(&mut world, &frame, 3).unwrap();
    assert_eq!(bridge.take_printed(), vec!["102"]);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_screen_s_values_are_read_from_the_game_and_misspelt_ones_are_its_mistakes() {
    let code = "export single module Score {\n    int coins: 3;\n    float hp: 5;\n}\nend\n";
    let (folder, mut input) = project("screens", &[("score.cas", code)]);
    let mut hud = game::screens::Screen::default();
    let mut gold = game::screens::Element::text("Gold");
    if let game::screens::Shows::Text { words, .. } = &mut gold.shows {
        *words = "Gold {Score.coins}".to_string();
    }
    let mut health = game::screens::Element::bar("Health");
    if let game::screens::Shows::Bar { value, most, .. } = &mut health.shows {
        *value = "Score.hp".to_string();
        *most = "10".to_string();
    }
    hud.elements = vec![gold, health];
    let path = folder.join("Hud.cscreen");
    std::fs::write(&path, game::screens::write(&hud)).unwrap();
    input.screen_files = vec![("Hud".to_string(), path.clone())];
    let checked = check(&input);
    assert_eq!(checked.mistakes, vec![], "{:?}", checked.main.0);
    assert_eq!(
        checked.names.screens,
        [(
            "Hud".to_string(),
            vec!["Gold".to_string(), "Health".to_string()]
        )]
    );
    // Running it, the screen's values come from the game.
    let world = game::world::World::default();
    let mut bridge = ready(
        &checked,
        crate::scene::SEED,
        &world,
        &input.actions,
        Default::default(),
        &[],
        Default::default(),
    )
    .unwrap();
    bridge.show_screens(&["Hud".to_string()]);
    let mut world = world;
    bridge
        .tick(&mut world, &game::input::Frame::default(), 1)
        .unwrap();
    let state = bridge.screen_state();
    assert!(state.shown.contains("Hud"));
    assert_eq!(
        state.texts.get("Hud.Gold").map(String::as_str),
        Some("Gold 3")
    );
    assert_eq!(state.bars.get("Hud.Health"), Some(&(5.0, 10.0)));
    // A misspelt name is a mistake of the screen's, naming the element.
    hud.elements[1].shows = game::screens::Shows::Bar {
        value: "Score.hpp".to_string(),
        most: "10".to_string(),
        fill: [1.0; 4],
        back: [0.0, 0.0, 0.0, 1.0],
        low: None,
        low_at: game::screens::LOW,
    };
    std::fs::write(&path, game::screens::write(&hud)).unwrap();
    let checked = check(&input);
    assert_eq!(checked.mistakes.len(), 1, "{:?}", checked.mistakes);
    assert_eq!(checked.mistakes[0].file, "Hud.cscreen");
    assert!(
        checked.mistakes[0].words.starts_with("Health: "),
        "{}",
        checked.mistakes[0].words
    );
    // `item` and `number` in a part that's in no list say what to do.
    hud.elements.truncate(1);
    for (tie, says) in [
        ("item.count > 0", "Gold: `item` is one of the items"),
        ("number == 1", "Gold: `number` is an item's place"),
    ] {
        hud.elements[0].shown_while = tie.to_string();
        std::fs::write(&path, game::screens::write(&hud)).unwrap();
        let checked = check(&input);
        assert_eq!(checked.mistakes.len(), 1, "{:?}", checked.mistakes);
        let words = &checked.mistakes[0].words;
        assert!(words.starts_with(says), "{words}");
        assert!(words.contains("Put this part in a list"), "{words}");
    }
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_text_box_s_words_are_an_event_and_one_that_can_t_work_is_a_mistake() {
    let code = "import FarmNamed, Screens, ScreenPart from \"game\";\nexport single module Farm {\n    string name: \"\";\n    link FarmNamed: named;\n    method named(string words) { name: words; }\n    update { print(Screens.wordsIn(ScreenPart.Title.Name)); }\n}\nend\n";
    let (folder, mut input) = project("textboxes", &[("farm.cas", code)]);
    let mut name = game::screens::Element::text_box("Name");
    if let game::screens::Shows::TextBox { heard, hint, .. } = &mut name.shows {
        (*heard, *hint) = ("FarmNamed".into(), "Now {Farm.name}".into());
    }
    let mut title = game::screens::Screen {
        elements: vec![name],
        ..Default::default()
    };
    let path = folder.join("Title.cscreen");
    let mut mistakes = |title: &game::screens::Screen| {
        let text = game::screens::write(title);
        assert_eq!(&game::screens::read(&text).unwrap(), title);
        std::fs::write(&path, text).unwrap();
        input.screen_files = vec![("Title".to_string(), path.clone())];
        let all = check(&input).mistakes;
        all.into_iter().map(|m| m.words).collect::<Vec<_>>()
    };
    assert_eq!(mistakes(&title), Vec::<String>::new());
    // In a list, and heard as a button is.
    let mut go = game::screens::Element::button("Go");
    if let game::screens::Shows::Button { heard, .. } = &mut go.shows {
        *heard = "FarmNamed".into();
    }
    title.elements[0].parent = Some("Rows".into());
    title.elements.push(game::screens::Element::list("Rows"));
    title.elements.push(go);
    let found = mistakes(&title).join("\n");
    assert!(
        found.contains("Name: a text box can't be in a list"),
        "{found}"
    );
    assert!(found.contains("like FarmNamedTyped"), "{found}");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_conversation_s_conditions_and_effects_are_game_code_and_their_mistakes_are_its() {
    let code = "export single module Quest {\n    bool hasSeeds: true;\n    int met: 0;\n}\nend\n";
    let (folder, mut input) = project("conversations", &[("quest.cas", code)]);
    let talk = |condition: &str| {
        format!(
            "format = 1\nstart = \"check\"\n\n[[node]]\nid = \"check\"\nkind = \"branch\"\n\
             otherwise = \"bye\"\n[[node.route]]\ncondition = \"{condition}\"\nto = \"thanks\"\n\n\
             [[node]]\nid = \"thanks\"\nkind = \"line\"\ntext = \"Thank you.\"\n\
             effects = [\"Quest.met +: 1;\"]\nnext = \"bye\"\n\n[[node]]\nid = \"bye\"\nkind = \"end\"\n"
        )
    };
    let path = folder.join("talk").join("Gardener.cconv");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, talk("Quest.hasSeeds")).unwrap();
    input.conversation_files = vec![("Gardener".to_string(), path.clone())];
    let checked = check(&input);
    assert_eq!(checked.mistakes, vec![], "{}", checked.main.0);
    assert_eq!(checked.names.conversations, ["Gardener"]);
    assert_eq!(checked.conversations.len(), 1);
    // A misspelt name is a mistake of the conversation's, naming the place.
    std::fs::write(&path, talk("Quest.hasSeed")).unwrap();
    let checked = check(&input);
    assert_eq!(checked.mistakes.len(), 1, "{:?}", checked.mistakes);
    assert_eq!(checked.mistakes[0].file, "Gardener.cconv");
    assert!(
        checked.mistakes[0].words.starts_with("check.route1.if: "),
        "{}",
        checked.mistakes[0].words
    );
    // One that can't be read is left out, and said.
    std::fs::write(&path, "format = 1\nstart = 3\n").unwrap();
    let checked = check(&input);
    assert!(checked.conversations.is_empty());
    assert!(
        checked.notes.iter().any(|n| n.contains("Gardener")),
        "{:?}",
        checked.notes
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_languages_lines_files_are_read_and_their_keys_are_game_code_s() {
    let code = "import Language, Text from \"game\";\n\nexport single module Shop {\n    update {\n        print(Language.text(Text.Shop.Welcome));\n    }\n}\nend\n";
    let (folder, mut input) = project("lines", &[("shop.cas", code)]);
    let text = folder.join("text");
    std::fs::create_dir_all(&text).unwrap();
    std::fs::write(
        text.join("en.ctext"),
        "format = 1\n[lines]\n\"Shop.Welcome\" = \"Welcome!\"\n",
    )
    .unwrap();
    std::fs::write(text.join("de.ctext"), "not a lines file [").unwrap();
    input.lines_files = vec![
        ("en".to_string(), text.join("en.ctext")),
        ("nb".to_string(), text.join("nb.ctext")),
        ("de".to_string(), text.join("de.ctext")),
    ];
    let checked = check(&input);
    assert_eq!(checked.mistakes, vec![], "{:?}", checked.notes);
    assert_eq!(checked.names.text_keys, ["Shop.Welcome"]);
    assert_eq!(checked.names.languages, ["en", "nb", "de"]);
    // A language with no file yet has no lines; a damaged one is said.
    assert_eq!(checked.translations.missing("nb"), 1);
    assert!(
        checked.notes.iter().any(|n| n.contains("The lines for de")),
        "{:?}",
        checked.notes
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_mistake_with_no_line_is_placed_by_its_file_alone() {
    let at = |file: &str, line| {
        mistake_place(&Mistake {
            file: file.to_string(),
            line,
            words: String::new(),
        })
    };
    assert_eq!(at("player.cas", 4), "player.cas, line 4");
    assert_eq!(at("Hud.cscreen", 0), "Hud.cscreen");
    assert_eq!(at("", 0), "");
}

#[test]
fn a_missing_library_name_or_option_says_where_to_make_it() {
    let (folder, input) = project(
        "missing-names",
        &[(
            "code/main.cas",
            "import Screens, ScreenFile, Tag, Nope from \"game\";\n\nsingle module Game {\n    update {\n        Screens.show(ScreenFile.Hud);\n        print(\"{Tag.Ally}\");\n    }\n}\nend\n",
        )],
    );
    let checked = check(&input);
    let _ = std::fs::remove_dir_all(&folder);
    let words: Vec<&str> = checked.mistakes.iter().map(|m| m.words.as_str()).collect();
    // Never a file that isn't there.
    assert!(words.iter().all(|w| !w.contains("game.cas")), "{words:?}");
    assert!(
        words[0].starts_with("Cascade's library (`\"game\"`) has nothing called `Nope`"),
        "{words:?}"
    );
    // Taking Nope out, the missing screen and tag say how to add them.
    let (folder, input) = project(
        "missing-options",
        &[(
            "code/main.cas",
            "import Screens, ScreenFile, Tag from \"game\";\n\nsingle module Game {\n    update {\n        Screens.show(ScreenFile.Hud);\n        print(\"{Tag.Ally}\");\n    }\n}\nend\n",
        )],
    );
    let checked = check(&input);
    let _ = std::fs::remove_dir_all(&folder);
    let words: Vec<&str> = checked.mistakes.iter().map(|m| m.words.as_str()).collect();
    assert_eq!(
        words,
        [
            "`ScreenFile` has no option called `Hud`. The game has none yet. Make it with File › New screen…, named as the code names it.",
            "`Tag` has no option called `Ally`. Its options are `Enemy`. Add it in File › Project settings › Tags, or with + Tag on an entity's card.",
        ]
    );
    // A state of the game's own code is left as Cas says it.
    assert_eq!(
        library_words("`Mood` has no option called `Sad`. Its options are `Calm`."),
        "`Mood` has no option called `Sad`. Its options are `Calm`."
    );
}

#[test]
fn a_name_that_was_changed_says_what_it_s_called_now() {
    for (words, now) in [
        (
            "game.cas has nothing called `Clip` to import. Check its spelling.",
            "`Clip` is called `Animation` now. Write `Animation` here instead.",
        ),
        (
            "An `Entity` has no field or method called `clips`. Its fields are `position`.",
            "`clips` is called `animations` now. Write `animations` here instead.",
        ),
        (
            "Cas doesn't know the type `BoneClip`. A type is one of Cas's own.",
            "`BoneClip` is called `BoneAnimation` now. Write `BoneAnimation` here instead.",
        ),
    ] {
        assert_eq!(library_words(words), now);
    }
    let other = "An `Entity` has no field or method called `clop`. Its fields are `position`.";
    assert_eq!(library_words(other), other);
}

#[test]
fn the_last_check_is_used_again_until_a_file_changes() {
    let (root, input) = project("again", &[("hero.cas", "module Hero {\n}\nend\n")]);
    let mut checker = Checker::default();
    assert_eq!(checker.as_it_is(&input, 1), None);
    checker.check_now(input.clone(), 1);
    assert!(checker.as_it_is(&input, 1).is_some());
    assert_eq!(checker.as_it_is(&input, 2), None, "the Library changed");
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(root.join("hero.cas"), "module Hera {\n}\nend\n").unwrap();
    assert_eq!(checker.as_it_is(&input, 1), None, "changed on disk");
    let _ = std::fs::remove_dir_all(root);
}

/// 300 files of code: what checking them takes, which Play no longer waits
/// for when nothing changed, and what making them ready does.
#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_playing_a_game_of_300_files_of_code() {
    let files: Vec<(String, String)> = (0..300)
        .map(|n| {
            let methods: String = (0..12)
                .map(|m| {
                    format!(
                        "    method int add{m}(int a) {{\n        int b: a * {m};\n        is b > 10? then {{ hp +: b; }}\n        return b + hp;\n    }}\n"
                    )
                })
                .collect();
            let text = format!("module M{n} {{\n    int hp: 3;\n{methods}}}\nend\n");
            (format!("m{n}.cas"), text)
        })
        .collect();
    let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (&**a, &**b)).collect();
    let (root, input) = project("scale-play", &files);
    let mut checker = Checker::default();
    let start = std::time::Instant::now();
    checker.check_now(input.clone(), 1);
    println!(
        "scale | checking 300 files | {:.0} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    assert!(checker.last.as_ref().unwrap().mistakes.is_empty());
    let ms = crate::scale_tests::time(5, || checker.as_it_is(&input, 1).unwrap());
    println!("scale | using the last check again | {ms:.1} ms");
    let _ = std::fs::remove_dir_all(root);
}
