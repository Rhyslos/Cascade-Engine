use super::*;
use crate::library::{Library, Piece};

fn piece(name: &str, x: u32, y: u32, w: u32, h: u32) -> Piece {
    Piece {
        name: name.to_string(),
        x,
        y,
        w,
        h,
    }
}

#[test]
fn an_older_map_s_pieces_that_are_one_cell_become_its_tiles() {
    let pieces = [
        piece("Grass1", 0, 0, 16, 16),
        piece("Grass2", 16, 32, 16, 16),
        piece("Tree", 32, 0, 16, 32),
        piece("Off", 4, 0, 16, 16),
    ];
    let tiles = tiles_from_pieces("pic", [16, 16], &pieces);
    let names: Vec<(&str, [u32; 2])> = tiles.iter().map(|t| (t.name.as_str(), t.at)).collect();
    assert_eq!(names, [("Grass1", [0, 0]), ("Grass2", [1, 2])]);
}

#[test]
fn dragging_over_cells_adds_each_once_with_a_name_code_can_use() {
    let mut map = TileMap::new("pic", [16, 16]);
    assert_eq!(add_cells(&mut map, "pic", "soil tiles", [2, 1], [0, 0]), 6);
    assert_eq!(map.tiles.len(), 6);
    assert_eq!(map.tiles[0].name, "SoilTiles1");
    assert_eq!(map.tiles[5].name, "SoilTiles6");
    // The same cells again add nothing; a new one takes the next name.
    assert_eq!(add_cells(&mut map, "pic", "soil tiles", [0, 0], [1, 1]), 0);
    assert_eq!(add_cells(&mut map, "pic", "soil tiles", [3, 0], [3, 0]), 1);
    assert_eq!(map.tiles[6].name, "SoilTiles7");
    assert!(map.tiles.iter().all(|t| piece_names::usable(&t.name)));
}

#[test]
fn renamed_tiles_are_renamed_where_a_level_paints_them_with_that_file_only() {
    let mut world = game::World::default();
    let mut ours = TileMap::new("", [16, 16]);
    ours.file = "aaaaaaaaaaaaaaaa".into();
    ours.set((0, 0), Some("Soil1"));
    let mut theirs = TileMap::new("", [16, 16]);
    theirs.file = "bbbbbbbbbbbbbbbb".into();
    theirs.set((0, 0), Some("Soil1"));
    let a = world.spawn("A", game::world::Transform::default());
    let b = world.spawn("B", game::world::Transform::default());
    world.get_mut(a).unwrap().tiles = Some(Box::new(ours));
    world.get_mut(b).unwrap().tiles = Some(Box::new(theirs));
    let renames: Renames = [("Soil1".to_string(), "Tilled".to_string())].into();
    assert!(rename_painted(
        &mut world,
        "aaaaaaaaaaaaaaaa",
        &renames,
        &Renames::new()
    ));
    assert_eq!(
        world.get(a).unwrap().tiles.as_deref().unwrap().get((0, 0)),
        Some("Tilled")
    );
    assert_eq!(
        world.get(b).unwrap().tiles.as_deref().unwrap().get((0, 0)),
        Some("Soil1")
    );
}

#[test]
fn a_tile_map_opens_on_its_page_waits_for_ctrl_s_and_its_renames_reach_other_levels() {
    let folder = std::env::temp_dir().join(format!("cas-tile-map-page-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut library = Library::open(&folder);
    let mut map = TileMap::new("pic", [16, 16]);
    add_cells(&mut map, "pic", "Soil", [0, 0], [1, 0]);
    let file = super::super::tile_files::new_file(&mut library, "", &map, "Ground").unwrap();
    // Another level, closed, paints Soil1 with it.
    let mut painted = TileMap::new("", [16, 16]);
    painted.file.clone_from(&file);
    painted.set((4, 4), Some("Soil1"));
    let mut other = game::World::default();
    let id = other.spawn("Ground", game::world::Transform::default());
    other.get_mut(id).unwrap().tiles = Some(Box::new(painted));
    crate::level_file::save(&folder.join("farm.clevel"), &other).unwrap();
    library.rescan();
    let mut editor = Editor::headless();
    editor.library = Some(library);
    editor.open_tile_map("Ground.cmap");
    assert!(editor.tile_map_in_front());
    let page = editor.tile_map_page.as_mut().unwrap();
    assert_eq!(page.map.tiles.len(), 2);
    // A rename, as the tile's name field keeps it.
    let mut kept = page.map.tiles.to_vec();
    kept[0].name = "Tilled".into();
    page.map.tiles = Arc::new(kept);
    page.renames.insert("Soil1".into(), "Tilled".into());
    page.unsaved = true;
    assert_eq!(
        editor.first_unsaved_page(),
        Some(super::super::doc_tabs::DocTab::TileMap)
    );
    assert!(editor.save_front_page() == Some(true));
    assert!(!editor.tile_map_page.as_ref().unwrap().unsaved);
    let text = std::fs::read_to_string(folder.join("Ground.cmap")).unwrap();
    assert!(text.contains("Tilled"), "{text}");
    let farm = crate::level_file::read(&folder.join("farm.clevel")).unwrap();
    let (_, ground) = farm.iter().next().unwrap();
    assert_eq!(ground.tiles.as_deref().unwrap().get((4, 4)), Some("Tilled"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_new_tile_map_opens_its_page_and_a_picked_one_s_tiles_take_the_library_s_place() {
    let folder = std::env::temp_dir().join(format!("cas-new-tile-map-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    editor.new_tile_map_file_named("Ground");
    assert!(folder.join("Ground.cmap").is_file());
    assert!(editor.tile_map_in_front());
    // In a level: only a map with tiles of its own, picked alone.
    editor.world = game::World::default();
    let mut map = TileMap::new("", [16, 16]);
    add_cells(&mut map, "pic", "Soil", [0, 0], [0, 0]);
    let id = editor
        .world
        .spawn("Ground", game::world::Transform::default());
    let other = editor
        .world
        .spawn("Rock", game::world::Transform::default());
    editor.selection.only(other);
    assert_eq!(editor.tile_map_picked(), None);
    editor.selection.only(id);
    assert_eq!(editor.tile_map_picked(), None, "no tile map yet");
    editor.world.get_mut(id).unwrap().tiles = Some(Box::new(map));
    assert_eq!(editor.tile_map_picked(), Some(id));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_picked_tile_map_s_grid_takes_the_grid_s_place_measured_in_units() {
    let mut editor = Editor::headless();
    editor.world = game::World::default();
    editor.pixels.per_unit = 16.0;
    let id = editor
        .world
        .spawn("Ground", game::world::Transform::at([2.0, 1.0]));
    editor.selection.only(id);
    assert!(editor.tile_grid().is_none(), "no tile map");
    editor.world.get_mut(id).unwrap().tiles = Some(Box::new(TileMap::new("", [32, 16])));
    let (seen, cell) = editor.tile_grid().unwrap();
    assert_eq!(seen.position, [2.0, 1.0]);
    assert_eq!(cell, [2.0, 1.0]);
    editor.selection.clear();
    assert!(editor.tile_grid().is_none(), "nothing picked");
}

#[test]
fn a_renamed_cell_value_is_renamed_in_every_cell_keeping_it() {
    use game::tiles::{CellValue, CellValueKind, ValueKind};
    let kinds = vec![CellValueKind {
        name: "Value1".into(),
        kind: ValueKind::YesNo,
    }];
    assert_eq!(free_value_name(&kinds), "Value2");
    let mut world = game::World::default();
    let mut map = TileMap::new("", [16, 16]);
    map.file = "aaaaaaaaaaaaaaaa".into();
    map.set_value((2, 3), "Value1", Some(CellValue::Yes(true)));
    let id = world.spawn("Ground", game::world::Transform::default());
    world.get_mut(id).unwrap().tiles = Some(Box::new(map));
    let values: Renames = [("Value1".to_string(), "Tilled".to_string())].into();
    assert!(rename_painted(
        &mut world,
        "aaaaaaaaaaaaaaaa",
        &Renames::new(),
        &values
    ));
    let map = world.get(id).unwrap().tiles.as_deref().unwrap();
    assert_eq!(map.value((2, 3), "Tilled"), Some(&CellValue::Yes(true)));
    assert_eq!(map.value((2, 3), "Value1"), None);
}

#[test]
fn a_tile_map_s_code_goes_on_every_entity_showing_it_once_as_the_game_starts() {
    let mut map = TileMap::new("", [16, 16]);
    map.code = vec!["Crops".into(), "Weeds".into()];
    let back = tiles::read(&tiles::write(&map)).unwrap();
    assert_eq!(back.code, ["Crops", "Weeds"]);
    let mut world = game::World::default();
    let a = world.spawn("Field", game::world::Transform::default());
    let b = world.spawn("Other field", game::world::Transform::default());
    let rock = world.spawn("Rock", game::world::Transform::default());
    world.get_mut(a).unwrap().tiles = Some(Box::new(map.clone()));
    world.get_mut(b).unwrap().tiles = Some(Box::new(map));
    world
        .get_mut(b)
        .unwrap()
        .code
        .push(game::code::Component::new("Crops"));
    super::super::play::put_on_tile_map_code(&mut world);
    let modules = |id| -> Vec<String> {
        world
            .get(id)
            .unwrap()
            .code
            .iter()
            .map(|c| c.module.clone())
            .collect()
    };
    assert_eq!(modules(a), ["Crops", "Weeds"]);
    assert_eq!(modules(b), ["Crops", "Weeds"], "never twice");
    assert!(modules(rock).is_empty());
}

#[test]
fn a_duplicated_tile_map_keeps_its_tiles_changes_and_all_and_opens_on_its_page() {
    let folder = std::env::temp_dir().join(format!("cas-copy-tile-map-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    editor.new_tile_map_file_named("Ground");
    // A tile added on the page, not saved yet.
    let page = editor.tile_map_page.as_mut().unwrap();
    add_cells(&mut page.map, "pic", "Soil", [0, 0], [0, 0]);
    page.unsaved = true;
    let to = editor.duplicate_file("Ground.cmap").unwrap();
    assert_eq!(to, "Ground 2.cmap");
    let copy = tiles::read(&std::fs::read_to_string(folder.join(&to)).unwrap()).unwrap();
    assert_eq!(copy.tiles.len(), 1, "the page's change is copied");
    let page = editor.tile_map_page.as_ref().unwrap();
    assert_eq!(page.path, to, "the copy is open");
    let library = editor.library.as_ref().unwrap();
    assert_ne!(
        library.at("Ground.cmap").unwrap().id,
        library.at(&to).unwrap().id
    );
    let _ = std::fs::remove_dir_all(&folder);
}
