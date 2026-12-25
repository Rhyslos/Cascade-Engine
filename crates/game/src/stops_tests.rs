use crate::bridge::{Answer, Ask, Bridge, Go, Names, Ran, Reason, Stopped};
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
        Ran::Stopped(s) => panic!("it stopped: {:?}", s.at),
    }
}

/// Every value seen from the call running now, by name.
fn values(stopped: &mut Stopped, call: usize) -> BTreeMap<String, String> {
    match stopped.ask(Ask::Values(call)) {
        Answer::Values(scopes) => scopes
            .into_iter()
            .flat_map(|s| s.values)
            .map(|v| (v.name, v.text))
            .collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_tick_stops_half_way_says_its_values_and_goes_on() {
    let (mut bridge, world) = ready(SLIME, "Slime");
    assert_eq!(bridge.stop_at("slime.cas", &[13]), [(13, Some(13))]);
    let mut at = stopped(tick(bridge, world, 1));
    assert_eq!(
        (at.at.reason, at.at.frames[0].line),
        (Reason::Breakpoint, 13)
    );
    assert_eq!(at.at.frames.len(), 2, "{:?}", at.at.frames);
    // The editor goes on meanwhile: here, other game code runs its ticks.
    let (mut other, mut elsewhere) = ready(SLIME, "Slime");
    for n in 1..=3 {
        other.tick(&mut elsewhere, &Frame::default(), n).unwrap();
    }
    assert_eq!(other.take_printed().last().unwrap(), "tick 3 hp 0");
    let here = values(&mut at, 0);
    assert_eq!((here["left"].as_str(), here["much"].as_str()), ("2", "1"));
    assert_eq!(here["hp"], "3", "not changed yet");
    assert_eq!(values(&mut at, 1)["before"], "3", "the call it came from");
    // A line on, then to the end of the tick.
    let mut at = stopped(at.go(Go::StepOver).unwrap());
    assert_eq!((at.at.reason, at.at.frames[0].line), (Reason::Step, 14));
    assert_eq!(values(&mut at, 0)["hp"], "2");
    let (mut bridge, world) = done(at.go(Go::Continue).unwrap());
    assert_eq!(bridge.take_printed(), ["tick 1 hp 2"]);
    let (_, slime) = world.iter().next().unwrap();
    assert_eq!(slime.name, "Slime");
    // The next tick stops again, and with no stops, it runs on.
    let at = stopped(tick(bridge, world, 2));
    let (mut bridge, world) = done(at.go(Go::Continue).unwrap());
    bridge.stop_at("slime.cas", &[]);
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
    let (bridge, world) = ready(source, "Slime");
    let at = stopped(tick(bridge, world, 1));
    assert_eq!((at.at.reason, at.at.frames[0].line), (Reason::Problem, 6));
    assert!(at.at.message.is_some());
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
    bridge.stop_at("slime.cas", &[12, 13, 14]);
    drop(stopped(tick(bridge, world, 1)));
    let (mut bridge, world) = ready(SLIME, "Slime");
    bridge.stop_at("slime.cas", &[13]);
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
        let (bridge, world) = ready(&source, "Slime");
        let mut ran = tick(bridge, world, 1);
        while let Ran::Stopped(at) = ran {
            assert_eq!(at.at.reason, Reason::Problem);
            ran = at.go(Go::Continue).unwrap();
        }
    }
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
