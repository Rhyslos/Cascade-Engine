use super::*;

fn folder(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("cas-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn text_up_to_the_limit_is_read() {
    let dir = folder("fits");
    let path = dir.join("a.txt");
    std::fs::write(&path, "hello").unwrap();
    assert_eq!(read_text(&path, 5).unwrap(), "hello");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_over_the_limit_is_refused_saying_so() {
    let dir = folder("big");
    let path = dir.join("big.txt");
    std::fs::write(&path, vec![b'a'; (2 << 20) + 1]).unwrap();
    assert_eq!(
        read_text(&path, 2 << 20).unwrap_err(),
        "it's bigger than 2 MB"
    );
    assert_eq!(
        read_text(&path, 64 << 10).unwrap_err(),
        "it's bigger than 64 KB"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bytes_that_arent_text_and_missing_files_are_refused() {
    let dir = folder("bad");
    let path = dir.join("bin");
    std::fs::write(&path, [0xff, 0xfe]).unwrap();
    assert_eq!(read_text(&path, 10).unwrap_err(), "it isn't text");
    assert_eq!(read_bytes(&path, 10).unwrap(), [0xff, 0xfe]);
    assert!(read_text(&dir.join("missing"), 10).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_folder_is_copied_with_what_s_in_it() {
    let root = std::env::temp_dir().join(format!("cascade-copy-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let from = root.join("old");
    std::fs::create_dir_all(from.join("inner")).unwrap();
    std::fs::write(from.join("app.ron"), "kept").unwrap();
    std::fs::write(from.join("inner").join("more.ron"), "also").unwrap();
    copy_folder(&from, &root.join("new")).unwrap();
    assert_eq!(
        std::fs::read_to_string(root.join("new").join("app.ron")).unwrap(),
        "kept"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("new").join("inner").join("more.ron")).unwrap(),
        "also"
    );
    let _ = std::fs::remove_dir_all(&root);
}
