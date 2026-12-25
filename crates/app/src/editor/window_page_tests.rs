use super::*;
use crate::ui::test_window::{Window, click};
use std::path::PathBuf;

fn game(name: &str) -> (PathBuf, Editor) {
    let inside = std::env::temp_dir().join(format!("cas-window-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create(&inside, "Game").unwrap().root;
    let mut editor = Editor::headless();
    editor.open_project(&root).unwrap();
    (root, editor)
}

#[test]
fn the_window_s_settings_change_from_the_page_and_are_kept() {
    let (root, mut editor) = game("page");
    let mut window = Window::high(1200.0);
    let mut draw = |ui: &mut Ui| {
        editor.window_rows(ui);
        editor.keep_project_settled(ui);
    };
    for name in ["Alt + Enter", "One copy at a time", "When away: Pauses"] {
        window.frame(vec![], &mut draw);
        let at = window.find(name).center();
        click(&mut window, at, &mut draw);
    }
    let kept = crate::project::open(&root).unwrap().file.window;
    assert!(!kept.alt_enter);
    assert!(kept.one_copy);
    assert_eq!(kept.away, Away::Pauses);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn the_starting_page_shows_what_s_gone_and_changes_nothing_by_itself() {
    let (root, mut editor) = game("starting");
    let project = editor.project.as_mut().unwrap();
    project.file.window.picture = "00000000000000000000000000000000".into();
    project.file.main = "gone.clevel".into();
    let was = project.file.clone();
    let mut window = Window::high(1200.0);
    let mut draw = |ui: &mut Ui| editor.starting_rows(ui);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    window.find("First level");
    window.find("Picture while it loads");
    let now = &editor.project.as_ref().unwrap().file;
    assert_eq!((&now.main, &now.window), (&was.main, &was.window));
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn the_first_level_is_still_it_under_another_name_and_in_another_folder() {
    let (root, mut editor) = game("renamed");
    let main = editor.project.as_ref().unwrap().file.main.clone();
    let kept = || crate::project::open(&root).unwrap();
    let now = editor.rename_file(&main, "village.clevel").unwrap();
    assert_eq!(kept().file.main, now);
    let library = editor.library.as_mut().unwrap();
    library.new_folder("", "levels").unwrap();
    editor.move_file(&now, "levels");
    assert_eq!(kept().file.main, "levels/village.clevel");
    editor.rename_file("levels", "places").unwrap();
    assert!(kept().main_level().is_file(), "{}", kept().file.main);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}

#[test]
fn a_game_left_goes_on_goes_quiet_or_waits() {
    let (root, mut editor) = game("away");
    editor.play();
    for (away, waits) in [
        (Away::GoesOn, false),
        (Away::GoesQuiet, false),
        (Away::Pauses, true),
    ] {
        editor.project.as_mut().unwrap().file.window.away = away;
        assert_eq!(editor.keep_away(true), waits, "{away:?}");
        assert_eq!(editor.waits_for_its_window(), waits);
        assert!(!editor.keep_away(false), "back in front");
        assert!(!editor.waits_for_its_window());
    }
    editor.stop();
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
