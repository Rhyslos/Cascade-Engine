use super::*;

fn reads(args: &[&str]) -> Result<Asked, String> {
    read(args.iter().map(OsString::from))
}

#[test]
fn the_arguments_read_back() {
    let farm = PathBuf::from("Farm");
    let mut asked = Asked {
        project: farm,
        level: None,
    };
    assert_eq!(reads(&["Farm"]), Ok(asked.clone()));
    asked.level = Some("levels/cave.clevel".to_string());
    assert_eq!(
        reads(&["Farm", "--level", "levels\\cave.clevel"]),
        Ok(asked)
    );
}

#[test]
fn what_it_cant_read_says_why() {
    assert!(reads(&[]).unwrap_err().contains("a game to play"));
    assert!(
        reads(&["Farm", "Barn"])
            .unwrap_err()
            .contains("one project")
    );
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
    let shown = window(&file).viewport;
    assert_eq!(shown.inner_size, Some(egui::vec2(960.0, 540.0)));
    assert_eq!(shown.resizable, Some(false));
    assert_eq!(shown.title.as_deref(), Some("Farm"));
}
