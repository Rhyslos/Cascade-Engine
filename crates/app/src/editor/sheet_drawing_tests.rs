use super::*;
use crate::editor::Editor;

const RED: Rgba<u8> = Rgba([200, 30, 30, 255]);
const BLUE: Rgba<u8> = Rgba([40, 90, 220, 255]);

/// An editor with the sheet of a picture open, of two 16-pixel cells: the
/// first red with a blue corner, the second empty. Its folder, to take away.
fn sheet_editor(tag: &str) -> (Editor, egui::Context, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("cas-draw-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let picture = image::RgbaImage::from_fn(32, 16, |x, y| match (x, y) {
        (0, 0) => BLUE,
        (0..=15, _) => RED,
        _ => CLEAR,
    });
    picture.save(folder.join("town.png")).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.new_sheet_of("town.png");
    let ctx = egui::Context::default();
    crate::ui::theme::apply(&ctx);
    draw(&mut editor, &ctx);
    (editor, ctx, folder)
}

fn draw(editor: &mut Editor, ctx: &egui::Context) {
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        editor.sheet_centre(ui, ui.max_rect());
    });
    out.textures_delta.clear();
}

/// A stroke with `tool` through `at`, in `ink`, then a frame of the page.
fn stroke(
    editor: &mut Editor,
    ctx: &egui::Context,
    tool: Tool,
    ink: Rgba<u8>,
    at: &[(i32, i32)],
    everywhere: bool,
) {
    let page = editor.sheet_page.as_mut().unwrap();
    let cutting = page.cutting.as_mut().unwrap();
    let pieces = super::super::cut_picture::pieces_of(cutting);
    page.drawing.on = true;
    page.drawing.colour = shares(ink);
    for at in at {
        page.drawing
            .press(cutting, &pieces, [0, 0, 32, 16], *at, tool, everywhere);
    }
    draw(editor, ctx);
}

fn pixel(editor: &Editor, x: u32, y: u32) -> Rgba<u8> {
    let page = editor.sheet_page.as_ref().unwrap();
    *page.cutting.as_ref().unwrap().picture.get_pixel(x, y)
}

fn pieces(editor: &Editor) -> Vec<String> {
    let sheet = editor.sheet_page.as_ref().unwrap().sheet_for_tests();
    sheet.pieces.iter().map(|p| p.name.clone()).collect()
}

#[test]
fn a_stroke_is_one_step_and_is_written_with_the_sheet() {
    let (mut editor, ctx, folder) = sheet_editor("stroke");
    assert!(editor.save_sheet());
    // A fast drag, off the picture's edge and back.
    let drag = [(2, 2), (2, 6), (-3, 6)];
    stroke(&mut editor, &ctx, Tool::Pencil, BLUE, &drag, false);
    for (x, y) in [(2, 2), (2, 4), (2, 6), (0, 6)] {
        assert_eq!(pixel(&editor, x, y), BLUE, "{x}, {y}");
    }
    assert!(editor.sheet_page.as_ref().unwrap().unsaved);
    editor.step_sheet(true);
    assert_eq!(pixel(&editor, 2, 4), RED);
    editor.step_sheet(false);
    assert_eq!(pixel(&editor, 2, 4), BLUE);
    let on_disk = || image::open(folder.join("town.png")).unwrap().to_rgba8();
    assert_eq!(*on_disk().get_pixel(2, 4), RED, "not before it's saved");
    assert!(editor.save_sheet());
    assert_eq!(*on_disk().get_pixel(2, 4), BLUE);
    // The file changing is the page's own doing: the steps are kept.
    draw(&mut editor, &ctx);
    editor.step_sheet(true);
    assert_eq!(pixel(&editor, 2, 4), RED);
    assert!(editor.save_sheet());
    assert_eq!(*on_disk().get_pixel(2, 4), RED);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_fill_stays_in_its_piece_and_joined_unless_asked_for_everywhere() {
    let (mut editor, ctx, folder) = sheet_editor("fill");
    // Cut off by a line, only one side fills.
    let line = [(0, 8), (15, 8)];
    stroke(&mut editor, &ctx, Tool::Pencil, BLUE, &line, false);
    let ink = Rgba([1, 2, 3, 255]);
    stroke(&mut editor, &ctx, Tool::Fill, ink, &[(5, 5)], false);
    assert_eq!(pixel(&editor, 5, 5), ink);
    assert_eq!(pixel(&editor, 5, 12), RED);
    editor.step_sheet(true);
    stroke(&mut editor, &ctx, Tool::Fill, ink, &[(5, 5)], true);
    assert_eq!(pixel(&editor, 5, 12), ink);
    assert_eq!(pixel(&editor, 0, 0), BLUE);
    assert_eq!(pixel(&editor, 20, 5), CLEAR, "the next cell is left alone");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn drawing_in_an_empty_cell_makes_it_a_piece_and_undo_takes_it_back() {
    let (mut editor, ctx, folder) = sheet_editor("empty");
    assert_eq!(pieces(&editor), ["Town1"]);
    stroke(&mut editor, &ctx, Tool::Pencil, BLUE, &[(20, 5)], false);
    draw(&mut editor, &ctx);
    assert_eq!(pieces(&editor), ["Town1", "Town2"]);
    editor.step_sheet(true);
    draw(&mut editor, &ctx);
    assert_eq!(pixel(&editor, 20, 5), CLEAR);
    assert_eq!(pieces(&editor), ["Town1"]);
    // Rubbed out whole, a piece keeps its place and name.
    stroke(&mut editor, &ctx, Tool::Fill, CLEAR, &[(5, 5)], true);
    stroke(&mut editor, &ctx, Tool::Erase, RED, &[(0, 0)], false);
    draw(&mut editor, &ctx);
    assert_eq!(pieces(&editor), ["Town1"]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_press_that_changes_nothing_is_no_step_and_picking_takes_the_colour() {
    let (mut editor, ctx, folder) = sheet_editor("nothing");
    assert!(editor.save_sheet());
    stroke(&mut editor, &ctx, Tool::Pencil, RED, &[(5, 5)], false);
    stroke(&mut editor, &ctx, Tool::Erase, RED, &[(20, 5)], false);
    stroke(&mut editor, &ctx, Tool::Pick, RED, &[(0, 0)], false);
    let page = editor.sheet_page.as_ref().unwrap();
    assert_eq!(page.drawing.pixel(), BLUE);
    assert!(!page.unsaved && !page.can_step(true));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_change_made_outside_never_takes_what_s_drawn_here() {
    let (mut editor, ctx, folder) = sheet_editor("outside");
    assert!(editor.save_sheet());
    stroke(&mut editor, &ctx, Tool::Pencil, BLUE, &[(5, 5)], false);
    let page = editor.sheet_page.as_mut().unwrap();
    page.picture_changed = None;
    draw(&mut editor, &ctx);
    assert_eq!(pixel(&editor, 5, 5), BLUE);
    assert!(editor.message.as_deref().unwrap().contains("outside"));
    let _ = std::fs::remove_dir_all(&folder);
}
