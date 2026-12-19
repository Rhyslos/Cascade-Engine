use super::*;
use std::path::PathBuf;

/// A folder of its own for one test, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("cas-tile-files-{name}-{}", std::process::id()));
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
    assert!(folder.0.join("maps/Ground.cmap").is_file());
    assert!(folder.0.join("maps/Ground2.cmap").is_file());
    let entry = library.at("maps/Ground.cmap").unwrap();
    assert_eq!(entry.kind, crate::library::Kind::TileMap);
    assert_eq!(entry.id.as_ref().unwrap().as_str(), first);
}

/// A tile map file in `library` with two tiles of a picture, its ID.
fn tiled_file(library: &mut Library, name: &str) -> String {
    let mut map = TileMap::new("0123456789abcdef", [16, 16]);
    map.pictures = vec!["0123456789abcdef".to_string()];
    map.tiles = std::sync::Arc::new(vec![
        tiles::Tile {
            part: None,
            outline: Vec::new(),
            random: Vec::new(),
            weight: 1,
            frames: Vec::new(),
            speed: game::tiles::FRAME_SPEED,
            joins: String::new(),
            sides: 0,
            solid: true,
            tag: String::new(),
            name: "Grass".to_string(),
            picture: "0123456789abcdef".to_string(),
            at: [0, 0],
        },
        tiles::Tile {
            part: None,
            outline: Vec::new(),
            random: Vec::new(),
            weight: 1,
            frames: Vec::new(),
            speed: game::tiles::FRAME_SPEED,
            joins: String::new(),
            sides: 0,
            solid: true,
            tag: String::new(),
            name: "Soil".to_string(),
            picture: "0123456789abcdef".to_string(),
            at: [1, 0],
        },
    ]);
    new_file(library, "", &map, name).unwrap()
}

#[test]
fn each_level_keeps_its_own_cells_and_takes_its_tiles_from_the_file() {
    let folder = Folder::new("own");
    let mut library = Library::open(&folder.0);
    let file = tiled_file(&mut library, "Ground");
    let mut first = TileMap::new("", [16, 16]);
    first.file.clone_from(&file);
    first.set((0, 0), Some("Grass"));
    let mut second = first.clone();
    second.set((3, 3), Some("Soil"));
    for map in [&first, &second] {
        let (world, _) = showing(map);
        let text = game::level::write(&write_all(&world, Some(&library)));
        let mut back = game::level::read(&text).unwrap();
        fill(&mut back, &library);
        let (_, entity) = back.iter().next().unwrap();
        let shown = entity.tiles.as_deref().unwrap();
        assert_eq!(shown.cells().count(), map.cells().count());
        assert_eq!(shown.tiles.len(), 2);
        assert_eq!(shown.tile("Soil").map(|t| t.at), Some([1, 0]));
    }
    // The file holds the tiles, never a level's cells.
    let text = std::fs::read_to_string(folder.0.join("Ground.cmap")).unwrap();
    assert!(!text.contains("cells"), "{text}");
}

#[test]
fn an_older_level_s_cells_kept_in_the_file_move_into_the_level() {
    let folder = Folder::new("older");
    let mut library = Library::open(&folder.0);
    let mut old = painted();
    let file = new_file(&mut library, "", &old, "Ground").unwrap();
    old.file.clone_from(&file);
    // A level saved before cells were the level's: format 1, the map by
    // its file alone.
    let mut by_file = TileMap::new("", [16, 16]);
    by_file.file.clone_from(&file);
    let (world, _) = showing(&by_file);
    let text = game::level::write(&world).replace("format = 2", "format = 1");
    let mut world = game::level::read(&text).unwrap();
    fill(&mut world, &library);
    let (_, entity) = world.iter().next().unwrap();
    let map = entity.tiles.as_deref().unwrap();
    assert_eq!(map.get((-2, 3)), Some("stone 4"));
    assert!(!map.cells_in_file);
    // Saved again, the cells are in the level.
    let saved = game::level::write(&write_all(&world, Some(&library)));
    assert!(saved.contains("stone 4"), "{saved}");
}

#[test]
fn a_map_whose_file_has_gone_is_kept_in_the_level() {
    let folder = Folder::new("gone");
    let mut library = Library::open(&folder.0);
    let file = tiled_file(&mut library, "Ground");
    let mut map = TileMap::new("0123456789abcdef", [16, 16]);
    map.file.clone_from(&file);
    map.set((1, 1), Some("Grass"));
    std::fs::remove_file(folder.0.join("Ground.cmap")).unwrap();
    library.rescan();
    let (world, _) = showing(&map);
    let to_save = write_all(&world, Some(&library));
    let (_, entity) = to_save.iter().next().unwrap();
    let kept = entity.tiles.as_deref().unwrap();
    assert!(kept.file.is_empty());
    assert_eq!(kept.get((1, 1)), Some("Grass"));
}

#[test]
fn a_damaged_map_file_leaves_the_map_as_the_level_has_it() {
    let folder = Folder::new("damaged");
    let mut library = Library::open(&folder.0);
    let file = tiled_file(&mut library, "Ground");
    std::fs::write(folder.0.join("Ground.cmap"), "not a tile map {").unwrap();
    let mut map = TileMap::new("", [16, 16]);
    map.file.clone_from(&file);
    map.set((0, 0), Some("Grass"));
    let (mut world, id) = showing(&map);
    fill(&mut world, &library);
    let shown = world.get(id).unwrap().tiles.as_deref().unwrap();
    assert_eq!(shown.get((0, 0)), Some("Grass"));
    assert!(shown.tiles.is_empty());
}
