//! Pages of states: what a model plays in each, and the arrows that say when one
//! goes to another. A page has one part for all of the model, and may have more
//! over some of its bones, such as the arms. It says the same few things to what
//! plays as code does, and code that plays something itself comes first.

use crate::mixes::Number;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A file's extension.
pub const EXTENSION: &str = "cstates";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes one may have.
pub const MAX_BYTES: usize = 1 << 20;
/// The most parts a page may have.
pub const MOST_PARTS: usize = 8;
/// The most states a part may have.
pub const MOST_STATES: usize = 128;
/// The most arrows a part may have.
pub const MOST_ARROWS: usize = 512;
/// The most that one arrow asks.
pub const MOST_ASKED: usize = 8;
/// How long something asked for waits for an arrow it can take, in seconds.
pub const WAITS: f32 = 0.25;
/// The longest anything here takes, in seconds.
pub const LONGEST: f32 = 60.0;
/// The most arrows taken one after another in a tick.
const AT_ONCE: usize = 8;

/// What an arrow asks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum When {
    /// Code or a flow asked for this.
    Asked(String),
    /// What's played has come to its end.
    Ended,
    /// It's as near its end as the arrow eases over, so the next is all the way in
    /// as it ends.
    Nearly,
    /// A number's more than this.
    Over(Number, f32),
    /// A number's less than this.
    Under(Number, f32),
    /// A switch is on, or it isn't.
    Is(Fact, bool),
}

/// Something that's so or isn't.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fact {
    /// It stands on something.
    Ground,
    /// It swims.
    Swims,
    /// It crouches.
    Crouches,
    /// A switch of the game's own: a field of a component, `Hero.armed`.
    Own(String),
}

/// An arrow from one state to another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Arrow {
    /// The state it goes from: empty for any.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub from: String,
    /// The state it goes to.
    pub to: String,
    /// All that has to be so for it to be taken.
    pub when: Vec<When>,
    /// For how long that has to be so, in seconds.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub lasting: f32,
    /// How long it eases over, in seconds.
    #[serde(with = "crate::short")]
    pub eases: f32,
    /// How far into what's next it starts, in seconds.
    #[serde(with = "crate::short", skip_serializing_if = "is_nothing")]
    pub starts_at: f32,
    /// It waits for what's played to end, whatever else is so.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waits: bool,
}

impl Default for Arrow {
    fn default() -> Self {
        Self {
            from: String::new(),
            to: String::new(),
            when: Vec::new(),
            lasting: 0.0,
            eases: crate::moves3::EASES,
            starts_at: 0.0,
            waits: false,
        }
    }
}

/// A state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct State {
    /// Its name.
    pub name: String,
    /// The animation or the mix it plays, as code calls it: empty for none, and
    /// what's under a part over some bones is seen.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plays: String,
    /// How fast: 1 as made.
    #[serde(with = "crate::short", skip_serializing_if = "is_one")]
    pub speed: f32,
    /// It's played to its end: no arrow breaks it off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
    /// Where it is on the page.
    #[serde(with = "crate::short")]
    pub at: [f32; 2],
}

impl Default for State {
    fn default() -> Self {
        Self {
            name: String::new(),
            plays: String::new(),
            speed: 1.0,
            whole: false,
            at: [0.0; 2],
        }
    }
}

/// States that go from one to another: of the whole model, or over a bone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Part {
    /// What it's called.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The bone it plays over, with all that's on it: empty for the whole model.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub bone: String,
    /// The state it starts in: the first, if there's none by this name.
    pub starts: String,
    /// Its states.
    #[serde(rename = "state", skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<State>,
    /// Its arrows, those looked at first first.
    #[serde(rename = "arrow", skip_serializing_if = "Vec::is_empty")]
    pub arrows: Vec<Arrow>,
}

/// A page of states.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct States {
    /// The format its file has.
    pub format: u32,
    /// The key of the model it's made with.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// What can be asked for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<String>,
    /// Its parts, the whole model's first.
    #[serde(rename = "part", skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
}

fn is_nothing(v: &f32) -> bool {
    *v == 0.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

impl Default for States {
    fn default() -> Self {
        Self {
            format: FORMAT,
            model: String::new(),
            asks: Vec::new(),
            parts: vec![Part::default()],
        }
    }
}

impl Part {
    /// The state called `name`.
    pub fn state(&self, name: &str) -> Option<&State> {
        self.states.iter().find(|state| state.name == name)
    }

    /// The state it starts in.
    pub fn first(&self) -> Option<&State> {
        self.state(&self.starts).or(self.states.first())
    }

    /// Has the state `was` be called `name`, and all that says so follow.
    pub fn rename(&mut self, was: &str, name: &str) {
        let follow = |said: &mut String| {
            if said == was {
                *said = name.to_string();
            }
        };
        follow(&mut self.starts);
        self.states.iter_mut().for_each(|s| follow(&mut s.name));
        for arrow in &mut self.arrows {
            follow(&mut arrow.from);
            follow(&mut arrow.to);
        }
    }

    /// Takes the state `name` away, and its arrows with it.
    pub fn take_away(&mut self, name: &str) {
        self.states.retain(|state| state.name != name);
        self.arrows.retain(|a| a.from != name && a.to != name);
    }
}

impl States {
    /// Every number brought to one it can have.
    pub fn tidy(&mut self) {
        let fine = |v: f32, or: f32, ends: [f32; 2]| {
            if v.is_finite() {
                v.clamp(ends[0], ends[1])
            } else {
                or
            }
        };
        self.parts.truncate(MOST_PARTS);
        if self.parts.is_empty() {
            self.parts.push(Part::default());
        }
        for part in &mut self.parts {
            part.states.truncate(MOST_STATES);
            part.arrows.truncate(MOST_ARROWS);
            for state in &mut part.states {
                state.speed = fine(state.speed, 1.0, crate::moves3::SPEEDS);
                state.at = state.at.map(|v| fine(v, 0.0, [-1.0e6, 1.0e6]));
            }
            for arrow in &mut part.arrows {
                arrow.when.truncate(MOST_ASKED);
                arrow.eases = fine(arrow.eases, 0.0, [0.0, crate::moves3::MOST_EASE]);
                arrow.lasting = fine(arrow.lasting, 0.0, [0.0, LONGEST]);
                arrow.starts_at = fine(arrow.starts_at, 0.0, [0.0, LONGEST]);
                for when in &mut arrow.when {
                    if let When::Over(_, than) | When::Under(_, than) = when {
                        *than = fine(*than, 0.0, [-1.0e6, 1.0e6]);
                    }
                }
            }
        }
    }

    /// Has every state that plays what `renames` names, old to new, play it still:
    /// whether any does.
    pub fn rename_plays(&mut self, renames: &BTreeMap<String, String>) -> bool {
        let mut changed = false;
        for state in self.parts.iter_mut().flat_map(|part| &mut part.states) {
            if let Some(now) = renames.get(&state.plays) {
                state.plays.clone_from(now);
                changed = true;
            }
        }
        changed
    }

    /// The game's own numbers and switches it goes by, each a field of a
    /// component.
    pub fn own_numbers(&self) -> BTreeSet<&str> {
        let whens = self.parts.iter().flat_map(|part| &part.arrows);
        let own = whens.flat_map(|arrow| &arrow.when).filter_map(|w| match w {
            When::Over(Number::Own(name), _) | When::Under(Number::Own(name), _) => {
                Some(name.as_str())
            }
            When::Is(Fact::Own(name), _) => Some(name.as_str()),
            _ => None,
        });
        own.collect()
    }

    /// What's wrong with it, in words, for a model that can play what `plays` says
    /// and has the bones `has`.
    pub fn troubles(
        &self,
        plays: &dyn Fn(&str) -> bool,
        has: &dyn Fn(&str) -> bool,
    ) -> Vec<String> {
        let mut found = Vec::new();
        for (n, part) in self.parts.iter().enumerate() {
            if n > 0 && !has(&part.bone) {
                let bone = match part.bone.as_str() {
                    "" => "no bone chosen".to_string(),
                    bone => format!("the bone {bone}, which the model hasn't got"),
                };
                found.push(format!("The part {} is over {bone}.", part.name));
            }
            for state in &part.states {
                if !state.plays.is_empty() && !plays(&state.plays) {
                    found.push(format!(
                        "The state {} plays {}, which the model hasn't got.",
                        state.name, state.plays
                    ));
                }
            }
            for arrow in &part.arrows {
                let ways = [&arrow.from, &arrow.to];
                let gone = ways
                    .into_iter()
                    .find(|n| !n.is_empty() && part.state(n).is_none());
                if let Some(gone) = gone {
                    found.push(format!("An arrow goes by the state {gone}, which is gone."));
                }
                for when in &arrow.when {
                    if let When::Asked(ask) = when
                        && !self.asks.contains(ask)
                    {
                        found.push(format!(
                            "The arrow to {} is for {ask}, which can't be asked for any more.",
                            arrow.to
                        ));
                    }
                }
            }
        }
        found
    }
}

/// Reads a page of states.
pub fn read(text: &str) -> Result<States, String> {
    if text.len() > MAX_BYTES {
        return Err("it's too big".into());
    }
    let mut states: States = toml::from_str(text).map_err(|why| why.message().to_string())?;
    if states.format > FORMAT {
        return Err("it's from a newer version of the engine".into());
    }
    states.tidy();
    Ok(states)
}

/// `states` as a file.
pub fn write(states: &States) -> String {
    toml::to_string(states).unwrap_or_default()
}

/// What a page of states knows of whoever it moves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Knows {
    /// How fast it goes: to its right, up and ahead.
    pub moving: [f32; 3],
    /// It stands on something.
    pub ground: bool,
    /// It swims.
    pub swims: bool,
    /// It crouches.
    pub crouches: bool,
    /// The game's own numbers, a switch that's on being 1.
    pub own: BTreeMap<String, f32>,
}

impl Knows {
    /// What `number` is.
    pub fn number(&self, number: &Number) -> f32 {
        crate::mixes::number(number, self.moving, &self.own)
    }

    /// Whether `fact` is so.
    pub fn is(&self, fact: &Fact) -> bool {
        match fact {
            Fact::Ground => self.ground,
            Fact::Swims => self.swims,
            Fact::Crouches => self.crouches,
            Fact::Own(name) => self.own.get(name).is_some_and(|v| *v != 0.0),
        }
    }
}

/// What a part of a page plays, as it's now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Now {
    /// It has come to its end.
    pub ended: bool,
    /// How long till it does, in seconds: more than any for one that goes round.
    pub left: f32,
}

/// Something that has only begun.
const BEGUN: Now = Now {
    ended: false,
    left: f32::MAX,
};

/// Where one part of a page is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct At {
    state: String,
    /// For how long what each arrow asks has been so, by its place.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    held: BTreeMap<u32, f32>,
    /// Code plays something itself: this part does nothing till that's over.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    lets_go: bool,
    /// It has been handed back, and plays what its state does again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    again: bool,
}

/// Where a page of states is, for one model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Running {
    /// Each part, once it's started.
    parts: Vec<At>,
    /// What was asked for, and how long it still waits.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    asked: BTreeMap<String, f32>,
}

/// What a page has a part of the model do.
#[derive(Debug, Clone, PartialEq)]
pub struct Goes<'a> {
    /// Which part of the page.
    pub part: usize,
    /// The state it's in now.
    pub state: &'a State,
    /// How long it eases over: none for as the animation says.
    pub eases: Option<f32>,
    /// How far in it starts.
    pub starts_at: f32,
}

impl Running {
    /// Asks for `ask`: it waits a moment for an arrow it can take.
    pub fn ask(&mut self, ask: &str) {
        self.asked.insert(ask.to_string(), WAITS);
    }

    /// The state the part `n` is in: empty before it's started.
    pub fn state(&self, n: usize) -> &str {
        self.parts.get(n).map_or("", |at| &at.state)
    }

    /// Whether code has the part `n` in hand.
    pub(crate) fn is_in_hand(&self, n: usize) -> bool {
        self.parts.get(n).is_some_and(|at| at.lets_go)
    }

    /// Has the part `n` do nothing while code plays something itself, till that's
    /// over, or go on from the state it was in.
    pub fn hand(&mut self, n: usize, to_code: bool) {
        if self.parts.len() <= n {
            self.parts.resize_with(n + 1, At::default);
        }
        let at = &mut self.parts[n];
        at.again = !to_code && at.lets_go;
        at.lets_go = to_code;
        at.held.clear();
    }

    /// Goes on by `seconds`, `now` telling what each part plays: what each part
    /// that goes to another state does.
    pub fn step<'a>(
        &mut self,
        states: &'a States,
        knows: &Knows,
        now: &dyn Fn(usize) -> Now,
        seconds: f32,
    ) -> Vec<Goes<'a>> {
        let mut goes = Vec::new();
        // What each part took: it's there for the others in the same tick.
        let mut taken = BTreeSet::new();
        self.parts.resize_with(states.parts.len(), At::default);
        for (n, part) in states.parts.iter().enumerate() {
            let at = &mut self.parts[n];
            if part.state(&at.state).is_none() {
                // The page starts, or was changed while it's played.
                let Some(first) = part.first() else {
                    continue;
                };
                *at = At {
                    state: first.name.clone(),
                    lets_go: at.lets_go,
                    ..At::default()
                };
                at.again = !at.lets_go;
            }
            let mut plays = now(n);
            if at.lets_go && plays.ended {
                (at.lets_go, at.again) = (false, true);
            }
            if at.lets_go {
                continue;
            }
            if std::mem::take(&mut at.again) {
                goes.extend(part.state(&at.state).map(|state| Goes {
                    part: n,
                    state,
                    eases: None,
                    starts_at: 0.0,
                }));
                plays = BEGUN;
            }
            let mut all = seconds;
            let mut asked = self.asked.clone();
            for _ in 0..AT_ONCE {
                let Some(arrow) = at.arrow(part, knows, &asked, plays, all) else {
                    break;
                };
                let Some(to) = part.state(&arrow.to) else {
                    break;
                };
                for when in &arrow.when {
                    if let When::Asked(ask) = when {
                        asked.remove(ask);
                        taken.insert(ask.as_str());
                    }
                }
                *at = At {
                    state: to.name.clone(),
                    ..At::default()
                };
                goes.retain(|goes: &Goes<'_>| goes.part != n);
                goes.push(Goes {
                    part: n,
                    state: to,
                    eases: Some(arrow.eases),
                    starts_at: arrow.starts_at,
                });
                // What's next has only begun, and no time goes by in it.
                plays = BEGUN;
                all = 0.0;
            }
        }
        self.asked.retain(|ask, _| !taken.contains(ask.as_str()));
        for left in self.asked.values_mut() {
            *left -= seconds;
        }
        self.asked.retain(|_, left| *left > 0.0);
        goes
    }
}

impl At {
    /// The first arrow of `part` that may be taken from where it is.
    fn arrow<'a>(
        &mut self,
        part: &'a Part,
        knows: &Knows,
        asked: &BTreeMap<String, f32>,
        now: Now,
        seconds: f32,
    ) -> Option<&'a Arrow> {
        let whole = part.state(&self.state).is_some_and(|state| state.whole);
        let from = |arrow: &Arrow| {
            arrow.from == self.state || arrow.from.is_empty() && arrow.to != self.state
        };
        let mut taken = None;
        let mut held = BTreeMap::new();
        for (n, arrow) in part.arrows.iter().enumerate().filter(|(_, a)| from(a)) {
            let nearly = now.ended || now.left <= arrow.eases;
            let is_so = |when: &When| match when {
                When::Asked(ask) => asked.contains_key(ask),
                When::Ended => now.ended,
                When::Nearly => nearly,
                When::Over(number, than) => knows.number(number) > *than,
                When::Under(number, than) => knows.number(number) < *than,
                When::Is(fact, on) => knows.is(fact) == *on,
            };
            let ends = |when: &When| matches!(when, When::Ended | When::Nearly);
            // One that's played whole is left only at its end, or nearly.
            let waits = (arrow.waits || whole) && !arrow.when.iter().any(ends);
            let is_open = !arrow.when.is_empty() && arrow.when.iter().all(is_so);
            if !is_open || waits && !now.ended {
                continue;
            }
            let long = self.held.get(&(n as u32)).copied().unwrap_or(0.0) + seconds;
            if arrow.lasting <= 0.0 || long >= arrow.lasting {
                taken = Some(arrow);
                break;
            }
            held.insert(n as u32, long);
        }
        self.held = held;
        taken
    }
}

#[cfg(test)]
#[path = "states3_tests.rs"]
mod tests;
