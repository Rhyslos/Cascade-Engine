use super::*;

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn click(at: [f32; 2]) -> egui::Event {
    egui::Event::PointerButton {
        pos: pos2(at[0], at[1]),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn listening_hears_a_key_a_click_on_its_cap_or_a_new_pad_button() {
    let cap = Some(Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 22.0)));
    assert_eq!(heard_input(&[], &[], &[], cap), Heard::Nothing);
    assert_eq!(
        heard_input(&[key(egui::Key::J)], &[], &[], cap),
        Heard::Input("J".into())
    );
    assert_eq!(
        heard_input(&[key(egui::Key::Escape), key(egui::Key::J)], &[], &[], cap),
        Heard::CalledOff
    );
    assert_eq!(
        heard_input(&[click([20.0, 20.0])], &[], &[], cap),
        Heard::Input("Mouse Left".into())
    );
    // A click elsewhere calls it off rather than binding the mouse.
    assert_eq!(
        heard_input(&[click([500.0, 20.0])], &[], &[], cap),
        Heard::CalledOff
    );
    // A pad button already down when listening started doesn't count.
    let held = vec!["Pad A".to_string()];
    assert_eq!(heard_input(&[], &held, &held, cap), Heard::Nothing);
    let now = vec!["Pad A".to_string(), "Pad X".to_string()];
    assert_eq!(
        heard_input(&[], &now, &held, cap),
        Heard::Input("Pad X".into())
    );
}

#[test]
fn inputs_are_added_once_to_the_right_list() {
    let mut actions = Actions::default();
    assert!(add_input(&mut actions, "Jump", Slot::Inputs, "J"));
    assert!(!add_input(&mut actions, "Jump", Slot::Inputs, "J"));
    assert!(
        !add_input(&mut actions, "Jump", Slot::Left, "K"),
        "a button has no Left"
    );
    assert!(!add_input(&mut actions, "Nope", Slot::Inputs, "K"));
    assert!(add_input(&mut actions, "Move", Slot::Up, "I"));
    assert_eq!(
        actions.0["Jump"],
        Action::Button(vec!["Space".into(), "Pad A".into(), "J".into()])
    );
    let Action::Axis { up, .. } = &actions.0["Move"] else {
        panic!("Move is an axis");
    };
    assert_eq!(up.last().map(String::as_str), Some("I"));
    for n in 0..game::input::MOST_INPUTS {
        add_input(&mut actions, "Jump", Slot::Inputs, &format!("K{n}"));
    }
    let Action::Button(inputs) = &actions.0["Jump"] else {
        panic!("Jump is a button");
    };
    assert_eq!(inputs.len(), game::input::MOST_INPUTS);
}

#[test]
fn names_are_checked_and_new_ones_are_free() {
    let actions = Actions::default();
    assert_eq!(name_trouble(&actions, "Jump", "Jump"), None);
    assert_eq!(name_trouble(&actions, "Jump", "Hop"), None);
    assert!(name_trouble(&actions, "Jump", "Move").is_some());
    assert!(name_trouble(&actions, "Jump", "").is_some());
    assert!(name_trouble(&actions, "Jump", "2Hop").is_some());
    assert!(name_trouble(&actions, "Jump", "end").is_some());
    assert_eq!(free_name(&actions, "NewAction"), "NewAction");
    assert_eq!(free_name(&actions, "Jump"), "Jump2");
}

#[test]
fn switching_kind_keeps_the_keys() {
    let jump = Action::Button(vec!["Space".into()]);
    let axis = switched(&jump);
    assert_eq!(axis.inputs(), ["Space"]);
    assert!(matches!(axis, Action::Axis { .. }));
    let back = switched(&Actions::default().0["Move"]);
    let Action::Button(inputs) = &back else {
        panic!("a button");
    };
    assert!(!inputs.iter().any(|i| i == "Pad LeftStick"));
    assert!(inputs.len() <= game::input::MOST_INPUTS);
    assert_eq!(shown_input("Pad LeftStick"), "Left stick");
    assert_eq!(shown_input("Pad A"), "Pad A");
    assert_eq!(input_in_table("Pad A"), "A");
}

#[test]
fn a_row_s_menu_renames_duplicates_and_deletes_its_action() {
    let mut actions = Actions::default();
    actions.0.insert(
        "Jump".to_string(),
        Action::Button(vec!["Space".to_string()]),
    );
    let mut page = InputPage {
        asked: Some(("Jump".to_string(), RowAct::Duplicate)),
        ..InputPage::default()
    };
    assert!(page.do_asked(&mut actions));
    assert_eq!(actions.0.get("Jump2"), actions.0.get("Jump"));
    assert_eq!(page.picked.as_deref(), Some("Jump2"));
    page.asked = Some(("Jump".to_string(), RowAct::Rename));
    assert!(!page.do_asked(&mut actions), "renaming waits for the name");
    assert!(page.name_first && page.typed.is_some());
    page.asked = Some(("Jump2".to_string(), RowAct::Delete));
    assert!(page.do_asked(&mut actions));
    assert!(!actions.0.contains_key("Jump2"));
    page.asked = Some(("Gone".to_string(), RowAct::Delete));
    assert!(!page.do_asked(&mut actions));
}

#[test]
fn a_changed_key_goes_where_the_old_one_was() {
    let mut actions = Actions::default();
    actions.0.insert(
        "Jump".to_string(),
        Action::Button(vec!["Space".to_string(), "W".to_string()]),
    );
    // Space clicked: taken off, then Up heard in its place.
    if let Some(Action::Button(list)) = actions.0.get_mut("Jump") {
        list.remove(0);
    }
    assert!(add_input(&mut actions, "Jump", Slot::Inputs, "Up"));
    put_back(&mut actions, "Jump", Slot::Inputs, 0);
    assert_eq!(
        actions.0.get("Jump"),
        Some(&Action::Button(vec!["Up".to_string(), "W".to_string()]))
    );
}
