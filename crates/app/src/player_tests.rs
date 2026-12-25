use super::*;

fn reads(args: &[&str]) -> Result<Asked, String> {
    read(args.iter().map(OsString::from))
}

#[test]
fn the_arguments_read_back() {
    let farm = PathBuf::from("Farm");
    let mut asked = Asked {
        project: farm,
        ..Asked::default()
    };
    assert_eq!(reads(&["Farm"]), Ok(asked.clone()));
    asked.level = Some("levels/cave.clevel".to_string());
    let level = ["Farm", "--level", "levels\\cave.clevel"];
    assert_eq!(reads(&level), Ok(asked.clone()));
    asked.graphics = Some(graphics::Mode::OpenGl);
    let mode = [&level[..], &["--graphics", "opengl"]].concat();
    assert_eq!(reads(&mode), Ok(asked));
}

#[test]
fn what_it_cant_read_says_why() {
    assert!(reads(&[]).unwrap_err().contains("a game to play"));
    assert!(
        reads(&["Farm", "Barn"])
            .unwrap_err()
            .contains("one project")
    );
    let wrong = reads(&["Farm", "--graphics", "best"]).unwrap_err();
    assert!(wrong.contains("directx-12, vulkan"), "{wrong}");
    assert!(reads(&["Farm", "--level"]).unwrap_err().contains("--level"));
    assert!(reads(&["Farm", "--loud"]).unwrap_err().contains("--loud"));
}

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
    let shown = viewport(&file);
    assert_eq!(shown.inner_size, Some(egui::vec2(960.0, 540.0)));
    assert_eq!(shown.resizable, Some(false));
    assert_eq!(shown.title.as_deref(), Some("Farm"));
}
