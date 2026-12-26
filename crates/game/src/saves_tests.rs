use super::*;

fn sample() -> GameSave {
    GameSave {
        kept: Vec::new(),
        singles: vec![SavedModule {
            module: "Purse".to_string(),
            state: None,
            fields: vec![("gold".to_string(), Saved::Int(120))],
            parts: Vec::new(),
        }],
        light: [0.5, 0.25, 1.0],
        look: Some("Winter".to_string()),
        format: FORMAT,
        about: "Spring 5, year 1".to_string(),
        level: "Cave".to_string(),
        world: "format = 1\n".to_string(),
        camera_start: Some([3.0, -4.5]),
        modules: vec![SavedEntity {
            entity: 2,
            modules: vec![SavedModule {
                module: "Goblin".to_string(),
                state: Some(Saved::Option {
                    state: "Mood".to_string(),
                    option: "Awake.Wary".to_string(),
                }),
                fields: vec![
                    ("hp".to_string(), Saved::Int(7)),
                    ("speed".to_string(), Saved::Float(1.5)),
                    ("name".to_string(), Saved::Text("Grub".to_string())),
                    ("home".to_string(), Saved::Vector2([1.0, -2.0])),
                    (
                        "loot".to_string(),
                        Saved::Array(vec![(Saved::Text("gold".to_string()), Saved::Int(3))]),
                    ),
                    ("friend".to_string(), Saved::Nothing),
                ],
                parts: vec![(
                    "bag".to_string(),
                    SavedModule {
                        module: "Bag".to_string(),
                        state: None,
                        fields: vec![("size".to_string(), Saved::Int(4))],
                        parts: Vec::new(),
                    },
                )],
            }],
        }],
    }
}

#[test]
fn a_saved_game_reads_back_as_it_was_written() {
    let save = sample();
    let text = write(&save).unwrap();
    assert_eq!(read(&text).unwrap(), save);
}

#[test]
fn what_a_save_says_about_itself_is_read_without_the_rest() {
    let folder = std::env::temp_dir().join(format!("cascade-about-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let longest = "\u{1}".repeat(LONGEST_ABOUT);
    for about in [
        "Spring 5, year 1",
        "",
        "Åse's \"farm\"\nlevel = 3\n",
        &longest,
    ] {
        let save = GameSave {
            about: about.to_string(),
            world: "x".repeat(20_000),
            ..sample()
        };
        std::fs::write(file(&folder, "Slot 1"), write(&save).unwrap()).unwrap();
        assert_eq!(saved_about(&folder, "Slot 1").as_deref(), Some(about));
    }
    // One from before, one that's no save, and none.
    std::fs::write(file(&folder, "Old"), "format = 6\nlevel = \"A\"\n").unwrap();
    std::fs::write(file(&folder, "Odd"), "nonsense").unwrap();
    assert_eq!(saved_about(&folder, "Old").as_deref(), Some(""));
    assert_eq!(saved_about(&folder, "Odd"), None);
    assert_eq!(saved_about(&folder, "Gone"), None);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn values_go_to_cas_s_and_back_and_modules_held_are_nothing() {
    let module = &sample().modules[0].modules[0];
    let snapshot = module.snapshot(&|_| Value::Nothing);
    assert_eq!(snapshot.fields[0].1, Value::Int(7));
    assert_eq!(SavedModule::of(&snapshot, &|_| None), *module);
}

#[test]
fn bad_saves_and_names_are_refused() {
    assert!(
        read("format = 9\nlevel = \"A\"\nworld = \"\"\n")
            .unwrap_err()
            .0
            .contains("newer")
    );
    assert!(read("nonsense").is_err());
    assert!(usable_name("Slot 1") && usable_name("quick_save"));
    assert!(!usable_name("") && !usable_name("../up") && !usable_name("a/b"));
    assert!(!usable_name(&"x".repeat(LONGEST_NAME + 1)));
}

proptest::proptest! {
    #[test]
    fn any_text_reads_as_a_save_or_says_why(text in ".{0,300}") {
        let _ = read(&text);
    }
}

/// A name one kind of save takes, the other takes too.
#[test]
fn the_world_s_saves_and_cas_s_own_take_the_same_names() {
    let long = "x".repeat(64);
    let too_long = "x".repeat(65);
    let names = [
        "Slot 1",
        "Day_3",
        "a-b",
        "Åses gård",
        "農場 1",
        &long,
        &too_long,
        "a/b",
        "a.b",
        "a:b",
        "tab\there",
    ];
    for name in names {
        let source = format!("string name: \"{name}\";\nSave.write(name, 1);\nend\n");
        let mut bridge = crate::bridge::Bridge::cas(&source, "main.cas", 1, &[]).unwrap();
        let said = bridge.take_said();
        let took = said.iter().all(|(_, line)| !line.contains("A save's name"));
        assert_eq!(took, usable_name(name), "{name}: {said:?}");
    }
}
