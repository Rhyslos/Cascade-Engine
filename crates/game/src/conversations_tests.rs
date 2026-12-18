use super::*;
use std::collections::BTreeMap;

/// The gardener: a branch on whether you have her seeds, a first meeting,
/// a choice of three (the third only with the seeds, shown locked), and
/// thanks.
pub(crate) fn gardener() -> Conversation {
    read(
        r#"format = 1
start = "check"

[[node]]
id = "check"
kind = "branch"
otherwise = "firstMeeting"
[[node.route]]
condition = "Quest.hasSeeds"
to = "thanks"

[[node]]
id = "firstMeeting"
kind = "line"
speaker = "Mira"
text = "Oh! A new face in the village."
next = "menu"
effects = ["Farm.met: true;"]

[[node]]
id = "menu"
kind = "choice"
[[node.option]]
text = "Tell me about the roses."
to = "roses"
[[node.option]]
text = "I brought your seeds."
condition = "Quest.hasSeeds"
locked = true
to = "thanks"
[[node.option]]
text = "Is it true?"
condition = "Quest.secret"
to = "roses"

[[node]]
id = "roses"
kind = "line"
speaker = "Mira"
text = "They came from my grandmother's garden."

[[node]]
id = "thanks"
kind = "line"
speaker = "Mira"
text = "My seeds! Thank you."
next = "bye"

[[node]]
id = "bye"
kind = "end"
"#,
    )
    .unwrap()
}

/// Game code as the walk sees it: each condition's answer, and the effects
/// run, in order.
#[derive(Default)]
struct Answers {
    yes: BTreeMap<String, bool>,
    ran: Vec<String>,
    asked: Vec<String>,
}

impl Game for Answers {
    fn ask(&mut self, key: &str) -> Option<bool> {
        self.asked.push(key.to_string());
        self.yes.get(key).copied()
    }
    fn run(&mut self, key: &str) {
        self.ran.push(key.to_string());
    }
}

#[test]
fn a_conversation_reads_back_as_written() {
    let c = gardener();
    assert_eq!(c.nodes.len(), 6);
    assert!(c.holds_game);
    assert_eq!(read(&write(&c)).unwrap(), c);
}

#[test]
fn bad_conversations_are_refused_in_plain_words() {
    let good = write(&gardener());
    for (bad, said) in [
        (good.replace("id = \"roses\"", "id = \"menu\""), "two nodes"),
        (
            good.replace("id = \"roses\"", "id = \"2roses\""),
            "can't be a node's ID",
        ),
        (good.replace("format = 1", "format = 9"), "newer"),
        (
            good.replace("kind = \"end\"", "kind = \"wander\""),
            "damaged",
        ),
        ("format = 1\nstart = [\n".to_string(), "damaged"),
    ] {
        let why = read(&bad).unwrap_err().0;
        assert!(why.contains(said), "{said}: {why}");
    }
    assert!(read(&"x".repeat(MAX_BYTES + 1)).is_err());
}

#[test]
fn a_walk_takes_the_branch_s_first_met_route_and_runs_each_node_s_effects() {
    let c = gardener();
    let mut game = Answers::default();
    let (stop, trouble) = walk(&c, &c.start, &mut game);
    assert_eq!(trouble, None);
    assert_eq!(
        stop,
        Stop::Line {
            node: "firstMeeting".into(),
            speaker: "Mira".into(),
            text: "Oh! A new face in the village.".into()
        }
    );
    assert_eq!(game.asked, ["check.route1.if"]);
    assert_eq!(game.ran, ["firstMeeting.effect1"]);
    // With the seeds, the branch goes to the thanks.
    let mut game = Answers::default();
    game.yes.insert("check.route1.if".into(), true);
    let (stop, _) = walk(&c, &c.start, &mut game);
    assert!(matches!(stop, Stop::Line { node, .. } if node == "thanks"));
}

#[test]
fn choices_show_open_options_and_locked_ones_and_leave_out_the_rest() {
    let c = gardener();
    let mut game = Answers::default();
    let next = after_line(&c, "firstMeeting");
    let (stop, _) = walk(&c, &next, &mut game);
    // Without the seeds: the seeds' option locked, the secret one left out.
    assert_eq!(
        stop,
        Stop::Choices {
            node: "menu".into(),
            options: vec![
                (0, "Tell me about the roses.".into(), true),
                (1, "I brought your seeds.".into(), false)
            ]
        }
    );
    // A locked option can't be chosen; an open one leads on.
    assert_eq!(choose(&c, "menu", 1, &mut game), None);
    assert_eq!(choose(&c, "menu", 0, &mut game).as_deref(), Some("roses"));
    assert_eq!(choose(&c, "menu", 9, &mut game), None);
    // A line with no next ends it.
    let (stop, _) = walk(&c, &after_line(&c, "roses"), &mut game);
    assert_eq!(stop, Stop::End);
}

#[test]
fn a_missing_node_or_a_loop_ends_with_why() {
    let mut c = gardener();
    if let Kind::Branch { otherwise, .. } = &mut c.nodes[0].kind {
        *otherwise = "gone".into();
    }
    let (stop, trouble) = walk(&c, "check", &mut Answers::default());
    assert_eq!(stop, Stop::End);
    assert!(trouble.unwrap().contains("gone"));
    // A branch leading to itself goes round until the runtime stops it.
    if let Kind::Branch { otherwise, .. } = &mut c.nodes[0].kind {
        *otherwise = "check".into();
    }
    let (stop, trouble) = walk(&c, "check", &mut Answers::default());
    assert_eq!(stop, Stop::End);
    assert!(trouble.unwrap().contains("went round"));
}

#[test]
fn every_line_of_game_code_has_a_key_that_names_its_place() {
    let keys: Vec<(String, bool)> = code(&gardener())
        .into_iter()
        .map(|(c, _)| (c.key(), c.is_question()))
        .collect();
    assert_eq!(
        keys,
        [
            ("check.route1.if".to_string(), true),
            ("firstMeeting.effect1".to_string(), false),
            ("menu.option2.if".to_string(), true),
            ("menu.option3.if".to_string(), true),
        ]
    );
    assert_eq!(
        text_key("Gardener", "menu", Some(1)),
        "Gardener.menu.option2"
    );
    assert_eq!(text_key("Gardener", "roses", None), "Gardener.roses");
}

proptest::proptest! {
    #[test]
    fn any_text_reads_as_a_conversation_or_says_why(text in ".{0,300}") {
        let _ = read(&text);
    }
}

#[test]
fn the_game_code_hands_each_condition_and_effect_to_dialogue() {
    let (text, lines) = cas_code(&[("Gardener".to_string(), gardener())]);
    assert!(
        text.contains(
            "Dialogue.when(\"Gardener/check.route1.if\", () { return Quest.hasSeeds; });"
        ),
        "{text}"
    );
    assert!(
        text.contains("Dialogue.does(\"Gardener/firstMeeting.effect1\", () { Farm.met: true; });"),
        "{text}"
    );
    // Each line is noted with what it's for, counted from 1.
    let at = lines
        .iter()
        .find(|(_, _, key)| key == "firstMeeting.effect1")
        .unwrap()
        .0;
    assert!(
        text.lines()
            .nth(at - 1)
            .unwrap()
            .contains("firstMeeting.effect1")
    );
}

#[test]
fn a_conversation_lists_its_lines_and_options_for_translations() {
    let c = gardener();
    let spoken = spoken("Gardener", &c);
    assert!(
        spoken
            .iter()
            .any(|(k, w)| k == "Gardener.firstMeeting" && w.starts_with("Oh!"))
    );
    assert!(spoken.iter().any(|(k, _)| k.ends_with(".option1")));
    assert!(spoken.iter().all(|(_, w)| !w.trim().is_empty()));
}

#[test]
fn a_route_with_no_condition_is_always_taken_and_asks_nothing() {
    let mut c = gardener();
    if let Some(Kind::Branch { routes, .. }) = c
        .nodes
        .iter_mut()
        .map(|n| &mut n.kind)
        .find(|k| matches!(k, Kind::Branch { .. }))
    {
        routes[0].condition = "  ".to_string();
    }
    let mut game = Answers::default();
    let (stop, _) = walk(&c, &c.start, &mut game);
    assert!(
        matches!(&stop, Stop::Line { node, .. } if node == "thanks"),
        "{stop:?}"
    );
    assert!(game.asked.is_empty(), "{:?}", game.asked);
    assert!(
        code(&c)
            .iter()
            .all(|(place, _)| !matches!(place, Code::RouteIf { .. }))
    );
}
