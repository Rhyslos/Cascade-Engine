use super::*;

const TICK: f32 = 1.0 / 60.0;

fn state(name: &str) -> State {
    State {
        name: name.into(),
        plays: name.into(),
        ..State::default()
    }
}

fn arrow(from: &str, to: &str, when: Vec<When>) -> Arrow {
    Arrow {
        from: from.into(),
        to: to.into(),
        when,
        eases: 0.1,
        ..Arrow::default()
    }
}

/// Moving, jumping, falling and landing, as in the drawing.
fn hero() -> States {
    let nothing = State {
        name: "Nothing".into(),
        ..State::default()
    };
    let asked = |ask: &str| When::Asked(ask.into());
    let ground = |on| When::Is(Fact::Ground, on);
    let falls = Arrow {
        lasting: 0.1,
        ..arrow("Moving", "Fall", vec![ground(false)])
    };
    States {
        asks: vec!["Jump".into(), "Swing".into()],
        parts: vec![
            Part {
                starts: "Moving".into(),
                states: ["Fall", "Moving", "Jump", "Land"].map(state).to_vec(),
                arrows: vec![
                    arrow("Moving", "Jump", vec![asked("Jump")]),
                    falls,
                    arrow("Jump", "Fall", vec![When::Nearly]),
                    arrow("Fall", "Land", vec![ground(true)]),
                    arrow("Land", "Moving", vec![When::Ended]),
                ],
                ..Part::default()
            },
            Part {
                name: "Arms".into(),
                bone: "Chest".into(),
                states: vec![nothing, state("Swing")],
                arrows: vec![
                    arrow("", "Swing", vec![asked("Swing")]),
                    arrow("Swing", "Nothing", vec![When::Ended]),
                ],
                ..Part::default()
            },
        ],
        ..States::default()
    }
}

struct Play {
    states: States,
    running: Running,
    knows: Knows,
    left: f32,
}

impl Play {
    fn new(states: States) -> Self {
        let knows = Knows {
            ground: true,
            ..Knows::default()
        };
        Self {
            states,
            running: Running::default(),
            knows,
            left: f32::MAX,
        }
    }

    /// A tick: the states gone to.
    fn tick(&mut self) -> Vec<(String, Option<f32>)> {
        let left = self.left;
        let now = |_: usize| Now {
            ended: left <= 0.0,
            left,
        };
        let goes = self.running.step(&self.states, &self.knows, &now, TICK);
        goes.into_iter()
            .map(|goes| (goes.state.name.clone(), goes.eases))
            .collect()
    }

    fn at(&mut self) -> &str {
        self.running.state(0)
    }
}

#[test]
fn it_starts_where_its_said_and_goes_by_its_arrows() {
    let mut play = Play::new(hero());
    assert_eq!(
        play.tick(),
        [("Moving".into(), None), ("Nothing".into(), None)]
    );
    assert_eq!(play.tick(), []);
    play.running.ask("Jump");
    assert_eq!(play.tick(), [("Jump".into(), Some(0.1))]);
    // It eases on as it nearly ends, and lands when there's ground.
    (play.left, play.knows.ground) = (0.5, false);
    assert_eq!(play.tick(), []);
    play.left = 0.09;
    assert_eq!(play.tick(), [("Fall".into(), Some(0.1))]);
    play.left = f32::MAX;
    assert_eq!(play.tick(), []);
    play.knows.ground = true;
    assert_eq!(play.tick()[0].0, "Land");
    play.left = 0.0;
    assert_eq!(play.tick()[0].0, "Moving");
}

#[test]
fn what_has_to_last_is_let_be_for_a_moment() {
    let mut play = Play::new(hero());
    play.tick();
    play.knows.ground = false;
    for _ in 0..4 {
        assert_eq!(play.tick(), []);
    }
    play.knows.ground = true;
    play.tick();
    play.knows.ground = false;
    let ticks = (0..60).take_while(|_| play.tick().is_empty()).count();
    assert!((5..=6).contains(&ticks), "from the start again: {ticks}");
    assert_eq!(play.at(), "Fall");
}

#[test]
fn whats_asked_for_waits_a_moment_and_is_used_once() {
    let mut play = Play::new(hero());
    play.tick();
    play.knows.ground = false;
    while play.at() != "Fall" {
        play.tick();
    }
    // Pressed just before landing, it still counts.
    play.running.ask("Jump");
    for _ in 0..5 {
        play.tick();
    }
    (play.knows.ground, play.left) = (true, 0.0);
    // Fall to Land in one tick; Land has only begun, so it's left in the next.
    play.tick();
    assert_eq!(play.at(), "Land");
    play.tick();
    assert_eq!(play.at(), "Jump", "through Moving at once");
    (play.left, play.knows.ground) = (f32::MAX, true);
    assert_eq!(play.tick(), []);
    // Asked for too early, it's forgotten.
    let mut play = Play::new(hero());
    play.tick();
    play.knows.ground = false;
    while play.at() != "Fall" {
        play.tick();
    }
    play.running.ask("Jump");
    for _ in 0..(WAITS / TICK) as usize + 2 {
        play.tick();
    }
    (play.knows.ground, play.left) = (true, 0.0);
    for _ in 0..5 {
        play.tick();
    }
    assert_eq!(play.at(), "Moving");
}

#[test]
fn one_played_whole_isnt_broken_off() {
    let mut states = hero();
    let when = vec![When::Asked("Jump".into())];
    states.parts[0].arrows.insert(0, arrow("", "Jump", when));
    states.parts[0].states[3].whole = true;
    let mut play = Play::new(states);
    play.tick();
    play.running.parts[0].state = "Land".into();
    play.running.ask("Jump");
    assert_eq!(play.tick(), []);
    play.left = 0.0;
    play.tick();
    assert_eq!(play.at(), "Jump");
}

#[test]
fn code_has_it_in_hand_till_its_handed_back() {
    let mut play = Play::new(hero());
    play.tick();
    play.running.hand(0, true);
    play.running.ask("Jump");
    assert_eq!(play.tick(), []);
    play.running.hand(0, false);
    assert_eq!(play.tick()[0].0, "Jump");
    let text = toml::to_string(&play.running).unwrap();
    assert_eq!(toml::from_str::<Running>(&text), Ok(play.running));
}

#[test]
fn numbers_and_switches_of_its_own_open_arrows() {
    let armed = When::Is(Fact::Own("Hero.armed".into()), true);
    let fast = When::Over(Number::Speed, 3.0);
    let slow = When::Under(Number::Own("Hero.pace".into()), 1.0);
    let states = States {
        parts: vec![Part {
            states: ["A", "B"].map(state).to_vec(),
            arrows: vec![arrow("A", "B", vec![armed, fast, slow])],
            ..Part::default()
        }],
        ..States::default()
    };
    let own: Vec<&str> = states.own_numbers().into_iter().collect();
    assert_eq!(own, ["Hero.armed", "Hero.pace"]);
    let mut play = Play::new(states);
    play.tick();
    play.knows.moving = [0.0, 0.0, 4.0];
    assert_eq!(play.tick(), []);
    play.knows.own.insert("Hero.armed".into(), 1.0);
    assert_eq!(play.tick()[0].0, "B");
}

#[test]
fn arrows_that_chase_each_other_stop() {
    let always = || vec![When::Is(Fact::Ground, true)];
    let states = States {
        parts: vec![Part {
            states: ["A", "B"].map(state).to_vec(),
            arrows: vec![arrow("A", "B", always()), arrow("B", "A", always())],
            ..Part::default()
        }],
        ..States::default()
    };
    let mut play = Play::new(states);
    play.tick();
    assert_eq!(play.tick().len(), 1);
    // One with nothing to ask is never taken, and neither is one to itself.
    let states = States {
        parts: vec![Part {
            states: ["A", "B"].map(state).to_vec(),
            arrows: vec![arrow("A", "B", vec![]), arrow("", "A", always())],
            ..Part::default()
        }],
        ..States::default()
    };
    let mut play = Play::new(states);
    play.tick();
    assert_eq!(play.tick(), []);
}

#[test]
fn a_page_is_read_as_it_was_written_and_its_troubles_are_said() {
    let states = hero();
    assert_eq!(read(&write(&states)), Ok(states.clone()));
    assert!(read("format = 99").unwrap_err().contains("newer"));
    assert!(read("[[part]]\nwalks = 1").is_err());
    let mut odd = states.clone();
    odd.parts[0].arrows[0].eases = f32::NAN;
    odd.parts[0].states[0].speed = -4.0;
    odd.tidy();
    assert_eq!(odd.parts[0].arrows[0].eases, 0.0);
    assert_eq!(odd.parts[0].states[0].speed, 0.0);
    let all = |_: &str| true;
    assert_eq!(states.troubles(&all, &all), Vec::<String>::new());
    let mut wrong = states;
    wrong.asks.clear();
    wrong.parts[0].arrows[2].to = "Swim".into();
    let said = wrong.troubles(&|name| name != "Land", &|_| false).join(" ");
    for part in ["plays Land", "the bone Chest", "state Swim", "for Jump"] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[test]
fn a_state_renamed_or_gone_takes_its_arrows_along() {
    let mut part = hero().parts.remove(0);
    part.rename("Moving", "Going");
    assert_eq!(part.starts, "Going");
    assert_eq!(
        (part.arrows[0].from.as_str(), part.arrows[4].to.as_str()),
        ("Going", "Going")
    );
    part.take_away("Jump");
    assert_eq!((part.states.len(), part.arrows.len()), (3, 3));
}

#[test]
fn one_thing_asked_for_is_taken_by_every_part_that_can_and_once_by_each() {
    let mut states = hero();
    let when = vec![When::Asked("Jump".into())];
    states.parts[1].arrows.push(arrow("Nothing", "Swing", when));
    let mut play = Play::new(states);
    play.tick();
    play.running.ask("Jump");
    assert_eq!(play.tick().len(), 2, "legs and arms");
    assert_eq!(play.tick(), [], "and it's over");
}
