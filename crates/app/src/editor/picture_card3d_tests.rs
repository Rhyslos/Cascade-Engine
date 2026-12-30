use super::*;
use crate::editor::Editor;
use crate::ui::test_window::{Window, click};

/// A new 3D project's level, open, in a folder of its own.
fn yard(name: &str) -> (Editor, std::path::PathBuf) {
    let base = std::env::temp_dir().join(format!("cas-looks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let project = crate::project::create_in(&base, "Yard", true).unwrap();
    let mut editor = Editor::headless();
    editor.open_project(&project.root).unwrap();
    editor.keep_looks();
    (editor, base)
}

fn glow(editor: &Editor) -> Option<f32> {
    editor.world.look_now().map(|look| look.glow)
}

#[test]
fn a_ready_made_look_becomes_the_projects_and_is_changed_on_the_card() {
    let (mut editor, base) = yard("card");
    assert_eq!(glow(&editor), None);
    let mut window = Window::new();
    window.frame(vec![], |ui| editor.picture_card3(ui));
    let list = window.find("Look").center();
    click(&mut window, list, &mut |ui| editor.picture_card3(ui));
    window.frame(vec![], |ui| editor.picture_card3(ui));
    let ready = window.find("LitWindows").center();
    click(&mut window, ready, &mut |ui| editor.picture_card3(ui));
    window.frame(vec![], |ui| editor.picture_card3(ui));
    assert_eq!(glow(&editor), Some(1.15));
    assert_eq!(editor.world.look_name(), Some("LitWindows"));
    let file = base.join("Yard/looks/LitWindows.clook");
    assert!(file.exists());

    let settles = editor.world.look_now().unwrap().settles;
    let stays = window.find("Brightness: Stays").center();
    click(&mut window, stays, &mut |ui| editor.picture_card3(ui));
    window.frame(vec![], |ui| editor.picture_card3(ui));
    assert!(settles && !editor.world.look_now().unwrap().settles);
    editor.step(true);
    assert!(editor.world.look_now().unwrap().settles);
    editor.step(true);
    assert_eq!(glow(&editor), None);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn saving_the_level_saves_its_look_and_every_level_with_it_follows() {
    let (mut editor, base) = yard("saved");
    let path = editor.path.clone().unwrap();
    editor.new_look_file("Dusk");
    let was = editor.world.level_look().unwrap();
    let now = LookFile { glow: 2.5, ..was };
    editor.change_look(was, now);
    editor.commit("Change the level's look");
    assert!(editor.save(path.clone()));
    assert_eq!(editor.looks_now().iter().next().unwrap().look, now);

    // Undone after it was saved, it's as it was before, and saved so.
    editor.step(true);
    assert_eq!(glow(&editor), Some(was.glow));
    assert!(editor.save(path.clone()));
    assert_eq!(editor.looks_now().iter().next().unwrap().look, was);
    let read = crate::level_file::read(&path).unwrap();
    assert_eq!(
        read.look,
        editor.world.look.clone().map(|own| LevelLook {
            changed: None,
            ..own
        })
    );

    // Its file changed elsewhere is how it is.
    let file = editor.library.as_ref().unwrap().root().join("Dusk.clook");
    std::fs::write(&file, look_files::write(&LookFile { glow: 0.125, ..was })).unwrap();
    editor.library.as_mut().unwrap().rescan();
    editor.keep_looks();
    assert_eq!(glow(&editor), Some(0.125));
    let _ = std::fs::remove_dir_all(&base);
}
