use crate::input::{Actions, Devices};
use crate::input_script::*;

#[test]
fn a_script_presses_and_releases_on_its_ticks() {
    let script = Script::read(
        "# Jump on the second tick.\n\n2 press Space\n3 release Space\n1 press Pad Start\n",
    )
    .unwrap();
    assert_eq!(script.last_tick(), Some(3));
    let actions = Actions::default();
    let mut devices = Devices::default();
    let mut jumps = Vec::new();
    for tick in 1..=4 {
        script.play(tick, &mut devices);
        let jump = devices.sample(&actions).get("Jump");
        jumps.push((jump.pressed, jump.held));
    }
    assert_eq!(
        jumps,
        [(false, false), (true, true), (false, false), (false, false)]
    );
}

#[test]
fn a_line_it_cant_read_says_which_and_how() {
    for (text, line) in [
        ("press Space", 1),
        ("# fine\n0 press Space", 2),
        ("5 tap Space", 1),
        ("5 press", 1),
        ("5 press    ", 1),
    ] {
        let why = Script::read(text).unwrap_err();
        assert!(why.starts_with(&format!("Line {line}:")), "{why}");
        assert!(why.contains("60 press Space"), "{why}");
    }
}

#[test]
fn an_empty_script_has_no_last_tick() {
    assert_eq!(Script::read("\n# nothing\n").unwrap().last_tick(), None);
}

#[test]
fn inputs_may_have_spaces_in_their_names() {
    let script = Script::read("1 press Mouse Left").unwrap();
    let mut devices = Devices::default();
    script.play(1, &mut devices);
    let mut actions = Actions::default();
    actions.0.insert(
        "Shoot".into(),
        crate::input::Action::Button(vec!["Mouse Left".into()]),
    );
    assert!(devices.sample(&actions).get("Shoot").held);
}

#[test]
fn any_text_is_read_or_refused_without_crashing() {
    for text in [
        "",
        "\u{0}",
        "99999999999999999999999 press A",
        "1 press \u{7}",
        "1\tpress\tA",
    ] {
        let _ = Script::read(text);
    }
}

#[test]
fn a_script_points_the_mouse_and_it_stays_where_it_was_pointed() {
    let script = Script::read("2 point 12, 4.5\n2 press Mouse Left\n4 point -3 0").unwrap();
    assert_eq!(script.last_tick(), Some(4));
    let actions = Actions::default();
    let mut devices = Devices::default();
    let mut seen = Vec::new();
    for tick in 1..=5 {
        script.play(tick, &mut devices);
        seen.push(devices.sample(&actions).pointer);
    }
    assert_eq!(
        seen,
        [
            None,
            Some([12.0, 4.5]),
            Some([12.0, 4.5]),
            Some([-3.0, 0.0]),
            Some([-3.0, 0.0])
        ]
    );
}

#[test]
fn a_place_it_cant_read_says_how_to_write_one() {
    for text in [
        "5 point",
        "5 point 3",
        "5 point 3, 4, 5",
        "5 point three, 4",
        "5 point 1e9, 0",
        "5 point NaN, 0",
    ] {
        let why = Script::read(text).unwrap_err();
        assert!(
            why.contains("after point come two numbers"),
            "{text}: {why}"
        );
        assert!(why.contains("60 point 12, 4.5"), "{why}");
        assert!(why.contains("60 point Title.Start"), "{why}");
    }
}

#[test]
fn a_script_points_at_a_part_of_a_screen_until_it_points_elsewhere() {
    let text = "2 point Title.Start\n2 press Mouse Left\n5 point Shop.Buy 2\n8 point 1, 1\n";
    let script = Script::read(text).unwrap();
    let at = |tick: u64| script.part_at(tick).map(ToString::to_string);
    assert_eq!((at(1), at(8)), (None, None));
    assert_eq!(at(4).as_deref(), Some("Title.Start"));
    assert_eq!(at(7).as_deref(), Some("Shop.Buy 2"));
    assert!(script.points_at_parts());
    assert!(script.presses(2, "Mouse Left") && !script.presses(3, "Mouse Left"));
    for text in [
        "5 point Title.",
        "5 point Title.Start x",
        "5 point .Start",
        "5 point A.B 1 2",
    ] {
        assert!(Script::read(text).is_err(), "{text}");
    }
}
