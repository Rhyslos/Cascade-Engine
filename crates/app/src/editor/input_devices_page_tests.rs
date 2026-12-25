use super::*;
use crate::ui::test_window::{Window, click};

#[test]
fn the_gamepad_s_and_the_mouse_s_settings_are_kept() {
    let inside = std::env::temp_dir().join(format!("cas-devices-page-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create(&inside, "Game").unwrap().root;
    let mut editor = Editor::headless();
    editor.open_project(&root).unwrap();
    let mut window = Window::high(1400.0);
    let mut draw = |ui: &mut Ui| {
        editor.gamepad_rows(ui);
        editor.mouse_rows(ui);
        editor.keep_project_settled(ui);
    };
    for name in [
        "Rumble",
        "Heard when away",
        "Its picture points with: Middle",
        "Keep it inside the window",
    ] {
        window.frame(vec![], &mut draw);
        let at = window.find(name).center();
        click(&mut window, at, &mut draw);
    }
    let kept = crate::project::open(&root).unwrap().file;
    assert!(!kept.gamepad.rumble);
    assert!(kept.gamepad.heard_away);
    assert!(kept.mouse.middle);
    assert!(!kept.mouse.keep_inside);
    assert_eq!(
        kept.mouse.pointer,
        Pointer::Own,
        "nothing changed by itself"
    );
    assert!(!editor.hears_gamepad_away(), "never in the editor");
    let _ = std::fs::remove_dir_all(inside);
}
