use super::*;
use crate::input::{Actions, Devices, OnScreen};
use crate::screens::{Element, Keys, Screen, Shows};

/// A button called `name` at `at`, 60 by 20, sitting in `parent`.
fn button(name: &str, at: [f32; 2], parent: Option<&str>) -> Element {
    let mut button = Element::button(name);
    button.offset = at;
    button.size = [60.0, 20.0];
    button.parent = parent.map(str::to_string);
    if let Shows::Button { heard, words, .. } = &mut button.shows {
        *heard = "Pressed".to_string();
        *words = name.to_string();
    }
    button
}

/// A game showing `elements` as its screen Menu, printing what's pressed.
struct Menu {
    bridge: Bridge,
    world: World,
    devices: Devices,
    tick: u64,
}

impl Menu {
    fn new(elements: Vec<Element>, keys: Keys, held: bool) -> Self {
        let source = "import Pressed, World from \"game\";\n\nexport single module Hears {\n    link Pressed: heard;\n    method heard(int item, string words) {\n        print(\"{words} {item}\");\n    }\n}\nend\n";
        let names = Names {
            screens: vec![(
                "Menu".into(),
                elements.iter().map(|e| e.name.clone()).collect(),
            )],
            screen_events: vec!["Pressed".into()],
            ..Names::default()
        };
        let mut bridge = Bridge::cas_with_tables(
            source,
            "menu.cas",
            1,
            &[],
            BTreeMap::new(),
            &[],
            &names,
            &[],
            &[],
        )
        .unwrap();
        let screen = Screen {
            keys,
            elements,
            ..Screen::default()
        };
        bridge.set_screens(&[("Menu".to_string(), screen)]);
        bridge.show_screens(&["Menu".to_string()]);
        if held {
            let mut c = bridge.lua.app_data_mut::<Context>().unwrap();
            c.holds.insert("Pause".into());
        }
        let mut menu = Self {
            bridge,
            world: World::default(),
            devices: Devices::default(),
            tick: 0,
        };
        menu.go();
        menu
    }

    /// Runs a tick; what was printed.
    fn go(&mut self) -> Vec<String> {
        self.tick += 1;
        let frame = self.devices.sample(&Actions::default());
        self.bridge
            .tick(&mut self.world, &frame, self.tick)
            .unwrap();
        self.bridge.take_printed()
    }

    /// Taps `key` over a tick, and what was printed by the next.
    fn tap(&mut self, key: &str) -> Vec<String> {
        self.devices.set(key, true);
        let mut said = self.go();
        self.devices.set(key, false);
        said.extend(self.go());
        said
    }

    fn on(&self) -> Option<String> {
        self.bridge
            .screen_state()
            .on_button
            .map(|on| match on.item {
                Some(n) => format!("{} {n}", on.part),
                None => on.part,
            })
    }
}

/// Resume above Options, and Sound beside Options.
fn pause() -> Vec<Element> {
    vec![
        button("Options", [10.0, 40.0], None),
        button("Resume", [10.0, 10.0], None),
        button("Sound", [100.0, 40.0], None),
    ]
}

#[test]
fn a_held_game_s_menu_starts_on_its_top_button_and_goes_the_way_that_s_pushed() {
    let mut menu = Menu::new(pause(), Keys::WhileHeld, true);
    assert_eq!(menu.on().as_deref(), Some("Menu.Resume"));
    for (key, on) in [
        ("S", "Menu.Options"),
        ("Pad Right", "Menu.Sound"),
        ("Left", "Menu.Options"),
        ("Up", "Menu.Resume"),
        // Past the top, round to the bottom of the same column.
        ("Up", "Menu.Options"),
        ("Down", "Menu.Resume"),
    ] {
        assert!(menu.tap(key).is_empty());
        assert_eq!(menu.on().as_deref(), Some(on), "{key}");
    }
}

#[test]
fn a_button_in_line_comes_before_a_nearer_one_to_the_side() {
    let parts = vec![
        button("Less", [0.0, 0.0], None),
        button("More", [200.0, 0.0], None),
        button("Close", [40.0, 40.0], None),
    ];
    let mut menu = Menu::new(parts, Keys::WhileHeld, true);
    menu.tap("Right");
    assert_eq!(menu.on().as_deref(), Some("Menu.More"));
    // Nothing straight below: the nearest to the side.
    menu.tap("Down");
    assert_eq!(menu.on().as_deref(), Some("Menu.Close"));
}

#[test]
fn accept_presses_the_button_the_keys_are_on_once() {
    let mut menu = Menu::new(pause(), Keys::WhileHeld, true);
    menu.tap("S");
    menu.devices.set("Pad A", true);
    let mut said = menu.go();
    for _ in 0..30 {
        said.extend(menu.go());
    }
    assert_eq!(said, ["Options 0"]);
}

#[test]
fn the_press_that_chose_a_button_does_nothing_else() {
    let mut menu = Menu::new(pause(), Keys::WhileHeld, true);
    menu.devices.set("Space", true);
    assert_eq!(menu.go(), ["Resume 0"]);
    let c = menu.bridge.lua.app_data_ref::<Context>().unwrap();
    assert!(!c.frame.get("Jump").pressed);
}

#[test]
fn a_held_stick_goes_on_after_a_moment() {
    let many = (0..6)
        .map(|n| button(&format!("B{n}"), [10.0, 25.0 * n as f32], None))
        .collect();
    let mut menu = Menu::new(many, Keys::WhileHeld, true);
    menu.devices.set("Down", true);
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.B1"));
    for _ in 0..20 {
        menu.go();
    }
    assert_eq!(menu.on().as_deref(), Some("Menu.B1"), "not yet");
    for _ in 0..14 {
        menu.go();
    }
    assert_eq!(menu.on().as_deref(), Some("Menu.B3"));
}

#[test]
fn buttons_over_a_running_game_leave_its_keys_alone_unless_the_screen_says_so() {
    let mut menu = Menu::new(pause(), Keys::WhileHeld, false);
    menu.tap("S");
    assert_eq!(menu.on(), None);
    assert!(menu.tap("Space").is_empty());
    let mut title = Menu::new(pause(), Keys::Always, false);
    assert_eq!(title.tap("Space"), ["Resume 0"]);
}

#[test]
fn a_pop_up_takes_the_keys_and_a_list_s_items_are_each_a_button() {
    let mut popup = Element::popup("Sure");
    popup.size = [200.0, 100.0];
    let mut list = Element::list("Slots");
    list.parent = Some("Sure".into());
    let mut item = button("Slot", [0.0, 0.0], Some("Slots"));
    if let Shows::Button { words, .. } = &mut item.shows {
        *words = "Save {item}".into();
    }
    let mut parts = pause();
    parts.extend([popup, list, item]);
    let mut menu = Menu::new(parts, Keys::WhileHeld, true);
    let mut c = menu.bridge.lua.app_data_mut::<Context>().unwrap();
    let items = ["one", "two"].map(String::from).to_vec();
    c.screens.items.insert("Menu.Slots".into(), items);
    c.screens.parts.insert("Menu.Sure".into(), true);
    drop(c);
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.Slot 0"));
    menu.tap("S");
    assert_eq!(menu.tap("Space"), ["Save two 1"]);
    // Closed, the keys go back to the buttons under it.
    let mut c = menu.bridge.lua.app_data_mut::<Context>().unwrap();
    c.screens.parts.insert("Menu.Sure".into(), false);
    drop(c);
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.Resume"));
}

#[test]
fn the_mouse_coming_onto_a_button_takes_the_keys_along() {
    let mut menu = Menu::new(pause(), Keys::WhileHeld, true);
    menu.devices.set_on_screen(Some(OnScreen {
        part: "Menu.Sound".into(),
        item: None,
        button: None,
        keeps_clicks: true,
    }));
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.Sound"));
    // Resting there, it leaves the keys be.
    menu.tap("Left");
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.Options"));
}

#[test]
fn a_screen_for_the_mouse_alone_takes_no_keys_however_still_the_game_is() {
    let mut bar = Menu::new(pause(), Keys::Never, true);
    assert_eq!(bar.on(), None);
    assert!(bar.tap("Space").is_empty());
}

#[test]
fn code_sends_the_keys_to_a_button_and_asks_which_they_are_on() {
    let mut menu = Menu::new(pause(), Keys::WhileHeld, true);
    let lit = |menu: &Menu| menu.bridge.lua.app_data_ref::<Context>().unwrap().lit();
    let mut c = menu.bridge.lua.app_data_mut::<Context>().unwrap();
    assert!(c.can_be_pressed("Menu.Sound") && !c.can_be_pressed("Menu.Gone"));
    c.send_keys("Menu.Sound".into(), 0);
    drop(c);
    // Asked in the same tick, it's there already.
    assert_eq!(lit(&menu).unwrap().part, "Menu.Sound");
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.Sound"));
    menu.tap("Left");
    assert_eq!(lit(&menu).unwrap().part, "Menu.Options");
    // With no keys on any, it's the one under the mouse.
    let mut bar = Menu::new(pause(), Keys::Never, false);
    assert_eq!(lit(&bar), None);
    bar.devices.set_on_screen(Some(OnScreen {
        part: "Menu.Resume".into(),
        item: None,
        button: None,
        keeps_clicks: true,
    }));
    bar.go();
    assert_eq!(lit(&bar).unwrap().part, "Menu.Resume");
}

#[test]
fn a_button_sent_to_before_its_list_has_its_items_is_gone_to_once_they_re_there() {
    let mut list = Element::list("Rows");
    list.offset = [0.0, 60.0];
    let parts = vec![
        button("Close", [0.0, 0.0], None),
        list,
        button("Row", [0.0, 0.0], Some("Rows")),
    ];
    let set = |menu: &Menu, change: &dyn Fn(&mut Context)| {
        change(&mut menu.bridge.lua.app_data_mut::<Context>().unwrap());
    };
    let items = |c: &mut Context| {
        let items = ["a", "b"].map(String::from).to_vec();
        c.screens.items.insert("Menu.Rows".into(), items);
    };
    let mut menu = Menu::new(parts.clone(), Keys::WhileHeld, true);
    set(&menu, &|c| c.send_keys("Menu.Row".into(), 1));
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.Close"), "no rows yet");
    set(&menu, &items);
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.Row 1"));
    // The player going elsewhere first is let be.
    let mut menu = Menu::new(parts, Keys::WhileHeld, true);
    set(&menu, &|c| c.send_keys("Menu.Row".into(), 1));
    menu.go();
    menu.tap("Down");
    set(&menu, &items);
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.Close"));
}

#[test]
fn a_loop_of_parents_and_no_buttons_at_all_are_nothing_to_go_to() {
    let mut parts = vec![
        button("A", [0.0, 0.0], Some("B")),
        button("B", [0.0, 30.0], Some("A")),
    ];
    let mut menu = Menu::new(parts.clone(), Keys::WhileHeld, true);
    menu.tap("S");
    assert!(menu.on().is_some());
    parts.iter_mut().for_each(|p| p.hidden = true);
    assert_eq!(Menu::new(parts, Keys::WhileHeld, true).on(), None);
}

#[test]
fn a_list_shows_the_game_s_own_things_as_they_change() {
    let mut list = Element::list("Slots");
    if let Shows::List { from, each, .. } = &mut list.shows {
        (*from, *each) = ("Bag.slots".into(), "Slot".into());
    }
    let mut slot = button("Slot", [0.0, 0.0], Some("Slots"));
    if let Shows::Button { words, .. } = &mut slot.shows {
        *words = "{item.kind} \"{item.count}\"".into();
    }
    // Shown and coloured by what each item is, and by its place.
    let mut full = Element::panel("Full");
    full.parent = Some("Slot".into());
    full.shown_while = "item.count > 1".into();
    full.colour_from = "either item.kind == \"Egg\"? [1, 1, 0] or nothing".into();
    let mut held = Element::panel("Held");
    held.parent = Some("Slots".into());
    held.shown_while = "number == Bag.held".into();
    let screen = Screen {
        elements: vec![list, slot, full, held],
        keys: Keys::Always,
        ..Screen::default()
    };
    let shown = [("Menu".to_string(), screen)];
    let (code, _) = crate::screens::code(&shown);
    let source = format!(
        r#"import Pressed from "game";
data Slot {{ string kind; int count; }}
single module Bag {{
    int held: 1;
    Array(Slot) slots: [{{ kind: "Hoe", count: 1 }}, nothing];
    link Pressed: used;
    method used(int item, string words) {{
        print("{{item}} {{words}}");
        slots[0].count +: 1;
        slots.add({{ kind: "Egg", count: 3 }});
    }}
}}
{code}end
"#
    );
    let names = Names {
        screens: vec![(
            "Menu".into(),
            ["Slots", "Slot", "Full", "Held"].map(String::from).to_vec(),
        )],
        screen_events: vec!["Pressed".into()],
        ..Names::default()
    };
    let tables = [];
    let none = BTreeMap::new();
    let mut bridge =
        Bridge::cas_with_tables(&source, "bag.cas", 1, &[], none, &[], &names, &tables, &[])
            .unwrap_or_else(|why| panic!("{}", why.0));
    bridge.set_screens(&shown);
    bridge.show_screens(&["Menu".to_string()]);
    let mut menu = Menu {
        bridge,
        world: World::default(),
        devices: Devices::default(),
        tick: 0,
    };
    menu.go();
    let words = |menu: &Menu| menu.bridge.screen_state().item_words["Menu.Slot"].clone();
    assert_eq!(
        words(&menu),
        ["Hoe \"1\"", ""],
        "an empty place shows nothing"
    );
    menu.go();
    assert_eq!(menu.on().as_deref(), Some("Menu.Slot 0"));
    assert_eq!(menu.tap("Space"), ["0 Hoe \"1\""]);
    assert_eq!(words(&menu), ["Hoe \"2\"", "", "Egg \"3\""]);
    let state = menu.bridge.screen_state();
    assert_eq!(state.items["Menu.Slots"].len(), 3);
    assert_eq!(state.item_shown["Menu.Full"], [true, false, true]);
    let yellow = Some([1.0, 1.0, 0.0, 1.0]);
    assert_eq!(state.item_colours["Menu.Full"], [None, None, yellow]);
    assert_eq!(state.colour("Menu.Full", Some(2)), yellow);
    // An empty place can be the one in hand.
    assert_eq!(state.item_shown["Menu.Held"], [false, true, false]);
    assert_eq!(state.shows("Menu.Held", Some(1)), Some(true));
}

/// A game with a text box, `Name`, over a button and another box, printing
/// what it hears, and `E` whenever a key it listens to goes down.
fn naming() -> Menu {
    let name = |at: [f32; 2], name: &str, heard_as: &str| {
        let mut made = Element::text_box(name);
        made.offset = at;
        if let Shows::TextBox { heard, longest, .. } = &mut made.shows {
            (*heard, *longest) = (heard_as.to_string(), 8);
        }
        made
    };
    let elements = vec![
        name([10.0, 10.0], "Name", "Named"),
        button("Start", [10.0, 40.0], None),
        name([10.0, 70.0], "Dog", ""),
    ];
    let source = r#"
import Pressed, Named, Input, Action, Screens, ScreenPart from "game";
single module Hears {
    link Pressed: pressed;
    link Named: named;
    method pressed(int item, string words) { print("pressed {words}"); }
    method named(string words) {
        print("named {words}, in it {Screens.wordsIn(ScreenPart.Menu.Name)}");
        is words == "x"? then { Screens.setText(ScreenPart.Menu.Name, "Ola"); }
    }
    update {
        is Input.isPressed(Action.Jump)? then { print("jumps"); }
    }
}
end
"#;
    let names = Names {
        screens: vec![(
            "Menu".into(),
            elements.iter().map(|e| e.name.clone()).collect(),
        )],
        screen_events: vec!["Pressed".into()],
        kept_events: vec!["Named".into(), "Pressed".into()],
        ..Names::default()
    };
    let actions = Actions::default().0.into_keys().collect::<Vec<_>>();
    let none = BTreeMap::new();
    let mut bridge =
        Bridge::cas_with_tables(source, "name.cas", 1, &actions, none, &[], &names, &[], &[])
            .unwrap_or_else(|why| panic!("{}", why.0));
    let screen = Screen {
        keys: Keys::Always,
        elements,
        ..Screen::default()
    };
    bridge.set_screens(&[("Menu".to_string(), screen)]);
    bridge.show_screens(&["Menu".to_string()]);
    let mut menu = Menu {
        bridge,
        world: World::default(),
        devices: Devices::default(),
        tick: 0,
    };
    menu.go();
    menu
}

impl Menu {
    /// Types `letters`, each a key the game may listen to as well.
    fn type_in(&mut self, letters: &str) -> Vec<String> {
        let mut said = Vec::new();
        for letter in letters.chars() {
            let typed = crate::typing::Typed::Letters(letter.to_string());
            self.devices.type_in(typed);
            let key = match letter {
                ' ' => "Space".to_string(),
                _ => letter.to_uppercase().to_string(),
            };
            said.extend(self.tap(&key));
        }
        said
    }

    fn words(&self, part: &str) -> Option<String> {
        self.bridge.screen_state().texts.get(part).cloned()
    }

    fn typing_in(&self) -> Option<(String, usize)> {
        let on = self.bridge.screen_state().typing_in?;
        Some((on.part, on.caret))
    }

    /// Clicks `part`, heard as `heard`; what was printed.
    fn click(&mut self, part: &str, heard: &str) -> Vec<String> {
        self.devices.set_on_screen(Some(OnScreen {
            part: part.to_string(),
            item: None,
            button: Some((heard.to_string(), "a click".to_string())),
            keeps_clicks: true,
        }));
        self.tap("Mouse Left")
    }
}

#[test]
fn a_player_types_in_a_text_box_and_the_game_hears_only_the_words() {
    let mut menu = naming();
    assert_eq!(menu.on().as_deref(), Some("Menu.Name"));
    // Typed letters go nowhere until the box is pressed.
    menu.devices
        .type_in(crate::typing::Typed::Letters("no".into()));
    menu.go();
    assert_eq!(menu.words("Menu.Name"), None);
    // The space that presses it isn't typed in it.
    assert!(menu.type_in(" ").is_empty());
    assert_eq!(menu.typing_in(), Some(("Menu.Name".into(), 0)));
    // W and the space bar move and jump elsewhere; here they're letters.
    assert!(menu.type_in("w e").is_empty());
    assert_eq!(menu.words("Menu.Name").as_deref(), Some("w e"));
    menu.tap("Left");
    menu.tap("Backspace");
    menu.devices.set("Backspace", true);
    menu.devices.again("Backspace");
    menu.go();
    menu.devices.set("Backspace", false);
    assert_eq!(menu.words("Menu.Name").as_deref(), Some("e"));
    menu.type_in("so many letters");
    assert_eq!(menu.words("Menu.Name").as_deref(), Some("so manye"));
    assert_eq!(
        menu.tap("Enter"),
        ["named so manye, in it so manye"],
        "kept once"
    );
    assert_eq!(menu.typing_in(), None);
    assert_eq!(menu.on().as_deref(), Some("Menu.Name"));
    // Esc puts back what was there.
    menu.type_in(" ");
    menu.type_in("x");
    menu.tap("Backspace");
    menu.tap("Backspace");
    assert_eq!(menu.words("Menu.Name").as_deref(), Some("so man"));
    assert!(menu.tap("Escape").is_empty());
    assert_eq!(menu.words("Menu.Name").as_deref(), Some("so manye"));
    assert_eq!(menu.typing_in(), None);
}

#[test]
fn tab_a_click_elsewhere_and_a_hidden_screen_end_typing() {
    use crate::typing::heard_as;
    let mut menu = naming();
    let box_click = heard_as("Menu.Name");
    assert!(menu.click("Menu.Name", &box_click).is_empty());
    menu.type_in("x");
    // Kept, and code's own words for it stay.
    assert_eq!(menu.tap("Tab"), ["named x, in it x"]);
    assert_eq!(menu.words("Menu.Name").as_deref(), Some("Ola"));
    assert_eq!(menu.typing_in(), None, "a button comes after it");
    assert_eq!(menu.on().as_deref(), Some("Menu.Start"));
    // From the last box Tab goes round to the first, and into it.
    menu.click("Menu.Dog", &heard_as("Menu.Dog"));
    menu.type_in("Rex");
    assert!(menu.tap("Tab").is_empty(), "heard as nothing");
    assert_eq!(menu.words("Menu.Dog").as_deref(), Some("Rex"));
    assert_eq!(menu.typing_in(), Some(("Menu.Name".into(), 3)));
    // A click on the box itself goes on; one on a button keeps, and presses it.
    menu.click("Menu.Name", &box_click);
    assert!(menu.typing_in().is_some());
    assert_eq!(
        menu.click("Menu.Start", "Pressed"),
        ["named Ola, in it Ola", "pressed a click"]
    );
    // Its screen gone, so is the typing, and nothing is heard.
    menu.click("Menu.Name", &box_click);
    menu.type_in("f");
    let hide = |menu: &mut Menu| {
        let mut c = menu.bridge.lua.app_data_mut::<Context>().unwrap();
        c.screens.shown.remove("Menu");
    };
    hide(&mut menu);
    assert!(menu.go().is_empty());
    assert_eq!(menu.typing_in(), None);
}

#[test]
fn a_gamepad_types_on_a_keyboard_on_the_screen() {
    let mut menu = naming();
    let keyboard = |menu: &Menu| menu.bridge.screen_state().keyboard.is_some();
    // Keys bring none up; the gamepad's Accept does, on a letter.
    menu.type_in(" ");
    assert!(!keyboard(&menu));
    menu.tap("Escape");
    menu.tap("Pad A");
    assert!(keyboard(&menu));
    let key = |n: usize| Some(format!("On-screen keyboard.Letter {n}"));
    assert_eq!(menu.on(), key(10));
    let shift = |menu: &Menu| menu.words("On-screen keyboard.Shift");
    assert_eq!(shift(&menu).as_deref(), Some("abc"));
    // Capitals first, then small letters.
    menu.tap("Pad A");
    assert_eq!(shift(&menu).as_deref(), Some("ABC"));
    menu.tap("Pad Right");
    menu.tap("Pad A");
    menu.tap("Pad Up");
    assert_eq!(menu.on(), key(1));
    menu.tap("Pad A");
    menu.tap("Pad Y");
    menu.tap("Pad A");
    menu.tap("Pad X");
    assert_eq!(menu.words("Menu.Name").as_deref(), Some("Qw2 "));
    // Down past the letters to the wide keys.
    for _ in 0..4 {
        menu.tap("Pad Down");
    }
    assert_eq!(menu.on().as_deref(), Some("On-screen keyboard.Shift"));
    for _ in 0..3 {
        menu.tap("Pad Right");
    }
    assert_eq!(menu.on().as_deref(), Some("On-screen keyboard.Done"));
    assert_eq!(menu.tap("Pad A"), ["named Qw2 , in it Qw2 "]);
    assert!(!keyboard(&menu));
    assert_eq!(menu.on().as_deref(), Some("Menu.Name"));
    // B puts back, Start keeps.
    menu.tap("Pad A");
    menu.tap("Pad X");
    menu.tap("Pad B");
    assert_eq!(menu.words("Menu.Name").as_deref(), Some("Qw2 "));
    menu.tap("Pad A");
    menu.tap("Pad X");
    assert_eq!(menu.tap("Pad Start"), ["named Qw2, in it Qw2"]);
}

#[test]
fn the_keyboard_goes_for_real_keys_and_comes_for_a_mouse_s_second_click() {
    use crate::typing::heard_as;
    let mut menu = naming();
    let keyboard = |menu: &Menu| menu.bridge.screen_state().keyboard.is_some();
    menu.tap("Pad A");
    assert!(keyboard(&menu));
    menu.type_in("a");
    assert!(!keyboard(&menu), "real keys are there");
    assert!(menu.typing_in().is_some());
    menu.tap("Pad A");
    assert!(keyboard(&menu), "back with the gamepad");
    menu.tap("Enter");
    // A double-click brings none up; another click later does.
    let click = heard_as("Menu.Name");
    menu.click("Menu.Name", &click);
    menu.click("Menu.Name", &click);
    assert!(!keyboard(&menu));
    for _ in 0..60 {
        menu.go();
    }
    menu.click("Menu.Name", &click);
    assert!(keyboard(&menu));
    // Clicked on, it types, and it's no click elsewhere.
    menu.click("On-screen keyboard.Space", "key space");
    assert_eq!(menu.words("Menu.Name").as_deref(), Some("a "));
    assert!(keyboard(&menu));
    assert_eq!(
        menu.click("On-screen keyboard.Done", "key done"),
        ["named a , in it a "]
    );
}
