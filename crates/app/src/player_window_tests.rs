use super::*;

#[test]
fn the_window_opens_as_the_project_says() {
    let folder = std::env::temp_dir().join(format!("cas-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let mut file = crate::project::create(&folder, "Farm")
        .expect("a project")
        .file;
    let _ = std::fs::remove_dir_all(&folder);
    file.game.resolution = [320, 180];
    file.game.window_times = 3;
    file.game.resizable = false;
    let shown = viewport(&file, false);
    assert_eq!(shown.inner_size, Some(egui::vec2(960.0, 540.0)));
    assert_eq!(shown.resizable, Some(false));
    assert_eq!(shown.title.as_deref(), Some("Farm"));
}
