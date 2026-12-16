//! Conversations run by game code, through the bridge.

use super::*;
use crate::conversations;

/// The sample conversation, with game code for its conditions and effects
/// and a module that starts it and says what it hears.
fn talking(game: &str) -> (Bridge, World) {
    let gardener = crate::conversations::tests::gardener();
    let (code, _) = conversations::veer_code(&[("Gardener".to_string(), gardener.clone())]);
    let source = format!(
        r#"import Dialogue, Conversation, Speaker, DialogueStarted, LineShown, ChoicesShown, DialogueEnded from "game";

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
        ..Names::default()
    };
    let mut bridge = Bridge::veer_with_tables(
        &source,
        "talk.vr",
        1,
        &[],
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
    let (code, _) = conversations::veer_code(&[("Gardener".to_string(), gardener.clone())]);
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
    let mut bridge = Bridge::veer_with_tables(
        &source,
        "talk.vr",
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
        said.iter().any(|(problem, line)| *problem
            && line.contains("Gardener")
            && line.contains("check.route1.if")
            && line.ends_with("so it counted as no: `Quest.none` has no key `5`. Use `Quest.none.get(5)` when it might be missing, or `Quest.none.get(5, 0)` for a fallback.")),
        "{said:?}"
    );
    // The walk went on as if the answer were no.
    assert!(
        said.contains(&(false, "Oh! A new face in the village.".to_string())),
        "{said:?}"
    );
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
            .any(|(problem, line)| *problem && line.contains("no conversation called Gardener")),
        "{said:?}"
    );
}

/// The conversations example in docs/game-code.md: its file reads, and its
/// game code runs.
#[test]
fn the_docs_conversation_example_reads_and_runs() {
    let docs = include_str!("../../../docs/game-code.md").replace("\r\n", "\n");
    let section = docs.split("## Conversations\n").nth(1).unwrap();
    let mut blocks = section.split("```\n").skip(1).step_by(2);
    let file = blocks.next().unwrap();
    let code = blocks.next().unwrap();
    let conversation = crate::conversations::read(file).unwrap();
    assert_eq!(conversation.start, "hello");
    let source = format!(
        "{code}\nsingle module Quest {{ bool hasSeeds: false; }}\nsingle module Farm {{ bool met: false; }}\n{}\nend\n",
        conversations::veer_code(&[("Gardener".to_string(), conversation.clone())]).0
    );
    let names = Names {
        conversations: vec!["Gardener".into()],
        speakers: vec!["Mira".into()],
        ..Names::default()
    };
    Bridge::veer_with_tables(
        &source,
        "talk.vr",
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
