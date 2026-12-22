use super::*;
use crate::editor::doc_tabs::Front;
use game::world::{Transform, World};

/// A throwaway project folder with `Slime.centity` (one entity) saved in
/// it, open in an editor as the document in front.
fn slime_open(name: &str) -> (Editor, std::path::PathBuf, EntityId) {
    let folder = std::env::temp_dir().join(format!("cas-code-page-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut world = World::default();
    let id = world.spawn("Slime", Transform::default());
    let path = folder.join("Slime.centity");
    crate::level_file::save(&path, &world).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.world = world;
    editor.history = game::history::History::new(&editor.world);
    editor.entity_file = true;
    editor.path = Some(path);
    (editor, folder, id)
}

#[test]
fn built_in_code_is_written_into_the_saved_entity_put_on_it_and_opened() {
    let (mut editor, folder, id) = slime_open("make");
    editor.make_built_in(id);
    let text = std::fs::read_to_string(folder.join("Slime.centity")).unwrap();
    let code = game::level::built_in(&text).unwrap().unwrap();
    assert!(code.contains("module Slime"));
    assert_eq!(
        game::level::read(&text).unwrap().len(),
        1,
        "its entity kept"
    );
    assert_eq!(editor.world.get(id).unwrap().code[0].module, "Slime");
    assert!(editor.front() == Front::Code);
    assert_eq!(editor.code_page.as_ref().unwrap().text, code);
    // Asking again opens what's there, and puts nothing on twice.
    editor.make_built_in(id);
    assert_eq!(editor.world.get(id).unwrap().code.len(), 1);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn typing_on_the_code_page_writes_the_file_and_saving_the_entity_keeps_it() {
    let (mut editor, folder, id) = slime_open("type");
    editor.make_built_in(id);
    let typed = "module Slime {\n    int hp: 3;\n}\nend\n";
    editor.code_page.as_mut().unwrap().text = typed.to_string();
    editor.write_built_in();
    let path = folder.join("Slime.centity");
    let read = |p: &std::path::Path| {
        game::level::built_in(&std::fs::read_to_string(p).unwrap())
            .unwrap()
            .unwrap()
    };
    assert_eq!(read(&path), typed);
    // The entity saved from its tab keeps the code the page wrote.
    editor.world.get_mut(id).unwrap().name = "Big slime".to_string();
    crate::level_file::save(&path, &editor.world).unwrap();
    assert_eq!(read(&path), typed);
    // And the game's code has it, named after the file.
    let checked = crate::code::check(&editor.code_input());
    let module = checked.module("Slime").unwrap();
    assert_eq!(module.file, "Slime.centity.cas");
    assert_eq!(module.fields[0].name, "hp");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_entity_not_saved_yet_can_t_have_built_in_code() {
    let mut editor = Editor::headless();
    editor.world = World::default();
    let id = editor.world.spawn("Slime", Transform::default());
    editor.entity_file = true;
    editor.make_built_in(id);
    assert!(editor.code_page.is_none());
    assert!(
        editor
            .message
            .as_deref()
            .unwrap()
            .contains("Save the entity first")
    );
}

#[test]
fn a_cas_file_opens_on_the_code_page_and_typing_writes_it_whole() {
    let (mut editor, folder, _) = slime_open("cas-file");
    std::fs::create_dir_all(folder.join("code")).unwrap();
    let path = folder.join("code").join("Walker.cas");
    std::fs::write(&path, "module Walker {\n}\nend\n").unwrap();
    editor.library.as_mut().unwrap().rescan();
    editor.open_code("code/Walker.cas");
    let page = editor.code_page.as_ref().expect("opened in the editor");
    assert!(editor.front() == Front::Code && !page.built_in());
    assert_eq!(page.name(), "Walker.cas");
    assert_eq!(page.text, "module Walker {\n}\nend\n");
    let typed = "module Walker {\n    float speed: 5;\n}\nend\n";
    editor.code_page.as_mut().unwrap().text = typed.to_string();
    editor.write_built_in();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), typed);
    assert!(
        !folder.join("code").join("Walker.cas.saving").exists(),
        "nothing left beside it"
    );
    // The game's code has the new field, and mistakes in this file name it.
    let checked = crate::code::check(&editor.code_input());
    assert_eq!(checked.module("Walker").unwrap().fields[0].name, "speed");
    assert_eq!(
        editor.code_page.as_ref().unwrap().shown().as_deref(),
        Some("code/Walker.cas")
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_code_file_that_cant_be_read_says_why_and_opens_nothing() {
    let (mut editor, folder, _) = slime_open("missing");
    editor.open_code("Gone.cas");
    assert!(editor.code_page.is_none());
    assert!(
        editor
            .message
            .as_deref()
            .unwrap()
            .starts_with("Couldn't open Gone.cas")
    );
    let _ = std::fs::remove_dir_all(&folder);
}
