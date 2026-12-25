use crate::bridge::{
    Answer, Ask, Bridge, CodeValue, Go, Names, Ran, Reason, Stop, Stopped, when_trouble,
};
use crate::input::Frame;
use crate::world::{Transform, World};
use std::collections::BTreeMap;

const SLIME: &str = r#"
module Slime {
    int hp: 3;
    int ticks: 0;
    update {
        ticks +: 1;
        int before: hp;
        hurt(1);
        print("tick {ticks} hp {hp}");
    }
    method hurt(int much) {
        int left: hp - much;
        hp: left;
        entity.position.x +: 1;
    }
}
end
"#;

/// Game code that can stop, with `module` on an entity.
fn ready(source: &str, module: &str) -> (Box<Bridge>, World) {
    let names = Names {
        stops: true,
        ..Names::default()
    };
    let clips = BTreeMap::new();
    let mut bridge =
        Bridge::cas_with_tables(source, "slime.cas", 1, &[], clips, &[], &names, &[], &[]).unwrap();
    let mut world = World::default();
    let id = world.spawn("Slime", Transform::default());
    bridge.put_on(id, module);
    (Box::new(bridge), world)
}

fn tick(bridge: Box<Bridge>, world: World, n: u64) -> Ran {
    bridge.tick_or_stop(world, Frame::default(), n).unwrap()
}

fn stopped(ran: Ran) -> Stopped {
    match ran {
        Ran::Stopped(stopped) => *stopped,
        Ran::Done(..) => panic!("it didn't stop"),
    }
}

fn done(ran: Ran) -> (Box<Bridge>, World) {
    match ran {
        Ran::Done(end) => {
            end.ran.unwrap();
            (end.bridge, end.world)
        }
        Ran::Stopped(s) => panic!("it stopped: {:?}", s.at.pause),
    }
}

/// Every variable and field seen from call `call`, by name, as text.
fn values(stopped: &Stopped, call: usize) -> BTreeMap<String, String> {
    let call = &stopped.at.calls[call];
    let own = call.variables.iter();
    let own = own.map(|v| (v.name.clone(), v.text.clone()));
    let fields = call.module.iter().flat_map(|m| &m.fields);
    let fields = fields.map(|f| match &f.value {
        CodeValue::Int(n) => (f.name.clone(), n.to_string()),
        other => (f.name.clone(), format!("{other:?}")),
    });
    own.chain(fields).collect()
}

fn lines(lines: &[usize]) -> Vec<Stop> {
    lines.iter().map(|line| when(*line, "")).collect()
}

fn when(line: usize, when: &str) -> Stop {
    Stop {
        file: "slime.cas".into(),
        line,
        when: when.into(),
    }
}

#[test]
fn a_tick_stops_half_way_says_its_values_and_goes_on() {
    let (mut bridge, world) = ready(SLIME, "Slime");
    assert_eq!(bridge.stop_at(&lines(&[13]), false), [Some(13)]);
    let at = stopped(tick(bridge, world, 1));
    assert_eq!(
        (at.at.pause.reason, at.at.pause.frames[0].line),
        (Reason::Breakpoint, 13)
    );
    assert_eq!(at.at.pause.frames.len(), 2, "{:?}", at.at.pause.frames);
    // The editor goes on meanwhile: here, other game code runs its ticks.
    let (mut other, mut elsewhere) = ready(SLIME, "Slime");
    for n in 1..=3 {
        other.tick(&mut elsewhere, &Frame::default(), n).unwrap();
    }
    assert_eq!(other.take_printed().last().unwrap(), "tick 3 hp 0");
    let here = values(&at, 0);
    assert_eq!((here["left"].as_str(), here["much"].as_str()), ("2", "1"));
    assert_eq!(here["hp"], "3", "not changed yet");
    assert_eq!(values(&at, 1)["before"], "3", "the call it came from");
    // A line on, then to the end of the tick.
    let at = stopped(at.go(Go::StepOver).unwrap());
    assert_eq!(
        (at.at.pause.reason, at.at.pause.frames[0].line),
        (Reason::Step, 14)
    );
    assert_eq!(values(&at, 0)["hp"], "2");
    let (mut bridge, world) = done(at.go(Go::Continue).unwrap());
    assert_eq!(bridge.take_printed(), ["tick 1 hp 2"]);
    let (_, slime) = world.iter().next().unwrap();
    assert_eq!(slime.name, "Slime");
    // The next tick stops again, and with no stops, it runs on.
    let at = stopped(tick(bridge, world, 2));
    let (mut bridge, world) = done(at.go(Go::Continue).unwrap());
    bridge.stop_at(&lines(&[]), false);
    let (mut bridge, _) = done(tick(bridge, world, 3));
    assert_eq!(bridge.take_printed(), ["tick 2 hp 1", "tick 3 hp 0"]);
}

#[test]
fn a_mistake_stops_on_its_line_and_the_rest_of_the_tick_still_runs() {
    let source = r#"
module Slime {
    Array(int) found: [];
    update {
        print("before");
        print("{found[4]}");
        print("after");
    }
}
end
"#;
    let (mut bridge, world) = ready(source, "Slime");
    bridge.stop_at(&[], true);
    let at = stopped(tick(bridge, world, 1));
    assert_eq!(
        (at.at.pause.reason, at.at.pause.frames[0].line),
        (Reason::Problem, 6)
    );
    assert!(at.at.pause.message.is_some());
    let Some(Ran::Done(mut end)) = at.go(Go::Continue) else {
        panic!("it goes on");
    };
    let printed = end.bridge.take_printed();
    assert_eq!(printed[0], "before");
    assert!(
        printed.len() == 2 && printed[1].contains("slime.cas:6"),
        "{printed:?}"
    );
}

#[test]
fn stopped_for_good_it_ends_and_a_long_stop_isnt_taken_for_an_endless_loop() {
    let (mut bridge, world) = ready(SLIME, "Slime");
    bridge.stop_at(&lines(&[12, 13, 14]), false);
    drop(stopped(tick(bridge, world, 1)));
    let (mut bridge, world) = ready(SLIME, "Slime");
    bridge.stop_at(&lines(&[13]), false);
    let at = stopped(tick(bridge, world, 1));
    std::thread::sleep(std::time::Duration::from_millis(1200));
    done(at.go(Go::Continue).unwrap());
}

#[test]
fn code_that_never_ends_or_calls_itself_for_ever_is_still_stopped_on_its_own_stack() {
    for body in ["loop (true) { much +: 1; }", "deeper(much + 1);"] {
        let source = format!(
            "module Slime {{\n    update {{ deeper(1); }}\n    method deeper(int much) {{\n        {body}\n    }}\n}}\nend\n"
        );
        let (mut bridge, world) = ready(&source, "Slime");
        bridge.stop_at(&[], true);
        let mut ran = tick(bridge, world, 1);
        while let Ran::Stopped(at) = ran {
            assert_eq!(at.at.pause.reason, Reason::Problem);
            ran = at.go(Go::Continue).unwrap();
        }
    }
}

#[test]
fn a_stop_knows_whose_code_it_is_and_a_value_can_be_tried() {
    let (mut bridge, mut world) = ready(SLIME, "Slime");
    let second = world.spawn("Slime 2", Transform::at([4.0, 0.5]));
    bridge.put_on(second, "Slime");
    bridge.stop_at(&lines(&[13]), false);
    let at = stopped(tick(bridge, world, 1));
    let mut at = stopped(at.go(Go::Continue).unwrap());
    assert_eq!(at.at.calls[0].entity, Some(second));
    let is = |at: &mut Stopped, path: &str| match at.ask(Ask::Look(0, path.into())) {
        Answer::Is(text) => text,
        Answer::Cannot(why) => why,
        other => panic!("{other:?}"),
    };
    assert_eq!(is(&mut at, "hp"), "3");
    assert_eq!(is(&mut at, "entity"), "Slime 2");
    assert_eq!(is(&mut at, "entity.position"), "[4, 0.5]");
    assert_eq!(is(&mut at, "entity.position.x"), "4");
    assert!(is(&mut at, "hpp").contains("isn't known here"));
    assert!(is(&mut at, "entity.hat").contains("no `hat`"));
    let tried = at.ask(Ask::Set(0, "hp".into(), CodeValue::Int(9)));
    assert!(matches!(tried, Answer::Stopped(_)));
    assert_eq!(values(&at, 0)["hp"], "9", "told again with it");
    let wrong = at.ask(Ask::Set(0, "hp".into(), CodeValue::Text("x".into())));
    assert!(matches!(wrong, Answer::Cannot(_)));
    // The value left is worked out already on this line: it's what hp becomes.
    let (mut bridge, _) = done(at.go(Go::Continue).unwrap());
    assert_eq!(bridge.take_printed(), ["tick 1 hp 2", "tick 1 hp 2"]);
}

#[test]
fn a_condition_stops_only_when_it_is_so_and_a_wrong_one_stops_and_says_why() {
    let stops_at = |cond: &str| {
        let (mut bridge, mut world) = ready(SLIME, "Slime");
        bridge.stop_at(&[when(13, cond)], false);
        for n in 1..=5 {
            match tick(bridge, world, n) {
                Ran::Stopped(at) => return (n, at.at.trouble.clone()),
                ran => (bridge, world) = done(ran),
            }
        }
        (0, None)
    };
    assert_eq!(stops_at("hp == 1"), (3, None));
    assert_eq!(stops_at("hp < ticks"), (3, None));
    assert_eq!(stops_at("left <= -1"), (4, None));
    assert_eq!(stops_at("entity.position.x >= 2"), (3, None));
    assert_eq!(stops_at("hp > 100"), (0, None));
    let (tick, why) = stops_at("speed > 1");
    assert!(tick == 1 && why.unwrap().contains("`speed` isn't known here"));
    assert!(
        stops_at("hp")
            .1
            .unwrap()
            .contains("compare it, like `hp > 0`")
    );
    for (cond, fine) in [("", true), ("hp < 0", true), ("not flying", true)] {
        assert_eq!(when_trouble(cond).is_none(), fine, "{cond}");
    }
    for cond in ["hp <", "hp = 3", "hp is 3"] {
        assert!(when_trouble(cond).is_some(), "{cond}");
    }
}

#[test]
fn a_condition_in_a_loop_that_never_ends_doesn_t_keep_it_going() {
    let source = "module Slime {
    int much: 0;
    update {
        loop (true) {
            much +: 1;
        }
    }
}
end
";
    // Made and run on a thread of its own, so this ends though it wouldn't.
    let (send, ended) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut bridge, world) = ready(source, "Slime");
        bridge.stop_at(&[when(5, "much < 0")], false);
        let Ran::Done(end) = tick(bridge, world, 1) else {
            panic!("it stopped");
        };
        send.send(end.ran.is_err()).unwrap();
    });
    let long = std::time::Duration::from_secs(30);
    assert_eq!(ended.recv_timeout(long), Ok(true), "it never ended");
}

#[test]
fn mistakes_stop_nothing_unless_asked_and_a_stand_in_shows_the_game_meanwhile() {
    let source = SLIME.replace(
        "int left: hp - much;",
        "int left: hp - much; World.setLight([0.5, 1, 1]);",
    );
    let source = format!("import World from \"game\";\n{source}");
    let (mut bridge, mut world) = ready(&source, "Slime");
    bridge.stop_at(&lines(&[14]), false);
    let meanwhile = bridge.stand_in();
    let at = stopped(tick(bridge, std::mem::take(&mut world), 1));
    meanwhile.swap_world(&mut world);
    assert_eq!(
        world.iter().count(),
        1,
        "the level half way through its tick"
    );
    assert_eq!(meanwhile.light(), [0.5, 1.0, 1.0]);
    meanwhile.swap_world(&mut world);
    let (mut bridge, _) = done(at.go(Go::Continue).unwrap());
    assert_eq!(bridge.take_printed(), ["tick 1 hp 2"]);
}

#[test]
#[ignore = "how much slower game code runs when it can stop, run by hand"]
fn how_much_slower_code_that_can_stop_runs() {
    for stops in [false, true] {
        let names = Names {
            stops,
            ..Names::default()
        };
        let source = SLIME.replace("print(\"tick {ticks} hp {hp}\");", "");
        let mut bridge = Bridge::cas_with_tables(
            &source,
            "slime.cas",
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
        for n in 0..1_000 {
            let id = world.spawn(&format!("Slime {n}"), Transform::default());
            bridge.put_on(id, "Slime");
        }
        let mut bridge = Box::new(bridge);
        bridge.tick(&mut world, &Frame::default(), 1).unwrap();
        let start = std::time::Instant::now();
        for n in 2..102 {
            (bridge, world) = match stops {
                true => done(tick(bridge, world, n)),
                false => {
                    bridge.tick(&mut world, &Frame::default(), n).unwrap();
                    (bridge, world)
                }
            };
        }
        let each = start.elapsed().as_secs_f64() * 10.0;
        println!("1,000 slimes, able to stop {stops}: {each:.3} ms a tick");
    }
}
