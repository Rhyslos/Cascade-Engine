use super::*;
use crate::editor::doc_tabs::Front;

#[test]
fn a_dragged_tab_lands_before_the_one_it_was_dropped_on_and_keeps_its_place() {
    let mut editor = Editor::headless();
    let shown = vec![DocTab::Level(0), DocTab::Clips, DocTab::Screen];
    let key = |e: &Editor, t| e.doc_tab_key(t);
    let screen = key(&editor, DocTab::Screen);
    editor.move_doc_tab(&shown, &screen, 0);
    assert_eq!(editor.tab_order[0], screen);
    assert_eq!(editor.tab_order.len(), 3);
    // To the end.
    let level = key(&editor, DocTab::Level(0));
    editor.move_doc_tab(&shown, &level, 3);
    assert_eq!(editor.tab_order.last(), Some(&level));
    // Shown in that order: the level's tab is the only one open here.
    assert_eq!(editor.open_doc_tabs(), vec![DocTab::Level(0)]);
}

#[test]
fn closing_others_keeps_the_one_asked_for() {
    let mut editor = Editor::headless();
    let tabs = editor.open_doc_tabs();
    assert_eq!(tabs, vec![DocTab::Level(0)]);
    editor.close_other_tabs(DocTab::Level(0));
    assert_eq!(editor.open_doc_tabs(), vec![DocTab::Level(0)]);
}

#[test]
fn a_second_screen_opens_on_a_tab_of_its_own_and_the_first_waits_behind() {
    let folder = std::env::temp_dir().join(format!("cas-two-screens-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let screen = |words: &str| {
        game::screens::write(&game::screens::Screen {
            design: None,
            stays: false,
            keys: game::screens::Keys::WhileHeld,
            style: Default::default(),
            steps: false,
            player: Default::default(),
            elements: vec![game::screens::Element::text(words)],
        })
    };
    std::fs::write(folder.join("Hud.cscreen"), screen("Gold")).unwrap();
    std::fs::write(folder.join("Shop.cscreen"), screen("Buy")).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.open_screen("Hud.cscreen");
    editor.open_screen("Shop.cscreen");
    let tabs = editor.open_doc_tabs();
    assert!(tabs.contains(&DocTab::Screen));
    assert!(tabs.contains(&DocTab::ScreenBehind(0)));
    let looks: Vec<String> = tabs
        .iter()
        .filter(|t| matches!(t, DocTab::Screen | DocTab::ScreenBehind(_)))
        .map(|t| editor.doc_tab_look(*t, &[]).1)
        .collect();
    assert_eq!(looks, ["Shop", "Hud"]);
    // Brought forward, Hud is in front and Shop waits behind.
    editor.doc_tab_forward(DocTab::ScreenBehind(0));
    assert_eq!(editor.screen_page.as_ref().unwrap().name(), "Hud");
    assert_eq!(editor.screens_behind[0].file(), "Shop.cscreen");
    assert!(editor.front() == Front::Screen);
    // Opening one already in front opens nothing more.
    editor.open_screen("Hud.cscreen");
    assert_eq!(editor.screens_behind.len(), 1);
    // Closing the one behind leaves the one in front.
    editor.doc_tab_close(DocTab::ScreenBehind(0));
    assert!(editor.screens_behind.is_empty());
    assert_eq!(editor.screen_page.as_ref().unwrap().name(), "Hud");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn every_tab_is_listed_at_the_strip_s_end_and_a_pick_brings_it_forward() {
    use crate::ui::test_window::{Window, click};
    let mut editor = Editor::headless();
    editor.add_tab();
    assert!(editor.tab_looks()[1].front);
    let mut window = Window::new();
    let mut draw = |ui: &mut Ui| editor.all_tabs_menu(ui);
    window.frame(vec![], &mut draw);
    let button = window.find("Every tab open");
    click(&mut window, button.center(), &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let row = window.find("Tab 1");
    click(&mut window, row.center(), &mut draw);
    assert!(editor.tab_looks()[0].front);
}

#[test]
fn a_page_waits_for_ctrl_s_and_closing_it_with_changes_asks_first() {
    let folder = std::env::temp_dir().join(format!("cas-page-by-hand-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let screen = game::screens::Screen::default();
    std::fs::write(folder.join("Hud.cscreen"), game::screens::write(&screen)).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.open_screen("Hud.cscreen");
    assert!(!editor.page_unsaved(DocTab::Screen));
    // A change: its tab shows the dot, and nothing is written yet.
    editor.screen_page.as_mut().unwrap().unsaved = true;
    assert_eq!(editor.first_unsaved_page(), Some(DocTab::Screen));
    assert!(editor.any_unsaved(), "quitting would ask");
    // Closing asks, and Cancel keeps it open.
    editor.close_page_asking(DocTab::Screen);
    assert!(editor.unsaved.asking.is_some());
    assert!(editor.screen_page.is_some());
    editor.unsaved.asking = None;
    // Ctrl + S saves it.
    assert!(editor.save_page_in_front());
    assert!(!editor.page_unsaved(DocTab::Screen));
    assert_eq!(editor.message.as_deref(), Some("Saved Hud"));
    // Saved, it closes without asking.
    editor.close_page_asking(DocTab::Screen);
    assert!(editor.screen_page.is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn play_saves_the_pages_changes_first_so_the_game_plays_what_they_show() {
    let folder = std::env::temp_dir().join(format!("cas-play-saves-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let screen = game::screens::Screen::default();
    std::fs::write(folder.join("Hud.cscreen"), game::screens::write(&screen)).unwrap();
    std::fs::write(folder.join("Shop.cscreen"), game::screens::write(&screen)).unwrap();
    let mut editor = Editor::headless();
    editor.library = Some(crate::library::Library::open(&folder));
    editor.open_screen("Hud.cscreen");
    editor.screen_page.as_mut().unwrap().unsaved = true;
    editor.open_screen("Shop.cscreen");
    assert_eq!(editor.first_unsaved_page(), Some(DocTab::ScreenBehind(0)));
    assert_eq!(editor.save_pages_for_play(), ["Hud"]);
    assert_eq!(editor.first_unsaved_page(), None);
    // Shop, in front before, is in front again.
    assert_eq!(editor.screen_page.as_ref().unwrap().name(), "Shop");
    let _ = std::fs::remove_dir_all(&folder);
}
