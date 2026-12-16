//! Conversations in game code: the states `Conversation` (the game's
//! conversations, by name) and `Speaker` (who can say a line), and the
//! single module `Dialogue`, which starts one (`start`), moves it on
//! (`next`, `choose`), ends it (`close`) and says where it is (`isRunning`,
//! `speaker`, `words`, `options`, `isOpen`). One runs at a time. While one
//! that holds the game runs, the game is held ("Dialogue").
//!
//! A conversation's conditions and effects are game code the editor turns
//! into blocks, handed over as the game starts with `Dialogue.when` and
//! `Dialogue.does` ([`crate::conversations::veer_code`]); the walk calls
//! them as it reaches them. A block that goes wrong counts as no, and is
//! said as a problem naming the conversation and the place.
//!
//! What happens is heard as game-wide events at the start of the next
//! tick: `DialogueStarted`, `LineShown`, `ChoicesShown`, `DialogueEnded`.

use super::context::context;
use crate::conversations::{self, Conversation, Stop};
use std::collections::BTreeMap;
use veer::mlua::{self, Function, Lua};

/// Options standing in when the game has no conversations, or speakers.
const NO_CONVERSATIONS: &str = "NoConversationsYet";
const NO_SPEAKERS: &str = "NoSpeakersYet";
/// Why the game is held while a conversation runs.
pub(super) const HOLD: &str = "Dialogue";
/// The most blocks kept.
const MOST_BLOCKS: usize = 100_000;
/// The most events kept for the next tick.
const MOST_TOLD: usize = 256;

/// The conversation running.
#[derive(Debug, Clone)]
pub(super) struct Talk {
    /// Its name.
    pub(super) conversation: String,
    /// Where it waits for the player: a line or choices.
    pub(super) at: Stop,
}

/// What the game's conversations need while it runs.
#[derive(Default)]
pub(super) struct Dialogue {
    /// The game's conversations, by name.
    pub(super) conversations: BTreeMap<String, Conversation>,
    /// Their conditions and effects as game code's blocks, by
    /// `Gardener/check.route1.if`.
    pub(super) blocks: BTreeMap<String, Function>,
    /// The conversation running, if one is.
    pub(super) talk: Option<Talk>,
    /// Whether a walk is calling game code now: `start`, `next` and
    /// `choose` wait for it to finish.
    pub(super) walking: bool,
    /// `close` asked for during a walk, done once it ends.
    pub(super) closing: bool,
    /// The events for the start of the next tick.
    pub(super) told: Vec<Heard>,
    /// Problems to say, as they happened.
    pub(super) problems: Vec<String>,
}

/// One of the dialogue's game-wide events.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Heard {
    pub(super) event: &'static str,
    /// The state of the option it carries (`Conversation`, `Speaker`), if
    /// it carries one, and the option's name: none for a line no one says.
    pub(super) state: Option<&'static str>,
    pub(super) name: Option<String>,
    /// The words it carries, if any.
    pub(super) words: Option<String>,
}

/// Its states and module in game code's library.
pub(super) fn library(conversations: &[String], speakers: &[String]) -> String {
    let conversations = super::library::options(conversations, NO_CONVERSATIONS);
    let speakers = super::library::options(speakers, NO_SPEAKERS);
    format!(
        "-- The game's conversations, and who speaks in them.
export state Conversation = [{conversations}];
export state Speaker = [{speakers}];

-- Talking: one conversation at a time.
export single module Dialogue {{
    method start(Conversation conversation) {{ }}
    method next() {{ }}
    method choose(int option) {{ }}
    method close() {{ }}
    method bool isRunning() {{ return false; }}
    method Conversation current() {{ return nothing; }}
    method Speaker speaker() {{ return nothing; }}
    method string words() {{ return \"\"; }}
    method Array(string) options() {{ return []; }}
    method bool isOpen(int option) {{ return false; }}
    -- The editor's: how a conversation's conditions and effects reach the
    -- engine. Game code never needs them.
    method when(string id, method bool() question) {{ }}
    method does(string id, method() effect) {{ }}
}}

-- A conversation started, showed a line, showed choices, and ended.
export event DialogueStarted(Conversation conversation);
export event LineShown(Speaker speaker, string words);
export event ChoicesShown();
export event DialogueEnded(Conversation conversation);

"
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local named = E.named
local CONVERSATIONS = "the game's conversations, like `Conversation.Gardener`"

return {
	hosted = {
		Dialogue = {
			start = function(_, conversation)
				engine.dialogue_start(named(conversation, "Dialogue.start( … )", CONVERSATIONS))
			end,
			next = function(_)
				engine.dialogue_next()
			end,
			choose = function(_, option)
				engine.dialogue_choose(tonumber(option) or 0)
			end,
			close = function(_)
				engine.dialogue_close()
			end,
			isRunning = function(_)
				return engine.dialogue_running()
			end,
			current = function(_)
				return E.option("Conversation", engine.dialogue_current())
			end,
			speaker = function(_)
				return E.option("Speaker", engine.dialogue_speaker())
			end,
			words = function(_)
				return engine.dialogue_words()
			end,
			options = function(_)
				return V.list(engine.dialogue_options(), "string")
			end,
			isOpen = function(_, option)
				return engine.dialogue_open(tonumber(option) or 0)
			end,
			when = function(_, id, question)
				engine.dialogue_keep(tostring(id), question)
			end,
			does = function(_, id, effect)
				engine.dialogue_keep(tostring(id), effect)
			end,
		},
	},
}
"#;

/// Asks game code's blocks for one conversation as it's walked.
struct Asking<'a> {
    conversation: &'a str,
    blocks: &'a BTreeMap<String, Function>,
    problems: Vec<String>,
}

impl Asking<'_> {
    fn block(&self, key: &str) -> Option<&Function> {
        self.blocks.get(&format!("{}/{key}", self.conversation))
    }

    fn went_wrong(&mut self, what: &str, key: &str, why: &mlua::Error) {
        let why = why.to_string();
        let why = why.lines().next().unwrap_or("").trim();
        // Veer's own words, without where in the editor's code it was.
        let why = why.strip_prefix("runtime error: ").unwrap_or(why);
        let why = match why.split_once(": ") {
            Some((place, rest))
                if place.rsplit_once(':').is_some_and(|(_, line)| {
                    !line.is_empty() && line.chars().all(|c| c.is_ascii_digit())
                }) && !place.contains(' ') =>
            {
                rest
            }
            _ => why,
        };
        self.problems.push(format!(
            "The conversation {}'s {what} at {key} went wrong, so it counted as no: {why}",
            self.conversation
        ));
    }
}

impl conversations::Game for Asking<'_> {
    fn ask(&mut self, key: &str) -> Option<bool> {
        let block = self.block(key)?.clone();
        match block.call::<Option<bool>>(()) {
            Ok(answer) => answer,
            Err(why) => {
                self.went_wrong("condition", key, &why);
                None
            }
        }
    }

    fn run(&mut self, key: &str) {
        let Some(block) = self.block(key).cloned() else {
            return;
        };
        if let Err(why) = block.call::<()>(()) {
            self.went_wrong("effect", key, &why);
        }
    }
}

/// How a walk moves on from where the conversation is.
enum Step {
    Start(String),
    Next,
    Choose(usize),
}

impl super::context::Context {
    fn heard(
        &mut self,
        event: &'static str,
        state: Option<&'static str>,
        name: Option<String>,
        words: Option<String>,
    ) {
        if self.dialogue.told.len() < MOST_TOLD {
            self.dialogue.told.push(Heard {
                event,
                state,
                name,
                words,
            });
        }
    }

    /// Ends the conversation running, if one is, letting go of the game.
    fn end_talk(&mut self) {
        if let Some(talk) = self.dialogue.talk.take() {
            self.holds.remove(HOLD);
            self.world.held = !self.holds.is_empty();
            self.heard(
                "DialogueEnded",
                Some("Conversation"),
                Some(talk.conversation),
                None,
            );
        }
    }

    /// The words of `key` in the player's language, or `own` where the
    /// translations have none.
    pub(super) fn talk_words(&self, key: &str, own: &str) -> String {
        self.translations
            .find(&self.language, key)
            .unwrap_or_else(|| own.to_string())
    }
}

/// Walks the conversation one step, calling game code's blocks with nothing
/// borrowed, then notes where it stopped and what game code hears.
fn step(lua: &Lua, how: Step) -> mlua::Result<()> {
    // What the walk needs, taken out while it runs.
    let taken = context(lua, |c| {
        if c.dialogue.walking {
            c.dialogue.problems.push(
                "Dialogue.start, next and choose can't be used inside a conversation's condition \
                 or effect: the conversation is moving on already."
                    .to_string(),
            );
            return None;
        }
        let (name, from) = match &how {
            Step::Start(name) => (name.clone(), None),
            _ => {
                let talk = c.dialogue.talk.as_ref()?;
                (talk.conversation.clone(), Some(talk.at.clone()))
            }
        };
        let conversation = c.dialogue.conversations.get(&name)?.clone();
        if matches!(how, Step::Next) && !matches!(from, Some(Stop::Line { .. })) {
            return None;
        }
        if matches!(how, Step::Choose(_)) && !matches!(from, Some(Stop::Choices { .. })) {
            return None;
        }
        c.dialogue.walking = true;
        Some((
            name,
            conversation,
            from,
            std::mem::take(&mut c.dialogue.blocks),
        ))
    })?;
    let Some((name, conversation, from, blocks)) = taken else {
        return Ok(());
    };
    let mut asking = Asking {
        conversation: &name,
        blocks: &blocks,
        problems: Vec::new(),
    };
    let walked = match (&how, &from) {
        (Step::Start(_), _) => Some(conversations::walk(
            &conversation,
            &conversation.start,
            &mut asking,
        )),
        (Step::Next, Some(Stop::Line { node, .. })) => {
            let next = conversations::after_line(&conversation, node);
            Some(conversations::walk(&conversation, &next, &mut asking))
        }
        (Step::Choose(n), Some(Stop::Choices { node, options })) => options
            .get(*n)
            .and_then(|(o, _, open)| {
                open.then(|| conversations::choose(&conversation, node, *o, &mut asking))
                    .flatten()
            })
            .map(|to| conversations::walk(&conversation, &to, &mut asking)),
        _ => None,
    };
    let problems = asking.problems;
    context(lua, |c| {
        c.dialogue.walking = false;
        c.dialogue.blocks = blocks;
        c.dialogue.problems.extend(problems);
        let Some((stop, trouble)) = walked else {
            if std::mem::take(&mut c.dialogue.closing) {
                c.end_talk();
            }
            return;
        };
        if let Some(trouble) = trouble {
            c.dialogue
                .problems
                .push(format!("The conversation {name} stopped: {trouble}."));
        }
        if let Step::Start(_) = how {
            // One at a time: a new one ends the one running.
            c.end_talk();
            if conversation.holds_game {
                c.holds.insert(HOLD.to_string());
                c.world.held = true;
            }
            c.heard(
                "DialogueStarted",
                Some("Conversation"),
                Some(name.clone()),
                None,
            );
        }
        c.dialogue.talk = Some(Talk {
            conversation: name.clone(),
            at: stop.clone(),
        });
        match &stop {
            Stop::Line {
                node,
                speaker,
                text,
            } => {
                let words = c.talk_words(&conversations::text_key(&name, node, None), text);
                let speaker = (!speaker.is_empty()).then(|| speaker.clone());
                c.heard("LineShown", Some("Speaker"), speaker, Some(words));
            }
            Stop::Choices { .. } => c.heard("ChoicesShown", None, None, None),
            Stop::End => c.end_talk(),
        }
        if std::mem::take(&mut c.dialogue.closing) {
            c.end_talk();
        }
    })
}

/// The choices shown now, each with its words and whether it's open.
fn shown(c: &super::context::Context) -> Vec<(String, bool)> {
    match &c.dialogue.talk {
        Some(Talk {
            conversation,
            at: Stop::Choices { node, options },
        }) => options
            .iter()
            .map(|(o, text, open)| {
                let key = conversations::text_key(conversation, node, Some(*o));
                (c.talk_words(&key, text), *open)
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Game code's `choose(n)` and `isOpen(n)` count options from 1.
fn from_one(option: f64) -> Option<usize> {
    (option.is_finite() && option >= 1.0 && option.fract() == 0.0 && option <= 1e6)
        .then(|| option as usize - 1)
}

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "dialogue_start", |lua, name: String| {
        let known = context(lua, |c| {
            let known = c.dialogue.conversations.contains_key(&name);
            if !known {
                c.dialogue.problems.push(format!(
                    "Dialogue.start: the game has no conversation called {name}. Its conversations are \
                     made in the Conversations page."
                ));
            }
            known
        })?;
        if known {
            step(lua, Step::Start(name))?;
        }
        Ok(())
    });
    call!(lua, engine, "dialogue_next", |lua, (): ()| {
        step(lua, Step::Next)
    });
    call!(lua, engine, "dialogue_choose", |lua, option: f64| {
        match from_one(option) {
            Some(n) => step(lua, Step::Choose(n)),
            None => Ok(()),
        }
    });
    call!(lua, engine, "dialogue_close", |lua, (): ()| {
        context(lua, |c| {
            if c.dialogue.walking {
                c.dialogue.closing = true;
            } else {
                c.end_talk();
            }
        })
    });
    call!(lua, engine, "dialogue_running", |lua, (): ()| {
        context(lua, |c| c.dialogue.talk.is_some())
    });
    call!(lua, engine, "dialogue_current", |lua, (): ()| {
        context(lua, |c| {
            c.dialogue.talk.as_ref().map(|t| t.conversation.clone())
        })
    });
    call!(lua, engine, "dialogue_speaker", |lua, (): ()| {
        context(lua, |c| match &c.dialogue.talk {
            Some(Talk {
                at: Stop::Line { speaker, .. },
                ..
            }) if !speaker.is_empty() => Some(speaker.clone()),
            _ => None,
        })
    });
    call!(lua, engine, "dialogue_words", |lua, (): ()| {
        context(lua, |c| match &c.dialogue.talk {
            Some(Talk {
                conversation,
                at: Stop::Line { node, text, .. },
            }) => c.talk_words(&conversations::text_key(conversation, node, None), text),
            _ => String::new(),
        })
    });
    call!(lua, engine, "dialogue_options", |lua, (): ()| {
        context(lua, |c| {
            shown(c)
                .into_iter()
                .map(|(words, _)| words)
                .collect::<Vec<_>>()
        })
    });
    call!(lua, engine, "dialogue_open", |lua, option: f64| {
        context(lua, |c| {
            from_one(option)
                .and_then(|n| shown(c).get(n).map(|(_, open)| *open))
                .unwrap_or(false)
        })
    });
    call!(lua, engine, "dialogue_keep", |lua,
                                         (id, block): (
        String,
        Function
    )| {
        context(lua, |c| {
            if c.dialogue.blocks.len() < MOST_BLOCKS || c.dialogue.blocks.contains_key(&id) {
                c.dialogue.blocks.insert(id, block);
            }
        })
    });
    Ok(())
}

/// The conversation running, as the player sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Showing {
    /// The conversation's name.
    pub conversation: String,
    /// Who says the line shown, by name: empty for none, or for choices.
    pub speaker: String,
    /// The line's words in the player's language: empty for choices.
    pub words: String,
    /// The choices shown, each with its words and whether it can be
    /// chosen: none for a line.
    pub options: Vec<(String, bool)>,
}

/// What [`Showing`] the context has.
pub(super) fn showing(c: &super::context::Context) -> Option<Showing> {
    let talk = c.dialogue.talk.as_ref()?;
    let (speaker, words) = match &talk.at {
        Stop::Line {
            node,
            speaker,
            text,
        } => (
            speaker.clone(),
            c.talk_words(
                &conversations::text_key(&talk.conversation, node, None),
                text,
            ),
        ),
        _ => (String::new(), String::new()),
    };
    Some(Showing {
        conversation: talk.conversation.clone(),
        speaker,
        words,
        options: shown(c),
    })
}
