use super::*;

fn working() -> Working {
    let lines = |pairs: &[(&str, &str)]| {
        Lines(
            pairs
                .iter()
                .map(|(k, w)| (k.to_string(), w.to_string()))
                .collect(),
        )
    };
    Working {
        all: Translations {
            languages: vec![
                (
                    "en".into(),
                    lines(&[("Shop.Welcome", "Welcome!"), ("Menu.Continue", "Continue")]),
                ),
                (
                    "nb".into(),
                    lines(&[("Shop.Welcome", "Velkommen!"), ("Old.Gone", "Borte")]),
                ),
            ],
        },
        spoken: Default::default(),
    }
}

fn keys(rows: Vec<Row>) -> Vec<String> {
    rows.into_iter().map(|r| r.key).collect()
}

#[test]
fn the_grid_shows_every_key_found_and_missing() {
    let w = working();
    let rows = w.rows("", false, 1);
    assert_eq!(
        keys(rows.clone()),
        ["Menu.Continue", "Shop.Welcome", "Old.Gone"]
    );
    // A line only Norsk has is marked: the main language lacks it.
    assert!(rows[2].not_in_main && !rows[0].not_in_main);
    // Searching keys and words, any case.
    assert_eq!(keys(w.rows("velkom", false, 1)), ["Shop.Welcome"]);
    assert_eq!(keys(w.rows("MENU", false, 1)), ["Menu.Continue"]);
    // Missing only: what Norsk lacks.
    assert_eq!(keys(w.rows("", true, 1)), ["Menu.Continue"]);
}

#[test]
fn lines_are_set_taken_out_renamed_and_deleted_in_every_language() {
    let mut w = working();
    assert!(w.set_line(1, "Menu.Continue", "Fortsett"));
    assert!(!w.set_line(1, "Menu.Continue", "Fortsett"));
    assert_eq!(w.line(1, "Menu.Continue"), Some("Fortsett"));
    assert!(w.set_line(1, "Menu.Continue", ""));
    assert_eq!(w.line(1, "Menu.Continue"), None);
    w.rename_key("Shop.Welcome", "Shop.Hello").unwrap();
    assert_eq!(w.line(0, "Shop.Hello"), Some("Welcome!"));
    assert_eq!(w.line(1, "Shop.Hello"), Some("Velkommen!"));
    assert!(
        w.rename_key("Shop.Hello", "Menu.Continue")
            .unwrap_err()
            .contains("already")
    );
    assert!(
        w.rename_key("Shop.Hello", "2bad")
            .unwrap_err()
            .contains("can't be")
    );
    w.delete_key("Shop.Hello");
    assert_eq!(keys(w.rows("", false, 1)), ["Menu.Continue", "Old.Gone"]);
    assert_eq!(w.add_key().as_deref(), Some("New.Line"));
    assert_eq!(w.add_key().as_deref(), Some("New.Line2"));
}

#[test]
fn the_spreadsheet_goes_out_and_back_in() {
    let mut w = working();
    w.set_line(0, "Shop.Welcome", "Welcome, \"friend\", come in");
    let csv = w.to_csv();
    assert!(csv.starts_with("key,en,nb"), "{csv}");
    let mut back = working();
    back.set_line(0, "Shop.Welcome", "");
    let changed = back.import_csv(&csv).unwrap();
    assert_eq!(changed, 1);
    assert_eq!(
        back.line(0, "Shop.Welcome"),
        Some("Welcome, \"friend\", come in")
    );
    // Empty cells change nothing; unknown languages and bad keys are left
    // out.
    let changed = back
        .import_csv("key,nb,de\nMenu.Continue,Fortsett,Weiter\n2bad,x,y\nShop.Welcome,,\n")
        .unwrap();
    assert_eq!(changed, 1);
    assert_eq!(back.line(1, "Menu.Continue"), Some("Fortsett"));
    assert_eq!(back.line(1, "Shop.Welcome"), Some("Velkommen!"));
    assert!(back.import_csv("name,en\n").unwrap_err().contains("key"));
    assert!(back.import_csv("").is_err());
}

#[test]
fn languages_are_named_by_their_code() {
    assert_eq!(language_name("nb"), "Norsk");
    assert_eq!(language_name("PT-br"), "Português (Brasil)");
    assert_eq!(language_name("xx"), "xx");
}

mod grid_tests {
    use super::*;
    use crate::editor::translations_page::{TranslationsPage, grid};
    use crate::ui::test_window::{self, Window};
    use eframe::egui::{Event, Key, Rect, pos2};

    fn page() -> TranslationsPage {
        TranslationsPage {
            working: working(),
            beside: 1,
            ..TranslationsPage::default()
        }
    }

    fn draw(window: &mut Window, page: &mut TranslationsPage, events: Vec<Event>) -> Vec<usize> {
        let mut changed = Vec::new();
        window.frame(events, |ui| {
            let area = Rect::from_min_size(pos2(0.0, 0.0), ui.available_size());
            changed = grid(ui, area, page).0;
        });
        changed
    }

    #[test]
    fn a_click_on_a_heading_sorts_the_rows_by_it() {
        let mut window = Window::new();
        let mut page = page();
        draw(&mut window, &mut page, vec![]);
        for y in (0..120).step_by(4) {
            let at = pos2(20.0, y as f32);
            draw(&mut window, &mut page, test_window::press(at));
            draw(&mut window, &mut page, test_window::release(at));
            if page.sort.is_some() {
                break;
            }
        }
        assert_eq!(
            page.sort,
            Some(crate::editor::table_page::Sort {
                place: 0,
                rising: true
            })
        );
    }

    #[test]
    fn a_click_on_a_missing_line_types_it_and_enter_keeps_it() {
        let mut window = Window::new();
        let mut page = page();
        draw(&mut window, &mut page, vec![]);
        // The Norsk column, down the rows until a click starts typing in
        // the first row's missing line (Menu.Continue).
        let width = 600.0;
        let mut found = false;
        for y in (40..300).step_by(6) {
            let at = pos2(width * 5.0 / 6.0, y as f32);
            draw(&mut window, &mut page, test_window::press(at));
            draw(&mut window, &mut page, test_window::release(at));
            // Passing over the headings sorts by them: back to the own order.
            page.sort = None;
            if page.typing.is_some() {
                found = true;
                break;
            }
        }
        assert!(found, "no cell took the click");
        let (key, column, _, _) = page.typing.clone().unwrap();
        assert_eq!((key.as_str(), column), ("Menu.Continue", 2));
        // The field takes the keyboard on the frame after the click.
        draw(&mut window, &mut page, vec![]);
        draw(&mut window, &mut page, vec![Event::Text("Fortsett".into())]);
        let changed = draw(&mut window, &mut page, test_window::key(Key::Enter));
        assert_eq!(changed, [1]);
        assert_eq!(page.working.line(1, "Menu.Continue"), Some("Fortsett"));
        assert!(page.typing.is_none());
    }
}

#[test]
fn a_conversation_s_lines_are_shown_and_exported_their_main_words_its_own() {
    let mut working = working();
    working
        .spoken
        .insert("Gardener.hello".to_string(), "Oh! A new face.".to_string());
    if let Some((_, nb)) = working.all.languages.get_mut(1) {
        nb.0.insert("Gardener.hello".to_string(), "Å! Et nytt fjes.".to_string());
    }
    let rows = working.rows("", false, 1);
    let row = rows.iter().find(|r| r.key == "Gardener.hello").unwrap();
    assert!(!row.not_in_main);
    assert_eq!(working.line(0, "Gardener.hello"), Some("Oh! A new face."));
    assert_eq!(working.line(1, "Gardener.hello"), Some("Å! Et nytt fjes."));
    // Missing only finds it where it isn't translated.
    working.all.languages[1].1.0.remove("Gardener.hello");
    assert!(
        working
            .rows("", true, 1)
            .iter()
            .any(|r| r.key == "Gardener.hello")
    );
    // Exported with the rest.
    let csv = working.to_csv();
    assert!(csv.contains("Gardener.hello,Oh! A new face."), "{csv}");
    // Its main words are the conversation's: not changed here.
    assert!(!working.set_line(0, "Gardener.hello", "Hello"));
    assert!(working.set_line(1, "Gardener.hello", "Hei"));
}
