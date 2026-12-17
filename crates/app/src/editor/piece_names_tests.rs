use super::*;
use game::world::{Look, Transform, World};

#[test]
fn a_picture_s_name_becomes_a_start_game_code_can_use() {
    assert_eq!(code_name("knight"), "Knight");
    assert_eq!(code_name("old knight-2"), "OldKnight2");
    assert_eq!(code_name("8bit tiles"), "Piece8bitTiles");
    assert_eq!(code_name("   "), "Piece");
    assert!(usable(&format!("{}1", code_name("søppel bøtte"))));
    assert!(code_name(&"a".repeat(200)).len() <= 40);
}

#[test]
fn a_name_game_code_cant_use_or_taken_is_refused_with_why() {
    let others = ["Knight1", "Knight2"];
    assert_eq!(name_trouble("Hat", others.iter().copied()), None);
    assert!(name_trouble("", others.iter().copied()).is_some());
    assert!(
        name_trouble("knight 3", others.iter().copied())
            .unwrap()
            .contains("can't use")
    );
    assert!(
        name_trouble("Knight2", others.iter().copied())
            .unwrap()
            .contains("already")
    );
}

/// A project with `hero.png` (by ID), a level showing its piece `hero 1`,
/// a tile map file and a clips file of it, open in an editor.
fn renaming_project(name: &str) -> (Editor, std::path::PathBuf, String) {
    let folder =
        std::env::temp_dir().join(format!("cas-piece-names-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::new(32, 16)
        .save(folder.join("hero.png"))
        .unwrap();
    let mut library = crate::library::Library::open(&folder);
    let id = library.at("hero.png").unwrap().id.clone().unwrap();
    let id = id.as_str().to_string();
    let mut world = World::default();
    let knight = world.spawn("Knight", Transform::default());
    let mut look = Look::new(&id);
    look.piece = Some("hero 1".into());
    world.get_mut(knight).unwrap().look = Some(look);
    crate::level_file::save(&folder.join("other.vlevel"), &world).unwrap();
    let mut map = game::tiles::TileMap::new(&id, [16, 16]);
    map.set((0, 0), Some("hero 2"));
    std::fs::write(folder.join("ground.vmap"), game::tiles::write(&map)).unwrap();
    let mut clips = game::clips::Clips::new(&id);
    clips.clips.push(game::clips::Clip::new(
        "Walk",
        vec!["hero 1".into(), "hero 2".into()],
    ));
    std::fs::write(folder.join("hero.vclips"), game::clips::write(&clips)).unwrap();
    library.rescan();
    let mut editor = Editor::headless();
    editor.library = Some(library);
    // The open level shows it too, unsaved.
    editor.world = World::default();
    let open = editor.world.spawn("Open", Transform::default());
    let mut look = Look::new(&id);
    look.piece = Some("hero 2".into());
    editor.world.get_mut(open).unwrap().look = Some(look);
    editor.history = game::history::History::new(&editor.world);
    (editor, folder, id)
}

#[test]
fn renaming_pieces_reaches_the_open_level_and_every_file_showing_them() {
    let (mut editor, folder, _) = renaming_project("everywhere");
    let renames: Renames = [("hero 1", "Hero1"), ("hero 2", "Hero2")]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    editor.rename_pieces_everywhere("hero.png", &renames);
    let open = editor.world.iter().next().unwrap().1;
    assert_eq!(open.look.as_ref().unwrap().piece.as_deref(), Some("Hero2"));
    assert_eq!(editor.history.next_undo(), Some("Rename hero.png's pieces"));
    let other = crate::level_file::read(&folder.join("other.vlevel")).unwrap();
    let shown = other
        .iter()
        .next()
        .unwrap()
        .1
        .look
        .as_ref()
        .unwrap()
        .piece
        .clone();
    assert_eq!(shown.as_deref(), Some("Hero1"));
    let map =
        game::tiles::read(&std::fs::read_to_string(folder.join("ground.vmap")).unwrap()).unwrap();
    assert_eq!(map.get((0, 0)), Some("Hero2"));
    let clips =
        game::clips::read(&std::fs::read_to_string(folder.join("hero.vclips")).unwrap()).unwrap();
    assert_eq!(clips.clips[0].directions[0].frames, ["Hero1", "Hero2"]);
    assert!(
        editor.message.as_deref().unwrap().contains("3 files"),
        "{:?}",
        editor.message
    );
    let _ = std::fs::remove_dir_all(&folder);
}
