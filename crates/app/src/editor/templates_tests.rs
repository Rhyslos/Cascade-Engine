use super::*;
use crate::editor::Editor;
use crate::editor::new_files::NewFile;

/// A new project in a folder of its own, open in an editor.
fn project_open(name: &str) -> (Editor, std::path::PathBuf) {
    let inside = std::env::temp_dir().join(format!("cas-templates-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let project = crate::project::create(&inside, "Game").unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&project.root));
    editor.project = Some(project);
    (editor, inside)
}

/// The saved entity `stem.centity` in the editor's project: its entities
/// and its built-in code.
fn read_made(editor: &Editor, stem: &str) -> (World, Option<String>) {
    let path = editor
        .library
        .as_ref()
        .unwrap()
        .root()
        .join(format!("{stem}.centity"));
    let text = std::fs::read_to_string(path).unwrap();
    (
        game::level::read(&text).unwrap(),
        game::level::built_in(&text).unwrap(),
    )
}

#[test]
fn every_template_makes_a_saved_entity_whose_code_checks_out() {
    let (mut editor, inside) = project_open("all");
    for template in Template::ALL {
        let stem = template.label();
        editor.new_entity_file(stem, template);
        let (world, code) = read_made(&editor, stem);
        let tops: Vec<_> = world.iter().filter(|(_, e)| e.parent().is_none()).collect();
        assert_eq!(tops.len(), 1, "{stem}: one entity at the top");
        let top = tops[0].1;
        assert_eq!(top.name, stem);
        let module = crate::code::module_name(stem);
        match template.code(&module) {
            Some(written) => {
                assert_eq!(code.as_deref(), Some(written.as_str()), "{stem}");
                assert_eq!(top.code[0].module, module, "{stem}: its code on it");
            }
            None => assert!(code.is_none() && top.code.is_empty(), "{stem}"),
        }
    }
    // Every template's code together, as one game.
    let checked = crate::code::check(&editor.code_input());
    assert!(checked.mistakes.is_empty(), "{:?}", checked.mistakes);
    for template in Template::ALL {
        for name in template.modules(&crate::code::module_name(template.label())) {
            let found = checked.modules.iter().any(|m| m.name == name)
                || checked.singles.iter().any(|m| m.name == name);
            assert!(found, "{name} is in the game's code");
        }
    }
    let _ = std::fs::remove_dir_all(&inside);
}

#[test]
fn templates_that_look_for_the_player_add_its_tag_once() {
    let (mut editor, inside) = project_open("tag");
    editor.new_entity_file("Box", Template::Empty);
    assert!(editor.project_tags().is_empty());
    editor.new_entity_file("Coin", Template::Coin);
    editor.new_entity_file("Hero", Template::PlatformerPlayer);
    assert_eq!(editor.project_tags(), vec![PLAYER_TAG.to_string()]);
    let (world, _) = read_made(&editor, "Hero");
    let hero = world.iter().find(|(_, e)| e.name == "Hero").unwrap().1;
    assert_eq!(hero.tags, vec![PLAYER_TAG.to_string()]);
    let _ = std::fs::remove_dir_all(&inside);
}

#[test]
fn the_platformer_player_has_a_camera_following_it() {
    let world = Template::PlatformerPlayer.world("Hero", "Hero");
    let (hero, entity) = world.iter().find(|(_, e)| e.name == "Hero").unwrap();
    assert!(entity.character.is_some() && entity.collider.is_some() && entity.look.is_some());
    let camera = world.get(entity.children()[0]).unwrap();
    let camera = camera.camera.as_deref().unwrap();
    assert!(camera.active);
    assert_eq!(camera.follows, Some(hero));
}

#[test]
fn the_moving_platform_follows_a_path_beside_it_and_carries() {
    let world = Template::MovingPlatform.world("Lift", "Lift");
    let (_, top) = world.iter().find(|(_, e)| e.name == "Lift").unwrap();
    let [path, platform] = top.children() else {
        panic!("a path and a platform under it");
    };
    assert!(world.get(*path).unwrap().path.is_some());
    let platform = world.get(*platform).unwrap();
    assert_eq!(platform.follows.as_deref().unwrap().path, Some(*path));
    assert!(platform.collider.as_ref().unwrap().carries);
}

#[test]
fn a_name_whose_code_would_clash_with_the_game_s_is_refused() {
    let (mut editor, inside) = project_open("clash");
    editor.new_entity_file("Coin", Template::Coin);
    editor.code.last = Some(crate::code::check(&editor.code_input()));
    assert!(editor.template_clash(Template::Coin, "Coin").is_some());
    assert!(editor.template_clash(Template::Coin, "Gem").is_none());
    // An empty entity has no code to clash.
    assert!(editor.template_clash(Template::Empty, "Coin").is_none());
    let _ = std::fs::remove_dir_all(&inside);
}

#[test]
fn every_way_of_making_an_entity_asks_with_a_project_open() {
    let (mut editor, inside) = project_open("ask");
    editor.ask_new_entity();
    let naming = editor.library_panel.naming.as_ref().unwrap();
    assert_eq!(naming.new, NewFile::Entity);
    assert_eq!(naming.template, Template::Empty);
    // Without a project, a new tab as before.
    let mut alone = Editor::headless();
    alone.ask_new_entity();
    assert!(alone.library_panel.naming.is_none());
    assert!(alone.entity_file);
    let _ = std::fs::remove_dir_all(&inside);
}

#[test]
fn a_level_with_a_copy_of_every_template_plays_without_a_mistake() {
    let (mut editor, inside) = project_open("play");
    for template in Template::ALL {
        editor.new_entity_file(template.label(), template);
    }
    let main = editor.project.as_ref().unwrap().main_level();
    editor.open(main, false);
    let library = editor.library.as_mut().unwrap();
    library.rescan();
    let placed: Vec<_> = Template::ALL
        .iter()
        .enumerate()
        .map(|(n, template)| {
            let entry = library
                .at(&format!("{}.centity", template.label()))
                .unwrap();
            let dragged = crate::editor::library_panel::Dragged {
                id: entry.id.clone(),
                name: template.label().to_string(),
                kind: crate::library::Kind::Entity,
                path: entry.path.clone(),
            };
            (dragged, [n as f32 * 4.0, 0.0])
        })
        .collect();
    for (dragged, at) in &placed {
        editor.place_copy(dragged, *at);
    }
    // Ground under them all.
    let ground = editor.world.spawn("Ground", Transform::at([14.0, -0.5]));
    editor.world.get_mut(ground).unwrap().collider =
        Some(Collider::solid(game::colliders::Shape::Box {
            size: [40.0, 1.0],
            offset: [0.0, 0.0],
        }));
    let copies = editor
        .world
        .iter()
        .filter(|(_, e)| e.link.is_some())
        .count();
    assert_eq!(copies, Template::ALL.len());
    editor.console.echo();
    editor.play();
    assert!(
        editor.game.is_some(),
        "the game started: {:?}",
        editor.message
    );
    let where_is = |editor: &Editor, name: &str| {
        let (id, _) = editor.world.iter().find(|(_, e)| e.name == name).unwrap();
        editor.world.world_transform(id).unwrap().position
    };
    let enemy_was = where_is(&editor, "Walking enemy");
    let platform_was = where_is(&editor, "Platform");
    let mut troubles = Vec::new();
    for tick in 1..=180 {
        assert!(editor.run_tick(tick), "game code stopped on tick {tick}");
        editor.take_printed();
        troubles.extend(
            editor
                .console
                .take_heard()
                .into_iter()
                .filter(|(level, _)| *level != crate::editor::console::Level::Info),
        );
    }
    assert!(troubles.is_empty(), "{troubles:?}");
    assert_ne!(
        where_is(&editor, "Walking enemy")[0],
        enemy_was[0],
        "the enemy walks"
    );
    assert_ne!(
        where_is(&editor, "Platform")[0],
        platform_was[0],
        "the platform moves"
    );
    let _ = std::fs::remove_dir_all(&inside);
}
