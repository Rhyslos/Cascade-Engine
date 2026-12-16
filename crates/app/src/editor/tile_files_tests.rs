use super::*;
use std::path::PathBuf;

/// A folder of its own for one test, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("veer-tile-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn painted() -> TileMap {
    let mut map = TileMap::new("0123456789abcdef", [16, 16]);
    map.set((0, 0), Some("grass 1"));
    map.set((-2, 3), Some("stone 4"));
    map
}

/// A world with one entity showing `map`.
fn showing(map: &TileMap) -> (World, EntityId) {
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::default());
    world.get_mut(id).unwrap().tiles = Some(Box::new(map.clone()));
    (world, id)
}

#[test]
fn a_new_map_gets_a_file_with_an_id_and_a_free_name() {
    let folder = Folder::new("new");
    std::fs::create_dir(folder.0.join("maps")).unwrap();
    let mut library = Library::open(&folder.0);
    let first = new_file(&mut library, "maps", &painted(), "Ground").unwrap();
    let second = new_file(&mut library, "maps", &painted(), "Ground").unwrap();
    assert_ne!(first, second);
    assert!(folder.0.join("maps/Ground.vmap").is_file());
    assert!(folder.0.join("maps/Ground 2.vmap").is_file());
    let entry = library.at("maps/Ground.vmap").unwrap();
    assert_eq!(entry.kind, crate::library::Kind::TileMap);
    assert_eq!(entry.id.as_ref().unwrap().as_str(), first);
}

#[test]
fn a_level_s_maps_are_written_to_their_files_and_read_back_from_them() {
    let folder = Folder::new("round");
    let mut library = Library::open(&folder.0);
    let mut map = TileMap::new("0123456789abcdef", [16, 16]);
    map.file = new_file(&mut library, "", &map, "Ground").unwrap();
    map.set((5, 5), Some("grass 2"));
    let (world, _) = showing(&map);

    let to_save = write_all(&world, Some(&library)).unwrap();
    let text = game::level::write(&to_save);
    assert!(!text.contains("grass"), "the cells are in the file: {text}");
    let on_disk = tiles::read(&std::fs::read_to_string(folder.0.join("Ground.vmap")).unwrap());
    assert!(on_disk.unwrap().cells().eq(map.cells()));

    let mut back = game::level::read(&text).unwrap();
    fill(&mut back, &library);
    let (_, entity) = back.iter().next().unwrap();
    assert_eq!(entity.tiles.as_deref(), Some(&map));
}

#[test]
fn two_levels_show_one_map_file() {
    let folder = Folder::new("two");
    let mut library = Library::open(&folder.0);
    let mut map = TileMap::new("0123456789abcdef", [16, 16]);
    map.file = new_file(&mut library, "", &map, "Ground").unwrap();
    let (first, first_id) = showing(&map);
    let (second, _) = showing(&map);
    let second_text = game::level::write(&write_all(&second, Some(&library)).unwrap());

    let mut first = first;
    first
        .get_mut(first_id)
        .unwrap()
        .tiles
        .as_mut()
        .unwrap()
        .set((1, 1), Some("stone 1"));
    write_all(&first, Some(&library)).unwrap();

    let mut second = game::level::read(&second_text).unwrap();
    fill(&mut second, &library);
    let (_, entity) = second.iter().next().unwrap();
    assert_eq!(
        entity.tiles.as_deref().unwrap().get((1, 1)),
        Some("stone 1")
    );
}

#[test]
fn a_map_whose_file_has_gone_is_kept_in_the_level_and_reads_empty_when_missing() {
    let folder = Folder::new("gone");
    let mut library = Library::open(&folder.0);
    let mut map = painted();
    map.file = new_file(&mut library, "", &map, "Ground").unwrap();
    std::fs::remove_file(folder.0.join("Ground.vmap")).unwrap();
    library.rescan();
    let (world, _) = showing(&map);

    let to_save = write_all(&world, Some(&library)).unwrap();
    let back = game::level::read(&game::level::write(&to_save)).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    let kept = entity.tiles.as_deref().unwrap();
    assert!(kept.file.is_empty());
    assert!(kept.cells().eq(map.cells()), "nothing painted is lost");

    let mut missing = game::level::read(&game::level::write(&world)).unwrap();
    fill(&mut missing, &library);
    let (_, entity) = missing.iter().next().unwrap();
    assert!(entity.tiles.as_deref().unwrap().is_empty());
}

#[test]
fn a_damaged_map_file_leaves_the_map_empty() {
    let folder = Folder::new("damaged");
    let mut library = Library::open(&folder.0);
    let mut map = painted();
    map.file = new_file(&mut library, "", &map, "Ground").unwrap();
    std::fs::write(folder.0.join("Ground.vmap"), "format = 99").unwrap();
    library.rescan();
    let (world, _) = showing(&map);
    let mut back = game::level::read(&game::level::write(&world)).unwrap();
    fill(&mut back, &library);
    let (_, entity) = back.iter().next().unwrap();
    assert!(entity.tiles.as_deref().unwrap().is_empty());
}

#[test]
fn painting_one_entity_shows_on_every_other_showing_its_file_but_no_other() {
    let mut shared = painted();
    shared.file = "0123456789abcdef".into();
    let (mut world, first) = showing(&shared);
    let second = world.spawn("Ground 2", Transform::default());
    world.get_mut(second).unwrap().tiles = Some(Box::new(shared.clone()));
    let own = world.spawn("Own", Transform::default());
    world.get_mut(own).unwrap().tiles = Some(Box::new(painted()));

    world
        .get_mut(first)
        .unwrap()
        .tiles
        .as_mut()
        .unwrap()
        .set((9, 9), Some("grass 3"));
    share(&mut world, first);
    assert_eq!(
        world
            .get(second)
            .unwrap()
            .tiles
            .as_ref()
            .unwrap()
            .get((9, 9)),
        Some("grass 3")
    );
    assert_eq!(
        world
            .get(own)
            .unwrap()
            .tiles
            .as_deref()
            .unwrap()
            .get((9, 9)),
        None
    );

    world
        .get_mut(own)
        .unwrap()
        .tiles
        .as_mut()
        .unwrap()
        .set((7, 7), Some("x"));
    share(&mut world, own);
    assert_eq!(
        world
            .get(first)
            .unwrap()
            .tiles
            .as_ref()
            .unwrap()
            .get((7, 7)),
        None
    );
}

fn map_with(file: &str, cells: &[(i32, i32)]) -> TileMap {
    let mut map = TileMap::new("0123456789abcdef", [16, 16]);
    map.file = file.to_string();
    for at in cells {
        map.set(*at, Some("grass"));
    }
    map
}

#[test]
fn a_file_changed_outside_is_taken_in_when_the_level_hadn_t_changed_it() {
    let ours = map_with("f1", &[(0, 0)]);
    let known = ours.clone();
    // The file read back doesn't know its own ID: it's given the level's.
    let mut theirs = map_with("", &[(0, 0), (1, 0)]);
    match outside(&ours, Some(&known), theirs.clone()) {
        Outside::TakeIn(map) => {
            assert_eq!(map.file, "f1");
            assert_eq!(map.len(), 2);
        }
        other => panic!("{other:?}"),
    }
    // As saved by Veer itself: the same, nothing to do.
    theirs = map_with("", &[(0, 0)]);
    assert_eq!(outside(&ours, Some(&known), theirs), Outside::Same);
}

#[test]
fn painting_not_yet_saved_is_kept_when_the_file_changes_outside_too() {
    let known = map_with("f1", &[(0, 0)]);
    let ours = map_with("f1", &[(0, 0), (5, 5)]);
    let theirs = map_with("", &[(0, 0), (1, 0)]);
    assert_eq!(outside(&ours, Some(&known), theirs), Outside::Both);
}
