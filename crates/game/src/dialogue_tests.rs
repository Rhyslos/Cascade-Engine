//! Conversations run by game code, through the bridge.

use super::*;
use crate::conversations;

/// The sample conversation, with game code for its conditions and effects
/// and a module that starts it and says what it hears.
fn talking(game: &str) -> (Bridge, World) {
    talking_with(game, &[])
}

/// As [`talking`], the game having the actions `actions`.
fn talking_with(game: &str, actions: &[String]) -> (Bridge, World) {
    let gardener = crate::conversations::tests::gardener();
    let (code, _) = conversations::cas_code(&[("Gardener".to_string(), gardener.clone())]);
    talking_of(gardener, &code, game, actions)
}

/// As [`talking_with`], with another conversation, its code in `code`.
fn talking_of(
    gardener: conversations::Conversation,
    code: &str,
    game: &str,
    actions: &[String],
) -> (Bridge, World) {
    let source = format!(
        r#"import Language, Lang, Dialogue, Conversation, Speaker, DialogueStarted, LineShown, ChoicesShown, DialogueEnded from "game";

single module Quest {{
    bool hasSeeds: false;
    bool secret: false;
}}

single module Farm {{
    bool met: false;
}}

{code}
single module Listener {{
    link DialogueStarted: started;
    link LineShown: shown;
    link ChoicesShown: choices;
    link DialogueEnded: ended;
    method started(Conversation c) {{ print("started {{c}}"); }}
    method shown(Speaker s, string words) {{ print("{{s}}: {{words}}"); }}
    method choices() {{ print("choices {{Dialogue.options()}}"); }}
    method ended(Conversation c) {{ print("ended {{c}}"); }}
}}

{game}
end
"#
    );
    let names = Names {
        conversations: vec!["Gardener".into()],
        speakers: vec!["Mira".into()],
        languages: vec!["en".into(), "nb".into()],
        ..Names::default()
    };
    let mut bridge = Bridge::cas_with_tables(
        &source,
        "talk.cas",
        1,
        actions,
        BTreeMap::new(),
        &[],
        &names,
        &[],
        &[],
    )
    .unwrap_or_else(|why| panic!("{}\n{source}", why.0));
    bridge.set_conversations(vec![("Gardener".into(), gardener)]);
    (bridge, World::default())
}

fn ticks(bridge: &mut Bridge, world: &mut World, from: u64, to: u64) -> Vec<String> {
    for tick in from..=to {
        bridge.tick(world, &Frame::default(), tick).unwrap();
    }
    bridge.take_printed()
}

#[test]
fn a_conversation_runs_its_lines_choices_conditions_and_effects() {
    let (mut bridge, mut world) = talking(
        r#"single module Game {
    int ticks: 0;
    update {
        ticks +: 1;
        check ticks {
            when 1 => Dialogue.start(Conversation.Gardener);
            when 2 => {
                print("{Dialogue.speaker()} says {Dialogue.words()}, met {Farm.met}");
                Dialogue.next();
            }
            when 3 => {
                print("open {Dialogue.isOpen(1)} {Dialogue.isOpen(2)}");
                Dialogue.choose(2);
                print("still {Dialogue.isRunning()}");
                Dialogue.choose(1);
            }
            when 4 => Dialogue.next();
            or => { }
        }
    }
}"#,
    );
    let said = ticks(&mut bridge, &mut world, 1, 5);
    assert_eq!(
        said,
        [
            "started Gardener",
            "Mira: Oh! A new face in the village.",
            "Mira says Oh! A new face in the village., met true",
            // The locked option is shown, but can't be chosen.
            "choices [\"Tell me about the roses.\", \"I brought your seeds.\"]",
            "open true false",
            "still true",
            "Mira: They came from my grandmother's garden.",
            "ended Gardener",
        ],
        "{said:?}"
    );
    assert!(bridge.dialogue().is_none());
}

#[test]
fn a_branch_asks_game_code_and_the_game_is_held_while_it_runs() {
    let (mut bridge, mut world) = talking(
        r#"single module Game {
    int ticks: 0;
    update {
        ticks +: 1;
        check ticks {
            when 1 => {
                Quest.hasSeeds: true;
                Dialogue.start(Conversation.Gardener);
                print("held {World.isHeld()}");
            }
            when 2 => Dialogue.next();
            or => { }
        }
    }
}
import World from "game";"#,
    );
    let said = ticks(&mut bridge, &mut world, 1, 3);
    assert_eq!(
        said,
        [
            "held true",
            "started Gardener",
            "Mira: My seeds! Thank you.",
            "ended Gardener"
        ],
        "{said:?}"
    );
    assert!(!bridge.is_held());
}

#[test]
fn a_condition_that_goes_wrong_counts_as_no_and_is_said() {
    let mut gardener = crate::conversations::tests::gardener();
    if let crate::conversations::Kind::Branch { routes, .. } = &mut gardener.nodes[0].kind {
        routes[0].condition = "Quest.none[5] > 1".into();
    }
    let (code, _) = conversations::cas_code(&[("Gardener".to_string(), gardener.clone())]);
    let source = format!(
        r#"import Dialogue, Conversation from "game";
single module Quest {{
    bool hasSeeds: false;
    bool secret: false;
    Array(int) none: [];
}}
single module Farm {{ bool met: false; }}
{code}
single module Game {{
    int ticks: 0;
    update {{
        ticks +: 1;
        is ticks == 1? then {{
            Dialogue.start(Conversation.Gardener);
            print(Dialogue.words());
        }}
    }}
}}
end
"#
    );
    let names = Names {
        conversations: vec!["Gardener".into()],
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
    .unwrap_or_else(|why| panic!("{}", why.0));
    bridge.set_conversations(vec![("Gardener".into(), gardener)]);
    let mut world = World::default();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let said = bridge.take_said();
    assert!(
        said.iter().any(|(said, line)| *said == crate::bridge::Said::Problem
            && line.contains("Gardener")
            && line.contains("check.route1.if")
            && line.ends_with("so it counted as no: `Quest.none` has no key `5`. Use `Quest.none.get(5)` when it might be missing, or `Quest.none.get(5, 0)` for a fallback.")),
        "{said:?}"
    );
    // The walk went on as if the answer were no.
    assert!(
        said.contains(&(
            crate::bridge::Said::Printed,
            "Oh! A new face in the village.".to_string()
        )),
        "{said:?}"
    );
}

#[test]
fn a_line_s_braces_hold_what_code_says_as_it_s_reached_in_any_language() {
    use crate::lines::{Lines, Translations};
    let mut gardener = crate::conversations::tests::gardener();
    for node in &mut gardener.nodes {
        if let conversations::Kind::Line { text, .. } = &mut node.kind {
            *text =
                "You have {Purse.gold} gold and {either Purse.gold > 5? \"much\" or \"little\"}."
                    .into();
        }
    }
    let (code, _) = conversations::cas_code(&[("Gardener".to_string(), gardener.clone())]);
    let (mut bridge, mut world) = talking_of(
        gardener,
        &code,
        r#"single module Purse { int gold: 7; }
single module Game {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then { Dialogue.start(Conversation.Gardener); }
        is ticks == 2? then { Purse.gold: 3; }
        is ticks == 3? then { Language.use(Lang.Nb); }
    }
}"#,
        &[],
    );
    let norwegian = "Du har {Purse.gold} gull, {name}.".to_string();
    bridge.set_translations(Translations {
        languages: vec![
            ("en".into(), Lines::default()),
            (
                "nb".into(),
                Lines([("Gardener.firstMeeting".to_string(), norwegian)].into()),
            ),
        ],
    });
    let said = ticks(&mut bridge, &mut world, 1, 2);
    assert!(
        said.contains(&"Mira: You have 7 gold and much.".to_string()),
        "{said:?}"
    );
    // It stays what it was as the line was said, whatever the language; a
    // name the line itself doesn't have is left as it is.
    ticks(&mut bridge, &mut world, 3, 4);
    assert_eq!(bridge.dialogue().unwrap().words, "Du har 7 gull, {name}.");
}

#[test]
fn lines_are_shown_in_the_player_s_language_and_one_conversation_runs_at_a_time() {
    use crate::lines::{Lines, Translations};
    let (mut bridge, mut world) = talking(
        r#"single module Game {
    int ticks: 0;
    update {
        ticks +: 1;
        check ticks {
            when 1 => Dialogue.start(Conversation.Gardener);
            when 2 => Dialogue.start(Conversation.Gardener);
            when 3 => Dialogue.close();
            or => { }
        }
    }
}"#,
    );
    bridge.set_translations(Translations {
        languages: vec![
            ("en".into(), Lines(Default::default())),
            (
                "nb".into(),
                Lines(
                    [(
                        "Gardener.firstMeeting".to_string(),
                        "Å! Et nytt fjes.".to_string(),
                    )]
                    .into(),
                ),
            ),
        ],
    });
    // The player's language is the main one until game code picks another.
    let said = ticks(&mut bridge, &mut world, 1, 2);
    assert!(
        said.contains(&"Mira: Oh! A new face in the village.".to_string()),
        "{said:?}"
    );
    let shown = bridge.dialogue().unwrap();
    assert_eq!(shown.speaker, "Mira");
    assert_eq!(shown.words, "Oh! A new face in the village.");
    // Starting it again ends the first.
    let said = ticks(&mut bridge, &mut world, 3, 4);
    assert_eq!(
        said,
        [
            "ended Gardener",
            "started Gardener",
            "Mira: Oh! A new face in the village.",
            "ended Gardener"
        ],
        "{said:?}"
    );
    assert!(bridge.dialogue().is_none());
}

#[test]
fn starting_a_conversation_the_game_doesn_t_have_is_said() {
    let (mut bridge, mut world) = talking(
        r#"single module Game {
    update { Dialogue.next(); Dialogue.choose(0); Dialogue.choose(99); print("{Dialogue.isOpen(-1)}"); }
}"#,
    );
    // Nothing is running: moving on does nothing, quietly.
    let said = ticks(&mut bridge, &mut world, 1, 1);
    assert_eq!(said, ["false"]);
    bridge.set_conversations(Vec::new());
    let (mut bridge, mut world) = talking(
        r#"single module Game {
    int ticks: 0;
    update { ticks +: 1; is ticks == 1? then { Dialogue.start(Conversation.Gardener); } }
}"#,
    );
    bridge.set_conversations(Vec::new());
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let said = bridge.take_said();
    assert!(
        said.iter()
            .any(|(said, line)| *said == crate::bridge::Said::Problem
                && line.contains("no conversation called Gardener")),
        "{said:?}"
    );
}

/// The conversations example in docs/game-code.md: its file reads, and its
/// game code runs.
#[test]
fn the_docs_conversation_example_reads_and_runs() {
    let file = crate::manual_tests::docs_example("Conversations", "toml");
    let code = crate::manual_tests::docs_example("Conversations", "cas");
    let conversation = crate::conversations::read(&file).unwrap();
    assert_eq!(conversation.start, "hello");
    let source = format!(
        "{code}\nsingle module Quest {{ bool hasSeeds: false; }}\nsingle module Farm {{ bool met: false; }}\n{}\nend\n",
        conversations::cas_code(&[("Gardener".to_string(), conversation.clone())]).0
    );
    let names = Names {
        conversations: vec!["Gardener".into()],
        speakers: vec!["Mira".into()],
        ..Names::default()
    };
    Bridge::cas_with_tables(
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
    .unwrap_or_else(|why| panic!("{}\n{source}", why.0));
}

mod the_box {
    use super::*;
    use crate::dialogue_box::{self as dbox, path};
    use crate::input::{Actions, Devices, Pressed};

    /// A tick with `keys` pressed (and let go before the next).
    fn press(bridge: &mut Bridge, world: &mut World, tick: u64, keys: &[&str]) -> Vec<String> {
        let actions = Actions::default();
        let mut devices = Devices::default();
        for key in keys {
            devices.set(key, true);
        }
        let frame = devices.sample(&actions);
        bridge.tick(world, &frame, tick).unwrap();
        bridge.take_printed()
    }

    fn started() -> (Bridge, World) {
        let (mut bridge, world) = talking(
            r#"single module Game {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then { Dialogue.start(Conversation.Gardener); }
    }
}"#,
        );
        bridge.set_screens(&dbox::with_box(&[]));
        bridge.set_portraits([("Mira".to_string(), "picture-mira".to_string())].into());
        (bridge, world)
    }

    #[test]
    fn the_box_shows_the_line_typing_with_its_speaker_and_portrait() {
        let (mut bridge, mut world) = started();
        // Space starts it (Jump stands in for Accept): it doesn't also move it on.
        press(&mut bridge, &mut world, 1, &["Space"]);
        press(&mut bridge, &mut world, 2, &[]);
        let state = bridge.screen_state();
        assert!(state.shown.contains(dbox::SCREEN));
        assert_eq!(
            state.texts[&path(dbox::WORDS)],
            "Oh! A new face in the village."
        );
        assert_eq!(state.texts[&path(dbox::NAME)], "Mira");
        assert_eq!(state.pictures[&path(dbox::PORTRAIT)], "picture-mira");
        assert!(!state.parts[&path(dbox::CHOICES)]);
        let typing = &state.typing[&path(dbox::WORDS)];
        assert!(typing.shown < typing.total, "{typing:?}");
    }

    #[test]
    fn accept_finishes_the_words_then_moves_on_and_the_keys_choose() {
        let (mut bridge, mut world) = started();
        press(&mut bridge, &mut world, 1, &[]);
        press(&mut bridge, &mut world, 2, &[]);
        // The first press finishes the words typing out.
        press(&mut bridge, &mut world, 3, &["Space"]);
        let typing = bridge.screen_state().typing[&path(dbox::WORDS)].clone();
        assert_eq!(typing.shown, typing.total);
        assert!(bridge.dialogue().unwrap().options.is_empty());
        // The next moves on, to the choices.
        press(&mut bridge, &mut world, 4, &["Space"]);
        press(&mut bridge, &mut world, 5, &[]);
        let state = bridge.screen_state();
        assert!(state.parts[&path(dbox::CHOICES)]);
        assert_eq!(
            state.items[&path(dbox::CHOICES)],
            [
                format!(
                    "[colour={}]Tell me about the roses.[/colour]",
                    dbox::FOCUS_COLOUR
                ),
                format!(
                    "[colour={}]I brought your seeds.[/colour]",
                    dbox::LOCKED_COLOUR
                ),
            ]
        );
        // The line before stays on screen.
        assert_eq!(
            state.texts[&path(dbox::WORDS)],
            "Oh! A new face in the village."
        );
        // Down onto the locked one: Accept does nothing there.
        press(&mut bridge, &mut world, 6, &["S"]);
        press(&mut bridge, &mut world, 7, &["Space"]);
        assert_eq!(bridge.dialogue().unwrap().options.len(), 2);
        // Up and Accept takes the first.
        press(&mut bridge, &mut world, 8, &["W"]);
        press(&mut bridge, &mut world, 9, &["Space"]);
        let shown = bridge.dialogue().unwrap();
        assert_eq!(shown.words, "They came from my grandmother's garden.");
    }

    #[test]
    fn a_click_on_a_choice_takes_it_and_game_code_never_hears_it() {
        let (mut bridge, mut world) = started();
        press(&mut bridge, &mut world, 1, &[]);
        press(&mut bridge, &mut world, 2, &["Space"]);
        press(&mut bridge, &mut world, 3, &["Space"]);
        assert_eq!(bridge.dialogue().unwrap().options.len(), 2);
        let mut frame = Frame::default();
        frame.pressed.push(Pressed {
            heard: dbox::CHOSE.to_string(),
            item: 0,
            words: "Tell me about the roses.".to_string(),
        });
        bridge.tick(&mut world, &frame, 4).unwrap();
        let said = bridge.take_said();
        assert!(
            said.iter()
                .all(|(said, _)| *said == crate::bridge::Said::Printed),
            "{said:?}"
        );
        assert_eq!(
            bridge.dialogue().unwrap().words,
            "They came from my grandmother's garden."
        );
    }

    #[test]
    fn a_click_on_the_box_moves_it_on() {
        let (mut bridge, mut world) = started();
        press(&mut bridge, &mut world, 1, &[]);
        let click = |tick: u64, bridge: &mut Bridge, world: &mut World| {
            let mut frame = Frame::default();
            frame.button.pressed = true;
            frame.pointed = Some(path(dbox::BOX));
            bridge.tick(world, &frame, tick).unwrap();
        };
        click(2, &mut bridge, &mut world);
        click(3, &mut bridge, &mut world);
        assert_eq!(bridge.dialogue().unwrap().options.len(), 2);
    }

    #[test]
    fn the_press_that_ends_a_conversation_doesn_t_start_it_again() {
        // Game code starting it whenever Accept (Jump here) is pressed and
        // nothing is running, as a villager does.
        let (mut bridge, mut world) = talking_with(
            r#"import Input, Action from "game";
single module Game {
    update {
        is Input.isPressed(Action.Jump) && not Dialogue.isRunning()? then {
            Dialogue.start(Conversation.Gardener);
        }
    }
}"#,
            &["Move".to_string(), "Jump".to_string()],
        );
        bridge.set_screens(&dbox::with_box(&[]));
        let mut tick = 0;
        let mut space = |bridge: &mut Bridge, world: &mut World| {
            tick += 1;
            press(bridge, world, tick, &["Space"]);
        };
        // Start; finish typing; on to choices; take the first; finish
        // typing; on: its line leads nowhere, so it ends.
        for _ in 0..6 {
            space(&mut bridge, &mut world);
        }
        assert!(bridge.dialogue().is_none(), "{:?}", bridge.dialogue());
        // The next press starts it again, its first line typing out anew
        // though its words are those shown last time.
        space(&mut bridge, &mut world);
        assert!(bridge.dialogue().is_some());
        tick += 1;
        press(&mut bridge, &mut world, tick, &[]);
        let typing = &bridge.screen_state().typing[&path(dbox::WORDS)];
        assert!(typing.shown < typing.total, "{typing:?}");
    }

    #[test]
    fn game_code_can_draw_its_own_box() {
        let (mut bridge, mut world) = talking(
            r#"single module Game {
    int ticks: 0;
    update {
        ticks +: 1;
        is ticks == 1? then { Dialogue.useBox(false); Dialogue.start(Conversation.Gardener); }
    }
}"#,
        );
        bridge.set_screens(&dbox::with_box(&[]));
        press(&mut bridge, &mut world, 1, &[]);
        press(&mut bridge, &mut world, 2, &["Space"]);
        assert!(!bridge.screen_state().shown.contains(dbox::SCREEN));
        // Its own box moves it on: the engine's keys don't.
        assert_eq!(
            bridge.dialogue().unwrap().words,
            "Oh! A new face in the village."
        );
    }
}
