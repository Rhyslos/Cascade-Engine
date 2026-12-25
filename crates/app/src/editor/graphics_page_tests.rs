use super::*;
use crate::ui::test_window::{Window, click};
use Mode::{Compatibility, DirectX12, OpenGl, Vulkan};

#[test]
fn a_mode_chosen_twice_changes_places() {
    let order = [DirectX12, Vulkan, OpenGl];
    assert_eq!(with(&order, 0, Some(OpenGl)), [OpenGl, Vulkan, DirectX12]);
    assert_eq!(with(&order, 1, None), [DirectX12, OpenGl]);
    assert_eq!(with(&[Vulkan], 1, Some(OpenGl)), [Vulkan, OpenGl]);
    assert_eq!(with(&[Vulkan], 1, Some(Vulkan)), [Vulkan]);
    assert_eq!(places(&[Compatibility, OpenGl]), [Some(OpenGl), None, None]);
}

#[test]
fn the_settings_change_from_the_page_and_are_kept() {
    let inside = std::env::temp_dir().join(format!("cas-graphics-page-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create(&inside, "Game").unwrap().root;
    let mut editor = Editor::headless();
    editor.open_project(&root).unwrap();
    let mut window = Window::high(1200.0);
    let mut draw = |ui: &mut Ui| {
        editor.graphics_rows(ui);
        editor.keep_project_settled(ui);
    };
    for name in ["Graphics: Choose…", "Vertical sync: Quick"] {
        // What a click changed is laid out before the next is aimed.
        window.frame(vec![], &mut draw);
        let at = window.find(name).center();
        click(&mut window, at, &mut draw);
    }
    let kept = crate::project::open(&root).unwrap().file.graphics;
    assert_eq!(kept.order, [DirectX12, Vulkan, OpenGl]);
    assert_eq!(kept.vsync, Vsync::Quick);
    let _ = std::fs::remove_dir_all(inside);
}
