use super::*;
use game::world::{Transform, World};

/// A throwaway project folder with `Slime.entity` (one entity) saved in
/// it, open in an editor as the document in front.
fn slime_open(name: &str) -> (Editor, std::path::PathBuf, EntityId) {
    let folder = std::env::temp_dir().join(format!("cas-code-page-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut world = World::default();
    let id = world.spawn("Slime", Transform::default());
    let path = folder.join("Slime.entity");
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
    let text = std::fs::read_to_string(folder.join("Slime.entity")).unwrap();
    let code = game::level::built_in(&text).unwrap().unwrap();
    assert!(code.contains("module Slime"));
    assert_eq!(
        game::level::read(&text).unwrap().len(),
        1,
        "its entity kept"
    );
    assert_eq!(editor.world.get(id).unwrap().code[0].module, "Slime");
    assert!(editor.front_code);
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
    let path = folder.join("Slime.entity");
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
    assert_eq!(module.file, "Slime.entity.cas");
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
