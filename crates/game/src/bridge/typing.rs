//! The text box a player is typing in: its words follow what's typed, and
//! game code hears them once they're kept. Meanwhile the game hears none of
//! the keys. With a gamepad they're typed on a keyboard on the screen.

use super::context::Context;
use super::menus::{OnButton, next};
use crate::input::Pressed;
use crate::keyboard::{self, Key};
use crate::screens::Shows;
use crate::typing::{Line, Typed, box_pressed};

/// The text box being typed in, for what draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypingIn {
    /// The screen's name and the box's: `Title.Name`.
    pub part: String,
    /// How many letters are before the caret.
    pub caret: usize,
}

/// The text box being typed in.
#[derive(Debug, Clone)]
pub(super) struct InBox {
    part: String,
    line: Line,
    /// Its words before, put back by Esc.
    was: Option<String>,
    /// The tick it was gone into.
    since: u64,
    /// The keyboard on the screen, while there's one.
    keys: Option<OnKeys>,
}

/// A keyboard on the screen being typed on.
#[derive(Debug, Clone)]
struct OnKeys {
    letters: Vec<char>,
    capitals: bool,
}

impl OnKeys {
    /// Its letter at place `n`, as it's written now.
    fn letter(&self, n: usize) -> Option<String> {
        let letter = self.letters.get(n)?;
        // One letter for one: ß has no capital of its own.
        Some(match self.capitals && letter.to_uppercase().count() == 1 {
            true => letter.to_uppercase().collect(),
            false => letter.to_string(),
        })
    }
}

/// How long after a text box is clicked another click on it brings the
/// keyboard up, in seconds: longer than a double-click.
const ANOTHER_CLICK: f64 = 0.6;

/// How typing in a box ends.
enum Ends {
    Kept,
    PutBack,
    /// Kept, and the next part gone to.
    Next,
}

impl Context {
    /// The player in a menu, before game code's tick: typing in a text box,
    /// or going between buttons and pressing them.
    pub(super) fn menus_or_typing(&mut self) {
        let typed = std::mem::take(&mut self.frame.typed);
        let typing = self.in_box.take();
        let was_typing = typing.is_some();
        match typing {
            Some(on) => self.go_on_typing(on, &typed),
            None => self.menus(),
        }
        let pressed = std::mem::take(&mut self.frame.pressed);
        for press in pressed {
            match box_pressed(&press.heard) {
                Some(part) => self.start_typing(part),
                None => self.frame.pressed.push(press),
            }
        }
        self.show_keys();
        let now = self.in_box.as_ref().map(|on| TypingIn {
            part: on.part.clone(),
            caret: on.line.caret(),
        });
        // The key that ended it is no more the game's than the others.
        if was_typing || now.is_some() {
            self.frame.quiet();
        }
        self.screens.typing_in = now;
    }

    /// The most letters the text box at `path` takes, and what its words are
    /// heard as, if it's a text box.
    pub(super) fn text_box(&self, path: &str) -> Option<(usize, String)> {
        let (screen, part) = path.split_once('.')?;
        let (_, screen) = self.screen_files.iter().find(|(name, _)| name == screen)?;
        let element = screen.elements.iter().find(|e| e.name == part)?;
        match &element.shows {
            Shows::TextBox { longest, heard, .. } => Some((*longest as usize, heard.clone())),
            _ => None,
        }
    }

    /// Whether the text box at `path` is there to type in.
    fn is_there(&self, path: &str) -> bool {
        let Some((name, _)) = path.split_once('.') else {
            return false;
        };
        self.screens.shown.contains(name)
            && self.screen_files.iter().any(|(n, screen)| {
                n == name && self.buttons_of(n, screen).iter().any(|b| b.on.part == path)
            })
    }

    fn start_typing(&mut self, part: &str) {
        let by_pad = self.frame.by_pad;
        if let Some(on) = self.in_box.as_ref().filter(|on| on.part == part) {
            // Clicked again: for a player with only a mouse.
            let ticks = self.tick.saturating_sub(on.since) as f64;
            if on.keys.is_none() && ticks * self.delta() > ANOTHER_CLICK {
                self.bring_keys();
            }
            return;
        }
        let Some((longest, _)) = self.text_box(part) else {
            return;
        };
        if let Some(on) = self.in_box.take() {
            self.keep(&on);
        }
        let was = self.screens.texts.get(part).cloned();
        self.in_box = Some(InBox {
            part: part.to_string(),
            line: Line::new(was.as_deref().unwrap_or_default(), longest),
            was,
            since: self.tick,
            keys: None,
        });
        if by_pad {
            self.bring_keys();
        }
    }

    /// Brings the keyboard up on the screen, for the box typed in.
    fn bring_keys(&mut self) {
        let letters = keyboard::letters(&self.language);
        let Some(on) = &mut self.in_box else {
            return;
        };
        // A name starts with a capital.
        let capitals = on.line.words().is_empty();
        on.keys = Some(OnKeys { letters, capitals });
        let part = on.part.clone();
        let made = self.keyboard_for(&part);
        self.screens.keyboard = made.map(std::sync::Arc::new);
    }

    /// The keyboard for the text box at `path`, where it doesn't cover it.
    fn keyboard_for(&self, path: &str) -> Option<crate::screens::Screen> {
        let (name, part) = path.split_once('.')?;
        let (_, screen) = self.screen_files.iter().find(|(n, _)| n == name)?;
        let typed_in = screen.elements.iter().find(|e| e.name == part)?;
        let design = self.design_of(screen);
        let buttons = self.buttons_of(name, screen);
        let its = buttons.iter().find(|b| b.on.part == path)?;
        let above = its.middle[1] > design[1] / 2.0;
        keyboard::made(screen, typed_in, design, above, &self.language)
    }

    /// The keyboard's letters as they are now, or nothing left of it once
    /// it's gone.
    fn show_keys(&mut self) {
        let path = |part: &str| format!("{}.{part}", keyboard::SCREEN);
        let keys = self.in_box.as_ref().and_then(|on| on.keys.as_ref());
        let Some(keys) = keys else {
            if self.screens.keyboard.take().is_some() {
                self.screens.start_afresh(keyboard::SCREEN);
                let on_keys = |on: &OnButton| on.part.starts_with(keyboard::SCREEN);
                self.screens.on_button.take_if(|on| on_keys(on));
            }
            return;
        };
        let all = 0..keys.letters.len();
        let letters = all.filter_map(|n| keys.letter(n)).collect();
        let shift = if keys.capitals { "abc" } else { "ABC" };
        self.screens.items.insert(path(keyboard::LETTERS), letters);
        let texts = &mut self.screens.texts;
        texts.insert(path(keyboard::SHIFT), shift.to_string());
    }

    /// What the player does with a gamepad, or the mouse on the keyboard, as
    /// things typed.
    fn typed_on_keys(&mut self, on: &mut InBox) -> Vec<Typed> {
        let mut typed = Vec::new();
        let mut pressed = Vec::new();
        self.frame.pressed.retain(|press| {
            let key = keyboard::key_pressed(&press.heard, press.item);
            pressed.extend(key);
            key.is_none()
        });
        let pointed = self.frame.pointed.clone().map(|part| OnButton {
            part,
            item: self.frame.pointed_item,
        });
        let moved = pointed != self.menus.pointed;
        self.menus.pointed.clone_from(&pointed);
        let way = self.menu_way(self.frame.lean);
        if let Some(keys) = self.screens.keyboard.clone() {
            let buttons = self.buttons_of(keyboard::SCREEN, &keys);
            let place = |on: &Option<OnButton>| {
                let on = on.as_ref()?;
                buttons.iter().position(|b| b.on == *on)
            };
            let mouse = place(&pointed).filter(|_| moved);
            // From the first letter under the numbers.
            let first = 10.min(buttons.len().saturating_sub(1));
            let now = mouse.or_else(|| place(&self.screens.on_button));
            let now = now.unwrap_or(first);
            let now = way.map_or(now, |way| next(&buttons, now, way));
            if let Some(button) = buttons.get(now) {
                self.screens.on_button = Some(button.on.clone());
                if self.frame.pads.iter().any(|p| p == "Pad A") {
                    let item = button.on.item.unwrap_or(0);
                    pressed.extend(keyboard::key_pressed(&button.heard, item));
                }
            }
        }
        for key in pressed {
            let Some(keys) = &mut on.keys else { break };
            match key {
                Key::Letter(n) => {
                    typed.extend(keys.letter(n).map(Typed::Letters));
                    keys.capitals = false;
                }
                Key::Shift => keys.capitals = !keys.capitals,
                Key::Space => typed.push(Typed::Letters(" ".to_string())),
                Key::Back => typed.push(Typed::Back),
                Key::Done => typed.push(Typed::Keep),
            }
        }
        for pad in &self.frame.pads {
            typed.extend(match pad.as_str() {
                "Pad X" => Some(Typed::Back),
                "Pad Y" => Some(Typed::Letters(" ".to_string())),
                "Pad B" => Some(Typed::PutBack),
                "Pad Start" => Some(Typed::Keep),
                _ => None,
            });
        }
        typed
    }

    fn go_on_typing(&mut self, mut on: InBox, typed: &[Typed]) {
        if !self.is_there(&on.part) {
            return;
        }
        // Words game code set meanwhile are gone on from.
        let set = self.screens.texts.get(&on.part);
        let set = set.cloned().unwrap_or_default();
        if set != on.line.words()
            && let Some((longest, _)) = self.text_box(&on.part)
        {
            on.line = Line::new(&set, longest);
        }
        let on_keys = self.typed_on_keys(&mut on);
        // Real keys put the keyboard on the screen away.
        on.keys.take_if(|_| !typed.is_empty());
        let mut ends = None;
        for one in on_keys.iter().chain(typed) {
            ends = match one {
                Typed::Keep => Some(Ends::Kept),
                Typed::PutBack => Some(Ends::PutBack),
                Typed::Next => Some(Ends::Next),
                one => {
                    on.line.take(one);
                    continue;
                }
            };
            break;
        }
        // A click anywhere else keeps them, as going on to another box does.
        let elsewhere = self.frame.pointed.as_ref();
        let elsewhere =
            elsewhere.is_none_or(|at| *at != on.part && !at.starts_with(keyboard::SCREEN));
        if ends.is_none() && self.frame.button.pressed && elsewhere {
            ends = Some(Ends::Kept);
        }
        let texts = &mut self.screens.texts;
        match (&ends, &on.was) {
            (Some(Ends::PutBack), Some(was)) => texts.insert(on.part.clone(), was.clone()),
            (Some(Ends::PutBack), None) => texts.remove(&on.part),
            _ => texts.insert(on.part.clone(), on.line.words()),
        };
        if ends.is_some() && on.keys.is_some() {
            let (part, item) = (on.part.clone(), None);
            self.screens.on_button = Some(OnButton { part, item });
        }
        let by_pad = self.frame.pads.iter().any(|p| p == "Pad A");
        match ends {
            None => {
                let bring = by_pad && on.keys.is_none();
                self.in_box = Some(on);
                if bring {
                    self.bring_keys();
                }
            }
            Some(Ends::PutBack) => {}
            Some(Ends::Kept) => self.keep(&on),
            Some(Ends::Next) => {
                self.keep(&on);
                self.go_past(&on.part);
            }
        }
    }

    /// Has game code hear the words of the box `on`.
    fn keep(&mut self, on: &InBox) {
        if let Some((_, heard)) = self.text_box(&on.part)
            && !heard.is_empty()
        {
            self.kept_words.push((heard, on.line.words()));
        }
    }

    /// Sends the keys to what comes after `part` on its screen, reading across
    /// and then down, or to the first after the last; into it, if it's a text
    /// box.
    fn go_past(&mut self, part: &str) {
        let name = part.split('.').next().unwrap_or_default();
        let Some((_, screen)) = self.screen_files.iter().find(|(n, _)| n == name) else {
            return;
        };
        let mut all = self.buttons_of(name, screen);
        all.sort_by(|a, b| {
            let [[ax, ay], [bx, by]] = [a.middle, b.middle];
            ay.total_cmp(&by).then(ax.total_cmp(&bx))
        });
        let Some(at) = all.iter().position(|b| b.on.part == part) else {
            return;
        };
        let next = &all[(at + 1) % all.len()];
        if self.screens.on_button.is_some() {
            self.screens.on_button = Some(next.on.clone());
        }
        if box_pressed(&next.heard).is_some() {
            self.frame.pressed.push(Pressed {
                heard: next.heard.clone(),
                item: 0,
                words: String::new(),
            });
        }
    }
}
