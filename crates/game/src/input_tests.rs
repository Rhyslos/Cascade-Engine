use crate::input::*;

fn tick(devices: &mut Devices) -> Frame {
    devices.sample(&Actions::default())
}

#[test]
fn a_held_key_is_pressed_once_then_held_then_released() {
    let mut devices = Devices::default();
    devices.set("Space", true);
    let first = tick(&mut devices).get("Jump");
    assert!(first.held && first.pressed && !first.released);
    let second = tick(&mut devices).get("Jump");
    assert!(second.held && !second.pressed);
    devices.set("Space", false);
    let third = tick(&mut devices).get("Jump");
    assert!(!third.held && third.released);
    assert_eq!(tick(&mut devices).get("Jump"), ActionState::default());
}

#[test]
fn a_tap_between_ticks_is_still_a_press() {
    let mut devices = Devices::default();
    devices.set("Space", true);
    devices.set("Space", false);
    let jump = tick(&mut devices).get("Jump");
    assert!(jump.pressed && jump.released && !jump.held);
}

#[test]
fn an_axis_tapped_between_ticks_points_its_way_for_that_tick() {
    // A dialogue's choices go up and down with Move: a quick tap of an
    // arrow, already up again by the tick, still counts, its way.
    let mut devices = Devices::default();
    devices.set("Down", true);
    devices.set("Down", false);
    let moving = tick(&mut devices).get("Move");
    assert!(moving.pressed && moving.held);
    assert_eq!(moving.axis, [0.0, -1.0]);
    let after = tick(&mut devices).get("Move");
    assert!(after.released && !after.held);
    assert_eq!(after.axis, [0.0, 0.0]);
}

#[test]
fn keys_and_the_gamepad_set_off_the_same_action() {
    let mut devices = Devices::default();
    devices.set("Pad A", true);
    assert!(tick(&mut devices).get("Jump").pressed);
    devices.set("Pad A", false);
    devices.set("D", true);
    assert_eq!(tick(&mut devices).get("Move").axis, [1.0, 0.0]);
}

#[test]
fn diagonals_are_no_faster() {
    let mut devices = Devices::default();
    devices.set("W", true);
    devices.set("D", true);
    let [x, y] = tick(&mut devices).get("Move").axis;
    assert!((x.hypot(y) - 1.0).abs() < 1e-6);
    assert!(x > 0.0 && y > 0.0);
}

#[test]
fn opposite_keys_cancel() {
    let mut devices = Devices::default();
    devices.set("A", true);
    devices.set("Right", true);
    let moving = tick(&mut devices).get("Move");
    assert_eq!(moving.axis, [0.0, 0.0]);
    assert!(!moving.held);
}

#[test]
fn a_stick_resting_near_the_middle_counts_as_still() {
    let mut devices = Devices::default();
    devices.set_sticks(Sticks {
        left: [0.1, -0.05],
        ..Sticks::default()
    });
    assert!(!tick(&mut devices).get("Move").held);
    devices.set_sticks(Sticks {
        left: [1.0, 0.0],
        ..Sticks::default()
    });
    assert_eq!(tick(&mut devices).get("Move").axis, [1.0, 0.0]);
    devices.set_sticks(Sticks {
        left: [f32::NAN, 0.5],
        ..Sticks::default()
    });
    assert!(!tick(&mut devices).get("Move").held);
}

#[test]
fn the_game_s_own_dead_zone_decides_when_a_stick_counts() {
    let mut devices = Devices::default();
    let lean = Sticks {
        left: [0.3, 0.0],
        ..Sticks::default()
    };
    devices.set_sticks(lean);
    assert!(tick(&mut devices).get("Move").held, "past the usual 0.15");
    devices.set_dead_zone(0.5);
    devices.set_sticks(lean);
    assert!(!tick(&mut devices).get("Move").held, "inside a wider one");
    devices.set_dead_zone(0.0);
    devices.set_sticks(lean);
    let axis = tick(&mut devices).get("Move").axis;
    assert!((axis[0] - 0.3).abs() < 1e-6, "none: the lean as it is");
    // Kept inside what it may be: never a stick that can't count.
    devices.set_dead_zone(5.0);
    devices.set_sticks(Sticks {
        left: [1.0, 0.0],
        ..Sticks::default()
    });
    assert_eq!(tick(&mut devices).get("Move").axis, [1.0, 0.0]);
}

#[test]
fn letting_everything_go_releases_held_actions() {
    let mut devices = Devices::default();
    devices.set("Space", true);
    tick(&mut devices);
    devices.release_all();
    assert!(tick(&mut devices).get("Jump").released);
}

#[test]
fn an_unknown_action_is_at_rest() {
    let mut devices = Devices::default();
    devices.set("Space", true);
    assert_eq!(tick(&mut devices).get("Fly"), ActionState::default());
}

#[test]
fn an_action_s_inputs_are_every_list_once_and_clashes_are_found() {
    let words = |list: &[&str]| list.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    let mut actions = Actions::default();
    assert_eq!(actions.clashes(), vec![]);
    assert_eq!(
        actions.0["Move"].inputs(),
        [
            "A",
            "Left",
            "Pad Left",
            "D",
            "Right",
            "Pad Right",
            "S",
            "Down",
            "Pad Down",
            "W",
            "Up",
            "Pad Up",
            "Pad LeftStick"
        ]
    );
    actions.0.insert(
        "Attack".to_string(),
        Action::Button(words(&["J", "J", "Space"])),
    );
    assert_eq!(actions.0["Attack"].inputs(), ["J", "Space"]);
    assert_eq!(
        actions.clashes(),
        vec![(
            "Space".to_string(),
            "Attack".to_string(),
            "Jump".to_string()
        )]
    );
    assert!(valid_input("Pad A") && valid_input("Space"));
    assert!(!valid_input("") && !valid_input("  ") && !valid_input("a\nb"));
    assert!(!valid_input(&"x".repeat(LONGEST_INPUT + 1)));
}

#[test]
fn a_key_in_two_actions_sets_off_both() {
    let mut actions = Actions::default();
    actions.0.insert(
        "Move".into(),
        Action::Axis {
            left: vec!["A".into()],
            right: vec!["D".into()],
            down: vec!["S".into()],
            up: vec!["W".into()],
            sticks: Vec::new(),
        },
    );
    actions.0.insert(
        "Jump".into(),
        Action::Button(vec!["W".into(), "Space".into()]),
    );
    assert_eq!(
        actions.clashes(),
        [("W".into(), "Jump".into(), "Move".into())]
    );
    let mut devices = Devices::default();
    devices.set("W", true);
    let frame = devices.sample(&actions);
    assert!(frame.get("Jump").pressed);
    assert_eq!(frame.get("Move").axis, [0.0, 1.0]);
    // Space alone jumps without moving.
    devices.set("W", false);
    devices.set("Space", true);
    let frame = devices.sample(&actions);
    assert!(frame.get("Jump").held);
    assert_eq!(frame.get("Move").axis, [0.0, 0.0]);
}

fn buy(item: Option<usize>) -> OnScreen {
    OnScreen {
        part: "Shop.Buy".to_string(),
        item,
        button: Some(("BuyPressed".to_string(), "Buy".to_string())),
        keeps_clicks: true,
    }
}

#[test]
fn a_screen_button_is_pressed_only_let_go_on_itself() {
    let actions = Actions::default();
    let mut devices = Devices::default();
    // Each frame: the mouse's buttons, then the screens drawn, saying what
    // the mouse is on, then a tick. A quick click lands where it's made,
    // even when the mouse came onto the button in that same frame.
    devices.set_on_screen(None);
    devices.set(POINTER_BUTTON, true);
    devices.set(POINTER_BUTTON, false);
    devices.set_on_screen(Some(buy(Some(2))));
    let frame = devices.sample(&actions);
    assert!(frame.on_screen);
    assert_eq!(
        frame.pressed,
        [Pressed {
            heard: "BuyPressed".to_string(),
            item: 2,
            words: "Buy".to_string()
        }]
    );
    // Down on it, moved to another item, up there: nothing.
    devices.set(POINTER_BUTTON, true);
    devices.set_on_screen(Some(buy(Some(2))));
    devices.set(POINTER_BUTTON, false);
    devices.set_on_screen(Some(buy(Some(3))));
    assert!(devices.sample(&actions).pressed.is_empty());
    // Down off any button, up on one: nothing.
    devices.set(POINTER_BUTTON, true);
    devices.set_on_screen(None);
    devices.set(POINTER_BUTTON, false);
    devices.set_on_screen(Some(buy(None)));
    let frame = devices.sample(&actions);
    assert!(frame.pressed.is_empty());
    // A button that game code doesn't hear is pressed for nothing.
    let mut quiet = buy(None);
    quiet.button = Some((String::new(), "Buy".to_string()));
    devices.set(POINTER_BUTTON, true);
    devices.set(POINTER_BUTTON, false);
    devices.set_on_screen(Some(quiet));
    assert!(devices.sample(&actions).pressed.is_empty());
}

#[test]
fn a_click_on_a_screen_with_something_to_click_is_not_the_game_s() {
    let actions = Actions([("Use".to_string(), Action::Button(vec!["Mouse Left".into()]))].into());
    let mut devices = Devices::default();
    // Down on the hotbar, dragged off it: the game never hears it.
    devices.set("Mouse Left", true);
    devices.set_on_screen(Some(buy(None)));
    assert_eq!(devices.sample(&actions).get("Use"), ActionState::default());
    devices.set_on_screen(None);
    assert!(!devices.sample(&actions).get("Use").held);
    devices.set("Mouse Left", false);
    devices.set_on_screen(None);
    assert!(!devices.sample(&actions).get("Use").released);
    // Down on the world, moved over the hotbar: held until it's let go.
    devices.set("Mouse Left", true);
    devices.set_on_screen(None);
    assert!(devices.sample(&actions).get("Use").pressed);
    devices.set_on_screen(Some(buy(None)));
    assert!(devices.sample(&actions).get("Use").held);
    devices.set("Mouse Left", false);
    devices.set_on_screen(Some(buy(None)));
    assert!(devices.sample(&actions).get("Use").released);
    // A clock with nothing to click lets the click through.
    let mut clock = buy(None);
    (clock.button, clock.keeps_clicks) = (None, false);
    devices.set("Mouse Left", true);
    devices.set("Mouse Left", false);
    devices.set_on_screen(Some(clock));
    assert!(devices.sample(&actions).get("Use").pressed);
}

#[test]
fn a_click_is_the_screen_s_though_ticks_run_before_the_screens_are_drawn_again() {
    let actions = Actions([("Use".to_string(), Action::Button(vec!["Mouse Left".into()]))].into());
    let mut devices = Devices::default();
    // Resting on the hotbar: known at once.
    devices.set_pointer([1.0, 1.0]);
    devices.set_on_screen(Some(buy(None)));
    devices.set("Mouse Left", true);
    let frame = devices.sample(&actions);
    assert_eq!(frame.get("Use"), ActionState::default());
    devices.set("Mouse Left", false);
    let frame = devices.sample(&actions);
    assert_eq!((frame.pressed.len(), frame.get("Use").released), (1, false));
    // Resting on the world: heard at once.
    devices.set_pointer([5.0, 5.0]);
    devices.set_on_screen(None);
    devices.set("Mouse Left", true);
    let frame = devices.sample(&actions);
    assert!(frame.get("Use").pressed && frame.button.pressed);
    devices.set("Mouse Left", false);
    devices.sample(&actions);
    // Moved onto the hotbar and pressed in one go: several ticks pass, and
    // nothing's heard until the screens say.
    devices.set_pointer([1.0, 1.0]);
    devices.set("Mouse Left", true);
    for _ in 0..3 {
        let frame = devices.sample(&actions);
        assert_eq!(frame.get("Use"), ActionState::default());
        assert_eq!(frame.button, ActionState::default());
    }
    devices.set_on_screen(Some(buy(None)));
    assert!(!devices.sample(&actions).get("Use").held);
    devices.set("Mouse Left", false);
    devices.set_on_screen(Some(buy(None)));
    devices.sample(&actions);
    // The same onto the world, a quick one: heard whole, a moment after.
    devices.set_pointer([5.0, 5.0]);
    devices.set("Mouse Left", true);
    devices.set("Mouse Left", false);
    assert!(!devices.sample(&actions).get("Use").pressed);
    devices.set_on_screen(None);
    let frame = devices.sample(&actions);
    assert!(frame.get("Use").pressed && frame.get("Use").released);
    assert!(frame.button.pressed && frame.button.released);
    assert!(!devices.sample(&actions).get("Use").pressed);
}

#[test]
fn the_left_button_is_pressed_held_and_released_on_the_ticks() {
    let actions = Actions::default();
    let mut devices = Devices::default();
    devices.set(POINTER_BUTTON, true);
    let b = devices.sample(&actions).button;
    assert!(b.pressed && b.held && !b.released);
    let b = devices.sample(&actions).button;
    assert!(!b.pressed && b.held && !b.released);
    devices.set(POINTER_BUTTON, false);
    let b = devices.sample(&actions).button;
    assert!(!b.pressed && !b.held && b.released);
    // A tap between two ticks is both.
    devices.set(POINTER_BUTTON, true);
    devices.set(POINTER_BUTTON, false);
    let b = devices.sample(&actions).button;
    assert!(b.pressed && !b.held && b.released);
    // Losing focus lets it go.
    devices.set(POINTER_BUTTON, true);
    devices.sample(&actions);
    devices.release_all();
    assert!(devices.sample(&actions).button.released);
}

#[test]
fn the_gamepad_goes_on_when_the_keys_are_let_go() {
    let actions = Actions::default();
    let mut devices = Devices::default();
    devices.set("Space", true);
    devices.set("Pad A", true);
    devices.set_sticks(Sticks {
        left: [1.0, 0.0],
        ..Sticks::default()
    });
    let first = devices.sample(&actions).get("Jump");
    assert!(first.pressed && first.held);
    for _ in 0..3 {
        devices.release_keys();
        devices.set("Pad A", true);
        let now = devices.sample(&actions);
        assert!(now.get("Jump").held && !now.get("Jump").pressed, "not anew");
        assert_eq!(now.get("Move").axis, [1.0, 0.0]);
    }
    devices.set("Pad A", false);
    assert!(!devices.sample(&actions).get("Jump").held, "the key is up");
}
