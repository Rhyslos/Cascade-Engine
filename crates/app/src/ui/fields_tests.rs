use super::super::test_window::{Window, click, key, press, release};
use super::*;
use eframe::egui::Event;
use proptest::prelude::*;
use std::cell::Cell;

#[test]
fn typed_numbers_are_read_leniently() {
    assert_eq!(read_number("16"), Some(16.0));
    assert_eq!(read_number(" 2,5 "), Some(2.5));
    assert_eq!(read_number("16 px"), Some(16.0));
    assert_eq!(read_number("-0.75"), Some(-0.75));
    assert_eq!(read_number("1 000"), Some(1000.0));
    assert_eq!(read_number("35°"), Some(35.0));
    assert_eq!(read_number(""), None);
    assert_eq!(read_number("px"), None);
    assert_eq!(read_number("twelve"), None);
    assert_eq!(read_number("1e400"), None);
    assert_eq!(read_number("NaN"), None);
    assert_eq!(read_number("inf"), None);
}

#[test]
fn a_choice_matches_every_word_typed_in_any_case() {
    assert!(matches("Pixel-perfect", "pixel"));
    assert!(matches("Pixel-perfect", "PERF pix"));
    assert!(matches("Anything", ""));
    assert!(!matches("Smooth", "pixel"));
    assert!(!matches("Walk down", "walk up"));
}

#[test]
fn a_rename_keeps_only_a_new_name_that_isn_t_empty() {
    assert_eq!(
        kept_name("Slime", "  Hero "),
        Renamed::Keep("Hero".to_string())
    );
    assert_eq!(kept_name("Slime", "Slime"), Renamed::Leave);
    assert_eq!(kept_name("Slime", "   "), Renamed::Leave);
    assert_eq!(kept_name("Slime", ""), Renamed::Leave);
}

#[test]
fn shares_of_a_row_leave_a_gap_between_and_never_go_below_nothing() {
    let mut window = Window::new();
    window.frame(vec![], |ui| {
        let whole = ui.available_width();
        let two = share_of(ui, 2);
        assert!((two * 2.0 + size::GAP - whole).abs() < 0.01);
        assert_eq!(share_of(ui, 0), whole);
        ui.set_max_width(1.0);
        assert!(share_of(ui, 5) >= 0.0);
    });
}

#[test]
fn a_text_box_takes_what_is_typed_once_clicked() {
    let mut window = Window::new();
    let mut value = String::from("Slime");
    let rect = Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut Ui| {
        rect.set(text_box(ui, "Name", &mut value, "A name", 200.0).rect);
    };
    window.frame(vec![], &mut draw);
    let at = rect.get().center();
    click(&mut window, at, &mut draw);
    window.frame(key(egui::Key::End), &mut draw);
    window.frame(vec![Event::Text("s".into())], &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(value, "Slimes");
}

#[test]
fn a_number_box_changes_when_dragged_across_and_stays_in_its_range() {
    let mut window = Window::new();
    let mut value = 10.0_f32;
    let rect = Cell::new(Rect::NOTHING);
    let number = Number::whole(0.0, 20.0);
    let mut draw = |ui: &mut Ui| {
        rect.set(number_box(ui, "Width", &mut value, &number, 120.0).rect);
    };
    window.frame(vec![], &mut draw);
    let start = rect.get().center();
    window.frame(press(start), &mut draw);
    for step in 1..=20 {
        window.frame(
            vec![Event::PointerMoved(start + vec2(step as f32 * 10.0, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(start + vec2(200.0, 0.0)), &mut draw);
    assert_eq!(value, 20.0, "dragged far right, kept at the most");
}

#[test]
fn a_number_box_takes_a_typed_number_and_ignores_words() {
    let mut window = Window::new();
    let mut value = 16.0_f64;
    let rect = Cell::new(Rect::NOTHING);
    let number = Number::whole(1.0, 256.0);
    let mut draw = |ui: &mut Ui| {
        rect.set(number_box(ui, "Pixels a unit", &mut value, &number, 120.0).rect);
    };
    window.frame(vec![], &mut draw);
    let at = rect.get().center();
    click(&mut window, at, &mut draw);
    window.frame(vec![Event::Text("32".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    click(&mut window, at, &mut draw);
    window.frame(vec![Event::Text("lots".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(value, 32.0);
}

#[test]
fn a_checkbox_turns_on_and_off_with_clicks() {
    let mut window = Window::new();
    let mut on = false;
    let rect = Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut Ui| {
        rect.set(checkbox(ui, "Flip", &mut on).rect);
    };
    window.frame(vec![], &mut draw);
    let at = rect.get().center();
    click(&mut window, at, &mut draw);
    window.frame(vec![], &mut draw);
    assert!(on);
    let mut draw = |ui: &mut Ui| {
        rect.set(checkbox(ui, "Flip", &mut on).rect);
    };
    click(&mut window, at, &mut draw);
    assert!(!on);
}

#[test]
fn a_dropdown_opens_and_a_picked_row_changes_the_choice() {
    let mut window = Window::new();
    let mut chosen = 0;
    let rect = Cell::new(Rect::NOTHING);
    let choices = ["Pixel-perfect", "Smooth"];
    let mut draw = |ui: &mut Ui| {
        ui.add_space(10.0);
        let before = ui.cursor().min;
        dropdown(ui, "Scaling", &mut chosen, &choices, 200.0);
        rect.set(Rect::from_min_size(before, vec2(200.0, size::FIELD_H)));
    };
    window.frame(vec![], &mut draw);
    let field = rect.get();
    click(&mut window, field.center(), &mut draw);
    window.frame(vec![], &mut draw);
    // The list opens under the field: its second row.
    let second = pos2(
        field.center().x,
        field.bottom() + size::MENU_PAD + size::MENU_ROW_H * 1.5,
    );
    click(&mut window, second, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(chosen, 1);
}

#[test]
fn a_long_dropdown_opens_with_a_box_that_finds_a_choice() {
    let mut window = Window::new();
    let names: Vec<String> = (1..=20).map(|n| format!("Clip {n}")).collect();
    let choices: Vec<&str> = names.iter().map(String::as_str).collect();
    let chosen = Cell::new(0);
    let rect = Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut Ui| {
        let before = ui.cursor().min;
        let mut now = chosen.get();
        dropdown(ui, "Clip", &mut now, &choices, 200.0);
        chosen.set(now);
        rect.set(Rect::from_min_size(before, vec2(200.0, size::FIELD_H)));
    };
    window.frame(vec![], &mut draw);
    let field = rect.get();
    click(&mut window, field.center(), &mut draw);
    window.frame(vec![], &mut draw);
    // The find box has the keyboard: typing narrows the list to Clip 17.
    window.frame(vec![Event::Text("17".into())], &mut draw);
    window.frame(vec![], &mut draw);
    // Its one row sits under the find box.
    let row = pos2(
        field.center().x,
        field.bottom() + size::MENU_PAD + size::FIELD_H + size::MENU_PAD + size::MENU_ROW_H / 2.0,
    );
    click(&mut window, row, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(chosen.get(), 16);
    // Opened again, typed down to one, Enter takes it and closes the list.
    click(&mut window, field.center(), &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![Event::Text("9".into())], &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(chosen.get(), 8);
    // Closed: a click where the rows were changes nothing.
    click(&mut window, row, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(chosen.get(), 8);
}

#[test]
fn a_rename_keeps_with_enter_and_leaves_with_escape() {
    for (finish, wanted) in [
        (egui::Key::Enter, Renamed::Keep("Hero".to_string())),
        (egui::Key::Escape, Renamed::Leave),
    ] {
        let mut window = Window::new();
        let mut typed = String::from("Slime");
        let mut answer = Renamed::Typing;
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(160.0, size::FIELD_H));
        let id = Id::new("rename");
        let mut first = true;
        let mut draw = |ui: &mut Ui| {
            answer = rename_in(ui, rect, id, "Slime", &mut typed, first);
            first = false;
        };
        window.frame(vec![], &mut draw);
        // All of the name is chosen at first, so typing replaces it.
        window.frame(vec![Event::Text("Hero".into())], &mut draw);
        window.frame(key(finish), &mut draw);
        assert_eq!(answer, wanted);
        assert_eq!(typed, "Hero");
    }
}

proptest! {
    #[test]
    fn any_typed_number_reads_as_a_finite_number_or_nothing(typed in ".{0,80}") {
        if let Some(n) = read_number(&typed) {
            prop_assert!(n.is_finite());
        }
    }

    #[test]
    fn a_number_typed_plainly_reads_back_as_itself(n in -1.0e6f64..1.0e6) {
        let typed = format!("{n}");
        prop_assert_eq!(read_number(&typed), Some(n));
    }
}

#[test]
fn a_number_sits_at_the_left_and_the_whole_box_drags_it() {
    let mut window = Window::new();
    let mut value = 10.0_f64;
    let rect = Cell::new(Rect::NOTHING);
    let number = Number::whole(0.0, 100.0);
    let mut draw = |ui: &mut Ui| {
        rect.set(number_box(ui, "Count", &mut value, &number, 160.0).rect);
    };
    window.frame(vec![], &mut draw);
    // Grab the box near its right end, far from the number, and drag
    // slowly: small moves add up to whole steps.
    let at = rect.get().right_center() - vec2(8.0, 0.0);
    window.frame(press(at), &mut draw);
    for n in 1..=40 {
        window.frame(
            vec![Event::PointerMoved(at + vec2(n as f32, 0.0))],
            &mut draw,
        );
    }
    window.frame(release(at + vec2(40.0, 0.0)), &mut draw);
    // 40 points at a quarter a point, less the few points a drag needs
    // before it counts as one.
    assert!((17.0..=20.0).contains(&value), "{value}");
    assert_eq!(value.fract(), 0.0, "whole steps");
}

#[test]
fn a_layer_turns_on_and_off_with_clicks() {
    let mut window = Window::new();
    let mut bits = 1u16;
    let mut draw = |ui: &mut Ui| {
        layers(ui, &mut bits, &[]);
    };
    window.frame(vec![], &mut draw);
    let third = window.find("Layer 3").center();
    let sixteenth = window.find("Layer 16").center();
    click(&mut window, third, &mut draw);
    click(&mut window, sixteenth, &mut draw);
    let first = window.find("Layer 1").center();
    click(&mut window, first, &mut draw);

    assert_eq!(bits, 0b1000_0000_0000_0100);
}

#[test]
fn a_double_click_or_the_right_click_menu_picks_one_layer_alone() {
    let mut window = Window::new();
    let bits = Cell::new(0b1011u16);
    let mut draw = |ui: &mut Ui| {
        let mut now = bits.get();
        layers(ui, &mut now, &[]);
        bits.set(now);
    };
    window.frame(vec![], &mut draw);
    let fifth = window.find("Layer 5").center();
    click(&mut window, fifth, &mut draw);
    click(&mut window, fifth, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(bits.get(), 0b1_0000);
    // Its right-click menu: Every layer.
    let right = vec![
        Event::PointerMoved(fifth),
        Event::PointerButton {
            pos: fifth,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        Event::PointerButton {
            pos: fifth,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    window.frame(right, &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let every = window.find("Every layer").center();
    click(&mut window, every, &mut draw);
    window.frame(vec![], &mut draw);
    assert_eq!(bits.get(), u16::MAX);
}

#[test]
fn a_checkbox_s_words_tick_it_as_its_box_does() {
    let mut window = Window::new();
    let on = Cell::new(false);
    let words_at = Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut Ui| {
        ui.horizontal(|ui| {
            let mut ticked = on.get();
            let response = checkbox_words(ui, "Missing only", "Missing only", &mut ticked);
            on.set(ticked);
            words_at.set(response.rect);
        });
    };
    window.frame(vec![], &mut draw);
    // The far end of the row is the words.
    let words = words_at.get();
    let spot = egui::pos2(words.right() - 4.0, words.center().y);
    click(&mut window, spot, &mut draw);
    window.frame(vec![], &mut draw);
    assert!(on.get(), "the words ticked it");
    click(&mut window, spot, &mut draw);
    assert!(!on.get(), "and untick it");
}

#[test]
fn a_folding_card_folds_by_a_click_on_its_title_and_opens_again() {
    use crate::ui::test_window::{Window, click};
    let drawn = std::cell::Cell::new(false);
    let head = std::cell::Cell::new(Rect::NOTHING);
    let mut window = Window::high(300.0);
    let mut draw = |ui: &mut Ui| {
        drawn.set(false);
        let (_, row, _) = card_folding(
            ui,
            "Health",
            |_| {},
            |_| {
                drawn.set(true);
            },
        );
        head.set(row.rect);
    };
    window.frame(vec![], &mut draw);
    assert!(drawn.get(), "open at first");
    let at = head.get().left_center() + vec2(40.0, 0.0);
    click(&mut window, at, &mut draw);
    window.frame(vec![], &mut draw);
    assert!(!drawn.get(), "folded");
    click(&mut window, at, &mut draw);
    window.frame(vec![], &mut draw);
    assert!(drawn.get(), "open again");
}

#[test]
fn a_number_box_being_typed_in_is_a_field_with_the_keyboard() {
    // The editor keeps Esc for a field typed in as the last frame ended
    // (egui takes the keyboard away before the Esc frame begins).
    let mut window = Window::new();
    let mut value = 16.0_f64;
    let rect = Cell::new(Rect::NOTHING);
    let number = Number::whole(1.0, 256.0);
    let typing = Cell::new(false);
    let mut draw = |ui: &mut Ui| {
        rect.set(number_box(ui, "Pixels a unit", &mut value, &number, 120.0).rect);
        typing.set(ui.ctx().text_edit_focused());
    };
    window.frame(vec![], &mut draw);
    let at = rect.get().center();
    click(&mut window, at, &mut draw);
    window.frame(vec![Event::Text("3".into())], &mut draw);
    assert!(typing.get());
    window.frame(key(egui::Key::Escape), &mut draw);
    assert!(!typing.get(), "Esc lets go of it");
}

#[test]
fn a_hex_typed_in_a_colour_box_s_picker_is_kept_with_enter() {
    let mut window = Window::new();
    let rgba = Cell::new([1.0, 1.0, 1.0, 1.0]);
    let mut draw = |ui: &mut Ui| {
        let mut now = rgba.get();
        colour_box(ui, "Tint", &mut now, false);
        rgba.set(now);
    };
    window.frame(vec![], &mut draw);
    let tint = window.find("Tint").center();
    click(&mut window, tint, &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let hex = window.find("Hex").center();
    click(&mut window, hex, &mut draw);
    window.frame(
        vec![Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
        &mut draw,
    );
    window.frame(vec![Event::Text("#204060".into())], &mut draw);
    window.frame(key(egui::Key::Enter), &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let [r, g, b, _] = rgba.get();
    assert_eq!(
        [r, g, b].map(|v| (v * 255.0).round() as u8),
        [0x20, 0x40, 0x60]
    );
}

#[test]
fn a_code_name_is_said_in_words() {
    assert_eq!(spoken("goldenEvery"), "Golden every");
    assert_eq!(spoken("health"), "Health");
    assert_eq!(spoken("maxHP"), "Max HP");
    assert_eq!(spoken("HPBar"), "HP bar");
    assert_eq!(spoken("slot2"), "Slot 2");
    assert_eq!(spoken("level2Boss"), "Level 2 boss");
    assert_eq!(spoken("_hidden"), "Hidden");
    assert_eq!(spoken(""), "");
}

#[test]
fn a_picture_dropdown_picks_like_any_dropdown() {
    let mut window = Window::new();
    let choices = ["No picture", "Hero", "Slime"];
    let pictures = [None, None, None];
    let chosen = Cell::new(0);
    let rect = Cell::new(Rect::NOTHING);
    let mut draw = |ui: &mut Ui| {
        let before = ui.cursor().min;
        let mut now = chosen.get();
        picture_dropdown(ui, "Picture", &mut now, &choices, &pictures, 200.0);
        chosen.set(now);
        rect.set(Rect::from_min_size(before, vec2(200.0, size::FIELD_H)));
    };
    window.frame(vec![], &mut draw);
    click(&mut window, rect.get().center(), &mut draw);
    window.frame(vec![], &mut draw);
    window.frame(vec![], &mut draw);
    let slime = window.find("Slime");
    click(&mut window, slime.center(), &mut draw);
    assert_eq!(chosen.get(), 2);
}

#[test]
fn a_number_never_runs_out_of_its_box() {
    let mut window = Window::new();
    for (value, unit) in [(100.0, " strong"), (-36_000.0, "°/s"), (0.5, " a second")] {
        let mut value: f64 = value;
        let mut draw = |ui: &mut egui::Ui| {
            let number = Number::default().unit(unit);
            number_box(ui, "Motor's strength", &mut value, &number, 78.0);
        };
        window.frame(vec![], &mut draw);
        window.frame(vec![], &mut draw);
        let wide = window.find("Motor's strength").width();
        assert!(wide <= 78.0, "{value}{unit}: {wide}");
    }
}
