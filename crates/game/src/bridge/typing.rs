//! The text box a player is typing in: its words follow what's typed, and
//! game code hears them once they're kept. Meanwhile the game hears none of
//! the keys.

use super::context::Context;
use crate::input::Pressed;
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
}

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
        if self.in_box.as_ref().is_some_and(|on| on.part == part) {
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
        });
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
        let mut ends = None;
        for one in typed {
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
        let elsewhere = self.frame.pointed.as_ref() != Some(&on.part);
        if ends.is_none() && self.frame.button.pressed && elsewhere {
            ends = Some(Ends::Kept);
        }
        let texts = &mut self.screens.texts;
        match (&ends, &on.was) {
            (Some(Ends::PutBack), Some(was)) => texts.insert(on.part.clone(), was.clone()),
            (Some(Ends::PutBack), None) => texts.remove(&on.part),
            _ => texts.insert(on.part.clone(), on.line.words()),
        };
        match ends {
            None => self.in_box = Some(on),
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
