//! Menus without a mouse: the button of a shown screen the player's keys or
//! gamepad are on. The game's Move action goes from button to button, and
//! Accept (Jump in a game without one) presses it, heard by game code as a
//! click on it is. Works while the game is held still, as by a pause menu,
//! and on a screen that says so (a title screen) while it runs.

use super::context::Context;
use crate::input::Pressed;
use crate::screens::{Asks, Element, Keys, Laid, Screen, Shows, with_item};

/// How far a stick leans before it goes to another button.
const LEANS: f32 = 0.5;
/// How long Move is held before it goes on by itself, and between buttons
/// then, in seconds.
const FIRST_WAIT: f64 = 0.4;
const NEXT_WAIT: f64 = 0.12;
/// The game's picture until it's told its size, in pixels.
const PICTURE: [u32; 2] = [320, 180];

/// A button of a shown screen: its path (`Pause.Resume`), and which of its
/// list's items it's for, if it's in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnButton {
    /// The screen's name and the button's: `Pause.Resume`.
    pub part: String,
    /// The list's item it's for.
    pub item: Option<usize>,
}

impl OnButton {
    /// Whether it's `other`; one not in a list counts as item 0.
    fn is(&self, other: &Self) -> bool {
        self.part == other.part && self.item.unwrap_or(0) == other.item.unwrap_or(0)
    }
}

/// What the keys are doing in the game's menus, from tick to tick.
#[derive(Debug, Clone, Default)]
pub(super) struct Menus {
    /// The game's picture, in pixels.
    pub(super) resolution: Option<[u32; 2]>,
    /// What the mouse was on at the last tick.
    pub(super) pointed: Option<OnButton>,
    /// The way Move is held, and how long until it goes on.
    held: Option<([i8; 2], f64)>,
    /// The button game code sent the keys to, and the tick it did, until
    /// they're there: it may show up a moment after its list gets its items.
    sent: Option<(OnButton, u64)>,
}

/// A button the keys can go to.
pub(super) struct Button {
    pub(super) on: OnButton,
    /// Its middle, on its screen.
    pub(super) middle: [f32; 2],
    size: [f32; 2],
    /// What a press on it is heard as.
    pub(super) heard: String,
    words: String,
}

impl Context {
    /// Moves the keys' button and presses it, before game code's tick.
    pub(super) fn menus(&mut self) {
        let pointed = self.frame.pointed.clone().map(|part| OnButton {
            part,
            item: self.frame.pointed_item,
        });
        let moved = pointed != self.menus.pointed;
        self.menus.pointed.clone_from(&pointed);
        let way = self.menu_way(self.frame.get("Move").axis);
        let buttons = self.menu_buttons();
        // Forgotten once its screen is hidden, or the player goes elsewhere.
        let sent = self.menus.sent.take().filter(|(sent, _)| {
            let screen = sent.part.split('.').next().unwrap_or_default();
            let went = way.is_some() || (moved && pointed.is_some());
            self.screens.shown.contains(screen) && !(went && self.screens.on_button.is_some())
        });
        let there = |on: &OnButton| buttons.iter().position(|b| on.is(&b.on));
        let found = sent.as_ref().and_then(|(sent, _)| there(sent));
        if found.is_none() {
            self.menus.sent = sent;
        }
        if buttons.is_empty() {
            self.screens.on_button = None;
            return;
        }
        let at = |on: &Option<OnButton>| {
            on.as_ref()
                .and_then(|on| buttons.iter().position(|b| b.on == *on))
        };
        if let Some(n) = found {
            self.screens.on_button = Some(buttons[n].on.clone());
            return;
        }
        // The mouse coming onto a button takes the keys along.
        if moved && let Some(n) = at(&pointed) {
            self.screens.on_button = Some(buttons[n].on.clone());
            return;
        }
        let Some(now) = at(&self.screens.on_button) else {
            // The top one, as the menu shows: pressed from the next tick.
            let first = buttons
                .iter()
                .min_by(|a, b| {
                    let [[ax, ay], [bx, by]] = [a.middle, b.middle];
                    ay.total_cmp(&by).then(ax.total_cmp(&bx))
                })
                .map(|b| b.on.clone());
            self.screens.on_button = first;
            return;
        };
        let now = match way {
            Some(way) => next(&buttons, now, way),
            None => now,
        };
        let button = &buttons[now];
        self.screens.on_button = Some(button.on.clone());
        let accept = if self.frame.has("Accept") {
            "Accept"
        } else {
            "Jump"
        };
        if self.frame.get(accept).pressed && !button.heard.is_empty() {
            self.frame.pressed.push(Pressed {
                heard: button.heard.clone(),
                item: button.on.item.unwrap_or(0),
                words: button.words.clone(),
            });
            // The button may let the game go on in this very tick, whose
            // hero mustn't jump at it too.
            self.frame.use_up_presses();
        }
    }

    /// The button the player is on: the keys' if they're on one, or else the
    /// mouse's.
    pub(super) fn lit(&self) -> Option<OnButton> {
        let mouse = || {
            let part = self.frame.pointed.clone()?;
            self.can_be_pressed(&part).then_some(OnButton {
                part,
                item: self.frame.pointed_item,
            })
        };
        let keys = || self.screens.on_button.clone();
        let sent = self.menus.sent.as_ref();
        let sent = sent.filter(|(_, tick)| *tick == self.tick);
        sent.map(|(on, _)| on.clone()).or_else(keys).or_else(mouse)
    }

    /// Sends the keys to the button `part`, for its list's `item`.
    pub(super) fn send_keys(&mut self, part: String, item: usize) {
        let on = OnButton {
            part,
            item: Some(item),
        };
        self.menus.sent = Some((on, self.tick));
    }

    /// Whether the part `path` (`Shop.Buy`) is something to press.
    pub(super) fn can_be_pressed(&self, path: &str) -> bool {
        let Some((screen, part)) = path.split_once('.') else {
            return false;
        };
        let screen = self.screen_files.iter().find(|(name, _)| name == screen);
        screen.is_some_and(|(_, screen)| {
            let mut parts = screen.elements.iter();
            parts.any(|e| e.name == part && e.heard().is_some())
        })
    }

    /// The way to go this tick, across and down, if any: as it's pushed, `x`
    /// and `y`, then again and again while it's held.
    pub(super) fn menu_way(&mut self, [x, y]: [f32; 2]) -> Option<[i8; 2]> {
        let way = if x.abs().max(y.abs()) < LEANS {
            self.menus.held = None;
            return None;
        } else if x.abs() > y.abs() {
            [if x > 0.0 { 1 } else { -1 }, 0]
        } else {
            [0, if y > 0.0 { -1 } else { 1 }]
        };
        let delta = self.delta();
        match &mut self.menus.held {
            Some((held, wait)) if *held == way => {
                *wait -= delta;
                if *wait > 0.0 {
                    return None;
                }
                *wait += NEXT_WAIT;
            }
            held => *held = Some((way, FIRST_WAIT)),
        }
        Some(way)
    }

    /// The buttons the keys can go to: those of the screen on top that has
    /// any, or of its pop-up while one shows. None while a conversation's
    /// box takes the keys.
    fn menu_buttons(&self) -> Vec<Button> {
        let talking = self.dialogue.talk.is_some() && !self.dialogue.own_box;
        if talking || self.laid.leaving() {
            return Vec::new();
        }
        let shown: Vec<&String> = self.screens.shown.iter().collect();
        shown
            .into_iter()
            .rev()
            .filter(|name| *name != crate::dialogue_box::SCREEN)
            .filter_map(|name| self.screen_files.iter().find(|(n, _)| n == name))
            .filter(|(_, screen)| match screen.keys {
                Keys::WhileHeld => !self.holds.is_empty(),
                Keys::Always => true,
                Keys::Never => false,
            })
            .map(|(name, screen)| self.buttons_of(name, screen))
            .find(|buttons| !buttons.is_empty())
            .unwrap_or_default()
    }

    /// How big `screen` is laid out.
    pub(super) fn design_of(&self, screen: &Screen) -> [f32; 2] {
        let picture = self.menus.resolution.unwrap_or(PICTURE);
        screen.design.unwrap_or(picture).map(|v| v.max(1) as f32)
    }

    /// The buttons of `screen`, called `name`, as it's shown.
    pub(super) fn buttons_of(&self, name: &str, screen: &Screen) -> Vec<Button> {
        let path = |element: &Element| format!("{name}.{}", element.name);
        let items = |element: &Element| -> &[String] {
            self.screens
                .items
                .get(&path(element))
                .map_or(&[], Vec::as_slice)
        };
        let laid = screen.layout(
            self.design_of(screen),
            &Asks {
                // Only where a list's text is its first part does its size
                // move a button, so its letters needn't be measured.
                text_size: &|element, _| match &element.shows {
                    Shows::Text {
                        words, text_size, ..
                    } => [words.chars().count() as f32 * text_size / 2.0, *text_size],
                    _ => [0.0; 2],
                },
                shown: &|element, item| {
                    let set = self.screens.shows(&path(element), item);
                    set.unwrap_or(!element.hidden)
                },
                items: &|element| items(element).len(),
                look: &|element| {
                    let set = self.screens.looks.get(&path(element)).copied();
                    set.unwrap_or_default()
                },
                // Bigger words move buttons, but put none before another.
                button_height: &|_, _, _| None,
            },
        );
        let ups = |at: usize| Ups {
            screen,
            at,
            left: screen.elements.len(),
        };
        // A pop-up showing is what the player answers: the last on top.
        let popup = laid
            .iter()
            .rev()
            .find(|l| matches!(screen.elements[l.element].shows, Shows::Popup { .. }))
            .map(|l| l.element);
        let button = |l: &Laid| -> Option<Button> {
            let element = &screen.elements[l.element];
            let heard = element.heard()?;
            // Another part than a button is heard by its name.
            let words = match &element.shows {
                Shows::Button { words, .. } => words,
                _ => &element.name,
            };
            if l.fade <= 0.01 || popup.is_some_and(|p| !ups(l.element).any(|up| up == p)) {
                return None;
            }
            let part = path(element);
            let heard = match &element.shows {
                Shows::TextBox { .. } => crate::typing::heard_as(&part),
                _ => heard.to_string(),
            };
            let words = match &element.shows {
                Shows::Button { .. } => self.screens.texts.get(&part).unwrap_or(words),
                _ => words,
            };
            let list = ups(l.element)
                .map(|up| &screen.elements[up])
                .find(|e| matches!(e.shows, Shows::List { .. }));
            let own = self.screens.item_words.get(&part).zip(l.item);
            let words = match (list, l.item) {
                _ if own.is_some() => own
                    .and_then(|(words, n)| words.get(n).cloned())
                    .unwrap_or_default(),
                (Some(list), Some(n)) => {
                    with_item(words, Some(items(list).get(n).map_or("", String::as_str)))
                }
                _ => words.clone(),
            };
            let [x, y, w, h] = l.rect;
            Some(Button {
                on: OnButton { part, item: l.item },
                middle: [x + w / 2.0, y + h / 2.0],
                size: [w, h],
                heard,
                words,
            })
        };
        laid.iter().filter_map(button).collect()
    }
}

/// What an element sits in, going up. A loop of parents ends: there are
/// never more steps `left` than elements.
struct Ups<'a> {
    screen: &'a Screen,
    at: usize,
    left: usize,
}

impl Iterator for Ups<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let up = self.screen.elements[self.at].parent.as_deref()?;
        let at = self.screen.elements.iter().position(|e| e.name == up)?;
        self.left = self.left.checked_sub(1)?;
        self.at = at;
        Some(at)
    }
}

/// The button `way` from button `now`: the nearest in line with it that
/// way, or else the nearest to the side; past the last, round to the first.
pub(super) fn next(buttons: &[Button], now: usize, way: [i8; 2]) -> usize {
    let from = buttons[now].middle;
    // How far along the way each is, and how far to its side.
    let place = |b: &Button| {
        let gap = [b.middle[0] - from[0], b.middle[1] - from[1]];
        let [x, y] = way.map(f32::from);
        (gap[0] * x + gap[1] * y, (gap[0] * y - gap[1] * x).abs())
    };
    let others = || {
        buttons
            .iter()
            .enumerate()
            .filter(|(n, _)| *n != now)
            .map(|(n, b)| (n, place(b)))
    };
    // In line: the two would touch if one slid that way.
    let across = usize::from(way[0] != 0);
    let in_line =
        |n: usize, side: f32| side < (buttons[n].size[across] + buttons[now].size[across]) / 2.0;
    let straight = others()
        .filter(|(n, (along, side))| *along > 0.5 && in_line(*n, *side))
        .min_by(|(_, (a, _)), (_, (b, _))| a.total_cmp(b));
    // Up and down reach every row; across, only what's truly that way, so a
    // column of buttons of different widths isn't climbed by it.
    let aside = || {
        others()
            .filter(|(_, (along, side))| *along > 0.5 && (across == 0 || *side <= along * 3.0))
            .min_by(|(_, (a, a_side)), (_, (b, b_side))| {
                (a + a_side * 2.0).total_cmp(&(b + b_side * 2.0))
            })
    };
    let round = || {
        others()
            .filter(|(n, (along, side))| *along < -0.5 && in_line(*n, *side))
            .min_by(|(_, (a, _)), (_, (b, _))| a.total_cmp(b))
    };
    let found = straight.or_else(aside).or_else(round);
    found.map_or(now, |(n, _)| n)
}
