use super::super::cut_picture::draw_board;
use super::*;
use crate::editor::Editor;
use crate::ui::test_window::Window;
use eframe::egui::{Event, Modifiers, PointerButton};
use std::path::PathBuf;

/// Two parts: `Left`, the picture's left half, shown where it is; `Low`,
/// the lower right quarter, shown further off. The upper right is in none.
const RIP: &str = r#"{"kind": "ripped sheet", "version": 2, "image": "town.png",
"width": 64, "height": 32, "view": {"width": 100, "height": 60, "label": 10}, "parts": [
{"name": "Left", "x": 0, "y": 0, "w": 32, "h": 32, "view_x": 4, "view_y": 12},
{"name": "Low", "x": 32, "y": 16, "w": 32, "h": 16, "view_x": 60, "view_y": 40}]}"#;

const HIGH: f32 = 420.0;

struct Page {
    editor: Editor,
    folder: PathBuf,
    window: Window,
}

impl Page {
    fn new(tag: &str, rip: Option<&str>) -> Self {
        let folder = std::env::temp_dir().join(format!("cas-rip-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let picture =
            image::RgbaImage::from_fn(64, 32, |x, y| image::Rgba([x as u8 * 3, y as u8, 9, 255]));
        picture.save(folder.join("town.png")).unwrap();
        if let Some(rip) = rip {
            std::fs::write(folder.join("town.rip"), rip).unwrap();
        }
        let mut editor = Editor::headless();
        editor.library = Some(crate::library::Library::open(&folder));
        editor.new_sheet_of("town.png");
        let mut page = Self {
            editor,
            folder,
            window: Window::high(HIGH),
        };
        page.frame(vec![]);
        page
    }

    fn frame(&mut self, events: Vec<Event>) {
        let editor = &mut self.editor;
        self.window
            .frame(events, |ui| editor.sheet_centre(ui, ui.max_rect()));
    }

    fn cutting(&mut self) -> &mut Cutting {
        let page = self.editor.sheet_page.as_mut().unwrap();
        page.cutting.as_mut().unwrap()
    }

    /// Where the view's pixel is on the screen, as fitted.
    fn at(&mut self, x: f32, y: f32) -> Pos2 {
        let board = Rect::from_min_size(Pos2::ZERO, vec2(600.0, HIGH)).shrink(size::GAP * 2.0);
        let (fit, offset) = self.cutting().settled_fit.unwrap();
        board.min + offset + vec2(x, y) * fit
    }

    fn drag(&mut self, from: Pos2, to: Pos2, button: PointerButton) {
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![press(from, true)]);
        if to != from {
            self.frame(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
            self.frame(vec![Event::PointerMoved(to)]);
        }
        self.frame(vec![press(to, false)]);
    }

    fn click(&mut self, at: Pos2) {
        self.drag(at, at, PointerButton::Primary);
    }

    fn marked(&mut self) -> Vec<[u32; 4]> {
        self.cutting().marked.iter().copied().collect()
    }

    /// The Library looking again, and a frame.
    fn look_again(&mut self) {
        let changes = self.editor.library.as_mut().unwrap().rescan();
        self.editor.show_files_anew(&changes.changed);
        self.frame(vec![]);
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_click_in_a_part_marks_the_piece_in_the_pictures_own_pixels() {
    let mut page = Page::new("click", Some(RIP));
    assert!(page.cutting().apart.shown().is_some());
    let at = page.at(62.0, 42.0);
    page.click(at);
    assert_eq!(page.marked(), [[32, 16, 16, 16]]);
    let at = page.at(4.0 + 20.0, 12.0 + 3.0);
    page.click(at);
    assert_eq!(page.marked(), [[16, 0, 16, 16]]);
    // The space between the parts, though the picture has a piece there.
    let at = page.at(50.0, 20.0);
    page.click(at);
    assert!(page.marked().is_empty());
}

#[test]
fn a_drag_stays_in_the_part_it_began_in() {
    let mut page = Page::new("drag", Some(RIP));
    let (from, to) = (page.at(20.0, 30.0), page.at(90.0, 55.0));
    page.drag(from, to, PointerButton::Primary);
    assert_eq!(page.marked(), [[16, 16, 16, 16]]);
    page.cutting().new_cell = true;
    let (from, to) = (page.at(62.0, 43.0), page.at(99.0, 59.0));
    page.drag(from, to, PointerButton::Primary);
    assert_eq!(page.marked(), [[34, 19, 30, 13]]);
}

#[test]
fn drawing_reaches_no_pixel_outside_the_part() {
    let mut page = Page::new("draw", Some(RIP));
    let before = page.cutting().picture.clone();
    page.editor.sheet_page.as_mut().unwrap().drawing.on = true;
    let (from, to) = (page.at(30.5, 20.5), page.at(45.0, 20.5));
    page.drag(from, to, PointerButton::Secondary);
    let after = &page.cutting().picture;
    let changed: Vec<[u32; 2]> = before
        .enumerate_pixels()
        .filter(|(x, y, was)| after.get_pixel(*x, *y) != *was)
        .map(|(x, y, _)| [x, y])
        .collect();
    let wanted: Vec<[u32; 2]> = (26..32).map(|x| [x, 8]).collect();
    assert_eq!(changed, wanted);
}

#[test]
fn plain_shows_the_whole_picture_and_changes_nothing_saved() {
    let mut page = Page::new("plain", Some(RIP));
    let sheet = |p: &Page| {
        let open = p.editor.sheet_page.as_ref().unwrap();
        crate::sheet::write(open.sheet_for_tests())
    };
    let ripped = sheet(&page);
    let at = page.window.find("Show: Plain").center();
    page.click(at);
    page.frame(vec![]);
    assert!(page.cutting().apart.plain);
    assert_eq!(sheet(&page), ripped);
    let at = page.at(50.0, 4.0);
    page.click(at);
    assert_eq!(page.marked(), [[48, 0, 16, 16]]);
}

#[test]
fn the_file_may_come_go_or_be_wrong_while_the_sheet_is_open() {
    let mut page = Page::new("reload", None);
    assert!(page.cutting().apart.rip.is_none());
    let file = page.folder.join("town.rip");
    std::fs::write(&file, RIP).unwrap();
    page.look_again();
    assert_eq!(page.cutting().apart.shown().unwrap().parts.len(), 2);
    std::fs::write(&file, RIP.replace("\"version\": 2", "\"version\": 9 ")).unwrap();
    page.look_again();
    assert!(page.cutting().apart.rip.is_none());
    assert!(page.cutting().apart.trouble.as_ref().unwrap().contains("9"));
    std::fs::remove_file(&file).unwrap();
    page.look_again();
    assert!(page.cutting().apart.trouble.is_none());
    let at = page.at(50.0, 4.0);
    page.click(at);
    assert_eq!(page.marked(), [[48, 0, 16, 16]]);
}

#[test]
fn an_area_no_part_shows_is_gone_to_on_the_whole_picture() {
    let mut page = Page::new("goto", Some(RIP));
    page.cutting().go_to = Some([34, 18, 2, 2]);
    page.frame(vec![]);
    assert!(!page.cutting().apart.plain);
    page.cutting().go_to = Some([40, 2, 2, 2]);
    page.frame(vec![]);
    assert!(page.cutting().apart.plain);
}

#[test]
fn thousands_of_parts_and_pieces_draw_quickly() {
    let side = 1024u32;
    let mut parts = Vec::new();
    for n in 0..4096u32 {
        let (x, y) = (n % 64 * 16, n / 64 * 16);
        let (vx, vy) = (n % 64 * 26 + 8, n / 64 * 34 + 18);
        parts.push(format!(
            r#"{{"name": "Cell {n}", "x": {x}, "y": {y}, "w": 16, "h": 16, "view_x": {vx}, "view_y": {vy}}}"#
        ));
    }
    let text = format!(
        r#"{{"kind": "ripped sheet", "version": 2, "width": {side}, "height": {side},
        "view": {{"width": 1700, "height": 2200, "label": 10}}, "parts": [{}]}}"#,
        parts.join(",")
    );
    let mut window = Window::high(900.0);
    let picture = image::RgbaImage::from_pixel(side, side, image::Rgba([9, 9, 9, 255]));
    let blank = egui::ColorImage::filled([1, 1], egui::Color32::WHITE);
    let texture = window
        .ctx()
        .load_texture("big", blank, egui::TextureOptions::NEAREST);
    let mut cutting = Cutting::new("big", picture, texture, "Big".into());
    cutting.apart.rip = Some(crate::rip::read(&text, [side, side]).unwrap());
    let pieces = super::super::cut_picture::pieces_of(&cutting);
    assert_eq!(pieces.len(), 4096);
    let mut left_out = 1;
    let start = std::time::Instant::now();
    for _ in 0..5 {
        window.frame(vec![], |ui| {
            left_out = draw_board(ui, ui.max_rect(), &mut cutting, &pieces).left_out(&pieces);
        });
    }
    let each = start.elapsed() / 5;
    println!("{each:?} a frame");
    assert_eq!(left_out, 0);
    if !cfg!(debug_assertions) {
        assert!(each.as_millis() < 100, "{each:?}");
    }
}
