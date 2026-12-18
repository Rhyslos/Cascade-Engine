use super::*;

#[test]
fn a_tab_is_named_after_its_file_or_what_it_is() {
    let level = PathBuf::from("levels/meadow.clevel");
    let slime = PathBuf::from("slime.centity");
    assert_eq!(name_of(Some(&level), false), "meadow");
    assert_eq!(name_of(Some(&slime), true), "slime");
    assert_eq!(name_of(None, false), super::super::UNSAVED_NAME);
    assert_eq!(name_of(None, true), super::super::UNSAVED_ENTITY);
}

#[test]
fn closing_a_tab_brings_the_next_one_forward_or_the_one_before_the_last() {
    assert_eq!(next_front(0, 3), 1);
    assert_eq!(next_front(1, 3), 2);
    assert_eq!(next_front(2, 3), 1);
    assert_eq!(next_front(1, 2), 0);
}

#[test]
fn another_project_opens_in_place_of_this_one() {
    let inside = std::env::temp_dir().join(format!("cas-switch-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let farm = crate::project::create(&inside, "Farm").unwrap();
    let arena = crate::project::create(&inside, "Arena").unwrap();
    let mut editor = Editor::headless();
    editor.open_project(&farm.root).unwrap();
    editor.leave(crate::editor::unsaved::Leaving::Project(arena.root.clone()));
    assert_eq!(editor.project.as_ref().unwrap().file.name, "Arena");
    assert_eq!(editor.message.as_deref(), Some("Opened Arena"));
    let _ = std::fs::remove_dir_all(&inside);
}
