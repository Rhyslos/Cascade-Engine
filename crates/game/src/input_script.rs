//! A script of input to play a game with, without anyone at the keys: on
//! which tick each input goes down or comes up, and where the mouse
//! points. One step a line,
//!
//! ```text
//! # Walk right for a second, then jump.
//! 1 press D
//! 60 release D
//! 60 press Space
//! 62 release Space
//! 90 point 12, 4.5
//! 90 press Mouse Left
//! 92 release Mouse Left
//! 120 point Title.NewFarm
//! 130 type Rosehill
//! ```
//!
//! the tick first (the game's first tick is 1), then `press` or
//! `release`, then the input as the game's actions name it (`Space`,
//! `Pad A`, `Mouse Left`); or `point` and a place in the world, `x, y`
//! in units, where the mouse points from then on (`30 point 12, 4.5`), as
//! game code's `Input.pointer()` reads it; or `point` and a part of a
//! screen, `Title.NewFarm`, with a list's item after it if it's in one,
//! counted from 0 (`Shop.Buy 2`); or `type` and what's typed in the text box
//! the player is in. Empty lines and lines starting with `#`
//! are passed over.

use crate::input::{Devices, valid_input};
use crate::typing::Typed;

/// The most steps a script has.
pub const MOST_STEPS: usize = 100_000;

/// The furthest a script may point, across or up, in units.
pub const FURTHEST: f32 = 1.0e7;

/// What a step does.
#[derive(Debug, Clone, PartialEq)]
pub enum Does {
    /// An input, by name, goes down (`true`) or up.
    Input(String, bool),
    /// The mouse points at this place in the world.
    Point([f32; 2]),
    /// The mouse points at this part of a screen.
    PointPart(PartPlace),
    /// These letters are typed.
    Type(String),
}

/// A part of a screen to point at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartPlace {
    /// Its screen's name.
    pub screen: String,
    /// Its own.
    pub part: String,
    /// Which of its list's items, from 0, if it's in a list.
    pub item: Option<usize>,
}

impl std::fmt::Display for PartPlace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.screen, self.part)?;
        match self.item {
            Some(item) => write!(f, " {item}"),
            None => Ok(()),
        }
    }
}

/// A part written `Title.NewFarm`, or `Shop.Buy 2` for a list's item, if it
/// is one.
fn part(text: &str) -> Option<PartPlace> {
    let mut words = text.split_whitespace();
    let (path, item, None) = (words.next()?, words.next(), words.next()) else {
        return None;
    };
    let (screen, part) = path.split_once('.')?;
    if ![screen, part]
        .iter()
        .all(|n| crate::bridge::usable_action(n))
    {
        return None;
    }
    let item = match item {
        Some(item) => Some(item.parse().ok()?),
        None => None,
    };
    Some(PartPlace {
        screen: screen.to_string(),
        part: part.to_string(),
        item,
    })
}

/// One step: what happens before `tick`.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The tick it happens before.
    pub tick: u64,
    /// What it does.
    pub does: Does,
}

/// A script: its steps, in the order of their ticks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Script {
    steps: Vec<Step>,
}

/// A place written `x, y` (or `x y`), in units, if it is one.
fn place(text: &str) -> Option<[f32; 2]> {
    let mut numbers = text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(|w| {
            w.parse::<f32>()
                .ok()
                .filter(|n| n.is_finite() && n.abs() <= FURTHEST)
        });
    let (Some(Some(x)), Some(Some(y)), None) = (numbers.next(), numbers.next(), numbers.next())
    else {
        return None;
    };
    Some([x, y])
}

impl Script {
    /// Reads a script's text; a line it can't read is a mistake that says
    /// which line and how to write it.
    pub fn read(text: &str) -> Result<Self, String> {
        let mut steps = Vec::new();
        for (at, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mistake = |what: &str| {
                format!(
                    "Line {}: {what}. Write a tick, press or release, then an input, such as `60 press Space`; or a tick, point and a place in the world, such as `60 point 12, 4.5`, or a part of a screen, such as `60 point Title.Start`; or a tick, type and some words.",
                    at + 1
                )
            };
            let mut words = line.splitn(3, char::is_whitespace);
            let tick = words
                .next()
                .and_then(|t| t.parse::<u64>().ok())
                .filter(|t| *t >= 1)
                .ok_or_else(|| mistake("it doesn't start with a tick, from 1"))?;
            let word = words.next();
            let rest = words.next().map(str::trim).unwrap_or_default();
            let does = match word {
                Some("press" | "release") => {
                    if !valid_input(rest) {
                        return Err(mistake("it doesn't name an input"));
                    }
                    Does::Input(rest.to_string(), word == Some("press"))
                }
                Some("point") => match (place(rest), part(rest)) {
                    (Some(at), _) => Does::Point(at),
                    (None, Some(part)) => Does::PointPart(part),
                    (None, None) => {
                        return Err(mistake(&format!(
                            "after point come two numbers, across and up, each no further than {FURTHEST}, or a screen's part"
                        )));
                    }
                },
                Some("type") if !rest.is_empty() => Does::Type(rest.to_string()),
                Some("type") => return Err(mistake("after type comes what's typed")),
                _ => {
                    return Err(mistake(
                        "after the tick comes press, release, point or type",
                    ));
                }
            };
            if steps.len() >= MOST_STEPS {
                return Err(mistake(&format!("a script has at most {MOST_STEPS} steps")));
            }
            steps.push(Step { tick, does });
        }
        steps.sort_by_key(|s| s.tick);
        Ok(Self { steps })
    }

    /// The tick of its last step: none for an empty script.
    pub fn last_tick(&self) -> Option<u64> {
        self.steps.last().map(|s| s.tick)
    }

    /// The part of a screen the mouse points at by tick `tick`, if that's
    /// where it was last pointed.
    pub fn part_at(&self, tick: u64) -> Option<&PartPlace> {
        let so_far = &self.steps[..self.steps.partition_point(|s| s.tick <= tick)];
        so_far.iter().rev().find_map(|s| match &s.does {
            Does::PointPart(part) => Some(Some(part)),
            Does::Point(_) => Some(None),
            Does::Input(..) | Does::Type(_) => None,
        })?
    }

    /// Whether it points at a part of a screen at all.
    pub fn points_at_parts(&self) -> bool {
        self.steps
            .iter()
            .any(|s| matches!(s.does, Does::PointPart(_)))
    }

    /// Whether `input` goes down before tick `tick`.
    pub fn presses(&self, tick: u64, input: &str) -> bool {
        let press = |s: &Step| matches!(&s.does, Does::Input(name, true) if name == input);
        self.steps.iter().any(|s| s.tick == tick && press(s))
    }

    /// Puts tick `tick`'s steps into `devices`, in the script's order.
    pub fn play(&self, tick: u64, devices: &mut Devices) {
        for step in self.steps.iter().filter(|s| s.tick == tick) {
            match &step.does {
                Does::Input(input, down) => devices.set(input, *down),
                Does::Point(at) => devices.set_pointer(*at),
                // Where that is, only whoever lays the screens out knows.
                Does::PointPart(_) => {}
                Does::Type(letters) => devices.type_in(Typed::Letters(letters.clone())),
            }
        }
    }
}
