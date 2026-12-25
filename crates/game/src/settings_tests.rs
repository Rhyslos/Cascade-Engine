//! The player's settings, kept between runs.

use super::settings::Settings;
use super::*;
use crate::lines::{Lines, Translations};

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("cas-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn bridge_in(folder: &std::path::Path, source: &str) -> Bridge {
    bridge_with(folder, source, Window::default())
}

fn bridge_with(folder: &std::path::Path, source: &str, window: Window) -> Bridge {
    let names = Names {
        window,
        saves: Some(folder.to_path_buf()),
        languages: vec!["en".into(), "nb".into()],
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
    .unwrap_or_else(|why| panic!("{}", why.0));
    bridge.set_translations(Translations {
        languages: vec![
            ("en".into(), Lines(Default::default())),
            ("nb".into(), Lines(Default::default())),
        ],
    });
    bridge
}

#[test]
fn settings_read_back_and_numbers_out_of_range_come_in() {
    let made = Settings {
        language: "nb".into(),
        text_speed: 2.0,
        text_size: 1.2,
        screen_size: 0.9,
        volume: 0.25,
        music_volume: 0.5,
        sounds_volume: 0.75,
        shaking: false,
        rumble: false,
        flashes: false,
        window: Window {
            full_screen: Some(true),
            vertical_sync: Some(false),
            most_frames: Some(144),
            graphics: "OpenGL".into(),
        },
    };
    assert_eq!(Settings::read(&toml::to_string(&made).unwrap()), made);
    let wild = Settings::read("text_speed = 900.0\nvolume = -3.0\nlanguage = 5\n");
    assert_eq!(wild, Settings::default(), "a damaged file is as made");
    let wild = Settings::read("text_speed = 900.0\nvolume = -3.0\n");
    assert_eq!((wild.text_speed, wild.volume), (10.0, 0.0));
    assert_eq!(Settings::read("not toml at all ["), Settings::default());
}

#[test]
fn settings_set_in_one_run_are_there_in_the_next() {
    let folder = folder("runs");
    let source = r#"
import Settings, Language, Lang from "game";
single module Menu {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("{Settings.volume()} {Settings.textSpeed()} {Language.current()}");
            Settings.setVolume(0.5);
            Settings.setTextSpeed(2);
            Language.use(Lang.Nb);
        }
    }
}
end
"#;
    let mut first = bridge_in(&folder, source);
    first
        .tick(&mut World::default(), &Frame::default(), 1)
        .unwrap();
    assert_eq!(first.take_printed(), ["1.0 1.0 En"]);
    assert!(folder.join(super::settings::FILE).exists());
    let mut second = bridge_in(&folder, source);
    assert_eq!(second.language(), "nb");
    second
        .tick(&mut World::default(), &Frame::default(), 1)
        .unwrap();
    assert_eq!(second.take_printed(), ["0.5 2.0 Nb"]);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_player_s_volume_turns_every_sound_down() {
    let folder = folder("volume");
    let source = r#"
import Settings, Sound, SoundFile from "game";
single module Menu {
    int ticks: 0;
    update {
        ticks +: 1;
        check ticks {
            when 1 => { Settings.setVolume(0.5); Sound.playMusic(SoundFile.Song, 0.8); }
            when 2 => { Settings.setVolume(0.25); Settings.setMusicVolume(0.3); }
            or => { }
        }
    }
}
end
"#;
    let names = Names {
        saves: Some(folder.clone()),
        window: Default::default(),
        sounds: vec!["Song".into()],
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
    .unwrap_or_else(|why| panic!("{}", why.0));
    bridge
        .tick(&mut World::default(), &Frame::default(), 1)
        .unwrap();
    let asked = bridge.take_sounds();
    assert!(
        asked.contains(&SoundAsk::Music {
            sound: "Song".into(),
            volume: 0.8,
            fade: 0.5
        }),
        "{asked:?}"
    );
    bridge
        .tick(&mut World::default(), &Frame::default(), 2)
        .unwrap();
    // What's played stays as asked: the player's volumes are over it all.
    assert!(bridge.take_sounds().is_empty());
    assert_eq!(bridge.volumes(), [0.25, 0.3, 1.0]);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_faster_text_speed_types_words_out_faster() {
    use crate::screens::{Element, Screen, Shows};
    let typed_after = |speed: &str| {
        let folder = folder(&format!("speed{}", speed.replace('.', "_")));
        let source = format!(
            "import Settings from \"game\";\nsingle module Menu {{\n    init {{ Settings.setTextSpeed({speed}); }}\n}}\nend\n"
        );
        let mut bridge = bridge_in(&folder, &source);
        let mut line = Element::text("Line");
        if let Shows::Text { words, typing, .. } = &mut line.shows {
            *words = "Hello there, traveller".to_string();
            *typing = 20.0;
        }
        bridge.set_screens(&[(
            "Talk".to_string(),
            Screen {
                design: None,
                stays: false,
                keys: crate::screens::Keys::WhileHeld,
                style: Default::default(),
                steps: false,
                player: Default::default(),
                elements: vec![line],
            },
        )]);
        bridge.show_screens(&["Talk".to_string()]);
        let mut world = World::default();
        for tick in 1..=7 {
            bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        }
        let _ = std::fs::remove_dir_all(folder);
        bridge.screen_state().typing["Talk.Line"].shown
    };
    let (plain, fast) = (typed_after("1"), typed_after("2"));
    assert!(fast > plain + 1, "{plain} {fast}");
}

/// The settings example in docs/game-code.md reads.
#[test]
fn the_docs_settings_example_reads() {
    let code = crate::manual_tests::docs_example("The player's settings", "cas");
    let folder = folder("docs");
    bridge_in(&folder, &format!("{code}end\n"));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_window_is_the_game_s_own_until_the_player_chooses() {
    let folder = folder("window");
    let source = "import Settings, GraphicsMode from \"game\";
print(\"{Settings.fullScreen()} {Settings.verticalSync()} {Settings.mostFrames()} {Settings.graphicsMode()}\");
after 0.05 {
    Settings.setFullScreen(false);
    Settings.setVerticalSync(true);
    Settings.setMostFrames(5000);
    Settings.setGraphicsMode(GraphicsMode.Vulkan);
    print(\"{Settings.fullScreen()} {Settings.verticalSync()} {Settings.mostFrames()} {Settings.graphicsMode()}\");
}
end
";
    let own = Window {
        full_screen: Some(true),
        vertical_sync: Some(false),
        most_frames: Some(60),
        graphics: String::new(),
    };
    let mut bridge = bridge_with(&folder, source, own);
    assert_eq!(bridge.window_chosen(), Window::default());
    let mut world = World::default();
    for tick in 1..=10 {
        bridge
            .tick(&mut world, &crate::input::Frame::default(), tick)
            .unwrap();
    }
    let said: Vec<String> = bridge.take_said().into_iter().map(|(_, l)| l).collect();
    assert_eq!(said, ["true false 60 Automatic", "false true 1000 Vulkan"]);
    let chosen = bridge.window_chosen();
    assert_eq!(
        (chosen.most_frames, chosen.graphics.as_str()),
        (Some(1000), "Vulkan")
    );
    assert_eq!(window_kept(&folder), chosen, "there before the next start");
    // A mode there isn't is as none chosen.
    std::fs::write(
        folder.join("settings.toml"),
        "[window]\ngraphics = \"Best\"\n",
    )
    .unwrap();
    assert_eq!(window_kept(&folder), Window::default());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_player_s_sizes_are_kept_and_brought_in_range() {
    let folder = folder("sizes");
    let source = "import Settings from \"game\";
Settings.setTextSize(1.25);
Settings.setScreenSize(90);
print(\"{Settings.textSize()} {Settings.screenSize()}\");
end
";
    let mut bridge = bridge_in(&folder, source);
    assert_eq!(
        bridge.sizes(),
        crate::screens::Sizes {
            text: 1.25,
            screen: 3.0
        }
    );
    let mut world = World::default();
    bridge
        .tick(&mut world, &crate::input::Frame::default(), 1)
        .unwrap();
    let kept = Settings::load(&folder);
    assert_eq!((kept.text_size, kept.screen_size), (1.25, 3.0));
    let _ = std::fs::remove_dir_all(folder);
}
