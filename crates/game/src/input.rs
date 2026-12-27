//! The game's input as named actions: game code asks about "Jump" or
//! "Move", never about keys, so a game can be played with keys or a
//! gamepad without extra code, and its keys can change later.
//!
//! Inputs are named as text: keys by their names (`W`, `Space`, `Up`),
//! `Mouse Left`, `Mouse Right`, `Mouse Middle`, and `Pad A` and the rest
//! of [`PAD_BUTTONS`]. `Pad LeftStick` and `Pad RightStick` are sticks in
//! an axis and presses in a button.

use crate::typing::Typed;
use std::collections::{BTreeMap, BTreeSet};

/// The gamepad's buttons, by the names inputs use (after `Pad `): the
/// layout most PC gamepads follow.
pub const PAD_BUTTONS: [&str; 16] = [
    "A",
    "B",
    "X",
    "Y",
    "LB",
    "RB",
    "LT",
    "RT",
    "Back",
    "Start",
    "LeftStick",
    "RightStick",
    "Up",
    "Down",
    "Left",
    "Right",
];

/// The most actions a game has.
pub const MOST_ACTIONS: usize = 200;
/// The most inputs in one of an action's lists.
pub const MOST_INPUTS: usize = 16;
/// The most things typed between two ticks that are heard.
const MOST_TYPED: usize = 1000;
/// The longest an input's name is.
pub const LONGEST_INPUT: usize = 40;
/// The sticks an axis can follow.
pub const STICKS: [&str; 2] = ["Pad LeftStick", "Pad RightStick"];

/// Whether `name` could be an input's: a few printable letters, no lines.
pub fn valid_input(name: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= LONGEST_INPUT
        && name.chars().all(|c| !c.is_control())
}

/// How far a stick must lean before it counts: sticks rarely rest at
/// exactly zero.
pub const DEAD_ZONE: f32 = 0.15;

/// What sets an action off.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Held or not: any of its inputs down.
    Button(Vec<String>),
    /// Two numbers, across and up, each -1 to 1: from keys for each way,
    /// and from sticks.
    Axis {
        /// Keys or buttons that push left.
        left: Vec<String>,
        /// Keys or buttons that push right.
        right: Vec<String>,
        /// Keys or buttons that push down.
        down: Vec<String>,
        /// Keys or buttons that push up.
        up: Vec<String>,
        /// Sticks: `Pad LeftStick` or `Pad RightStick`.
        sticks: Vec<String>,
    },
}

impl Action {
    /// Every input that sets it off, sticks included, each once, in order.
    pub fn inputs(&self) -> Vec<&str> {
        let lists: Vec<&Vec<String>> = match self {
            Action::Button(inputs) => vec![inputs],
            Action::Axis {
                left,
                right,
                down,
                up,
                sticks,
            } => vec![left, right, down, up, sticks],
        };
        let mut all: Vec<&str> = Vec::new();
        for input in lists.into_iter().flatten() {
            if !all.contains(&input.as_str()) {
                all.push(input);
            }
        }
        all
    }
}

/// A game's actions, by name.
#[derive(Debug, Clone, PartialEq)]
pub struct Actions(pub BTreeMap<String, Action>);

impl Default for Actions {
    /// The ready-made set: Move (W A S D, the arrows, the left stick and
    /// the pad's arrows) and Jump (Space, the pad's A).
    fn default() -> Self {
        let words = |list: &[&str]| list.iter().map(|s| (*s).to_string()).collect();
        let mut actions = BTreeMap::new();
        actions.insert(
            "Move".to_string(),
            Action::Axis {
                left: words(&["A", "Left", "Pad Left"]),
                right: words(&["D", "Right", "Pad Right"]),
                down: words(&["S", "Down", "Pad Down"]),
                up: words(&["W", "Up", "Pad Up"]),
                sticks: words(&["Pad LeftStick"]),
            },
        );
        actions.insert(
            "Jump".to_string(),
            Action::Button(words(&["Space", "Pad A"])),
        );
        Self(actions)
    }
}

impl Actions {
    /// The ready-made set for a game in 3D: Look too, on the right stick.
    pub fn in_3d() -> Self {
        let mut made = Self::default();
        let look = Action::Axis {
            left: Vec::new(),
            right: Vec::new(),
            down: Vec::new(),
            up: Vec::new(),
            sticks: vec!["Pad RightStick".to_string()],
        };
        made.0.insert("Look".to_string(), look);
        let crouch = ["C", "ControlLeft", "Pad B"].map(str::to_string).to_vec();
        made.0.insert("Crouch".to_string(), Action::Button(crouch));
        let sprint = ["ShiftLeft", "Pad X"].map(str::to_string).to_vec();
        made.0.insert("Sprint".to_string(), Action::Button(sprint));
        made
    }

    /// Inputs set off by two actions at once: each input with the two
    /// actions' names, in order.
    pub fn clashes(&self) -> Vec<(String, String, String)> {
        let list: Vec<(&String, Vec<&str>)> =
            self.0.iter().map(|(name, a)| (name, a.inputs())).collect();
        let mut found = Vec::new();
        for (n, (a, a_inputs)) in list.iter().enumerate() {
            for (b, b_inputs) in &list[n + 1..] {
                for input in a_inputs {
                    if b_inputs.contains(input) {
                        found.push(((*input).to_string(), (*a).clone(), (*b).clone()));
                    }
                }
            }
        }
        found
    }
}

/// One action's state in a tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ActionState {
    /// Down now (an axis: not at rest).
    pub held: bool,
    /// Went down since the last tick.
    pub pressed: bool,
    /// Came up since the last tick.
    pub released: bool,
    /// An axis's two numbers: across (x, right positive) and up (y).
    pub axis: [f32; 2],
}

/// The mouse's left button: what clicks and drags on screens and game
/// things.
pub const POINTER_BUTTON: &str = "Mouse Left";

/// What the mouse is over on the screens drawn over the game, if anything
/// takes it there (a panel, a button or a pop-up): set by what draws the
/// screens, every frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OnScreen {
    /// The part, as `Screen.Part`.
    pub part: String,
    /// Which of its list's items it's drawn for, if it's in a list.
    pub item: Option<usize>,
    /// If it's a button that game code hears: the event's name, and the
    /// words it shows.
    pub button: Option<(String, String)>,
    /// Whether a screen the mouse is on shows something to click: then a
    /// click is the screen's, not the game's.
    pub keeps_clicks: bool,
}

/// A screen's button pressed and let go on itself: the event game code
/// hears, the list item it's for (0 when it isn't in a list) and the
/// words it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pressed {
    /// The event game code hears.
    pub heard: String,
    /// Which item of its list, from 0; 0 when it isn't in one.
    pub item: usize,
    /// Its words, as shown.
    pub words: String,
}

/// What game code sees of the input in one tick: every action's state.
/// The same all tick long, however the screen draws.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame {
    actions: BTreeMap<String, ActionState>,
    /// Where the mouse points in the world, if it's over the game.
    pub pointer: Option<[f32; 2]>,
    /// Whether the mouse is on a screen's part that takes it, so the game
    /// things under it aren't pointed at.
    pub on_screen: bool,
    /// The screen's part the mouse is on, as `Screen.Part`, if it takes
    /// the mouse.
    pub pointed: Option<String>,
    /// Which of its list's items that part is for, if it's in a list.
    pub pointed_item: Option<usize>,
    /// The left button: whether it's down, and whether it went down or
    /// came up since the last tick.
    pub button: ActionState,
    /// Screens' buttons pressed since the last tick, in order.
    pub pressed: Vec<Pressed>,
    /// What was typed since the last tick, in order, for a text box.
    pub typed: Vec<Typed>,
    /// The gamepad's buttons that went down since the last tick.
    pub pads: Vec<String>,
    /// The way the gamepad's arrows or left stick are pushed, right and up.
    pub lean: [f32; 2],
    /// Whether the last thing pressed was the gamepad's.
    pub by_pad: bool,
    /// How far the mouse moved since the last tick, in points, right and down,
    /// while the game holds it.
    pub mouse: [f32; 2],
}

impl Frame {
    /// An action's state; at rest if there's no such action.
    pub fn get(&self, action: &str) -> ActionState {
        self.actions.get(action).copied().unwrap_or_default()
    }

    /// The press that was just made counts for nothing more this tick: it
    /// pressed a menu's button.
    pub fn use_up_presses(&mut self) {
        for action in self.actions.values_mut() {
            action.pressed = false;
        }
    }

    /// Lets every action and the mouse's button go: the player is typing.
    pub fn quiet(&mut self) {
        for action in self.actions.values_mut() {
            *action = ActionState::default();
        }
        self.button = ActionState::default();
    }

    /// Whether the game has the action `action`.
    pub fn has(&self, action: &str) -> bool {
        self.actions.contains_key(action)
    }
}

/// A gamepad's sticks, x right and y up, each -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sticks {
    /// The left stick.
    pub left: [f32; 2],
    /// The right stick.
    pub right: [f32; 2],
}

/// The keyboard, mouse and gamepad as they are, fed as things happen,
/// and what changed since the last tick.
#[derive(Debug, Clone, Default)]
pub struct Devices {
    /// Inputs down now.
    down: BTreeSet<String>,
    /// Inputs that went down since the last tick, even if up again: a tap
    /// between two ticks is still a press.
    went_down: BTreeSet<String>,
    sticks: Sticks,
    /// Which actions were held at the last tick, for presses and releases.
    was_held: BTreeSet<String>,
    /// Where the mouse points in the world, if it's over the game: the
    /// last place it was, after it leaves.
    pointer: Option<[f32; 2]>,
    /// What it's over on the screens.
    on_screen: Option<OnScreen>,
    /// The screen's button the left button went down on, until it comes up.
    pressing: Option<OnScreen>,
    /// Buttons pressed since the last tick.
    pressed: Vec<Pressed>,
    /// Whether the left button was down at the last tick.
    button_was: bool,
    /// Whether it came up since the last tick.
    button_went_up: bool,
    /// The mouse's buttons' downs and ups waiting for the screens' next
    /// drawing to say what the mouse is on: a quick click whose mouse moved
    /// onto a button in the same moment counts where it was clicked, not
    /// where the mouse was a frame before.
    clicks: Vec<(String, bool)>,
    /// Whether the mouse has moved since the screens said what it's on.
    moved: bool,
    /// Where the mouse pointed as one of its buttons last went down.
    clicked_at: Option<[f32; 2]>,
    /// The mouse's buttons that went down on a screen that keeps clicks,
    /// until they come up: the game's actions don't hear them.
    screens_own: BTreeSet<String>,
    /// What was typed since the last tick.
    typed: Vec<Typed>,
    /// Whether the last thing pressed was the gamepad's.
    by_pad: bool,
    /// How far the mouse moved since the last tick, held by the game.
    mouse: [f32; 2],
    /// How far a stick must lean before it counts, if not [`DEAD_ZONE`]:
    /// the game's own, from its settings.
    dead_zone: Option<f32>,
}

/// The least and most a game's stick dead zone may be.
pub const DEAD_ZONE_RANGE: (f32, f32) = (0.0, 0.9);

impl Devices {
    /// Sticks count once they lean past `dead_zone` (0 to 0.9 of the way;
    /// a value outside that is kept inside it).
    pub fn set_dead_zone(&mut self, dead_zone: f32) {
        let (least, most) = DEAD_ZONE_RANGE;
        self.dead_zone = Some(if dead_zone.is_finite() {
            dead_zone.clamp(least, most)
        } else {
            DEAD_ZONE
        });
    }

    /// An input (by its name) went down or up.
    pub fn set(&mut self, input: &str, down: bool) {
        if input.starts_with("Mouse ") {
            self.mouse_button(input, down);
        }
        if down {
            if self.down.insert(input.to_string()) {
                self.went_down.insert(input.to_string());
            }
            self.by_pad = input.starts_with("Pad ");
            if let Some(typed) = Typed::of_key(input) {
                self.type_in(typed);
            }
        } else if self.down.remove(input) && input == POINTER_BUTTON {
            self.button_went_up = true;
        }
    }

    /// The key `input` is still held, and its typing goes on.
    pub fn again(&mut self, input: &str) {
        if let Some(typed) = Typed::of_key(input).filter(Typed::repeats) {
            self.type_in(typed);
        }
    }

    /// Something was typed: heard if the player is in a text box.
    pub fn type_in(&mut self, typed: Typed) {
        if self.typed.len() < MOST_TYPED {
            self.typed.push(typed);
        }
    }

    /// A button of the mouse went down or up.
    fn mouse_button(&mut self, input: &str, down: bool) {
        // Kept for the screens' next drawing; a few are plenty.
        if self.clicks.len() >= 16 {
            self.clicks.remove(0);
        }
        self.clicks.push((input.to_string(), down));
        if down {
            self.clicked_at = self.pointer;
        }
    }

    /// The mouse's downs and ups waiting, taken over what it's on now.
    fn settle_clicks(&mut self) {
        let kept = self.on_screen.as_ref().is_some_and(|o| o.keeps_clicks);
        for (input, down) in std::mem::take(&mut self.clicks) {
            if input == POINTER_BUTTON {
                self.settle_click(down);
            }
            if down && kept {
                self.screens_own.insert(input);
            } else if down {
                self.screens_own.remove(&input);
            }
        }
    }

    /// One down or up of the left button, over what the mouse is on now: a
    /// screen's button it went down on and comes up on is pressed.
    fn settle_click(&mut self, down: bool) {
        if down {
            self.pressing = self.on_screen.clone().filter(|o| o.button.is_some());
        } else if let Some(went) = self.pressing.take()
            && self.on_screen.as_ref() == Some(&went)
            && let Some((heard, words)) = went.button
            && !heard.is_empty()
        {
            self.pressed.push(Pressed {
                heard,
                item: went.item.unwrap_or(0),
                words,
            });
        }
    }

    /// What the mouse is over on the screens now, or nothing.
    pub fn set_on_screen(&mut self, on: Option<OnScreen>) {
        self.on_screen = on;
        self.moved = false;
        self.settle_clicks();
    }

    /// The gamepad's sticks are now `sticks` (at rest when none is
    /// connected). Its buttons come through [`Devices::set`].
    pub fn set_sticks(&mut self, sticks: Sticks) {
        self.sticks = sticks;
    }

    /// The mouse, held by the game, moved by `by` points, right and down.
    pub fn move_mouse(&mut self, by: [f32; 2]) {
        if by.iter().all(|n| n.is_finite()) {
            self.mouse = [self.mouse[0] + by[0], self.mouse[1] + by[1]];
        }
    }

    /// The mouse points at `at` in the world.
    pub fn set_pointer(&mut self, at: [f32; 2]) {
        if at.iter().all(|n| n.is_finite()) {
            self.moved |= self.pointer != Some(at);
            self.pointer = Some(at);
        }
    }

    /// Lets everything go, as when the window loses focus: no key stays
    /// stuck down.
    pub fn release_all(&mut self) {
        if self.down.contains(POINTER_BUTTON) {
            self.button_went_up = true;
        }
        self.down.clear();
        self.sticks = Sticks::default();
        self.mouse = [0.0; 2];
        self.pressing = None;
        self.clicks.clear();
        self.typed.clear();
        self.on_screen = None;
    }

    /// Lets every key and mouse button go, but not the gamepad's: as when the
    /// window loses focus and the gamepad is still heard.
    pub fn release_keys(&mut self) {
        let of_pad = |button: &String| button.starts_with("Pad ");
        if self.down.iter().all(of_pad) {
            return;
        }
        let kept = self.down.iter().filter(|b| of_pad(b)).cloned().collect();
        let sticks = self.sticks;
        self.release_all();
        self.down = kept;
        self.sticks = sticks;
    }

    /// Whether `input`'s press waits for the screens to say what the mouse,
    /// moved since, is on: nothing hears it until then.
    fn waits(&self, input: &str) -> bool {
        self.clicks.iter().any(|(i, down)| *down && i == input)
    }

    /// Every action's state for one tick, then forgets what changed, ready
    /// for the next.
    pub fn sample(&mut self, actions: &Actions) -> Frame {
        // Ticks run between a press and the screens' next drawing: what the
        // mouse was last on holds while it rests.
        if !self.moved {
            self.settle_clicks();
        }
        let mut frame = Frame::default();
        let mut held_now = BTreeSet::new();
        for (name, action) in &actions.0 {
            let state = self.state_of(action, self.was_held.contains(name));
            if state.held {
                held_now.insert(name.clone());
            }
            frame.actions.insert(name.clone(), state);
        }
        self.was_held = held_now;
        let waits = self.waits(POINTER_BUTTON);
        let held = self.down.contains(POINTER_BUTTON) && !waits;
        frame.button = ActionState {
            held,
            pressed: self.went_down.contains(POINTER_BUTTON) && !waits && !self.button_was,
            released: self.button_went_up && self.button_was,
            axis: [0.0, 0.0],
        };
        // A press and let go between two ticks is a press then a release.
        if frame.button.pressed && !held {
            frame.button.released = true;
        }
        self.button_was = held;
        self.button_went_up &= waits && !self.button_was;
        frame.lean = self.lean();
        frame.by_pad = self.by_pad;
        let of_pad = self.went_down.iter().filter(|i| i.starts_with("Pad "));
        frame.pads = of_pad.cloned().collect();
        let mut went_down = std::mem::take(&mut self.went_down);
        // A click counts where it was made, though the mouse has gone on.
        let clicked = |input: &String| input.starts_with("Mouse ") && !self.waits(input);
        let clicked_at = self.clicked_at.filter(|_| went_down.iter().any(clicked));
        went_down.retain(|input| self.waits(input));
        self.went_down = went_down;
        self.screens_own.retain(|input| self.down.contains(input));
        frame.pointer = clicked_at.or(self.pointer);
        frame.on_screen = self.on_screen.is_some();
        frame.pointed = self.on_screen.as_ref().map(|o| o.part.clone());
        frame.pointed_item = self.on_screen.as_ref().and_then(|o| o.item);
        frame.pressed = std::mem::take(&mut self.pressed);
        frame.typed = std::mem::take(&mut self.typed);
        frame.mouse = std::mem::take(&mut self.mouse);
        frame
    }

    /// The way the gamepad's arrows or left stick are pushed.
    fn lean(&self) -> [f32; 2] {
        let on = |input: &str| {
            let down = self.down.contains(input) || self.went_down.contains(input);
            f32::from(u8::from(down))
        };
        let arrows = [
            on("Pad Right") - on("Pad Left"),
            on("Pad Up") - on("Pad Down"),
        ];
        let dead = self.dead_zone.unwrap_or(DEAD_ZONE);
        let stick = stick_lean(self.sticks.left, dead);
        at_most_one([arrows[0] + stick[0], arrows[1] + stick[1]])
    }

    /// Whether the game's actions hear `input`: not one a screen keeps, or
    /// may yet.
    fn is_the_game_s(&self, input: &str) -> bool {
        !self.screens_own.contains(input) && !self.waits(input)
    }

    fn any_down(&self, list: &[String]) -> bool {
        list.iter()
            .any(|input| self.down.contains(input) && self.is_the_game_s(input))
    }

    fn any_went_down(&self, list: &[String]) -> bool {
        list.iter()
            .any(|input| self.went_down.contains(input) && self.is_the_game_s(input))
    }

    fn state_of(&self, action: &Action, was_held: bool) -> ActionState {
        let (held, went, axis) = match action {
            Action::Button(inputs) => (self.any_down(inputs), self.any_went_down(inputs), [0.0; 2]),
            Action::Axis {
                left,
                right,
                down,
                up,
                sticks,
            } => {
                // A key tapped between two ticks, already up again, still
                // points its way for the tick it was pressed in.
                let on = |inputs: &[String]| self.any_down(inputs) || self.any_went_down(inputs);
                let way = |minus: &[String], plus: &[String]| {
                    f32::from(u8::from(on(plus))) - f32::from(u8::from(on(minus)))
                };
                let mut axis = [way(left, right), way(down, up)];
                let dead = self.dead_zone.unwrap_or(DEAD_ZONE);
                for stick in sticks {
                    let lean = match stick.as_str() {
                        "Pad LeftStick" => stick_lean(self.sticks.left, dead),
                        "Pad RightStick" => stick_lean(self.sticks.right, dead),
                        _ => [0.0; 2],
                    };
                    axis = [axis[0] + lean[0], axis[1] + lean[1]];
                }
                let axis = at_most_one(axis);
                let all: Vec<String> = [left, right, down, up]
                    .into_iter()
                    .flatten()
                    .cloned()
                    .collect();
                (axis != [0.0; 2], self.any_went_down(&all), axis)
            }
        };
        ActionState {
            held,
            // A tap between two ticks: pressed and released in the same tick.
            pressed: (held && !was_held) || went,
            released: (was_held && !held) || (went && !held),
            axis,
        }
    }
}

/// A stick's lean past the dead zone `dead`, rescaled so it starts at 0
/// there.
fn stick_lean(v: [f32; 2], dead: f32) -> [f32; 2] {
    let length = v[0].hypot(v[1]);
    if !length.is_finite() || length <= 0.0 || length < dead {
        return [0.0; 2];
    }
    let scale = (length.min(1.0) - dead) / (1.0 - dead) / length;
    [v[0] * scale, v[1] * scale]
}

/// `v` shortened to length 1 if it's longer, so diagonals aren't faster.
fn at_most_one(v: [f32; 2]) -> [f32; 2] {
    let length = v[0].hypot(v[1]);
    if !length.is_finite() {
        return [0.0; 2];
    }
    if length > 1.0 {
        [v[0] / length, v[1] / length]
    } else {
        v
    }
}
