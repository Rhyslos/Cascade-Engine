//! The Cas in the manual and in docs/game-code.md, checked: each example
//! fenced `cas` is a whole file that loads by itself, and each fenced
//! `cas part` is lines that load inside a module or a method. The names a
//! game would have (its actions, tags, pictures' pieces…) are whatever the
//! examples use.

use crate::bridge::{Bridge, Names};
use crate::clips::Clips;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The first example fenced `fence` in docs/game-code.md's section called
/// `heading`, a whole file's last `end` left off so more can follow it.
pub(crate) fn docs_example(heading: &str, fence: &str) -> String {
    let docs = include_str!("../../../docs/game-code.md").replace("\r\n", "\n");
    let section = docs.split(&format!("\n## {heading}\n")).nth(1).unwrap();
    let code = section.split(&format!("```{fence}\n")).nth(1).unwrap();
    let code = code.split("```").next().unwrap();
    code.strip_suffix("end\n").unwrap_or(code).to_string()
}

/// Every example: its page and line, whether it's a whole file, and its code.
fn examples() -> Vec<(String, bool, String)> {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    // The recipes have a test of their own (`recipes_tests.rs`).
    let mut pages = vec![docs.join("game-code.md")];
    for entry in std::fs::read_dir(docs.join("manual")).unwrap() {
        pages.push(entry.unwrap().path());
    }
    pages.retain(|p| p.extension().is_some_and(|e| e == "md"));
    pages.sort();
    let mut found = Vec::new();
    for page in pages {
        let name = page.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&page)
            .unwrap()
            .replace("\r\n", "\n");
        let mut open: Option<(usize, bool, String)> = None;
        for (n, line) in text.lines().enumerate() {
            match (&mut open, line.trim()) {
                (None, "```cas") => open = Some((n + 1, true, String::new())),
                (None, "```cas part") => open = Some((n + 1, false, String::new())),
                (Some(_), "```") => {
                    let (at, whole, code) = open.take().unwrap();
                    found.push((format!("{name}:{at}"), whole, code));
                }
                (Some((_, _, code)), _) => {
                    code.push_str(line);
                    code.push('\n');
                }
                _ => {}
            }
        }
    }
    found
}

/// The names after `state.` in `text`: `Tag.Player` gives `Player`, and,
/// `deep`, `Bone.Soldier.Gun` gives `Soldier.Gun`.
fn names_of(text: &str, state: &str, deep: bool) -> BTreeSet<String> {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(&format!("{state}."))
        .filter(|(at, _)| !text[..*at].ends_with(|c| part(c) || c == '.'))
        .filter_map(|(at, found)| {
            let rest = &text[at + found.len()..];
            let end = rest.find(|c| !(part(c) || (deep && c == '.')));
            let name = rest[..end.unwrap_or(rest.len())].trim_end_matches('.');
            name.starts_with(|c: char| c.is_ascii_uppercase())
                .then(|| name.to_string())
        })
        .collect()
}

fn load(code: &str, all: &str) -> Result<(), String> {
    let list = |state: &str| -> Vec<String> { names_of(all, state, false).into_iter().collect() };
    let pairs = |state: &str| -> Vec<(String, Vec<String>)> {
        let mut files: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for name in names_of(all, state, true) {
            if let Some((file, part)) = name.split_once('.') {
                files.entry(file.into()).or_default().push(part.into());
            }
        }
        files.into_iter().collect()
    };
    let values = |state: &str, kind: crate::tiles::ValueKind| {
        list(state).into_iter().map(move |n| (n, kind))
    };
    let mut screens: BTreeMap<String, Vec<String>> = pairs("ScreenPart").into_iter().collect();
    for screen in list("ScreenFile") {
        screens.entry(screen).or_default();
    }
    let names = Names {
        look_files: Vec::new(),
        in_3d: false,
        stops: false,
        features: list("Feature"),
        features_on: Vec::new(),
        tags: list("Tag"),
        draw_layers: list("DrawLayer"),
        layers: list("Layer"),
        things: list("EntityFile"),
        levels: list("LevelFile"),
        screens: screens.into_iter().collect(),
        screen_events: vec!["BuyPressed".into(), "ResumePressed".into()],
        kept_events: vec!["FarmNamed".into()],
        text_keys: names_of(all, "Text", true).into_iter().collect(),
        languages: vec!["en".into(), "nb".into()],
        bones: pairs("Bone"),
        bone_clips: pairs("BoneAnimation"),
        models: Default::default(),
        asks: Vec::new(),
        pieces: list("Piece"),
        palettes: list("Palette"),
        materials: list("Material"),
        looks: Vec::new(),
        clips_files: list("AnimationsFile")
            .into_iter()
            .map(|n| (n, String::new()))
            .collect(),
        sounds: list("SoundFile"),
        effects: list("EffectFile"),
        moments: list("Moment"),
        saves: None,
        window: Default::default(),
        conversations: list("Conversation"),
        speakers: vec!["Mira".into()],
        cell_values: values("CellFlag", crate::tiles::ValueKind::YesNo)
            .chain(values("CellNumber", crate::tiles::ValueKind::Number))
            .chain(values("CellWord", crate::tiles::ValueKind::Words))
            .collect(),
    };
    let mut clips = String::from("format = 1\npicture = \"x\"\n");
    for look in list("Look") {
        clips.push_str(&format!("[[look]]\nname = \"{look}\"\npicture = \"y\"\n"));
    }
    for clip in list("Animation") {
        clips.push_str(&format!("[[clip]]\nname = \"{clip}\"\n"));
        if clip == "Idle" {
            for event in list("FrameEvent") {
                clips.push_str(&format!("[[clip.event]]\nframe = 0\nname = \"{event}\"\n"));
            }
            for hitbox in list("Hitbox") {
                clips.push_str(&format!(
                    "[[clip.hitbox]]\nname = \"{hitbox}\"\nsize = [1.0, 1.0]\nframes = [0]\n"
                ));
            }
        }
    }
    let clips: Clips = toml::from_str(&clips).map_err(|e| e.to_string())?;
    let tables = ["Item", "Crop"].map(|name| {
        let table = format!(
            "format = 1\nrow = \"{name}\"\ncolumns = [{{ name = \"name\", kind = \"words\" }}, \
             {{ name = \"price\", kind = \"whole\" }}, {{ name = \"days\", kind = \"whole\" }}, \
             {{ name = \"icon\", kind = \"clip\" }}]\nrows = [{}]\n",
            list(name)
                .iter()
                .map(|row| format!("[\"{row}\", \"{row}\", 1, 1, \"Idle\"]"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        (name.to_string(), crate::tables::read(&table).unwrap())
    });
    // What an example may bring in from another of the game's files.
    let others = [
        ("Hero", "export module Hero { method hurt(Vector2 from) { } }\nend\n"),
        ("Health", "import Entity from \"game\";\nexport event Died(Entity who);\nexport module Health { method hurt(int amount) { } method heal() { } method int remaining() { return 1; } }\nend\n"),
        ("Score", "export single module Score { int coins: 0; }\nend\n"),
        ("Stats", "export event HeartsGone();\nexport single module Stats { int coins: 0; int hearts: 3; int mostHearts: 3; method hurt(int much) { } }\nend\n"),
    ]
    .map(|(name, text)| (name.to_string(), text.to_string()));
    Bridge::cas_with_tables(
        code,
        "example",
        1,
        &list("Action"),
        BTreeMap::from([("Clips".to_string(), clips)]),
        &list("Tile"),
        &names,
        &tables,
        &others,
    )
    .map(drop)
    .map_err(|e| e.to_string())
}

#[test]
fn every_example_in_the_manual_loads() {
    let examples = examples();
    let all: String = examples.iter().map(|(_, _, code)| code.as_str()).collect();
    let library = "Action, Bone, BoneAnimation, Camera, CellFlag, Animation, Colliders, AnimationsFile, Dialogue, \
                   DrawLayer, Effects, EffectFile, Entity, EntityFile, Facing, Hit, Input, Lang, \
                   Language, Layer, LevelFile, Piece, Screens, ScreenPart, ScreenFile, Settings, \
                   Sound, SoundFile, Tag, Text, Tile, TraceOneWay, World";
    let mut wrong = Vec::new();
    for (place, whole, code) in &examples {
        let tried = if *whole {
            load(code, &all)
        } else {
            let head = format!("import {library} from \"game\";\n");
            let inside = format!("{head}module Example {{\n{code}\n}}\nend\n");
            let method = format!(
                "{head}module Example {{\nmethod example(Entity who) {{\n{code}\n}}\n}}\nend\n"
            );
            load(&inside, &all).or_else(|a| {
                load(&method, &all).map_err(|b| format!("in a module: {a}\n  in a method: {b}"))
            })
        };
        if let Err(why) = tried {
            wrong.push(format!("{place}: {why}"));
        }
    }
    assert!(!examples.is_empty());
    assert!(
        wrong.is_empty(),
        "{} of {}:\n{}",
        wrong.len(),
        examples.len(),
        wrong.join("\n")
    );
}

/// The first chapter's code is the finished level's (`samples/first-level`):
/// the last example of each file is that file.
#[test]
fn the_first_chapter_s_code_is_its_finished_level_s() {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/first-level");
    for file in ["Hero", "Hurts", "Door"] {
        let made = std::fs::read_to_string(sample.join(format!("{file}.cas"))).unwrap();
        let shown = examples()
            .into_iter()
            .rfind(|(place, _, code)| {
                place.starts_with("first-level.md") && code.starts_with(&format!("-- {file}:"))
            })
            .map(|(_, _, code)| code);
        assert_eq!(shown, Some(made.replace("\r\n", "\n")), "{file}.cas");
    }
}
