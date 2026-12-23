use super::*;

fn none(_: &str) -> bool {
    false
}

#[test]
fn a_name_says_what_it_makes_or_why_it_cant() {
    assert_eq!(
        check_name(NewFile::Code, "crop field", &none),
        Ok("Makes crop field.cas, with the module CropField.".to_string())
    );
    assert_eq!(
        check_name(NewFile::Table, "Seeds", &none),
        Ok("Makes Seeds.ctable.".to_string())
    );
    assert_eq!(
        check_name(NewFile::Folder, "art", &none),
        Ok("Makes the folder art.".to_string())
    );
    assert_eq!(
        check_name(NewFile::Code, "  ", &none),
        Err("Give it a name.".to_string())
    );
    assert!(check_name(NewFile::Code, "a/b", &none).is_err());
    assert!(check_name(NewFile::Code, ".hidden", &none).is_err());
    assert!(check_name(NewFile::Code, &"a".repeat(65), &none).is_err());
    // A code file's module is named after it, so it starts with a letter.
    assert!(
        check_name(NewFile::Code, "2nd", &none)
            .unwrap_err()
            .contains("letter")
    );
    // Screens and conversations are named in game code.
    assert!(
        check_name(NewFile::Conversation, "Old Tom", &none)
            .unwrap_err()
            .contains("Conversation.")
    );
    assert!(check_name(NewFile::Conversation, "OldTom", &none).is_ok());
    // One already there.
    let taken = |file: &str| file == "Crops.cas";
    assert_eq!(
        check_name(NewFile::Code, "Crops", &taken),
        Err("There's already Crops.cas here.".to_string())
    );
    assert!(check_name(NewFile::Table, "Crops", &taken).is_ok());
}

#[test]
fn every_kind_has_its_ending_and_its_own_icon() {
    use crate::ui::icons::Icon;
    let icons: Vec<Icon> = NewFile::ALL
        .iter()
        .map(|n| super::super::library_panel::kind_icon(n.kind()))
        .collect();
    for (n, icon) in icons.iter().enumerate() {
        assert!(
            !icons[..n].contains(icon),
            "{:?} shares its icon",
            NewFile::ALL[n]
        );
        assert_ne!(
            *icon,
            Icon::TextFile,
            "{:?} has the plain file icon",
            NewFile::ALL[n]
        );
    }
    assert_eq!(NewFile::Folder.ending(), "");
    assert_eq!(NewFile::Code.ending(), ".cas");
}

#[test]
fn the_name_window_takes_what_s_typed_and_enter_makes_it() {
    use crate::ui::icons::Icon;
    use crate::ui::test_window::{self, Window};
    use eframe::egui::{Color32, Event};
    let mut window = Window::new();
    let mut typed = "Code".to_string();
    let mut answer = NameAnswer::Typing;
    let ask = |window: &mut Window,
               typed: &mut String,
               first: bool,
               why: Option<&str>,
               events: Vec<Event>| {
        let mut said = NameAnswer::Typing;
        window.frame(events, |ui| {
            said = widgets::name_dialog(
                ui.ctx(),
                "test name",
                Icon::CodeFile,
                Color32::WHITE,
                "New code file",
                typed,
                first,
                "Makes it.",
                why,
            );
        });
        said
    };
    ask(&mut window, &mut typed, true, None, vec![]);
    // Its name is all chosen at first: typing replaces it.
    ask(
        &mut window,
        &mut typed,
        false,
        None,
        vec![Event::Text("Crops".into())],
    );
    assert_eq!(typed, "Crops");
    // Enter, with nothing wrong, makes it.
    for _ in 0..2 {
        let said = ask(
            &mut window,
            &mut typed,
            false,
            None,
            test_window::key(eframe::egui::Key::Enter),
        );
        if said != NameAnswer::Typing {
            answer = said;
            break;
        }
    }
    assert_eq!(answer, NameAnswer::Make);
    // Escape leaves it.
    let mut window = Window::new();
    ask(
        &mut window,
        &mut typed,
        true,
        Some("Give it a name."),
        vec![],
    );
    let said = ask(
        &mut window,
        &mut typed,
        false,
        Some("Give it a name."),
        test_window::key(eframe::egui::Key::Escape),
    );
    assert_eq!(said, NameAnswer::Cancel);
    // Keys typed as it opens start the name, and typing goes on after them.
    let mut window = Window::new();
    let mut typed = "Code".to_string();
    ask(
        &mut window,
        &mut typed,
        true,
        None,
        vec![Event::Text("Wal".into())],
    );
    assert_eq!(typed, "Wal");
    ask(
        &mut window,
        &mut typed,
        false,
        None,
        vec![Event::Text("ker".into())],
    );
    assert_eq!(typed, "Walker");
}

#[test]
fn a_new_code_file_asked_for_by_an_entity_is_named_then_put_on_it() {
    let folder = std::env::temp_dir().join(format!("cas-new-code-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    let id = editor
        .world
        .spawn("Slime", game::world::Transform::default());
    editor.ask_code_for(NewFile::Code, CodeFor::Entity(id));
    let naming = editor.library_panel.naming.as_ref().unwrap();
    assert_eq!(naming.typed, "Slime", "named after the entity");
    let stem = "Slime walk";
    let code_for = editor.library_panel.naming.as_ref().unwrap().code_for;
    editor.make_new(NewFile::Code, stem, code_for, Template::Empty);
    assert!(folder.join("Slime walk.cas").exists());
    let module = crate::code::module_name(stem);
    let code = &editor.world.get(id).unwrap().code;
    assert_eq!(code.len(), 1);
    assert_eq!(code[0].module, module);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn new_code_for_the_level_goes_on_it_and_for_the_game_is_a_single_module() {
    let folder = std::env::temp_dir().join(format!("cas-new-level-code-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.world = game::world::World::default();
    editor.history = game::history::History::new(&editor.world);
    editor.make_new(NewFile::Code, "Day night", CodeFor::Level, Template::Empty);
    assert_eq!(editor.world.level_code[0].module, "DayNight");
    editor.add_level_code("DayNight");
    assert_eq!(editor.world.level_code.len(), 1, "one of each");
    editor.history.undo(&mut editor.world);
    assert!(editor.world.level_code.is_empty());
    editor.make_new(NewFile::Code, "Score", CodeFor::Game, Template::Empty);
    let text = std::fs::read_to_string(folder.join("Score.cas")).unwrap();
    assert!(text.contains("single module Score"));
    assert!(
        editor.world.level_code.is_empty(),
        "game code goes on nothing"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_new_level_opens_on_its_tab_and_save_as_makes_a_level_of_its_own() {
    let inside = std::env::temp_dir().join(format!("cas-new-level-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let project = crate::project::create(&inside, "Game").unwrap();
    let root = project.root.clone();
    let main = project.main_level();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&root));
    editor.project = Some(project);
    editor.open_in_tab(main.clone());
    // A tile map in the first level, kept in a file of its own.
    let map_owner = editor
        .world
        .spawn("Floor", game::world::Transform::default());
    let mut map = game::tiles::TileMap::new("", [16, 16]);
    map.file = "some-map-file".to_string();
    editor.world.get_mut(map_owner).unwrap().tiles = Some(Box::new(map));
    // Save as: a new file in the Library's folder, the editor on it, and
    // its tile maps its own.
    let stem = main.file_stem().unwrap().to_string_lossy().into_owned();
    editor.ask_save_as(&stem);
    let naming = editor.library_panel.naming.clone().unwrap();
    assert_eq!(naming.new, NewFile::LevelAs);
    assert_eq!(naming.typed, format!("{stem} 2"), "a free name");
    editor.save_as_named(NewFile::LevelAs, "Cave");
    assert!(root.join("Cave.clevel").exists());
    assert_eq!(
        editor.path.as_deref(),
        Some(root.join("Cave.clevel").as_path())
    );
    let kept = editor
        .world
        .get(map_owner)
        .unwrap()
        .tiles
        .as_deref()
        .unwrap();
    assert!(kept.file.is_empty(), "the copy's tile map is its own");
    // New level: an empty level file, open on a tab.
    editor.new_level_file("Room 2");
    assert!(root.join("Room 2.clevel").exists());
    assert_eq!(
        editor.path.as_deref(),
        Some(root.join("Room 2.clevel").as_path())
    );
    assert_eq!(editor.world.len(), 0);
    let _ = std::fs::remove_dir_all(&inside);
}

#[test]
fn a_new_file_goes_in_its_kind_s_folder_unless_the_library_chose_one() {
    let folder = std::env::temp_dir().join(format!("cas-new-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("Code")).unwrap();
    std::fs::create_dir_all(folder.join("art")).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    // The Library shows the art folder, but code goes in the code's.
    editor.library_panel.folder = "art".to_string();
    let id = editor
        .world
        .spawn("Knight", game::world::Transform::default());
    editor.ask_code_for(NewFile::Code, CodeFor::Entity(id));
    assert_eq!(editor.library_panel.naming.as_ref().unwrap().folder, "Code");
    // A kind with no folder of its own goes in the project's top folder.
    editor.ask_name(NewFile::Screen);
    assert_eq!(editor.library_panel.naming.as_ref().unwrap().folder, "");
    // Asked for in the Library, it goes where the Library shows.
    editor.ask_name_in(NewFile::Screen, "art".to_string(), "Screen");
    let naming = editor.library_panel.naming.clone().unwrap();
    assert_eq!(naming.folder, "art");
    editor.making_in = Some(naming.folder.clone());
    editor.make_new(NewFile::Screen, "Hud", CodeFor::Library, Template::Empty);
    editor.making_in = None;
    assert!(folder.join("art").join("Hud.cscreen").exists());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn create_entity_s_template_makes_its_file_and_places_a_copy_in_the_view() {
    let folder = std::env::temp_dir().join(format!("cas-place-template-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("entities")).unwrap();
    let mut editor = Editor::headless();
    editor.world = game::World::default();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.ask_entity_to_place(Template::Coin);
    let naming = editor.library_panel.naming.take().unwrap();
    assert!(naming.place);
    assert_eq!(naming.template, Template::Coin);
    assert_eq!(naming.folder, "entities", "in the entities' folder");
    editor.making_in = Some(naming.folder.clone());
    editor.place_new_entity(&naming.typed, naming.template);
    editor.making_in = None;
    assert!(
        folder
            .join("entities")
            .join(format!("{}.centity", naming.typed))
            .exists()
    );
    // A copy linked to its file, picked, the level still open.
    let picked = editor.selection.ids().to_vec();
    assert_eq!(picked.len(), 1);
    assert!(editor.world.get(picked[0]).unwrap().link.is_some());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn create_sprite_makes_a_sprite_file_and_places_a_copy_in_the_view() {
    let folder = std::env::temp_dir().join(format!("cas-place-sprite-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("sprites")).unwrap();
    let mut editor = Editor::headless();
    editor.world = game::World::default();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.ask_sprite_to_place();
    let naming = editor.library_panel.naming.take().unwrap();
    assert!(naming.place);
    assert_eq!(naming.new, NewFile::Sprite);
    assert_eq!(naming.folder, "sprites", "in the sprites' folder");
    editor.making_in = Some(naming.folder.clone());
    editor.place_new_sprite(&naming.typed);
    editor.making_in = None;
    let file = folder
        .join("sprites")
        .join(format!("{}.csprite", naming.typed));
    assert!(file.exists());
    // It's a saved entity, listed as a sprite, its one entity seen.
    let entry = editor
        .library
        .as_ref()
        .unwrap()
        .at(&format!("sprites/{}.csprite", naming.typed))
        .cloned()
        .unwrap();
    assert_eq!(entry.kind, crate::library::Kind::Sprite);
    assert!(entry.kind.is_entity() && entry.id.is_some());
    let saved = crate::level_file::read(&file).unwrap();
    assert!(saved.iter().all(|(_, e)| e.look.is_some()));
    let picked = editor.selection.ids().to_vec();
    assert_eq!(picked.len(), 1);
    assert!(editor.world.get(picked[0]).unwrap().link.is_some());
    // Saved under a new name, it stays a sprite.
    editor.path = Some(file.clone());
    editor.entity_file = true;
    assert_eq!(editor.entity_ending(), "csprite");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_picture_s_create_sprite_shows_that_picture_named_after_it() {
    let folder = std::env::temp_dir().join(format!("cas-sprite-of-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("art")).unwrap();
    image::RgbaImage::new(8, 8)
        .save(folder.join("art").join("town hall.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    let picture = editor
        .library
        .as_ref()
        .unwrap()
        .at("art/town hall.png")
        .and_then(|e| e.id)
        .unwrap();
    editor.new_sprite_of("art/town hall.png");
    editor.new_sprite_of("art/town hall.png");
    let sprites: Vec<String> = editor
        .library
        .as_ref()
        .unwrap()
        .entries()
        .iter()
        .filter(|e| e.kind == crate::library::Kind::Sprite)
        .map(|e| e.path.clone())
        .collect();
    assert_eq!(sprites.len(), 2, "{sprites:?}");
    assert!(sprites.iter().all(|p| !p.contains(' ')), "{sprites:?}");
    let saved = crate::level_file::read(&folder.join(&sprites[0])).unwrap();
    let (_, entity) = saved.iter().next().unwrap();
    assert_eq!(entity.look.as_ref().unwrap().picture, picture.as_str());
    let _ = std::fs::remove_dir_all(&folder);
}
