use super::*;
use proptest::prelude::*;

/// A PNG of `w` by `h` pixels, all one colour.
fn png(w: u32, h: u32) -> Vec<u8> {
    let picture = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 100, 50, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

#[test]
fn a_picture_is_read_whole() {
    let picture = read_picture_bytes(&png(16, 24)).unwrap();
    assert_eq!((picture.width(), picture.height()), (16, 24));
    assert_eq!(picture.get_pixel(3, 3).0, [200, 100, 50, 255]);
}

#[test]
fn what_isn_t_a_picture_is_refused_saying_why() {
    assert_eq!(
        read_picture_bytes(b"not a picture"),
        Err("it isn't a PNG picture".to_string())
    );
    assert!(read_picture_bytes(&[]).is_err());
    let damaged = {
        let mut bytes = png(8, 8);
        let half = bytes.len() / 2;
        bytes.truncate(half);
        bytes
    };
    assert!(read_picture_bytes(&damaged).is_err());
}

#[test]
fn a_picture_too_big_a_side_is_refused_before_it_s_read() {
    // A real header claiming 9000 pixels across: refused by its size alone.
    let mut bytes = png(1, 1);
    // The IHDR chunk's width sits at bytes 16 to 19.
    bytes[16..20].copy_from_slice(&9000u32.to_be_bytes());
    // And the chunk's checksum, over its type and data, put right.
    let sum = crc32(&bytes[12..29]);
    bytes[29..33].copy_from_slice(&sum.to_be_bytes());
    let why = read_picture_bytes(&bytes).unwrap_err();
    assert!(why.contains("9000 by 1"), "{why}");
}

/// The checksum PNG chunks carry.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn a_missing_file_says_why() {
    assert!(read_picture(std::path::Path::new("/no/such/picture.png")).is_err());
}

proptest! {
    #[test]
    fn any_bytes_read_as_a_picture_or_say_why(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
        let _ = read_picture_bytes(&bytes);
    }

    #[test]
    fn a_damaged_real_picture_never_crashes(at in 0usize..200, value: u8) {
        let mut bytes = png(4, 4);
        let at = at % bytes.len();
        bytes[at] = value;
        let _ = read_picture_bytes(&bytes);
    }
}

#[test]
fn delete_deletes_the_library_s_picked_file_once_clicked_in_and_never_the_level_s_pick() {
    use crate::ui::test_window::{Window, click, key};
    let folder = std::env::temp_dir().join(format!("cas-delete-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("notes.txt"), "x").unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    let hero = editor
        .world
        .spawn("Hero", game::world::Transform::default());
    editor.selection.only(hero);
    // Picked in the Library, then clicked in it: Delete is the Library's.
    editor.library_panel.picked = Some("notes.txt".to_string());
    let mut window = Window::new();
    let area = std::cell::Cell::new(Rect::NOTHING);
    let editor = std::cell::RefCell::new(editor);
    let mut draw = |ui: &mut egui::Ui| {
        area.set(ui.max_rect());
        editor.borrow_mut().keys_frame_for_tests(ui);
        editor.borrow_mut().library_panel(ui, ui.max_rect());
    };
    window.frame(vec![], &mut draw);
    let empty = egui::pos2(area.get().right() - 5.0, area.get().bottom() - 5.0);
    click(&mut window, empty, &mut draw);
    window.frame(key(egui::Key::Delete), &mut draw);
    let mut editor = editor.into_inner();
    assert!(!folder.join("notes.txt").exists(), "the file went");
    // The level's Delete, asked for in the same frame, leaves the pick.
    editor.carry_out(crate::editor::Command::Delete);
    assert!(editor.world.get(hero).is_some(), "the entity stays");
    // Once the level has the key again, Delete deletes its pick.
    editor.keys_on = crate::editor::KeysOn::Level;
    editor.carry_out(crate::editor::Command::Delete);
    assert!(editor.world.get(hero).is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_double_clicked_picture_opens_large_on_its_own_tab() {
    let folder = std::env::temp_dir().join(format!("cas-picture-tab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("knight.png"), png(16, 24)).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    let entry = editor
        .library
        .as_ref()
        .unwrap()
        .at("knight.png")
        .cloned()
        .unwrap();
    editor.open_entry(&entry);
    assert!(editor.picture_in_front());
    assert_eq!(editor.picture_view_name(), "knight");
    assert!(
        editor
            .open_doc_tabs()
            .contains(&crate::editor::doc_tabs::DocTab::Picture)
    );
    // Another page in front puts it behind; its tab brings it back.
    editor.in_front = crate::editor::doc_tabs::Front::Level;
    assert!(!editor.picture_in_front());
    editor.doc_tab_forward(crate::editor::doc_tabs::DocTab::Picture);
    assert!(editor.picture_in_front());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_sprite_sheet_cuts_its_picture_into_pieces_kept_apart_and_drawn_from_it() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("knight.png"), png(32, 16)).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    editor.new_sheet_of("knight.png");
    assert!(editor.sheet_in_front());
    // Drawn once, the page reads the picture and cuts it by a grid
    // fitted to it: a change to save.
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        editor.sheet_centre(ui, ui.max_rect());
    });
    // Its picture's texture, made for drawing, isn't drawn here.
    out.textures_delta.clear();
    assert!(editor.sheet_page.as_ref().unwrap().unsaved);
    assert!(editor.save_sheet());
    let library = editor.library.as_ref().unwrap();
    let sheet = library.at("KnightSheet.csheet").cloned().unwrap();
    let picture = library.at("knight.png").cloned().unwrap();
    assert_eq!(sheet.kind, crate::library::Kind::Sheet);
    assert_eq!(sheet.sheet_of, picture.id, "it cuts the knight");
    assert!(!sheet.pieces.is_empty(), "its pieces are its own");
    assert!(picture.pieces.is_empty(), "the picture is left whole");
    assert_eq!(library.pixels_path(&sheet), library.full_path(&picture));
    assert!(sheet.kind.is_picture(), "shown wherever a picture can be");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_box_snapped_to_the_grid_covers_the_whole_cells_it_touches() {
    use crate::editor::cut_picture::snapped;
    let grid = crate::library::Grid {
        cell: [16, 16],
        offset: [0, 0],
        gap: [0, 0],
    };
    assert_eq!(snapped([3, 2, 5, 5], &grid, [64, 64]), [0, 0, 16, 16]);
    assert_eq!(snapped([10, 10, 10, 1], &grid, [64, 64]), [0, 0, 32, 16]);
    // Kept inside the picture.
    assert_eq!(snapped([60, 60, 4, 4], &grid, [62, 62]), [48, 48, 14, 14]);
    // With a start and a gap: cells at 2, 20, 38…
    let spaced = crate::library::Grid {
        cell: [16, 16],
        offset: [2, 2],
        gap: [2, 2],
    };
    assert_eq!(snapped([21, 3, 2, 2], &spaced, [64, 64]), [20, 2, 16, 16]);
}

#[test]
fn a_sheet_s_joined_and_taken_away_cells_come_back_as_they_were_saved() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-join-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("town.png"), png(64, 32)).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    editor.new_sheet_of("town.png");
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let draw = |editor: &mut Editor| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            editor.sheet_centre(ui, ui.max_rect());
        });
        out.textures_delta.clear();
    };
    draw(&mut editor);
    editor
        .sheet_page
        .as_mut()
        .unwrap()
        .join_and_take_for_tests();
    draw(&mut editor);
    assert!(editor.save_sheet());
    let saved = editor
        .sheet_page
        .as_ref()
        .unwrap()
        .sheet_for_tests()
        .clone();
    assert_eq!(saved.pieces.len(), 6, "8 cells, 2 joined into 1, 1 taken");
    // Opened again, the same pieces.
    editor.sheet_page = None;
    editor.open_sheet("TownSheet.csheet");
    draw(&mut editor);
    let page = editor.sheet_page.as_ref().unwrap();
    assert!(!page.unsaved, "nothing changed by opening it");
    assert_eq!(page.sheet_for_tests().pieces, saved.pieces);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_sheet_file_without_its_grid_or_names_opens_with_nothing_to_save() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-bare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("tiles.png"), png(34, 16)).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    let picture = editor
        .library
        .as_ref()
        .unwrap()
        .at("tiles.png")
        .and_then(|e| e.id)
        .unwrap();
    // Written by hand: by hand, with no grid and no names.
    let text = format!(
        "format = 1\npicture = \"{}\"\nby_hand = true\nnames = \"\"\n\n[[piece]]\nname = \"Grass\"\nx = 0\ny = 0\nw = 16\nh = 16\n",
        picture.as_str()
    );
    std::fs::write(folder.join("Tiles.csheet"), text).unwrap();
    editor.library.as_mut().unwrap().rescan();
    editor.open_sheet("Tiles.csheet");
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        editor.sheet_centre(ui, ui.max_rect());
    });
    out.textures_delta.clear();
    let page = editor.sheet_page.as_ref().unwrap();
    assert!(
        !page.unsaved,
        "filling in what the file left out is no change"
    );
    assert_eq!(page.sheet_for_tests().pieces.len(), 1);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_sheet_s_picture_grown_keeps_its_pieces_names_and_adds_new_cells_with_free_ones() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-grow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("town.png"), png(32, 32)).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    editor.new_sheet_of("town.png");
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let draw = |editor: &mut Editor| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            editor.sheet_centre(ui, ui.max_rect());
        });
        out.textures_delta.clear();
    };
    draw(&mut editor);
    // The bottom right cell taken away, then saved.
    editor
        .sheet_page
        .as_mut()
        .unwrap()
        .take_for_tests([16, 16, 16, 16]);
    draw(&mut editor);
    assert!(editor.save_sheet());
    let before = editor
        .sheet_page
        .as_ref()
        .unwrap()
        .sheet_for_tests()
        .pieces
        .clone();
    assert_eq!(before.len(), 3);
    // The artist makes the picture twice as wide, nothing moved.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(folder.join("town.png"), png(64, 32)).unwrap();
    editor.library.as_mut().unwrap().rescan();
    draw(&mut editor);
    let page = editor.sheet_page.as_ref().unwrap();
    let after = &page.sheet_for_tests().pieces;
    for piece in &before {
        assert!(
            after.contains(piece),
            "{} kept its name and place",
            piece.name
        );
    }
    assert!(
        !after.iter().any(|p| p.rect() == [16, 16, 16, 16]),
        "a cell taken away stays away"
    );
    assert_eq!(after.len(), 3 + 4, "four new cells");
    let names: std::collections::BTreeSet<&str> = after.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names.len(), after.len(), "every name its own: {names:?}");
    assert!(page.unsaved, "the new cells are a change to keep");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_piece_renamed_on_its_sheet_is_renamed_where_levels_painted_it() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-rename-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("town.png"), png(32, 16)).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(Library::open(&folder));
    editor.new_sheet_of("town.png");
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let draw = |editor: &mut Editor| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            editor.sheet_centre(ui, ui.max_rect());
        });
        out.textures_delta.clear();
    };
    draw(&mut editor);
    assert!(editor.save_sheet());
    let sheet = editor
        .library
        .as_ref()
        .unwrap()
        .at("TownSheet.csheet")
        .and_then(|e| e.id)
        .unwrap();
    let first = editor.sheet_page.as_ref().unwrap().sheet_for_tests().pieces[0]
        .name
        .clone();
    // A map painting with the sheet, and a level painting with the map.
    let mut map = game::tiles::TileMap::new("", [16, 16]);
    map.sheets = vec![sheet.as_str().to_string()];
    std::fs::write(folder.join("Ground.cmap"), game::tiles::write(&map)).unwrap();
    editor.library.as_mut().unwrap().rescan();
    let map_id = editor
        .library
        .as_ref()
        .unwrap()
        .at("Ground.cmap")
        .and_then(|e| e.id)
        .unwrap();
    let mut world = game::World::default();
    let id = world.spawn("Ground", game::world::Transform::default());
    let mut painted = game::tiles::TileMap::new("", [16, 16]);
    painted.file = map_id.as_str().to_string();
    painted.set((0, 0), Some(&first));
    world.get_mut(id).unwrap().tiles = Some(Box::new(painted));
    crate::level_file::save(&folder.join("town.clevel"), &world).unwrap();
    editor.library.as_mut().unwrap().rescan();
    // Renamed on the sheet and saved: the level's cell follows.
    {
        let cutting = editor
            .sheet_page
            .as_mut()
            .unwrap()
            .cutting
            .as_mut()
            .unwrap();
        crate::editor::cut_picture::set_name(cutting, [0, 0, 16, 16], "Meadow".into());
    }
    draw(&mut editor);
    assert!(editor.save_sheet());
    let level = crate::level_file::read(&folder.join("town.clevel")).unwrap();
    let (_, ground) = level.iter().next().unwrap();
    assert_eq!(ground.tiles.as_ref().unwrap().get((0, 0)), Some("Meadow"));
    let _ = std::fs::remove_dir_all(&folder);
}
