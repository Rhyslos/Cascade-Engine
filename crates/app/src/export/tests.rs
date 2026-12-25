use super::*;

#[test]
fn work_shared_between_threads_comes_back_in_order() {
    let all: Vec<usize> = (0..1000).collect();
    let made: Vec<usize> = in_order(&all, |n| n * 2).collect();
    assert_eq!(made, all.iter().map(|n| n * 2).collect::<Vec<_>>());
    assert_eq!(in_order(&[] as &[usize], |n| *n).count(), 0);
}

#[test]
fn a_project_with_a_mistake_isn_t_exported() {
    let inside = std::env::temp_dir().join(format!("cas-export-mistake-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create(&inside, "Farm").unwrap().root;
    std::fs::write(root.join("hen.cas"), "module Hen\n nothing\n").unwrap();
    let ready = Ready::open(&root).unwrap();
    let to = inside.join("Farm.cpack");
    let why = write_pack(&ready, &Settings::default(), &to, None).unwrap_err();
    assert!(why.contains("hen.cas"), "{why}");
    assert!(!to.exists());
    let _ = std::fs::remove_dir_all(inside);
}

#[test]
fn a_game_s_folder_is_replaced_only_by_a_whole_one() {
    let inside = std::env::temp_dir().join(format!("cas-export-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&inside);
    std::fs::create_dir_all(&inside).unwrap();
    let root = crate::project::create(&inside, "Farm").unwrap().root;
    let player = inside.join("player");
    std::fs::write(&player, "the player").unwrap();
    let settings = Settings::default();
    let first = make(&Ready::open(&root).unwrap(), &settings, &player).unwrap();
    assert_eq!(first.folder, root.join("exports/Windows"));
    assert!(first.program.is_file());
    let pack = first.folder.join("Farm.cpack");
    let game = crate::shipped::Shipped::open(&pack).unwrap();
    assert_eq!(game.file.name, "Farm");
    assert!(game.saves().ends_with("Farm"));
    // Its own files, as a player adds them, stay.
    std::fs::write(first.folder.join("notes.txt"), "mine").unwrap();
    // The Library doesn't list it, and the next game hasn't it in it.
    let library = crate::library::Library::open(&root);
    assert!(library.at("exports/Windows").is_none());
    let again = make(&Ready::open(&root).unwrap(), &settings, &player).unwrap();
    assert_eq!(again.pack.long, first.pack.long);
    assert!(again.pack.stayed > 0 && first.pack.stayed == 0);
    // One that can't be made leaves the last as it was.
    std::fs::write(root.join("hen.cas"), "module Hen\n nothing\n").unwrap();
    assert!(make(&Ready::open(&root).unwrap(), &settings, &player).is_err());
    assert!(crate::shipped::Shipped::open(&pack).is_ok());
    assert!(first.folder.join("notes.txt").is_file());
    let left = std::fs::read_dir(root.join("exports")).unwrap().count();
    assert_eq!(left, 2, "the game and what hides it from the Library");
    let _ = std::fs::remove_dir_all(inside);
}
