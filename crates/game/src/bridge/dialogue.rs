//! Conversations in game code: the states `Conversation` (the game's
//! conversations, by name) and `Speaker` (who can say a line), and the
//! single module `Dialogue`, which starts one (`start`), moves it on
//! (`next`, `choose`), ends it (`close`) and says where it is (`isRunning`,
//! `speaker`, `words`, `options`, `isOpen`). One runs at a time. While one
//! that holds the game runs, the game is held ("Dialogue").
//!
//! A conversation's conditions and effects are game code the editor turns
//! into blocks, handed over as the game starts with `Dialogue.when` and
//! `Dialogue.does` ([`crate::conversations::cas_code`]); the walk calls
//! them as it reaches them. A block that goes wrong counts as no, and is
//! said as a problem naming the conversation and the place. What's between
//! a line's braces (`{Bag.gold}`) is code too (`Dialogue.says`), worked out
//! as the line is reached.
//!
//! What happens is heard as game-wide events at the start of the next
//! tick: `DialogueStarted`, `LineShown`, `ChoicesShown`, `DialogueEnded`.

use super::context::context;
use crate::conversations::{self, Conversation, Stop};
use cas::mlua::{self, Function, Lua};
use std::collections::BTreeMap;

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
    /// The tick it started on: the press that started it doesn't also
    /// move it on.
    pub(super) started: u64,
    /// The choice the keys are on, among those shown.
    pub(super) focus: usize,
    /// What its words' braces hold, as it was reached.
    pub(super) values: Vec<(String, String)>,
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
    /// Game code draws its own box (`Dialogue.useBox(false)`).
    pub(super) own_box: bool,
    /// Each speaker's portrait, by name: a picture's ID.
    pub(super) portraits: BTreeMap<String, String>,
    /// The tick the player's press ended a conversation on: that press
    /// doesn't also start one (a villager's Accept, say), as the press
    /// that starts one doesn't also move it on.
    pub(super) ended_by_player: Option<u64>,
    /// The line the box shows, by conversation and node: a new one types
    /// out again even if its words are the last one's.
    pub(super) box_line: Option<(String, String)>,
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
        "-- The game's conversations.
export state Conversation = [{conversations}];
-- Who speaks in the game's conversations.
export state Speaker = [{speakers}];

-- Talking: one conversation at a time.
export single module Dialogue {{
    -- Starts a conversation, ending the one running.
    method start(Conversation conversation) {{ }}
    -- Moves on from the line shown.
    method next() {{ }}
    -- Takes one of the choices shown, counted from 1.
    method choose(int option) {{ }}
    -- Ends the conversation.
    method close() {{ }}
    -- Whether a conversation is running.
    method bool isRunning() {{ return false; }}
    -- The conversation running, or nothing.
    method Conversation current() {{ return nothing; }}
    -- Who says the line shown, or nothing.
    method Speaker speaker() {{ return nothing; }}
    -- The line shown.
    method string words() {{ return \"\"; }}
    -- The choices shown, in order.
    method Array(string) options() {{ return []; }}
    -- Whether a choice shown can be taken, counted from 1.
    method bool isOpen(int option) {{ return false; }}
    -- Whether the engine's own box shows what's said.
    method useBox(bool shown) {{ }}
    -- The editor's: how a conversation's conditions and effects reach the
    -- engine. Game code never needs them.
    method when(string id, method bool() question) {{ }}
    method does(string id, method() effect) {{ }}
    -- The editor's: how what's between a line's braces reaches the engine.
    method says(string id, method string() worked) {{ }}
}}

-- Sent as a conversation starts.
export event DialogueStarted(Conversation conversation);
-- Sent as a conversation shows a line: who says it, and its words.
export event LineShown(Speaker speaker, string words);
-- Sent as a conversation shows choices.
export event ChoicesShown();
-- Sent as a conversation ends.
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
			useBox = function(_, shown)
				engine.dialogue_use_box(shown == true)
			end,
			isOpen = function(_, option)
				return engine.dialogue_open(tonumber(option) or 0)
			end,
			when = function(_, id, question)
				engine.dialogue_keep(tostring(id), question)
			end,
			says = function(_, id, words)
				engine.dialogue_keep(tostring(id), words)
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
        // Cas's own words, without where in the editor's code it was.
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
        let then = if what == "words" {
            "are shown as written"
        } else {
            "counted as no"
        };
        self.problems.push(format!(
            "The conversation {}'s {what} at {key} went wrong, so {} {then}: {why}",
            self.conversation,
            if what == "words" { "they" } else { "it" },
        ));
    }

    /// What the braces hold in the words of `stop`, each by what's written
    /// there.
    fn values(&mut self, stop: &Stop) -> Vec<(String, String)> {
        let (node, texts): (_, Vec<(Option<usize>, &str)>) = match stop {
            Stop::Line { node, text, .. } => (node, vec![(None, text)]),
            Stop::Choices { node, options } => {
                let texts = options.iter().map(|(o, text, _)| (Some(*o), text.as_str()));
                (node, texts.collect())
            }
            Stop::End => return Vec::new(),
        };
        let mut values: Vec<(String, String)> = Vec::new();
        for (option, text) in texts {
            for (n, hole) in crate::lines::holes(text).into_iter().enumerate() {
                let node = node.clone();
                let key = conversations::Code::Words { node, option, n }.key();
                let Some(block) = self.block(&key).cloned() else {
                    continue;
                };
                match block.call::<String>(()) {
                    Ok(value) => values.push((hole, value)),
                    Err(why) => self.went_wrong("words", &key, &why),
                }
            }
        }
        values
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

    /// Ends the conversation running and lets go of every hold: a saved
    /// game starts with neither.
    pub(super) fn let_go(&mut self) {
        self.end_talk();
        self.holds.clear();
        self.world.held = false;
    }

    /// The words of `talk`'s `node`, or its `option`, in the player's
    /// language, or `own` where the translations have none, their braces
    /// filled.
    fn talk_words(&self, talk: &Talk, node: &str, option: Option<usize>, own: &str) -> String {
        let key = conversations::text_key(&talk.conversation, node, option);
        let found = self.translations.find(&self.language, &key);
        crate::lines::fill(found.as_deref().unwrap_or(own), &talk.values)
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
    let values = match &walked {
        Some((stop, _)) => asking.values(stop),
        None => Vec::new(),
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
        let started = match (&how, &c.dialogue.talk) {
            (Step::Start(_), _) | (_, None) => c.tick,
            (_, Some(talk)) => talk.started,
        };
        let focus = match &stop {
            Stop::Choices { options, .. } => {
                options.iter().position(|(_, _, open)| *open).unwrap_or(0)
            }
            _ => 0,
        };
        let talk = Talk {
            conversation: name.clone(),
            at: stop.clone(),
            started,
            focus,
            values,
        };
        c.dialogue.talk = Some(talk.clone());
        match &stop {
            Stop::Line {
                node,
                speaker,
                text,
            } => {
                let words = c.talk_words(&talk, node, None, text);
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
    let Some(talk) = &c.dialogue.talk else {
        return Vec::new();
    };
    let Stop::Choices { node, options } = &talk.at else {
        return Vec::new();
    };
    options
        .iter()
        .map(|(o, text, open)| (c.talk_words(talk, node, Some(*o), text), *open))
        .collect()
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
            if c.dialogue.ended_by_player == Some(c.tick) {
                return false;
            }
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
        context(lua, |c| {
            showing(c).map_or_else(String::new, |showing| showing.words)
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
    call!(lua, engine, "dialogue_use_box", |lua, shown: bool| {
        context(lua, |c| c.dialogue.own_box = !shown)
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
        } => (speaker.clone(), c.talk_words(talk, node, None, text)),
        _ => (String::new(), String::new()),
    };
    Some(Showing {
        conversation: talk.conversation.clone(),
        speaker,
        words,
        options: shown(c),
    })
}

impl super::context::Context {
    /// Fills the dialogue box's screen for the conversation running (its
    /// words, typing out; who says them and their portrait; the choices,
    /// the one the keys are on lit), or hides it. Before texts type out,
    /// so new words start typing on this tick.
    pub(super) fn show_box(&mut self) {
        use crate::dialogue_box::{self as dbox, path};
        let showing = if self.dialogue.own_box {
            None
        } else {
            showing(self)
        };
        let Some(showing) = showing else {
            self.screens.shown.remove(dbox::SCREEN);
            self.dialogue.box_line = None;
            return;
        };
        self.screens.shown.insert(dbox::SCREEN.to_string());
        let choosing = !showing.options.is_empty();
        let portrait = self
            .dialogue
            .portraits
            .get(&showing.speaker)
            .cloned()
            .unwrap_or_default();
        let speaking = !showing.speaker.is_empty();
        // Choices keep the line before them on screen.
        let line = match self.dialogue.talk.as_ref().map(|t| &t.at) {
            Some(Stop::Line { node, .. }) => Some((showing.conversation.clone(), node.clone())),
            _ => None,
        };
        if line.is_some() && line != self.dialogue.box_line {
            self.screens.typing.remove(&path(dbox::WORDS));
            self.dialogue.box_line = line;
        }
        if !choosing {
            self.screens
                .texts
                .insert(path(dbox::WORDS), showing.words.clone());
            self.screens
                .texts
                .insert(path(dbox::NAME), showing.speaker.clone());
            self.screens.parts.insert(path(dbox::NAME), speaking);
            self.screens
                .parts
                .insert(path(dbox::PORTRAIT), !portrait.is_empty());
            self.screens
                .pictures
                .insert(path(dbox::PORTRAIT), portrait.clone());
            let shift = if portrait.is_empty() {
                dbox::NO_PORTRAIT_SHIFT
            } else {
                0.0
            };
            for part in [dbox::NAME, dbox::WORDS] {
                self.screens.looks.entry(path(part)).or_default().offset = [shift, 0.0];
            }
        }
        self.screens.parts.insert(path(dbox::CHOICES), choosing);
        let focus = self.dialogue.talk.as_ref().map_or(0, |t| t.focus);
        let items = showing
            .options
            .iter()
            .enumerate()
            .map(|(n, (words, open))| {
                // A locked choice is greyed, in no language's words.
                if !*open {
                    let colour = if n == focus {
                        dbox::LOCKED_FOCUS_COLOUR
                    } else {
                        dbox::LOCKED_COLOUR
                    };
                    return format!("[colour={colour}]{words}[/colour]");
                }
                let words = words.clone();
                if n == focus {
                    format!("[colour={}]{words}[/colour]", dbox::FOCUS_COLOUR)
                } else {
                    words
                }
            })
            .collect();
        self.screens.items.insert(path(dbox::CHOICES), items);
    }
}

/// What the player did to the box this tick, from the frame.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Player {
    Accept,
    /// A click on the box: moves on from a line, never takes a choice.
    Click,
    Up,
    Down,
    Chose(usize),
}

/// The player moving the conversation on through the box: the Accept
/// action (Jump in a game without one) or a click on the box finishes the
/// words typing, then moves on from a line or takes the choice the keys
/// are on; Move up and down moves between choices; a click on a choice
/// takes it. Not on the tick it started, nor while game code draws its
/// own box. A choice's button is the engine's, never heard by game code.
pub(super) fn play(lua: &Lua) -> mlua::Result<()> {
    use crate::dialogue_box::{self as dbox, path};
    let did = context(lua, |c| {
        let chose = c
            .frame
            .pressed
            .iter()
            .find(|p| p.heard == dbox::CHOSE)
            .map(|p| p.item);
        c.frame.pressed.retain(|p| p.heard != dbox::CHOSE);
        let talk = c.dialogue.talk.as_ref()?;
        if c.dialogue.own_box || c.tick <= talk.started {
            return None;
        }
        let accept = if c.frame.has("Accept") {
            c.frame.get("Accept")
        } else {
            c.frame.get("Jump")
        };
        let on_box = c.frame.button.pressed
            && c.frame
                .pointed
                .as_deref()
                .is_some_and(|p| p.starts_with(&format!("{}.", dbox::SCREEN)));
        let moving = c.frame.get("Move");
        if let Some(n) = chose {
            Some(Player::Chose(n))
        } else if accept.pressed {
            Some(Player::Accept)
        } else if on_box {
            Some(Player::Click)
        } else if moving.pressed && moving.axis[1] > 0.5 {
            Some(Player::Up)
        } else if moving.pressed && moving.axis[1] < -0.5 {
            Some(Player::Down)
        } else {
            None
        }
    })?;
    let Some(did) = did else {
        return Ok(());
    };
    // What to do, worked out with the context; game code called after.
    let then = context(lua, |c| {
        let words = path(dbox::WORDS);
        let typing = c
            .screens
            .typing
            .get(&words)
            .is_some_and(|t| !t.done && t.shown < t.total);
        let talk = c.dialogue.talk.as_mut()?;
        match (&talk.at, did) {
            (Stop::Line { .. }, Player::Accept | Player::Click) if typing => {
                if let Some(t) = c.screens.typing.get_mut(&words) {
                    t.seconds = f64::INFINITY;
                    t.shown = t.total;
                }
                None
            }
            (Stop::Line { .. }, Player::Accept | Player::Click) => Some(Step::Next),
            (Stop::Choices { options, .. }, Player::Accept) => options
                .get(talk.focus)
                .filter(|o| o.2)
                .map(|_| Step::Choose(talk.focus)),
            (Stop::Choices { options, .. }, Player::Chose(n)) => {
                options.get(n).filter(|o| o.2).map(|_| Step::Choose(n))
            }
            (Stop::Choices { options, .. }, Player::Up) => {
                talk.focus = talk
                    .focus
                    .checked_sub(1)
                    .unwrap_or(options.len().saturating_sub(1));
                None
            }
            (Stop::Choices { options, .. }, Player::Down) => {
                talk.focus = (talk.focus + 1) % options.len().max(1);
                None
            }
            _ => None,
        }
    })?;
    let Some(how) = then else {
        return Ok(());
    };
    step(lua, how)?;
    context(lua, |c| {
        if c.dialogue.talk.is_none() {
            c.dialogue.ended_by_player = Some(c.tick);
        }
    })
}
