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
    let names = Names {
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
        volume: 0.25,
        music_volume: 0.5,
        sounds_volume: 0.75,
        shaking: false,
        flashes: false,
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
                keys: false,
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
