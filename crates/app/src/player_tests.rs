use super::*;

fn reads(args: &[&str]) -> Result<Asked, String> {
    read(args.iter().map(OsString::from), None)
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
    assert_eq!(reads(&mode), Ok(asked.clone()));
    asked.beside = true;
    asked.quietly = true;
    assert_eq!(read(arguments(&asked), None), Ok(asked));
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
fn a_crash_is_said_kindly_and_who_to_tell() {
    let mut about = About::default();
    let words = sorry_words("Farm", &about, true);
    assert!(
        words.contains("helps whoever made it put it right"),
        "{words}"
    );
    about.studio = "Small Fox".into();
    about.website = "fox.example".into();
    let words = sorry_words("Farm", &about, true);
    assert!(
        words.contains("helps Small Fox (fox.example) put"),
        "{words}"
    );
    let words = sorry_words("Farm", &about, false);
    assert!(!words.contains("report"), "there's none: {words}");
}

#[test]
fn with_no_game_asked_for_it_plays_the_one_beside_it() {
    let beside = Some(PathBuf::from("Farm.cpack"));
    let asked = read([OsString::from("--quietly")], beside.clone()).unwrap();
    assert!(asked.is_beside && asked.quietly);
    assert_eq!(Some(asked.project), beside);
    let asked = read([OsString::from("Barn")], beside).unwrap();
    assert!(!asked.is_beside);
    assert_eq!(asked.project, PathBuf::from("Barn"));
}
