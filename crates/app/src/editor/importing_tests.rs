use super::*;

/// A project folder with `art` in it, open in an editor, and a folder
/// elsewhere with files to bring in.
fn importing(name: &str) -> (Editor, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("cas-import-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let project = base.join("project");
    let outside = base.join("outside");
    std::fs::create_dir_all(project.join("Art")).unwrap();
    std::fs::create_dir_all(project.join("levels")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    image::RgbaImage::new(8, 8)
        .save(outside.join("coin.png"))
        .unwrap();
    std::fs::write(outside.join("shot.wav"), b"RIFF").unwrap();
    std::fs::write(outside.join("notes.psd"), b"no").unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&project));
    (editor, project, outside)
}

#[test]
fn files_go_into_their_kinds_folders_and_others_are_left_out_saying_why() {
    let (mut editor, project, outside) = importing("homes");
    editor.import_files(
        &[
            outside.join("coin.png"),
            outside.join("shot.wav"),
            outside.join("notes.psd"),
        ],
        None,
    );
    assert!(
        project.join("Art").join("coin.png").exists(),
        "the picture in Art"
    );
    assert!(
        project.join("shot.wav").exists(),
        "a sound with no folder of its own at the top"
    );
    assert!(outside.join("coin.png").exists(), "copied, not moved");
    let said = editor.message.clone().unwrap();
    assert!(said.starts_with("Brought in 2 files"), "{said}");
    assert!(said.contains("Left out notes.psd"), "{said}");
    assert!(
        editor
            .library
            .as_ref()
            .unwrap()
            .at("Art/coin.png")
            .is_some()
    );
    let _ = std::fs::remove_dir_all(project.parent().unwrap());
}

#[test]
fn files_go_where_the_library_chose_and_a_taken_name_gets_a_number() {
    let (mut editor, project, outside) = importing("chosen");
    editor.import_files(&[outside.join("coin.png")], Some("levels"));
    editor.import_files(&[outside.join("coin.png")], Some("levels"));
    assert!(project.join("levels").join("coin.png").exists());
    assert!(project.join("levels").join("coin 2.png").exists());
    assert_eq!(
        editor.message.as_deref(),
        Some("Brought in levels/coin 2.png")
    );
    // One already in the project isn't brought in again.
    editor.import_files(&[project.join("levels").join("coin.png")], None);
    assert!(
        editor
            .message
            .as_deref()
            .unwrap()
            .contains("in the project already")
    );
    let _ = std::fs::remove_dir_all(project.parent().unwrap());
}
