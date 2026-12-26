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
            plays: game::tiles::Plays::Loop,
            random_start: false,
            folder: String::new(),
            pivot: None,
            one_way: false,
            others: Vec::new(),
            kept_off: false,
            stops_light: false,
            round: None,
            labels: Vec::new(),
            asset: None,
            part: None,
            outline: Vec::new(),
            random: Vec::new(),
            weight: 1,
            stands: 0,
            frames: Vec::new(),
            speed: game::tiles::FRAME_SPEED,
            joins: String::new(),
            sides: 0,
            solid: true,
            material: String::new(),
            strength: 0.0,
            tag: String::new(),
            name: "Grass".to_string(),
            picture: "0123456789abcdef".to_string(),
            at: [0, 0],
        },
        tiles::Tile {
            plays: game::tiles::Plays::Loop,
            random_start: false,
            folder: String::new(),
            pivot: None,
            one_way: false,
            others: Vec::new(),
            kept_off: false,
            stops_light: false,
            round: None,
            labels: Vec::new(),
            asset: None,
            part: None,
            outline: Vec::new(),
            random: Vec::new(),
            weight: 1,
            stands: 0,
            frames: Vec::new(),
            speed: game::tiles::FRAME_SPEED,
            joins: String::new(),
            sides: 0,
            solid: true,
            material: String::new(),
            strength: 0.0,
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

/// A project with a 48 × 16 picture and a sheet of it: two 16 × 16 pieces
/// (Grass walked over, tagged; Path plain) and a 16 × 8 one. The library,
/// and the sheet's and picture's IDs.
fn sheet_project(folder: &Folder) -> (Library, String, String) {
    image::RgbaImage::from_pixel(48, 16, image::Rgba([1, 2, 3, 255]))
        .save(folder.0.join("town.png"))
        .unwrap();
    let mut library = Library::open(&folder.0);
    let picture = library.at("town.png").and_then(|e| e.id).unwrap();
    let mut sheet = crate::sheet::Sheet::of(picture.as_str());
    let piece = |name: &str, x: u32, w: u32, h: u32| crate::library::Piece {
        name: name.into(),
        x,
        y: 0,
        w,
        h,
    };
    sheet.pieces = vec![
        piece("Grass", 0, 16, 16),
        piece("Path", 16, 16, 16),
        piece("Ledge", 32, 16, 8),
    ];
    let mut grass = super::super::sheet_page::plain_tile("Grass", picture.as_str(), None);
    grass.solid = false;
    grass.tag = "Farmable".into();
    sheet.settings = vec![grass];
    sheet.code = vec!["Crops".into()];
    std::fs::write(folder.0.join("Town.csheet"), crate::sheet::write(&sheet)).unwrap();
    library.rescan();
    let id = library.at("Town.csheet").and_then(|e| e.id).unwrap();
    (
        library,
        id.as_str().to_string(),
        picture.as_str().to_string(),
    )
}

#[test]
fn a_map_painting_with_a_sheet_has_its_cell_sized_pieces_as_tiles_with_their_settings() {
    let folder = Folder::new("sheet-map");
    let (mut library, sheet, picture) = sheet_project(&folder);
    let mut map = TileMap::new("", [16, 16]);
    map.sheets = vec![sheet.clone()];
    let file = new_file(&mut library, "", &map, "Ground").unwrap();
    // Its file names the sheet, never the tiles it takes from it.
    let text = std::fs::read_to_string(folder.0.join("Ground.cmap")).unwrap();
    assert!(text.contains(&sheet) && !text.contains("Grass"), "{text}");
    let read = read_file(&library, &file).unwrap();
    let names: Vec<&str> = read.tiles.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Grass", "Path", "Ledge"],
        "a piece within one cell is a tile of that cell"
    );
    assert!(read.tiles[2].asset.is_none());
    assert!(!read.tiles[0].solid);
    assert_eq!(read.tiles[0].tag, "Farmable");
    assert_eq!(read.tiles[1].part, Some([16, 0, 16, 16]));
    assert_eq!(read.part_of(&read.tiles[1]), [16, 0, 16, 16]);
    assert_eq!(read.pictures, vec![picture]);
    assert_eq!(read.code, vec!["Crops".to_string()]);
    // A level's map painted with it shows it after the level opens.
    let mut world = World::default();
    let id = world.spawn("Ground", Transform::default());
    let mut own = TileMap::new("", [16, 16]);
    own.file = file;
    world.get_mut(id).unwrap().tiles = Some(Box::new(own));
    fill(&mut world, &library);
    assert_eq!(
        world.get(id).unwrap().tiles.as_ref().unwrap().tiles.len(),
        3
    );
}

#[test]
fn a_sheet_gone_gives_its_map_no_tiles_and_nothing_breaks() {
    let folder = Folder::new("sheet-gone");
    let (mut library, sheet, _) = sheet_project(&folder);
    let mut map = TileMap::new("", [16, 16]);
    map.sheets = vec![sheet, "0000000000000000".into()];
    let file = new_file(&mut library, "", &map, "Ground").unwrap();
    std::fs::remove_file(folder.0.join("Town.csheet")).unwrap();
    library.rescan();
    let read = read_file(&library, &file).unwrap();
    assert!(read.tiles.is_empty());
    assert_eq!(read.sheets.len(), 2, "still named, to come back");
}

#[test]
fn a_piece_bigger_than_a_cell_is_an_asset_taking_the_cells_it_covers() {
    let folder = Folder::new("sheet-asset");
    image::RgbaImage::from_pixel(64, 32, image::Rgba([1, 2, 3, 255]))
        .save(folder.0.join("town.png"))
        .unwrap();
    let mut library = Library::open(&folder.0);
    let picture = library.at("town.png").and_then(|e| e.id).unwrap();
    let mut sheet = crate::sheet::Sheet::of(picture.as_str());
    sheet.pieces = vec![
        crate::library::Piece {
            name: "Grass".into(),
            x: 0,
            y: 0,
            w: 16,
            h: 16,
        },
        crate::library::Piece {
            name: "House".into(),
            x: 16,
            y: 0,
            w: 40,
            h: 32,
        },
    ];
    std::fs::write(folder.0.join("Town.csheet"), crate::sheet::write(&sheet)).unwrap();
    library.rescan();
    let id = library.at("Town.csheet").and_then(|e| e.id).unwrap();
    let mut map = TileMap::new("", [16, 16]);
    map.sheets = vec![id.as_str().to_string()];
    fill_from_sheets(&library, &mut map);
    let house = map.tile("House").unwrap();
    assert_eq!(
        house.asset.as_ref().map(|a| a.span),
        Some([3, 2]),
        "40 × 32 covers 3 × 2 cells"
    );
    assert_eq!(map.tiles.len(), 1 + 6);
    map.paint((0, 0), Some("House"));
    assert_eq!(map.len(), 6);
    assert_eq!(map.shown_name((2, 1)), Some("House"));
    // Lying, all of it blocks; standing, only its foot, as set, its top
    // walked behind.
    let solid = |library: &Library, stands: u8| {
        let mut sheet = sheet.clone();
        let mut house = crate::editor::sheet_page::plain_tile("House", picture.as_str(), None);
        house.stands = stands;
        sheet.settings = vec![house];
        std::fs::write(folder.0.join("Town.csheet"), crate::sheet::write(&sheet)).unwrap();
        let mut map = TileMap::new("", [16, 16]);
        map.sheets = vec![id.as_str().to_string()];
        fill_from_sheets(library, &mut map);
        map.paint((0, 0), Some("House"));
        [(0, 0), (2, 0), (0, 1), (2, 1)].map(|at| map.tile(map.get(at).unwrap()).unwrap().solid)
    };
    assert_eq!(solid(&library, 0), [true; 4]);
    assert_eq!(solid(&library, 1), [true, true, false, false]);
    assert_eq!(solid(&library, 2), [true; 4]);
}

#[test]
fn a_sheet_s_animation_is_a_tile_that_plays_its_frames_in_its_folder_and_tag() {
    let folder = Folder::new("sheet-animation");
    let (library, sheet, _) = sheet_project(&folder);
    let path = folder.0.join("Town.csheet");
    let mut kept = crate::sheet::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
    kept.animations = vec![crate::sheet::SheetAnimation {
        name: "Shimmer".into(),
        frames: vec![[0, 0, 16, 16], [16, 0, 16, 16], [0, 0, 16, 16]],
        speed: 4.0,
        plays: game::tiles::Plays::BackAndForth,
        random_start: true,
        folder: "Water".into(),
    }];
    std::fs::write(&path, crate::sheet::write(&kept)).unwrap();
    let mut map = TileMap::new("", [16, 16]);
    map.sheets = vec![sheet];
    fill_from_sheets(&library, &mut map);
    let shimmer = map.tile("Shimmer").expect("the animation is a tile");
    assert_eq!(shimmer.part, Some([0, 0, 16, 16]), "its first frame");
    assert_eq!(shimmer.frames, ["Path", "Grass"]);
    assert_eq!(shimmer.speed, 4.0);
    assert_eq!(shimmer.plays, game::tiles::Plays::BackAndForth);
    assert!(shimmer.random_start);
    assert_eq!(shimmer.folder, "Water");
    assert_eq!(shimmer.labels, [crate::sheet::ANIMATION_TAG]);
    assert!(!shimmer.solid, "its first frame's settings");
}
