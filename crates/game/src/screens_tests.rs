use super::*;

fn hud() -> Screen {
    let mut gold = Element::text("Gold");
    if let Shows::Text { words, .. } = &mut gold.shows {
        *words = "Gold {Score.coins}".to_string();
    }
    let mut health = Element::bar("Health");
    health.pin = Pin::TopRight;
    if let Shows::Bar { value, most, .. } = &mut health.shows {
        *value = "Player.hp".to_string();
        *most = "Player.maxHp".to_string();
    }
    let title = Element::text("Title");
    Screen {
        design: None,
        stays: false,
        keys: Keys::Always,
        style: Default::default(),
        steps: false,
        player: Default::default(),
        elements: vec![gold, health, title, Element::picture("Coin")],
    }
}

#[test]
fn a_screen_reads_back_as_it_was_written() {
    let screen = hud();
    let text = write(&screen);
    assert!(text.contains("[[element]]"), "{text}");
    assert!(text.contains("kind = \"bar\""), "{text}");
    assert_eq!(read(&text).unwrap(), screen);
}

#[test]
fn elements_keep_their_place_from_their_pin() {
    let mut e = Element::bar("Health");
    e.offset = [4.0, 2.0];
    e.size = [60.0, 6.0];
    let at = |pin, e: &mut Element| {
        e.pin = pin;
        e.placed([320, 180], [0.0, 0.0]).0
    };
    assert_eq!(at(Pin::TopLeft, &mut e), [4.0, 2.0]);
    assert_eq!(at(Pin::TopRight, &mut e), [320.0 - 4.0 - 60.0, 2.0]);
    assert_eq!(at(Pin::BottomRight, &mut e), [256.0, 180.0 - 2.0 - 6.0]);
    assert_eq!(
        at(Pin::Middle, &mut e),
        [160.0 + 4.0 - 30.0, 90.0 + 2.0 - 3.0]
    );
    // A text is placed by the size it's laid out at.
    let t = Element::text("Gold");
    assert_eq!(
        t.placed([320, 180], [30.0, 10.0]),
        ([8.0, 8.0], [30.0, 10.0])
    );
}

#[test]
fn bad_screens_are_refused_in_plain_words() {
    let good = write(&hud());
    for (bad, said) in [
        (
            good.replace("name = \"Gold\"", "name = \"Health\""),
            "two elements",
        ),
        (
            good.replace("name = \"Gold\"", "name = \"2Gold\""),
            "can't use",
        ),
        (good.replace("format = 1", "format = 9"), "newer"),
        (
            "format = 1\n[[element]]\nname = \"A\"\nkind = \"wheel\"\n".to_string(),
            "damaged",
        ),
        (
            good.replacen("offset = [8.0, 8.0]", "offset = [8.0, 1e9]", 1),
            "out of range",
        ),
    ] {
        let why = read(&bad).unwrap_err().0;
        assert!(why.contains(said), "{said}: {why}");
    }
    assert!(read(&"x".repeat(MAX_BYTES + 1)).is_err());
}

#[test]
fn the_code_reads_only_values_from_the_game() {
    let (text, lines) = code(&[("Hud".to_string(), hud())]);
    assert!(
        text.contains("Screens.setText(ScreenPart.Hud.Gold, \"Gold {Score.coins}\");"),
        "{text}"
    );
    assert!(
        text.contains("Screens.setBar(ScreenPart.Hud.Health, Player.hp, Player.maxHp);"),
        "{text}"
    );
    assert!(!text.contains("Title"), "plain words aren't set: {text}");
    assert_eq!(
        lines,
        [
            (5, "Hud".to_string(), "Gold".to_string()),
            (6, "Hud".to_string(), "Health".to_string())
        ]
    );
    let line_5 = text.lines().nth(4).unwrap();
    assert!(line_5.contains("Gold"), "{line_5}");
}

/// A shop: a panel filling the screen but for 10 px each side, with a
/// title, a list of buttons and a pop-up over it all.
fn shop() -> Screen {
    let mut panel = Element::panel("Shop");
    panel.offset = [10.0, 10.0];
    panel.size = [-20.0, -20.0];
    panel.size_share = [1.0, 1.0];
    let mut title = Element::text("Title");
    title.parent = Some("Shop".to_string());
    title.pin = Pin::Top;
    title.offset = [0.0, 4.0];
    let mut list = Element::list("Goods");
    list.parent = Some("Shop".to_string());
    list.offset = [8.0, 20.0];
    list.size = [-16.0, -28.0];
    list.size_share = [1.0, 1.0];
    let mut good = Element::button("Good");
    good.parent = Some("Goods".to_string());
    good.offset = [0.0, 0.0];
    good.size = [0.0, 12.0];
    good.size_share = [1.0, 0.0];
    if let Shows::Button { words, heard, .. } = &mut good.shows {
        *words = "Buy {item}".to_string();
        *heard = "Bought".to_string();
    }
    let sure = Element::popup("Sure");
    Screen {
        design: Some([200, 100]),
        stays: false,
        keys: Keys::Always,
        style: Default::default(),
        steps: false,
        player: Default::default(),
        elements: vec![sure, panel, title, list, good],
    }
}

fn lay(
    screen: &Screen,
    design: [f32; 2],
    text_size: &dyn Fn(&Element, Option<usize>) -> [f32; 2],
    shown: &dyn Fn(&Element, Option<usize>) -> bool,
    items: &dyn Fn(&Element) -> usize,
) -> Vec<Laid> {
    screen.layout(
        design,
        &Asks {
            text_size,
            shown,
            items,
            look: &|_| PartLook::default(),
            button_height: &|_, _, _| None,
        },
    )
}

fn no_text(_: &Element, _: Option<usize>) -> [f32; 2] {
    [20.0, 8.0]
}

fn all_shown(e: &Element, _: Option<usize>) -> bool {
    !e.hidden
}

#[test]
fn panels_buttons_lists_and_popups_read_back_as_written() {
    let screen = shop();
    let text = write(&screen);
    assert!(text.contains("design = [200, 100]"), "{text}");
    assert!(text.contains("parent = \"Goods\""), "{text}");
    assert!(text.contains("kind = \"popup\""), "{text}");
    assert_eq!(read(&text).unwrap(), screen);
}

#[test]
fn parts_sit_in_their_parent_and_shares_fill_the_rest() {
    let screen = shop();
    let laid = lay(&screen, [200.0, 100.0], &no_text, &all_shown, &|_| 3);
    let at = |name: &str| {
        let n = screen.elements.iter().position(|e| e.name == name).unwrap();
        laid.iter().filter(move |l| l.element == n).map(|l| l.rect)
    };
    assert_eq!(at("Shop").next(), Some([10.0, 10.0, 180.0, 80.0]));
    // The title's middle is the panel's middle, 4 px from its top.
    assert_eq!(at("Title").next(), Some([90.0, 14.0, 20.0, 8.0]));
    assert_eq!(at("Goods").next(), Some([18.0, 30.0, 164.0, 52.0]));
    // A button for each item, 12 px tall and 2 px apart, as wide as the list.
    let goods: Vec<[f32; 4]> = at("Good").collect();
    assert_eq!(
        goods,
        vec![
            [18.0, 30.0, 164.0, 12.0],
            [18.0, 44.0, 164.0, 12.0],
            [18.0, 58.0, 164.0, 12.0]
        ]
    );
    let items: Vec<Option<usize>> = laid
        .iter()
        .filter(|l| screen.elements[l.element].name == "Good")
        .map(|l| l.item)
        .collect();
    assert_eq!(items, vec![Some(0), Some(1), Some(2)]);
}

#[test]
fn a_hidden_part_hides_what_it_holds_and_popups_go_on_top() {
    let screen = shop();
    let names = |laid: Vec<Laid>| -> Vec<String> {
        laid.iter()
            .map(|l| screen.elements[l.element].name.clone())
            .collect()
    };
    // The pop-up starts hidden.
    let laid = lay(&screen, [200.0, 100.0], &no_text, &all_shown, &|_| 1);
    assert_eq!(names(laid), ["Shop", "Title", "Goods", "Good"]);
    // Shown, it's drawn last, though it's first in the file.
    let laid = lay(&screen, [200.0, 100.0], &no_text, &|_, _| true, &|_| 1);
    assert_eq!(names(laid).last().unwrap(), "Sure");
    // The shop hidden hides all in it.
    let laid = lay(
        &screen,
        [200.0, 100.0],
        &no_text,
        &|e, _| e.name != "Shop",
        &|_| 1,
    );
    assert_eq!(names(laid), ["Sure"]);
    // A list with no items shows none of its parts.
    let laid = lay(&screen, [200.0, 100.0], &no_text, &all_shown, &|_| 0);
    assert_eq!(names(laid), ["Shop", "Title", "Goods"]);
    // However many items, a list shows no more than it may.
    let laid = lay(&screen, [200.0, 100.0], &no_text, &all_shown, &|_| {
        usize::MAX
    });
    assert_eq!(names(laid).len(), 3 + MOST_ITEMS);
}

#[test]
fn a_loop_of_parents_or_a_missing_one_puts_parts_on_the_screen() {
    let mut a = Element::panel("A");
    a.parent = Some("B".to_string());
    let mut b = Element::panel("B");
    b.parent = Some("A".to_string());
    let mut c = Element::panel("C");
    c.parent = Some("Gone".to_string());
    let mut d = Element::panel("D");
    d.parent = Some("D".to_string());
    let screen = Screen {
        design: None,
        stays: false,
        keys: Keys::Always,
        style: Default::default(),
        steps: false,
        player: Default::default(),
        elements: vec![a, b, c, d],
    };
    let laid = lay(&screen, [100.0, 100.0], &no_text, &all_shown, &|_| 1);
    assert_eq!(laid.len(), 4);
    assert!(laid.iter().all(|l| l.rect[0] == 8.0 && l.rect[1] == 8.0));
}

#[test]
fn a_design_is_scaled_to_fit_and_centred() {
    // 640 × 360 in a window twice as big and 100 px wider: scaled by two,
    // centred across.
    assert_eq!(
        fit(Some([640, 360]), [320, 180], [1380.0, 720.0]),
        (2.0, [50.0, 0.0])
    );
    // No design size: the game's picture's.
    assert_eq!(fit(None, [320, 180], [320.0, 200.0]), (1.0, [0.0, 10.0]));
    assert_eq!(fit(None, [0, 0], [0.0, 0.0]).0, 0.0);
}

#[test]
fn a_list_item_fills_in_its_words_and_isnt_set_by_game_code() {
    assert_eq!(with_item("Buy {item}", Some("Sword")), "Buy Sword");
    assert_eq!(with_item("Buy {item}", None), "Buy {item}");
    let (code, _) = code(&[("Shop".to_string(), shop())]);
    assert!(!code.contains("Good"), "{code}");
}

#[test]
fn bad_parts_are_refused_in_plain_words() {
    let good = write(&shop());
    for (bad, said) in [
        (
            good.replace("design = [200, 100]", "design = [2, 100]"),
            "design size",
        ),
        (
            good.replace("heard = \"Bought\"", "heard = \"1 Bought\""),
            "heard as",
        ),
        (
            good.replacen("size_share = [1.0, 1.0]", "size_share = [1.0, 99.0]", 1),
            "out of range",
        ),
        (
            good.replacen("corners = 6.0", "corners = -1.0", 1),
            "out of range",
        ),
    ] {
        assert_ne!(bad, good, "{said}");
        let why = read(&bad).unwrap_err().0;
        assert!(why.contains(said), "{said}: {why}");
    }
}

proptest::proptest! {
    #[test]
    fn any_text_reads_as_a_screen_or_says_why(text in ".{0,400}") {
        let _ = read(&text);
    }
}

#[test]
fn a_part_moved_faded_and_scaled_carries_what_it_holds() {
    let screen = shop();
    let look = |e: &Element| match e.name.as_str() {
        // The shop moved 5 right, at half size about its middle, half
        // faded; its title faded by half again.
        "Shop" => PartLook {
            offset: [5.0, 0.0],
            fade: 0.5,
            scale: 0.5,
        },
        "Title" => PartLook {
            fade: 0.5,
            ..PartLook::default()
        },
        _ => PartLook::default(),
    };
    let laid = screen.layout(
        [200.0, 100.0],
        &Asks {
            text_size: &no_text,
            shown: &all_shown,
            items: &|_| 1,
            look: &look,
            button_height: &|_, _, _| None,
        },
    );
    let at = |name: &str| {
        let n = screen.elements.iter().position(|e| e.name == name).unwrap();
        *laid.iter().find(|l| l.element == n).unwrap()
    };
    // The shop was 10, 10, 180 × 80; moved to 15, its middle is 105, 50.
    let shop = at("Shop");
    assert_eq!(shop.rect, [60.0, 30.0, 90.0, 40.0]);
    assert_eq!((shop.scale, shop.fade), (0.5, 0.5));
    // The title, at 95, 14 and 20 × 8 in the moved shop, is half as far
    // from its middle and half the size.
    let title = at("Title");
    assert_eq!(title.rect, [100.0, 32.0, 10.0, 4.0]);
    assert_eq!((title.scale, title.fade), (0.5, 0.25));
    // A list's button goes with it too.
    let good = at("Good");
    assert_eq!(good.rect, [64.0, 40.0, 82.0, 6.0]);
    // Nothing that isn't a number upsets it.
    let wild = |_: &Element| PartLook {
        offset: [0.0, 0.0],
        fade: f32::NAN,
        scale: f32::INFINITY,
    };
    let laid = screen.layout(
        [200.0, 100.0],
        &Asks {
            text_size: &no_text,
            shown: &all_shown,
            items: &|_| 1,
            look: &wild,
            button_height: &|_, _, _| None,
        },
    );
    assert!(
        laid.iter()
            .all(|l| l.rect.iter().all(|v| v.is_finite()) && l.fade == 1.0)
    );
}

fn run(words: &str, bold: bool, colour: Option<[f32; 4]>) -> Run {
    Run {
        words: words.to_string(),
        bold,
        colour,
        wave: false,
        icon: None,
        pause: 0.0,
    }
}

#[test]
fn markup_makes_words_bold_and_coloured() {
    let red = Some([1.0, 0.0, 0.0, 1.0]);
    assert_eq!(runs("plain"), [run("plain", false, None)]);
    assert_eq!(
        runs("a [b]bold[/b] word"),
        [
            run("a ", false, None),
            run("bold", true, None),
            run(" word", false, None)
        ]
    );
    // Inside each other, and `color` as well as `colour`.
    assert_eq!(
        runs("[color=#ff0000]red [b]and bold[/b][/color]!"),
        [
            run("red ", false, red),
            run("and bold", true, red),
            run("!", false, None)
        ]
    );
    // See-through as a fourth pair.
    assert_eq!(
        runs("[colour=#00000080]x[/colour]")[0].colour,
        Some([0.0, 0.0, 0.0, 128.0 / 255.0])
    );
    // `[[` is a plain bracket; unknown tags, stray closings and a bad
    // colour are drawn as written; a tag never closed carries on.
    assert_eq!(runs("[[b]"), [run("[b]", false, None)]);
    assert_eq!(runs("[shake]hi[/b]"), [run("[shake]hi[/b]", false, None)]);
    assert_eq!(
        runs("[colour=#zz0000]x"),
        [run("[colour=#zz0000]x", false, None)]
    );
    assert_eq!(runs("[b]to the end"), [run("to the end", true, None)]);
    assert_eq!(runs("an [open"), [run("an [open", false, None)]);
    assert_eq!(
        plain("[b]Mira[/b] says [colour=#ffffff]hi[/colour]"),
        "Mira says hi"
    );
    assert!(runs("").is_empty());
}

#[test]
fn a_text_s_font_fit_and_line_up_read_back_as_written() {
    let mut screen = shop();
    let mut words = Element::text("Words");
    if let Shows::Text {
        font, fit, align, ..
    } = &mut words.shows
    {
        *font = "Story".to_string();
        *fit = Fit::End;
        *align = Align::Middle;
    }
    screen.elements.push(words);
    let text = write(&screen);
    assert!(text.contains("fit = \"end\""), "{text}");
    assert!(text.contains("align = \"middle\""), "{text}");
    assert_eq!(read(&text).unwrap(), screen);
    // As made, none of the three is written.
    let plain = write(&hud());
    assert!(
        !plain.contains("fit =") && !plain.contains("font ="),
        "{plain}"
    );
    // A fitted text's box is its size, not its words'.
    let mut boxed = Element::text("Box");
    boxed.size = [100.0, 30.0];
    if let Shows::Text { fit, .. } = &mut boxed.shows {
        *fit = Fit::Wrap;
    }
    assert_eq!(
        boxed.place_in([0.0, 0.0, 320.0, 180.0], [5.0, 5.0])[2..],
        [100.0, 30.0]
    );
}

proptest::proptest! {
    #[test]
    fn any_words_split_into_runs_without_losing_plain_letters(words in "[a-z \\[\\]/=#0-9bcolr]{0,60}") {
        let found = runs(&words);
        // Never two runs in a row drawn the same way, and no empty ones.
        for pair in found.windows(2) {
            proptest::prop_assert!(pair[0].bold != pair[1].bold || pair[0].colour != pair[1].colour);
        }
        // Only a picture or a pause has no words.
        proptest::prop_assert!(found.iter().all(|r| !r.words.is_empty() || r.icon.is_some() || r.pause > 0.0));
        // Words without brackets come through whole.
        if !words.contains('[') {
            proptest::prop_assert_eq!(plain(&words), words);
        }
    }
}

#[test]
fn markup_waves_shows_pictures_and_pauses() {
    let found = runs("Hi [wave]there [b]you[/b][/wave][pause 0.5] [icon=Ui.Coin]5[pause=99]");
    let shown: Vec<(&str, bool, bool, Option<&str>, f32)> = found
        .iter()
        .map(|r| (r.words.as_str(), r.bold, r.wave, r.icon.as_deref(), r.pause))
        .collect();
    assert_eq!(
        shown,
        [
            ("Hi ", false, false, None, 0.0),
            ("there ", false, true, None, 0.0),
            ("you", true, true, None, 0.0),
            ("", false, false, None, 0.5),
            (" ", false, false, None, 0.0),
            ("", false, false, Some("Ui.Coin"), 0.0),
            ("5", false, false, None, 0.0),
            // A pause no longer than the longest.
            ("", false, false, None, LONGEST_PAUSE),
        ]
    );
    // A picture counts as one letter while typing out; a pause as none.
    let letters: usize = found.iter().map(Run::letters).sum();
    assert_eq!(letters, "Hi there you 5".chars().count() + 1);
    // A picture with no name, or a name with odd letters, and a pause with
    // no number, are drawn as written.
    assert_eq!(runs("[icon=]").len(), 1);
    assert_eq!(runs("[icon=a b]")[0].words, "[icon=a b]");
    assert_eq!(runs("[pause x]")[0].words, "[pause x]");
    assert_eq!(runs("[pause -1]")[0].words, "[pause -1]");
    assert_eq!(plain("a[icon=Coin]b[pause 1]c"), "abc");
    assert!(runs("[pause 0]").is_empty());
}

#[test]
fn a_text_s_line_breaks_reach_the_game() {
    let mut screen = Screen::default();
    let mut gold = Element::text("Gold");
    if let Shows::Text { words, .. } = &mut gold.shows {
        *words = "Gold\r\n{Score.coins}".to_string();
    }
    screen.elements = vec![gold];
    let (text, lines) = code(&[("Hud".to_string(), screen)]);
    assert!(
        text.contains(r#"Screens.setText(ScreenPart.Hud.Gold, "Gold\n{Score.coins}");"#),
        "{text}"
    );
    assert_eq!(lines.len(), 1, "still one line of code");
}

#[test]
fn a_screen_set_to_stay_keeps_it_through_its_file() {
    let screen = Screen {
        stays: true,
        ..Screen::default()
    };
    let text = write(&screen);
    assert!(text.contains("stays = true"));
    assert!(read(&text).unwrap().stays);
    assert!(!write(&Screen::default()).contains("stays"));
}

#[test]
fn game_code_in_words_keeps_its_own_quotes() {
    let mut line = Element::text("Line");
    if let Shows::Text { words, .. } = &mut line.shows {
        *words = "Say \"hi\", {Score.name(\"a}b\")}\nand \"bye\"".to_string();
    }
    let screen = Screen {
        elements: vec![line],
        ..Screen::default()
    };
    let (text, _) = code(&[("Talk".to_string(), screen)]);
    let wanted = r#""Say \"hi\", {Score.name("a}b")}\nand \"bye\"""#;
    assert!(text.contains(wanted), "{text}");
}

/// Where each of `screen`'s parts is laid out on 100 by 60, by name: a
/// text is 10 by 5, and `hidden` parts aren't shown.
fn laid_out(screen: &Screen) -> Vec<(&str, [f32; 4])> {
    let asks = Asks {
        text_size: &|_, _| [10.0, 5.0],
        shown: &|e, _| !e.hidden,
        items: &|_| 2,
        look: &|_| PartLook::default(),
        button_height: &|_, _, _| None,
    };
    let laid = screen.layout([100.0, 60.0], &asks);
    laid.iter()
        .map(|l| (screen.elements[l.element].name.as_str(), l.rect))
        .collect()
}

/// A panel in `parent`, `size` big, with no offset.
fn boxed(name: &str, parent: Option<&str>, size: [f32; 2]) -> Element {
    Element {
        parent: parent.map(str::to_string),
        offset: [0.0, 0.0],
        size,
        ..Element::panel(name)
    }
}

#[test]
fn parts_in_a_row_follow_each_other_and_one_hidden_leaves_no_gap() {
    let mut row = boxed("Row", None, [80.0, 20.0]);
    (row.flow, row.pad, row.apart) = (Flow::Row, 2.0, 3.0);
    let mut low = boxed("Low", Some("Row"), [10.0, 6.0]);
    low.pin = Pin::Bottom;
    let mut gone = boxed("Gone", Some("Row"), [10.0, 6.0]);
    gone.hidden = true;
    let last = boxed("Last", Some("Row"), [12.0, 6.0]);
    let mut screen = Screen {
        elements: vec![row, low, gone, last],
        ..Screen::default()
    };
    assert_eq!(
        laid_out(&screen),
        [
            ("Row", [0.0, 0.0, 80.0, 20.0]),
            ("Low", [2.0, 12.0, 10.0, 6.0]),
            ("Last", [15.0, 2.0, 12.0, 6.0]),
        ]
    );
    // Those that take a share split what's left.
    screen.elements[1].size_share = [1.0, 0.0];
    screen.elements[2].hidden = false;
    screen.elements[2].size_share = [3.0, 0.0];
    let laid = laid_out(&screen);
    // 76 inside, less 6 of gaps and 12 for Last: 58, a quarter and the rest.
    assert_eq!(laid[1].1, [2.0, 12.0, 14.5, 6.0]);
    assert_eq!(laid[2].1, [19.5, 2.0, 43.5, 6.0]);
    assert_eq!(laid[3].1, [66.0, 2.0, 12.0, 6.0]);
}

#[test]
fn a_box_is_as_big_as_what_s_in_it_needs() {
    let mut column = boxed("Column", None, [80.0, 99.0]);
    (column.flow, column.pad, column.apart) = (Flow::Column, 4.0, 2.0);
    column.fits = [true, true];
    column.pin = Pin::BottomRight;
    let mut words = Element::text("Words");
    (words.parent, words.offset) = (Some("Column".to_string()), [0.0, 0.0]);
    let wide = boxed("Wide", Some("Column"), [30.0, 8.0]);
    let mut screen = Screen {
        elements: vec![column, words, wide],
        ..Screen::default()
    };
    // 30 and 5 + 2 + 8, with 4 all round, still in its corner.
    assert_eq!(
        laid_out(&screen),
        [
            ("Column", [62.0, 37.0, 38.0, 23.0]),
            ("Words", [66.0, 41.0, 10.0, 5.0]),
            ("Wide", [66.0, 48.0, 30.0, 8.0]),
        ]
    );
    // Parts where they're pinned: as far as each reaches.
    screen.elements[0].flow = Flow::Free;
    screen.elements[2].offset = [5.0, 1.0];
    assert_eq!(laid_out(&screen)[0].1, [57.0, 43.0, 43.0, 17.0]);
    // Nothing in it: only its room.
    screen.elements.truncate(1);
    assert_eq!(laid_out(&screen)[0].1, [92.0, 52.0, 8.0, 8.0]);
}

#[test]
fn a_box_fitting_boxes_that_fit_and_a_part_that_fills_it() {
    let mut outer = boxed("Outer", None, [1.0, 30.0]);
    (outer.fits, outer.pad) = ([true, false], 1.0);
    let mut inner = boxed("Inner", Some("Outer"), [1.0, 1.0]);
    (inner.fits, inner.pad) = ([true, true], 2.0);
    let deep = boxed("Deep", Some("Inner"), [9.0, 9.0]);
    let mut back = boxed("Back", Some("Outer"), [0.0, 0.0]);
    back.size_share = [1.0, 1.0];
    let screen = Screen {
        elements: vec![outer, back, inner, deep],
        ..Screen::default()
    };
    assert_eq!(
        laid_out(&screen),
        [
            ("Outer", [0.0, 0.0, 15.0, 30.0]),
            ("Back", [1.0, 1.0, 13.0, 28.0]),
            ("Inner", [1.0, 1.0, 13.0, 13.0]),
            ("Deep", [3.0, 3.0, 9.0, 9.0]),
        ]
    );
}

#[test]
fn how_a_box_holds_its_parts_is_kept_in_its_file() {
    let mut row = boxed("Row", None, [80.0, 20.0]);
    (row.flow, row.pad, row.apart, row.fits) = (Flow::Row, 2.0, 3.0, [false, true]);
    let screen = Screen {
        elements: vec![row, boxed("Plain", None, [1.0, 1.0])],
        ..Screen::default()
    };
    let text = write(&screen);
    assert!(text.contains("flow = \"row\"") && text.contains("fits = [false, true]"));
    assert_eq!(
        text.matches("pad = ").count(),
        1,
        "only where it's set: {text}"
    );
    assert_eq!(read(&text).unwrap(), screen);
    let broken = text.replace("pad = 2.0", "pad = -2.0");
    assert!(read(&broken).is_err());
}

#[test]
fn a_part_tied_to_the_game_is_shown_and_coloured_by_it() {
    let mut full = Element::panel("Full");
    full.shown_while = " Bag.isFull() ".to_string();
    full.colour_from = "Clock.sky".to_string();
    let mut screen = Screen {
        elements: vec![full, Element::panel("Plain")],
        ..Screen::default()
    };
    let (text, lines) = code(&[("Hud".to_string(), screen.clone())]);
    assert!(text.contains("Screens.showPart(ScreenPart.Hud.Full, Bag.isFull());"));
    assert!(text.contains("Screens.setColour(ScreenPart.Hud.Full, Clock.sky);"));
    assert!(!text.contains("Plain"));
    // A mistake on either line is said as the element's.
    let named: Vec<&str> = lines.iter().map(|(_, _, e)| e.as_str()).collect();
    assert_eq!(named, ["Full", "Full"]);
    let text = write(&screen);
    assert_eq!(read(&text).unwrap(), screen);
    // Left out of a finished game, but for having some.
    leave_code_out(&mut screen);
    assert_eq!(screen.elements[0].shown_while, "1");
    assert_eq!(screen.elements[1].shown_while, "");
}

#[test]
fn a_bar_keeps_the_colour_it_has_when_low() {
    let mut bar = Element::bar("Health");
    let plain = write(&Screen {
        elements: vec![bar.clone()],
        ..Screen::default()
    });
    assert!(!plain.contains("low"), "{plain}");
    if let Shows::Bar { low, low_at, .. } = &mut bar.shows {
        (*low, *low_at) = (Some([1.0, 0.0, 0.0, 1.0]), 0.25);
    }
    let screen = Screen {
        elements: vec![bar],
        ..Screen::default()
    };
    let text = write(&screen);
    assert_eq!(read(&text).unwrap(), screen);
    assert!(read(&text.replace("low_at = 0.25", "low_at = 2.5")).is_err());
}

#[test]
fn shapes_read_back_as_drawn_and_wild_ones_are_refused() {
    let mut flag = Element::shape("Flag", vec![Point::sharp([0.0, 0.5]); 3], true);
    flag.parent = Some("Box".to_string());
    let screen = Screen {
        elements: vec![
            boxed("Box", None, [80.0, 20.0]),
            Element::ellipse("Sun"),
            Element::line("Line"),
            flag,
            Element::text("After"),
        ],
        ..Screen::default()
    };
    let text = write(&screen);
    assert_eq!(read(&text).unwrap(), screen, "{text}");
    let wild = text.replacen("at = [0.5, 0.0]", "at = [0.5, 1000.0]", 1);
    assert_ne!(wild, text);
    assert!(read(&wild).unwrap_err().0.contains("Sun"));
}

#[test]
fn how_a_part_reacts_and_what_it_sends_read_back_and_wild_ones_are_refused() {
    let mut flag = Element::ellipse("Flag");
    flag.sends = "FairOpened".to_string();
    flag.reacts.pointed = Some(Reaction {
        colour: Some([1.0, 0.5, 0.4, 1.0]),
        size: 1.08,
    });
    let screen = Screen {
        elements: vec![flag.clone(), Element::ellipse("Plain")],
        ..Screen::default()
    };
    let text = write(&screen);
    assert_eq!(read(&text).unwrap(), screen);
    assert_eq!(text.matches("takes = ").count(), 1, "only where it reacts");
    assert_eq!(flag.heard(), Some("FairOpened"));
    assert_eq!(screen.elements[1].heard(), None);
    // A button is one even with nothing to say.
    assert_eq!(Element::button("Go").heard(), Some(""));
    for (good, bad) in [
        ("sends = \"FairOpened\"", "sends = \"the fair\""),
        ("size = 1.08", "size = 80.0"),
        ("takes = 0.1", "takes = -1.0"),
    ] {
        let wild = text.replacen(good, bad, 1);
        assert_ne!(wild, text, "{good} is in {text}");
        assert!(read(&wild).unwrap_err().0.contains("Flag"), "{bad}");
    }
}

#[test]
fn a_screen_s_look_is_kept_and_a_plain_one_leaves_nothing_in_its_file() {
    let mut screen = Screen {
        elements: vec![Element::text("Title")],
        ..Screen::default()
    };
    assert!(!write(&screen).contains("look"));
    screen.style = Style {
        reach: 9.0,
        ..Style::of(Drawing::Glow)
    };
    let text = write(&screen);
    assert_eq!(read(&text).unwrap(), screen, "{text}");
    assert!(read(&text.replace("reach = 9.0", "reach = 900.0")).is_err());
}

#[test]
fn a_screen_keeps_the_sizes_a_player_may_have() {
    let mut screen = Screen {
        steps: true,
        player: ForPlayer {
            text: [1.0, 2.0],
            screen: [0.9, 1.0],
        },
        ..Screen::default()
    };
    assert_eq!(read(&write(&screen)).unwrap(), screen);
    let big = Sizes {
        text: 3.0,
        screen: 3.0,
    };
    let given = screen.player.given(big);
    assert_eq!((given.text, given.screen), (2.0, 1.0));
    let small = Sizes {
        text: 0.5,
        screen: 0.5,
    };
    let given = screen.player.given(small);
    assert_eq!((given.text, given.screen), (1.0, 0.9));
    // As made is always one a player can have.
    screen.player.text = [1.2, 2.0];
    assert!(read(&write(&screen)).is_err());
    // Nothing's written for a screen as it starts.
    let plain = write(&Screen::default());
    assert!(!plain.contains("player") && !plain.contains("steps"));
}

#[test]
fn a_text_keeps_its_curve_within_a_half_turn() {
    let mut text = Element::text("Banner");
    let bend = |text: &mut Element, by: f32| {
        if let Shows::Text { curve, .. } = &mut text.shows {
            *curve = by;
        }
    };
    bend(&mut text, -30.0);
    let screen = Screen {
        elements: vec![text.clone()],
        ..Screen::default()
    };
    assert_eq!(read(&write(&screen)).unwrap(), screen);
    bend(&mut text, 400.0);
    let screen = Screen {
        elements: vec![text],
        ..Screen::default()
    };
    assert!(read(&write(&screen)).is_err());
}

#[test]
fn an_older_file_s_tick_for_keys_is_always() {
    let with = |keys: &str| read(&format!("format = {FORMAT}\n{keys}")).map(|s| s.keys);
    assert_eq!(with("keys = true\n").unwrap(), Keys::Always);
    assert_eq!(with("keys = \"never\"\n").unwrap(), Keys::Never);
    assert_eq!(with("").unwrap(), Keys::WhileHeld);
    assert!(with("keys = \"often\"\n").is_err());
}

/// A list of `items`, `wide` across, of slots 20 by 20 with a count each.
fn bag(grid: bool, across: bool, wide: f32) -> Screen {
    let mut list = Element::list("Slots");
    (list.offset, list.size) = ([0.0; 2], [wide, 60.0]);
    if let Shows::List {
        gap,
        grid: g,
        across: a,
        from,
        each,
    } = &mut list.shows
    {
        (*gap, *g, *a) = (2.0, grid, across);
        (*from, *each) = ("Bag.slots".into(), "Slot".into());
    }
    let mut slot = Element::button("Slot");
    (slot.offset, slot.size) = ([0.0; 2], [20.0, 20.0]);
    slot.parent = Some("Slots".into());
    let mut count = Element::text("Count");
    count.parent = Some("Slot".into());
    if let Shows::Text { words, .. } = &mut count.shows {
        *words = "{item.count} \"left\"".into();
    }
    Screen {
        elements: vec![list, slot, count],
        ..Screen::default()
    }
}

fn slots(screen: &Screen, many: usize) -> Vec<[f32; 2]> {
    let laid = screen.layout(
        [200.0, 200.0],
        &Asks {
            text_size: &|_, _| [5.0, 5.0],
            shown: &|_, _| true,
            items: &|_| many,
            look: &|_| PartLook::default(),
            button_height: &|_, _, _| None,
        },
    );
    let slots = laid.iter().filter(|l| l.element == 1);
    slots.map(|l| [l.rect[0], l.rect[1]]).collect()
}

#[test]
fn a_grid_fills_its_box_across_then_goes_on_below() {
    // Three fit in 64: 20 + 2 + 20 + 2 + 20.
    let grid = slots(&bag(true, true, 64.0), 5);
    let places = [
        [0.0, 0.0],
        [22.0, 0.0],
        [44.0, 0.0],
        [0.0, 22.0],
        [22.0, 22.0],
    ];
    assert_eq!(grid, places);
    // Too narrow for one, there's one in each row.
    assert_eq!(slots(&bag(true, true, 5.0), 2), [[0.0, 0.0], [0.0, 22.0]]);
    assert_eq!(slots(&bag(false, true, 20.0), 2), [[0.0, 0.0], [22.0, 0.0]]);
    assert_eq!(
        slots(&bag(false, false, 64.0), 2),
        [[0.0, 0.0], [0.0, 22.0]]
    );
}

#[test]
fn a_list_of_the_game_s_own_reads_back_and_its_code_is_left_out_of_a_finished_game() {
    let mut screen = bag(true, true, 64.0);
    assert_eq!(read(&write(&screen)).unwrap(), screen);
    assert_eq!(
        screen.items_from(&screen.elements[2]),
        Some(("Bag.slots", "Slot"))
    );
    assert_eq!(screen.items_from(&screen.elements[0]), None);
    let (text, lines) = code(&[("Bag".to_string(), screen.clone())]);
    assert!(text.contains("loop (Slot item in Bag.slots)"), "{text}");
    let at = |name: &str| lines.iter().filter(|(_, _, e)| e == name).count();
    assert_eq!((at("Slots"), at("Slot"), at("Count")), (1, 0, 1));
    leave_code_out(&mut screen);
    let written = write(&screen);
    assert!(
        !written.contains("Bag.slots") && !written.contains("item"),
        "{written}"
    );
    assert!(screen.items_from(&screen.elements[2]).is_some());
}

#[test]
fn a_picture_of_nothing_is_none() {
    let shown = |words: &str| runs(words).iter().filter_map(|r| r.icon.clone()).count();
    assert_eq!((shown("[icon=Turnip]"), shown("[icon=nothing]")), (1, 0));
    assert_eq!(plain("a [icon=nothing]b"), "a b");
}

#[test]
fn buttons_grow_for_bigger_words_and_what_s_below_moves_down() {
    let mut screen = shop();
    let price = Element {
        parent: Some("Good".into()),
        pin: Pin::Right,
        offset: [6.0, 0.0],
        ..Element::text("Price")
    };
    screen.elements.push(price);
    let at = |name: &str| screen.elements.iter().position(|e| e.name == name).unwrap();
    let (list, good) = (at("Goods"), at("Good"));
    let laid = |screen: &Screen, bigger: bool| -> Vec<Laid> {
        let asks = Asks {
            text_size: &no_text,
            shown: &all_shown,
            items: &|_| 3,
            look: &|_| PartLook::default(),
            // The second item's words take two lines.
            button_height: &|_, item, _| bigger.then_some([18.0, 30.0, 5.0][item.unwrap_or(0)]),
        };
        let laid = screen.layout([200.0, 100.0], &asks);
        laid.into_iter().filter(|l| l.element == good).collect()
    };
    let rows =
        |laid: &[Laid]| -> Vec<[f32; 2]> { laid.iter().map(|l| [l.rect[1], l.rect[3]]).collect() };
    let as_made = laid(&screen, false);
    assert_eq!(rows(&as_made), [[30.0, 12.0], [44.0, 12.0], [58.0, 12.0]]);
    assert_eq!(as_made[0].words, None);
    // Never less than it's made, each row as tall as it needs.
    let grown = laid(&screen, true);
    assert_eq!(rows(&grown), [[30.0, 18.0], [50.0, 30.0], [82.0, 12.0]]);
    // Its words end before the price, 20 wide and 6 from the side.
    let side = Align::Middle.side();
    assert_eq!(grown[0].words, Some(164.0 - 2.0 * (26.0 + side)));
    // Two abreast are as tall as the taller; pinned to the bottom, it all
    // grows upwards.
    let mut low = screen.clone();
    low.elements[list].pin = Pin::Bottom;
    let made = laid(&low, false)[0].rect[1];
    assert_eq!(laid(&low, true)[0].rect[1], made - 24.0);
    low.elements[good].size_share = [0.0, 0.0];
    low.elements[good].size = [60.0, 12.0];
    if let Shows::List { grid, .. } = &mut low.elements[list].shows {
        *grid = true;
    }
    let made = laid(&low, false);
    let grown = laid(&low, true);
    assert_eq!(made[1].rect[1], made[0].rect[1]);
    assert_eq!(grown[2].rect[1] - grown[0].rect[1], 32.0);
}
