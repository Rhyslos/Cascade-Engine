use super::*;
use crate::input::{Actions, Devices};
use crate::links::{ENTITY, Link};
use crate::world::{Look, Transform};

fn world_with(names: &[&str]) -> World {
    let mut world = World::default();
    for (n, name) in names.iter().enumerate() {
        let id = world.spawn(name, Transform::at([n as f32, 0.0]));
        world.get_mut(id).unwrap().look = Some(Look::new("slime"));
    }
    world
}

fn run(source: &str, world: &mut World, ticks: u64) -> Result<Vec<EntityId>, ScriptError> {
    let mut bridge = Bridge::new(source, "test", 1)?;
    let mut changed = Vec::new();
    for tick in 1..=ticks {
        changed = bridge.tick(world, &Frame::default(), tick)?;
    }
    Ok(changed)
}

#[test]
fn the_engine_table_holds_the_list_and_nothing_else() {
    let source = "
        local names = {}
        for name in engine do table.insert(names, name) end
        table.sort(names)
        found = table.concat(names, ' ')
    ";
    let bridge = Bridge::new(source, "test", 1).unwrap();
    let found: String = bridge.lua.globals().get("found").unwrap();
    let mut calls: Vec<&str> = CALLS.to_vec();
    calls.sort();
    assert_eq!(found, calls.join(" "));
}

#[test]
fn start_runs_once_and_tick_every_tick() {
    let source = "
        local starts, ticks = 0, 0
        function start() starts += 1 end
        function tick()
            ticks += 1
            engine.set_position(engine.find('A'), starts, ticks)
        end
    ";
    let mut world = world_with(&["A"]);
    let changed = run(source, &mut world, 3).unwrap();
    let (id, a, _) = world.iter_placed().next().unwrap();
    assert_eq!(a.position, [1.0, 3.0]);
    assert_eq!(changed, vec![id]);
}

#[test]
fn reading_leaves_nothing_changed() {
    let source = "function tick() local x, y = engine.position(engine.find('A')) end";
    let mut world = world_with(&["A"]);
    assert!(run(source, &mut world, 2).unwrap().is_empty());
}

#[test]
fn transforms_and_looks_are_read_and_set() {
    let source = "
        function tick()
            local a = engine.find('A')
            engine.set_rotation(a, 90)
            engine.set_scale(a, 1000)
            engine.set_flipped(a, not engine.flipped(a))
            engine.set_tint(a, 0.5, 2, -1)
            engine.set_piece(a, 'walk 2')
            local r, g, b, alpha = engine.tint(a)
            assert(r == 0.5 and g == 1 and b == 0 and alpha == 1)
            assert(engine.piece(a) == 'walk 2')
            assert(engine.scale(a) == 100)
            assert(engine.name(a) == 'A')
        end
    ";
    let mut world = world_with(&["A"]);
    run(source, &mut world, 1).unwrap();
    let (_, place, a) = world.iter_placed().next().unwrap();
    assert_eq!(place.rotation, std::f32::consts::FRAC_PI_2);
    assert!(place.flip_x);
    assert_eq!(a.look.as_ref().unwrap().tint, [0.5, 1.0, 0.0, 1.0]);
}

#[test]
fn families_are_seen() {
    let mut world = World::default();
    let parent = world.spawn("Parent", Transform::default());
    world.spawn_child(parent, "Child", Transform::default());
    let source = "
        function tick()
            local p = engine.find('Parent')
            local kids = engine.children(p)
            assert(#kids == 1)
            assert(engine.parent(kids[1]) == p)
            assert(engine.parent(p) == nil)
            assert(#engine.entities() == 2)
            assert(engine.find('Nobody') == nil)
        end
    ";
    run(source, &mut world, 1).unwrap();
}

#[test]
fn a_removed_entity_is_gone_even_when_its_slot_is_reused() {
    let mut world = world_with(&["A"]);
    let mut bridge = Bridge::new(
        "function tick() if not kept then kept = engine.find('A') end end",
        "test",
        1,
    )
    .unwrap();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let a = world.iter().next().unwrap().0;
    world.despawn(a);
    world.spawn("B", Transform::default());
    let check = "assert(not engine.exists(kept)); assert(engine.name(kept) == nil)
                 engine.set_position(kept, 5, 5)";
    bridge
        .lua
        .globals()
        .set(
            "tick",
            bridge
                .lua
                .load(format!("return function() {check} end"))
                .eval::<Function>()
                .unwrap(),
        )
        .unwrap();
    let changed = bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    assert!(changed.is_empty());
    assert_eq!(world.iter_placed().next().unwrap().1.position, [0.0, 0.0]);
}

#[test]
fn nonsense_numbers_find_nothing() {
    let source = "
        function tick()
            for _, n in {-1, 0.5, 1e300, 0/0, 12345678} do
                assert(not engine.exists(n))
            end
        end
    ";
    run(source, &mut world_with(&["A"]), 1).unwrap();
}

#[test]
fn the_input_is_seen_through_actions() {
    let actions = Actions::default();
    let mut devices = Devices::default();
    devices.set("D", true);
    devices.set("Space", true);
    let frame = devices.sample(&actions);
    let mut bridge = Bridge::new(
        "function tick()
            local x, y = engine.axis('Move')
            assert(x == 1 and y == 0)
            assert(engine.pressed('Jump') and engine.held('Jump'))
            assert(not engine.released('Jump'))
            assert(not engine.held('No such action'))
        end",
        "test",
        1,
    )
    .unwrap();
    bridge.tick(&mut World::default(), &frame, 1).unwrap();
}

#[test]
fn the_clock_is_the_games() {
    let source = "
        function tick()
            assert(engine.tick() == 30)
            assert(engine.time() == 0.5)
            assert(engine.delta() == 1 / 60)
        end
    ";
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    bridge
        .tick(&mut World::default(), &Frame::default(), 30)
        .unwrap();
}

#[test]
fn the_clock_follows_the_game_s_ticks_a_second() {
    let source = "
        function tick()
            assert(engine.tick() == 30)
            assert(engine.time() == 1)
            assert(engine.delta() == 1 / 30)
        end
    ";
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    bridge.set_ticks_per_second(30);
    bridge
        .tick(&mut World::default(), &Frame::default(), 30)
        .unwrap();
    // Cas's `delta` is one tick too.
    let mut bridge = Bridge::cas(
        "module C { update { print(delta); } }\nC c: new C;\nend\n",
        "test.cas",
        1,
        &[],
    )
    .unwrap();
    bridge.set_ticks_per_second(20);
    bridge
        .tick(&mut World::default(), &Frame::default(), 1)
        .unwrap();
    assert_eq!(bridge.take_printed(), vec!["0.05"]);
}

#[test]
fn the_same_seed_runs_the_same() {
    let source = "
        function tick()
            for _, id in engine.entities() do
                engine.set_position(id, engine.random() * 10, engine.random_int(1, 6))
            end
        end
    ";
    let once = |seed| {
        let mut world = world_with(&["A", "B", "C"]);
        let mut bridge = Bridge::new(source, "test", seed).unwrap();
        for tick in 1..=10 {
            bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        }
        world
            .iter_placed()
            .map(|(_, p, _)| p.position)
            .collect::<Vec<_>>()
    };
    assert_eq!(once(42), once(42));
    assert_ne!(once(42), once(43));
}

#[test]
fn nothing_reaches_the_computer() {
    for line in [
        "local t = os.time()",
        "local r = math.random()",
        "math.randomseed(1)",
        "local n = collectgarbage('count')",
        "print('hi')",
        "require('x')",
        "io.write('x')",
    ] {
        let error = Bridge::new(line, "test", 1).unwrap_err();
        assert!(!error.0.is_empty(), "{line}");
    }
}

#[test]
fn the_engine_table_cant_be_changed() {
    assert!(Bridge::new("engine.random = function() return 4 end", "test", 1).is_err());
    assert!(Bridge::new("math.floor = nil", "test", 1).is_err());
}

#[test]
fn mistakes_say_where_they_are() {
    let error = Bridge::new("local x = ", "player", 1).unwrap_err();
    assert!(error.0.contains("player:1:"), "{error}");
    let mut world = world_with(&["A"]);
    let error = run(
        "function tick()\n engine.set_position('A', 1, 2)\nend",
        &mut world,
        1,
    )
    .unwrap_err();
    assert!(error.0.contains("test:2:"), "{error}");
    assert_eq!(world.len(), 1, "the world comes back after a mistake");
}

#[test]
fn a_loop_that_never_ends_is_stopped() {
    let mut world = world_with(&["A"]);
    let error = run("function tick() while true do end end", &mut world, 1).unwrap_err();
    assert!(error.0.contains("longer than a second"), "{error}");
    assert_eq!(world.len(), 1);
}

#[test]
fn a_tick_after_a_stopped_one_runs_in_full() {
    // The first tick never ends and is stopped; the ones after run as
    // usual, each with its own second, nothing left over from the first.
    let source = "
        local ticks = 0
        function tick()
            ticks += 1
            if ticks == 1 then while true do end end
            local n = 0
            for i = 1, 200000 do n += i end
            engine.set_position(engine.entities()[1], ticks, n % 7)
        end
    ";
    let mut world = world_with(&["A"]);
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    let error = bridge.tick(&mut world, &Frame::default(), 1).unwrap_err();
    assert!(error.0.contains("longer than a second"), "{error}");
    for tick in 2..=4 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let a = world.iter_placed().next().unwrap().1;
    assert_eq!(a.position[0], 4.0, "the three later ticks all ran");
}

#[test]
fn numbers_that_aren_t_real_are_refused_by_the_call_s_name() {
    for (call, args) in [
        ("set_position", "a, 0/0, 0"),
        ("set_position", "a, 0, math.huge"),
        ("set_rotation", "a, 0/0"),
        ("set_scale", "a, -math.huge"),
        ("set_tint", "a, 1, 1, 0/0"),
        ("set_tint", "a, 1, 1, 1, 0/0"),
    ] {
        let mut world = world_with(&["A"]);
        let source =
            format!("function tick() local a = engine.find('A') engine.{call}({args}) end");
        let error = run(&source, &mut world, 1).unwrap_err();
        assert!(error.0.contains(call), "{call}({args}): {error}");
        let (_, place, a) = world.iter_placed().next().unwrap();
        assert_eq!(*place, Transform::at([0.0, 0.0]), "{call}({args})");
        assert_eq!(a.look.as_ref().unwrap().tint, Look::new("slime").tint);
        assert!(crate::level::read(&crate::level::write(&world)).is_ok());
    }
}

/// Runs Cas `source` for `ticks` ticks, giving what it printed.
fn run_cas(source: &str, seed: u64, ticks: u64) -> Result<Vec<String>, ScriptError> {
    let mut bridge = Bridge::cas(source, "test.cas", seed, &[])?;
    let mut world = World::default();
    for tick in 1..=ticks {
        bridge.tick(&mut world, &Frame::default(), tick)?;
    }
    Ok(bridge.take_printed())
}

#[test]
fn cas_runs_its_top_first_then_a_frame_each_tick() {
    let source = r#"
print("ready");
single module Counter {
    int ticks: 0;
    float seconds: 0.0;
    update {
        ticks +: 1;
        seconds +: delta;
        is ticks == 60? then {
            print("a second:", ticks, seconds);
        }
    }
}
end
"#;
    let printed = run_cas(source, 1, 60).unwrap();
    assert_eq!(printed.first().map(String::as_str), Some("ready"));
    let last = printed.last().unwrap();
    assert!(last.starts_with("a second: 60 1.0"), "{printed:?}");
}

#[test]
fn cas_timers_run_on_the_game_s_ticks() {
    let source = r#"
after 0.5 {
    print("half a second");
}
end
"#;
    assert!(run_cas(source, 1, 29).unwrap().is_empty());
    assert_eq!(run_cas(source, 1, 30).unwrap(), ["half a second"]);
}

#[test]
fn cas_s_random_numbers_are_the_engine_s_seeded_ones() {
    let source = r#"
print(Random.int(1, 1000000), Random.int(1, 1000000));
end
"#;
    let first = run_cas(source, 7, 0).unwrap();
    assert_eq!(
        first,
        run_cas(source, 7, 0).unwrap(),
        "the same seed, the same game"
    );
    assert_ne!(first, run_cas(source, 8, 0).unwrap(), "the seed is used");
}

#[test]
fn cas_mistakes_are_all_found_before_anything_runs() {
    let source = "print(\"never\");\nint x: \"words\";\nprint(y);\nend\n";
    let error = Bridge::cas(source, "test.cas", 1, &[]).unwrap_err();
    assert!(error.0.contains("test.cas, line 2"), "{error}");
    assert!(error.0.contains("test.cas, line 3"), "{error}");
}

#[test]
fn cas_that_quits_or_never_ends_is_stopped() {
    let quits = "after 0.1 {\n    quit;\n}\nend\n";
    let error = run_cas(quits, 1, 10).unwrap_err();
    assert!(error.0.contains("quit"), "{error}");
    let forever = "single module Spin {\n    update {\n        loop {\n        }\n    }\n}\nend\n";
    let error = run_cas(forever, 1, 1).unwrap_err();
    assert!(error.0.contains("longer than a second"), "{error}");
}

/// The game's ready-made actions, by name.
fn action_names() -> Vec<String> {
    Actions::default().0.keys().cloned().collect()
}

#[test]
fn cas_code_moves_the_entity_it_is_put_on_with_the_game_s_input() {
    let source = r#"
import Input, Action from "game";

module Walker {
    init {
        print("on", entity, "at", entity.position);
    }
    update {
        entity.position +: Input.axis(Action.Move) * 6 * delta;
        is Input.isPressed(Action.Jump)? then {
            entity.turn +: 90;
            entity.size: 2;
            entity.mirrored: true;
        }
    }
}
end
"#;
    let mut world = world_with(&["Hero", "Other"]);
    let hero = world.iter().next().unwrap().0;
    let mut bridge = Bridge::cas(source, "walker.cas", 1, &action_names()).unwrap();
    bridge.put_on(hero, "Walker");
    let mut devices = Devices::default();
    devices.set("D", true);
    devices.set("Space", true);
    let actions = Actions::default();
    for tick in 1..=60 {
        let frame = devices.sample(&actions);
        let changed = bridge.tick(&mut world, &frame, tick).unwrap();
        assert_eq!(changed, vec![hero], "only its own entity changes");
    }
    let local = world.local(hero).unwrap();
    assert!((local.position[0] - 6.0).abs() < 1e-4, "{local:?}");
    assert!((local.rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    assert_eq!(local.scale, 2.0);
    assert!(local.flip_x);
    assert_eq!(bridge.take_printed(), vec!["on Entity at [0.0, 0.0]"]);
}

#[test]
fn cas_s_library_holds_the_game_s_actions_and_misspelt_ones_are_mistakes() {
    let text = library(&action_names(), &ClipNames::default(), &[]);
    assert!(
        text.contains("export state Action = [Jump, Move];"),
        "{text}"
    );
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        assert!(
            indent % 4 == 0,
            "every line in whole steps of four: {line:?}"
        );
    }
    assert!(
        library(&["Not a name".to_string()], &ClipNames::default(), &[])
            .contains("export state Action = [NoActionsYet];")
    );
    let source = "import Input, Action from \"game\";\nbool b: Input.isHeld(Action.Jumpp);\nend\n";
    let error = Bridge::cas(source, "test.cas", 1, &action_names()).unwrap_err();
    assert!(
        error
            .0
            .contains("test.cas, line 2: `Action` has no option called `Jumpp`"),
        "{error}"
    );
}

#[test]
fn cas_s_one_of_a_kind_module_is_not_put_on_an_entity() {
    let mut world = world_with(&["Hero"]);
    let hero = world.iter().next().unwrap().0;
    let mut bridge = Bridge::cas(
        "single module Score { int n: 0; }\nend\n",
        "test.cas",
        1,
        &[],
    )
    .unwrap();
    bridge.put_on(hero, "Score");
    let error = bridge.tick(&mut world, &Frame::default(), 1).unwrap_err();
    assert!(error.0.contains("`Score` is a single module"), "{error}");
}

#[test]
fn actions_cas_can_t_use_are_left_out_and_said_so_and_input_is_always_there() {
    for words in [
        &["end", "Jump"][..],
        &["is"],
        &["wait", "Move"],
        &["Not a name"],
        &[],
    ] {
        let actions: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        let source = "import Input, Action from \"game\";\nprint(\"ready\");\nend\n";
        let mut bridge = Bridge::cas(source, "test.cas", 1, &actions)
            .unwrap_or_else(|e| panic!("{actions:?}: {e}"));
        let printed = bridge.take_printed();
        assert_eq!(
            printed.last().map(String::as_str),
            Some("ready"),
            "{actions:?}"
        );
        for word in words.iter().filter(|w| !usable_action(w)) {
            assert!(
                printed
                    .iter()
                    .any(|line| line.contains(&format!("`{word}` is left out"))),
                "{actions:?}: {printed:?}"
            );
        }
    }
    assert!(usable_action("Jump") && usable_action("move_left"));
    assert!(!usable_action("end") && !usable_action("2Jump") && !usable_action(""));
}

/// A clips file with a walk (two frames, a step on the second), an idle
/// clip, a red look, and a walk facing four ways.
fn walker_clips() -> BTreeMap<String, Clips> {
    use crate::clips::{Clip, ClipLook, Event};
    let mut clips = Clips::new("hero");
    let mut walk = Clip::new("Walk", vec!["w1".to_string(), "w2".to_string()]);
    walk.fps = 10.0;
    walk.events.push(Event {
        frame: 2,
        name: "Step".to_string(),
    });
    walk.events.push(Event {
        frame: 1,
        name: "Lift".to_string(),
    });
    clips.clips.push(walk);
    clips.clips.push(Clip::new("Idle", vec!["i1".to_string()]));
    clips.clips.push(Clip::new("Two words", vec![]));
    clips.looks.push(ClipLook {
        name: "Red".to_string(),
        picture: "red".to_string(),
    });
    BTreeMap::from([("walker".to_string(), clips)])
}

/// A world of one entity, Hero, whose look plays the walker's `clip`.
fn walking(clip: &str) -> (World, EntityId) {
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::default());
    world.get_mut(hero).unwrap().look = Some(Look {
        clips: Some(crate::clips::Playing::new("walker", clip)),
        ..Look::new("")
    });
    (world, hero)
}

#[test]
fn cas_s_library_holds_the_game_s_clips_looks_and_frame_events() {
    let names = ClipNames::of(walker_clips().values());
    assert_eq!(names.clips, vec!["Idle", "Two words", "Walk"]);
    let text = library(&action_names(), &names, &[]);
    for line in [
        "export state Animation = [Idle, Walk];",
        "export state Look = [Red];",
        "export state FrameEvent = [Lift, Step];",
        "export state Facing = [Right, DownRight, Down, DownLeft, Left, UpLeft, Up, UpRight];",
    ] {
        assert!(text.contains(line), "{text}");
    }
    let none = library(&[], &ClipNames::default(), &[]);
    assert!(
        none.contains("export state Animation = [NoAnimationsYet];"),
        "{none}"
    );
    let source = "import Animation from \"game\";\nAnimation c: Animation.Walkk;\nend\n";
    let error = Bridge::cas_with_clips(source, "test.cas", 1, &[], walker_clips()).unwrap_err();
    assert!(
        error
            .0
            .contains("test.cas, line 2: `Animation` has no option called `Walkk`"),
        "{error}"
    );
    let bridge =
        Bridge::cas_with_clips("print(1);\nend\n", "test.cas", 1, &[], walker_clips()).unwrap();
    let mut bridge = bridge;
    let mut world = World::default();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let printed = bridge.take_printed();
    assert!(
        printed[0].contains("The animation `Two words` is left out of game code"),
        "{printed:?}"
    );
}

#[test]
fn a_module_plays_clips_shows_looks_faces_ways_and_hears_frame_events() {
    let source = r#"
import Animation, Look, FrameEvent, Facing from "game";

module Walker {
    int steps: 0;
    int lifts: 0;
    int ticks: 0;
    link entity.Frame: onFrame;
    init {
        print("playing", entity.animation, "in", entity.look, "facing", entity.facing);
    }
    method onFrame(FrameEvent which) {
        check which {
            when Step { steps +: 1; }
            when Lift { lifts +: 1; }
        }
    }
    update {
        entity.animation: Animation.Walk;
        entity.look: Look.Red;
        entity.facing: Facing.Down;
        ticks +: 1;
        is ticks == 60? then {
            print(steps, "steps", lifts, "lifts", "playing", entity.animation);
        }
    }
}
end
"#;
    let (mut world, hero) = walking("Idle");
    let mut bridge = Bridge::cas_with_clips(source, "walker.cas", 1, &[], walker_clips()).unwrap();
    bridge.put_on(hero, "Walker");
    for tick in 1..=60 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let playing = world
        .get(hero)
        .unwrap()
        .look
        .clone()
        .unwrap()
        .clips
        .unwrap();
    assert_eq!(playing.clip, "Walk");
    assert_eq!(playing.look.as_deref(), Some("Red"));
    assert_eq!(playing.facing, crate::clips::Facing::Down);
    assert!(
        (playing.started - 1.0 / 60.0).abs() < 1e-9,
        "it started on the first tick, and setting it again carries on: {}",
        playing.started
    );
    // Ten frames a second, two frames: the walk starts on tick 1, its
    // first frame (a lift) is heard on tick 2 and every fifth of a second
    // after, its second (a step) from tick 7.
    let printed = bridge.take_printed();
    assert_eq!(
        printed[1..],
        [
            "playing Idle in nothing facing Right".to_string(),
            "5 steps 5 lifts playing Walk".to_string()
        ]
    );
}

#[test]
fn a_frame_event_is_heard_once_on_the_tick_its_frame_comes_before_update() {
    let source = r#"
import FrameEvent from "game";

module Listener {
    int ticks: 0;
    link entity.Frame: onFrame;
    method onFrame(FrameEvent which) {
        is which == FrameEvent.Step? then {
            print(ticks + 1);              -- this tick, before its update
        }
    }
    update {
        ticks +: 1;
    }
}
end
"#;
    let (mut world, hero) = walking("Walk");
    let mut bridge = Bridge::cas_with_clips(source, "test.cas", 1, &[], walker_clips()).unwrap();
    bridge.put_on(hero, "Listener");
    for tick in 1..=30 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    // The second frame shows from 0.1 s (tick 6), again from 0.3 s (tick
    // 18) and 0.5 s (tick 30).
    let printed = bridge.take_printed();
    assert_eq!(
        &printed[printed.len() - 3..],
        ["6", "18", "30"],
        "{printed:?}"
    );
}

#[test]
fn a_frames_sound_is_asked_for_where_it_stands_each_time_the_frame_comes() {
    let (mut world, hero) = walking("Walk");
    let mut clips = walker_clips();
    for file in clips.values_mut() {
        for clip in file.clips.iter_mut().filter(|c| c.name == "Walk") {
            clip.sounds.push(crate::clips::FrameSound {
                frame: 2,
                sound: "step".into(),
                volume: 0.5,
            });
            clip.events.clear();
        }
    }
    let mut bridge = Bridge::cas_with_clips("end\n", "test.cas", 1, &[], clips).unwrap();
    let mut heard = Vec::new();
    for tick in 1..=30 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        for ask in bridge.take_sounds() {
            heard.push((tick, ask));
        }
    }
    let ticks: Vec<u64> = heard.iter().map(|(tick, _)| *tick).collect();
    assert_eq!(ticks, [6, 18, 30]);
    let at = world.world_transform(hero).unwrap().position;
    assert_eq!(
        heard[0].1,
        crate::bridge::SoundAsk::Play {
            sound: "step".into(),
            volume: 0.5,
            at: Some(at),
        }
    );
}

#[test]
fn a_frame_event_reaches_only_its_own_entity_s_modules_and_heard_goes() {
    let source = r#"
import FrameEvent from "game";

module Listener {
    link entity.Frame: onFrame;
    method onFrame(FrameEvent which) {
        print("{entity.position.x} {which}");
    }
}
end
"#;
    let (mut world, hero) = walking("Walk");
    let still = world.spawn("Still", Transform::at([5.0, 0.0]));
    let mut bridge = Bridge::cas_with_clips(source, "test.cas", 1, &[], walker_clips()).unwrap();
    bridge.put_on(hero, "Listener");
    bridge.put_on(still, "Listener");
    for tick in 1..=6 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let printed = bridge.take_printed();
    assert_eq!(
        &printed[printed.len() - 2..],
        ["0.0 Lift", "0.0 Step"],
        "{printed:?}"
    );
    // `entity.heard` is gone: frame events are events now.
    let old = "import FrameEvent from \"game\";\nmodule W {\n    update {\n        is entity.heard(FrameEvent.Step)? then { }\n    }\n}\nend\n";
    assert!(Bridge::cas_with_clips(old, "old.cas", 1, &[], walker_clips()).is_err());
}

#[test]
fn the_clips_example_in_the_docs_is_cas_the_engine_reads() {
    let source = r#"import Input, Action, Animation, FrameEvent from "game";

module Walker {
    link entity.Frame: onFrame;           -- hears its own entity's frame events
    update {
        Vector2 move: Input.axis(Action.Move);
        is move == [0, 0]? then {
            entity.animation: Animation.Idle;
        } or {
            entity.animation: Animation.Walk;
        }
    }
    method onFrame(FrameEvent which) {
        is which == FrameEvent.Step? then {
            print("step");                 -- a foot landed
        }
    }
}
end
"#;
    let (mut world, hero) = walking("Idle");
    let mut bridge =
        Bridge::cas_with_clips(source, "walker.cas", 1, &action_names(), walker_clips()).unwrap();
    bridge.put_on(hero, "Walker");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
}

/// A world of one entity, Ground, at (2, 0) with a tile map of 16-pixel
/// cells: grass at cells (0, 0) and (1, 0).
fn garden() -> (World, EntityId) {
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::at([2.0, 0.0]));
    let mut map = crate::tiles::TileMap::new("tiles", [16, 16]);
    map.set((0, 0), Some("Grass"));
    map.set((1, 0), Some("Grass"));
    world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    (world, ground)
}

#[test]
fn game_code_reads_and_paints_a_tile_map_s_cells() {
    let (mut world, ground) = garden();
    world.spawn("Nothing", Transform::default());
    let source = "
        function tick()
            local g = engine.find('Ground')
            local n = engine.find('Nothing')
            seen = tostring(engine.tile(g, 0, 0)) .. ' ' .. tostring(engine.tile(g, 5, 5))
                .. ' ' .. tostring(engine.tile(n, 0, 0))
            engine.set_tile(g, 1.7, 0.2, 'Soil')
            engine.set_tile(g, 0, 0, nil)
            engine.set_tile(n, 0, 0, 'Soil')
            local x, y = engine.cell_at(g, 3.5, 0.5)
            local a, b = engine.cell_at(g, 1.9, -0.1)
            local none = engine.cell_at(n, 0, 0)
            cells = x .. ',' .. y .. ' ' .. a .. ',' .. b .. ' ' .. tostring(none)
        end
    ";
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    let changed = bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let seen: String = bridge.lua.globals().get("seen").unwrap();
    assert_eq!(seen, "Grass nil nil");
    let cells: String = bridge.lua.globals().get("cells").unwrap();
    assert_eq!(
        cells, "1,0 -1,-1 nil",
        "a world point's cell, from the map's place"
    );
    let map = world.get(ground).unwrap().tiles.as_deref().unwrap();
    assert_eq!(
        map.get((1, 0)),
        Some("Soil"),
        "a cell in fractions is the one they fall in"
    );
    assert_eq!(map.get((0, 0)), None, "nothing empties a cell");
    assert_eq!(changed, vec![ground], "only the painted map changed");
    // At 8 pixels a unit, each 16-pixel cell is two units wide.
    bridge.set_pixels_per_unit(8.0);
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    let cells: String = bridge.lua.globals().get("cells").unwrap();
    assert_eq!(cells, "0,0 -1,-1 nil");
    let error = run(
        "function tick() engine.set_tile(engine.find('Ground'), 0/0, 0, 'Soil') end",
        &mut world,
        1,
    )
    .unwrap_err();
    assert!(
        error
            .0
            .contains("set_tile was given something that isn't a number"),
        "{error}"
    );
}

/// The tiles example in docs/game-code.md.
const HOE: &str = r#"import Input, Action, Tile from "game";

module Hoe {
    update {
        is Input.isPressed(Action.Jump)? then {
            Vector2 cell: entity.cellAt([3.5, 0.5]);
            is entity.tileAt(cell) == Tile.Grass? then {
                entity.setTile(cell, Tile.Soil);  -- dug, ready for seeds
            } or {
                entity.setTile(cell, nothing);    -- anything else is cleared
            }
        }
    }
}
end
"#;

#[test]
fn a_cas_module_digs_its_tile_map_with_the_game_s_tiles() {
    let tiles = vec![
        "Grass".to_string(),
        "Soil".to_string(),
        "Two words".to_string(),
    ];
    let text = library(&action_names(), &ClipNames::default(), &tiles);
    assert!(
        text.contains("export state Tile = [Grass, Soil];"),
        "{text}"
    );
    let none = library(&[], &ClipNames::default(), &[]);
    assert!(none.contains("export state Tile = [NoTilesYet];"), "{none}");
    let (mut world, ground) = garden();
    let mut bridge =
        Bridge::cas_with_tiles(HOE, "hoe.cas", 1, &action_names(), BTreeMap::new(), &tiles)
            .unwrap();
    assert!(
        bridge
            .take_printed()
            .iter()
            .any(|l| l.contains("The tile `Two words` is left out")),
        "a tile Cas can't use is said so"
    );
    bridge.put_on(ground, "Hoe");
    let mut devices = Devices::default();
    let tile = |world: &World| {
        world
            .get(ground)
            .unwrap()
            .tiles
            .as_ref()
            .unwrap()
            .get((1, 0))
            .map(str::to_string)
    };
    let mut press = |world: &mut World, tick: u64| {
        devices.set("Space", true);
        bridge
            .tick(world, &devices.sample(&Actions::default()), tick)
            .unwrap();
        devices.set("Space", false);
        bridge
            .tick(world, &devices.sample(&Actions::default()), tick + 1)
            .unwrap();
    };
    press(&mut world, 1);
    assert_eq!(tile(&world).as_deref(), Some("Soil"), "grass dug");
    press(&mut world, 3);
    assert_eq!(tile(&world), None, "soil cleared");
    let misspelt = HOE.replace("Tile.Soil", "Tile.Sooil");
    let error = Bridge::cas_with_tiles(
        &misspelt,
        "hoe.cas",
        1,
        &action_names(),
        BTreeMap::new(),
        &tiles,
    )
    .unwrap_err();
    assert!(
        error.0.contains("`Tile` has no option called `Sooil`"),
        "{error}"
    );
}

#[test]
fn a_cell_asked_of_an_entity_with_no_tile_map_says_so() {
    let source = "import Input, Action from \"game\";\n\nmodule Asker {\n    update {\n        \
                  print(entity.tileAt([0, 0]));\n        entity.setTile([0, 0], nothing);\n        \
                  print(entity.cellAt([0, 0]));\n    }\n}\nend\n";
    let mut world = world_with(&["Slime"]);
    let slime = world.iter().next().unwrap().0;
    let mut bridge = Bridge::cas(source, "asker.cas", 1, &action_names()).unwrap();
    bridge.put_on(slime, "Asker");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let printed = bridge.take_printed().join("\n");
    assert!(printed.contains("nothing"), "{printed}");
    assert!(
        printed.contains("entity.cellAt( … ) is for an entity with a tile map"),
        "{printed}"
    );
}

/// A ledge: a tile map of four cells, solid, from 0 to 4 units across at
/// 16 pixels a unit, and a one-way platform above it.
fn ledge() -> World {
    use crate::colliders::{Collider, Shape};
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let mut map = crate::tiles::TileMap::new("tiles", [16, 16]);
    for x in 0..4 {
        map.set((x, -1), Some("Grass"));
    }
    let entity = world.get_mut(ground).unwrap();
    entity.tiles = Some(Box::new(map));
    entity.collider = Some(Collider::solid(Shape::Tiles));
    let shelf = world.spawn("Shelf", Transform::at([2.0, 3.0]));
    world.get_mut(shelf).unwrap().collider = Some(Collider {
        shape: Shape::Box {
            size: [2.0, 0.25],
            offset: [0.0, 0.0],
        },
        one_way: true,
        layers: crate::colliders::FIRST_LAYER,
        carries: false,
        turns: false,
        rounded: 0.0,
        never: Vec::new(),
        on: true,
        surface: None,
        walked_over: Vec::new(),
    });
    world
}

#[test]
fn a_line_is_one_way_on_it_and_nothing_under_it() {
    let mut world = ledge();
    let hill = world.spawn("Hill", Transform::at([10.0, 0.0]));
    world.get_mut(hill).unwrap().collider = Some(crate::colliders::Collider::solid(
        crate::colliders::Shape::Line {
            points: vec![[0.0, 0.0], [3.0, 1.0]],
        },
    ));
    let source = "
        function tick()
            seen = tostring(engine.collider_at(11.5, 0.5)) .. ' '
                .. tostring(engine.collider_at(11.5, 0.2)) .. ' '
                .. tostring(engine.collider_at(11.5, 0.8))
        end
    ";
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let seen: String = bridge.lua.globals().get("seen").unwrap();
    assert_eq!(seen, "OneWay nil nil");
}

#[test]
fn game_code_asks_what_blocks_at_a_point() {
    let mut world = ledge();
    let source = "
        function tick()
            seen = tostring(engine.collider_at(1.5, -0.75)) .. ' '
                .. tostring(engine.collider_at(2.5, 3.0)) .. ' '
                .. tostring(engine.collider_at(5.5, -0.5))
        end
    ";
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let seen: String = bridge.lua.globals().get("seen").unwrap();
    assert_eq!(seen, "Solid OneWay nil");
    // At 32 pixels a unit, the map's cells are half as big.
    bridge.set_pixels_per_unit(32.0);
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    let seen: String = bridge.lua.globals().get("seen").unwrap();
    assert_eq!(seen, "nil OneWay nil");
    let error = run(
        "function tick() engine.collider_at(0/0, 0) end",
        &mut world,
        1,
    )
    .unwrap_err();
    assert!(
        error
            .0
            .contains("collider_at was given something that isn't a number"),
        "{error}"
    );
}

/// The colliders example in docs/game-code.md.
const PATROL: &str = r#"import Collider, Colliders from "game";

module Patrol {
    float way: 1;                      -- 1 walking right, -1 left
    update {
        Vector2 ahead: entity.position + [way * 0.5, -0.25];
        is Colliders.at(ahead) == nothing? then {
            way: -way;                     -- no ground ahead: turn round
        }
        entity.position +: [way * 2, 0] * delta;
    }
}
end
"#;

#[test]
fn a_cas_module_turns_round_at_the_edge_of_the_ground() {
    let text = library(&action_names(), &ClipNames::default(), &[]);
    assert!(
        text.contains("export state Collider = [Solid, OneWay];"),
        "{text}"
    );
    let mut world = ledge();
    let walker = world.spawn("Walker", Transform::at([2.0, 0.0]));
    let mut bridge = Bridge::cas(PATROL, "patrol.cas", 1, &action_names()).unwrap();
    bridge.put_on(walker, "Patrol");
    let mut least = f32::MAX;
    let mut most = f32::MIN;
    for tick in 1..=600 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        let x = world.local(walker).unwrap().position[0];
        least = least.min(x);
        most = most.max(x);
    }
    assert!(
        least < 0.6 && least > 0.3 && most > 3.4 && most < 3.7,
        "walks to each edge and back, never off: {least} to {most}"
    );
    let misspelt = PATROL.replace("== nothing", "== Collider.Soild");
    let error = Bridge::cas(&misspelt, "patrol.cas", 1, &action_names()).unwrap_err();
    assert!(
        error.0.contains("`Collider` has no option called `Soild`"),
        "{error}"
    );
}

/// The moving example in docs/game-code.md.
const RUNNER: &str = r#"import Input, Action from "game";

lock float WALK: 5;                       -- units a second
lock float JUMP: 9;                       -- units a second, leaving the ground
lock float FALL: 30;                      -- units a second, each second

module Runner {
    float rising: 0;
    update {
        rising -: FALL * delta;
        is entity.isOnGround() && Input.isPressed(Action.Jump)? then {
            rising: JUMP;
        }
        Vector2 move: Input.axis(Action.Move);
        entity.move([move.x * WALK, rising] * delta);
        is entity.isOnGround() || entity.hitCeiling()? then {
            rising: 0;                     -- landed, or bumped its head
        }
    }
}
end
"#;

#[test]
fn a_cas_module_falls_lands_jumps_and_walks_off_the_ledge() {
    use crate::colliders::{Collider, NEW_BOX};
    let mut world = ledge();
    let runner = world.spawn("Runner", Transform::at([2.0, 2.0]));
    world.get_mut(runner).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let mut bridge = Bridge::cas(RUNNER, "runner.cas", 1, &action_names()).unwrap();
    bridge.put_on(runner, "Runner");
    let actions = Actions::default();
    let mut devices = Devices::default();
    let mut tick = 0;
    let mut run = |world: &mut World, devices: &mut Devices, ticks: u64| {
        let mut highest = f32::MIN;
        for _ in 0..ticks {
            tick += 1;
            let frame = devices.sample(&actions);
            bridge.tick(world, &frame, tick).unwrap();
            highest = highest.max(world.local(runner).unwrap().position[1]);
        }
        highest
    };
    let y = |world: &World| world.local(runner).unwrap().position[1];
    // It falls and lands on the ground, whose top is at 0.
    run(&mut world, &mut devices, 60);
    assert!(y(&world).abs() < 1.0e-3, "landed: {}", y(&world));
    // A jump goes up and comes back down onto the ground.
    devices.set("Space", true);
    let highest = run(&mut world, &mut devices, 1);
    devices.set("Space", false);
    let highest = highest.max(run(&mut world, &mut devices, 60));
    assert!(highest > 1.0, "jumped: {highest}");
    assert!(y(&world).abs() < 1.0e-3, "landed again: {}", y(&world));
    // Walking right, it goes off the ground's edge at 4 and falls.
    devices.set("D", true);
    run(&mut world, &mut devices, 60);
    assert!(y(&world) < -1.0, "fell off: {}", y(&world));
}

#[test]
fn moving_nonsense_is_refused_and_a_removed_entity_touches_nothing() {
    let mut world = ledge();
    let error = run(
        "function tick() engine.move_by(1, 0/0, 0) end",
        &mut world,
        1,
    )
    .unwrap_err();
    assert!(
        error
            .0
            .contains("move_by was given something that isn't a number"),
        "{error}"
    );
    run(
        "function tick() assert(engine.move_by(12345678, 1, 0) == nil) end",
        &mut world,
        1,
    )
    .unwrap();
}

#[test]
fn a_cas_module_reads_and_sets_its_collider_s_layers() {
    use crate::colliders::{Collider, NEW_BOX};
    let source = "module Layered {\n    update {\n        \
                  print(entity.layers.has(value: 1), entity.layers.has(value: 2));\n        \
                  entity.layers: [2, 16];\n        \
                  print(entity.layers.has(value: 1), entity.layers.has(value: 2), entity.layers[1]);\n    \
                  }\n}\nend\n";
    let mut world = world_with(&["Slime"]);
    let slime = world.iter().next().unwrap().0;
    world.get_mut(slime).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let mut bridge = Bridge::cas(source, "layered.cas", 1, &action_names()).unwrap();
    bridge.put_on(slime, "Layered");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let printed = bridge.take_printed().join("\n");
    assert!(printed.contains("true false\nfalse true 16"), "{printed}");
    let layers = world.get(slime).unwrap().collider.clone().unwrap().layers;
    assert_eq!(layers, 0b1000_0000_0000_0010);
    // Asking without saying key or value is Cas's own mistake, found first.
    let unnamed = source.replace("has(value: 1)", "has(1)");
    let error = Bridge::cas(&unnamed, "layered.cas", 1, &action_names()).unwrap_err();
    assert!(error.0.contains("has(value: 1)"), "{error}");
}

#[test]
fn layers_out_of_range_or_without_a_collider_say_how_to_fix_it() {
    use crate::colliders::{Collider, NEW_BOX};
    let asking = |line: &str, collider: bool| {
        let source = format!("module Layered {{\n    update {{\n        {line}\n    }}\n}}\nend\n");
        let mut world = world_with(&["Slime"]);
        let slime = world.iter().next().unwrap().0;
        if collider {
            world.get_mut(slime).unwrap().collider = Some(Collider::solid(NEW_BOX));
        }
        let mut bridge = Bridge::cas(&source, "layered.cas", 1, &action_names()).unwrap();
        bridge.put_on(slime, "Layered");
        let ran = bridge.tick(&mut world, &Frame::default(), 1);
        let printed = bridge.take_printed().join("\n");
        format!("{printed} {ran:?}")
    };
    for line in ["entity.layers: [1];", "print(entity.layers);"] {
        let said = asking(line, false);
        assert!(
            said.contains("Slime has none: give it one in Properties, with + Component › Collider"),
            "{said}"
        );
    }
    let said = asking("entity.layers: [0, 17];", true);
    assert!(
        said.contains("entity.layers takes layer numbers from 1 to 16, and was given 0"),
        "{said}"
    );
}

#[test]
fn game_code_traces_lines_and_gets_hits() {
    use crate::colliders::{Collider, NEW_BOX};
    let source = r#"import Colliders, Hit, TraceOneWay from "game";

module Looker {
    update {
        Hit down: entity.lineTrace(entity.position, entity.position + [0, -10]);
        print(down.point, down.normal, down.distance, down.entity == entity);
        Hit clear: Colliders.lineTrace([0.5, 7], [0.5, 8]);
        print(clear == nothing);
        Hit far: Colliders.lineTrace([2.5, 5], [2.5, 4.5], [1], TraceOneWay.Never, true);
        print(far.point, far.distance);
    }
}
end
"#;
    let mut world = ledge();
    let looker = world.spawn("Looker", Transform::at([2.5, 5.0]));
    world.get_mut(looker).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let mut bridge = Bridge::cas(source, "looker.cas", 1, &action_names()).unwrap();
    bridge.put_on(looker, "Looker");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let printed = bridge.take_printed().join("\n");
    // Down from its feet (its own box ignored) onto the shelf's top; nothing
    // above; and, passing through one-way platforms, on and on to the
    // ground.
    assert!(
        printed.contains("[2.5, 3.125] [0.0, 1.0] 1.875 false\ntrue\n[2.5, 0.0] 5.0"),
        "{printed}"
    );
}

#[test]
fn line_traces_are_noted_for_the_editor_only_while_asked() {
    use crate::colliders::{Collider, NEW_BOX};
    let source = r#"import Colliders, Hit from "game";

module Looker {
    update {
        Hit down: entity.lineTrace(entity.position, entity.position + [0, -10]);
        Hit clear: Colliders.lineTrace([0.5, 7], [0.5, 8]);
    }
}
end
"#;
    let mut world = ledge();
    let looker = world.spawn("Looker", Transform::at([2.5, 5.0]));
    world.get_mut(looker).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let mut bridge = Bridge::cas(source, "looker.cas", 1, &action_names()).unwrap();
    bridge.put_on(looker, "Looker");
    // Not asked: nothing kept.
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert!(bridge.take_traces().is_empty());
    bridge.note_traces(true);
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    let traces = bridge.take_traces();
    assert_eq!(traces.len(), 2);
    assert_eq!(traces[0].from, [2.5, 5.0]);
    assert_eq!(traces[0].hit, Some(([2.5, 3.125], [0.0, 1.0])));
    assert_eq!(traces[1].hit, None);
    assert_eq!(traces[1].to, [0.5, 8.0]);
    // Taken once; then off again.
    assert!(bridge.take_traces().is_empty());
    bridge.note_traces(false);
    bridge.tick(&mut world, &Frame::default(), 3).unwrap();
    assert!(bridge.take_traces().is_empty());
}

#[test]
fn game_code_shakes_the_camera_and_without_one_says_how_to_make_it() {
    let source = r#"import Camera from "game";

module Shaker {
    update {
        is entity.position.x == 0? then {
            Camera.shake(0.5, 1);
        }
    }
}
end
"#;
    let mut world = world_with(&["Slime"]);
    let slime = world.iter().next().unwrap().0;
    let mut bridge = Bridge::cas(source, "shaker.cas", 1, &action_names()).unwrap();
    bridge.put_on(slime, "Shaker");
    // The problem is shown, as game code's problems are, and the game
    // carries on.
    let ran = bridge.tick(&mut world, &Frame::default(), 1);
    let said = format!("{} {ran:?}", bridge.take_printed().join("\n"));
    assert!(said.contains("Create › Camera"), "{said}");
    let cam = world.spawn("Camera", Transform::default());
    world.get_mut(cam).unwrap().camera = Some(Box::new(crate::cameras::Camera::default()));
    let mut bridge = Bridge::cas(source, "shaker.cas", 1, &action_names()).unwrap();
    bridge.put_on(slime, "Shaker");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let seen = world.looking_at(2).unwrap();
    assert!(seen != [0.0, 0.0], "shaking: {seen:?}");
    assert_eq!(world.world_transform(cam).unwrap().position, [0.0, 0.0]);
}

#[test]
fn a_problem_game_code_carries_on_past_names_its_file_and_line() {
    // Cas's host tools run the program; the Console still reads as before.
    let source = "module C {\n    update {\n        Array(int) a: [];\n        print(a[3]);\n    }\n}\nC c: new C;\nprint(\"after\");\nend\n";
    let printed = run_cas(source, 1, 1).unwrap().join("\n");
    assert!(printed.starts_with("after\ntest.cas:4: "), "{printed}");
    assert!(printed.contains("`a` has no key `3`"), "{printed}");
}

#[test]
fn new_code_goes_in_while_the_game_runs_keeping_its_values() {
    let before = "module Counter {\n    int n: 0;\n    update {\n        n +: 1;\n        print(\"tick {n}\");\n    }\n}\nend\n";
    let mut world = world_with(&["Hero"]);
    let hero = world.iter().next().unwrap().0;
    let mut bridge = Bridge::cas(before, "counter.cas", 1, &[]).unwrap();
    bridge.put_on(hero, "Counter");
    for tick in 1..=3 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(bridge.take_printed(), vec!["tick 1", "tick 2", "tick 3"]);
    // Counting by tens now, with a new field: n is kept, the new field starts.
    let after = before
        .replace("    int n: 0;\n", "    int n: 0;\n    int step: 10;\n")
        .replace("n +: 1;", "n +: step;");
    let Reloaded::In { summary, lines } = bridge.reload(&after, "counter.cas", &[]).unwrap() else {
        panic!("the new code has no mistakes");
    };
    assert!(!summary.is_empty());
    assert!(lines.iter().any(|l| l.contains("step")), "{lines:?}");
    bridge.tick(&mut world, &Frame::default(), 4).unwrap();
    assert_eq!(bridge.take_printed(), vec!["tick 13"]);
    // New code with a mistake changes nothing.
    let broken = after.replace("n +: step;", "n +: nope;");
    let Reloaded::Mistakes { mistakes, .. } = bridge.reload(&broken, "counter.cas", &[]).unwrap()
    else {
        panic!("the new code has a mistake");
    };
    assert!(
        mistakes[0].starts_with("counter.cas, line 5: "),
        "{mistakes:?}"
    );
    bridge.tick(&mut world, &Frame::default(), 5).unwrap();
    assert_eq!(bridge.take_printed(), vec!["tick 23"]);
}

#[test]
fn values_the_engine_gives_back_are_cas_s_own_through_its_stable_helpers() {
    // A clip whose name Cas can't use is left out of `Clip`, so reading it
    // gives nothing rather than stopping; the others are the very options
    // Cas code names, and a position is a `Vector2` to work with.
    let source = r#"
import Animation from "game";

module Walker {
    update {
        is entity.animation == nothing? then {
            print("none");
            entity.animation: Animation.Walk;
        } or {
            print(entity.animation == Animation.Walk, entity.position + [1, 2]);
        }
    }
}
end
"#;
    let (mut world, hero) = walking("Two words");
    let mut bridge = Bridge::cas_with_clips(source, "test.cas", 1, &[], walker_clips()).unwrap();
    bridge.put_on(hero, "Walker");
    for tick in 1..=2 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let printed = bridge.take_printed();
    assert_eq!(
        &printed[printed.len() - 2..],
        ["none", "true [1.0, 2.0]"],
        "{printed:?}"
    );
}

#[test]
fn a_whole_number_chosen_for_a_number_field_is_given_as_a_number() {
    let source = r#"
module Walker {
    float speed: 5;
    init {
        print(speed / 4);
    }
}
end
"#;
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::default());
    let mut bridge = Bridge::cas(source, "test.cas", 1, &[]).unwrap();
    bridge.put_on_with(
        hero,
        "Walker",
        vec![(
            "speed".to_string(),
            crate::code::Type::Float,
            crate::code::Saved::Int(6),
        )],
    );
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed(), vec!["1.5"]);
}

#[test]
fn a_problem_in_a_linked_method_is_said_and_the_game_goes_on() {
    let source = r#"
import FrameEvent from "game";

module Listener {
    Array(int) none: [];
    int ticks: 0;
    link entity.Frame: onFrame;
    method onFrame(FrameEvent which) {
        print(none[3]);
    }
    update {
        ticks +: 1;
        is ticks == 6? then {
            print("still going");
        }
    }
}
end
"#;
    let (mut world, hero) = walking("Walk");
    let mut bridge = Bridge::cas_with_clips(source, "test.cas", 1, &[], walker_clips()).unwrap();
    bridge.put_on(hero, "Listener");
    for tick in 1..=6 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let printed = bridge.take_printed();
    assert!(
        printed.iter().any(|l| l.starts_with("test.cas:9:")),
        "{printed:?}"
    );
    assert_eq!(printed.last().map(String::as_str), Some("still going"));
}

#[test]
fn a_move_sends_landed_and_hit_wall_once_each_time_they_start() {
    use crate::colliders::{Collider, NEW_BOX, Shape};
    let source = r#"
module Faller {
    int ticks: 0;
    link entity.Landed: landed;
    link entity.HitWall: bumped;
    method landed() {
        print("landed {ticks}");
    }
    method bumped() {
        print("hit a wall {ticks}");
    }
    update {
        ticks +: 1;
        entity.move([-2, -5] * delta);
    }
}

module Stander {
    link entity.Landed: landed;
    method landed() {
        print("the stander landed");
    }
    update {
        entity.move([0, -1] * delta);
    }
}
end
"#;
    let mut world = ledge();
    let wall = world.spawn("Wall", Transform::at([-1.0, 0.0]));
    world.get_mut(wall).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [1.0, 3.0],
        offset: [0.0, 0.0],
    }));
    let faller = world.spawn("Faller", Transform::at([1.0, 2.0]));
    world.get_mut(faller).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let stander = world.spawn("Stander", Transform::at([3.0, 0.0]));
    world.get_mut(stander).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let mut bridge = Bridge::cas(source, "test.cas", 1, &[]).unwrap();
    bridge.put_on(faller, "Faller");
    bridge.put_on(stander, "Stander");
    for tick in 1..=90 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let printed = bridge.take_printed();
    let landed: Vec<&String> = printed.iter().filter(|l| l.starts_with("landed")).collect();
    let walls: Vec<&String> = printed
        .iter()
        .filter(|l| l.starts_with("hit a wall"))
        .collect();
    // It lands once (falling 2 units at 5 a second: about tick 24), and
    // meets the wall once (walking 1 unit at 2 a second: tick 30), though it
    // stays on the ground and pushes into the wall after.
    assert_eq!(landed, ["landed 24"], "{printed:?}");
    assert_eq!(walls, ["hit a wall 30"], "{printed:?}");
    // Standing on the ground from its first move isn't landing.
    assert!(
        !printed.iter().any(|l| l.contains("stander")),
        "{printed:?}"
    );
}

#[test]
fn a_clip_played_once_sends_clip_ended_as_it_comes_to_its_end() {
    let source = r#"
import Animation from "game";

module Swinger {
    int ticks: 0;
    link entity.AnimationEnded: ended;
    method ended(Animation animation) {
        print("{animation} ended before update {ticks + 1}");
        is ticks < 20? then {
            entity.animation: Animation.Walk;        -- a clip that loops never ends
        }
    }
    update {
        ticks +: 1;
        is ticks == 36? then {
            entity.animation: Animation.Swing;       -- played again from its start
        }
    }
}
end
"#;
    let mut clips = walker_clips();
    let file = clips.get_mut("walker").unwrap();
    let mut swing = crate::clips::Clip::new("Swing", vec!["s1".to_string(), "s2".to_string()]);
    swing.fps = 10.0;
    swing.looping = false;
    file.clips.push(swing);
    let (mut world, hero) = walking("Swing");
    let mut bridge = Bridge::cas_with_clips(source, "test.cas", 1, &[], clips).unwrap();
    bridge.put_on(hero, "Swinger");
    for tick in 1..=60 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let printed = bridge.take_printed();
    let ended: Vec<&String> = printed.iter().filter(|l| l.contains("ended")).collect();
    // Two frames at ten a second end 0.2 s after it starts: tick 12, and
    // again 12 ticks after it's set on tick 36.
    assert_eq!(
        ended,
        [
            "Swing ended before update 12",
            "Swing ended before update 48"
        ],
        "{printed:?}"
    );
}

#[test]
fn game_code_sends_its_own_events_between_entities_and_files() {
    // A game-wide event, from another file: anyone sends it, and every
    // module linked to it hears it, whichever entity it's on.
    let score = r#"
export event Scored(int points);

export single module Score {
    int total: 0;
    method add(int points) {
        total +: points;
        print("total {total}");
    }
}
link Scored: Score.add;
end
"#;
    let source = r#"
import Scored from "score";

module Coin {
    int worth: 5;
    bool taken: false;
    update {
        is not taken? then {
            taken: true;
            send Scored(worth);
        }
    }
}

module Crowd {
    link Scored: cheer;
    method cheer(int points) {
        print("cheer for {points}");
    }
}
end
"#;
    let mut world = World::default();
    let coins = [
        world.spawn("Coin", Transform::default()),
        world.spawn("Coin", Transform::at([2.0, 0.0])),
    ];
    let crowd = world.spawn("Crowd", Transform::default());
    let others = [("score".to_string(), score.to_string())];
    let mut bridge = Bridge::cas_with_tables(
        source,
        "coins.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &Names::default(),
        &[],
        &others,
    )
    .unwrap();
    for coin in coins {
        bridge.put_on(coin, "Coin");
    }
    bridge.put_on(crowd, "Crowd");
    for tick in 1..=3 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(
        bridge.take_printed(),
        ["total 5", "cheer for 5", "total 10", "cheer for 5"]
    );
}

#[test]
fn a_module_links_another_entity_s_events_through_a_line_trace() {
    use crate::colliders::{Collider, NEW_BOX};
    let source = r#"
import Colliders, Entity, Hit from "game";

module Faller {
    update {
        entity.move([0, -5] * delta);
    }
}

module Watcher {
    Entity watched: nothing;
    update {
        is watched == nothing? then {
            Hit hit: Colliders.lineTrace([0.5, 5], [0.5, 1]);
            watched: hit.entity;
            link watched.Landed: sawLanding;
        }
    }
    method sawLanding() {
        print("it landed");
        unlink watched.Landed: sawLanding;
    }
}
end
"#;
    let mut world = ledge();
    let faller = world.spawn("Faller", Transform::at([0.5, 2.0]));
    world.get_mut(faller).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let watcher = world.spawn("Watcher", Transform::at([5.0, 5.0]));
    let mut bridge = Bridge::cas(source, "test.cas", 1, &[]).unwrap();
    bridge.put_on(faller, "Faller");
    bridge.put_on(watcher, "Watcher");
    for tick in 1..=90 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(bridge.take_printed(), ["it landed"]);
}

#[test]
fn the_events_example_in_the_docs_is_cas_the_engine_reads() {
    let source = r#"
event Scored(int points);                 -- game-wide

module Coin {
    int worth: 5;
    method take() {
        send Scored(worth);
    }
}

module Crowd {
    link Scored: cheer;                   -- every Crowd, on any entity
    method cheer(int points) {
        print("cheer for {points}");
    }
}
end
"#;
    let mut world = World::default();
    let crowd = world.spawn("Crowd", Transform::default());
    let mut bridge = Bridge::cas(source, "coins.cas", 1, &[]).unwrap();
    bridge.put_on(crowd, "Crowd");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    // Line ends as written on any computer (Windows checks out `\r\n`).
    let docs = include_str!("../../../docs/game-code.md").replace("\r\n", "\n");
    assert!(
        docs.contains(source.trim_start()),
        "the docs show this example"
    );
}

/// A world for zones: a zone 2 units wide at 5 across (4 to 6), on layer 1,
/// with something already inside it at 2 up, a walker coming from the left
/// at 1 up, a box on layer 2 standing in it at 3 up, and the zone's own
/// child, a box, standing in it at 4 up.
fn zoned() -> (World, EntityId, EntityId) {
    use crate::colliders::{Collider, NEW_BOX};
    let mut world = World::default();
    let zone = world.spawn("Zone", Transform::at([5.0, 0.0]));
    world.get_mut(zone).unwrap().zone = Some(crate::zones::Zone {
        shape: crate::zones::ZoneShape::Box {
            size: [2.0, 6.0],
            offset: [0.0, 3.0],
        },
        layers: 1,
        zones: false,
        area: None,
    });
    let boxed = |world: &mut World, name: &str, at: [f32; 2], layers: u16| {
        let id = world.spawn(name, Transform::at(at));
        let mut collider = Collider::solid(NEW_BOX);
        collider.layers = layers;
        world.get_mut(id).unwrap().collider = Some(collider);
        id
    };
    boxed(&mut world, "Sitter", [5.0, 2.0], 1);
    let walker = boxed(&mut world, "Walker", [0.0, 1.0], 1);
    boxed(&mut world, "Other layer", [5.0, 3.0], 2);
    let child = world.spawn_child(zone, "Child", Transform::at([0.0, 4.0]));
    world.get_mut(child).unwrap().collider = Some(Collider::solid(NEW_BOX));
    (world, zone, walker)
}

#[test]
fn a_zone_hears_what_comes_in_and_goes_out_and_the_walker_hears_the_zone() {
    let source = r#"
import Entity from "game";

module Watch {
    int ticks: 0;
    link entity.Entered: came;
    link entity.Exited: went;
    method came(Entity who) {
        print("entered {ticks} {who.position.y}");
    }
    method went(Entity who) {
        print("exited {ticks} {who.position.y} now {entity.inside().count()}");
    }
    update {
        ticks +: 1;
    }
}

module Walk {
    link entity.EnteredZone: inZone;
    link entity.LeftZone: outOfZone;
    method inZone(Entity zone) {
        print("walker in {zone.position.x}");
    }
    method outOfZone(Entity zone) {
        print("walker out {zone.position.x}");
    }
    update {
        entity.position +: [6, 0] * delta;
    }
}
end
"#;
    let (mut world, zone, walker) = zoned();
    let mut bridge = Bridge::cas(source, "test.cas", 1, &[]).unwrap();
    bridge.put_on(zone, "Watch");
    bridge.put_on(walker, "Walk");
    for tick in 1..=120 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let printed = bridge.take_printed();
    let line =
        |start: &str| -> Vec<&String> { printed.iter().filter(|l| l.starts_with(start)).collect() };
    // The sitter was inside from the start: entered on the first tick,
    // before any `update`. Then the walker, 0.1 a tick, touches the zone
    // (4 to 6) after 35 updates (its right edge, its place + 0.5, at 4),
    // which isn't coming in; it's in after 36, heard at the start of the
    // next tick, and out after 65, when it only touches it again, the
    // sitter still inside. Never the box
    // on layer 2, nor the zone's own child.
    assert_eq!(
        line("entered"),
        ["entered 0 2.0", "entered 36 1.0"],
        "{printed:?}"
    );
    assert_eq!(line("exited"), ["exited 65 1.0 now 1"], "{printed:?}");
    assert_eq!(
        line("walker"),
        ["walker in 5.0", "walker out 5.0"],
        "{printed:?}"
    );
    // The zone's event comes first, then the walker's.
    let at = |l: &str| printed.iter().position(|p| p == l).unwrap();
    assert!(at("entered 36 1.0") < at("walker in 5.0"));
}

#[test]
fn inside_is_for_an_entity_with_a_zone() {
    let source = r#"
module Ask {
    update {
        print("{entity.inside().count()}");
    }
}
end
"#;
    let (mut world, zone, walker) = zoned();
    let mut bridge = Bridge::cas(source, "test.cas", 1, &[]).unwrap();
    bridge.put_on(zone, "Ask");
    bridge.put_on(walker, "Ask");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let printed = bridge.take_printed();
    // The zone has the sitter inside; the walker has no zone, a plain
    // problem saying how to give it one, and the game goes on.
    assert!(printed.iter().any(|l| l == "1"), "{printed:?}");
    assert!(
        printed.iter().any(
            |l| l.contains("entity.inside() is for an entity with a zone, and Walker has none")
        ),
        "{printed:?}"
    );
}

#[test]
fn the_zones_example_in_the_docs_runs() {
    let source = r#"
import Entity from "game";

module Door {
    link entity.Entered: opened;          -- on the zone's entity
    link entity.Exited: closed;
    method opened(Entity who) {
        print("someone's at the door");
    }
    method closed(Entity who) {
        is entity.inside().count() == 0? then {
            print("the door shuts");      -- everyone has gone
        }
    }
}

module Player {
    link entity.EnteredZone: entered;     -- on whatever walks in
    method entered(Entity zone) {
        print("in a zone at {zone.position}");
    }
}
end
"#;
    let (mut world, zone, walker) = zoned();
    let mut bridge = Bridge::cas(source, "door.cas", 1, &[]).unwrap();
    bridge.put_on(zone, "Door");
    bridge.put_on(walker, "Player");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    // The sitter is there from the start; then the walker is moved in, and
    // out again with the sitter gone too.
    world.parts_mut(walker).unwrap().1.position = [5.0, 1.0];
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    world.parts_mut(walker).unwrap().1.position = [20.0, 1.0];
    let sitter = world
        .iter()
        .find(|(_, e)| e.name == "Sitter")
        .map(|(id, _)| id)
        .unwrap();
    world.parts_mut(sitter).unwrap().1.position = [-20.0, 1.0];
    bridge.tick(&mut world, &Frame::default(), 3).unwrap();
    let printed = bridge.take_printed();
    assert_eq!(
        printed,
        [
            "someone's at the door",
            "someone's at the door",
            "in a zone at [5.0, 0.0]",
            // Both went out in the same tick: the zone was empty as it began.
            "the door shuts",
            "the door shuts",
        ],
        "{printed:?}"
    );
    let docs = include_str!("../../../docs/game-code.md").replace("\r\n", "\n");
    assert!(
        docs.contains(source.trim_start()),
        "the docs show this example"
    );
}

#[test]
fn a_game_file_named_like_the_library_is_a_plain_mistake() {
    let source = "module Coin { int worth: 5; }\nend\n";
    let Err(error) = Bridge::cas(source, "game.cas", 1, &[]) else {
        panic!("a file named like the library can't run");
    };
    assert!(
        error
            .0
            .contains("`game.cas` has the same name as the library it's run with, `game`"),
        "{}",
        error.0
    );
}

#[test]
fn a_link_made_in_the_editor_is_heard_as_one_written_in_code() {
    let source = r#"
import Entity from "game";

module Door {
    event Opened(int times);
    int times: 0;
    method open(Entity who) {
        times +: 1;
        print("door opens for {who.position.y}");
        send Opened(times);
    }
}

module Alarm {
    method ring(int times) {
        print("alarm rings {times}");
    }
}

module Walk {
    update {
        entity.position +: [6, 0] * delta;
    }
}
end
"#;
    let (mut world, zone, walker) = zoned();
    let door = world.spawn("Door", Transform::at([20.0, 0.0]));
    let mut bridge = Bridge::cas(source, "test.cas", 1, &[]).unwrap();
    bridge.put_on(door, "Door");
    bridge.put_on(door, "Alarm");
    bridge.put_on(walker, "Walk");
    // The zone's own event to the door's method; the door's component's
    // event to another component on the same entity.
    let link = |from: &str, event: &str, to, module: &str, method: &str| Link {
        from: from.to_string(),
        event: event.to_string(),
        to,
        module: module.to_string(),
        method: method.to_string(),
    };
    bridge.link_from(zone, link(ENTITY, "Entered", door, "Door", "open"));
    bridge.link_from(door, link("Door", "Opened", door, "Alarm", "ring"));
    for tick in 1..=40 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let printed = bridge.take_printed();
    assert_eq!(
        printed
            .iter()
            .filter(|l| l.starts_with("door") || l.starts_with("alarm"))
            .collect::<Vec<_>>(),
        [
            "door opens for 2.0",
            "alarm rings 1",
            "door opens for 1.0",
            "alarm rings 2"
        ],
        "{printed:?}"
    );
}

#[test]
fn a_link_that_cant_be_made_is_said_and_the_game_goes_on() {
    let source = r#"
import Entity from "game";

module Door {
    method open() {
        print("never");
    }
    update {
        print("door still here");
    }
}
end
"#;
    let (mut world, zone, walker) = zoned();
    let mut bridge = Bridge::cas(source, "test.cas", 1, &[]).unwrap();
    bridge.put_on(walker, "Door");
    let link = |event: &str, to, module: &str, method: &str| Link {
        from: ENTITY.to_string(),
        event: event.to_string(),
        to,
        module: module.to_string(),
        method: method.to_string(),
    };
    // A method that doesn't take what the event carries; one that isn't
    // there; a component the entity hasn't; an event the entity hasn't.
    bridge.link_from(zone, link("Entered", walker, "Door", "open"));
    bridge.link_from(zone, link("Entered", walker, "Door", "shut"));
    bridge.link_from(zone, link("Entered", zone, "Door", "open"));
    bridge.link_from(zone, link("Pressed", walker, "Door", "open"));
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let printed = bridge.take_printed();
    let said: Vec<&String> = printed
        .iter()
        .filter(|l| l.starts_with("The link"))
        .collect();
    assert_eq!(said.len(), 4, "{printed:?}");
    assert!(
        said[0].starts_with("The link Entered → Door.open wasn't made: "),
        "{said:?}"
    );
    assert!(
        said[0].contains("`Entered` carries an `Entity`"),
        "{said:?}"
    );
    assert!(said[1].contains("shut"), "{said:?}");
    assert!(
        said[2].ends_with("the entity it goes to has no Door component, or isn't in the level"),
        "{said:?}"
    );
    assert!(said[3].contains("Pressed"), "{said:?}");
    assert!(
        printed.iter().any(|l| l == "door still here"),
        "{printed:?}"
    );
}

/// Runs Cas `source` at `per_second` ticks a second for `ticks` ticks,
/// giving what it printed.
fn run_cas_at(source: &str, per_second: u32, ticks: u64) -> Vec<String> {
    let mut bridge = Bridge::cas(source, "test.cas", 1, &[]).unwrap();
    bridge.set_ticks_per_second(per_second);
    let mut world = World::default();
    for tick in 1..=ticks {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    bridge.take_printed()
}

#[test]
fn states_change_on_the_game_s_ticks_with_exit_then_enter() {
    let source = r#"
state Phase = [Calm, Fighting];

single module Guard {
    state: Phase.Calm;
    int ticks: 0;
    update {
        ticks +: 1;
    }
    update Calm {
        ticks +: 1;
        is stateTime >= 0.5? then {
            state: Phase.Fighting;
        }
    }
    exit Calm {
        print("exit Calm at {ticks}");
    }
    enter Fighting {
        print("enter Fighting at {ticks}");
    }
    update Fighting {
        ticks +: 1;
        is stateTime >= 0.25? then {
            print("a quarter of a second in at {ticks}");
            state: Phase.Calm;
        }
    }
}
end
"#;
    // At 30 ticks a second, half a second is 15 ticks. `stateTime` in a
    // tick's `update` is the time before that tick (0 in the first), so
    // it reaches 0.5 in the 16th.
    let printed = run_cas_at(source, 30, 40);
    assert_eq!(printed[0], "exit Calm at 16", "{printed:?}");
    assert_eq!(printed[1], "enter Fighting at 16", "{printed:?}");
    assert_eq!(printed[2], "a quarter of a second in at 24", "{printed:?}");
    // The same game at 60 ticks a second waits twice as many ticks.
    let printed = run_cas_at(source, 60, 40);
    assert_eq!(printed[0], "exit Calm at 31", "{printed:?}");
}

#[test]
fn every_and_after_count_the_game_s_ticks_whatever_ticks_a_second_are() {
    let source = r#"
every 0.25 {
    print("every");
}
after 1 {
    print("after");
}
end
"#;
    for per_second in [20, 60, 120] {
        let a_second = u64::from(per_second);
        let printed = run_cas_at(source, per_second, a_second);
        let everies = printed.iter().filter(|p| *p == "every").count();
        assert_eq!(everies, 4, "{per_second} a second: {printed:?}");
        assert_eq!(
            printed.last().map(String::as_str),
            Some("after"),
            "{per_second}"
        );
        assert!(!run_cas_at(source, per_second, a_second - 1).contains(&"after".to_string()));
    }
}

#[test]
fn a_paused_game_s_timers_and_state_time_wait_with_it() {
    // Paused, the editor gives the game no ticks: nothing counts on.
    let source = r#"
after 0.5 {
    print("half a second");
}
end
"#;
    let mut bridge = Bridge::cas(source, "test.cas", 1, &[]).unwrap();
    let mut world = World::default();
    for tick in 1..=20 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    // A long pause in the window's time: still ten ticks to go.
    for tick in 21..=29 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert!(bridge.take_printed().is_empty());
    bridge.tick(&mut world, &Frame::default(), 30).unwrap();
    assert_eq!(bridge.take_printed(), ["half a second"]);
}

#[test]
fn new_code_keeps_a_module_s_state_and_its_timers_running() {
    let before = r#"
state Phase = [Calm, Fighting];

module Guard {
    state: Phase.Calm;
    init {
        after 1 {
            print("a second on");
        }
    }
    update Calm {
        is stateTime >= 0.25? then {
            state: Phase.Fighting;
        }
    }
    enter Fighting {
        print("fighting");
    }
}
end
"#;
    let mut world = world_with(&["Guard"]);
    let guard = world.iter().next().unwrap().0;
    let mut bridge = Bridge::cas(before, "guard.cas", 1, &[]).unwrap();
    bridge.put_on(guard, "Guard");
    for tick in 1..=30 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(bridge.take_printed(), ["fighting"]);
    let after = before.replace("print(\"fighting\");", "print(\"fighting!\");");
    assert!(matches!(
        bridge.reload(&after, "guard.cas", &[]).unwrap(),
        Reloaded::In { .. }
    ));
    for tick in 31..=60 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    // Still Fighting (no enter again), and the timer started before kept going.
    assert_eq!(bridge.take_printed(), ["a second on"]);
}

#[test]
fn game_code_asks_for_entities_by_tag_and_near_a_place() {
    let source = r#"
import Entity, Tag, World from "game";

module Seeker {
    update {
        Entity close: World.nearest(entity.position, Tag.Enemy);
        print("nearest at {close.position.x}");
        Array(Entity) near: World.within(entity.position, 5, Tag.Enemy);
        print("within {near.count()}");
        print("tagged {World.tagged(Tag.Enemy).count()}");
        print("seeker is an enemy: {entity.hasTag(Tag.Enemy)}");
        Entity far: World.nearest(entity.position, Tag.Flying);
        is far == nothing? then {
            print("nothing flies");
        }
        close.removeTag(Tag.Enemy);
        entity.addTag(Tag.Flying);
    }
}
end
"#;
    let mut world = World::default();
    let seeker = world.spawn("Seeker", Transform::at([0.0, 0.0]));
    for (name, x) in [("Far", 10.0), ("Near", 3.0), ("Close", -2.0)] {
        let id = world.spawn(name, Transform::at([x, 0.0]));
        world.get_mut(id).unwrap().tags.push("Enemy".into());
    }
    let tags = ["Enemy".to_string(), "Flying".to_string()];
    let mut bridge = Bridge::cas_with_tables(
        source,
        "seeker.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &Names {
            in_3d: false,
            stops: false,
            features: Vec::new(),
            features_on: Vec::new(),
            palettes: Vec::new(),
            materials: Vec::new(),
            looks: Vec::new(),
            cell_values: Vec::new(),
            tags: tags.to_vec(),
            layers: Vec::new(),
            draw_layers: Vec::new(),
            things: Vec::new(),
            levels: Vec::new(),
            screens: Vec::new(),
            screen_events: Vec::new(),
            kept_events: Vec::new(),
            text_keys: Vec::new(),
            languages: Vec::new(),
            bones: Vec::new(),
            bone_clips: Vec::new(),
            models: Default::default(),
            asks: Vec::new(),
            pieces: Vec::new(),
            clips_files: Vec::new(),
            sounds: Vec::new(),
            effects: Vec::new(),
            moments: Vec::new(),
            look_files: Vec::new(),
            saves: None,
            window: Default::default(),
            conversations: Vec::new(),
            speakers: Vec::new(),
        },
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(seeker, "Seeker");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(
        bridge.take_printed(),
        [
            "nearest at -2.0",
            "within 2",
            "tagged 3",
            "seeker is an enemy: false",
            "nothing flies"
        ]
    );
    let close = world.iter().find(|(_, e)| e.name == "Close").unwrap().0;
    assert!(world.get(close).unwrap().tags.is_empty());
    assert_eq!(world.get(seeker).unwrap().tags, ["Flying"]);
    // A tag misspelt is a mistake before the game runs.
    let misspelt = source.replace(
        "Tag.Enemy);\n        print(\"nearest",
        "Tag.Enemmy);\n        print(\"nearest",
    );
    assert!(
        Bridge::cas_with_tables(
            &misspelt,
            "seeker.cas",
            1,
            &[],
            BTreeMap::new(),
            &[],
            &Names {
                in_3d: false,
                stops: false,
                features: Vec::new(),
                features_on: Vec::new(),
                palettes: Vec::new(),
                materials: Vec::new(),
                looks: Vec::new(),
                cell_values: Vec::new(),
                tags: tags.to_vec(),
                layers: Vec::new(),
                draw_layers: Vec::new(),
                things: Vec::new(),
                levels: Vec::new(),
                screens: Vec::new(),
                screen_events: Vec::new(),
                kept_events: Vec::new(),
                text_keys: Vec::new(),
                languages: Vec::new(),
                bones: Vec::new(),
                bone_clips: Vec::new(),
                models: Default::default(),
                asks: Vec::new(),
                pieces: Vec::new(),
                clips_files: Vec::new(),
                sounds: Vec::new(),
                effects: Vec::new(),
                moments: Vec::new(),
                look_files: Vec::new(),
                saves: None,
                window: Default::default(),
                conversations: Vec::new(),
                speakers: Vec::new(),
            },
            &[],
            &[]
        )
        .is_err()
    );
}

#[test]
fn within_and_nearest_go_by_places_in_the_world_nearest_first() {
    let mut world = World::default();
    let parent = world.spawn("Parent", Transform::at([100.0, 0.0]));
    let child = world.spawn("Child", Transform::at([1.0, 0.0]));
    world.set_parent(child, Some(parent)).unwrap();
    let here = world.spawn("Here", Transform::at([2.0, 0.0]));
    for id in [child, here] {
        world.get_mut(id).unwrap().tags.push("Enemy".into());
    }
    assert_eq!(
        crate::bridge::within(&world, "Enemy", [0.0, 0.0], 50.0),
        [here]
    );
    assert_eq!(
        crate::bridge::within(&world, "Enemy", [100.0, 0.0], 200.0),
        [child, here]
    );
    assert_eq!(
        crate::bridge::nearest(&world, "Enemy", [99.0, 0.0]),
        Some(child)
    );
    assert_eq!(crate::bridge::nearest(&world, "Nope", [0.0, 0.0]), None);
}

#[test]
fn the_tags_example_in_the_docs_is_cas_the_engine_reads() {
    let source = crate::manual_tests::docs_example("Tags", "cas") + "end\n";
    let mut world = World::default();
    let turret = world.spawn("Turret", Transform::at([0.0, 0.0]));
    let goblin = world.spawn("Goblin", Transform::at([4.0, 0.0]));
    let coin = world.spawn("Coin", Transform::at([1.0, 0.0]));
    world.get_mut(goblin).unwrap().tags.push("Enemy".into());
    world.get_mut(coin).unwrap().tags.push("Pickup".into());
    let tags = ["Enemy".to_string(), "Pickup".to_string()];
    let mut bridge = Bridge::cas_with_tables(
        &source,
        "turret.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &Names {
            in_3d: false,
            stops: false,
            features: Vec::new(),
            features_on: Vec::new(),
            palettes: Vec::new(),
            materials: Vec::new(),
            looks: Vec::new(),
            cell_values: Vec::new(),
            tags: tags.to_vec(),
            layers: Vec::new(),
            draw_layers: Vec::new(),
            things: Vec::new(),
            levels: Vec::new(),
            screens: Vec::new(),
            screen_events: Vec::new(),
            kept_events: Vec::new(),
            text_keys: Vec::new(),
            languages: Vec::new(),
            bones: Vec::new(),
            bone_clips: Vec::new(),
            models: Default::default(),
            asks: Vec::new(),
            pieces: Vec::new(),
            clips_files: Vec::new(),
            sounds: Vec::new(),
            effects: Vec::new(),
            moments: Vec::new(),
            look_files: Vec::new(),
            saves: None,
            window: Default::default(),
            conversations: Vec::new(),
            speakers: Vec::new(),
        },
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(turret, "Turret");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed().len(), 1);
    assert!(world.get(coin).unwrap().tags.is_empty());
}

/// A saved bullet: a Bullet module with its speed chosen in the editor,
/// and a child spark with a Glow.
fn bullet_thing() -> crate::bridge::Thing {
    use crate::code::{Saved, Type};
    let mut world = World::default();
    let top = world.spawn("Bullet", Transform::at([5.0, 5.0]));
    world.get_mut(top).unwrap().tags.push("Projectile".into());
    let spark = world.spawn_child(top, "Spark", Transform::at([0.5, 0.0]));
    crate::bridge::Thing {
        world,
        top: Some(top),
        parts: vec![
            (
                top,
                "Bullet".into(),
                vec![("speed".into(), Type::Float, Saved::Float(7.5))],
            ),
            (spark, "Glow".into(), Vec::new()),
        ],
    }
}

#[test]
fn game_code_makes_saved_entities_reads_their_components_and_removes_them() {
    let source = r#"
import Entity, EntityFile, World from "game";

module Bullet {
    float speed: 1;
    init {
        print("bullet made at {speed}");
    }
}

state Light = [On];

module Glow {
    state: Light.On;
    exit On {
        print("glow out");
    }
}

module Gun {
    int ticks: 0;
    Entity projectile: nothing;
    update {
        ticks +: 1;
        is ticks == 1? then {
            projectile: World.make(EntityFile.Bullet, [2, 3]);
            Bullet b: projectile.get(Bullet);
            print("speed {b.speed}, has glow {projectile.has(Glow)}, bullets {World.having(Bullet).count()}");
            b.speed: 9;
            print("all {projectile.all(Bullet).count()}, nothing here {entity.get(Bullet) == nothing}");
        }
        is ticks == 2? then {
            print("still {projectile.get(Bullet).speed}");
            projectile.remove();
            print("gone {projectile == nothing}, bullets {World.having(Bullet).count()}");
        }
    }
}
end
"#;
    let mut world = World::default();
    let gun = world.spawn("Gun", Transform::default());
    let names = Names {
        in_3d: false,
        stops: false,
        features: Vec::new(),
        features_on: Vec::new(),
        palettes: Vec::new(),
        materials: Vec::new(),
        looks: Vec::new(),
        cell_values: Vec::new(),
        tags: vec!["Projectile".into()],
        layers: Vec::new(),
        draw_layers: Vec::new(),
        things: vec!["Bullet".into()],
        levels: Vec::new(),
        screens: Vec::new(),
        screen_events: Vec::new(),
        kept_events: Vec::new(),
        text_keys: Vec::new(),
        languages: Vec::new(),
        bones: Vec::new(),
        bone_clips: Vec::new(),
        models: Default::default(),
        asks: Vec::new(),
        pieces: Vec::new(),
        clips_files: Vec::new(),
        sounds: Vec::new(),
        effects: Vec::new(),
        moments: Vec::new(),
        look_files: Vec::new(),
        saves: None,
        window: Default::default(),
        conversations: Vec::new(),
        speakers: Vec::new(),
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "gun.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut things = crate::bridge::Things::new();
    things.insert("Bullet".into(), bullet_thing());
    bridge.set_things(things);
    bridge.put_on(gun, "Gun");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(
        bridge.take_printed(),
        [
            "bullet made at 7.5",
            "speed 7.5, has glow false, bullets 1",
            "all 1, nothing here true"
        ]
    );
    // The bullet is where it was made, with its tag and its child.
    let made = world.iter().find(|(_, e)| e.name == "Bullet").unwrap().0;
    assert_eq!(world.local(made).unwrap().position, [2.0, 3.0]);
    assert_eq!(world.get(made).unwrap().tags, ["Projectile"]);
    let spark = world.get(made).unwrap().children()[0];
    assert!(!world.get(spark).unwrap().in_copy);
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    assert_eq!(
        bridge.take_printed(),
        ["still 9.0", "glow out", "gone true, bullets 0"]
    );
    assert!(world.get(made).is_none() && world.get(spark).is_none());
}

#[test]
fn making_a_thing_the_game_lacks_gives_nothing() {
    let source = r#"
import Entity, EntityFile, World from "game";

module Gun {
    init {
        Entity e: World.make(EntityFile.Bullet, [0, 0]);
        print("made nothing {e == nothing}");
    }
}
end
"#;
    let mut world = World::default();
    let gun = world.spawn("Gun", Transform::default());
    let names = Names {
        in_3d: false,
        stops: false,
        features: Vec::new(),
        features_on: Vec::new(),
        palettes: Vec::new(),
        materials: Vec::new(),
        looks: Vec::new(),
        cell_values: Vec::new(),
        tags: Vec::new(),
        layers: Vec::new(),
        draw_layers: Vec::new(),
        things: vec!["Bullet".into()],
        levels: Vec::new(),
        screens: Vec::new(),
        screen_events: Vec::new(),
        kept_events: Vec::new(),
        text_keys: Vec::new(),
        languages: Vec::new(),
        bones: Vec::new(),
        bone_clips: Vec::new(),
        models: Default::default(),
        asks: Vec::new(),
        pieces: Vec::new(),
        clips_files: Vec::new(),
        sounds: Vec::new(),
        effects: Vec::new(),
        moments: Vec::new(),
        look_files: Vec::new(),
        saves: None,
        window: Default::default(),
        conversations: Vec::new(),
        speakers: Vec::new(),
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "gun.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(gun, "Gun");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed(), ["made nothing true"]);
}

#[test]
fn a_projectile_s_hit_is_heard_by_both_and_the_projectile_goes() {
    use crate::colliders::{Collider, Shape};
    let source = r#"
import Entity from "game";

state Life = [Alive];

module Bullet {
    state: Life.Alive;
    link entity.Hit: struck;
    method struck(Entity what) {
        print("bullet hit something");
    }
    exit Alive {
        print("bullet gone");
    }
}

module Target {
    link entity.HitBy: hurt;
    method hurt(Entity projectile) {
        print("target hit");
    }
}
end
"#;
    let mut world = World::default();
    let bullet = world.spawn("Bullet", Transform::at([0.0, 0.0]));
    world.get_mut(bullet).unwrap().projectile = Some(Box::new(crate::projectiles::Projectile {
        speed: 120.0,
        ..crate::projectiles::Projectile::default()
    }));
    let target = world.spawn("Target", Transform::at([3.0, -0.5]));
    world.get_mut(target).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [1.0, 1.0],
        offset: [0.0, 0.5],
    }));
    let mut bridge = Bridge::cas(source, "projectiles.cas", 1, &[]).unwrap();
    bridge.put_on(bullet, "Bullet");
    bridge.put_on(target, "Target");
    for tick in 1..=3 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(
        bridge.take_printed(),
        ["bullet hit something", "target hit", "bullet gone"]
    );
    assert!(world.get(bullet).is_none());
    assert!(world.get(target).is_some());
}

#[test]
fn going_to_another_level_keeps_code_for_the_whole_game_and_ends_the_rest() {
    let source = r#"
import Entity, LevelFile, World from "game";

single module Score {
    int points: 0;
}

state Life = [Alive];

module Door {
    state: Life.Alive;
    update {
        Score.points +: 1;
        World.changeLevel(LevelFile.Cave);
    }
    exit Alive {
        print("door gone with {Score.points} points");
    }
}

module Bat {
    update {
        print("bat in the cave, {Score.points} points");
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        stops: false,
        features: Vec::new(),
        features_on: Vec::new(),
        palettes: Vec::new(),
        materials: Vec::new(),
        looks: Vec::new(),
        cell_values: Vec::new(),
        tags: Vec::new(),
        layers: Vec::new(),
        draw_layers: Vec::new(),
        things: Vec::new(),
        levels: vec!["Meadow".into(), "Cave".into()],
        screens: Vec::new(),
        screen_events: Vec::new(),
        kept_events: Vec::new(),
        text_keys: Vec::new(),
        languages: Vec::new(),
        bones: Vec::new(),
        bone_clips: Vec::new(),
        models: Default::default(),
        asks: Vec::new(),
        pieces: Vec::new(),
        clips_files: Vec::new(),
        sounds: Vec::new(),
        effects: Vec::new(),
        moments: Vec::new(),
        look_files: Vec::new(),
        saves: None,
        window: Default::default(),
        conversations: Vec::new(),
        speakers: Vec::new(),
    };
    let mut meadow = World::default();
    let door = meadow.spawn("Door", Transform::default());
    let mut bridge = Bridge::cas_with_tables(
        source,
        "main.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(door, "Door");
    bridge.tick(&mut meadow, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_level_wanted().as_deref(), Some("Cave"));
    assert_eq!(bridge.take_level_wanted(), None);
    bridge.leave_level(&meadow).unwrap();
    assert_eq!(bridge.take_printed(), ["door gone with 1 points"]);
    let mut cave = World::default();
    let bat = cave.spawn("Bat", Transform::default());
    bridge.put_on(bat, "Bat");
    bridge.tick(&mut cave, &Frame::default(), 2).unwrap();
    assert_eq!(bridge.take_printed(), ["bat in the cave, 1 points"]);
}

#[test]
fn game_code_shows_and_hides_screens_and_sets_what_they_say() {
    let source = r#"
import Screens, ScreenFile, ScreenPart from "game";

single module Hud {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("shown {Screens.isShown(ScreenFile.Hud)}");
            Screens.hide(ScreenFile.Hud);
            Screens.show(ScreenFile.Pause);
            Screens.setText(ScreenPart.Pause.Title, "Paused");
            Screens.setBar(ScreenPart.Hud.Health, 3, 4);
            Screens.showPart(ScreenPart.Pause.Sure);
            Screens.hidePart(ScreenPart.Pause.Title);
            Screens.showPart(ScreenPart.Pause.Goods, ticks > 1);
            Screens.setColour(ScreenPart.Pause.Sure, [1, 0.5, 0]);
            Screens.setItems(ScreenPart.Pause.Goods, ["Sword", "Shield"]);
        }
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        screens: vec![
            ("Hud".into(), vec!["Health".into()]),
            (
                "Pause".into(),
                vec!["Title".into(), "Sure".into(), "Goods".into()],
            ),
        ],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "hud.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.show_screens(&["Hud".to_string()]);
    let mut world = World::default();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed(), ["shown true"]);
    let state = bridge.screen_state();
    assert_eq!(state.shown.iter().collect::<Vec<_>>(), ["Pause"]);
    assert_eq!(state.texts["Pause.Title"], "Paused");
    assert_eq!(state.bars["Hud.Health"], (3.0, 4.0));
    assert!(state.parts["Pause.Sure"]);
    assert!(!state.parts["Pause.Title"]);
    assert!(!state.parts["Pause.Goods"]);
    assert_eq!(state.colours["Pause.Sure"], [1.0, 0.5, 0.0, 1.0]);
    assert_eq!(state.items["Pause.Goods"], ["Sword", "Shield"]);
    // A level change hides what code showed and shows the new level's.
    bridge.screens_for_new_level(&["Hud".to_string()]);
    let shown: Vec<String> = bridge.screen_state().shown.iter().cloned().collect();
    assert_eq!(shown, ["Hud"]);
    // Pause set to stay is kept through the next level change; the new
    // level shows nothing of its own.
    bridge.show_screens(&["Pause".to_string()]);
    let stays = crate::screens::Screen {
        stays: true,
        ..Default::default()
    };
    bridge.set_screens(&[("Pause".to_string(), stays)]);
    bridge.screens_for_new_level(&[]);
    let shown: Vec<String> = bridge.screen_state().shown.iter().cloned().collect();
    assert_eq!(shown, ["Pause"]);
}

#[test]
fn a_saved_game_keeps_the_level_and_the_modules_on_it() {
    let source = r#"
import World from "game";

state Mood = [Calm, Angry];

module Goblin {
    int hp: 10;
    state: Mood.Calm;
    update {
        print("hp {hp}, {state}");
    }
    method hurt() {
        hp -: 3;
        state: Mood.Angry;
    }
}

single module Saver {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("has a save: {World.hasSave("Slot 1")}");
            World.saveGame("Slot 1");
        }
        is ticks == 2? then {
            World.loadGame("Slot 1");
        }
    }
}
end
"#;
    let folder = std::env::temp_dir().join(format!("cas-saves-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let names = Names {
        in_3d: false,
        saves: Some(folder.clone()),
        window: Default::default(),
        ..Names::default()
    };
    let mut world = World::default();
    let goblin = world.spawn("Goblin", Transform::at([3.0, 1.0]));
    let mut bridge = Bridge::cas_with_tables(
        source,
        "main.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(goblin, "Goblin");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed(), ["has a save: false", "hp 10, Calm"]);
    let wanted = bridge.take_save_wanted().map(|save| save.name);
    assert_eq!(wanted.as_deref(), Some("Slot 1"));
    // Hurt it, then keep the game as the editor does.
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let mut saved = bridge.saved_modules(&mut world, &order).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].modules[0].module, "Goblin");
    saved[0].modules[0].fields[0].1 = crate::saves::Saved::Int(4);
    world.parts_mut(goblin).unwrap().1.position = [9.0, 9.0];
    // Load it back: the level as saved, the goblin with its saved values.
    let (mut loaded, ids) = crate::level::read_numbered(&text).unwrap();
    bridge
        .load_game(&world, &mut loaded, &ids, &saved, [1.0; 3], None)
        .unwrap();
    bridge.tick(&mut loaded, &Frame::default(), 2).unwrap();
    let printed = bridge.take_printed();
    assert_eq!(printed, ["hp 4, Calm"]);
    assert_eq!(loaded.local(ids[0]).unwrap().position, [3.0, 1.0]);
    assert_eq!(bridge.take_load_wanted().as_deref(), Some("Slot 1"));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_saved_games_are_listed_the_latest_first_with_their_dates_and_deleted() {
    let source = r#"
import World from "game";

single module Slots {
    int ticks: 0;
    update {
        ticks +: 1;
        loop (string name in World.savedGames()) {
            print("{name}, {World.savedOn(name)}, {World.savedAbout(name)}");
        }
        print("none: '{World.savedOn("Slot 9")}{World.savedAbout("Slot 9")}'");
        World.deleteSave("Slot 2");
        World.deleteSave("Slot 9");
        World.saveGame("Slot 1", "Spring 6");
        World.deleteSave("Slot 1");
    }
}
end
"#;
    let folder = std::env::temp_dir().join(format!("cas-slots-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let day =
        |days: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(days * 86_400 + 43_200);
    for (name, days) in [("Slot 1", 20_000), ("Slot 2", 20_001)] {
        let path = crate::saves::file(&folder, name);
        std::fs::write(&path, "format = 7\nabout = \"Spring 5\"\nlevel = \"A\"\n").unwrap();
        let file = std::fs::File::options().append(true).open(path).unwrap();
        file.set_modified(day(days)).unwrap();
    }
    std::fs::write(crate::saves::picture_file(&folder, "Slot 2"), "x").unwrap();
    std::fs::write(folder.join("Player.save"), "x").unwrap();
    let names = Names {
        in_3d: false,
        saves: Some(folder.clone()),
        window: Default::default(),
        ..Names::default()
    };
    let mut world = World::default();
    let mut bridge = Bridge::cas_with_tables(
        source,
        "main.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let printed = bridge.take_printed();
    assert_eq!(printed.len(), 3, "{printed:?}");
    assert!(printed[0].starts_with("Slot 2, 2024-10-0"), "{printed:?}");
    assert!(printed[1].starts_with("Slot 1, 2024-10-0"), "{printed:?}");
    assert!(printed[1].ends_with(", Spring 5"), "{printed:?}");
    assert_eq!(printed[2], "none: ''");
    assert_eq!(
        bridge.take_save_wanted(),
        None,
        "deleted after it was asked for"
    );
    let left = std::fs::read_dir(&folder).unwrap().count();
    assert_eq!(left, 1, "only the file that isn't a save");
    let _ = std::fs::remove_dir_all(folder);
}

/// A soldier's skeleton: a body standing up 16 pixels, and an arm on its
/// top pointing right, 8 long.
fn soldier_skeleton() -> crate::skeletons::Skeleton {
    use crate::skeletons::Bone;
    let body = Bone::new("Body", None);
    let arm = Bone {
        turn: -90.0,
        length: 8.0,
        ..Bone::new("Arm", Some(&body))
    };
    crate::skeletons::Skeleton {
        clips: Vec::new(),
        bones: vec![body, arm],
    }
}

#[test]
fn game_code_has_someone_go_limp_stagger_and_get_up() {
    let source = r#"
import Bone, Entity from "game";

module Soldier {
    init {
        entity.stagger(Bone.Soldier.Arm, [3, 0], 0.2);
        print(entity.isLimp(), entity.limb(Bone.Soldier.Arm) != nothing, entity.limb(Bone.Soldier.Body) == nothing);
        after 1.0 {
            print(entity.isLimp());
            entity.goLimp();
            entity.limb(Bone.Soldier.Body).knock([2, 0]);
        }
        after 2.0 {
            print(entity.isLimp(), entity.position.x > 0.5);
            entity.getUp(0.3);
            print(entity.isLimp());
        }
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        bones: vec![("Soldier".into(), vec!["Body".into(), "Arm".into()])],
        ..Names::default()
    };
    let none = BTreeMap::new();
    let made = Bridge::cas_with_tables(source, "s.cas", 1, &[], none, &[], &names, &[], &[]);
    let mut bridge = made.unwrap();
    bridge.set_skeletons(BTreeMap::from([(
        "s1".to_string(),
        ("Soldier".to_string(), soldier_skeleton()),
    )]));
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    world.get_mut(soldier).unwrap().skeleton = Some(Box::new(crate::skeletons::OnEntity {
        file: "s1".to_string(),
        ..Default::default()
    }));
    bridge.put_on(soldier, "Soldier");
    let frame = Frame::default();
    for tick in 1..=180 {
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let said = bridge.take_printed();
    assert_eq!(said, ["true true true", "false", "true true", "false"]);
    assert_eq!(world.iter().count(), 1, "no limbs are left");
}

#[test]
fn game_code_turns_aims_and_reads_bones() {
    let source = r#"
import Bone, Input from "game";

module Soldier {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("arm {entity.boneTurn(Bone.Soldier.Arm)}");
            entity.turnBone(Bone.Soldier.Arm, 0);
            print("tip {entity.boneEnd(Bone.Soldier.Arm).y}, joint {entity.boneAt(Bone.Soldier.Arm).y}");
            entity.aimBone(Bone.Soldier.Arm, Input.pointer());
            print("aimed {entity.boneTurn(Bone.Soldier.Arm)}");
        }
        is ticks == 2? then {
            entity.turnBone(Bone.Guard.Head, 5);
        }
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        bones: vec![
            ("Soldier".into(), vec!["Body".into(), "Arm".into()]),
            ("Guard".into(), vec!["Head".into()]),
        ],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "soldier.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.set_skeletons(BTreeMap::from([(
        "s1".to_string(),
        ("Soldier".to_string(), soldier_skeleton()),
    )]));
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    world.get_mut(soldier).unwrap().skeleton = Some(Box::new(crate::skeletons::OnEntity {
        file: "s1".to_string(),
        ..Default::default()
    }));
    bridge.put_on(soldier, "Soldier");
    // The mouse two units right of the entity, one up: level with the
    // arm's joint, on top of the body.
    let mut frame = Frame::default();
    frame.pointer = Some([2.0, 1.0]);
    bridge.tick(&mut world, &frame, 1).unwrap();
    assert_eq!(
        bridge.take_printed(),
        ["arm -90.0", "tip 1.5, joint 1.0", "aimed -90.0"]
    );
    let turns = &world
        .get(soldier)
        .unwrap()
        .skeleton
        .as_deref()
        .unwrap()
        .turns;
    assert_eq!(turns["Arm"], -90.0);
    // A bone of another skeleton is a mistake that says whose it is.
    let _ = bridge.tick(&mut world, &frame, 2);
    let why = bridge.take_printed().join("\n");
    assert!(why.contains("wears the skeleton Soldier"), "{why}");
    assert!(why.contains("Bone.Soldier.Body"), "{why}");
}

#[test]
fn an_entity_with_no_skeleton_has_no_bones() {
    let source = r#"
import Bone from "game";

module Soldier {
    update {
        entity.turnBone(Bone.Soldier.Arm, 10);
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        bones: vec![("Soldier".into(), vec!["Arm".into()])],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "s.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut world = World::default();
    let soldier = world.spawn("Private", Transform::default());
    bridge.put_on(soldier, "Soldier");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let why = bridge.take_printed().join("\n");
    assert!(why.contains("Private has no skeleton"), "{why}");
}

#[test]
fn a_problem_game_code_carries_on_past_is_told_from_what_it_prints() {
    let source = "import Input, Action from \"game\";\n\nmodule Asker {\n    update {\n        \
                  print(\"before\");\n        print(entity.cellAt([0, 0]));\n    }\n}\nend\n";
    let mut world = world_with(&["Slime"]);
    let slime = world.iter().next().unwrap().0;
    let mut bridge = Bridge::cas(source, "asker.cas", 1, &action_names()).unwrap();
    bridge.put_on(slime, "Asker");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let said = bridge.take_said();
    assert_eq!(said[0], (Said::Printed, "before".to_string()));
    assert_eq!(said[1].0, Said::Problem, "{said:?}");
    assert!(said[1].1.starts_with("asker.cas:"), "{said:?}");
}

#[test]
fn an_entity_made_mid_game_plays_its_clip_from_the_start_and_hears_it_end() {
    let source = r#"
import Animation, EntityFile, World from "game";

module Puff {
    link entity.AnimationEnded: ended;
    method ended(Animation animation) {
        print("puff ended");
        entity.remove();
    }
}

single module Maker {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 30? then {
            World.make(EntityFile.Puff, [0, 0]);
            print("made on {ticks}");
        }
    }
}
end
"#;
    let mut clips = walker_clips();
    let file = clips.get_mut("walker").unwrap();
    let mut puff = crate::clips::Clip::new("Puff", vec!["p1".to_string(), "p2".to_string()]);
    puff.fps = 10.0;
    puff.looping = false;
    file.clips.push(puff);
    // The entity file: a puff playing its clip once, as placed at 0.
    let (mut thing_world, top) = walking("Puff");
    thing_world.get_mut(top).unwrap().name = "Puff".into();
    let names = Names {
        in_3d: false,
        things: vec!["Puff".into()],
        ..Names::default()
    };
    let mut bridge =
        Bridge::cas_with_tables(source, "puff.cas", 1, &[], clips, &[], &names, &[], &[]).unwrap();
    let mut things = crate::bridge::Things::new();
    things.insert(
        "Puff".into(),
        crate::bridge::Thing {
            world: thing_world,
            top: Some(top),
            parts: vec![(top, "Puff".into(), Vec::new())],
        },
    );
    bridge.set_things(things);
    let mut world = World::default();
    for tick in 1..=60 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    // Made on tick 30, its two frames at ten a second end 0.2 s later,
    // 12 ticks on: heard, and it takes itself away.
    let printed: Vec<String> = bridge
        .take_printed()
        .into_iter()
        .filter(|l| !l.contains("left out"))
        .collect();
    assert_eq!(printed, ["made on 30", "puff ended"]);
    assert!(!world.iter().any(|(_, e)| e.name == "Puff"));
}

#[test]
fn game_code_reads_and_sets_the_layers_a_projectile_hits() {
    let source = r#"
module Shot {
    update {
        print("{entity.hitsLayers.count()}");
        entity.hitsLayers: [3, 4];
        print("{entity.hitsLayers}");
    }
}

module Rock {
    update {
        entity.hitsLayers: [2];
    }
}
end
"#;
    let mut world = World::default();
    let shot = world.spawn("Shot", Transform::default());
    world.get_mut(shot).unwrap().projectile = Some(Default::default());
    let rock = world.spawn("Rock", Transform::at([0.0, 5.0]));
    let mut bridge = Bridge::cas(source, "shot.cas", 1, &[]).unwrap();
    bridge.put_on(shot, "Shot");
    bridge.put_on(rock, "Rock");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let printed = bridge.take_printed();
    assert_eq!(printed[0], "16");
    assert_eq!(printed[1], "[3, 4]");
    assert!(printed[2].contains("Rock isn't one"), "{printed:?}");
    let layers = world
        .get(shot)
        .unwrap()
        .projectile
        .as_deref()
        .unwrap()
        .layers;
    assert_eq!(layers, 0b1100);
}

#[test]
fn game_code_finds_an_entitys_family_and_moves_it_to_another_parent() {
    let source = r#"
import Entity from "game";

module Soldier {
    update {
        loop (Entity child in entity.children()) {
            print("{child.position.x}");
        }
        print("{entity.parent == nothing}");
        Entity gun: entity.children()[0];
        print("{gun.parent == entity}");
        gun.parent: nothing;
        print("{entity.children().count()}");
        gun.parent: entity;
        print("{entity.children().count()}");
        entity.parent: gun;
    }
}
end
"#;
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    let gun = world.spawn("Gun", Transform::at([1.0, 0.0]));
    let bar = world.spawn("Bar", Transform::at([0.0, 2.0]));
    world.set_parent(gun, Some(soldier)).unwrap();
    world.set_parent(bar, Some(soldier)).unwrap();
    let mut bridge = Bridge::cas(source, "family.cas", 1, &[]).unwrap();
    bridge.put_on(soldier, "Soldier");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let printed = bridge.take_printed();
    assert_eq!(
        &printed[..6],
        ["1.0", "0.0", "true", "true", "1", "2"],
        "{printed:?}"
    );
    assert!(printed[6].contains("would hold itself"), "{printed:?}");
    assert_eq!(world.get(soldier).unwrap().parent(), None);
    assert_eq!(world.get(soldier).unwrap().children(), [bar, gun]);
}

#[test]
fn game_code_tints_flashes_recolours_hides_and_picks_a_piece() {
    let source = r#"
import Palette, Piece from "game";

module Soldier {
    update {
        print("{entity.tint} {entity.visible} {entity.piece == nothing && entity.palette == nothing}");
        entity.tint: [1, 0.5, 0];
        entity.flash: [1, 1, 1, 0.8];
        entity.piece: Piece.Rifle;
        entity.palette: Palette.Frozen;
        entity.visible: false;
        print("{entity.piece == Piece.Rifle && entity.palette == Palette.Frozen} {entity.visible}");
    }
}
end
"#;
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    // Cut in the Atlas first: the piece game code picks takes its place.
    world.get_mut(soldier).unwrap().look = Some(crate::world::Look {
        cut: Some([0, 0, 8, 8]),
        ..crate::world::Look::new("soldier")
    });
    let names = Names {
        in_3d: false,
        pieces: vec!["Pistol".into(), "Rifle".into()],
        palettes: vec!["Frozen".into()],
        looks: Vec::new(),
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "soldier.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(soldier, "Soldier");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let printed = bridge.take_printed();
    assert_eq!(printed[1], "true false", "{printed:?}");
    assert!(printed[0].ends_with("true true"), "{printed:?}");
    let entity = world.get(soldier).unwrap();
    let look = entity.look.as_ref().unwrap();
    assert_eq!(look.tint, [1.0, 0.5, 0.0, 1.0]);
    assert_eq!(look.flash, [1.0, 1.0, 1.0, 0.8]);
    assert_eq!(look.piece.as_deref(), Some("Rifle"));
    assert_eq!(look.palette.as_deref(), Some("Frozen"));
    assert_eq!(look.cut_part(), None);
    assert!(entity.hidden);
}

#[test]
fn the_looks_example_in_docs_game_code_md_runs() {
    // Windows checks the docs out with \r\n line ends.
    let code = crate::manual_tests::docs_example("Looks: tint, flash, piece and hiding", "cas");
    let source = format!(
        "{code}\nmodule Tester {{\n    bool done: false;\n    update {{\n        is not done? then {{\n            Soldier s: entity.get(Soldier);\n            s.hurt();\n            done: true;\n        }}\n    }}\n}}\nend\n"
    );
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    world.get_mut(soldier).unwrap().look = Some(crate::world::Look::new("soldier"));
    let names = Names {
        in_3d: false,
        pieces: vec!["Rifle".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        &source,
        "soldier.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(soldier, "Soldier");
    bridge.put_on(soldier, "Tester");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let flash = world.get(soldier).unwrap().look.as_ref().unwrap().flash;
    assert_eq!(flash, [1.0, 1.0, 1.0, 0.8], "{:?}", bridge.take_printed());
    for tick in 2..20 {
        let _ = bridge.tick(&mut world, &Frame::default(), tick);
    }
    let printed = bridge.take_printed();
    assert!(printed.is_empty(), "{printed:?}");
    let flash = world.get(soldier).unwrap().look.as_ref().unwrap().flash;
    assert_eq!(flash[3], 0.0);
}

#[test]
fn game_code_swaps_the_piece_a_bone_shows() {
    let source = r#"
import Bone, Piece from "game";

module Soldier {
    update {
        print("{entity.bonePiece(Bone.Soldier.Arm) == Piece.Pistol}");
        entity.setBonePiece(Bone.Soldier.Arm, Piece.Rifle);
        print("{entity.bonePiece(Bone.Soldier.Arm) == Piece.Rifle}");
        entity.setBonePiece(Bone.Soldier.Body, nothing);
        print("{entity.bonePiece(Bone.Soldier.Body) == nothing}");
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        bones: vec![("Soldier".into(), vec!["Body".into(), "Arm".into()])],
        pieces: vec!["Pistol".into(), "Rifle".into(), "Torso".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "soldier.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut skeleton = soldier_skeleton();
    skeleton.bones[0].piece = Some("Torso".into());
    skeleton.bones[1].piece = Some("Pistol".into());
    bridge.set_skeletons(BTreeMap::from([(
        "s1".to_string(),
        ("Soldier".to_string(), skeleton.clone()),
    )]));
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    world.get_mut(soldier).unwrap().skeleton = Some(Box::new(crate::skeletons::OnEntity {
        file: "s1".to_string(),
        ..Default::default()
    }));
    bridge.put_on(soldier, "Soldier");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed(), ["true", "true", "true"]);
    let on = world.get(soldier).unwrap().skeleton.as_deref().unwrap();
    assert_eq!(on.piece(&skeleton.bones[1]), Some("Rifle"));
    assert_eq!(on.piece(&skeleton.bones[0]), None);
}

#[test]
fn game_code_changes_an_entitys_clips_file_and_its_clip_carries_on() {
    let source = r#"
import AnimationsFile from "game";

module Hero {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("{entity.animations == AnimationsFile.Soldier}");
            entity.animations: AnimationsFile.Medic;
            print("{entity.animations == AnimationsFile.Medic}");
        }
    }
}

module Rock {
    update {
        entity.animations: AnimationsFile.Medic;
    }
}
end
"#;
    let mut clips = walker_clips();
    let medic = clips["walker"].clone();
    clips.insert("medic".to_string(), medic);
    let names = Names {
        in_3d: false,
        clips_files: vec![
            ("Medic".to_string(), "medic".to_string()),
            ("Soldier".to_string(), "walker".to_string()),
        ],
        ..Names::default()
    };
    let mut bridge =
        Bridge::cas_with_tables(source, "hero.cas", 1, &[], clips, &[], &names, &[], &[]).unwrap();
    let (mut world, hero) = walking("Walk");
    let rock = world.spawn("Rock", Transform::at([0.0, 5.0]));
    world.get_mut(rock).unwrap().look = Some(Look::new("rock"));
    bridge.put_on(hero, "Hero");
    bridge.put_on(rock, "Rock");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let printed: Vec<String> = bridge
        .take_printed()
        .into_iter()
        .filter(|l| !l.contains("left out of game code"))
        .collect();
    assert_eq!(&printed[..2], ["true", "true"], "{printed:?}");
    assert!(
        printed[2].contains("Rock's doesn't") && printed[2].contains("under Look"),
        "{printed:?}"
    );
    let playing = world
        .get(hero)
        .unwrap()
        .look
        .as_ref()
        .unwrap()
        .clips
        .clone()
        .unwrap();
    assert_eq!(
        (playing.file.as_str(), playing.clip.as_str()),
        ("medic", "Walk")
    );
}

#[test]
fn game_code_shrinks_a_box_collider_and_says_when_it_cant() {
    let source = r#"
module Soldier {
    update {
        print("{entity.colliderSize} {entity.colliderOffset}");
        entity.colliderSize: [1, 0.6];
        entity.colliderOffset: [0, 0.3];
        print("{entity.colliderSize} {entity.colliderOffset}");
    }
}

module Ground {
    update {
        entity.colliderSize: [2, 2];
    }
}

module Ghost {
    update {
        print("{entity.colliderSize}");
    }
}
end
"#;
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    world.get_mut(soldier).unwrap().collider = Some(crate::colliders::Collider::solid(
        crate::colliders::Shape::Box {
            size: [1.0, 1.0],
            offset: [0.0, 0.5],
        },
    ));
    let ground = world.spawn("Ground", Transform::at([0.0, -5.0]));
    world.get_mut(ground).unwrap().collider = Some(crate::colliders::Collider::solid(
        crate::colliders::new_line(),
    ));
    let ghost = world.spawn("Ghost", Transform::at([0.0, 9.0]));
    let mut bridge = Bridge::cas(source, "soldier.cas", 1, &[]).unwrap();
    bridge.put_on(soldier, "Soldier");
    bridge.put_on(ground, "Ground");
    bridge.put_on(ghost, "Ghost");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let printed = bridge.take_printed();
    assert_eq!(printed[0], "[1.0, 1.0] [0.0, 0.5]", "{printed:?}");
    assert_eq!(printed[1], "[1.0, 0.6] [0.0, 0.3]", "{printed:?}");
    let shapes = printed[2..].join("\n");
    assert!(shapes.contains("Ground's is another shape"), "{shapes}");
    assert!(shapes.contains("Ghost has none"), "{shapes}");
    let collider = world.get(soldier).unwrap().collider.clone().unwrap();
    assert_eq!(
        collider.shape,
        crate::colliders::Shape::Box {
            size: [1.0, 0.6],
            offset: [0.0, 0.3]
        }
    );
}

#[test]
fn game_code_writes_text_in_the_world() {
    let source = r#"
module Damage {
    update {
        print("{entity.text} {entity.textSize}");
        entity.text: "12";
        entity.textSize: 16;
        entity.textColour: [1, 0.5, 0, 0.5];
        print("{entity.text} {entity.textSize}");
    }
}

module Rock {
    update {
        entity.text: "no";
    }
}
end
"#;
    let mut world = World::default();
    let damage = world.spawn("Damage", Transform::default());
    world.get_mut(damage).unwrap().text = Some(Box::new(crate::texts::Text::default()));
    let rock = world.spawn("Rock", Transform::at([0.0, 5.0]));
    let mut bridge = Bridge::cas(source, "damage.cas", 1, &[]).unwrap();
    bridge.put_on(damage, "Damage");
    bridge.put_on(rock, "Rock");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let printed = bridge.take_printed();
    assert_eq!(&printed[..2], ["Words 10.0", "12 16.0"], "{printed:?}");
    assert!(
        printed[2].contains("Rock has none") && printed[2].contains("+ Component › Text"),
        "{printed:?}"
    );
    let text = world.get(damage).unwrap().text.clone().unwrap();
    assert_eq!(text.colour, [1.0, 0.5, 0.0, 0.5]);
}

#[test]
fn the_text_in_the_world_example_in_docs_game_code_md_runs() {
    // Windows checks the docs out with \r\n line ends.
    let code = crate::manual_tests::docs_example("Text in the world", "cas");
    let source = format!("{code}\nend\n");
    let mut world = World::default();
    let number = world.spawn("DamageNumber", Transform::default());
    world.get_mut(number).unwrap().text = Some(Box::new(crate::texts::Text::default()));
    let names = Names {
        in_3d: false,
        things: vec!["DamageNumber".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        &source,
        "hurt.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(number, "DamageNumber");
    for tick in 1..=60 {
        let _ = bridge.tick(&mut world, &Frame::default(), tick);
    }
    assert!(bridge.take_printed().is_empty());
    assert!(world.get(number).is_none(), "it removed itself");
}

#[test]
fn game_code_asks_for_sounds_and_music_and_the_editor_takes_them() {
    let source = r#"
import Sound, SoundFile from "game";

module Gun {
    update {
        Sound.play(SoundFile.Shot);
        Sound.playAt(SoundFile.Shot, [3, 4], 0.5);
        Sound.playMusic(SoundFile.Theme);
        Sound.setMusicVolume(0.25);
        Sound.stopSound(SoundFile.Shot);
        Sound.stopSound(SoundFile.Shot, 0.5);
        Sound.stopMusic();
        Sound.play(SoundFile.Shot, -1);
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        sounds: vec!["Shot".into(), "Theme".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "gun.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut world = World::default();
    let gun = world.spawn("Gun", Transform::default());
    bridge.put_on(gun, "Gun");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    use crate::bridge::SoundAsk;
    assert_eq!(
        bridge.take_sounds(),
        [
            SoundAsk::Play {
                sound: "Shot".into(),
                volume: 1.0,
                at: None
            },
            SoundAsk::Play {
                sound: "Shot".into(),
                volume: 0.5,
                at: Some([3.0, 4.0])
            },
            SoundAsk::Music {
                sound: "Theme".into(),
                volume: 1.0,
                fade: 0.5
            },
            SoundAsk::MusicVolume(0.25),
            SoundAsk::Stop {
                sound: "Shot".into(),
                fade: 0.0
            },
            SoundAsk::Stop {
                sound: "Shot".into(),
                fade: 0.5
            },
            SoundAsk::StopMusic(0.5),
        ]
    );
    assert!(bridge.take_sounds().is_empty(), "taken once");
    let printed = bridge.take_printed().join("\n");
    assert!(
        printed.contains("0 is silent, 1 as the file is"),
        "{printed}"
    );
}

#[test]
fn the_sound_example_in_docs_game_code_md_runs() {
    // Windows checks the docs out with \r\n line ends.
    let code = crate::manual_tests::docs_example("Sound", "cas");
    let source = format!("{code}\nend\n");
    let names = Names {
        in_3d: false,
        sounds: vec!["Battle".into(), "Shot".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        &source,
        "gun.cas",
        1,
        &["Fire".to_string()],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut world = World::default();
    let gun = world.spawn("Gun", Transform::default());
    bridge.put_on(gun, "Gun");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    assert!(bridge.take_printed().is_empty());
    assert_eq!(
        bridge.take_sounds(),
        [crate::bridge::SoundAsk::Music {
            sound: "Battle".into(),
            volume: 0.6,
            fade: 0.5
        }]
    );
}

#[test]
fn a_level_s_music_starts_ahead_of_what_its_code_asks() {
    let source = r#"
import Sound, SoundFile from "game";

module Radio {
    update {
        Sound.playMusic(SoundFile.Theme);
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        sounds: vec!["Battle".into(), "Theme".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "radio.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut world = World::default();
    let radio = world.spawn("Radio", Transform::default());
    bridge.put_on(radio, "Radio");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    bridge.start_music(None, 1.5);
    bridge.start_music(
        Some(&crate::world::LevelMusic {
            sound: "Battle".into(),
            volume: 0.6,
        }),
        1.5,
    );
    use crate::bridge::SoundAsk;
    // The level's music first, so the code's own music plays instead.
    assert_eq!(
        bridge.take_sounds(),
        [
            SoundAsk::Music {
                sound: "Battle".into(),
                volume: 0.6,
                fade: 1.5
            },
            SoundAsk::Music {
                sound: "Theme".into(),
                volume: 1.0,
                fade: 0.5
            },
        ]
    );
}

#[test]
fn a_module_s_fields_are_read_live_and_a_value_tried_while_playing() {
    let source = r#"
module Soldier {
    int health: 100;
    float speed: 3.5;
    update {
        health -: 1;
    }
}
end
"#;
    let mut bridge = Bridge::cas(source, "soldier.cas", 1, &[]).unwrap();
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    bridge.put_on(soldier, "Soldier");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let live = bridge.live_modules(soldier, &mut world);
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].name, "Soldier");
    let health = |bridge: &Bridge, world: &mut World| {
        bridge.live_modules(soldier, world)[0]
            .fields
            .iter()
            .find(|f| f.name == "health")
            .map(|f| f.value.clone())
    };
    assert_eq!(health(&bridge, &mut world), Some(CodeValue::Int(99)));
    // It has no state of its own.
    assert_eq!(bridge.live_modules(soldier, &mut world)[0].state, None);
    bridge
        .set_live_field(soldier, 0, "health", &CodeValue::Int(5), &mut world)
        .unwrap();
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    assert_eq!(health(&bridge, &mut world), Some(CodeValue::Int(4)));
    // A value that doesn't fit changes nothing, and says why.
    let why = bridge
        .set_live_field(
            soldier,
            0,
            "health",
            &CodeValue::Text("lots".into()),
            &mut world,
        )
        .unwrap_err();
    assert!(!why.is_empty());
    assert_eq!(health(&bridge, &mut world), Some(CodeValue::Int(4)));
    assert!(
        bridge
            .set_live_field(soldier, 3, "health", &CodeValue::Int(1), &mut world)
            .is_err()
    );
    let rock = world.spawn("Rock", Transform::default());
    assert!(bridge.live_modules(rock, &mut world).is_empty());
}

#[test]
fn the_editor_reads_what_is_inside_a_zone_and_the_last_tick() {
    let (mut world, zone, walker) = zoned();
    let mut bridge = Bridge::cas("module Idle { }\nend\n", "idle.cas", 1, &[]).unwrap();
    assert_eq!(bridge.last_tick(), 0);
    assert!(
        bridge.inside(zone).is_empty(),
        "nothing before the first tick"
    );
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let names = |bridge: &Bridge, world: &World| -> Vec<String> {
        bridge
            .inside(zone)
            .into_iter()
            .map(|id| world.get(id).unwrap().name.clone())
            .collect()
    };
    assert_eq!(names(&bridge, &world), ["Sitter"]);
    world.parts_mut(walker).unwrap().1.position = [5.0, 1.0];
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    bridge.tick(&mut world, &Frame::default(), 3).unwrap();
    assert_eq!(names(&bridge, &world), ["Sitter", "Walker"]);
    assert_eq!(bridge.last_tick(), 3);
}

#[test]
fn layers_are_reached_by_name_or_number_alike() {
    let source = r#"
import Entity, Layer from "game";

module Mover {
    bool same: false;
    int enemies: 0;
    init {
        entity.layers: [Layer.Ground, Layer.Enemies, 5];
        same: Layer.Ground == 1;
        enemies: Layer.Enemies;
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        layers: vec![
            "Ground".into(),
            String::new(),
            "Enemies".into(),
            "2 bad".into(),
            "Ground".into(),
        ],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "mover.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut world = World::default();
    let mover = world.spawn("Mover", Transform::default());
    world.get_mut(mover).unwrap().collider =
        Some(crate::colliders::Collider::solid(crate::colliders::NEW_BOX));
    bridge.put_on(mover, "Mover");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let layers = world.get(mover).unwrap().collider.as_ref().unwrap().layers;
    assert_eq!(layers, 0b1_0101);
    let live = bridge.live_modules(mover, &mut world);
    let value = |name: &str| {
        live[0]
            .fields
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.value.clone())
    };
    assert_eq!(value("same"), Some(CodeValue::Bool(true)));
    assert_eq!(value("enemies"), Some(CodeValue::Int(3)));
}

#[test]
fn a_game_with_no_layer_names_still_has_layer_and_says_a_missing_one() {
    let source =
        "import Layer from \"game\";\n\nmodule M {\n    init { int n: Layer.Water; }\n}\nend\n";
    let Err(why) = Bridge::cas(source, "m.cas", 1, &[]) else {
        panic!("Layer.Water was accepted");
    };
    assert!(
        why.to_string().contains("Water") && why.to_string().contains("ready-made"),
        "{why}"
    );
}

#[test]
fn cas_s_tweens_move_an_entity_s_place_on_the_game_s_clock() {
    let source = r#"
module Door {
    Spring follow: 0.2;
    init {
        tween entity.position: [4, 0] over 1;
    }
}
end
"#;
    let mut bridge = Bridge::cas(source, "door.cas", 1, &[]).unwrap();
    let mut world = World::default();
    let door = world.spawn("Door", Transform::default());
    bridge.put_on(door, "Door");
    for tick in 1..=30 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let x = world.local(door).unwrap().position[0];
    assert!(x > 0.5 && x < 4.0, "half way along: {x}");
    for tick in 31..=90 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(world.local(door).unwrap().position[0], 4.0);
}

#[test]
fn game_code_plays_a_skeletons_clip() {
    let source = r#"
import Bone, BoneAnimation from "game";

module Soldier {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("none {entity.boneAnimation == nothing}");
            entity.boneAnimation: BoneAnimation.Soldier.Wave;
            print("playing {entity.boneAnimation == BoneAnimation.Soldier.Wave}");
        }
        is ticks == 2? then {
            print("arm {entity.boneTurn(Bone.Soldier.Arm)}");
            entity.turnBone(Bone.Soldier.Arm, 7);
            print("held {entity.boneTurn(Bone.Soldier.Arm)}");
        }
        is ticks == 3? then {
            entity.releaseBone(Bone.Soldier.Arm);
            print("let go {entity.boneTurn(Bone.Soldier.Arm)}");
            entity.boneAnimation: nothing;
            print("file's {entity.boneTurn(Bone.Soldier.Arm)}");
        }
        is ticks == 4? then {
            entity.boneAnimation: BoneAnimation.Guard.Nod;
        }
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        bones: vec![("Soldier".into(), vec!["Body".into(), "Arm".into()])],
        bone_clips: vec![
            ("Soldier".into(), vec!["Wave".into()]),
            ("Guard".into(), vec!["Nod".into()]),
        ],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "soldier.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    // The wave holds the arm at 30 degrees.
    let mut skeleton = soldier_skeleton();
    let mut wave = crate::skeletons::BoneClip::new("Wave");
    wave.key(crate::skeletons::Pose {
        at: 0.0,
        turns: [("Arm".to_string(), 30.0)].into(),
    });
    skeleton.clips.push(wave);
    bridge.set_skeletons(BTreeMap::from([(
        "s1".to_string(),
        ("Soldier".to_string(), skeleton),
    )]));
    let mut world = World::default();
    let soldier = world.spawn("Soldier", Transform::default());
    world.get_mut(soldier).unwrap().skeleton = Some(Box::new(crate::skeletons::OnEntity {
        file: "s1".to_string(),
        ..Default::default()
    }));
    bridge.put_on(soldier, "Soldier");
    let frame = Frame::default();
    bridge.tick(&mut world, &frame, 1).unwrap();
    bridge.tick(&mut world, &frame, 2).unwrap();
    // The clip turns the arm; a turn from code holds it over the clip.
    assert_eq!(
        bridge.take_printed(),
        ["none true", "playing true", "arm 30.0", "held 7.0"]
    );
    let on = world.get(soldier).unwrap().skeleton.clone().unwrap();
    assert_eq!(on.clip.as_deref(), Some("Wave"));
    bridge.tick(&mut world, &frame, 3).unwrap();
    // Let go, the arm follows the clip again; with no clip, the file.
    assert_eq!(bridge.take_printed(), ["let go 30.0", "file's -90.0"]);
    let on = world.get(soldier).unwrap().skeleton.clone().unwrap();
    assert_eq!(on.clip, None);
    assert!(on.turns.is_empty());
    // Another skeleton's clip is a mistake that says whose it is.
    let _ = bridge.tick(&mut world, &frame, 4);
    let why = bridge.take_printed().join("\n");
    assert!(why.contains("wears the skeleton Soldier"), "{why}");
    assert!(why.contains("BoneAnimation.Soldier.Wave"), "{why}");
}

#[test]
fn game_code_asks_for_effects_the_editor_plays() {
    let source = r#"
import EffectFile, Effects from "game";

module Gun {
    update {
        Effects.play(EffectFile.Sparks, [1, 2]);
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        effects: vec!["Sparks".into()],
        moments: Vec::new(),
        look_files: Vec::new(),
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "gun.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut world = World::default();
    let gun = world.spawn("Gun", Transform::default());
    bridge.put_on(gun, "Gun");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(
        bridge.take_effects(),
        [crate::bridge::EffectAsk {
            effect: "Sparks".to_string(),
            at: [1.0, 2.0],
        }]
    );
    // Taken once.
    assert!(bridge.take_effects().is_empty());
}

#[test]
fn game_code_pauses_and_moves_a_path_follower_and_hears_its_end() {
    use crate::paths::{Follows, Goes, Path};
    let source = r#"
module Lift {
    int ticks: 0;
    link entity.PathEnded: ended;
    method ended() {
        print("ended at {ticks}");
    }
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("at {entity.pathAt}");
            entity.pathPaused: true;
        }
        is ticks == 3? then {
            print("paused {entity.pathPaused} {entity.position.x}");
            entity.pathPaused: false;
            entity.pathAt: 0.9;
        }
    }
}

module Plain {
    update {
        print(entity.pathAt);
    }
}
end
"#;
    let mut world = World::default();
    let route = world.spawn("Route", Transform::default());
    world.get_mut(route).unwrap().path = Some(Path {
        points: vec![[0.0, 0.0], [6.0, 0.0]],
        closed: false,
    });
    let lift = world.spawn("Lift", Transform::default());
    world.get_mut(lift).unwrap().follows = Some(Box::new(Follows {
        path: Some(route),
        speed: 6.0,
        goes: Goes::Once,
        ..Follows::default()
    }));
    let mut bridge = Bridge::cas(source, "lift.cas", 1, &action_names()).unwrap();
    bridge.put_on(lift, "Lift");
    let frame = Frame::default();
    for tick in 1..=12 {
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let printed = bridge.take_printed();
    // A tick in (6 units a second, 60 ticks a second): a sixtieth of the way.
    assert!(printed[0].starts_with("at 0.016666"), "{printed:?}");
    // Paused for two ticks, it stayed; then from 0.9, 0.6 units to go: 6
    // ticks to the end (ticks 4 to 9), heard once, at the start of tick 9
    // before its code counts it.
    assert!(printed[1].starts_with("paused true 0.1"), "{printed:?}");
    assert_eq!(printed.len(), 3, "{printed:?}");
    assert!(printed[2].starts_with("ended at 8"), "{printed:?}");
    // Asked of something following no path, it says how to give it one.
    let plain = world.spawn("Plain", Transform::default());
    bridge.put_on(plain, "Plain");
    let _ = bridge.tick(&mut world, &frame, 13);
    let said = bridge.take_printed().join("\n");
    assert!(said.contains("Plain follows no path"), "{said}");
    assert!(said.contains("+ Component › Follows a path"), "{said}");
}

#[test]
fn an_entity_made_by_code_follows_a_path_at_a_speed_code_sets() {
    use crate::paths::Path;
    let source = r#"
import Entity from "game";

module Route {
    int ticks: 0;
    update {
        ticks +: 1;
        Entity cart: entity.children()[0];
        is ticks == 1? then {
            cart.follow(entity);
            print("length {cart.pathLength} speed {cart.pathSpeed}");
            cart.pathSpeed: 60;
        }
        is ticks == 2? then {
            print("at {cart.position.x}");
            cart.follow(cart);
        }
    }
}
end
"#;
    let mut world = World::default();
    let route = world.spawn("Route", Transform::default());
    world.get_mut(route).unwrap().path = Some(Path {
        points: vec![[0.0, 0.0], [8.0, 0.0]],
        closed: false,
    });
    world.spawn_child(route, "Cart", Transform::default());
    let mut bridge = Bridge::cas(source, "route.cas", 1, &action_names()).unwrap();
    bridge.put_on(route, "Route");
    let frame = Frame::default();
    bridge.tick(&mut world, &frame, 1).unwrap();
    let _ = bridge.tick(&mut world, &frame, 2);
    let printed = bridge.take_printed();
    assert!(printed[0] == "length 8.0 speed 3.0", "{printed:?}");
    // 60 units a second for a tick: 1 unit along.
    assert!(printed[1].starts_with("at 1"), "{printed:?}");
    // Its own entity has no path: said, and how to give it one.
    assert!(
        printed[2].contains("Cart has no path for Cart to follow"),
        "{printed:?}"
    );
}

#[test]
fn game_code_hears_the_camera_come_into_another_area() {
    use crate::cameras::{Camera, CameraArea};
    let source = r#"
import Entity from "game";

module Watcher {
    link entity.CameraAreaChanged: moved;
    method moved(Entity area) {
        print("now in {area.position.x}");
    }
}
end
"#;
    let mut world = World::default();
    let room = world.spawn("Room", Transform::at([10.0, 6.0]));
    world.get_mut(room).unwrap().camera_area = Some(CameraArea::default());
    let player = world.spawn("Player", Transform::at([9.0, 6.0]));
    let camera = world.spawn("Camera", Transform::default());
    world.get_mut(camera).unwrap().camera = Some(Box::new(Camera {
        follows: Some(player),
        areas: true,
        ..Camera::default()
    }));
    let mut bridge = Bridge::cas(source, "watch.cas", 1, &action_names()).unwrap();
    bridge.put_on(camera, "Watcher");
    let frame = Frame::default();
    bridge.tick(&mut world, &frame, 1).unwrap();
    // Cameras move after game code; it's heard on the next tick.
    world.follow_cameras(1.0 / 60.0, [20.0, 11.25], 16.0);
    bridge.tick(&mut world, &frame, 2).unwrap();
    bridge.tick(&mut world, &frame, 3).unwrap();
    assert_eq!(bridge.take_printed(), ["now in 10.0"]);
}

#[test]
fn a_hitbox_strikes_once_a_swing_and_both_sides_hear_it() {
    let source = r#"
import Entity, Hitbox from "game";

module Hero {
    link entity.Struck: struck;
    method struck(Entity what, Hitbox with) {
        print("struck {what.position.x} with {with}");
    }
}

module Goblin {
    link entity.StruckBy: hurt;
    method hurt(Entity attacker, Hitbox with) {
        print("ouch");
    }
}
end
"#;
    let (mut world, hero, goblin) = crate::hitboxes_tests::duel([1.5, 0.0]);
    let mut bridge = Bridge::cas_with_clips(
        source,
        "duel.cas",
        1,
        &[],
        crate::hitboxes_tests::slash_clips(),
    )
    .unwrap();
    bridge.put_on(hero, "Hero");
    bridge.put_on(goblin, "Goblin");
    // 0.8 s: two swings of the looping slash, each on for two frames.
    for tick in 1..=48 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(
        bridge.take_printed(),
        [
            "struck 1.5 with Blade",
            "ouch",
            "struck 1.5 with Blade",
            "ouch"
        ]
    );
}

#[test]
fn game_code_hears_a_character_jump_and_land_and_turns_it_off() {
    use crate::character::Character;
    use crate::colliders::{Collider, NEW_BOX, Shape};
    use crate::input::{Actions, Devices};
    let source = r#"
module Hero {
    int ticks: 0;
    link entity.Jumped: jumped;
    link entity.Landed: landed;
    link entity.HitWall: walled;
    method jumped() {
        print("jumped at {ticks}");
    }
    method landed() {
        print("landed at {ticks} {entity.isOnGround()}");
    }
    method walled() {
        print("wall at {ticks}");
    }
    update {
        ticks +: 1;
        is ticks == 100? then {
            entity.characterOn: false;
            print("on {entity.characterOn}");
        }
    }
}

module Plain {
    update {
        print(entity.characterOn);
    }
}
end
"#;
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    world.get_mut(ground).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [20.0, 1.0],
        offset: [0.0, -0.5],
    }));
    let wall = world.spawn("Wall", Transform::at([-3.0, 0.0]));
    world.get_mut(wall).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [1.0, 4.0],
        offset: [0.0, 2.0],
    }));
    let hero = world.spawn("Hero", Transform::at([0.0, 0.0]));
    let entity = world.get_mut(hero).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.character = Some(Box::new(Character::default()));
    let mut bridge = Bridge::cas(source, "hero.cas", 1, &action_names()).unwrap();
    bridge.put_on(hero, "Hero");
    let actions = Actions::default();
    let mut devices = Devices::default();
    for tick in 1..=120 {
        // Jump on tick 3, then hold left from tick 60 into the wall.
        devices.set("Space", (3..=40).contains(&tick));
        devices.set("A", tick >= 60);
        let frame = devices.sample(&actions);
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    let printed = bridge.take_printed();
    assert!(printed[0].starts_with("jumped at 2"), "{printed:?}");
    assert!(
        printed[1].starts_with("landed at") && printed[1].ends_with("true"),
        "{printed:?}"
    );
    assert!(printed[2].starts_with("wall at"), "{printed:?}");
    assert_eq!(printed[3], "on false", "{printed:?}");
    assert_eq!(printed.len(), 4, "{printed:?}");
    // Turned off, it stays where it stopped.
    let stopped = world.world_transform(hero).unwrap().position;
    let frame = devices.sample(&actions);
    bridge.tick(&mut world, &frame, 121).unwrap();
    assert_eq!(world.world_transform(hero).unwrap().position, stopped);
    // Asked of something with no character, it says how to give it one.
    let plain = world.spawn("Plain", Transform::default());
    bridge.put_on(plain, "Plain");
    let _ = bridge.tick(&mut world, &frame, 122);
    let said = bridge.take_printed().join("\n");
    assert!(said.contains("Plain has no character"), "{said}");
    assert!(said.contains("+ Component › Character"), "{said}");
}

#[test]
fn a_hitbox_always_on_strikes_again_each_round_and_each_time_its_clip_is_played() {
    let source = r#"
import Entity, Hitbox from "game";

module Hero {
    link entity.Struck: struck;
    method struck(Entity what, Hitbox with) {
        print("struck");
    }
}
end
"#;
    // The slash with its blade on every frame: 0.4 s a round.
    let mut clips = crate::hitboxes_tests::slash_clips();
    let file = clips.get_mut("hero").unwrap();
    file.clips[0].hitboxes[0].frames = vec![1, 2, 3, 4];
    let (mut world, hero, _) = crate::hitboxes_tests::duel([1.5, 0.0]);
    let mut bridge = Bridge::cas_with_clips(source, "duel.cas", 1, &[], clips).unwrap();
    bridge.put_on(hero, "Hero");
    // 0.75 s: two rounds started.
    for tick in 1..=45 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(bridge.take_printed(), ["struck", "struck"]);
    // Played again from its start mid-round (a combo's next swing), the
    // blade still on: a new swing.
    let playing = world
        .get_mut(hero)
        .unwrap()
        .look
        .as_mut()
        .unwrap()
        .clips
        .as_mut()
        .unwrap();
    playing.started = 46.0 / 60.0;
    for tick in 46..=49 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(bridge.take_printed(), ["struck"]);
}

#[test]
fn a_character_turned_on_again_in_the_air_cant_jump_there() {
    use crate::character::Character;
    use crate::colliders::{Collider, NEW_BOX, Shape};
    use crate::input::{Actions, Devices};
    let source = r#"
module Hero {
    int ticks: 0;
    link entity.Jumped: jumped;
    method jumped() {
        print("jumped at {ticks}");
    }
    update {
        ticks +: 1;
        is ticks == 5? then {
            entity.characterOn: false;
            entity.position: [0, 6];
            entity.characterOn: true;
        }
    }
}
end
"#;
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    world.get_mut(ground).unwrap().collider = Some(Collider::solid(Shape::Box {
        size: [20.0, 1.0],
        offset: [0.0, -0.5],
    }));
    let hero = world.spawn("Hero", Transform::default());
    let entity = world.get_mut(hero).unwrap();
    entity.collider = Some(Collider::solid(NEW_BOX));
    entity.character = Some(Box::new(Character::default()));
    let mut bridge = Bridge::cas(source, "hero.cas", 1, &action_names()).unwrap();
    bridge.put_on(hero, "Hero");
    let actions = Actions::default();
    let mut devices = Devices::default();
    for tick in 1..=8 {
        // Jump pressed just after it's put up in the air.
        devices.set("Space", tick == 6);
        let frame = devices.sample(&actions);
        bridge.tick(&mut world, &frame, tick).unwrap();
    }
    assert!(bridge.take_printed().is_empty());
}

#[test]
fn an_event_for_something_removed_earlier_in_the_tick_is_dropped() {
    // The hero's strike removes the goblin, before the goblin's own
    // StruckBy would be heard: it's dropped, and the game goes on.
    let source = r#"
import Entity, Hitbox from "game";

module Hero {
    link entity.Struck: struck;
    method struck(Entity what, Hitbox with) {
        what.remove();
        print("cut");
    }
}

module Goblin {
    link entity.StruckBy: hurt;
    method hurt(Entity attacker, Hitbox with) {
        print("ouch");
    }
}
end
"#;
    let (mut world, hero, goblin) = crate::hitboxes_tests::duel([1.5, 0.0]);
    let mut bridge = Bridge::cas_with_clips(
        source,
        "duel.cas",
        1,
        &[],
        crate::hitboxes_tests::slash_clips(),
    )
    .unwrap();
    bridge.put_on(hero, "Hero");
    bridge.put_on(goblin, "Goblin");
    for tick in 1..=24 {
        bridge
            .tick(&mut world, &Frame::default(), tick)
            .unwrap_or_else(|e| panic!("tick {tick}: {e}"));
    }
    assert_eq!(bridge.take_printed(), ["cut"]);
    assert!(world.get(goblin).is_none());
}

#[test]
fn the_entities_game_code_changed_come_back_once_each_in_order() {
    // Moved many times over in a tick, and in any order: each comes back
    // once, in order, as the editor and the grids expect.
    let source = "
        function tick()
            local all = engine.entities()
            for round = 1, 3 do
                for i = #all, 1, -1 do
                    local x, y = engine.position(all[i])
                    engine.set_position(all[i], x + 1, y)
                end
            end
        end
    ";
    let mut world = World::default();
    let ids: Vec<_> = (0..50)
        .map(|n| world.spawn(&format!("Thing {n}"), Transform::at([n as f32, 0.0])))
        .collect();
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    let changed = bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(changed, ids);
    assert_eq!(world.local(ids[7]).unwrap().position, [10.0, 0.0]);
}

#[test]
fn an_entity_removed_or_its_slot_reused_is_never_reached_by_an_old_number() {
    // Game code keeps an entity's number; the entity goes and another takes
    // its slot. The old number reaches nothing: the newcomer isn't moved.
    let source = "
        local kept
        function tick()
            if kept == nil then
                kept = engine.find(\"First\")
            else
                engine.set_position(kept, 5, 5)
            end
        end
    ";
    let mut world = World::default();
    let first = world.spawn("First", Transform::default());
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    world.despawn(first);
    let reused = world.spawn("Reused", Transform::default());
    assert_eq!(reused.slot(), first.slot());
    let changed = bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    assert!(changed.is_empty(), "{changed:?}");
    assert_eq!(world.local(reused).unwrap().position, [0.0, 0.0]);
}

#[test]
fn game_code_hears_the_mouse_on_game_things_and_screen_buttons() {
    let source = r#"
import Entity, BuyPressed from "game";

module Coin {
    link entity.PointerEntered: over;
    link entity.PointerLeft: off;
    link entity.Clicked: clicked;
    link entity.DragStarted: dragging;
    link entity.DragEnded: dropped;
    method over() { print("over"); }
    method off() { print("off"); }
    method clicked() { print("clicked"); }
    method dragging() { print("dragging"); }
    method dropped() { print("dropped"); }
}

module Shop {
    link BuyPressed: buy;
    method buy(int item, string words) {
        print("bought {item} {words}");
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        screens: vec![("Shop".into(), vec!["Buy".into()])],
        screen_events: vec!["BuyPressed".into(), "BuyPressed".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "mouse.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let (mut world, _, coin) = {
        use crate::colliders::{Collider, NEW_BOX};
        let mut world = World::default();
        let coin = world.spawn("Coin", Transform::at([5.0, 2.0]));
        world.get_mut(coin).unwrap().collider = Some(Collider::solid(NEW_BOX));
        (world, (), coin)
    };
    bridge.put_on(coin, "Coin");
    let shop = world.spawn("Shop", Transform::at([0.0, 0.0]));
    bridge.put_on(shop, "Shop");
    let at = |p: [f32; 2], held: bool, pressed: bool, released: bool| {
        let mut frame = Frame::default();
        frame.pointer = Some(p);
        frame.button = crate::input::ActionState {
            held,
            pressed,
            released,
            axis: [0.0, 0.0],
        };
        frame
    };
    let frames = [
        at([9.0, 2.5], false, false, false),
        at([5.0, 2.5], false, false, false),
        at([5.0, 2.5], false, true, true),
        at([5.0, 2.5], true, true, false),
        at([6.0, 2.5], true, false, false),
        at([9.0, 2.5], false, false, true),
    ];
    for (tick, frame) in frames.iter().enumerate() {
        bridge.tick(&mut world, frame, tick as u64 + 1).unwrap();
    }
    assert_eq!(
        bridge.take_printed(),
        // Dragged off it in one tick: off it, then the drag starting.
        ["over", "clicked", "off", "dragging", "dropped"]
    );
    // On a screen's part, the coin under it isn't pointed at; a button
    // pressed is heard by every link to its event.
    let mut frame = at([5.0, 2.5], false, false, false);
    frame.on_screen = true;
    frame.pressed = vec![crate::input::Pressed {
        heard: "BuyPressed".into(),
        item: 1,
        words: "Buy Shield".into(),
    }];
    bridge.tick(&mut world, &frame, 7).unwrap();
    assert_eq!(bridge.take_printed(), ["bought 1 Buy Shield"]);
}

#[test]
fn the_mouse_example_in_the_docs_drags_a_card() {
    let source = r#"
import Input from "game";

module Card {
    bool held: false;
    link entity.DragStarted: pickUp;
    link entity.DragEnded: drop;
    method pickUp() { held: true; }
    method drop() { held: false; }
    update {
        is held? then { entity.position: Input.pointer(); }
    }
}
end
"#;
    let docs = include_str!("../../../docs/game-code.md").replace("\r\n", "\n");
    assert!(
        docs.contains(source.trim_start().trim_end_matches("end\n")),
        "the docs show this example"
    );
    use crate::colliders::{Collider, NEW_BOX};
    let mut world = World::default();
    let card = world.spawn("Card", Transform::at([5.0, 2.0]));
    world.get_mut(card).unwrap().collider = Some(Collider::solid(NEW_BOX));
    let mut bridge = Bridge::cas(source, "card.cas", 1, &[]).unwrap();
    bridge.put_on(card, "Card");
    let at = |p: [f32; 2], held: bool, pressed: bool, released: bool| {
        let mut frame = Frame::default();
        frame.pointer = Some(p);
        frame.button = crate::input::ActionState {
            held,
            pressed,
            released,
            axis: [0.0, 0.0],
        };
        frame
    };
    bridge
        .tick(&mut world, &at([5.0, 2.5], true, true, false), 1)
        .unwrap();
    bridge
        .tick(&mut world, &at([7.0, 3.0], true, false, false), 2)
        .unwrap();
    bridge
        .tick(&mut world, &at([8.0, 4.0], false, false, true), 3)
        .unwrap();
    // Carried to where the mouse was while held, and left there once let go.
    let placed = world.world_transform(card).unwrap().position;
    assert_eq!(placed, [7.0, 3.0]);
}

#[test]
fn game_code_tweens_a_screen_part_s_look() {
    let source = r#"
import Screens, ScreenPart, ScreenLook from "game";

single module Shop {
    ScreenLook box: nothing;
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            box: Screens.look(ScreenPart.Shop.Box);
            tween box.fade: 0 over 0.5;
            tween box.offset: [0, -20] over 0.5;
            box.scale: 2;
        }
        is ticks == 16? then {
            print("{box.fade} {box.offset.y} {box.scale}");
        }
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        screens: vec![("Shop".into(), vec!["Box".into()])],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "shop.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut world = World::default();
    for tick in 1..=40 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    // Halfway after a quarter second.
    assert_eq!(bridge.take_printed(), ["0.5 -10.0 2.0"]);
    let look = bridge.screen_state().looks["Shop.Box"];
    assert_eq!(look.fade, 0.0);
    assert_eq!(look.offset, [0.0, -20.0]);
    assert_eq!(look.scale, 2.0);
}

#[test]
fn the_screen_look_example_in_the_docs_slides_a_box_in() {
    let example = r#"import Screens, ScreenPart, ScreenLook from "game";

export single module Messages {
    ScreenLook box: nothing;
    method open() {
        box: Screens.look(ScreenPart.Talk.Box);
        Screens.showPart(ScreenPart.Talk.Box);
        box.fade: 0;
        box.offset: [0, 20];
        tween box.fade: 1 over 0.25;               -- fades in
        tween box.offset: [0, 0] over 0.25 ease Ease.Out;  -- rising into place
    }
}
"#;
    let docs = include_str!("../../../docs/game-code.md").replace("\r\n", "\n");
    assert!(docs.contains(example), "the docs show this example");
    let source = format!(
        "{example}\nsingle module Start {{\n    int ticks: 0;\n    update {{\n        ticks +: 1;\n        is ticks == 1? then {{ Messages.open(); }}\n    }}\n}}\nend\n"
    );
    let names = Names {
        in_3d: false,
        screens: vec![("Talk".into(), vec!["Box".into()])],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        &source,
        "talk.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut world = World::default();
    for tick in 1..=30 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    let state = bridge.screen_state();
    assert!(state.parts["Talk.Box"]);
    assert_eq!(state.looks["Talk.Box"].fade, 1.0);
    assert_eq!(state.looks["Talk.Box"].offset, [0.0, 0.0]);
}

#[test]
fn holding_the_game_stills_what_doesn_t_keep_running() {
    let source = r#"
import World, Entity from "game";

module Walker {
    int steps: 0;
    init {
        every 0.5 {
            steps +: 1;
        }
    }
    update {
        entity.position +: [1, 0] * delta;
    }
}

single module Talk {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            World.hold("Talk");
            World.hold("Menu");
            print("held {World.isHeld()}");
        }
        is ticks == 31? then {
            World.release("Menu");
            print("still held {World.isHeld()}");
        }
        is ticks == 61? then {
            World.release("Talk");
            print("held {World.isHeld()}");
        }
    }
}
end
"#;
    let mut world = World::default();
    let walker = world.spawn("Walker", Transform::at([0.0, 0.0]));
    let speaker = world.spawn("Speaker", Transform::at([0.0, 5.0]));
    world.get_mut(speaker).unwrap().keeps_running = true;
    // Both play a clip: the walker's stands on its frame while held.
    for id in [walker, speaker] {
        world.get_mut(id).unwrap().look = Some(Look {
            clips: Some(crate::clips::Playing::new("walker", "Walk")),
            ..Look::new("")
        });
    }
    // A child of what keeps running keeps running too.
    let hand = world.spawn_child(speaker, "Hand", Transform::at([0.0, 0.0]));
    let mut bridge = Bridge::cas(source, "talk.cas", 1, &[]).unwrap();
    bridge.put_on(walker, "Walker");
    bridge.put_on(speaker, "Walker");
    bridge.put_on(hand, "Walker");
    for tick in 1..=120 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(
        bridge.take_printed(),
        ["held true", "still held true", "held false"]
    );
    assert!(!bridge.is_held());
    let x = |id| {
        world
            .get(id)
            .map(|_| world.world_transform(id).unwrap().position[0])
    };
    // Held from the tick after the hold to the tick the last let go, the
    // walker walked the first tick and the last 59: a second of the two.
    // The speaker and its hand walked all two seconds.
    let walked = x(walker).unwrap();
    assert!((walked - 1.0).abs() < 1e-4, "{walked}");
    assert!((x(speaker).unwrap() - 2.0).abs() < 1e-4);
    // The walker's clip started a second later, as it stood a second;
    // the speaker's never moved.
    let started = |id| {
        world
            .get(id)
            .unwrap()
            .look
            .as_ref()
            .unwrap()
            .clips
            .as_ref()
            .unwrap()
            .started
    };
    assert!((started(walker) - 1.0).abs() < 1e-9, "{}", started(walker));
    assert_eq!(started(speaker), 0.0);
    // The hand's own walk, beside the speaker's.
    assert!((x(hand).unwrap() - x(speaker).unwrap() - 2.0).abs() < 1e-4);
}

#[test]
fn a_screen_text_types_out_on_the_ticks_and_says_when_it_s_done() {
    use crate::screens::{Element, Screen, Shows};
    let source = r#"
import Screens, ScreenPart, TypingFinished from "game";

single module Talk {
    int ticks: 0;
    link TypingFinished: finished;
    method finished(ScreenPart part) {
        print("finished {part} at {ticks}");
    }
    update {
        ticks +: 1;
        is ticks == 30? then {
            Screens.setText(ScreenPart.Talk.Line, "Bye[pause 0.5]!");
        }
        is ticks == 40? then {
            print("typing {Screens.isTyping(ScreenPart.Talk.Line)}");
            Screens.finishTyping(ScreenPart.Talk.Line);
        }
    }
}
end
"#;
    let mut line = Element::text("Line");
    if let Shows::Text {
        words,
        typing,
        typing_sound,
        ..
    } = &mut line.shows
    {
        *words = "Hi you".to_string();
        *typing = 20.0;
        *typing_sound = "Tick".to_string();
    }
    let screen = Screen {
        design: None,
        stays: false,
        keys: crate::screens::Keys::WhileHeld,
        style: Default::default(),
        steps: false,
        player: Default::default(),
        elements: vec![line],
    };
    let names = Names {
        in_3d: false,
        screens: vec![("Talk".into(), vec!["Line".into()])],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "talk.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.set_screens(&[("Talk".to_string(), screen)]);
    bridge.show_screens(&["Talk".to_string()]);
    let mut world = World::default();
    let shown = |bridge: &Bridge| bridge.screen_state().typing["Talk.Line"].shown;
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    // The first letter at once, then one every three ticks (20 a second).
    assert_eq!(shown(&bridge), 1);
    for tick in 2..=7 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(shown(&bridge), 3);
    // Its sound on each tick a letter came out, but for the space.
    let ticks = bridge
        .take_sounds()
        .iter()
        .filter(|s| matches!(s, SoundAsk::Play { sound, .. } if sound == "Tick"))
        .count();
    assert_eq!(ticks, 2);
    for tick in 8..=60 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    // Six letters take 15 ticks after the first; new words start again,
    // and finishing early finishes at once, heard the next tick.
    assert_eq!(
        bridge.take_printed(),
        [
            "finished Talk.Line at 15",
            "typing true",
            "finished Talk.Line at 40"
        ]
    );
    let typing = &bridge.screen_state().typing["Talk.Line"];
    assert_eq!((typing.shown, typing.total, typing.done), (4, 4, true));
}

#[test]
fn typing_counts_letters_pauses_and_pictures() {
    use crate::screens::typed;
    // At 10 a second: a letter at once, another each tenth.
    assert_eq!(typed("abc", 10.0, 0.0), (1, 3));
    assert_eq!(typed("abc", 10.0, 0.1), (2, 3));
    assert_eq!(typed("abc", 10.0, 5.0), (3, 3));
    // A pause before the second letter puts it, and all after, later.
    assert_eq!(typed("a[pause 1]bc", 10.0, 0.5), (1, 3));
    assert_eq!(typed("a[pause 1]bc", 10.0, 1.1), (2, 3));
    // A picture is one letter; markup none.
    assert_eq!(typed("[b]a[/b][icon=Coin]", 10.0, 0.1), (2, 2));
    // No speed, or one that isn't a number: all at once.
    assert_eq!(typed("abc", 0.0, 0.0), (3, 3));
    assert_eq!(typed("abc", f32::NAN, 0.0), (3, 3));
    assert_eq!(typed("", 10.0, 0.0), (0, 0));
}

#[test]
fn game_code_reads_lines_in_the_player_s_language() {
    use crate::lines::{Lines, Translations};
    let source = r#"
import Language, Text, Lang from "game";

single module Shop {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print(Language.text(Text.Shop.Welcome, ["name": "Mira", "gold": 5]));
            print("{Language.current()}");
            Language.use(Lang.Nb);
            print(Language.text(Text.Shop.Welcome, ["name": "Mira", "gold": 5]));
            print(Language.text(Text.Shop.Bye));
            print("{Language.current()}");
        }
    }
}
end
"#;
    let lines = |pairs: &[(&str, &str)]| {
        Lines(
            pairs
                .iter()
                .map(|(k, w)| (k.to_string(), w.to_string()))
                .collect(),
        )
    };
    let translations = Translations {
        languages: vec![
            (
                "en".into(),
                lines(&[
                    ("Shop.Welcome", "Welcome, {name}! {gold} gold."),
                    ("Shop.Bye", "Bye!"),
                ]),
            ),
            (
                "nb".into(),
                lines(&[("Shop.Welcome", "Velkommen, {name}!")]),
            ),
        ],
    };
    let names = Names {
        in_3d: false,
        text_keys: vec!["Shop.Welcome".into(), "Shop.Bye".into()],
        languages: vec!["en".into(), "nb".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "shop.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.set_translations(translations);
    let mut world = World::default();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(
        bridge.take_printed(),
        [
            "Welcome, Mira! 5 gold.",
            "En",
            "Velkommen, Mira!",
            // Not in Norsk yet: the main language's.
            "Bye!",
            "Nb"
        ]
    );
    assert_eq!(bridge.language(), "nb");
}

#[test]
fn a_misspelt_line_is_a_mistake_before_the_game_runs() {
    let source = r#"
import Language, Text from "game";

single module Shop {
    update {
        print(Language.text(Text.Shop.Welcom));
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        text_keys: vec!["Shop.Welcome".into()],
        languages: vec!["en".into()],
        ..Names::default()
    };
    let made = Bridge::cas_with_tables(
        source,
        "shop.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    );
    let Err(why) = made else {
        panic!("a misspelt line ran");
    };
    assert!(why.0.contains("Welcom"), "{}", why.0);
}

#[test]
fn a_warning_from_game_code_is_told_from_a_problem_and_stops_nothing() {
    let source = "data Item {\n    string name;\n    int price;\n}\n\nmodule Shop {\n    update {\n        Item broken: Json.read('\\{\"name\": \"lamp\", \"price\": \"ten\"\\}');\n        print(\"still going\");\n    }\n}\nend\n";
    let mut world = world_with(&["Slime"]);
    let slime = world.iter().next().unwrap().0;
    let mut bridge = Bridge::cas(source, "shop.cas", 1, &action_names()).unwrap();
    bridge.put_on(slime, "Shop");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let said = bridge.take_said();
    let warning = said
        .iter()
        .find(|(s, _)| *s == Said::Warning)
        .unwrap_or_else(|| panic!("{said:?}"));
    assert!(
        warning.1.starts_with("shop.cas:8: Json.read gave nothing"),
        "{said:?}"
    );
    assert!(said.contains(&(Said::Printed, "still going".to_string())));
    assert!(said.iter().all(|(s, _)| *s != Said::Problem), "{said:?}");
}

#[test]
fn a_sound_added_while_playing_is_known_to_new_code() {
    let before =
        "import Sound, SoundFile from \"game\";\nmodule Gun {\n    update {\n    }\n}\nend\n";
    let mut bridge = Bridge::cas(before, "gun.cas", 1, &[]).unwrap();
    let mut world = World::default();
    let gun = world.spawn("Gun", Transform::default());
    bridge.put_on(gun, "Gun");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let after = before.replace(
        "update {\n",
        "update {\n        Sound.play(SoundFile.Shot);\n",
    );
    // Without the new names the code is refused, as before.
    assert!(matches!(
        bridge.reload(&after, "gun.cas", &[]).unwrap(),
        Reloaded::Mistakes { .. }
    ));
    let names = Names {
        in_3d: false,
        sounds: vec!["Shot".into()],
        ..Names::default()
    };
    assert!(bridge.take_new_names(&names, &[]));
    assert!(
        !bridge.take_new_names(&names, &[]),
        "nothing new the second time"
    );
    assert!(matches!(
        bridge.reload(&after, "gun.cas", &[]).unwrap(),
        Reloaded::In { .. }
    ));
    let _ = bridge.tick(&mut world, &Frame::default(), 2);
    assert_eq!(bridge.take_sounds().len(), 1);
}

#[test]
fn game_code_reads_and_sets_how_an_entity_is_drawn() {
    let source = r#"
import DrawLayer from "game";

module Mover {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("{entity.drawLayer} {entity.drawOrder} {entity.sortPoint}");
            entity.drawLayer: DrawLayer.Foreground;
            entity.drawOrder: 4;
            entity.sortPoint: 1.5;
        }
        is ticks == 2? then {
            print("{entity.drawLayer} {entity.drawOrder} {entity.sortPoint}");
            entity.drawLayer: nothing;
            entity.drawOrder: 0;
            entity.sortPoint: 0;
        }
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        draw_layers: vec!["Background".into(), "Default".into(), "Foreground".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "mover.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    let mut world = World::default();
    let id = world.spawn("Rock", Transform::default());
    bridge.put_on(id, "Mover");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let draw = world.get(id).unwrap().draw.clone().unwrap();
    assert_eq!(
        (draw.layer.as_deref(), draw.order, draw.sort_point),
        (Some("Foreground"), 4, 1.5)
    );
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    assert!(world.get(id).unwrap().draw.is_none(), "back to how it was");
    let printed = bridge.take_printed();
    assert_eq!(printed[0], " 0 0.0", "nothing, as Cas prints it");
    assert!(
        printed[1].contains("Foreground") && printed[1].contains("4 1.5"),
        "{printed:?}"
    );
}

#[test]
fn a_mistake_cas_gives_no_line_is_placed_by_its_file_alone() {
    assert_eq!(file_and_line("player.cas", 4), "player.cas, line 4");
    assert_eq!(file_and_line("player.cas", 0), "player.cas");
}

#[test]
fn screens_are_kept_in_the_order_they_were_shown() {
    let mut shown = crate::bridge::ShownScreens::default();
    shown.extend(["Hud".to_string(), "Arena".to_string()]);
    shown.insert("Pause".to_string());
    shown.insert("Hud".to_string());
    assert_eq!(
        shown.iter().map(String::as_str).collect::<Vec<_>>(),
        ["Hud", "Arena", "Pause"],
        "the level's own in order, then code's, each once"
    );
    shown.remove("Arena");
    assert_eq!(shown.place("Pause"), Some(1));
    assert!(!shown.contains("Arena"));
}

#[test]
fn a_module_s_state_is_read_live() {
    let source = r#"
state Phase = [Patrol, Chase];

module Guard {
    state: Phase.Patrol;
    update Patrol {
        state: Phase.Chase;
    }
}
end
"#;
    let mut bridge = Bridge::cas(source, "guard.cas", 1, &[]).unwrap();
    let mut world = World::default();
    let guard = world.spawn("Guard", Transform::default());
    bridge.put_on(guard, "Guard");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    assert_eq!(
        bridge.live_modules(guard, &mut world)[0].state,
        Some(CodeValue::Option {
            state: "Phase".into(),
            option: "Chase".into()
        })
    );
}

#[test]
fn code_finds_a_cell_s_middle_the_cells_size_and_the_painted_cells() {
    let source = r#"import Entity from "game";

module Map {
    update {
        print("middle {entity.cellMiddle([1, 0])} size {entity.cellSize()}");
        loop (Vector2 cell in entity.paintedCells()) {
            print("cell {cell}");
        }
    }
}

module Plain {
    update {
        print(entity.paintedCells());
    }
}
end
"#;
    let (mut world, ground) = garden();
    let mut bridge = Bridge::cas(source, "map.cas", 1, &action_names()).unwrap();
    bridge.put_on(ground, "Map");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let printed = bridge.take_printed();
    // Cells a unit each from [2, 0]: cell [1, 0]'s middle is [3.5, 0.5].
    assert_eq!(
        printed[0], "middle [3.5, 0.5] size [1.0, 1.0]",
        "{printed:?}"
    );
    assert_eq!(&printed[1..], ["cell [0.0, 0.0]", "cell [1.0, 0.0]"]);
    let plain = world.spawn("Plain", Transform::default());
    bridge.put_on(plain, "Plain");
    let _ = bridge.tick(&mut world, &Frame::default(), 2);
    let said = bridge.take_printed().join("\n");
    assert!(said.contains("Plain has no tile map"), "{said}");
}

#[test]
fn game_code_stretches_a_look_and_hears_why_not() {
    let source = r#"
module Bar {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            entity.stretch: [0.5, 1];
            print("stretch {entity.stretch}");
        }
        is ticks == 2? then {
            entity.stretch: [-1, 1];
        }
    }
}
end
"#;
    let mut world = World::default();
    let bar = world.spawn("Bar", Transform::default());
    world.get_mut(bar).unwrap().look = Some(crate::world::Look::new("bar"));
    let mut bridge = Bridge::cas(source, "bar.cas", 1, &[]).unwrap();
    bridge.put_on(bar, "Bar");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed(), ["stretch [0.5, 1.0]"]);
    assert_eq!(
        world.get(bar).unwrap().look.as_ref().unwrap().stretch,
        [0.5, 1.0]
    );
    let _ = bridge.tick(&mut world, &Frame::default(), 2);
    let said = bridge.take_printed().join("\n");
    assert!(said.contains("entity.stretch takes"), "{said}");
    assert_eq!(
        world.get(bar).unwrap().look.as_ref().unwrap().stretch,
        [0.5, 1.0]
    );
}

#[test]
fn between_ticks_a_field_holding_an_entity_names_it_and_single_modules_are_read_by_name() {
    let source = r#"
import Entity from "game";

module Guard {
    Entity target: nothing;
    update {
        is target == nothing? then {
            target: entity;
        }
    }
}

single module Game {
    int money: 40;
}
end
"#;
    let mut bridge = Bridge::cas(source, "guard.cas", 1, &[]).unwrap();
    let mut world = World::default();
    let guard = world.spawn("Guard", Transform::default());
    bridge.put_on(guard, "Guard");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    // Read between ticks, as the editor does: the entity it holds (itself)
    // is there, by its number, not "nothing".
    let live = bridge.live_modules(guard, &mut world);
    let target = live[0].fields.iter().find(|f| f.name == "target").unwrap();
    let CodeValue::StandIn {
        module,
        handle: Some(handle),
        ..
    } = &target.value
    else {
        panic!("the guard itself, not {:?}", target.value);
    };
    assert_eq!(module, "Entity");
    assert_eq!(Bridge::entity_of(&world, handle), Some(guard));
    assert!(world.get(guard).is_some(), "the world is given back");
    // The whole game's code, by name: read and changed.
    let singles = bridge.live_singles(&["Game".to_string(), "Shop".to_string()], &mut world);
    assert_eq!(singles.len(), 1);
    assert_eq!(singles[0].name, "Game");
    bridge
        .set_single_field("Game", "money", &CodeValue::Int(250), &mut world)
        .unwrap();
    let money = bridge.live_singles(&["Game".to_string(), "Shop".to_string()], &mut world)[0]
        .fields
        .iter()
        .find(|f| f.name == "money")
        .unwrap()
        .value
        .clone();
    assert_eq!(money, CodeValue::Int(250));
    assert!(
        bridge
            .set_single_field("Shop", "money", &CodeValue::Int(1), &mut world)
            .is_err()
    );
}

#[test]
fn game_code_asks_a_cell_s_tile_about_its_tag() {
    let source = "import Tag from \"game\";\n\nmodule Asker {\n    update {\n        \
                  print(entity.tileHasTag([0, 0], Tag.Farmable));\n        \
                  print(entity.tileHasTag([1, 0], Tag.Farmable));\n        \
                  print(entity.tileHasTag([9, 9], Tag.Farmable));\n    }\n}\nend\n";
    let (mut world, ground) = garden();
    let map = world.get_mut(ground).unwrap().tiles.as_deref_mut().unwrap();
    map.tiles = std::sync::Arc::new(vec![crate::tiles::Tile {
        plays: crate::tiles::Plays::Loop,
        random_start: false,
        folder: String::new(),
        pivot: None,
        one_way: false,
        others: Vec::new(),
        kept_off: false,
        stops_light: false,
        round: None,
        labels: Vec::new(),
        asset: None,
        part: None,
        outline: Vec::new(),
        random: Vec::new(),
        weight: 1,
        stands: 0,
        frames: Vec::new(),
        speed: crate::tiles::FRAME_SPEED,
        joins: String::new(),
        sides: 0,
        name: "Soil".into(),
        picture: "tiles".into(),
        at: [0, 0],
        solid: false,
        material: String::new(),
        strength: 0.0,
        tag: "Farmable".into(),
    }]);
    map.set((0, 0), Some("Soil"));
    let names = Names {
        in_3d: false,
        tags: vec!["Farmable".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "asker.cas",
        1,
        &action_names(),
        BTreeMap::new(),
        &["Grass".to_string(), "Soil".to_string()],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(ground, "Asker");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed(), ["true", "false", "false"]);
}

#[test]
fn game_code_reads_and_sets_a_cell_s_values() {
    let source = "import CellFlag, CellNumber, CellWord from \"game\";\n\nmodule Farmer {\n    update {\n        \
                  print(entity.cellFlag([0, 0], CellFlag.Tilled));\n        \
                  entity.setCellFlag([0, 0], CellFlag.Tilled, true);\n        \
                  entity.setCellNumber([0, 0], CellNumber.Days, entity.cellNumber([0, 0], CellNumber.Days) + 1);\n        \
                  entity.setCellWord([0, 0], CellWord.Crop, \"Parsnip\");\n        \
                  print(entity.cellFlag([0, 0], CellFlag.Tilled));\n        \
                  print(entity.cellWord([0, 0], CellWord.Crop));\n    }\n}\nend\n";
    use crate::tiles::{CellValue, ValueKind};
    let (mut world, ground) = garden();
    let names = Names {
        in_3d: false,
        cell_values: vec![
            ("Tilled".into(), ValueKind::YesNo),
            ("Days".into(), ValueKind::Number),
            ("Crop".into(), ValueKind::Words),
        ],
        ..Names::default()
    };
    let text = library_tagged(&[], &ClipNames::default(), &[], &names);
    assert!(text.contains("export state CellFlag = [Tilled];"), "{text}");
    let mut bridge = Bridge::cas_with_tables(
        source,
        "farmer.cas",
        1,
        &action_names(),
        BTreeMap::new(),
        &["Grass".to_string()],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.put_on(ground, "Farmer");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    assert_eq!(
        bridge.take_printed(),
        ["false", "true", "Parsnip", "true", "true", "Parsnip"]
    );
    let map = world.get(ground).unwrap().tiles.as_deref().unwrap();
    assert_eq!(map.value((0, 0), "Days"), Some(&CellValue::Number(2.0)));
    // Saved with the level and read back.
    let back = crate::level::read(&crate::level::write(&world)).unwrap();
    let (_, entity) = back.iter().next().unwrap();
    let map = entity.tiles.as_deref().unwrap();
    assert_eq!(
        map.value((0, 0), "Crop"),
        Some(&CellValue::Words("Parsnip".into()))
    );
    assert_eq!(map.value((0, 0), "Tilled"), Some(&CellValue::Yes(true)));
}

#[test]
fn input_vector_makes_a_direction_from_four_actions_never_faster_on_a_slant() {
    let source = r#"
import Input, Action from "game";

module Walker {
    update {
        Vector2 way: Input.vector(Action.Left, Action.Right, Action.Up, Action.Down);
        print(way.length() > 0.999 && way.length() < 1.001, way.x > 0, way.y > 0);
    }
}
end
"#;
    let words = |list: &[&str]| list.iter().map(|s| (*s).to_string()).collect();
    let mut actions = Actions::default();
    for (name, key) in [("Left", "A"), ("Right", "D"), ("Up", "W"), ("Down", "S")] {
        actions.0.insert(
            name.to_string(),
            crate::input::Action::Button(words(&[key])),
        );
    }
    let names: Vec<String> = actions.0.keys().cloned().collect();
    let mut world = world_with(&["Hero"]);
    let hero = world.iter().next().unwrap().0;
    let mut bridge = Bridge::cas(source, "walker.cas", 1, &names).unwrap();
    bridge.put_on(hero, "Walker");
    let mut devices = Devices::default();
    devices.set("D", true);
    devices.set("W", true);
    let frame = devices.sample(&actions);
    bridge.tick(&mut world, &frame, 1).unwrap();
    assert_eq!(
        bridge.take_printed(),
        vec!["true true true"],
        "up and right, length 1"
    );
    devices.set("W", false);
    let frame = devices.sample(&actions);
    bridge.tick(&mut world, &frame, 2).unwrap();
    assert_eq!(
        bridge.take_printed(),
        vec!["true true false"],
        "right alone"
    );
    let misspelt = "import Input, Action from \"game\";\nVector2 v: Input.vector(Action.Lfet, Action.Right, Action.Up, Action.Down);\nend\n";
    assert!(
        Bridge::cas(misspelt, "m.cas", 1, &names).is_err(),
        "a misspelt action is a mistake"
    );
}

/// A game whose gun, `source`'s `Gun`, can make bullets.
fn gun_game(source: &str, bullet: crate::bridge::Thing) -> (Bridge, World) {
    let mut world = World::default();
    let gun = world.spawn("Gun", Transform::default());
    let names = Names {
        in_3d: false,
        things: vec!["Bullet".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "gun.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.set_things(crate::bridge::Things::from([("Bullet".into(), bullet)]));
    bridge.put_on(gun, "Gun");
    (bridge, world)
}

/// A bullet with nothing on it but its module.
fn plain_bullet() -> crate::bridge::Thing {
    let mut world = World::default();
    let top = world.spawn("Bullet", Transform::default());
    crate::bridge::Thing {
        world,
        top: Some(top),
        parts: vec![(top, "Bullet".into(), Vec::new())],
    }
}

#[test]
fn holding_the_game_stills_what_code_made() {
    let source = r#"
import EntityFile, World from "game";

module Bullet {
    int n: 0;
    update {
        n +: 1;
        print("bullet {n}");
    }
}

module Gun {
    init {
        World.make(EntityFile.Bullet, [0, 0]);
    }
}

single module Talk {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 3? then { World.hold("Talk"); }
        is ticks == 6? then { World.release("Talk"); }
    }
}
end
"#;
    let (mut bridge, mut world) = gun_game(source, plain_bullet());
    let mut said = Vec::new();
    for tick in 1..=8 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        said.push(bridge.take_printed().len());
    }
    // Held on ticks 4 to 6, and on again from 7.
    assert_eq!(said[3..], [0, 0, 0, 1, 1], "{said:?}");
}

#[test]
fn a_spent_projectile_whose_exit_never_ends_is_stopped() {
    let source = r#"
import EntityFile, World from "game";

state Light = [On];

module Bullet {
    int n: 0;
    state: Light.On;
    exit On {
        loop { n +: 1; }
    }
}

module Gun {
    init {
        World.make(EntityFile.Bullet, [0, 0]);
    }
}
end
"#;
    let mut bullet = plain_bullet();
    let top = bullet.top.unwrap();
    bullet.world.get_mut(top).unwrap().projectile =
        Some(Box::new(crate::projectiles::Projectile {
            speed: 60.0,
            range: 1.0,
            ..Default::default()
        }));
    let (mut bridge, mut world) = gun_game(source, bullet);
    let mut said = String::new();
    for tick in 1..=4 {
        if let Err(why) = bridge.tick(&mut world, &Frame::default(), tick) {
            said.push_str(&why.to_string());
        }
        said.push_str(&bridge.take_printed().join(" "));
    }
    assert!(said.contains("does a loop never end?"), "{said}");
}

#[test]
fn entities_made_and_removed_give_their_memory_back() {
    let source = r#"
import Entity, EntityFile, World from "game";

module Bullet { int n: 0; }

module Gun {
    update {
        loop (int i in 1..50) {
            Entity made: World.make(EntityFile.Bullet, [0, 0]);
            made.remove();
        }
    }
}
end
"#;
    let (mut bridge, mut world) = gun_game(source, plain_bullet());
    let mut used = |ticks: std::ops::Range<u64>| {
        for tick in ticks {
            bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        }
        bridge.lua.gc_collect().unwrap();
        bridge.lua.gc_collect().unwrap();
        bridge.lua.used_memory()
    };
    let before = used(1..50);
    let after = used(50..250);
    assert!(after < before + 200_000, "{before} grew to {after}");
}

#[test]
fn an_entity_kept_from_the_last_level_is_never_one_of_the_new() {
    let source = r#"
import Entity, World from "game";

module Hero {
    init { Keeper.kept: entity; }
}

single module Keeper {
    Entity kept: nothing;
    update { print("gone {kept == nothing}"); }
}
end
"#;
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::default());
    let mut bridge = Bridge::cas(source, "hero.cas", 1, &[]).unwrap();
    bridge.put_on(hero, "Hero");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed(), ["gone false"]);
    // The new level's first entity has the same number the hero had.
    bridge.leave_level(&world).unwrap();
    let mut next = World::default();
    assert_eq!(next.spawn("Door", Transform::default()), hero);
    bridge.tick(&mut next, &Frame::default(), 2).unwrap();
    assert_eq!(bridge.take_printed(), ["gone true"]);
}

#[test]
fn a_text_in_a_hidden_pop_up_waits_for_it_to_type() {
    use crate::screens::{Element, Screen, Shows};
    let source = r#"
import Screens, ScreenPart from "game";

single module Talk {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 20? then { Screens.showPart(ScreenPart.Talk.Pop); }
    }
}
end
"#;
    let mut line = Element::text("Line");
    line.parent = Some("Pop".into());
    if let Shows::Text { typing, .. } = &mut line.shows {
        *typing = 20.0;
    }
    let screen = Screen {
        elements: vec![Element::popup("Pop"), line],
        ..Screen::default()
    };
    let names = Names {
        in_3d: false,
        screens: vec![("Talk".into(), vec!["Pop".into(), "Line".into()])],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        source,
        "talk.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.set_screens(&[("Talk".to_string(), screen)]);
    bridge.show_screens(&["Talk".to_string()]);
    let mut world = World::default();
    for tick in 1..=20 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        assert!(bridge.screen_state().typing.is_empty(), "tick {tick}");
    }
    bridge.tick(&mut world, &Frame::default(), 21).unwrap();
    assert_eq!(bridge.screen_state().typing["Talk.Line"].shown, 1);
}

#[test]
fn game_code_sends_someone_somewhere_and_hears_them_arrive() {
    let source = r#"
import Entity, World from "game";

module Villager {
    int ticks: 0;
    link entity.Arrived: there;
    method there() {
        print("there at {entity.position.x:0.0}, walking {entity.isWalking()}");
    }
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("no way: {entity.walkTo([50, 0.5])}");
            print("a way: {entity.walkTo([4.5, 0.5], 60)}, walking {entity.isWalking()}");
        }
        is ticks == 10? then {
            entity.walkTo([0.5, 0.5]);
            entity.stopWalking();
            print("stopped at {entity.position.x:0.0}");
        }
    }
}
end
"#;
    let mut world = World::default();
    let ground = world.spawn("Ground", Transform::default());
    let mut map = crate::tiles::TileMap::new("p", [16, 16]);
    for x in 0..8 {
        map.set((x, 0), Some("Grass"));
    }
    world.get_mut(ground).unwrap().tiles = Some(Box::new(map));
    let mira = world.spawn("Mira", Transform::at([0.5, 0.5]));
    let mut bridge = Bridge::cas(source, "main.cas", 1, &[]).unwrap();
    bridge.put_on(mira, "Villager");
    for tick in 1..=2 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    // Kept in a saved game on the way, and never in a level saved by hand.
    let (text, order) = crate::level::write_played(&world, 0.0).unwrap();
    let (back, ids) = crate::level::read_numbered(&text).unwrap();
    let place = order.iter().position(|id| *id == mira).unwrap();
    let walk = back.get(ids[place]).unwrap().walk.as_ref().unwrap();
    assert_eq!(
        (walk.ahead.as_slice(), walk.speed),
        (&[[4.5, 0.5]][..], 60.0)
    );
    assert!(!crate::level::write(&world).contains("walk"));
    for tick in 3..=12 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(
        bridge.take_printed(),
        [
            "no way: false",
            "a way: true, walking true",
            "there at 4.5, walking false",
            "stopped at 4.5",
        ]
    );
}

#[test]
fn a_mine_floor_is_made_by_code_the_same_for_the_same_seed() {
    let source = r#"
import Entity, Tile from "game";

module Floor {
    int number: 3;
    init {
        Random dice: number;
        entity.fillTiles([0, 0], [39, 29], Tile.Rock);
        entity.fillTiles([5, 5], [1, 2], nothing);
        loop 20 {
            entity.setTile([dice.int(1, 38), dice.int(1, 28)], nothing);
        }
    }
}
end
"#;
    let floor = || {
        let mut world = World::default();
        let id = world.spawn("Ground", Transform::default());
        let mut map = crate::tiles::TileMap::new("p", [16, 16]);
        map.set((0, 0), Some("Rock"));
        world.get_mut(id).unwrap().tiles = Some(Box::new(map));
        let tiles = ["Rock".to_string()];
        let mut bridge =
            Bridge::cas_with_tiles(source, "main.cas", 1, &[], BTreeMap::new(), &tiles).unwrap();
        bridge.put_on(id, "Floor");
        bridge.tick(&mut world, &Frame::default(), 1).unwrap();
        assert!(bridge.take_printed().is_empty());
        *world.get(id).unwrap().tiles.clone().unwrap()
    };
    let map = floor();
    assert_eq!(map.get((1, 2)), None);
    assert_eq!(map.get((39, 29)), Some("Rock"));
    let dug = 1200 - 20;
    assert!((dug - 20..dug).contains(&map.len()), "{}", map.len());
    assert!(floor().cells().eq(map.cells()), "the same floor");
}

#[test]
fn game_code_puts_a_light_out_and_changes_it_and_a_level_keeps_it() {
    let source = r#"
module Lantern {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("{entity.lightOn} {entity.lightReach}");
            entity.lightOn: false;
            entity.lightReach: 3;
            entity.lightColour: [0.5, 1, 0.25];
            print("{entity.lightOn} {entity.lightReach} {entity.lightColour.g}");
        }
    }
}

module Plain {
    update { entity.lightOn: true; }
}
end
"#;
    let mut world = World::default();
    let lamp = world.spawn("Lamp", Transform::default());
    world.get_mut(lamp).unwrap().light = Some(Box::default());
    let plain = world.spawn("Stone", Transform::default());
    let mut bridge = Bridge::cas(source, "main.cas", 1, &[]).unwrap();
    bridge.put_on(lamp, "Lantern");
    bridge.put_on(plain, "Plain");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let printed = bridge.take_printed();
    assert_eq!(printed[..2], ["true 5.0", "false 3.0 1.0"], "{printed:?}");
    assert!(
        printed
            .iter()
            .any(|l| l.contains("Stone has none: give it one")),
        "{printed:?}"
    );
    let light = *world.get(lamp).unwrap().light.clone().unwrap();
    assert_eq!(
        (light.on, light.reach, light.colour),
        (false, 3.0, [0.5, 1.0, 0.25])
    );
    let back = crate::level::read(&crate::level::write(&world)).unwrap();
    let kept = back.iter().find(|(_, e)| e.name == "Lamp").unwrap().1;
    assert_eq!(kept.light.as_deref(), Some(&light));
}

#[test]
fn game_code_turns_an_effect_off_and_on_and_a_level_keeps_it() {
    let source = r#"
module Weather {
    update {
        print("{entity.effectOn}");
        entity.effectOn: not entity.effectOn;
    }
}
end
"#;
    let mut world = World::default();
    let rain = world.spawn("Rain", Transform::default());
    world.get_mut(rain).unwrap().effect = Some("e1".to_string());
    let mut bridge = Bridge::cas(source, "main.cas", 1, &[]).unwrap();
    bridge.put_on(rain, "Weather");
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert!(world.get(rain).unwrap().effect_off);
    let back = crate::level::read(&crate::level::write(&world)).unwrap();
    assert!(back.iter().next().unwrap().1.effect_off);
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    assert!(!world.get(rain).unwrap().effect_off);
    assert_eq!(bridge.take_printed(), ["true", "false"]);
    world.get_mut(rain).unwrap().effect = None;
    let _ = bridge.tick(&mut world, &Frame::default(), 3);
    assert!(
        bridge
            .take_printed()
            .iter()
            .any(|l| l.contains("+ Component › Effect")),
    );
}

#[test]
fn game_code_shows_everything_in_a_look_a_sheet_has() {
    let source = r#"
import World, Look from "game";
single module Seasons {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then {
            print("{World.look() == nothing}");
            World.setLook(Look.Winter);
            print("{World.look() == Look.Winter}");
        } or {
            World.setLook(nothing);
        }
    }
}
end
"#;
    let names = Names {
        in_3d: false,
        looks: vec!["Winter".to_string()],
        ..Names::default()
    };
    let mut world = World::default();
    let mut bridge = Bridge::cas_with_tables(
        source,
        "main.cas",
        1,
        &[],
        Default::default(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert_eq!(bridge.take_printed(), ["true", "true"]);
    assert_eq!(bridge.look().as_deref(), Some("Winter"));
    bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    assert_eq!(bridge.look(), None);
}

/// A game with a camera, a level called Cave and `module` on an entity.
fn seen_through_a_camera(module: &str) -> (Bridge, World) {
    let source = format!(
        "import Camera, World from \"game\";\n\nmodule Seer {{\n    int ticks: 0;\n    update {{\n        ticks +: 1;\n{module}\n    }}\n}}\nend\n"
    );
    let mut world = world_with(&["Slime"]);
    let slime = world.iter().next().unwrap().0;
    let cam = world.spawn("Camera", Transform::default());
    world.get_mut(cam).unwrap().camera = Some(Box::new(crate::cameras::Camera::default()));
    let mut bridge = Bridge::cas(&source, "seer.cas", 1, &action_names()).unwrap();
    bridge.put_on(slime, "Seer");
    (bridge, world)
}

/// Runs ticks `from` to `to`, moving the camera after each.
fn seen(bridge: &mut Bridge, world: &mut World, from: u64, to: u64) {
    for tick in from..=to {
        bridge.tick(world, &Frame::default(), tick).unwrap();
        let said = bridge.take_printed();
        assert!(said.is_empty(), "{said:?}");
        world.follow_cameras(1.0 / 60.0, [20.0, 11.25], 16.0);
    }
}

#[test]
fn game_code_pans_and_zooms_and_is_told_where_it_looks() {
    let (mut bridge, mut world) = seen_through_a_camera(
        "        is ticks == 1? then {
            Camera.pan([4, 2], 0.5);
            Camera.zoom(2, 0.5);
        }
        is ticks > 40 && not Camera.isMoving() && Camera.position().x == 4? then {
            Camera.panBack(0);
        }",
    );
    seen(&mut bridge, &mut world, 1, 38);
    assert_eq!(world.panned(), Some([4.0, 2.0]));
    assert_eq!(world.zoom(), 2.0);
    seen(&mut bridge, &mut world, 39, 45);
    assert_eq!(world.panned(), Some([0.0, 0.0]));
}

#[test]
fn a_flash_dies_away_and_a_fade_stays_until_it_s_faded_in() {
    let (mut bridge, mut world) = seen_through_a_camera(
        "        is ticks == 1? then {
            Camera.flash(0.5, [1, 0, 0]);
            Camera.fadeOut(0.5);
        }
        is ticks == 60? then {
            Camera.fadeIn(0.5);
        }",
    );
    assert_eq!((bridge.flashing(), bridge.faded()), (None, None));
    seen(&mut bridge, &mut world, 1, 1);
    assert_eq!(bridge.flashing(), Some([1.0, 0.0, 0.0, 1.0]));
    seen(&mut bridge, &mut world, 2, 16);
    let half = bridge.faded().unwrap()[3];
    assert!((half - 0.5).abs() < 0.01, "{half}");
    seen(&mut bridge, &mut world, 17, 59);
    assert_eq!(bridge.flashing(), None);
    assert_eq!(bridge.faded(), Some([0.0, 0.0, 0.0, 1.0]));
    seen(&mut bridge, &mut world, 60, 92);
    assert_eq!(bridge.faded(), None);
}

#[test]
fn a_slow_moment_is_counted_in_the_player_s_time_and_a_freeze_stops_it_all() {
    let (mut bridge, mut world) = seen_through_a_camera(
        "        is ticks == 1? then {
            World.slow(0.25, 0.5);
        }
        is ticks == 2? then {
            World.freeze(0.1);
        }",
    );
    assert_eq!(bridge.speed(), 1.0);
    seen(&mut bridge, &mut world, 1, 1);
    assert_eq!(bridge.speed(), 0.25);
    bridge.time_passed(0.4);
    assert_eq!(bridge.speed(), 0.25);
    bridge.time_passed(0.2);
    assert_eq!(bridge.speed(), 1.0);
    seen(&mut bridge, &mut world, 2, 2);
    assert_eq!(bridge.speed(), 0.0);
    bridge.time_passed(0.11);
    assert_eq!(bridge.speed(), 1.0);
}

#[test]
fn a_level_change_with_a_fade_holds_the_game_goes_when_it_s_dark_and_comes_back() {
    let (mut bridge, mut world) = seen_through_a_camera("");
    bridge
        .lua
        .app_data_mut::<Context>()
        .unwrap()
        .change_level("Cave".into(), 0.25);
    seen(&mut bridge, &mut world, 1, 14);
    assert!(bridge.is_held());
    assert_eq!(bridge.take_level_wanted(), None);
    seen(&mut bridge, &mut world, 15, 16);
    assert_eq!(bridge.take_level_wanted().as_deref(), Some("Cave"));
    assert!(!bridge.is_held());
    bridge.leave_level(&world).unwrap();
    assert!(bridge.faded().unwrap()[3] > 0.9, "still dark as it arrives");
    seen(&mut bridge, &mut world, 17, 34);
    assert_eq!(bridge.faded(), None);
    // A saved game loaded while one fades out: the change is forgotten.
    let ask = |bridge: &mut Bridge| {
        let mut c = bridge.lua.app_data_mut::<Context>().unwrap();
        c.change_level("Cave".into(), 0.25);
    };
    ask(&mut bridge);
    bridge.leave_level(&world).unwrap();
    assert!(!bridge.is_held() && bridge.faded().is_none());
    // One loaded in the dark is seen.
    let mut c = bridge.lua.app_data_mut::<Context>().unwrap();
    c.laid.fade(1.0, 0.0, Some([0.0; 3]));
    drop(c);
    assert!(bridge.faded().is_some());
    let mut loaded = World::default();
    bridge
        .load_game(&world, &mut loaded, &[], &[], [1.0; 3], None)
        .unwrap();
    assert_eq!(bridge.faded(), None);
}

/// A game with a slime, a camera at the start and `moment` called Hit,
/// played on the slime by `call` on the first tick.
fn hit_by(moment: crate::moments::Moment, call: &str) -> (Bridge, World, crate::world::EntityId) {
    let source = format!(
        "import Moment, Moments from \"game\";\n\nmodule Hurt {{\n    init {{\n        {call}\n    }}\n}}\nend\n"
    );
    let mut world = world_with(&["Slime"]);
    let slime = world.iter().next().unwrap().0;
    let cam = world.spawn("Camera", Transform::default());
    world.get_mut(cam).unwrap().camera = Some(Box::new(crate::cameras::Camera::default()));
    let names = Names {
        in_3d: false,
        moments: vec!["Hit".into()],
        look_files: Vec::new(),
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        &source,
        "hurt.cas",
        1,
        &[],
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap();
    bridge.set_moments(vec![("Hit".into(), "k1".into(), moment)]);
    bridge.put_on(slime, "Hurt");
    seen(&mut bridge, &mut world, 1, 1);
    (bridge, world, slime)
}

/// A part of a moment.
fn does(at: f32, lasts: f32, does: crate::moments::Does) -> crate::moments::Part {
    crate::moments::Part { at, lasts, does }
}

#[test]
fn a_moment_on_an_entity_flashes_pushes_and_shakes_and_leaves_it_as_it_was() {
    use crate::moments::{Does, Moment};
    let flash = Does::Flash {
        colour: [1.0, 0.0, 0.0, 1.0],
        whole: false,
    };
    let moment = Moment {
        parts: vec![
            does(0.0, 0.1, flash),
            does(0.0, 0.2, Does::Push { by: 2.0 }),
            does(0.0, 0.2, Does::Squash { by: 0.5 }),
            does(0.0, 0.2, Does::Shake { strength: 0.5 }),
            does(0.0, 0.2, Does::Zoom { by: 0.1 }),
            does(
                0.0,
                0.0,
                Does::Effect {
                    effect: "sparks".into(),
                },
            ),
        ],
        ..Moment::default()
    };
    let call = "Moments.playOn(Moment.Hit, entity, entity.position - [3, 0]);";
    let (mut bridge, mut world, slime) = hit_by(moment, call);
    let from = world.world_transform(slime).unwrap().position;
    seen(&mut bridge, &mut world, 2, 4);
    let felt = world.felt(slime).unwrap();
    assert_eq!(felt.flash, Some([1.0, 0.0, 0.0, 1.0]));
    assert!(felt.stretch[0] > 1.0 && felt.stretch[1] < 1.0);
    assert!(world.zoom() > 1.0);
    assert_ne!(world.looking_at(4), world.panned());
    let asked = bridge.take_effects();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].effect, "sparks");
    seen(&mut bridge, &mut world, 5, 20);
    assert_eq!(world.felt(slime), None);
    assert_eq!(world.zoom(), 1.0);
    assert_eq!(world.looking_at(20), world.panned());
    let to = world.world_transform(slime).unwrap().position;
    assert!(
        (to[0] - from[0] - 2.0).abs() < 1e-3 && to[1] == from[1],
        "{to:?}"
    );
}

#[test]
fn a_moment_s_freeze_takes_the_player_s_time_and_what_follows_it_comes_right_after() {
    use crate::moments::{Does, Moment};
    let moment = Moment {
        parts: vec![
            does(0.0, 0.5, Does::Freeze),
            does(
                0.5,
                0.0,
                Does::Sound {
                    sound: "s1".into(),
                    volume: 1.0,
                },
            ),
        ],
        ..Moment::default()
    };
    let (mut bridge, mut world, _) = hit_by(moment, "Moments.play(Moment.Hit, entity.position);");
    assert_eq!(bridge.speed(), 1.0);
    seen(&mut bridge, &mut world, 2, 2);
    assert_eq!(bridge.speed(), 0.0, "frozen");
    bridge.time_passed(0.51);
    assert_eq!(bridge.speed(), 1.0);
    seen(&mut bridge, &mut world, 3, 3);
    assert_eq!(bridge.take_sounds().len(), 1);
}

#[test]
fn a_freeze_waits_before_slow_motion_and_takes_none_of_it() {
    let (mut bridge, mut world) = seen_through_a_camera(
        "        is ticks == 1? then {
            World.slow(0.25, 0.5);
            World.freeze(0.1);
        }",
    );
    seen(&mut bridge, &mut world, 1, 1);
    assert_eq!(bridge.speed(), 0.0);
    bridge.time_passed(0.15);
    assert_eq!(bridge.speed(), 0.25);
    bridge.time_passed(0.4);
    assert_eq!(bridge.speed(), 0.25);
    bridge.time_passed(0.1);
    assert_eq!(bridge.speed(), 1.0);
}

#[test]
fn a_stronger_hit_freezes_longer_and_still_flashes_and_a_far_one_slows_nothing() {
    use crate::moments::{Does, Moment};
    let flash = Does::Flash {
        colour: [1.0; 4],
        whole: true,
    };
    let strong = Moment {
        strength: 2.0,
        parts: vec![does(0.0, 0.1, Does::Freeze), does(0.0, 0.16, flash)],
        ..Moment::default()
    };
    let play = "Moments.play(Moment.Hit, entity.position);";
    let (mut bridge, mut world, _) = hit_by(strong, play);
    seen(&mut bridge, &mut world, 2, 2);
    assert_eq!(bridge.speed(), 0.0);
    bridge.time_passed(0.15);
    assert_eq!(bridge.speed(), 0.0, "twice as long");
    bridge.time_passed(0.1);
    seen(&mut bridge, &mut world, 3, 3);
    assert!(bridge.flashing().is_some());
    let slow = Moment {
        far: 12.0,
        parts: vec![does(0.0, 0.5, Does::Slow { speed: 0.2 })],
        ..Moment::default()
    };
    let far = "Moments.play(Moment.Hit, [40, 0]);";
    let (mut bridge, mut world, _) = hit_by(slow, far);
    seen(&mut bridge, &mut world, 2, 2);
    assert_eq!(bridge.speed(), 1.0);
}

#[test]
fn very_slow_motion_skips_none_of_its_moment_and_a_push_at_once_pushes() {
    use crate::moments::{Does, Moment};
    let sound = Does::Sound {
        sound: "s1".into(),
        volume: 1.0,
    };
    let moment = Moment {
        parts: vec![
            does(0.0, 0.0, Does::Push { by: 2.0 }),
            does(0.0, 0.1, Does::Slow { speed: 0.01 }),
            does(0.3, 0.0, sound),
        ],
        ..Moment::default()
    };
    let call = "Moments.playOn(Moment.Hit, entity, entity.position - [3, 0]);";
    let (mut bridge, mut world, slime) = hit_by(moment, call);
    let from = world.world_transform(slime).unwrap().position[0];
    seen(&mut bridge, &mut world, 2, 6);
    let to = world.world_transform(slime).unwrap().position[0];
    assert!((to - from - 2.0).abs() < 1e-3, "{from} to {to}");
    assert!(bridge.take_sounds().is_empty(), "too soon");
    seen(&mut bridge, &mut world, 7, 20);
    assert_eq!(bridge.take_sounds().len(), 1);
}

#[test]
fn a_moment_too_far_to_be_felt_shakes_nothing_and_leaving_the_level_ends_it() {
    use crate::moments::{Does, Moment};
    let moment = |far| Moment {
        far,
        parts: vec![does(0.0, 5.0, Does::Shake { strength: 1.0 })],
        ..Moment::default()
    };
    let call = "Moments.play(Moment.Hit, [40, 0]);";
    let (mut bridge, mut world, _) = hit_by(moment(12.0), call);
    seen(&mut bridge, &mut world, 2, 3);
    assert_eq!(world.looking_at(3), world.panned());
    let (mut bridge, mut world, _) = hit_by(moment(0.0), call);
    seen(&mut bridge, &mut world, 2, 3);
    assert_ne!(world.looking_at(3), world.panned());
    bridge.leave_level(&world).unwrap();
    seen(&mut bridge, &mut world, 4, 4);
    assert_eq!(world.looking_at(4), world.panned());
}

#[test]
fn a_player_who_turned_shaking_and_flashes_off_gets_neither() {
    use crate::moments::{Does, Moment};
    let moment = Moment {
        parts: vec![
            does(0.0, 5.0, Does::Shake { strength: 1.0 }),
            does(
                0.0,
                5.0,
                Does::Flash {
                    colour: [1.0; 4],
                    whole: true,
                },
            ),
        ],
        ..Moment::default()
    };
    let play = "Moments.play(Moment.Hit, entity.position);";
    let (mut bridge, mut world, _) = hit_by(moment.clone(), play);
    seen(&mut bridge, &mut world, 2, 3);
    assert!(bridge.flashing().is_some());
    assert_ne!(world.looking_at(3), world.panned());
    let (mut bridge, mut world, _) = hit_by(moment, play);
    {
        let mut c = bridge.lua.app_data_mut::<Context>().unwrap();
        c.settings.shaking = false;
        c.settings.flashes = false;
    }
    seen(&mut bridge, &mut world, 2, 3);
    assert_eq!(bridge.flashing(), None);
    assert_eq!(world.looking_at(3), world.panned());
}

#[test]
fn the_gamepad_rumbles_by_moments_and_code_and_dies_away() {
    use crate::moments::{Does, Moment};
    let moment = Moment {
        parts: vec![does(0.0, 0.5, Does::Rumble { strength: 0.5 })],
        ..Moment::default()
    };
    let play = "Moments.play(Moment.Hit, entity.position);";
    let (mut bridge, mut world, _) = hit_by(moment.clone(), play);
    assert_eq!(bridge.rumble(), 0.0);
    seen(&mut bridge, &mut world, 2, 3);
    let first = bridge.rumble();
    assert!(first > 0.3 && first <= 0.5, "{first}");
    seen(&mut bridge, &mut world, 4, 12);
    assert!(bridge.rumble() > 0.0 && bridge.rumble() < first);
    seen(&mut bridge, &mut world, 13, 60);
    assert_eq!(bridge.rumble(), 0.0, "it's over");
    // Code's own, as strong as can be however much is asked for.
    let code = "import Input from \"game\";\nInput.rumble(3, 0.5);\nInput.rumble(0.5, 0);\nend\n";
    let mut bridge = Bridge::cas(code, "test.cas", 1, &[]).unwrap();
    let mut world = World::default();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    assert!(bridge.rumble() > 0.9, "{}", bridge.rumble());
    for tick in 2..=40 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(bridge.rumble(), 0.0);
    // Never for a player who turned it off.
    let (mut bridge, mut world, _) = hit_by(moment, play);
    bridge
        .lua
        .app_data_mut::<Context>()
        .unwrap()
        .settings
        .rumble = false;
    seen(&mut bridge, &mut world, 2, 3);
    assert_eq!(bridge.rumble(), 0.0);
}

#[test]
fn a_frame_s_moment_is_played_on_its_entity_as_the_frame_comes() {
    use crate::moments::{Does, Moment};
    let (mut world, hero) = walking("Walk");
    let mut clips = walker_clips();
    for file in clips.values_mut() {
        for clip in file.clips.iter_mut().filter(|c| c.name == "Walk") {
            clip.moments.push(crate::clips::FrameMoment {
                frame: 2,
                moment: "k1".into(),
                strength: 1.0,
            });
            clip.events.clear();
        }
    }
    let moment = Moment {
        parts: vec![does(0.0, 0.05, Does::Squash { by: 0.5 })],
        ..Moment::default()
    };
    let mut bridge = Bridge::cas_with_clips("end\n", "test.cas", 1, &[], clips).unwrap();
    bridge.set_moments(vec![("Step".into(), "k1".into(), moment)]);
    let mut felt = Vec::new();
    for tick in 1..=30 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        if world.felt(hero).is_some() {
            felt.push(tick);
        }
    }
    // The frame comes at ticks 6 and 18, and is felt from the next.
    assert!(!felt.contains(&6) && felt.contains(&7), "{felt:?}");
    assert!(!felt.contains(&14) && felt.contains(&19), "{felt:?}");
}

#[test]
fn game_code_turns_a_trail_on_and_a_level_keeps_both_kinds() {
    use crate::trails::{Kind, Trail};
    let source = r#"
module Dash {
    update {
        print("{entity.trailOn}");
        entity.trailOn: not entity.trailOn;
    }
}

module Plain {
    update { entity.trailOn: true; }
}
end
"#;
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::default());
    world.get_mut(hero).unwrap().trail = Some(Box::new(Trail::copies()));
    let sword = world.spawn("Sword", Transform::default());
    let ribbon = Trail::ribbon([[0.0, 0.25], [0.0, 1.5]]);
    world.get_mut(sword).unwrap().trail = Some(Box::new(ribbon.clone()));
    let plain = world.spawn("Stone", Transform::default());
    let mut bridge = Bridge::cas(source, "main.cas", 1, &[]).unwrap();
    bridge.put_on(hero, "Dash");
    bridge.put_on(plain, "Plain");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    let printed = bridge.take_printed();
    assert_eq!(printed[0], "false");
    assert!(
        printed
            .iter()
            .any(|l| l.contains("Stone has none: give it one")),
        "{printed:?}"
    );
    let text = crate::level::write(&world);
    let back = crate::level::read(&text).unwrap();
    let trail = |name: &str| {
        let (_, e) = back.iter().find(|(_, e)| e.name == name).unwrap();
        e.trail.as_deref().cloned()
    };
    let on = Trail {
        on: true,
        ..Trail::copies()
    };
    assert_eq!((trail("Hero"), trail("Sword")), (Some(on), Some(ribbon)));
    assert_eq!(trail("Stone"), None);
    let wild = text.replace("copies = 4", "copies = 400");
    let why = crate::level::read(&wild).unwrap_err().to_string();
    assert!(why.contains("1 to 16 copies"), "{why}");
    assert!(matches!(Trail::copies().kind, Kind::Copies { .. }));
}

#[test]
fn what_code_sets_reads_back_the_same() {
    let source = r#"
import all from "game";
module Mover {
    update {
        entity.position: [7.4, -3.6];
        entity.turn: -33.3;
        entity.size: 1.2;
        print("{entity.position == [7.4, -3.6]} {entity.turn == -33.3} {entity.size == 1.2}");
        print(entity.position);
        entity.position +: [0.1, 0.1];
        print(entity.position);
    }
}
end
"#;
    let mut world = World::default();
    let hero = world.spawn("Hero", Transform::default());
    let mut bridge = Bridge::cas(source, "main.cas", 1, &[]).unwrap();
    bridge.put_on(hero, "Mover");
    let _ = bridge.tick(&mut world, &Frame::default(), 1);
    assert_eq!(
        bridge.take_printed(),
        ["true true true", "[7.4, -3.6]", "[7.5, -3.5]"]
    );
}

#[test]
fn a_number_of_a_few_decimals_reads_as_written_and_any_goes_back_unchanged() {
    use super::context::{degrees, radians, wide};
    for whole in -9000..9000_i32 {
        let written = f64::from(whole) + f64::from(whole.rem_euclid(1000)) / 1000.0;
        let written = (written * 1000.0).round() / 1000.0;
        assert_eq!(wide(written as f32), written);
    }
    let mut seed = 0x9E37_79B9_u32;
    for _ in 0..200_000 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let n = f32::from_bits(seed);
        if n.is_finite() {
            assert_eq!(wide(n) as f32, n);
        }
    }
    for tenth in -7200..7200 {
        let written = f64::from(tenth) / 10.0;
        assert_eq!(degrees(radians(written)), written);
    }
    assert!(wide(f32::NAN).is_nan());
    assert_eq!(wide(f32::INFINITY), f64::INFINITY);
}

/// A hen and its chick roosting, hidden, and shown again by `exit`; the hen
/// takes itself away on its third tick if it `goes`.
fn hens(goes: bool) -> (Bridge, World, crate::world::EntityId) {
    let source = format!(
        r#"import Entity from "game";
state Hour = [Roaming, Roosting];
module Hen {{
    state: Hour.Roosting;
    int n: 0;
    enter Roosting {{ entity.visible: false; }}
    exit Roosting {{
        entity.visible: true;
        print("out, here {{entity != nothing}}");
    }}
    update {{
        n +: 1;
        is {goes} && n == 3? then {{
            entity.remove();
            print("never");
        }}
    }}
}}
end
"#
    );
    let mut world = World::default();
    let hen = world.spawn("Hen", Transform::default());
    let chick = world.spawn_child(hen, "Chick", Transform::default());
    let mut bridge = Bridge::cas(&source, "hens.cas", 1, &[]).unwrap();
    bridge.put_on(hen, "Hen");
    bridge.put_on(chick, "Hen");
    for tick in 1..=2 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert!(world.get(hen).unwrap().hidden);
    (bridge, world, hen)
}

#[test]
fn an_exit_runs_while_its_entity_is_still_there() {
    let out = ["out, here true", "out, here true"];
    let (mut bridge, world, hen) = hens(false);
    bridge.leave_level(&world).unwrap();
    assert_eq!(bridge.take_printed(), out);
    assert!(
        world.get(hen).unwrap().hidden,
        "the level left is as it was"
    );
    // Taken away by its own code, which ends there, its child with it.
    let (mut bridge, mut world, _) = hens(true);
    for tick in 3..=5 {
        bridge.tick(&mut world, &Frame::default(), tick).unwrap();
    }
    assert_eq!(bridge.take_printed(), out);
    assert_eq!(world.iter().count(), 0);
}

#[test]
fn nothing_leaves_its_state_in_a_level_that_waits_or_by_going_along() {
    let visit = |goes: Option<&BTreeSet<crate::world::EntityId>>| {
        let (mut bridge, world, _) = hens(false);
        let mut there = World::default();
        bridge
            .visit(&world, &mut there, &[], &BTreeSet::new(), false, goes)
            .unwrap();
        bridge.take_printed().len()
    };
    assert_eq!(visit(None), 0, "the level waits");
    // Started over, it ends for all but those who go.
    let hen = hens(false).2;
    assert_eq!(visit(Some(&[hen].into())), 1);
}
