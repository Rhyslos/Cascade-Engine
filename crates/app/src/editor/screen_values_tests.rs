//! Tests of the values tried on a screen's page.

use super::*;
use game::screens::Element;

fn text(name: &str, words_in: &str, at: [f32; 2]) -> Element {
    let mut text = Element::text(name);
    text.offset = at;
    if let Shows::Text { words, .. } = &mut text.shows {
        *words = words_in.to_string();
    }
    text
}

fn hud() -> Screen {
    let mut bar = Element::bar("Left");
    if let Shows::Bar { value, most, .. } = &mut bar.shows {
        *value = "Strength.left".to_string();
        *most = "Strength.most".to_string();
    }
    Screen {
        elements: vec![
            text("Time", "{Clock.time()}", [0.0, 0.0]),
            text("Gold", "[icon=Items.Gold] {Bag.gold} g", [0.0, 0.0]),
            text("Day", "{Clock.day} of {Clock.season}", [0.0, 0.0]),
            bar,
            Element::list("Slots"),
        ],
        ..Screen::default()
    }
}

fn played() -> ScreenState {
    let mut state = ScreenState::default();
    for (path, words) in [
        ("Hud.Time", "9:40 am"),
        ("Hud.Gold", "[icon=Items.Gold] 250 g"),
        ("Hud.Day", "3 of Spring"),
    ] {
        state.texts.insert(path.to_string(), words.to_string());
    }
    state.bars.insert("Hud.Left".to_string(), (72.0, 100.0));
    let slots = vec!["Hoe".to_string(), "Can".to_string()];
    state.items.insert("Hud.Slots".to_string(), slots);
    state
}

fn page() -> OpenScreen {
    OpenScreen::for_tests("Hud", hud())
}

#[test]
fn a_value_is_read_back_from_what_the_game_showed() {
    let values = reads("Hud", &hud(), &played()).values;
    let known: Vec<(&str, Option<&str>)> = values
        .iter()
        .map(|(code, value)| (code.as_str(), value.as_deref()))
        .collect();
    assert_eq!(
        known,
        [
            ("Clock.time()", Some("9:40 am")),
            ("Bag.gold", Some("250")),
            ("Clock.day", Some("3")),
            ("Clock.season", Some("Spring")),
            ("Strength.left", Some("72")),
            ("Strength.most", Some("100")),
        ]
    );
    // Words changed since: nothing is guessed.
    assert_eq!(read_back("Coins {Bag.gold}", "Gold 250"), []);
    assert_eq!(read_back("{A.one}{A.two}", "12"), []);
}

#[test]
fn what_s_tried_is_shown_over_what_the_game_last_showed() {
    let page = page();
    let mut trying = Trying::default();
    let state = trying.state(&page, &played());
    assert_eq!(state.texts["Hud.Gold"], "[icon=Items.Gold] 250 g");
    assert_eq!(state.bars["Hud.Left"], (72.0, 100.0));
    assert_eq!(state.items["Hud.Slots"], ["Hoe", "Can"]);
    trying.values.insert("Bag.gold".into(), "9".into());
    trying.values.insert("Strength.left".into(), "18".into());
    trying.items.insert("Slots".into(), 3);
    let state = trying.state(&page, &played());
    assert_eq!(state.texts["Hud.Gold"], "[icon=Items.Gold] 9 g");
    assert_eq!(state.bars["Hud.Left"], (18.0, 100.0));
    assert_eq!(state.items["Hud.Slots"], ["Hoe", "Can", "Hoe"]);
    assert_eq!(trying.count(), 3);
}

#[test]
fn never_played_the_values_names_stand_in_for_them() {
    let state = Trying::default().state(&page(), &ScreenState::default());
    assert_eq!(state.texts["Hud.Time"], "time");
    assert_eq!(state.texts["Hud.Gold"], "[icon=Items.Gold] gold g");
    assert_eq!(state.bars.get("Hud.Left"), None);
    assert_eq!(state.items["Hud.Slots"], ["Item 1", "Item 2", "Item 3"]);
}

#[test]
fn longest_and_empty_change_every_value() {
    let reads = reads("Hud", &hud(), &played());
    let mut trying = Trying::default();
    trying.longest(&reads);
    assert_eq!(trying.values["Bag.gold"], "99999");
    assert_eq!(trying.values["Clock.season"], "Spring Spring");
    assert_eq!(trying.items["Slots"], MANY_ITEMS);
    trying.empty(&reads);
    assert_eq!(trying.values["Bag.gold"], "0");
    assert_eq!(trying.values["Clock.season"], "");
    assert_eq!(trying.items["Slots"], 0);
}

#[test]
fn a_list_s_item_and_code_with_braces_or_quotes_in_it_are_kept_whole() {
    let shown = filled("{item} x{Bag.of(\"{\")} {open", |code| code.to_uppercase());
    assert_eq!(shown, "{item} xBAG.OF(\"{\") {open");
}

#[test]
fn words_that_run_into_each_other_are_found_and_a_shadow_isn_t() {
    let screen = Screen {
        elements: vec![
            text("Time", "11:20 pm", [0.0, 0.0]),
            text("Gold", "12480", [0.0, 0.0]),
            text("Shadow", "12480", [0.0, 0.0]),
            Element::panel("Back"),
        ],
        ..Screen::default()
    };
    let drawn = |element: usize, left: f32, words: &str| Drawn {
        element,
        rect: Rect::from_min_size(pos2(left, 0.0), vec2(50.0, 12.0)),
        item: None,
        words: words.to_string(),
        fade: 1.0,
    };
    let apart = [
        drawn(3, 0.0, ""),
        drawn(0, 0.0, "11:20 pm"),
        drawn(1, 60.0, "12480"),
        drawn(2, 61.0, "12480"),
    ];
    assert_eq!(overlaps(&screen, &apart), []);
    let into = [drawn(0, 0.0, "11:20 pm"), drawn(1, 40.0, "12480")];
    let found = overlaps(&screen, &into);
    assert_eq!((found.len(), found[0].0, found[0].1), (1, 0, 1));
    // One faded right out is in nobody's way.
    let mut faded = into;
    faded[1].fade = 0.0;
    assert_eq!(overlaps(&screen, &faded), []);
}

#[test]
fn a_part_shown_only_while_something_is_so_can_be_tried_both_ways() {
    let mut full = Element::panel("Full");
    full.shown_while = "Bag.isFull()".to_string();
    let screen = Screen {
        elements: vec![full],
        ..Screen::default()
    };
    let page = OpenScreen::for_tests("Hud", screen);
    let mut trying = Trying::default();
    let mut played = ScreenState::default();
    assert!(
        hidden_by(&trying.state(&page, &played)).is_empty(),
        "seen, to work on"
    );
    played.parts.insert("Hud.Full".into(), false);
    let hidden = hidden_by(&trying.state(&page, &played));
    assert!(hidden.contains("Hud.Full"));
    trying.values.insert("Bag.isFull()".into(), YES.into());
    assert!(hidden_by(&trying.state(&page, &played)).is_empty());
}
