//! Conversations: a file of nodes (`gardener.cconv`,
//! TOML), each a Line someone says, a Choice the player makes, a Branch the
//! game takes by its conditions, or an End, linked by their IDs. A node's
//! condition and effects, an option's and a route's, are lines of game code
//! (`Farm.hearts(Villager.Mira) > 3`, `send GaveSeeds();`), run by the
//! bridge. Here are the file and the runtime's walk through it, without
//! running any game code: the runtime asks for each condition's answer.

use serde::{Deserialize, Serialize};

/// The extension of a conversation's file.
pub const EXTENSION: &str = "cconv";
/// The largest conversation file read, in bytes.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// The most nodes a conversation has.
pub const MOST_NODES: usize = 10_000;
/// The most options a choice has, and routes a branch.
pub const MOST_WAYS: usize = 32;
/// The most effects a node or option has.
pub const MOST_EFFECTS: usize = 16;
/// The longest line, in characters.
pub const LONGEST_TEXT: usize = 10_000;
/// The longest condition or effect, in characters.
pub const LONGEST_CODE: usize = 1_000;
/// The most nodes a conversation passes through without the player (a
/// branch, an empty line…) before the runtime says it's going round.
pub const MOST_STEPS: usize = 1_000;

/// A conversation: where it starts, and its nodes.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Conversation {
    /// The node it starts at, by ID.
    #[serde(default)]
    pub start: String,
    /// Whether the game is held still while it runs (as a person talks to
    /// you); off for chatter that plays while walking.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub holds_game: bool,
    /// Its nodes.
    #[serde(default, rename = "node")]
    pub nodes: Vec<Node>,
}

fn yes() -> bool {
    true
}

fn is_yes(b: &bool) -> bool {
    *b
}

/// A node: its ID, where it sits in the editor, what it is, and the
/// effects run as it's reached.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Its ID, unique in the conversation: letters, digits and `_`.
    pub id: String,
    /// Where it sits in the editor's graph; the runtime ignores it.
    #[serde(default)]
    pub x: f32,
    /// Down from the top, in the editor's graph.
    #[serde(default)]
    pub y: f32,
    /// Lines of game code run each time it's reached.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<String>,
    /// What it is.
    #[serde(flatten)]
    pub kind: Kind,
}

/// What a node is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Kind {
    /// Someone says a line, and the player reads on.
    Line {
        /// Who says it, by name; empty for no one (a narrator).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        speaker: String,
        /// The words, in the main language, with text effects.
        #[serde(default)]
        text: String,
        /// The node after it; empty to end.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        next: String,
    },
    /// The player chooses one of its options; the line before stays on
    /// screen meanwhile.
    Choice {
        /// Its options, in order.
        #[serde(default, rename = "option")]
        options: Vec<Choosing>,
    },
    /// The game goes on at once to the first route whose condition is met,
    /// or else to `otherwise`. Never seen by the player.
    Branch {
        /// Its routes, tried in order.
        #[serde(default, rename = "route")]
        routes: Vec<Route>,
        /// Where it goes when no route's condition is met; empty to end.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        otherwise: String,
    },
    /// The conversation ends.
    End,
}

/// One of a choice's options.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choosing {
    /// Its words, in the main language.
    #[serde(default)]
    pub text: String,
    /// A line of game code giving yes or no: empty for always.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub condition: String,
    /// When its condition isn't met: shown locked (`true`), or left out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    /// Lines of game code run when it's chosen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<String>,
    /// The node it leads to; empty to end.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to: String,
}

/// One of a branch's routes.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    /// A line of game code giving yes or no.
    #[serde(default)]
    pub condition: String,
    /// The node it leads to.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to: String,
}

#[derive(Serialize, Deserialize)]
struct File {
    format: u32,
    #[serde(flatten)]
    conversation: Conversation,
}

const FORMAT: u32 = 1;

/// Someone who can say a conversation's lines: a name game code's
/// `Speaker` has (`Mira`), and a portrait shown beside their words.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Speaker {
    /// Their name, as game code's `Speaker` has it.
    pub name: String,
    /// The portrait's picture, by its ID; empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub portrait: String,
}

/// Why a conversation's file couldn't be read, in plain words.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationError(pub String);

impl std::fmt::Display for ConversationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A conversation's file's text, refused in plain words when damaged.
pub fn read(text: &str) -> Result<Conversation, ConversationError> {
    let fail = |why: String| Err(ConversationError(why));
    if text.len() > MAX_BYTES {
        return fail("it's too big to be a conversation".to_string());
    }
    let file: File = match toml::from_str(text) {
        Ok(file) => file,
        Err(why) => return fail(format!("it's damaged: {}", why.message())),
    };
    if file.format > FORMAT {
        return fail("it was made by a newer Cascade Engine".to_string());
    }
    let c = file.conversation;
    if c.nodes.len() > MOST_NODES {
        return fail(format!("it has more than {MOST_NODES} nodes"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for node in &c.nodes {
        if !usable_id(&node.id) {
            return fail(format!(
                "\"{}\" can't be a node's ID: use letters, digits and _, starting with a letter",
                node.id
            ));
        }
        if !seen.insert(node.id.as_str()) {
            return fail(format!("it has two nodes called {}", node.id));
        }
        let id = &node.id;
        let long_code = |code: &String| code.chars().count() > LONGEST_CODE;
        if node.effects.len() > MOST_EFFECTS || node.effects.iter().any(long_code) {
            return fail(format!("{id} has too many effects, or one too long"));
        }
        match &node.kind {
            Kind::Line { text, .. } if text.chars().count() > LONGEST_TEXT => {
                return fail(format!(
                    "{id}'s line is longer than {LONGEST_TEXT} characters"
                ));
            }
            Kind::Choice { options } => {
                if options.len() > MOST_WAYS {
                    return fail(format!("{id} has more than {MOST_WAYS} options"));
                }
                for o in options {
                    if o.text.chars().count() > LONGEST_TEXT
                        || long_code(&o.condition)
                        || o.effects.len() > MOST_EFFECTS
                        || o.effects.iter().any(long_code)
                    {
                        return fail(format!("one of {id}'s options is too long"));
                    }
                }
            }
            Kind::Branch { routes, .. }
                if routes.len() > MOST_WAYS || routes.iter().any(|r| long_code(&r.condition)) =>
            {
                return fail(format!("{id} has too many routes, or one too long"));
            }
            _ => {}
        }
    }
    Ok(c)
}

/// Whether `id` can be a node's ID: letters, digits and `_`, starting
/// with a letter, at most 64.
pub fn usable_id(id: &str) -> bool {
    id.len() <= 64
        && id.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A conversation's file's text.
pub fn write(conversation: &Conversation) -> String {
    toml::to_string(&File {
        format: FORMAT,
        conversation: conversation.clone(),
    })
    .unwrap_or_default()
}

impl Conversation {
    /// The node called `id`.
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// `base`, or `base2`, `base3`… whichever no node is called.
    pub fn free_id(&self, base: &str) -> String {
        crate::names::free(base, |id| self.node(id).is_some())
    }
}

/// A line of game code in a conversation, by where it is: a node's
/// effect, an option's condition or effect, a route's condition. Its key
/// names it to the bridge and in mistakes (`check.route1`).
// Each variant's words say what its fields are.
#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    /// The node's effect `n`.
    Effect { node: String, n: usize },
    /// Option `option`'s condition.
    OptionIf { node: String, option: usize },
    /// Option `option`'s effect `n`.
    OptionEffect {
        node: String,
        option: usize,
        n: usize,
    },
    /// Route `route`'s condition.
    RouteIf { node: String, route: usize },
    /// What stands between the `n`th braces in the node's words, or its
    /// option's.
    Words {
        node: String,
        option: Option<usize>,
        n: usize,
    },
}

impl Code {
    /// Its key, the same every time: `node.effect1`, `node.option2.if`,
    /// `node.option2.effect1`, `node.route1.if`.
    pub fn key(&self) -> String {
        match self {
            Code::Effect { node, n } => format!("{node}.effect{}", n + 1),
            Code::OptionIf { node, option } => format!("{node}.option{}.if", option + 1),
            Code::OptionEffect { node, option, n } => {
                format!("{node}.option{}.effect{}", option + 1, n + 1)
            }
            Code::RouteIf { node, route } => format!("{node}.route{}.if", route + 1),
            Code::Words { node, option, n } => match option {
                Some(o) => format!("{node}.option{}.words{}", o + 1, n + 1),
                None => format!("{node}.words{}", n + 1),
            },
        }
    }

    /// Whether it gives yes or no (a condition) rather than doing something.
    pub fn is_question(&self) -> bool {
        matches!(self, Code::OptionIf { .. } | Code::RouteIf { .. })
    }
}

/// Takes the game code out of `conversation`, for a finished game, whose code
/// is compiled ([`cas_code`]): where there was some is still known.
pub fn leave_code_out(conversation: &mut Conversation) {
    let leave_out = |code: &mut String| {
        if !code.trim().is_empty() {
            *code = "code".to_string();
        }
    };
    for node in &mut conversation.nodes {
        node.effects.iter_mut().for_each(leave_out);
        match &mut node.kind {
            Kind::Choice { options } => {
                for option in options {
                    leave_out(&mut option.condition);
                    option.effects.iter_mut().for_each(leave_out);
                }
            }
            Kind::Branch { routes, .. } => {
                for route in routes {
                    leave_out(&mut route.condition);
                }
            }
            _ => {}
        }
    }
}

/// Every line of game code in `conversation`, with its place.
pub fn code(conversation: &Conversation) -> Vec<(Code, String)> {
    let mut found = Vec::new();
    for node in &conversation.nodes {
        let id = node.id.clone();
        let words = |option: Option<usize>, text: &str| {
            let node = node.id.clone();
            let holes = crate::lines::holes(text).into_iter().enumerate();
            holes.map(move |(n, hole)| {
                let node = node.clone();
                (Code::Words { node, option, n }, hole)
            })
        };
        for (n, e) in node.effects.iter().enumerate() {
            if !e.trim().is_empty() {
                found.push((
                    Code::Effect {
                        node: id.clone(),
                        n,
                    },
                    e.clone(),
                ));
            }
        }
        match &node.kind {
            Kind::Line { text, .. } => found.extend(words(None, text)),
            Kind::Choice { options } => {
                for (o, option) in options.iter().enumerate() {
                    found.extend(words(Some(o), &option.text));
                    if !option.condition.trim().is_empty() {
                        found.push((
                            Code::OptionIf {
                                node: id.clone(),
                                option: o,
                            },
                            option.condition.clone(),
                        ));
                    }
                    for (n, e) in option.effects.iter().enumerate() {
                        if !e.trim().is_empty() {
                            found.push((
                                Code::OptionEffect {
                                    node: id.clone(),
                                    option: o,
                                    n,
                                },
                                e.clone(),
                            ));
                        }
                    }
                }
            }
            Kind::Branch { routes, .. } => {
                for (r, route) in routes.iter().enumerate() {
                    // A route with no condition is always taken: no code.
                    if route.condition.trim().is_empty() {
                        continue;
                    }
                    found.push((
                        Code::RouteIf {
                            node: id.clone(),
                            route: r,
                        },
                        route.condition.clone(),
                    ));
                }
            }
            _ => {}
        }
    }
    found
}

/// What a conversation shows the player at a stop.
// Each variant's words say what its fields are.
#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq)]
pub enum Stop {
    /// A line, by its node: who says it and the words.
    Line {
        node: String,
        speaker: String,
        text: String,
    },
    /// Options to choose: each option's place in its node, its words, and
    /// whether it's open (a locked one is shown, but can't be chosen).
    Choices {
        node: String,
        options: Vec<(usize, String, bool)>,
    },
    /// The conversation has ended.
    End,
}

/// What the runtime asks of game code as it walks: a condition's answer
/// (`None` when it's missing or went wrong, which counts as no), and an
/// effect run.
pub trait Game {
    /// The answer to the condition `key` (`check.route1.if`).
    fn ask(&mut self, key: &str) -> Option<bool>;
    /// Runs the effect `key`.
    fn run(&mut self, key: &str);
}

/// Walks `conversation` from the node `from` until something for the
/// player: a line, choices, or the end. Each node reached runs its
/// effects. A branch takes the first route whose condition is met, or
/// `otherwise`; a link to a node that isn't there ends it, and so does
/// going round more than [`MOST_STEPS`] nodes, with why (`trouble`).
pub fn walk(
    conversation: &Conversation,
    from: &str,
    game: &mut dyn Game,
) -> (Stop, Option<String>) {
    let mut at = from.to_string();
    for _ in 0..MOST_STEPS {
        if at.is_empty() {
            return (Stop::End, None);
        }
        let Some(node) = conversation.node(&at) else {
            return (
                Stop::End,
                Some(format!("it leads to {at}, a node it doesn't have")),
            );
        };
        for n in 0..node.effects.len() {
            if !node.effects[n].trim().is_empty() {
                game.run(
                    &Code::Effect {
                        node: at.clone(),
                        n,
                    }
                    .key(),
                );
            }
        }
        match &node.kind {
            Kind::Line { speaker, text, .. } => {
                return (
                    Stop::Line {
                        node: at.clone(),
                        speaker: speaker.clone(),
                        text: text.clone(),
                    },
                    None,
                );
            }
            Kind::Choice { options } => {
                let mut shown = Vec::new();
                for (o, option) in options.iter().enumerate() {
                    let open = option.condition.trim().is_empty()
                        || game
                            .ask(
                                &Code::OptionIf {
                                    node: at.clone(),
                                    option: o,
                                }
                                .key(),
                            )
                            .unwrap_or(false);
                    if open || option.locked {
                        shown.push((o, option.text.clone(), open));
                    }
                }
                if shown.is_empty() {
                    return (Stop::End, Some(format!("{at} has no option to choose")));
                }
                return (
                    Stop::Choices {
                        node: at,
                        options: shown,
                    },
                    None,
                );
            }
            Kind::Branch { routes, otherwise } => {
                // The first route whose condition is met; one with none is
                // always taken, as the page says.
                let taken = (0..routes.len()).find(|r| {
                    routes[*r].condition.trim().is_empty()
                        || game
                            .ask(
                                &Code::RouteIf {
                                    node: at.clone(),
                                    route: *r,
                                }
                                .key(),
                            )
                            .unwrap_or(false)
                });
                at = match taken {
                    Some(r) => routes[r].to.clone(),
                    None => otherwise.clone(),
                };
            }
            Kind::End => return (Stop::End, None),
        }
    }
    (
        Stop::End,
        Some(format!(
            "it went round more than {MOST_STEPS} nodes without the player"
        )),
    )
}

/// After the line at `node`, where the conversation goes.
pub fn after_line(conversation: &Conversation, node: &str) -> String {
    match conversation.node(node).map(|n| &n.kind) {
        Some(Kind::Line { next, .. }) => next.clone(),
        _ => String::new(),
    }
}

/// Choosing option `option` of the choice `node`: runs its effects and
/// gives where it leads, or `None` if it can't be chosen (not there, or
/// locked by its condition).
pub fn choose(
    conversation: &Conversation,
    node: &str,
    option: usize,
    game: &mut dyn Game,
) -> Option<String> {
    let Some(Kind::Choice { options }) = conversation.node(node).map(|n| &n.kind) else {
        return None;
    };
    let chosen = options.get(option)?;
    let open = chosen.condition.trim().is_empty()
        || game
            .ask(
                &Code::OptionIf {
                    node: node.to_string(),
                    option,
                }
                .key(),
            )
            .unwrap_or(false);
    if !open {
        return None;
    }
    for n in 0..chosen.effects.len() {
        if !chosen.effects[n].trim().is_empty() {
            game.run(
                &Code::OptionEffect {
                    node: node.to_string(),
                    option,
                    n,
                }
                .key(),
            );
        }
    }
    Some(chosen.to.clone())
}

/// Every line and option of `conversation` (named `name`) with words, by
/// its key for translations, in its nodes' order: what the Translations
/// grid shows, its main language's words kept in the conversation.
pub fn spoken(name: &str, conversation: &Conversation) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for node in &conversation.nodes {
        match &node.kind {
            Kind::Line { text, .. } if !text.trim().is_empty() => {
                found.push((text_key(name, &node.id, None), text.clone()));
            }
            Kind::Choice { options } => {
                for (o, option) in options.iter().enumerate() {
                    if !option.text.trim().is_empty() {
                        found.push((text_key(name, &node.id, Some(o)), option.text.clone()));
                    }
                }
            }
            _ => {}
        }
    }
    found
}

/// The key of a line's words for translations: `Gardener.firstMeeting`,
/// and an option's `Gardener.menu.option2`.
pub fn text_key(conversation: &str, node: &str, option: Option<usize>) -> String {
    match option {
        Some(o) => format!("{conversation}.{node}.option{}", o + 1),
        None => format!("{conversation}.{node}"),
    }
}

/// The game code that hands the bridge every condition and effect of
/// `conversations` (each with its name), as blocks it can run when the
/// conversation reaches them: a single module whose `init` gives each to
/// `Dialogue.when` (a condition), `Dialogue.does` (an effect) or
/// `Dialogue.says` (what's between a line's braces), keyed
/// `Gardener/check.route1.if`. It goes in the hidden first file, which sees
/// every file's names. Each line written is noted with the conversation
/// and the key it's for, so a mistake Cas finds there is said as theirs:
/// the lines, counted from 1 within the text.
pub fn cas_code(
    conversations: &[(String, Conversation)],
) -> (String, Vec<(usize, String, String)>) {
    let mut text = String::from(
        "import Dialogue from \"game\";\n\nsingle module ConversationCode {\n    init {\n",
    );
    let mut lines = Vec::new();
    let mut line = 5;
    for (name, conversation) in conversations {
        for (place, code) in code(conversation) {
            let key = format!("{name}/{}", place.key());
            let one = code.replace(['\n', '\r'], " ");
            let one = one.trim();
            let written = if matches!(place, Code::Words { .. }) {
                format!("        Dialogue.says(\"{key}\", () {{ return \"{{{one}}}\"; }});\n")
            } else if place.is_question() {
                format!(
                    "        Dialogue.when(\"{key}\", () {{ return {}; }});\n",
                    one.trim_end_matches(';')
                )
            } else {
                let ends = if one.ends_with(';') || one.ends_with('}') {
                    ""
                } else {
                    ";"
                };
                format!("        Dialogue.does(\"{key}\", () {{ {one}{ends} }});\n")
            };
            text.push_str(&written);
            lines.push((line, name.clone(), place.key()));
            line += 1;
        }
    }
    text.push_str("    }\n}\n");
    (text, lines)
}

#[cfg(test)]
#[path = "conversations_tests.rs"]
pub(crate) mod tests;
