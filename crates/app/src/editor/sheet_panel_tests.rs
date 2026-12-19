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
