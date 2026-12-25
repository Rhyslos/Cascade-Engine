//! Tests of the Screen page: its parts, settings, saving and drawing.

use super::super::screen_canvas::{Grab, resizable, resized};
use super::super::screen_card::{Way, set_way, way_of};
use super::super::screen_draw::{icon_key, words_with_pictures};
use super::super::screen_elements::{drop_element, kind_name};
use super::super::screen_pen::remove_point;
use super::super::screen_pieces::DraggedPiece;
use super::*;
use crate::ui::test_window::{Window, click, key, press, release};
use eframe::egui::pos2;
use game::screens::Pin;
use game::shapes::Point;

fn page(elements: Vec<Element>) -> OpenScreen {
    let screen = Screen {
        design: Some([320, 180]),
        elements,
        ..Screen::default()
    };
    OpenScreen::for_tests("Hud", screen)
}

#[test]
fn duplicating_a_part_copies_the_parts_in_it_counting_on_from_its_number() {
    let mut price = Element::text("Price");
    price.parent = Some("Ticket1".to_string());
    let mut coin = Element::picture("Coin");
    coin.parent = Some("Price".to_string());
    let mut page = page(vec![
        Element::panel("Ticket1"),
        price,
        coin,
        Element::text("Title"),
    ]);
    act_on(&mut page, 0, Act::Duplicate);
    let names: Vec<(&str, Option<&str>)> = page
        .screen
        .elements
        .iter()
        .map(|e| (e.name.as_str(), e.parent.as_deref()))
        .collect();
    assert_eq!(
        names,
        [
            ("Ticket1", None),
            ("Price", Some("Ticket1")),
            ("Coin", Some("Price")),
            ("Ticket2", None),
            ("Price2", Some("Ticket2")),
            ("Coin2", Some("Price2")),
            ("Title", None),
        ]
    );
    assert_eq!(page.picked, Some(3));
    // Only the copy at the top moves aside.
    assert_ne!(
        page.screen.elements[3].offset,
        page.screen.elements[0].offset
    );
    assert_eq!(
        page.screen.elements[4].offset,
        page.screen.elements[1].offset
    );
}

#[test]
fn a_screen_changed_outside_is_taken_in_and_its_own_save_is_not() {
    let folder = std::env::temp_dir().join(format!("cas-screen-outside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let first = Screen {
        design: Some([320, 180]),
        stays: false,
        keys: game::screens::Keys::WhileHeld,
        style: Default::default(),
        steps: false,
        player: Default::default(),
        elements: vec![Element::text("Gold")],
    };
    std::fs::write(folder.join("hud.cscreen"), screens::write(&first)).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.open_screen("hud.cscreen");
    // Saved here: nothing to take in.
    editor.save_screen();
    editor.message = None;
    editor.follow_screen_file();
    assert_eq!(editor.message, None);
    // Changed outside: taken in, and Ctrl + Z takes it back.
    let mut changed = first.clone();
    changed.elements.push(Element::text("Lives"));
    std::fs::write(folder.join("hud.cscreen"), screens::write(&changed)).unwrap();
    editor.follow_screen_file();
    let page = editor.screen_page.as_ref().unwrap();
    assert_eq!(page.screen.elements.len(), 2);
    assert_eq!(
        editor.message.as_deref(),
        Some("hud changed outside, taken in")
    );
    editor.step_screen(true);
    assert_eq!(
        editor.screen_page.as_ref().unwrap().screen.elements.len(),
        1
    );
    // A file that doesn't read is left alone.
    std::fs::write(folder.join("hud.cscreen"), "not a screen {").unwrap();
    editor.follow_screen_file();
    assert_eq!(
        editor.screen_page.as_ref().unwrap().screen.elements.len(),
        1
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_screen_s_settings_are_in_properties_and_a_change_there_is_a_step() {
    let mut editor = Editor::headless();
    editor.screen_page = Some(page(vec![Element::text("Gold")]));
    editor.screen_page.as_mut().unwrap().picked = Some(0);
    let mut window = Window::high(800.0);
    let slot = Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 780.0));
    let mut draw = |ui: &mut Ui| editor.screen_properties(ui, slot);
    window.frame(vec![], &mut draw);
    let name = window.find("Element's name");
    assert!(name.is_positive(), "the picked element's settings show");
    click(&mut window, name.center(), &mut draw);
    window.frame(
        vec![eframe::egui::Event::Key {
            key: eframe::egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: eframe::egui::Modifiers::COMMAND,
        }],
        &mut draw,
    );
    window.frame(vec![eframe::egui::Event::Text("Coins".into())], &mut draw);
    window.frame(
        crate::ui::test_window::key(eframe::egui::Key::Enter),
        &mut draw,
    );
    window.frame(vec![], &mut draw);
    let page = editor.screen_page.as_mut().unwrap();
    assert_eq!(page.screen.elements[0].name, "Coins");
    let mut now = page.screen.clone();
    assert!(page.steps.step(true, &mut now), "one step to undo");
}

#[test]
fn a_screen_behind_another_keeps_its_undo() {
    let folder = std::env::temp_dir().join(format!("cas-undo-behind-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let screen = |words: &str| {
        screens::write(&Screen {
            design: None,
            stays: false,
            keys: game::screens::Keys::WhileHeld,
            style: Default::default(),
            steps: false,
            player: Default::default(),
            elements: vec![Element::text(words)],
        })
    };
    std::fs::write(folder.join("Hud.cscreen"), screen("Gold")).unwrap();
    std::fs::write(folder.join("Shop.cscreen"), screen("Buy")).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.open_screen("Hud.cscreen");
    let page = editor.screen_page.as_mut().unwrap();
    let was = page.screen.clone();
    page.screen.elements.clear();
    page.steps.note(was);
    editor.open_screen("Shop.cscreen");
    editor.open_screen("Hud.cscreen");
    let hud = editor.screen_page.as_mut().unwrap();
    assert!(hud.step(true), "Hud's undo came back with it");
    assert_eq!(hud.screen.elements.len(), 1);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_hex_typed_for_a_panel_s_fill_is_kept_with_enter() {
    let mut editor = Editor::headless();
    editor.screen_page = Some(page(vec![Element::panel("Box")]));
    editor.screen_page.as_mut().unwrap().picked = Some(0);
    let mut window = Window::high(800.0);
    let slot = Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 780.0));
    let mut draw = |ui: &mut Ui| editor.screen_properties(ui, slot);
    window.frame(vec![], &mut draw);
    let fill = window.find("Fill").center();
    click(&mut window, fill, &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let hex = window.find("Hex").center();
    click(&mut window, hex, &mut draw);
    window.frame(
        vec![eframe::egui::Event::Key {
            key: eframe::egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: eframe::egui::Modifiers::COMMAND,
        }],
        &mut draw,
    );
    window.frame(vec![eframe::egui::Event::Text("#204060".into())], &mut draw);
    window.frame(
        crate::ui::test_window::key(eframe::egui::Key::Enter),
        &mut draw,
    );
    for _ in 0..3 {
        window.frame(vec![], &mut draw);
    }
    let Shows::Panel { fill, .. } = &editor.screen_page.as_ref().unwrap().screen.elements[0].shows
    else {
        panic!("a panel");
    };
    assert_eq!(
        [fill[0], fill[1], fill[2]].map(|v| (v * 255.0).round() as u8),
        [0x20, 0x40, 0x60]
    );
}

#[test]
fn a_corner_dragged_moves_only_its_own_sides_whatever_the_pin() {
    let moved = vec2(10.0, 4.0);
    // Pinned top left: the right and bottom grow, the offset stays.
    let (off, size) = resized(
        Pin::TopLeft,
        [5.0, 5.0],
        [20.0, 10.0],
        Grab::BottomRight,
        moved,
    );
    assert_eq!((off, size), ([5.0, 5.0], [30.0, 14.0]));
    // Pinned bottom right: its offset is from there, so it shrinks.
    let (off, size) = resized(
        Pin::BottomRight,
        [5.0, 5.0],
        [20.0, 10.0],
        Grab::BottomRight,
        moved,
    );
    assert_eq!((off, size), ([-5.0, 1.0], [30.0, 14.0]));
    // Pinned top left, dragging the top-left corner moves the offset.
    let (off, size) = resized(Pin::TopLeft, [5.0, 5.0], [20.0, 10.0], Grab::TopLeft, moved);
    assert_eq!((off, size), ([15.0, 9.0], [10.0, 6.0]));
    // In the middle, half of it.
    let (off, size) = resized(Pin::Middle, [0.0, 0.0], [20.0, 10.0], Grab::Right, moved);
    assert_eq!((off, size), ([5.0, 0.0], [30.0, 10.0]));
}

#[test]
fn a_box_never_turns_inside_out() {
    let (off, size) = resized(
        Pin::TopLeft,
        [5.0, 5.0],
        [20.0, 10.0],
        Grab::Left,
        vec2(100.0, 0.0),
    );
    assert_eq!(size, [1.0, 10.0]);
    assert_eq!(off, [24.0, 5.0]);
    let (_, size) = resized(
        Pin::TopLeft,
        [5.0, 5.0],
        [20.0, 10.0],
        Grab::Bottom,
        vec2(0.0, -50.0),
    );
    assert_eq!(size, [20.0, 1.0]);
}

#[test]
fn a_one_line_text_sizes_itself_unless_it_shares_its_parent() {
    let mut gold = Element::text("Gold");
    if let Shows::Text { fit, .. } = &mut gold.shows {
        *fit = screens::Fit::OneLine;
    }
    assert!(!resizable(&gold));
    gold.size_share = [1.0, 0.0];
    assert!(resizable(&gold), "a share of its parent sizes it");
    assert!(resizable(&Element::picture("Coin")));
}

#[test]
fn duplicating_and_deleting_from_the_menu() {
    let mut panel = Element::panel("Box");
    panel.offset = [10.0, 10.0];
    let mut inside = Element::picture("Coin");
    inside.parent = Some("Box".to_string());
    let mut page = page(vec![panel, inside]);
    act_on(&mut page, 0, Act::Duplicate);
    // The box and the coin in it, copied after them.
    assert_eq!(page.screen.elements.len(), 4);
    assert_eq!(page.picked, Some(2));
    let copy = &page.screen.elements[2];
    assert_eq!(copy.name, "Box2");
    assert_eq!(copy.offset, [18.0, 18.0]);
    assert_eq!(page.screen.elements[3].parent.as_deref(), Some("Box2"));
    // Deleting the first: what sat in it sits on the screen.
    act_on(&mut page, 0, Act::Delete);
    assert_eq!(page.screen.elements.len(), 3);
    assert_eq!(page.screen.elements[0].parent, None);
    assert_eq!(page.picked, None);
    act_on(&mut page, 0, Act::Rename);
    assert_eq!((page.picked, page.focus), (Some(0), Some(Focus::Name)));
}

#[test]
fn a_part_dropped_in_the_list_goes_into_a_holder_or_beside_a_part() {
    let mut panel = Element::panel("Box");
    panel.offset = [1.0, 1.0];
    let gold = Element::text("Gold");
    let coin = Element::picture("Coin");
    let mut page = page(vec![panel, gold, coin]);
    // Onto the panel: it sits in it.
    drop_element(&mut page, 2, Some(0));
    let coin = page
        .screen
        .elements
        .iter()
        .find(|e| e.name == "Coin")
        .unwrap();
    assert_eq!(coin.parent.as_deref(), Some("Box"));
    // Onto the text: beside it, just before it, on the screen.
    let at = page
        .screen
        .elements
        .iter()
        .position(|e| e.name == "Coin")
        .unwrap();
    let gold_at = page
        .screen
        .elements
        .iter()
        .position(|e| e.name == "Gold")
        .unwrap();
    drop_element(&mut page, at, Some(gold_at));
    let names: Vec<&str> = page
        .screen
        .elements
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["Box", "Coin", "Gold"]);
    assert_eq!(page.screen.elements[1].parent, None);
    // The panel can't go into a part inside it.
    drop_element(&mut page, 1, Some(0));
    drop_element(&mut page, 0, Some(2));
    assert_eq!(page.screen.elements[0].name, "Box");
    assert_eq!(page.screen.elements[0].parent, None);
    // Under the rows: onto the screen.
    drop_element(&mut page, 2, None);
    assert_eq!(page.screen.elements[2].parent, None);
    assert_eq!(kind_name(Element::popup), "Popup");
}

/// An editor with a screen of `elements` open, and the area its page is
/// drawn over.
fn with_screen(elements: Vec<Element>) -> (Editor, Rect) {
    let mut editor = Editor::headless();
    editor.screen_page = Some(page(elements));
    editor.in_front = Front::Screen;
    let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 480.0));
    (editor, area)
}

/// A panel called `name`, `side` pixels a side, at `at`.
fn square(name: &str, at: [f32; 2], side: f32) -> Element {
    Element {
        offset: at,
        size: [side, side],
        ..Element::panel(name)
    }
}

/// Drags from `from` to `to` over a few frames, as a hand does.
fn drag(window: &mut Window, from: egui::Pos2, to: egui::Pos2, draw: &mut impl FnMut(&mut Ui)) {
    window.frame(press(from), &mut *draw);
    for share in [0.3, 0.7, 1.0] {
        let at = from + (to - from) * share;
        window.frame(vec![egui::Event::PointerMoved(at)], &mut *draw);
    }
    window.frame(release(to), &mut *draw);
    window.frame(vec![], &mut *draw);
}

#[test]
fn a_part_is_picked_resized_and_moved_on_the_canvas_each_one_step() {
    let (mut editor, area) = with_screen(vec![square("Coin", [40.0, 40.0], 40.0)]);
    editor.screen_view.snap = false;
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let coin = window.find("part Coin");
    let pixel = coin.width() / 40.0;
    click(&mut window, coin.center(), &mut draw);
    // Its corner: the top left stays.
    drag(
        &mut window,
        coin.max,
        coin.max + vec2(20.0, 10.0) * pixel,
        &mut draw,
    );
    // The part itself, a little at a time: no pixel is lost on the way.
    let coin = window.find("part Coin");
    drag(
        &mut window,
        coin.center(),
        coin.center() + vec2(7.0, -3.0) * pixel,
        &mut draw,
    );
    let page = editor.screen_page.as_mut().unwrap();
    assert_eq!(page.picked, Some(0));
    assert_eq!(page.screen.elements[0].offset, [47.0, 37.0]);
    assert_eq!(page.screen.elements[0].size, [60.0, 50.0]);
    assert!(page.unsaved);
    assert!(page.step(true));
    assert_eq!(page.screen.elements[0].offset, [40.0, 40.0]);
    assert!(page.step(true));
    assert_eq!(page.screen.elements[0].size, [40.0, 40.0]);
    assert!(!page.can_step(true), "two drags, two steps");
}

#[test]
fn the_arrows_move_what_s_picked_ctrl_d_copies_it_and_esc_lets_go() {
    let mut coin = square("Coin", [10.0, 10.0], 20.0);
    coin.pin = Pin::BottomRight;
    let (mut editor, area) = with_screen(vec![coin]);
    editor.screen_page.as_mut().unwrap().picked = Some(0);
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    window.frame(key(egui::Key::ArrowRight), &mut draw);
    window.frame(key(egui::Key::ArrowUp), &mut draw);
    window.frame(key(egui::Key::ArrowUp), &mut draw);
    let mut copy = key(egui::Key::D);
    if let egui::Event::Key { modifiers, .. } = &mut copy[0] {
        *modifiers = egui::Modifiers::COMMAND;
    }
    window.frame(copy, &mut draw);
    window.frame(key(egui::Key::Escape), &mut draw);
    let page = editor.screen_page.as_ref().unwrap();
    // Pinned to the right, moving right brings it nearer that edge.
    assert_eq!(page.screen.elements[0].offset, [9.0, 12.0]);
    let names: Vec<&str> = page
        .screen
        .elements
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["Coin", "Coin2"]);
    assert_eq!(page.picked, None);
}

#[test]
fn a_dragged_part_lands_in_line_with_the_one_beside_it() {
    let still = square("Still", [100.0, 20.0], 30.0);
    let moving = square("Moving", [20.0, 100.0], 40.0);
    let (mut editor, area) = with_screen(vec![still, moving]);
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let from = window.find("part Moving");
    let pixel = from.width() / 40.0;
    // Two pixels short of the other's left edge, and far from any row.
    drag(
        &mut window,
        from.center(),
        from.center() + vec2(78.0, 13.0) * pixel,
        &mut draw,
    );
    let page = editor.screen_page.as_ref().unwrap();
    assert_eq!(page.screen.elements[1].offset[0], 100.0);
}

#[test]
fn a_piece_dropped_on_the_screen_becomes_a_picture_there() {
    let mut page = page(vec![Element::picture("Coin")]);
    let piece = DraggedPiece {
        picture: "abc".to_string(),
        piece: Some("Coin".to_string()),
        size: [16, 12],
        name: "Coin".to_string(),
    };
    drop_piece(&mut page, &piece, [50.0, 40.0], [320.0, 180.0]);
    let coin = &page.screen.elements[1];
    assert_eq!((coin.name.as_str(), page.picked), ("Coin2", Some(1)));
    assert_eq!((coin.offset, coin.size), ([42.0, 34.0], [16.0, 12.0]));
    let shows = Shows::Picture {
        picture: "abc".to_string(),
        piece: Some("Coin".to_string()),
    };
    assert_eq!(coin.shows, shows);
}

#[test]
fn a_part_folded_away_hides_what_s_in_it() {
    let mut inner = Element::text("Gold");
    inner.parent = Some("Box".to_string());
    let (mut editor, area) = with_screen(vec![Element::panel("Box"), inner]);
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_elements(ui, area);
    window.frame(vec![], &mut draw);
    assert!(window.find("Gold").is_positive());
    let arrow = window.find("Box").left_center() + vec2(size::ROW_PAD + 3.0, 0.0);
    click(&mut window, arrow, &mut draw);
    let page = editor.screen_page.as_ref().unwrap();
    assert!(page.folded.contains("Box"));
    assert_eq!(page.picked, None, "folding isn't picking");
}

#[test]
fn pictures_among_words_the_game_sets_are_found_too() {
    let worded = |mut part: Element, words_in: &str| {
        if let Shows::Text { words, .. } | Shows::Button { words, .. } = &mut part.shows {
            *words = words_in.to_string();
        }
        part
    };
    let mut slot = worded(Element::button("Slot"), "[icon=Items.{item}]");
    slot.parent = Some("Slots".to_string());
    let screen = Screen {
        elements: vec![
            worded(Element::text("Gold"), "[icon=Items.Gold] 5"),
            worded(Element::text("Day"), "Monday"),
            Element::list("Slots"),
            slot,
        ],
        ..Screen::default()
    };
    let found = |set: Option<&game::bridge::ScreenState>| -> Vec<String> {
        words_with_pictures("Hud", &screen, set)
    };
    // On its own page, those written in it.
    assert_eq!(found(None)[0], "[icon=Items.Gold] 5");
    // Playing, those shown: code's words, and each of a list's items.
    let mut state = game::bridge::ScreenState::default();
    state
        .texts
        .insert("Hud.Day".into(), "[icon=Items.Sun] Monday".into());
    state
        .items
        .insert("Hud.Slots".into(), vec!["Hoe".into(), "Can".into()]);
    assert_eq!(
        found(Some(&state)),
        [
            "[icon=Items.Gold] 5",
            "[icon=Items.Sun] Monday",
            "[icon=Items.Hoe]",
            "[icon=Items.Can]"
        ]
    );
    // What's set in place of a picture has none, and another screen's
    // words aren't this one's.
    state.texts.insert("Hud.Gold".into(), "broke".into());
    state
        .texts
        .insert("Shop.Day".into(), "[icon=Items.Hay]".into());
    assert!(
        found(Some(&state))
            .iter()
            .all(|words| !words.contains("Gold") && !words.contains("Hay"))
    );
}

/// A screen with no pictures of its own still loads those code puts in
/// its words.
#[test]
fn a_picture_only_code_names_is_loaded() {
    let folder = std::env::temp_dir().join(format!("cas-code-icons-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    image::RgbaImage::new(4, 4)
        .save(folder.join("Coin.png"))
        .unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    let shown = [(
        "Hud".to_string(),
        Screen {
            elements: vec![Element::text("Gold")],
            ..Screen::default()
        },
    )];
    let mut state = game::bridge::ScreenState::default();
    state
        .texts
        .insert("Hud.Gold".into(), "[icon=Coin] 5".into());
    let ctx = egui::Context::default();
    let key = (icon_key("Coin"), None);
    assert!(
        !editor
            .screen_pictures(&ctx, &shown, None)
            .contains_key(&key)
    );
    assert!(
        editor
            .screen_pictures(&ctx, &shown, Some(&state))
            .contains_key(&key)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// A row called Row with parts A, B and C in it, 20 pixels a side.
fn row_of_three() -> Vec<Element> {
    let mut row = square("Row", [10.0, 10.0], 100.0);
    row.flow = game::screens::Flow::Row;
    let mut all = vec![row];
    for name in ["A", "B", "C"] {
        let mut part = square(name, [0.0, 0.0], 20.0);
        part.parent = Some("Row".to_string());
        all.push(part);
    }
    all
}

#[test]
fn a_part_dragged_along_its_row_changes_places_and_only_moves_the_other_way() {
    let (mut editor, area) = with_screen(row_of_three());
    editor.screen_view.snap = false;
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let a = window.find("part A");
    let pixel = a.width() / 20.0;
    // Past B's middle, not C's, and down a little.
    drag(
        &mut window,
        a.center(),
        a.center() + vec2(25.0, 4.0) * pixel,
        &mut draw,
    );
    let page = editor.screen_page.as_ref().unwrap();
    let names: Vec<&str> = page
        .screen
        .elements
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["Row", "B", "A", "C"]);
    assert_eq!(page.picked, Some(2), "still the one dragged");
    assert_eq!(page.screen.elements[2].offset, [0.0, 4.0]);
    let [a, b] = ["part A", "part B"].map(|n| window.find(n));
    assert!(a.left() > b.left());
}

#[test]
fn resizing_a_box_that_fits_sets_the_side_dragged_from_how_big_it_was() {
    let mut parts = row_of_three();
    (parts[0].fits, parts[0].size) = ([true, true], [1.0, 1.0]);
    let (mut editor, area) = with_screen(parts);
    editor.screen_view.snap = false;
    editor.screen_page.as_mut().unwrap().picked = Some(0);
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let row = window.find("part Row");
    let pixel = row.width() / 60.0;
    drag(
        &mut window,
        row.right_center(),
        row.right_center() + vec2(10.0, 0.0) * pixel,
        &mut draw,
    );
    let row = &editor.screen_page.as_ref().unwrap().screen.elements[0];
    assert_eq!((row.fits, row.size[0]), ([false, true], 70.0));
}

#[test]
fn how_big_a_part_is_goes_from_one_way_to_another_and_back() {
    let mut part = square("Box", [6.0, 7.0], 30.0);
    set_way(&mut part, 0, Way::Fill, Some([30.0, 30.0]));
    assert_eq!(way_of(&part, 0), Way::Fill);
    assert_eq!((part.size, part.offset), ([0.0, 30.0], [0.0, 7.0]));
    set_way(&mut part, 0, Way::Fit, Some([300.0, 30.0]));
    assert_eq!([way_of(&part, 0), way_of(&part, 1)], [Way::Fit, Way::Set]);
    // Set again from how big it's drawn, so nothing jumps.
    set_way(&mut part, 0, Way::Set, Some([41.6, 30.0]));
    assert_eq!((way_of(&part, 0), part.size[0]), (Way::Set, 42.0));
    // Only a box can fit what's in it.
    let mut coin = Element::picture("Coin");
    coin.fits = [true, true];
    assert_eq!(way_of(&coin, 0), Way::Set);
}

#[test]
fn the_pad_pins_the_picked_part() {
    let (mut editor, _) = with_screen(vec![square("Box", [0.0, 0.0], 30.0)]);
    editor.screen_page.as_mut().unwrap().picked = Some(0);
    let slot = Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 780.0));
    let mut window = Window::high(800.0);
    let mut draw = |ui: &mut Ui| editor.screen_properties(ui, slot);
    window.frame(vec![], &mut draw);
    let corner = window.find("Pinned to: Bottom right");
    click(&mut window, corner.center(), &mut draw);
    let page = editor.screen_page.as_ref().unwrap();
    assert_eq!(page.screen.elements[0].pin, Pin::BottomRight);
}

#[test]
fn a_panel_drawn_out_is_pinned_to_the_corner_it_s_nearest_and_the_tool_put_down() {
    let (mut editor, area) = with_screen(vec![square("Still", [0.0, 0.0], 10.0)]);
    editor.screen_view.snap = false;
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let still = window.find("part Still");
    let pixel = still.width() / 10.0;
    window.frame(key(egui::Key::Num2), &mut draw);
    // From its bottom right to its top left, in the screen's far corner.
    let at = |x: f32, y: f32| still.min + vec2(x, y) * pixel;
    drag(&mut window, at(310.0, 170.0), at(270.0, 150.0), &mut draw);
    assert_eq!(editor.screen_tool, ScreenTool::Select);
    let page = editor.screen_page.as_ref().unwrap();
    let panel = &page.screen.elements[1];
    assert_eq!((panel.name.as_str(), page.picked), ("Panel", Some(1)));
    assert_eq!((panel.pin, panel.offset), (Pin::BottomRight, [10.0, 10.0]));
    assert_eq!(panel.size, [40.0, 20.0]);
}

#[test]
fn what_s_drawn_on_a_panel_sits_in_it_and_a_click_puts_down_one_as_it_comes() {
    let (mut editor, area) = with_screen(vec![square("Box", [20.0, 20.0], 120.0)]);
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let place = window.find("part Box");
    window.frame(key(egui::Key::Num8), &mut draw);
    click(&mut window, place.min + vec2(4.0, 4.0), &mut draw);
    let page = editor.screen_page.as_ref().unwrap();
    let button = &page.screen.elements[1];
    assert_eq!(button.parent.as_deref(), Some("Box"));
    assert_eq!(button.size, Element::button("Button").size);
    assert_eq!(page.focus, Some(Focus::Words), "its words are typed next");
    // A text goes where it was put, however wide its words are.
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(key(egui::Key::Num6), &mut draw);
    let pixel = place.width() / 120.0;
    click(
        &mut window,
        place.min + vec2(110.0, 50.0) * pixel,
        &mut draw,
    );
    let text = &editor.screen_page.as_ref().unwrap().screen.elements[2];
    assert_eq!((text.pin, text.offset), (Pin::TopLeft, [110.0, 50.0]));
}

#[test]
fn a_line_drawn_up_goes_up_and_only_the_line_itself_is_picked() {
    let (mut editor, area) = with_screen(vec![square("Still", [0.0, 0.0], 10.0)]);
    editor.screen_view.snap = false;
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let still = window.find("part Still");
    let at = |x: f32, y: f32| still.min + vec2(x, y) * still.width() / 10.0;
    window.frame(key(egui::Key::Num4), &mut draw);
    drag(&mut window, at(40.0, 100.0), at(120.0, 40.0), &mut draw);
    click(&mut window, at(50.0, 45.0), &mut draw);
    // In its box, but not on it.
    let page = editor.screen_page.as_mut().unwrap();
    assert_eq!(page.picked, None);
    let line = &page.screen.elements[1];
    let Shows::Shape { points, closed, .. } = &line.shows else {
        panic!("a line is a shape");
    };
    assert_eq!((points[0].at, points[1].at), ([0.0, 1.0], [1.0, 0.0]));
    assert!(!closed && line.size == [80.0, 60.0]);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    click(&mut window, at(80.0, 70.0), &mut draw);
    assert_eq!(editor.screen_page.as_ref().unwrap().picked, Some(1));
}

/// The points of the page's part at `at`, a shape, and whether it's closed.
fn shape_at(editor: &Editor, at: usize) -> (Vec<game::shapes::Point>, bool) {
    let page = editor.screen_page.as_ref().unwrap();
    match &page.screen.elements[at].shows {
        Shows::Shape { points, closed, .. } => (points.clone(), *closed),
        other => panic!("{other:?} isn't a shape"),
    }
}

#[test]
fn the_pen_draws_a_shape_with_a_bend_and_its_points_move_after() {
    let (mut editor, area) = with_screen(vec![square("Still", [0.0, 0.0], 10.0)]);
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let still = window.find("part Still");
    let pixel = still.width() / 10.0;
    let at = |x: f32, y: f32| still.min + vec2(x, y) * pixel;
    window.frame(key(egui::Key::Num5), &mut draw);
    click(&mut window, at(40.0, 40.0), &mut draw);
    click(&mut window, at(100.0, 40.0), &mut draw);
    // The third is dragged down: the line bends there.
    drag(&mut window, at(100.0, 80.0), at(100.0, 100.0), &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    let (points, closed) = shape_at(&editor, 1);
    assert_eq!((points.len(), closed), (3, true));
    assert!(points[2].bends() && !points[0].bends());
    assert_eq!(editor.screen_page.as_ref().unwrap().picked, Some(1));
    let near = |a: egui::Pos2, b: egui::Pos2| a.distance(b) < 0.5;
    let drawn = window.find("part Shape");
    assert!(near(drawn.min, at(40.0, 40.0)), "{drawn:?}");
    // Its first point dragged out to the left and up: the box grows with
    // it, and the others stay where they are.
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    drag(&mut window, at(40.0, 40.0), at(30.0, 35.0), &mut draw);
    let grown = window.find("part Shape");
    assert!(near(grown.min, at(30.0, 35.0)), "{grown:?}");
    let (points, _) = shape_at(&editor, 1);
    let second = grown.min + grown.size() * egui::Vec2::from(points[1].at);
    assert!(near(second, at(100.0, 40.0)), "{second:?}");
}

#[test]
fn a_click_on_a_shape_s_line_adds_a_point_alt_rounds_one_and_delete_takes_it() {
    let mut flat = Element::shape(
        "Flat",
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            .map(Point::sharp)
            .to_vec(),
        true,
    );
    (flat.offset, flat.size) = ([20.0, 20.0], [100.0, 60.0]);
    let (mut editor, area) = with_screen(vec![flat]);
    editor.screen_page.as_mut().unwrap().picked = Some(0);
    editor.screen_tool = ScreenTool::Pen;
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let flat = window.find("part Flat");
    click(&mut window, flat.center_top(), &mut draw);
    window.frame(vec![], &mut draw);
    let (points, _) = shape_at(&editor, 0);
    assert_eq!(points.len(), 5);
    assert_eq!(points[1].at, [0.5, 0.0]);
    let page = editor.screen_page.as_mut().unwrap();
    assert_eq!(page.pen.point, Some(1));
    // Alt on it makes it round, and again sharp.
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    let alt = vec![egui::Event::ModifiersChanged(egui::Modifiers::ALT)];
    window.frame(alt, &mut draw);
    click(&mut window, flat.center_top(), &mut draw);
    assert!(shape_at(&editor, 0).0[1].bends());
    // Taken away: the shape stays.
    assert!(remove_point(editor.screen_page.as_mut().unwrap()));
    assert_eq!(shape_at(&editor, 0).0.len(), 4);
    assert_eq!(
        editor.screen_page.as_ref().unwrap().screen.elements.len(),
        1
    );
}

#[test]
fn esc_lets_go_of_the_pen_s_drawing_before_the_pen() {
    let (mut editor, area) = with_screen(Vec::new());
    editor.screen_tool = ScreenTool::Pen;
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    click(&mut window, area.center(), &mut draw);
    window.frame(key(egui::Key::Escape), &mut draw);
    assert_eq!(editor.screen_tool, ScreenTool::Pen);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(key(egui::Key::Escape), &mut draw);
    assert_eq!(editor.screen_tool, ScreenTool::Select);
    assert!(
        editor
            .screen_page
            .as_ref()
            .unwrap()
            .screen
            .elements
            .is_empty()
    );
}

#[test]
fn shift_picks_more_and_they_move_copy_and_go_together() {
    let parts = vec![
        square("A", [10.0, 10.0], 20.0),
        square("B", [60.0, 10.0], 20.0),
        Element {
            pin: Pin::TopRight,
            ..square("C", [10.0, 60.0], 20.0)
        },
    ];
    let (mut editor, area) = with_screen(parts);
    editor.screen_view.snap = false;
    let mut window = Window::high(480.0);
    let mut draw = |ui: &mut Ui| editor.screen_page(ui, area, None);
    window.frame(vec![], &mut draw);
    let [a, b, c] = ["part A", "part B", "part C"].map(|n| window.find(n));
    let pixel = a.width() / 20.0;
    let shift = |on: bool| {
        egui::Event::ModifiersChanged(match on {
            true => egui::Modifiers::SHIFT,
            false => egui::Modifiers::NONE,
        })
    };
    click(&mut window, a.center(), &mut draw);
    window.frame(vec![shift(true)], &mut draw);
    click(&mut window, b.center(), &mut draw);
    click(&mut window, c.center(), &mut draw);
    // Again lets go of it alone.
    click(&mut window, b.center(), &mut draw);
    window.frame(vec![shift(false)], &mut draw);
    let to = a.center() + vec2(5.0, 3.0) * pixel;
    drag(&mut window, a.center(), to, &mut draw);
    let page = editor.screen_page.as_mut().unwrap();
    let offsets: Vec<[f32; 2]> = page.screen.elements.iter().map(|e| e.offset).collect();
    // The one pinned to the right goes the same way on the screen.
    assert_eq!(offsets, [[15.0, 13.0], [60.0, 10.0], [5.0, 63.0]]);
    assert!(page.step(true));
    assert_eq!(page.screen.elements[2].offset, [10.0, 60.0], "one step");
    assert_eq!(page.all_picked(), [0, 2]);
    act_on(page, 0, Act::Duplicate);
    let names = |page: &OpenScreen| -> Vec<String> {
        page.screen
            .elements
            .iter()
            .map(|e| e.name.clone())
            .collect()
    };
    assert_eq!(names(page), ["A", "A2", "B", "C", "C2"]);
    assert_eq!(page.all_picked(), [1, 4], "the copies are picked");
    act_on(page, 1, Act::Delete);
    assert_eq!(names(page), ["A", "B", "C"]);
    assert!(page.all_picked().is_empty());
}

#[test]
fn a_part_in_another_one_picked_goes_with_it_once() {
    let inside = Element {
        parent: Some("Box".to_string()),
        ..square("In", [2.0, 2.0], 5.0)
    };
    let mut page = page(vec![
        square("Box", [0.0, 0.0], 50.0),
        inside,
        square("C", [80.0, 0.0], 9.0),
    ]);
    page.pick(Some(0));
    page.pick_more(1);
    page.pick_more(2);
    assert_eq!(page.picked_tops(), ["C", "Box"]);
    // Picking one alone, then the last again, doesn't bring them all back.
    page.pick(Some(0));
    page.pick(Some(2));
    assert_eq!(page.all_picked(), [2]);
}
