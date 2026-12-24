use super::*;

fn cutting(w: u32, h: u32) -> Cutting {
    let picture = image::RgbaImage::from_pixel(w, h, image::Rgba([9, 9, 9, 255]));
    let texture = egui::Context::default().load_texture(
        "test",
        egui::ColorImage::filled([1, 1], egui::Color32::WHITE),
        egui::TextureOptions::NEAREST,
    );
    let mut cutting = Cutting::new("town", picture, texture, "Town".into());
    cutting.grid.cell = [16, 16];
    cutting
}

fn piece(x: u32, y: u32, w: u32, h: u32) -> Piece {
    Piece {
        name: "P".into(),
        x,
        y,
        w,
        h,
    }
}

#[test]
fn a_piece_the_cell_s_size_is_a_cell_unless_moved_and_any_other_an_asset() {
    let mut c = cutting(64, 32);
    let cell = piece(0, 0, 16, 16);
    let house = piece(16, 0, 32, 32);
    assert!(is_cell(&c, &cell));
    assert!(!is_cell(&c, &house));
    // Moved by hand, each the other way; moved back, nothing kept by hand.
    move_to(&mut c, cell.rect(), false);
    move_to(&mut c, house.rect(), true);
    assert!(!is_cell(&c, &cell));
    assert!(is_cell(&c, &house));
    move_to(&mut c, cell.rect(), true);
    move_to(&mut c, house.rect(), false);
    assert!(is_cell(&c, &cell) && !is_cell(&c, &house));
    assert!(c.as_cells.is_empty() && c.as_assets.is_empty());
}

#[test]
fn a_piece_can_have_several_tags_each_put_on_once() {
    let mut c = cutting(64, 32);
    for _ in 0..2 {
        let name = free_tag_name(&c.tags);
        c.tags.push(PieceTag {
            name,
            pieces: Vec::new(),
        });
    }
    assert_eq!(c.tags[1].name, "Tag2");
    set_tag(&mut c, [0, 0, 16, 16], 0, true);
    set_tag(&mut c, [0, 0, 16, 16], 0, true);
    set_tag(&mut c, [0, 0, 16, 16], 1, true);
    assert_eq!(c.tags[0].pieces, vec![[0, 0, 16, 16]], "once");
    assert_eq!(c.tags[1].pieces, vec![[0, 0, 16, 16]]);
    set_tag(&mut c, [0, 0, 16, 16], 0, false);
    assert!(c.tags[0].pieces.is_empty());
    set_tag(&mut c, [0, 0, 16, 16], 9, true);
}

#[test]
fn the_panel_draws_a_big_sheet_quickly_drawing_only_what_s_in_view() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-panel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(1024, 1024, image::Rgba([1, 2, 3, 255]))
        .save(folder.join("big.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.new_sheet_of("big.png");
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let draw = |editor: &mut Editor| {
        let started = std::time::Instant::now();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let area = ui.max_rect();
            editor.sheet_centre(ui, area);
            editor.sheet_pieces_panel(ui, area);
        });
        out.textures_delta.clear();
        started.elapsed()
    };
    draw(&mut editor);
    let took = draw(&mut editor);
    let page = editor.sheet_page.as_ref().unwrap();
    assert_eq!(page.sheet_for_tests().pieces.len(), 4096, "64 × 64 cells");
    if !cfg!(debug_assertions) {
        assert!(
            took < std::time::Duration::from_millis(50),
            "a frame took {took:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn tags_and_sorting_are_saved_with_the_sheet_and_dropped_for_pieces_gone() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-tags-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([1, 2, 3, 255]))
        .save(folder.join("town.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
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
    {
        let cutting = editor
            .sheet_page
            .as_mut()
            .unwrap()
            .cutting
            .as_mut()
            .unwrap();
        cutting.tags.push(PieceTag {
            name: "Ground".into(),
            pieces: vec![[0, 0, 16, 16], [16, 0, 16, 16], [99, 0, 16, 16]],
        });
        move_to(cutting, [16, 0, 16, 16], false);
    }
    draw(&mut editor);
    assert!(editor.save_sheet());
    editor.sheet_page = None;
    editor.open_sheet("TownSheet.csheet");
    draw(&mut editor);
    let sheet = editor.sheet_page.as_ref().unwrap().sheet_for_tests();
    assert_eq!(sheet.tags[0].pieces, vec![[0, 0, 16, 16], [16, 0, 16, 16]]);
    assert_eq!(sheet.as_assets, vec![[16, 0, 16, 16]]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_piece_keeps_its_settings_renamed_and_tiles_naming_it_follow() {
    use crate::editor::sheet_page::{plain_tile, tiles_for};
    let mut grass = plain_tile("Grass", "pic", Some([0, 0, 16, 16]));
    grass.solid = false;
    grass.tag = "Farmable".into();
    let mut water = plain_tile("Water", "pic", Some([16, 0, 16, 16]));
    water.frames = vec!["Grass".into()];
    let had = vec![grass, water];
    // Grass renamed Meadow (same box), Water moved (same name).
    let pieces = vec![
        Piece {
            name: "Meadow".into(),
            x: 0,
            y: 0,
            w: 16,
            h: 16,
        },
        Piece {
            name: "Water".into(),
            x: 32,
            y: 0,
            w: 16,
            h: 16,
        },
        Piece {
            name: "Rock".into(),
            x: 48,
            y: 0,
            w: 16,
            h: 16,
        },
    ];
    let tiles = tiles_for(&pieces, "pic", &had);
    assert_eq!(tiles[0].name, "Meadow");
    assert!(!tiles[0].solid);
    assert_eq!(tiles[0].tag, "Farmable");
    assert_eq!(tiles[1].part, Some([32, 0, 16, 16]));
    assert_eq!(
        tiles[1].frames,
        vec!["Meadow".to_string()],
        "its frame followed"
    );
    assert_eq!(tiles[2], plain_tile("Rock", "pic", Some([48, 0, 16, 16])));
}

#[test]
fn a_piece_s_settings_are_saved_with_the_sheet_and_plain_pieces_are_not_written() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([1, 2, 3, 255]))
        .save(folder.join("town.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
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
    {
        let page = editor.sheet_page.as_mut().unwrap();
        let open = page.tiles.as_mut().unwrap();
        assert_eq!(open.map.tiles.len(), 2, "a tile a piece");
        let mut tiles = open.map.tiles.to_vec();
        tiles[1].solid = false;
        open.map.tiles = std::sync::Arc::new(tiles);
    }
    draw(&mut editor);
    assert!(editor.save_sheet());
    let text = std::fs::read_to_string(folder.join("TownSheet.csheet")).unwrap();
    assert_eq!(text.matches("[[setting]]").count(), 1, "{text}");
    editor.sheet_page = None;
    editor.open_sheet("TownSheet.csheet");
    draw(&mut editor);
    let open = editor.sheet_page.as_ref().unwrap().tiles.as_ref().unwrap();
    assert!(open.map.tiles[0].solid);
    assert!(!open.map.tiles[1].solid, "kept");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_right_click_on_a_marked_piece_is_for_every_marked_piece() {
    let mut c = cutting(64, 32);
    c.marked = [[0, 0, 16, 16], [16, 0, 16, 16], [32, 0, 16, 16]]
        .into_iter()
        .collect();
    assert_eq!(with_marked(&c, [16, 0, 16, 16]).len(), 3);
    assert_eq!(
        with_marked(&c, [48, 0, 16, 16]),
        vec![[48, 0, 16, 16]],
        "one not marked is for itself"
    );
}

#[test]
fn undo_and_redo_on_the_sheet_page_step_through_its_changes() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-undo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([1, 2, 3, 255]))
        .save(folder.join("town.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.new_sheet_of("town.png");
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let draw = |editor: &mut Editor| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let room = ui.max_rect();
            editor.sheet_centre(ui, room);
            editor.sheet_properties(ui, room);
        });
        out.textures_delta.clear();
    };
    draw(&mut editor);
    draw(&mut editor);
    editor
        .sheet_page
        .as_mut()
        .unwrap()
        .cutting
        .as_mut()
        .unwrap()
        .tags
        .push(PieceTag {
            name: "Ground".into(),
            pieces: vec![[0, 0, 16, 16]],
        });
    draw(&mut editor);
    draw(&mut editor);
    let tags = |e: &Editor| e.sheet_page.as_ref().unwrap().sheet_for_tests().tags.len();
    assert_eq!(tags(&editor), 1);
    editor.carry_out(crate::editor::Command::Undo);
    draw(&mut editor);
    draw(&mut editor);
    assert_eq!(tags(&editor), 0, "undone");
    editor.carry_out(crate::editor::Command::Redo);
    draw(&mut editor);
    assert_eq!(tags(&editor), 1, "redone");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn undo_takes_back_a_collision_change_on_the_sheet_page() {
    let folder = std::env::temp_dir().join(format!("cas-sheet-undo-col-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([1, 2, 3, 255]))
        .save(folder.join("town.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.new_sheet_of("town.png");
    editor.sheet_page.as_mut().unwrap().collision_mode = true;
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    let draw = |editor: &mut Editor| {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let room = ui.max_rect();
            editor.sheet_centre(ui, room);
            editor.sheet_properties(ui, room);
        });
        out.textures_delta.clear();
    };
    draw(&mut editor);
    draw(&mut editor);
    let change = |editor: &mut Editor, f: &dyn Fn(&mut game::tiles::Tile)| {
        let open = editor.sheet_page.as_mut().unwrap().tiles.as_mut().unwrap();
        let mut tiles = open.map.tiles.to_vec();
        f(&mut tiles[0]);
        open.map.tiles = std::sync::Arc::new(tiles);
    };
    let tile = |e: &Editor| {
        e.sheet_page
            .as_ref()
            .unwrap()
            .tiles
            .as_ref()
            .unwrap()
            .map
            .tiles[0]
            .clone()
    };
    change(&mut editor, &|t| {
        t.outline = vec![[0.0, 0.0], [16.0, 0.0], [8.0, 16.0]]
    });
    draw(&mut editor);
    change(&mut editor, &|t| t.outline[2] = [8.0, 8.0]);
    draw(&mut editor);
    change(&mut editor, &|t| t.solid = false);
    draw(&mut editor);
    editor.carry_out(crate::editor::Command::Undo);
    draw(&mut editor);
    assert!(tile(&editor).solid, "solid again");
    editor.carry_out(crate::editor::Command::Undo);
    draw(&mut editor);
    assert_eq!(tile(&editor).outline[2], [8.0, 16.0], "the point back");
    editor.carry_out(crate::editor::Command::Undo);
    draw(&mut editor);
    assert!(tile(&editor).outline.is_empty(), "no outline");
    editor.carry_out(crate::editor::Command::Redo);
    draw(&mut editor);
    assert_eq!(tile(&editor).outline.len(), 3, "redone");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_collision_point_moves_when_the_drag_counts_only_once_the_mouse_has_left_it() {
    use crate::ui::test_window::Window;
    let folder = std::env::temp_dir().join(format!("cas-sheet-point-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([1, 2, 3, 255]))
        .save(folder.join("town.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.new_sheet_of("town.png");
    let mut window = Window::new();
    window.frame(vec![], |ui| editor.sheet_centre(ui, ui.max_rect()));
    {
        let open = editor.sheet_page.as_mut().unwrap().tiles.as_mut().unwrap();
        let mut tiles = open.map.tiles.to_vec();
        tiles[0].outline = vec![[2.0, 2.0], [14.0, 2.0], [14.0, 14.0], [2.0, 14.0]];
        open.map.tiles = std::sync::Arc::new(tiles);
        open.tile = Some(0);
        open.outline = Some(crate::editor::tile_map_page::OutlineEdit::of(0));
    }
    let mut room = egui::Rect::NOTHING;
    window.frame(vec![], |ui| {
        room = ui.max_rect();
        editor.sheet_centre(ui, room);
    });
    let (shown, zoom) = crate::editor::tile_map_page::outline_view(room, [16, 16]);
    let corner = shown.min + egui::vec2(2.0, 2.0) * zoom;
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    // The press is on the point; the drag only counts some way off it.
    let far = corner + egui::vec2(-zoom * 2.0, -zoom * 2.0);
    let events = [
        vec![egui::Event::PointerMoved(corner)],
        vec![button(corner, true)],
        vec![egui::Event::PointerMoved(far)],
        vec![egui::Event::PointerMoved(far)],
        vec![button(far, false)],
    ];
    for frame in events {
        window.frame(frame, |ui| editor.sheet_centre(ui, room));
    }
    let open = editor.sheet_page.as_ref().unwrap().tiles.as_ref().unwrap();
    assert_eq!(
        open.map.tiles[0].outline[0],
        [0.0, 0.0],
        "moved to the cell's corner"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_sheet_keeps_its_size_when_a_panel_grows_over_it_until_f_fits_it_again() {
    let mut c = cutting(64, 32);
    let ctx = egui::Context::default();
    // The picture's texture belongs to the context it's drawn in.
    c.texture = ctx.load_texture(
        "board",
        egui::ColorImage::filled([1, 1], egui::Color32::WHITE),
        egui::TextureOptions::NEAREST,
    );
    let zoom_in = |c: &mut Cutting, height: f32| {
        let mut zoom = 0.0;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let board = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(600.0, height));
            zoom = crate::editor::cut_picture::draw_board(ui, board, c, &pieces_of(c)).zoom;
        });
        out.textures_delta.clear();
        zoom
    };
    let first = zoom_in(&mut c, 400.0);
    assert_eq!(first, 9.0, "fitted in whole steps");
    // The drawer dragged up: the board is a quarter as high.
    assert_eq!(zoom_in(&mut c, 100.0), first, "never zoomed by the panel");
    // F fits it to the board as it is now.
    c.settled_fit = None;
    assert_eq!(zoom_in(&mut c, 100.0), 2.0);
}

#[test]
fn a_circle_is_moved_by_dragging_it_over_its_piece_kept_inside_it() {
    use crate::ui::test_window::Window;
    let folder = std::env::temp_dir().join(format!("cas-sheet-round-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([1, 2, 3, 255]))
        .save(folder.join("town.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.new_sheet_of("town.png");
    let mut window = Window::new();
    let mut room = egui::Rect::NOTHING;
    window.frame(vec![], |ui| {
        room = ui.max_rect();
        editor.sheet_centre(ui, room);
    });
    {
        let page = editor.sheet_page.as_mut().unwrap();
        page.collision_mode = true;
        let cutting = page.cutting.as_mut().unwrap();
        cutting.marked = [[0, 0, 16, 16]].into_iter().collect();
        let open = page.tiles.as_mut().unwrap();
        let mut tiles = open.map.tiles.to_vec();
        let round = game::tiles::RoundShape::circle([8.0, 8.0], 6.0);
        tiles[0].outline = round.outline();
        tiles[0].round = Some(round);
        open.map.tiles = std::sync::Arc::new(tiles);
    }
    window.frame(vec![], |ui| editor.sheet_centre(ui, room));
    let (fit, offset) = editor
        .sheet_page
        .as_ref()
        .unwrap()
        .cutting
        .as_ref()
        .unwrap()
        .settled_fit
        .unwrap();
    let board = room.shrink(crate::ui::theme::size::GAP * 2.0);
    let at = |x: f32, y: f32| board.min + offset + egui::vec2(x, y) * fit;
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    // Dragged from its middle to the piece's top left corner.
    let events = [
        vec![egui::Event::PointerMoved(at(8.0, 8.0))],
        vec![button(at(8.0, 8.0), true)],
        vec![egui::Event::PointerMoved(at(4.0, 4.0))],
        vec![egui::Event::PointerMoved(at(0.0, 0.0))],
        vec![button(at(0.0, 0.0), false)],
        vec![],
    ];
    for frame in events {
        window.frame(frame, |ui| editor.sheet_centre(ui, room));
    }
    let page = editor.sheet_page.as_ref().unwrap();
    let tile = &page.tiles.as_ref().unwrap().map.tiles[0];
    let round = tile.round.unwrap();
    assert_eq!(round.centre, [3.0, 3.0], "as far as it fits");
    assert_eq!(tile.outline, round.outline(), "its outline follows");
    assert_eq!(
        page.cutting.as_ref().unwrap().marked.len(),
        1,
        "the drag marked nothing else"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_marked_cell_dragged_by_its_edge_grows_into_an_asset_keeping_its_name_and_tags() {
    use crate::ui::test_window::Window;
    let mut c = cutting(64, 16);
    let mut window = Window::new();
    c.texture = window.ctx().load_texture(
        "board",
        egui::ColorImage::filled([1, 1], egui::Color32::WHITE),
        egui::TextureOptions::NEAREST,
    );
    let first = [0, 0, 16, 16];
    c.marked = [first].into_iter().collect();
    c.picked_cell = Some(first);
    c.tags.push(PieceTag {
        name: "Ground".into(),
        pieces: vec![first],
    });
    let name = pieces_of(&c)[0].name.clone();
    let board = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(560.0, 300.0));
    let frame = |c: &mut Cutting, events: Vec<egui::Event>, window: &mut Window| {
        window.frame(events, |ui| {
            let response = ui.interact(board, ui.id().with("board"), egui::Sense::click_and_drag());
            let place =
                crate::editor::cut_picture::draw_board(ui, board, c, &pieces_of(c)).pointer();
            crate::editor::cut_picture::resize_marked(ui, &response, &place, c);
        });
    };
    frame(&mut c, vec![], &mut window);
    let (fit, offset) = c.settled_fit.unwrap();
    let at = |x: f32, y: f32| board.min + offset + egui::vec2(x, y) * fit;
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    // The right edge, dragged half a cell to the right.
    for events in [
        vec![egui::Event::PointerMoved(at(16.0, 8.0))],
        vec![button(at(16.0, 8.0), true)],
        vec![egui::Event::PointerMoved(at(20.0, 8.0))],
        vec![egui::Event::PointerMoved(at(24.0, 8.0))],
        vec![button(at(24.0, 8.0), false)],
        vec![],
    ] {
        frame(&mut c, events, &mut window);
    }
    let grown = [0, 0, 24, 16];
    let pieces = pieces_of(&c);
    let piece = pieces.iter().find(|p| p.rect() == grown).expect("grown");
    assert_eq!(piece.name, name, "its name kept");
    assert!(!is_cell(&c, piece), "an Asset now");
    assert!(
        !pieces.iter().any(|p| p.rect() == [16, 0, 16, 16]),
        "the cell it grew over is covered"
    );
    assert_eq!(c.tags[0].pieces, vec![grown], "its tag followed");
    assert_eq!(c.marked.iter().copied().collect::<Vec<_>>(), vec![grown]);
    // Kept as a Cell after all.
    move_to(&mut c, grown, true);
    assert!(is_cell(&c, piece));
}

#[test]
fn marked_pieces_are_made_to_stand_up_together_and_kept_in_the_sheet() {
    use crate::ui::test_window::{Window, click};
    let mut map = game::tiles::TileMap::new("", [16, 16]);
    map.tiles = std::sync::Arc::new(vec![
        crate::editor::sheet_page::plain_tile("Fence", "town", Some([0, 0, 16, 16])),
        crate::editor::sheet_page::plain_tile("Tree", "town", Some([16, 0, 32, 48])),
    ]);
    let mut open = crate::editor::tile_map_page::OpenTileMap::new("Town.csheet", "town", map);
    let mut window = Window::high(400.0);
    let mut draw = |ui: &mut egui::Ui| {
        crate::editor::tile_map_page::standing_settings(ui, &mut open, &[0, 1]);
    };
    window.frame(vec![], &mut draw);
    let at = window.find("Stands up").center();
    click(&mut window, at, &mut draw);
    window.frame(vec![], &mut draw);
    window.find("Rows that block");
    assert_eq!(
        open.map.tiles.iter().map(|t| t.stands).collect::<Vec<_>>(),
        [1, 1]
    );
    let mut sheet = crate::sheet::Sheet::of("town");
    sheet.settings = open.map.tiles.to_vec();
    let back = crate::sheet::read(&crate::sheet::write(&sheet)).unwrap();
    assert_eq!(back.settings, sheet.settings);
}
