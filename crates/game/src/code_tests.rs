use super::*;
use crate::bridge::{Bridge, ClipNames, library};
use crate::input::Frame;
use crate::world::{Transform, World};

/// Game code's library, with the clips `Idle` and `Walk`.
fn lib() -> String {
    let clips = ClipNames {
        clips: vec!["Idle".to_string(), "Walk".to_string()],
        ..ClipNames::default()
    };
    library(&["Move".to_string(), "Jump".to_string()], &clips, &[])
}

const WALKER: &str = r##"
import Animation from "game";

state Mood = [Calm, Angry, Combat [Melee, Ranged]];

module Walker {
    group "Moving";
    float speed: 5 (0..10, "How fast it walks");
    int lives: 3;
    group "Looks";
    Colour tint: "#59A1E0";
    Vector2 home: [1, 2];
    Animation idle: Animation.Idle;
    Mood mood: Mood.Combat.Melee;
    bool climbs: true;
    string label: "Hero";
    Array(int) bag: [];
    float worked: 2 * 3;
    private float secret: 1;
}

single module Score {
    int points: 0;
}
end
"##;

#[test]
fn files_are_named_as_cas_imports_them() {
    assert_eq!(cas_name("player.cas").as_deref(), Some("player"));
    assert_eq!(
        cas_name("enemies/goblin.cas").as_deref(),
        Some("enemies/goblin")
    );
    assert_eq!(cas_name("my walker-2.cas").as_deref(), Some("my walker-2"));
    assert_eq!(cas_name("bad#name.cas"), None);
    assert_eq!(cas_name("a//b.cas"), None);
    assert_eq!(cas_name("../up.cas"), None);
    assert_eq!(cas_name("player.ctable"), None);
    assert_eq!(
        root(&["a".to_string(), "b/c".to_string()]),
        "import all from \"a\";\nimport all from \"b/c\";\nend\n"
    );
}

#[test]
fn a_project_s_modules_and_their_fields_come_from_cas_info() {
    let others = vec![("walker".to_string(), WALKER.to_string())];
    let Found {
        mistakes, modules, ..
    } = check(&root(&["walker".to_string()]), ROOT, &others, &lib());
    assert_eq!(mistakes, vec![]);
    // The single module isn't one to put on an entity.
    assert_eq!(modules.len(), 1, "{modules:?}");
    let walker = &modules[0];
    assert_eq!(
        (walker.name.as_str(), walker.file.as_str()),
        ("Walker", "walker.cas")
    );
    let names: Vec<&str> = walker.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "speed", "lives", "tint", "home", "idle", "mood", "climbs", "label", "bag", "worked"
        ],
        "private fields aren't shown"
    );
    let speed = walker.field("speed").unwrap();
    assert_eq!(speed.ty, Type::Float);
    assert_eq!(speed.start, Some(Saved::Float(5.0)));
    assert_eq!(speed.range, Some((0.0, 10.0)));
    assert_eq!(speed.tip.as_deref(), Some("How fast it walks"));
    assert_eq!(speed.group.as_deref(), Some("Moving"));
    assert_eq!(walker.field("lives").unwrap().start, Some(Saved::Int(3)));
    assert_eq!(
        walker.field("tint").unwrap().group.as_deref(),
        Some("Looks")
    );
    assert_eq!(walker.field("tint").unwrap().ty, Type::Colour);
    assert_eq!(
        walker.field("home").unwrap().start,
        Some(Saved::Numbers(vec![1.0, 2.0]))
    );
    let idle = walker.field("idle").unwrap();
    assert_eq!(
        idle.ty,
        Type::Option {
            state: "Animation".to_string(),
            options: vec!["Idle".to_string(), "Walk".to_string()]
        }
    );
    assert_eq!(idle.start, Some(Saved::Text("Idle".to_string())));
    let mood = walker.field("mood").unwrap();
    let Type::Option { options, .. } = &mood.ty else {
        panic!("{mood:?}");
    };
    assert!(options.contains(&"Combat.Melee".to_string()), "{options:?}");
    assert_eq!(mood.start, Some(Saved::Text("Combat.Melee".to_string())));
    assert_eq!(
        walker.field("climbs").unwrap().start,
        Some(Saved::Bool(true))
    );
    assert_eq!(
        walker.field("label").unwrap().start,
        Some(Saved::Text("Hero".to_string()))
    );
    assert!(!walker.field("bag").unwrap().ty.is_shown());
    // Worked out, not written plainly: no start the editor can show.
    assert_eq!(walker.field("worked").unwrap().start, None);
}

#[test]
fn mistakes_are_found_before_running_with_their_file_and_line() {
    let others = vec![(
        "broken".to_string(),
        "module Broken {\n    update {\n        nope();\n    }\n}\nend\n".to_string(),
    )];
    let Found { mistakes, .. } = check(&root(&["broken".to_string()]), ROOT, &others, &lib());
    assert_eq!(mistakes.len(), 1, "{mistakes:?}");
    assert_eq!(
        (mistakes[0].file.as_str(), mistakes[0].line),
        ("broken.cas", 3)
    );
    // Two files exporting one name clash in the hidden first file.
    let others = vec![
        ("a".to_string(), "export module Same { }\nend\n".to_string()),
        ("b".to_string(), "export module Same { }\nend\n".to_string()),
    ];
    let Found { mistakes, .. } = check(
        &root(&["a".to_string(), "b".to_string()]),
        ROOT,
        &others,
        &lib(),
    );
    assert!(mistakes.iter().any(|m| m.file == ROOT), "{mistakes:?}");
}

#[test]
fn code_using_entity_is_read_as_the_engine_runs_it() {
    // `entity` is the engine's own field, so a module using it has no
    // mistakes and is offered; a real mistake in one is found, with its line.
    let good = "module Hopper {\n    float height: 2;\n    update {\n        entity.position +: [0, height] * delta;\n    }\n}\nend\n";
    let others = vec![("hopper".to_string(), good.to_string())];
    let Found {
        mistakes, modules, ..
    } = check(&root(&["hopper".to_string()]), ROOT, &others, &lib());
    assert!(mistakes.is_empty(), "{mistakes:?}");
    assert_eq!(modules.len(), 1);
    assert_eq!(modules[0].name, "Hopper");
    let bad = good.replace("entity.position", "entity.positon");
    let others = vec![("hopper".to_string(), bad)];
    let Found { mistakes, .. } = check(&root(&["hopper".to_string()]), ROOT, &others, &lib());
    assert_eq!(mistakes.len(), 1, "{mistakes:?}");
    assert_eq!(
        (mistakes[0].file.as_str(), mistakes[0].line),
        ("hopper.cas", 4)
    );
}

#[test]
fn values_are_checked_against_their_field_s_type() {
    assert!(Type::Float.fits(&Saved::Int(2)));
    assert!(!Type::Int.fits(&Saved::Float(2.5)));
    assert!(!Type::Float.fits(&Saved::Float(f64::NAN)));
    assert!(Type::Vector2.fits(&Saved::Numbers(vec![1.0, 2.0])));
    assert!(!Type::Vector2.fits(&Saved::Numbers(vec![1.0])));
    assert!(!Type::Colour.fits(&Saved::Numbers(vec![1.0, 2.0, 0.0, 1.0])));
    let clip = Type::Option {
        state: "Animation".to_string(),
        options: vec!["Idle".to_string()],
    };
    assert!(clip.fits(&Saved::Text("Idle".to_string())));
    assert!(!clip.fits(&Saved::Text("Run".to_string())));
    assert_eq!(clip.plain_start(), Some(Saved::Text("Idle".to_string())));
    assert_eq!(Type::Other("Array(int)".to_string()).plain_start(), None);
}

#[test]
fn a_value_kept_for_a_field_gone_or_changed_is_a_trouble_and_never_given() {
    let others = vec![("walker".to_string(), WALKER.to_string())];
    let Found { modules, .. } = check(&root(&["walker".to_string()]), ROOT, &others, &lib());
    let mut walker = Component::new("Walker");
    walker.values.insert("speed".to_string(), Saved::Float(7.0));
    walker
        .values
        .insert("jumpHeight".to_string(), Saved::Float(4.0));
    walker.values.insert("lives".to_string(), Saved::Float(2.5));
    assert_eq!(
        troubles(&walker, &modules),
        vec![
            Trouble::NoField("jumpHeight".to_string()),
            Trouble::Misfit("lives".to_string())
        ]
    );
    let given: Vec<(String, Saved)> = values_for(&walker, &modules[0])
        .into_iter()
        .map(|(f, v)| (f.name.clone(), v))
        .collect();
    assert_eq!(given, vec![("speed".to_string(), Saved::Float(7.0))]);
    assert_eq!(
        troubles(&Component::new("Gone"), &modules),
        vec![Trouble::NoModule]
    );
    assert!(
        Trouble::NoModule
            .words("Slime", "Gone")
            .contains("a module called Gone")
    );
}

#[test]
fn values_chosen_reach_the_module_before_its_init_runs() {
    let main = r#"
import Animation from "game";
state Mood = [Calm, Angry, Combat [Melee, Ranged]];
module Walker {
    float speed: 5;
    int lives: 3;
    bool climbs: false;
    string label: "";
    Vector2 home: [0, 0];
    Colour tint: [1, 1, 1];
    Animation idle: Animation.Idle;
    Mood mood: Mood.Calm;
    init {
        print("{speed} {lives} {climbs} {label} {home} {tint} {idle} {mood}");
    }
}
end
"#;
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::default());
    let mut clip_files = std::collections::BTreeMap::new();
    let mut file = crate::clips::Clips::new("picture");
    for name in ["Idle", "Walk"] {
        file.clips.push(crate::clips::Clip::new(name, Vec::new()));
    }
    clip_files.insert("clips".to_string(), file);
    let mut bridge = Bridge::cas_with_clips(main, "main.cas", 1, &[], clip_files).unwrap();
    let option = |state: &str, options: &[&str]| Type::Option {
        state: state.to_string(),
        options: options.iter().map(|o| o.to_string()).collect(),
    };
    bridge.put_on_with(
        hero,
        "Walker",
        vec![
            ("speed".to_string(), Type::Float, Saved::Float(6.5)),
            ("lives".to_string(), Type::Int, Saved::Int(9)),
            ("climbs".to_string(), Type::Bool, Saved::Bool(true)),
            (
                "label".to_string(),
                Type::Text,
                Saved::Text("Hero".to_string()),
            ),
            (
                "home".to_string(),
                Type::Vector2,
                Saved::Numbers(vec![1.0, 2.0]),
            ),
            (
                "tint".to_string(),
                Type::Colour,
                Saved::Numbers(vec![1.0, 0.5, 0.0, 1.0]),
            ),
            (
                "idle".to_string(),
                option("Animation", &["Idle", "Walk"]),
                Saved::Text("Walk".to_string()),
            ),
            (
                "mood".to_string(),
                option("Mood", &["Calm", "Angry", "Combat.Melee", "Combat.Ranged"]),
                Saved::Text("Combat.Ranged".to_string()),
            ),
            // One that doesn't fit is passed over: the field keeps its start.
            ("lives".to_string(), Type::Int, Saved::Float(2.5)),
        ],
    );
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(
        bridge.take_printed(),
        vec!["6.5 9 true Hero [1.0, 2.0] [1.0, 0.5, 0.0, 1.0] Walk Combat.Ranged"]
    );
}

#[test]
fn components_are_saved_in_levels_with_their_values_and_read_back() {
    let mut world = World::default();
    let id = world.spawn("Hero", Transform::default());
    let mut walker = Component::new("Walker");
    walker.values.insert("speed".to_string(), Saved::Float(6.5));
    walker.values.insert("lives".to_string(), Saved::Int(9));
    walker
        .values
        .insert("climbs".to_string(), Saved::Bool(true));
    walker
        .values
        .insert("idle".to_string(), Saved::Text("Walk".to_string()));
    walker
        .values
        .insert("home".to_string(), Saved::Numbers(vec![1.0, 2.5]));
    world.get_mut(id).unwrap().code = vec![walker, Component::new("Health")];
    let text = crate::level::write(&world);
    assert!(
        text.contains("[[entity.code]]\nmodule = \"Walker\""),
        "{text}"
    );
    assert!(text.contains("speed = 6.5"), "{text}");
    let back = crate::level::read(&text).unwrap();
    let entity = back.iter().next().unwrap().1;
    assert_eq!(entity.code, world.get(id).unwrap().code);
    // A value that isn't one of the kinds written is refused, saying where.
    let bad = text.replace("speed = 6.5", "speed = { x = 1 }");
    let why = crate::level::read(&bad).unwrap_err().0;
    assert!(why.contains("Walker") && why.contains("speed"), "{why}");
}

#[test]
fn a_copy_takes_its_file_s_components_unless_they_re_its_own() {
    let mut file = World::default();
    let top = file.spawn("Slime", Transform::default());
    file.get_mut(top).unwrap().code = vec![Component::new("Walker")];
    let mut level = World::default();
    let copy = level.spawn("Slime", Transform::default());
    level.get_mut(copy).unwrap().link = Some(crate::copies::Link {
        file: "file-id".to_string(),
        own: Vec::new(),
    });
    level.graft(&file, top, copy);
    assert_eq!(
        level.get(copy).unwrap().code,
        vec![Component::new("Walker")]
    );
    // Not its own: not written with the level, as its file has it.
    assert!(!crate::level::write(&level).contains("Walker"));
}

#[test]
fn a_module_s_methods_and_events_and_an_entity_s_own_events_come_from_cas_info() {
    let door = "import Entity from \"game\";\n\
                module Door {\n\
                    event Opened(int times);\n\
                    event Shut();\n\
                    method open(Entity who) { }\n\
                    method knock(int times, string by) { }\n\
                    private method secret() { }\n\
                    static method make() { }\n\
                }\n\
                end\n";
    let others = vec![("door".to_string(), door.to_string())];
    let Found {
        mistakes,
        modules,
        entity_events,
        ..
    } = check(&root(&["door".to_string()]), ROOT, &others, &lib());
    assert_eq!(mistakes, vec![]);
    let door = &modules[0];
    let shown = |s: &[crate::code::Signature]| s.iter().map(|x| x.shown()).collect::<Vec<_>>();
    assert_eq!(shown(&door.methods), ["open(Entity)", "knock(int, string)"]);
    assert_eq!(shown(&door.events), ["Opened(int)", "Shut()"]);
    let names: Vec<&str> = entity_events.iter().map(|e| e.name.as_str()).collect();
    for event in ["Frame", "Landed", "HitWall", "AnimationEnded", "Entered"] {
        assert!(names.contains(&event), "{names:?}");
    }
}

#[test]
fn a_game_uses_a_library_from_its_libraries_folder_by_name() {
    let names = vec![
        "hero".to_string(),
        "libraries/kit/main".to_string(),
        "libraries/kit/bits".to_string(),
    ];
    let first = root(&names);
    assert!(!first.contains("libraries/"), "{first}");
    let others = vec![
        (
            "hero".to_string(),
            "import Coins from \"kit\";\nexport module Hero {\n    int gold: Coins.start;\n}\nend\n".to_string(),
        ),
        (
            "libraries/kit/main".to_string(),
            "import Start from \"bits\";\nexport single module Coins {\n    int start: Start.gold;\n}\nend\n".to_string(),
        ),
        (
            "libraries/kit/bits".to_string(),
            "export single module Start {\n    int gold: 5;\n}\nend\n".to_string(),
        ),
    ];
    let Found {
        mistakes, modules, ..
    } = check(&first, ROOT, &others, &lib());
    assert_eq!(mistakes, vec![]);
    assert!(modules.iter().any(|m| m.name == "Hero"), "{modules:?}");
}

#[test]
fn built_in_code_is_named_after_its_saved_entity_file_and_back() {
    assert_eq!(
        built_in_name("enemies/slime.centity").as_deref(),
        Some("enemies/slime.centity")
    );
    assert_eq!(built_in_name("slime.clevel"), None);
    assert_eq!(built_in_name("bad/../slime.centity"), None);
    assert_eq!(
        built_in_file("enemies/slime.centity.cas"),
        Some("enemies/slime.centity")
    );
    assert_eq!(built_in_file("enemies/slime.cas"), None);
}
