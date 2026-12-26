//! Screens: text, pictures, bars,
//! panels, buttons, lists and pop-ups drawn over the game, each screen a
//! file of its own (`hud.cscreen`, TOML) made in the editor's Screen page.
//! A screen is laid out on its design size (the game's picture if it has
//! none), scaled to fit the window. Each element sits in another (its
//! parent) or on the screen, pinned to a corner, an edge or the middle of
//! it, an offset from there in pixels and as a share of the parent, its
//! size likewise; so a part can fill the rest of the one it's in. A list
//! repeats the parts in it once for each item game code gives it, and a
//! pop-up starts hidden and is drawn over everything else. A panel's or a
//! pop-up's parts can go in a row or a column instead of where they're
//! pinned, and it can be as big as they need.
//!
//! An element's values come from the game: a text's words are Cas text,
//! so `Gold {Score.coins}` reads a single module's field each tick, and a
//! bar's value and most are Cas numbers (`Player.hp`, `Player.maxHp`).
//! The engine puts these into the game's code ([`code`]), so Cas checks
//! every name; game code can also set any element itself.

use crate::shapes::{MOST_POINTS, Point};
use serde::{Deserialize, Serialize};

/// A screen file's extension.
pub const EXTENSION: &str = "cscreen";
/// The file's format: a newer one is refused.
pub const FORMAT: u32 = 1;
/// The most bytes a screen file may have.
pub const MAX_BYTES: usize = 1 << 20;
/// The most elements a screen may have.
pub const MOST_ELEMENTS: usize = 200;
/// The longest an element's words, value or most may be, in characters.
pub const LONGEST_WORDS: usize = 2_000;
/// The furthest an offset or size may be, in the game's pixels.
pub const FURTHEST: f32 = 10_000.0;
/// The least and most a text's size may be, in the game's pixels.
pub const TEXT_SIZE: (f32, f32) = (4.0, 400.0);
/// The least and most a screen's design size may be, each way, in pixels.
pub const DESIGN: (u32, u32) = (16, 8192);
/// The furthest a share of the parent may be, each way (10 is ten times
/// the parent).
pub const FURTHEST_SHARE: f32 = 10.0;
/// The most items a list shows.
pub const MOST_ITEMS: usize = 200;

/// Why a screen file can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenError(pub String);

impl std::fmt::Display for ScreenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ScreenError {}

/// Where an element is pinned on the game's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)] // Each is its name.
pub enum Pin {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Middle,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Pin {
    /// Every pin, in the order a list shows them.
    pub const ALL: [Pin; 9] = [
        Pin::TopLeft,
        Pin::Top,
        Pin::TopRight,
        Pin::Left,
        Pin::Middle,
        Pin::Right,
        Pin::BottomLeft,
        Pin::Bottom,
        Pin::BottomRight,
    ];

    /// Its name, as people see it.
    pub fn name(self) -> &'static str {
        match self {
            Pin::TopLeft => "Top left",
            Pin::Top => "Top",
            Pin::TopRight => "Top right",
            Pin::Left => "Left",
            Pin::Middle => "Middle",
            Pin::Right => "Right",
            Pin::BottomLeft => "Bottom left",
            Pin::Bottom => "Bottom",
            Pin::BottomRight => "Bottom right",
        }
    }

    /// Where it is across and down: 0 at the start (left, top), 1 in the
    /// middle, 2 at the end (right, bottom).
    fn share(self) -> [u8; 2] {
        let across = match self {
            Pin::TopLeft | Pin::Left | Pin::BottomLeft => 0,
            Pin::Top | Pin::Middle | Pin::Bottom => 1,
            Pin::TopRight | Pin::Right | Pin::BottomRight => 2,
        };
        let down = match self {
            Pin::TopLeft | Pin::Top | Pin::TopRight => 0,
            Pin::Left | Pin::Middle | Pin::Right => 1,
            Pin::BottomLeft | Pin::Bottom | Pin::BottomRight => 2,
        };
        [across, down]
    }
}

/// The most a text's lines curve either way, in degrees for each 100 pixels.
pub const MOST_CURVE: f32 = 180.0;

/// How a text fits its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    /// On one line, its box as big as its words.
    #[default]
    OneLine,
    /// Its lines broken to fit its box's width.
    Wrap,
    /// Broken to fit its width, and smaller until it fits its height too.
    Shrink,
    /// Broken to fit its width, ending with "…" where its height runs out.
    End,
}

impl Fit {
    /// Every way, in the order the Screen page offers them.
    pub const ALL: [Fit; 4] = [Fit::OneLine, Fit::Wrap, Fit::Shrink, Fit::End];

    /// Its name, as the Screen page shows it.
    pub fn name(self) -> &'static str {
        match self {
            Fit::OneLine => "One line",
            Fit::Wrap => "Wrap",
            Fit::Shrink => "Shrink",
            Fit::End => "End with …",
        }
    }

    fn is_one_line(&self) -> bool {
        *self == Fit::OneLine
    }
}

/// Which way a text's lines line up in its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Align {
    /// Against its left edge.
    #[default]
    Left,
    /// In its middle.
    Middle,
    /// Against its right edge.
    Right,
}

impl Align {
    /// Every way, in the order the Screen page offers them.
    pub const ALL: [Align; 3] = [Align::Left, Align::Middle, Align::Right];

    /// Its name, as the Screen page shows it.
    pub fn name(self) -> &'static str {
        match self {
            Align::Left => "Left",
            Align::Middle => "Middle",
            Align::Right => "Right",
        }
    }

    /// How far a button's words lined up so stay from its sides.
    pub fn side(self) -> f32 {
        match self {
            Align::Middle => 2.0,
            _ => 4.0,
        }
    }

    fn is_left(&self) -> bool {
        *self == Align::Left
    }
}

/// How the parts in a panel go together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Flow {
    /// Each where it's pinned.
    #[default]
    Free,
    /// One beside the other, in the list's order.
    Row,
    /// One under the other.
    Column,
}

impl Flow {
    /// The way its parts follow each other: 0 across, 1 down; none for
    /// parts that go where they're pinned.
    pub fn way(self) -> Option<usize> {
        match self {
            Flow::Free => None,
            Flow::Row => Some(0),
            Flow::Column => Some(1),
        }
    }

    fn is_free(&self) -> bool {
        *self == Flow::Free
    }
}

/// The way a whole screen is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Drawing {
    /// As its parts are made.
    #[default]
    Plain,
    /// With a line round its words, boxes and shapes.
    Outline,
    /// With a light round them.
    Glow,
    /// On the pixels of its own size: words and shapes too.
    Pixel,
}

/// How a whole screen looks, over how its parts do.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Style {
    /// The way it's drawn.
    pub drawing: Drawing,
    /// The line's or the light's colour.
    pub colour: [f32; 4],
    /// How far it reaches, in the screen's pixels.
    pub reach: f32,
    /// How strong the light is, from 0 to 1.
    pub strength: f32,
}

/// The furthest a line or a light round things reaches, in pixels.
pub const FURTHEST_REACH: f32 = 64.0;

impl Default for Style {
    fn default() -> Self {
        Self::of(Drawing::Plain)
    }
}

impl Style {
    /// One drawn that way, as it starts.
    pub fn of(drawing: Drawing) -> Self {
        let (colour, reach) = match drawing {
            Drawing::Glow => ([1.0, 0.7, 0.28, 1.0], 6.0),
            _ => ([0.1, 0.07, 0.08, 1.0], 1.0),
        };
        Self {
            drawing,
            colour,
            reach,
            strength: 0.7,
        }
    }

    fn is_plain(&self) -> bool {
        self.drawing == Drawing::Plain
    }
}

/// How big a player has words and whole screens: 1 as made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    /// Their words.
    pub text: f32,
    /// The whole of each.
    pub screen: f32,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            text: 1.0,
            screen: 1.0,
        }
    }
}

/// The smallest and biggest a player can ever have either.
pub const SIZES: (f32, f32) = (0.5, 3.0);

/// How small and how big a player may have a screen's words, and the whole
/// of it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ForPlayer {
    /// Its words, the least and the most.
    pub text: [f32; 2],
    /// The whole of it, the least and the most.
    pub screen: [f32; 2],
}

impl Default for ForPlayer {
    fn default() -> Self {
        Self {
            text: [0.8, 1.5],
            screen: [0.75, 1.25],
        }
    }
}

impl ForPlayer {
    /// What a player who asks for `sizes` gets on this screen.
    pub fn given(&self, sizes: Sizes) -> Sizes {
        // As made is always one of them.
        let within = |[least, most]: [f32; 2], v: f32| v.max(least.min(1.0)).min(most.max(1.0));
        Sizes {
            text: within(self.text, sizes.text),
            screen: within(self.screen, sizes.screen),
        }
    }

    fn is_usual(&self) -> bool {
        *self == Self::default()
    }

    fn usable(&self) -> bool {
        [self.text, self.screen]
            .iter()
            .all(|[least, most]| (SIZES.0..=1.0).contains(least) && (1.0..=SIZES.1).contains(most))
    }
}

/// How a part looks while it's pointed at, or pressed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Reaction {
    /// Its fill then, if it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<[f32; 4]>,
    /// How big it is then, about its middle: 1 as made.
    #[serde(default = "as_made")]
    pub size: f32,
}

impl Default for Reaction {
    fn default() -> Self {
        Self {
            colour: None,
            size: 1.0,
        }
    }
}

/// How a part answers the mouse, and the keys when they're on it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Reacts {
    /// While it's pointed at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointed: Option<Reaction>,
    /// While it's pressed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressed: Option<Reaction>,
    /// How long it takes to change, in seconds.
    #[serde(default = "quickly")]
    pub takes: f32,
}

impl Default for Reacts {
    fn default() -> Self {
        Self {
            pointed: None,
            pressed: None,
            takes: quickly(),
        }
    }
}

impl Reacts {
    fn is_none(&self) -> bool {
        self.pointed.is_none() && self.pressed.is_none()
    }

    /// Whether its numbers are real and in range.
    fn usable(&self) -> bool {
        let sound = |r: Option<Reaction>| {
            r.is_none_or(|r| {
                (0.0..=BIGGEST_REACTION).contains(&r.size) && r.colour.is_none_or(|c| colour_ok(&c))
            })
        };
        sound(self.pointed) && sound(self.pressed) && (0.0..=SLOWEST_REACTION).contains(&self.takes)
    }
}

/// The biggest a part grows to as it reacts.
pub const BIGGEST_REACTION: f32 = 10.0;
/// The longest that takes, in seconds.
pub const SLOWEST_REACTION: f32 = 10.0;

fn as_made() -> f32 {
    1.0
}

fn quickly() -> f32 {
    0.1
}

/// The longest pause markup can ask for, in seconds.
pub const LONGEST_PAUSE: f32 = 10.0;

/// A piece of a text's words drawn one way: plain or bold, in its own
/// colour or the text's, still or waving; or a picture among the words, or
/// a pause while they type out.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// Its words: none for a picture or a pause.
    pub words: String,
    /// Whether it's bold.
    pub bold: bool,
    /// Its colour, if markup gave it one.
    pub colour: Option<[f32; 4]>,
    /// Whether its letters wave up and down.
    pub wave: bool,
    /// A picture among the words, by its name (`Coin`, or `Ui.Coin` for a
    /// piece of the picture `Ui`), as big as a letter.
    pub icon: Option<String>,
    /// A pause while the words type out, in seconds.
    pub pause: f32,
}

impl Run {
    fn words(words: &str, bold: bool, colour: Option<[f32; 4]>, wave: bool) -> Self {
        Self {
            words: words.to_string(),
            bold,
            colour,
            wave,
            icon: None,
            pause: 0.0,
        }
    }

    /// How many letters it counts as while typing out: its words', or one
    /// for a picture.
    pub fn letters(&self) -> usize {
        if self.icon.is_some() {
            1
        } else {
            self.words.chars().count()
        }
    }
}

/// A text's words, split where its markup changes how they're drawn:
/// `[b]bold[/b]`, `[colour=#e05050]red[/colour]` (or `color`, and a colour
/// with see-through as `#rrggbbaa`) and `[wave]waving[/wave]`, which can be
/// inside each other; `[icon=Coin]`, a picture among the words (by its
/// name, `Ui.Coin` for a piece of one, or the piece's name alone; with
/// `nothing`, none); and `[pause 0.5]` (or
/// `[pause=0.5]`), a wait while they type out, at most
/// [`LONGEST_PAUSE`] seconds. `[[` is a plain `[`. Anything else in
/// brackets is drawn as written, and so is a tag never closed (it carries
/// on to the end).
pub fn runs(words: &str) -> Vec<Run> {
    let mut found: Vec<Run> = Vec::new();
    let mut bold = 0usize;
    let mut wave = 0usize;
    let mut colours: Vec<[f32; 4]> = Vec::new();
    let mut now = String::new();
    let mut rest = words;
    let flush =
        |now: &mut String, found: &mut Vec<Run>, bold: usize, wave: usize, colours: &[[f32; 4]]| {
            if now.is_empty() {
                return;
            }
            let run = Run::words(now, bold > 0, colours.last().copied(), wave > 0);
            match found.last_mut() {
                Some(last)
                    if last.icon.is_none()
                        && last.pause == 0.0
                        && last.bold == run.bold
                        && last.colour == run.colour
                        && last.wave == run.wave =>
                {
                    last.words.push_str(now);
                }
                _ => found.push(run),
            }
            now.clear();
        };
    while let Some(open) = rest.find('[') {
        now.push_str(&rest[..open]);
        rest = &rest[open..];
        if let Some(after) = rest.strip_prefix("[[") {
            now.push('[');
            rest = after;
            continue;
        }
        let Some(close) = rest.find(']') else {
            break;
        };
        let written = rest[1..close].trim();
        let tag = written.to_ascii_lowercase();
        let colour = tag
            .strip_prefix("colour=")
            .or_else(|| tag.strip_prefix("color="))
            .and_then(hex_colour);
        let icon = written
            .strip_prefix("icon=")
            .or_else(|| written.strip_prefix("Icon="))
            .map(str::trim)
            .filter(|name| {
                !name.is_empty()
                    && name.chars().count() <= 200
                    && name
                        .chars()
                        .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
            });
        let pause = tag
            .strip_prefix("pause")
            .map(|n| n.trim_start_matches([' ', '=']))
            .and_then(|n| n.trim().parse::<f32>().ok())
            .filter(|n| n.is_finite() && *n >= 0.0);
        let mut known = true;
        match tag.as_str() {
            "b" => {
                flush(&mut now, &mut found, bold, wave, &colours);
                bold += 1;
            }
            "/b" if bold > 0 => {
                flush(&mut now, &mut found, bold, wave, &colours);
                bold -= 1;
            }
            "wave" => {
                flush(&mut now, &mut found, bold, wave, &colours);
                wave += 1;
            }
            "/wave" if wave > 0 => {
                flush(&mut now, &mut found, bold, wave, &colours);
                wave -= 1;
            }
            "/colour" | "/color" if !colours.is_empty() => {
                flush(&mut now, &mut found, bold, wave, &colours);
                colours.pop();
            }
            _ => {
                flush(&mut now, &mut found, bold, wave, &colours);
                if let Some(colour) = colour {
                    colours.push(colour);
                } else if tag == "icon=nothing" {
                    // What code shows has none: an empty place in a bag.
                } else if let Some(icon) = icon {
                    found.push(Run {
                        icon: Some(icon.to_string()),
                        ..Run::words("", bold > 0, colours.last().copied(), wave > 0)
                    });
                } else if let Some(pause) = pause {
                    // A pause of nothing waits for nothing.
                    if pause > 0.0 {
                        found.push(Run {
                            pause: pause.min(LONGEST_PAUSE),
                            ..Run::words("", false, None, false)
                        });
                    }
                } else {
                    known = false;
                }
            }
        }
        if known {
            rest = &rest[close + 1..];
        } else {
            now.push('[');
            rest = &rest[1..];
        }
    }
    now.push_str(rest);
    flush(&mut now, &mut found, bold, wave, &colours);
    found
}

/// The words of `runs`, without their markup.
pub fn plain(words: &str) -> String {
    runs(words).into_iter().map(|r| r.words).collect()
}

/// A colour written `#rrggbb` or `#rrggbbaa`.
pub fn hex_colour(text: &str) -> Option<[f32; 4]> {
    let hex = text.trim().strip_prefix('#')?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.is_ascii() {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    let alpha = if hex.len() == 8 { byte(6)? } else { 255 };
    Some([byte(0)?, byte(2)?, byte(4)?, alpha].map(|b| f32::from(b) / 255.0))
}

/// What an element shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Shows {
    /// Words, as Cas text: `{…}` reads a single module's field.
    Text {
        /// The words, with markup (see [`runs`]).
        words: String,
        /// How tall its letters are, in the game's pixels.
        text_size: f32,
        /// Its colour: red, green, blue, see-through, 0 to 1.
        colour: [f32; 4],
        /// The project's font it's in, by name: empty for the editor's own.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        font: String,
        /// How it fits its box.
        #[serde(default, skip_serializing_if = "Fit::is_one_line")]
        fit: Fit,
        /// Which way its lines line up.
        #[serde(default, skip_serializing_if = "Align::is_left")]
        align: Align,
        /// How many letters a second it types out at while the game runs,
        /// as its words change: 0 for all at once.
        #[serde(default, skip_serializing_if = "is_nothing")]
        typing: f32,
        /// The sound each tick of typing plays, by its name: empty for none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        typing_sound: String,
        /// How much its lines turn, in degrees for each 100 pixels along
        /// them: up in the middle, down there below 0, straight at 0.
        #[serde(default, skip_serializing_if = "is_nothing")]
        curve: f32,
    },
    /// A picture, by its look key (as a sprite's), or a piece of one.
    Picture {
        /// The picture's key, empty for none yet.
        picture: String,
        /// A piece of it, by name, if not the whole picture.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        piece: Option<String>,
    },
    /// A panel: a box to put other parts in, filled and edged.
    Panel {
        /// Its fill.
        fill: [f32; 4],
        /// Its edge's colour.
        edge: [f32; 4],
        /// Its edge's width, in pixels: 0 for none.
        edge_width: f32,
        /// How round its corners are, in pixels.
        corners: f32,
    },
    /// A button: words on a panel, lighter when pointed at. Pressed, game
    /// code hears `heard` on the screen (with the item, in a list).
    Button {
        /// Its words, as Cas text, as a text's.
        words: String,
        /// How tall its letters are, in pixels.
        text_size: f32,
        /// Its words' colour.
        colour: [f32; 4],
        /// The project's font its words are in, by name: empty for the
        /// editor's own.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        font: String,
        /// Its fill.
        fill: [f32; 4],
        /// Its fill when pointed at.
        pointed: [f32; 4],
        /// How round its corners are, in pixels.
        corners: f32,
        /// What game code hears when it's pressed: a name, like
        /// `ChoicePicked`; empty for nothing.
        heard: String,
        /// Which way its words line up.
        #[serde(default = "in_the_middle", skip_serializing_if = "is_in_the_middle")]
        align: Align,
    },
    /// A text box: words the player types. Kept, game code hears `heard`
    /// with them.
    TextBox {
        /// What it says while it's empty, as Cas text.
        hint: String,
        /// The most letters it takes.
        longest: u32,
        /// How tall its letters are, in pixels.
        text_size: f32,
        /// Its words' colour, fainter for `hint`.
        colour: [f32; 4],
        /// The project's font its words are in, by name: empty for the
        /// editor's own.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        font: String,
        /// Its fill.
        fill: [f32; 4],
        /// Its edge's colour.
        edge: [f32; 4],
        /// Its edge's colour while the player is on it or types in it.
        typed_edge: [f32; 4],
        /// Its edge's width, in pixels: 0 for none.
        edge_width: f32,
        /// How round its corners are, in pixels.
        corners: f32,
        /// What game code hears when its words are kept: a name, like
        /// `FarmNamed`; empty for nothing.
        heard: String,
    },
    /// A list: the parts in it, repeated once for each of its items, `gap`
    /// pixels apart. The items are the game's own ([`Shows::List::from`]),
    /// each `item` in its parts' words (`{item.count}`), or given by game
    /// code as words (`Screens.setItems`), each `{item}`.
    List {
        /// The gap between items, in pixels.
        gap: f32,
        /// Whether items go across rather than down.
        across: bool,
        /// Whether they fill the box across, then go on below.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        grid: bool,
        /// The items, as Cas: a list one of the game's modules keeps
        /// (`Bag.slots`), or a table's rows (`Item`). Empty for those game
        /// code gives.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        from: String,
        /// What each of them is, as Cas's type: `Slot`.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        each: String,
    },
    /// A pop-up: a panel that starts hidden, shown by game code
    /// (`Screens.showPart`), drawn over everything else.
    Popup {
        /// Its fill.
        fill: [f32; 4],
        /// Its edge's colour.
        edge: [f32; 4],
        /// Its edge's width, in pixels.
        edge_width: f32,
        /// How round its corners are, in pixels.
        corners: f32,
    },
    /// A shape drawn with points, straight or bent between them: an
    /// ellipse, a line, or anything the pen draws.
    Shape {
        /// Its points, as shares of its box.
        points: Vec<Point>,
        /// Whether its line goes back to where it began, and it's filled.
        closed: bool,
        /// Its fill.
        fill: [f32; 4],
        /// Its line's colour.
        edge: [f32; 4],
        /// Its line's width, in pixels: 0 for none.
        edge_width: f32,
    },
    /// A bar filled as far as its value is of its most.
    Bar {
        /// Its value, as Cas: `Player.hp`. Empty for one set by code.
        value: String,
        /// Its most, as Cas: `Player.maxHp`, or a number.
        most: String,
        /// The filled part's colour.
        fill: [f32; 4],
        /// The empty part's colour.
        back: [f32; 4],
        /// The filled part's colour while it's low, if it has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        low: Option<[f32; 4]>,
        /// How full it is when it's low, or less, from 0 to 1.
        #[serde(default = "low_share", skip_serializing_if = "is_low_share")]
        low_at: f32,
    },
}

impl Shows {
    /// Whether it's words on one line, as big as they are.
    pub fn is_one_line(&self) -> bool {
        matches!(
            self,
            Shows::Text {
                fit: Fit::OneLine,
                ..
            }
        )
    }
}

/// One element of a screen. (Its kind's fields sit beside its own, so
/// fields a file has that no kind knows are passed over rather than
/// refused.)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Element {
    /// Its name: game code names it `ScreenPart.Hud.Gold`.
    pub name: String,
    /// Where it's pinned.
    #[serde(default)]
    pub pin: Pin,
    /// How far from its pin, across and down, in the game's pixels.
    #[serde(default)]
    pub offset: [f32; 2],
    /// Its size, across and down, in the game's pixels: a picture's or a
    /// bar's (a text sizes itself, unless it has a share of its parent).
    #[serde(default = "small")]
    pub size: [f32; 2],
    /// The element it sits in, by name: none (or one that isn't there)
    /// for the screen itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// More offset, as a share of its parent's size (0.25 a quarter).
    #[serde(default, skip_serializing_if = "is_none_share")]
    pub offset_share: [f32; 2],
    /// More size, as a share of its parent's (1 all of it): a share with
    /// a negative offset in pixels fills the rest of the parent.
    #[serde(default, skip_serializing_if = "is_none_share")]
    pub size_share: [f32; 2],
    /// Whether it's as wide, and as high, as what's in it needs: a panel's
    /// or a pop-up's, its own size there unused.
    #[serde(default, skip_serializing_if = "is_neither")]
    pub fits: [bool; 2],
    /// The room kept clear inside it, all round, in pixels.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub pad: f32,
    /// How the parts in it go together: a panel's or a pop-up's.
    #[serde(default, skip_serializing_if = "Flow::is_free")]
    pub flow: Flow,
    /// How far apart parts in a row or a column are, in pixels.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub apart: f32,
    /// How it answers being pointed at and pressed.
    #[serde(default, skip_serializing_if = "Reacts::is_none")]
    pub reacts: Reacts,
    /// What game code hears when it's clicked, for a part that isn't a
    /// button: a name, like `FairOpened`. Empty for one that takes no
    /// clicks.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sends: String,
    /// Whether it starts hidden, until game code shows it (a pop-up does).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// What it's shown while, as Cas: a yes or no, such as `Bag.isFull()`.
    /// Empty for one shown as it starts, until code says otherwise.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shown_while: String,
    /// The colour it has instead of its own, as Cas: `Clock.sky`. Its fill,
    /// or a text's words. Empty for its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub colour_from: String,
    /// What it shows.
    #[serde(flatten)]
    pub shows: Shows,
}

/// The most letters a text box can be made to take.
pub const LONGEST_TYPED: u32 = 200;

/// How full a bar is when it's low, unless its file says.
pub const LOW: f32 = 0.3;

fn in_the_middle() -> Align {
    Align::Middle
}

fn is_in_the_middle(align: &Align) -> bool {
    *align == Align::Middle
}

fn low_share() -> f32 {
    LOW
}

fn is_low_share(share: &f32) -> bool {
    *share == LOW
}

fn small() -> [f32; 2] {
    [48.0, 8.0]
}

fn is_neither(both: &[bool; 2]) -> bool {
    *both == [false, false]
}

fn is_nothing(n: &f32) -> bool {
    *n == 0.0
}

/// The fastest a text can type out, in letters a second.
pub const FASTEST_TYPING: f32 = 1000.0;

/// How many of `words`' letters (a picture counts as one) are out after
/// `seconds` of typing at `speed` letters a second, and how many there are
/// in all. The first letter is out at once, and each after `1 / speed`
/// seconds more, plus any `[pause]` before it. A speed of 0 has them all
/// out at once.
pub fn typed(words: &str, speed: f32, seconds: f64) -> (usize, usize) {
    let found = runs(words);
    let total: usize = found.iter().map(Run::letters).sum();
    if speed <= 0.0 || !speed.is_finite() {
        return (total, total);
    }
    let each = 1.0 / f64::from(speed.min(FASTEST_TYPING));
    let mut at = 0.0;
    let mut out = 0;
    for run in &found {
        if run.pause > 0.0 {
            at += f64::from(run.pause);
            continue;
        }
        for _ in 0..run.letters() {
            if at > seconds + 1e-9 {
                return (out, total);
            }
            out += 1;
            at += each;
        }
    }
    (out, total)
}

fn is_none_share(share: &[f32; 2]) -> bool {
    *share == [0.0, 0.0]
}

/// Where an element was laid out (see [`Screen::layout`]): which, its box
/// (left, top, width, height, in design pixels), which of its list's items
/// it's drawn for, if it's in a list, and how much it's scaled and faded,
/// with what it sits in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Laid {
    /// The element, by its place in the screen's list.
    pub element: usize,
    /// Its box: left, top, width, height.
    pub rect: [f32; 4],
    /// Which item of the list it's in, if it's in one.
    pub item: Option<usize>,
    /// How much it's scaled: its text and edges grow by this too.
    pub scale: f32,
    /// How solid it is, from 0 (gone) to 1.
    pub fade: f32,
    /// How wide a button's words may be, before `scale`, where the player
    /// wants them bigger than made; none where they're as made.
    pub words: Option<f32>,
}

/// How game code has moved, faded and scaled a part while the game runs
/// (as a tween slides it): carried by everything in it too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartLook {
    /// Pixels it's moved by, across and down, from where it's laid.
    pub offset: [f32; 2],
    /// How solid it is, from 0 (gone) to 1.
    pub fade: f32,
    /// How big it is, about its middle: 1 as made.
    pub scale: f32,
}

impl Default for PartLook {
    fn default() -> Self {
        Self {
            offset: [0.0, 0.0],
            fade: 1.0,
            scale: 1.0,
        }
    }
}

/// How tall a button has to be, for its list's item if it's in one, with its
/// words at most so wide.
pub type ButtonHeight<'a> = dyn Fn(&Element, Option<usize>, f32) -> Option<f32> + 'a;

/// What [`Screen::layout`] asks of the game about each element: a text's
/// laid-out size for its words (for an item of a list, if it's in one),
/// whether it's shown (one hidden hides all it holds), how many items a
/// list has, and how it's moved, faded and scaled.
pub struct Asks<'a> {
    /// A text's size for its words, at scale 1.
    pub text_size: &'a dyn Fn(&Element, Option<usize>) -> [f32; 2],
    /// Whether it's shown, for its list's item if it's in one.
    pub shown: &'a dyn Fn(&Element, Option<usize>) -> bool,
    /// How many items a list has.
    pub items: &'a dyn Fn(&Element) -> usize,
    /// How it's moved, faded and scaled.
    pub look: &'a dyn Fn(&Element) -> PartLook,
    /// How tall a button has to be for its words, so wide at most, where the
    /// player wants them bigger than made; none where it's as made.
    pub button_height: &'a ButtonHeight<'a>,
}

/// Where a part's box is drawn: its local box scaled by `scale` and moved
/// by `shift`.
#[derive(Debug, Clone, Copy)]
struct Placing {
    scale: f32,
    shift: [f32; 2],
    fade: f32,
}

impl Placing {
    fn rect(&self, r: [f32; 4]) -> [f32; 4] {
        [
            r[0] * self.scale + self.shift[0],
            r[1] * self.scale + self.shift[1],
            r[2] * self.scale,
            r[3] * self.scale,
        ]
    }
}

impl Element {
    /// A new element, `name`, showing `shows`, at the top left of the
    /// screen, `size` pixels.
    fn new(name: &str, size: [f32; 2], shows: Shows) -> Self {
        Self {
            name: name.to_string(),
            pin: Pin::TopLeft,
            offset: [8.0, 8.0],
            size,
            parent: None,
            offset_share: [0.0, 0.0],
            size_share: [0.0, 0.0],
            fits: [false, false],
            pad: 0.0,
            flow: Flow::Free,
            apart: 0.0,
            reacts: Reacts::default(),
            sends: String::new(),
            hidden: false,
            shown_while: String::new(),
            colour_from: String::new(),
            shows,
        }
    }

    /// A new text, `name`, at the top left.
    pub fn text(name: &str) -> Self {
        Self::new(
            name,
            [64.0, 10.0],
            Shows::Text {
                words: "Words".to_string(),
                text_size: 10.0,
                colour: [1.0, 1.0, 1.0, 1.0],
                font: String::new(),
                fit: Fit::OneLine,
                align: Align::Left,
                typing: 0.0,
                typing_sound: String::new(),
                curve: 0.0,
            },
        )
    }

    /// A new picture, `name`, at the top left.
    pub fn picture(name: &str) -> Self {
        Self::new(
            name,
            [16.0, 16.0],
            Shows::Picture {
                picture: String::new(),
                piece: None,
            },
        )
    }

    /// A new bar, `name`, at the top left.
    pub fn bar(name: &str) -> Self {
        Self::new(
            name,
            [60.0, 6.0],
            Shows::Bar {
                value: String::new(),
                most: "100".to_string(),
                fill: [0.9, 0.33, 0.3, 1.0],
                back: [0.23, 0.08, 0.08, 1.0],
                low: None,
                low_at: LOW,
            },
        )
    }

    /// A new panel, `name`, at the top left.
    pub fn panel(name: &str) -> Self {
        Self::new(
            name,
            [160.0, 80.0],
            Shows::Panel {
                fill: [0.13, 0.15, 0.18, 0.95],
                edge: [0.85, 0.79, 0.63, 1.0],
                edge_width: 2.0,
                corners: 6.0,
            },
        )
    }

    /// A new shape, `name`, of `points`, filled if it's `closed`.
    pub fn shape(name: &str, points: Vec<Point>, closed: bool) -> Self {
        Self::new(
            name,
            [48.0, 32.0],
            Shows::Shape {
                points,
                closed,
                fill: if closed {
                    [0.85, 0.33, 0.29, 1.0]
                } else {
                    [0.0; 4]
                },
                edge: if closed {
                    [0.23, 0.16, 0.18, 1.0]
                } else {
                    [1.0; 4]
                },
                edge_width: if closed { 1.0 } else { 2.0 },
            },
        )
    }

    /// A new ellipse, `name`, at the top left.
    pub fn ellipse(name: &str) -> Self {
        Self::shape(name, crate::shapes::ellipse(), true)
    }

    /// A new line, `name`, at the top left.
    pub fn line(name: &str) -> Self {
        let ends = [[0.0, 0.0], [1.0, 0.0]].map(Point::sharp);
        let line = Self::shape(name, ends.to_vec(), false);
        Self {
            size: [48.0, 1.0],
            ..line
        }
    }

    /// A new button, `name`, at the top left.
    pub fn button(name: &str) -> Self {
        Self::new(
            name,
            [96.0, 20.0],
            Shows::Button {
                words: "Press".to_string(),
                text_size: 10.0,
                colour: [1.0, 1.0, 1.0, 1.0],
                font: String::new(),
                fill: [0.2, 0.24, 0.3, 1.0],
                pointed: [0.3, 0.36, 0.45, 1.0],
                corners: 4.0,
                heard: String::new(),
                align: Align::Middle,
            },
        )
    }

    /// A new text box, `name`, at the top left.
    pub fn text_box(name: &str) -> Self {
        Self::new(
            name,
            [120.0, 18.0],
            Shows::TextBox {
                hint: "Type here".to_string(),
                longest: 20,
                text_size: 10.0,
                colour: [1.0, 1.0, 1.0, 1.0],
                font: String::new(),
                fill: [0.08, 0.09, 0.11, 1.0],
                edge: [0.3, 0.36, 0.45, 1.0],
                typed_edge: [0.95, 0.79, 0.3, 1.0],
                edge_width: 1.0,
                corners: 3.0,
                heard: String::new(),
            },
        )
    }

    /// A new list, `name`, at the top left.
    pub fn list(name: &str) -> Self {
        Self::new(
            name,
            [120.0, 60.0],
            Shows::List {
                gap: 2.0,
                across: false,
                grid: false,
                from: String::new(),
                each: String::new(),
            },
        )
    }

    /// A new pop-up, `name`, in the middle, hidden until game code shows
    /// it.
    pub fn popup(name: &str) -> Self {
        Self {
            pin: Pin::Middle,
            offset: [0.0, 0.0],
            hidden: true,
            ..Self::new(
                name,
                [200.0, 120.0],
                Shows::Popup {
                    fill: [0.1, 0.11, 0.13, 0.97],
                    edge: [0.85, 0.79, 0.63, 1.0],
                    edge_width: 2.0,
                    corners: 8.0,
                },
            )
        }
    }

    /// Its box in a parent box `within` (left, top, width, height): a
    /// text's size is `text_size` (as laid out) unless it has a share of
    /// its parent, the others' their own. Its corner lines up with its
    /// pin: a top-right one's top-right corner is its offset in from the
    /// parent's top-right.
    pub fn place_in(&self, within: [f32; 4], text_size: [f32; 2]) -> [f32; 4] {
        let size = self.own_size([within[2], within[3]], text_size);
        self.place_sized(within, size)
    }

    /// Its size in a parent `within` big, whatever is in it: `text_size`
    /// for a text on one line.
    fn own_size(&self, within: [f32; 2], text_size: [f32; 2]) -> [f32; 2] {
        match self.shows {
            Shows::Text {
                fit: Fit::OneLine, ..
            } if self.size_share == [0.0, 0.0] => text_size,
            _ => [0, 1].map(|n| (self.size[n] + self.size_share[n] * within[n]).max(0.0)),
        }
    }

    /// What game code hears from it, if it can be pressed: a button's or a
    /// text box's, which may be empty, or what another part sends.
    pub fn heard(&self) -> Option<&str> {
        match &self.shows {
            Shows::Button { heard, .. } | Shows::TextBox { heard, .. } => Some(heard),
            _ => (!self.sends.is_empty()).then_some(self.sends.as_str()),
        }
    }

    /// Whether what's in it can say how big it is and go in a row: a panel
    /// or a pop-up.
    pub fn is_box(&self) -> bool {
        matches!(self.shows, Shows::Panel { .. } | Shows::Popup { .. })
    }

    /// The way its parts follow each other, if they do ([`Flow::way`]).
    pub fn flows(&self) -> Option<usize> {
        self.flow.way().filter(|_| self.is_box())
    }

    /// The box inside `rect`, its own, that its parts sit in.
    fn inside(&self, rect: [f32; 4]) -> [f32; 4] {
        let pad = self.pad;
        let [w, h] = [rect[2], rect[3]].map(|v| (v - 2.0 * pad).max(0.0));
        [rect[0] + pad, rect[1] + pad, w, h]
    }

    /// Its box, `size` big, in a parent box `within`.
    fn place_sized(&self, within: [f32; 4], size: [f32; 2]) -> [f32; 4] {
        let [px, py, pw, ph] = within;
        let off = [
            self.offset[0] + self.offset_share[0] * pw,
            self.offset[1] + self.offset_share[1] * ph,
        ];
        let [across, down] = self.pin.share();
        let x = match across {
            0 => px + off[0],
            2 => px + pw - off[0] - size[0],
            _ => px + pw / 2.0 + off[0] - size[0] / 2.0,
        };
        let y = match down {
            0 => py + off[1],
            2 => py + ph - off[1] - size[1],
            _ => py + ph / 2.0 + off[1] - size[1] / 2.0,
        };
        [x, y, size[0], size[1]]
    }

    /// Its box on a picture `resolution` game pixels: its top-left corner
    /// and size, in the game's pixels from the picture's top-left. A text's
    /// size is `text_size` (as laid out), the others' their own. The
    /// element's corner lines up with its pin: a top-right one's top-right
    /// corner is its offset in from the picture's top-right.
    pub fn placed(&self, resolution: [u32; 2], text_size: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let whole = [0.0, 0.0, resolution[0] as f32, resolution[1] as f32];
        let [x, y, w, h] = self.place_in(whole, text_size);
        ([x, y], [w, h])
    }
}

/// When keys and a gamepad reach a screen's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "KeysFile")]
pub enum Keys {
    /// While the game is held still, as by a pause menu.
    #[default]
    WhileHeld,
    /// While it runs too, as on a title screen.
    Always,
    /// Only the mouse, as for a hotbar.
    Never,
}

impl Keys {
    fn is_usual(&self) -> bool {
        *self == Self::default()
    }
}

/// How a file says it: `true` in older ones is always.
#[derive(Deserialize)]
#[serde(untagged)]
enum KeysFile {
    Ticked(bool),
    Says(KeysSaid),
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum KeysSaid {
    WhileHeld,
    Always,
    Never,
}

impl From<KeysFile> for Keys {
    fn from(file: KeysFile) -> Self {
        match file {
            KeysFile::Ticked(false) | KeysFile::Says(KeysSaid::WhileHeld) => Self::WhileHeld,
            KeysFile::Ticked(true) | KeysFile::Says(KeysSaid::Always) => Self::Always,
            KeysFile::Says(KeysSaid::Never) => Self::Never,
        }
    }
}

/// A screen: its elements, each drawn after the one it sits in, in the
/// list's order, pop-ups last, over everything else.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Screen {
    /// The size it's laid out on, in pixels, scaled to fit the window:
    /// none for the game's picture's.
    pub design: Option<[u32; 2]>,
    /// Whether it stays shown when the game goes to another level, as a
    /// HUD does; otherwise a level change hides it, whoever showed it.
    pub stays: bool,
    /// When keys and a gamepad go between its buttons.
    pub keys: Keys,
    /// How the whole of it looks.
    pub style: Style,
    /// Whether it's only ever drawn a whole number of times its own size, so
    /// pixel pictures stay even.
    pub steps: bool,
    /// How big a player may have it.
    pub player: ForPlayer,
    /// Its elements.
    pub elements: Vec<Element>,
}

impl Screen {
    /// The list `element` is in, if it's in one.
    pub fn list_of(&self, element: &Element) -> Option<&Element> {
        let mut up = element.parent.as_deref();
        for _ in 0..self.elements.len() {
            let parent = self.elements.iter().find(|e| Some(e.name.as_str()) == up)?;
            if matches!(parent.shows, Shows::List { .. }) {
                return Some(parent);
            }
            up = parent.parent.as_deref();
        }
        None
    }

    /// The items the game's own list has for `element`, as code, and what
    /// each is, if it's in a list that has them.
    pub fn items_from(&self, element: &Element) -> Option<(&str, &str)> {
        match &self.list_of(element)?.shows {
            Shows::List { from, each, .. } => own_items(from, each),
            _ => None,
        }
    }

    /// Every element shown laid out on a screen `design` pixels, in the
    /// order they're drawn: each after the one it sits in, the screen's
    /// own in the list's order, pop-ups last. A list's parts are laid out
    /// once for each item, one after the other. A part moved, faded or
    /// scaled (by `asks.look`) carries all it holds with it, scaled about
    /// its own middle. An element sitting in itself, or in a loop of
    /// parents, is put on the screen.
    pub fn layout(&self, design: [f32; 2], asks: &Asks<'_>) -> Vec<Laid> {
        let index = |name: &str| self.elements.iter().position(|e| e.name == name);
        // Each element's parent, or none: a loop of parents is broken by
        // putting its members on the screen.
        let parents: Vec<Option<usize>> = (0..self.elements.len())
            .map(|at| {
                let up = self.elements[at].parent.as_deref().and_then(index)?;
                let mut seen = vec![at];
                let mut now = up;
                loop {
                    if seen.contains(&now) {
                        return None;
                    }
                    seen.push(now);
                    match self.elements[now].parent.as_deref().and_then(index) {
                        Some(next) => now = next,
                        None => return Some(up),
                    }
                }
            })
            .collect();
        let popup = |at: usize| matches!(self.elements[at].shows, Shows::Popup { .. });
        let mut roots: Vec<usize> = (0..self.elements.len())
            .filter(|at| parents[*at].is_none())
            .collect();
        roots.sort_by_key(|at| popup(*at));
        let mut laid = Vec::new();
        let whole = [0.0, 0.0, design[0], design[1]];
        let plain = Placing {
            scale: 1.0,
            shift: [0.0, 0.0],
            fade: 1.0,
        };
        let family = Family {
            screen: self,
            parents: &parents,
            asks,
        };
        for root in roots {
            family.lay(
                root,
                family.placed(root, whole, None),
                None,
                plain,
                &mut laid,
            );
        }
        laid
    }

    /// `base`, or `base2`, `base3`… whichever none of its elements is
    /// called; a `base` ending in a number counts on from it.
    pub fn free_name(&self, base: &str) -> String {
        let taken = |n: &str| self.elements.iter().any(|e| e.name == n);
        if !taken(base) {
            return base.to_string();
        }
        // A name ending in a number counts on from it (`Ticket1`, then
        // `Ticket2`), never adding another (`Ticket12`).
        let stem = crate::names::stem(base);
        let from = base[stem.len()..]
            .parse::<u32>()
            .map_or(2, |n| n.saturating_add(1).max(2));
        let stem = if stem.is_empty() { base } else { stem };
        crate::names::numbered_from(from, stem, taken)
    }
}

/// A screen's elements with what each sits in, being laid out.
struct Family<'a> {
    screen: &'a Screen,
    /// Each element's parent, by its place, loops broken.
    parents: &'a [Option<usize>],
    asks: &'a Asks<'a>,
}

impl Family<'_> {
    /// The parts in the element at `at`, in the list's order.
    fn children(&self, at: usize) -> Vec<usize> {
        let all = 0..self.screen.elements.len();
        all.filter(|c| self.parents[*c] == Some(at)).collect()
    }

    /// The box of the element at `at`, in a parent box `within`.
    fn placed(&self, at: usize, within: [f32; 4], item: Option<usize>) -> [f32; 4] {
        let size = self.size(at, [within[2], within[3]], item);
        self.screen.elements[at].place_sized(within, size)
    }

    /// The size of the element at `at` in a parent `within` big: its own,
    /// or what the parts in it need, each way that fits them.
    fn size(&self, at: usize, within: [f32; 2], item: Option<usize>) -> [f32; 2] {
        let element = &self.screen.elements[at];
        let mut size = element.own_size(within, (self.asks.text_size)(element, item));
        if let Some((_, tall)) = self.grown(at, size, item) {
            size[1] = size[1].max(tall);
        }
        if element.fits == [false, false] || !element.is_box() {
            return size;
        }
        // A part that's a share of it has nothing yet to be a share of.
        let room = [0, 1].map(|n| match element.fits[n] {
            true => 0.0,
            false => (size[n] - 2.0 * element.pad).max(0.0),
        });
        let mut needs = [0.0_f32; 2];
        let mut shown = 0;
        for child in self.children(at) {
            let part = &self.screen.elements[child];
            if !(self.asks.shown)(part, item) {
                continue;
            }
            shown += 1;
            let its = self.size(child, room, item);
            for n in 0..2 {
                if element.flows() == Some(n) {
                    needs[n] += its[n];
                } else {
                    // In the middle, its offset pushes it out one side only.
                    let sides = if part.pin.share()[n] == 1 { 2.0 } else { 1.0 };
                    needs[n] = needs[n].max(its[n] + part.offset[n].abs() * sides);
                }
            }
        }
        if let Some(way) = element.flows() {
            needs[way] += element.apart * (shown - 1).max(0) as f32;
        }
        for n in 0..2 {
            if element.fits[n] {
                size[n] = (needs[n] + 2.0 * element.pad).max(0.0);
            }
        }
        size
    }

    /// For the button at `at`, `size` big as made, whose words the player wants
    /// bigger: how wide they may be, clear of a text or picture at the other
    /// end of it, and how tall it has to be for them.
    fn grown(&self, at: usize, size: [f32; 2], item: Option<usize>) -> Option<(f32, f32)> {
        let element = &self.screen.elements[at];
        let align = match &element.shows {
            Shows::Button { align, .. } => align,
            Shows::TextBox { .. } => {
                let wide = size[0] - 2.0 * Align::Left.side();
                let tall = (self.asks.button_height)(element, item, wide)?;
                return Some((wide, tall));
            }
            _ => return None,
        };
        (self.asks.button_height)(element, item, size[0])?;
        let mut ends = [align.side(); 2];
        for child in self.children(at) {
            let part = &self.screen.elements[child];
            let end = match part.pin.share()[0] {
                0 => 0,
                2 => 1,
                _ => continue,
            };
            if matches!(part.shows, Shows::Text { .. } | Shows::Picture { .. })
                && (self.asks.shown)(part, item)
            {
                let wide = part.offset[0] + self.size(child, size, item)[0];
                ends[end] = ends[end].max(wide + align.side());
            }
        }
        let taken = match align {
            Align::Left => align.side() + ends[1],
            Align::Right => ends[0] + align.side(),
            Align::Middle => 2.0 * ends[0].max(ends[1]),
        };
        // One laid over the words, as a frame is, leaves them all of it.
        let all = size[0] - 2.0 * align.side();
        let clear = size[0] - taken;
        let wide = if clear < size[0] / 3.0 { all } else { clear };
        let tall = (self.asks.button_height)(element, item, wide)?;
        Some((wide, tall))
    }

    /// The boxes of the parts in the element at `at`, whose own box inside
    /// its room is `inside`: each where it's pinned, or one after the
    /// other, those that take a share splitting the room left between them.
    fn boxes(&self, at: usize, inside: [f32; 4], item: Option<usize>) -> Vec<(usize, [f32; 4])> {
        let element = &self.screen.elements[at];
        let children = self.children(at);
        let Some(way) = element.flows() else {
            let placed = |c: usize| (c, self.placed(c, inside, item));
            return children.into_iter().map(placed).collect();
        };
        let room = [inside[2], inside[3]];
        let mut parts: Vec<(usize, [f32; 2])> = children
            .into_iter()
            .filter(|c| (self.asks.shown)(&self.screen.elements[*c], item))
            .map(|c| (c, self.size(c, room, item)))
            .collect();
        let share = |c: usize| self.screen.elements[c].size_share[way].max(0.0);
        let shares: f32 = parts.iter().map(|(c, _)| share(*c)).sum();
        let gaps = element.apart * parts.len().saturating_sub(1) as f32;
        let taken: f32 = parts
            .iter()
            .filter(|(c, _)| share(*c) == 0.0)
            .map(|(_, size)| size[way])
            .sum();
        let left = (room[way] - gaps - taken).max(0.0);
        let mut next = inside[way];
        for (c, size) in &mut parts {
            if share(*c) > 0.0 {
                size[way] = left * share(*c) / shares;
            }
        }
        let mut found = Vec::with_capacity(parts.len());
        for (c, size) in parts {
            let mut rect = self.screen.elements[c].place_sized(inside, size);
            rect[way] = next;
            next += size[way] + element.apart;
            found.push((c, rect));
        }
        found
    }

    /// Lays out the element at `at`, whose box is `rect`, and all in it.
    fn lay(
        &self,
        at: usize,
        mut rect: [f32; 4],
        item: Option<usize>,
        placing: Placing,
        laid: &mut Vec<Laid>,
    ) {
        let (element, asks) = (&self.screen.elements[at], self.asks);
        if !(asks.shown)(element, item) {
            return;
        }
        let look = (asks.look)(element);
        rect[0] += look.offset[0];
        rect[1] += look.offset[1];
        // Scaled about its middle: everything in it goes with it.
        let k = if look.scale.is_finite() {
            look.scale.max(0.0)
        } else {
            1.0
        };
        let middle = [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0];
        let fade = if look.fade.is_finite() {
            look.fade.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let placing = Placing {
            scale: placing.scale * k,
            shift: [
                placing.shift[0] + middle[0] * (1.0 - k) * placing.scale,
                placing.shift[1] + middle[1] * (1.0 - k) * placing.scale,
            ],
            fade: placing.fade * fade,
        };
        laid.push(Laid {
            element: at,
            rect: placing.rect(rect),
            item,
            scale: placing.scale,
            fade: placing.fade,
            words: self.grown(at, [rect[2], rect[3]], item).map(|(w, _)| w),
        });
        let inside = element.inside(rect);
        let Shows::List {
            gap, across, grid, ..
        } = element.shows
        else {
            for (child, rect) in self.boxes(at, inside, item) {
                self.lay(child, rect, item, placing, laid);
            }
            return;
        };
        // One cell each item, as big as the first part laid in the list,
        // one after the other, or as many side by side as there's room for.
        let children = self.children(at);
        let Some(&first) = children.first() else {
            return;
        };
        let cell = self.placed(first, inside, Some(0));
        let step = [0, 1].map(|way| cell[way] - inside[way] + cell[way + 2] + gap);
        let abreast = match (grid, across) {
            (true, _) if step[0] > 0.0 => ((inside[2] + gap + 0.01) / step[0]).max(1.0) as usize,
            (false, true) => MOST_ITEMS,
            _ => 1,
        };
        let many = (asks.items)(element).min(MOST_ITEMS);
        // A row is as tall as its tallest button, whose words the player may
        // want bigger.
        let part = &self.screen.elements[first];
        let (made, grows) = match part.shows {
            Shows::Button { .. } => (part.own_size([inside[2], inside[3]], [0.0; 2])[1], true),
            _ => (cell[3], false),
        };
        let more = |row: usize| {
            let its = (row * abreast..many).take(abreast).filter(|_| grows);
            let tall = its.map(|n| self.placed(first, inside, Some(n))[3] - made);
            tall.fold(0.0, f32::max)
        };
        let more: Vec<f32> = (0..many.div_ceil(abreast)).map(more).collect();
        // Pinned to the bottom, a list grows upwards.
        let up = more.iter().sum::<f32>() * element.pin.share()[1] as f32 / 2.0;
        let mut top = inside[1] - up;
        for n in 0..many {
            let mut room = inside;
            room[0] += (n % abreast) as f32 * step[0];
            room[1] = top;
            for &child in &children {
                let rect = self.placed(child, room, Some(n));
                self.lay(child, rect, Some(n), placing, laid);
            }
            if (n + 1) % abreast == 0 {
                top += step[1] - cell[3] + made + more[n / abreast];
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    design: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    stays: bool,
    #[serde(default, skip_serializing_if = "Keys::is_usual")]
    keys: Keys,
    #[serde(default, skip_serializing_if = "Style::is_plain")]
    look: Style,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    whole_steps: bool,
    #[serde(default, skip_serializing_if = "ForPlayer::is_usual")]
    player: ForPlayer,
    #[serde(default, rename = "element")]
    elements: Vec<Element>,
}

/// A screen's file text.
pub fn write(screen: &Screen) -> String {
    toml::to_string(&File {
        format: FORMAT,
        design: screen.design,
        stays: screen.stays,
        keys: screen.keys,
        look: screen.style,
        whole_steps: screen.steps,
        player: screen.player,
        elements: screen.elements.clone(),
    })
    .unwrap_or_default()
}

/// A screen file's text read, or why it can't be: damaged, newer, too big,
/// an element with a name game code can't use or one used twice, words too
/// long, or numbers that aren't real or are out of range.
pub fn read(text: &str) -> Result<Screen, ScreenError> {
    let fail = |why: String| Err(ScreenError(why));
    if text.len() > MAX_BYTES {
        return fail("it's bigger than 1 MB".to_string());
    }
    let file: File =
        toml::from_str(text).map_err(|e| ScreenError(format!("it's damaged: {}", e.message())))?;
    if file.format > FORMAT {
        return fail("it was made by a newer Cascade Engine".to_string());
    }
    if let Some(design) = file.design
        && design.iter().any(|v| !(DESIGN.0..=DESIGN.1).contains(v))
    {
        return fail(format!(
            "its design size isn't from {} to {} pixels each way",
            DESIGN.0, DESIGN.1
        ));
    }
    let look = &file.look;
    if !colour_ok(&look.colour)
        || !(0.0..=FURTHEST_REACH).contains(&look.reach)
        || !(0.0..=1.0).contains(&look.strength)
    {
        return fail("its look's colour, reach or strength is out of range".to_string());
    }
    if !file.player.usable() {
        return fail("the sizes a player may have are out of range".to_string());
    }
    if file.elements.len() > MOST_ELEMENTS {
        return fail(format!("it has more than {MOST_ELEMENTS} elements"));
    }
    let mut seen: Vec<&str> = Vec::new();
    for element in &file.elements {
        let name = element.name.as_str();
        if !crate::bridge::usable_action(name) {
            return fail(format!(
                "an element is called \"{name}\", which game code can't use as a name"
            ));
        }
        if seen.contains(&name) {
            return fail(format!("two elements are called {name}"));
        }
        seen.push(name);
        let numbers = element.offset.iter().chain(element.size.iter());
        if numbers
            .clone()
            .any(|v| !v.is_finite() || v.abs() > FURTHEST)
            || element
                .offset_share
                .iter()
                .chain(&element.size_share)
                .any(|v| !v.is_finite() || v.abs() > FURTHEST_SHARE)
        {
            return fail(format!("{name}'s place or size is out of range"));
        }
        if !pixels_ok(element.pad) || !element.apart.is_finite() || element.apart.abs() > FURTHEST {
            return fail(format!(
                "{name}'s room inside or between parts is out of range"
            ));
        }
        if element
            .parent
            .as_ref()
            .is_some_and(|p| p.chars().count() > LONGEST_WORDS)
        {
            return fail(format!("{name}'s parent's name is too long"));
        }
        let long = match &element.shows {
            Shows::Text {
                words,
                text_size,
                colour,
                font,
                typing,
                typing_sound,
                curve,
                ..
            } => {
                if !(TEXT_SIZE.0..=TEXT_SIZE.1).contains(text_size) || !colour_ok(colour) {
                    return fail(format!("{name}'s size or colour is out of range"));
                }
                if !(-MOST_CURVE..=MOST_CURVE).contains(curve) {
                    return fail(format!(
                        "{name}'s curve isn't from -{MOST_CURVE} to {MOST_CURVE}"
                    ));
                }
                if !(0.0..=FASTEST_TYPING).contains(typing) {
                    return fail(format!(
                        "{name}'s typing speed isn't from 0 to {FASTEST_TYPING} letters a second"
                    ));
                }
                words
                    .chars()
                    .count()
                    .max(font.chars().count())
                    .max(typing_sound.chars().count())
            }
            Shows::Picture { picture, piece } => {
                picture.chars().count() + piece.as_ref().map_or(0, |p| p.chars().count())
            }
            Shows::Shape {
                points,
                fill,
                edge,
                edge_width,
                ..
            } => {
                if points.len() > MOST_POINTS || !points.iter().all(Point::usable) {
                    return fail(format!(
                        "{name} has more than {MOST_POINTS} points, or one out of range"
                    ));
                }
                if !colour_ok(fill) || !colour_ok(edge) || !pixels_ok(*edge_width) {
                    return fail(format!("{name}'s colours or line are out of range"));
                }
                0
            }
            Shows::Bar {
                value,
                most,
                fill,
                back,
                low,
                low_at,
            } => {
                let low_ok = low.is_none_or(|c| colour_ok(&c)) && (0.0..=1.0).contains(low_at);
                if !colour_ok(fill) || !colour_ok(back) || !low_ok {
                    return fail(format!("{name}'s colours are out of range"));
                }
                value.chars().count().max(most.chars().count())
            }
            Shows::Panel {
                fill,
                edge,
                edge_width,
                corners,
            }
            | Shows::Popup {
                fill,
                edge,
                edge_width,
                corners,
            } => {
                if !colour_ok(fill)
                    || !colour_ok(edge)
                    || !pixels_ok(*edge_width)
                    || !pixels_ok(*corners)
                {
                    return fail(format!("{name}'s colours or edges are out of range"));
                }
                0
            }
            Shows::Button {
                words,
                text_size,
                colour,
                font,
                fill,
                pointed,
                corners,
                heard,
                ..
            } => {
                if !(TEXT_SIZE.0..=TEXT_SIZE.1).contains(text_size)
                    || !colour_ok(colour)
                    || !colour_ok(fill)
                    || !colour_ok(pointed)
                    || !pixels_ok(*corners)
                {
                    return fail(format!(
                        "{name}'s size, colours or corners are out of range"
                    ));
                }
                if !heard.is_empty() && !crate::bridge::usable_action(heard) {
                    return fail(format!(
                        "{name} is heard as \"{heard}\", which game code can't use as a name"
                    ));
                }
                words.chars().count().max(font.chars().count())
            }
            Shows::TextBox {
                hint,
                longest,
                text_size,
                colour,
                font,
                fill,
                edge,
                typed_edge,
                edge_width,
                corners,
                heard,
            } => {
                let colours = [colour, fill, edge, typed_edge];
                if !(TEXT_SIZE.0..=TEXT_SIZE.1).contains(text_size)
                    || !colours.into_iter().all(colour_ok)
                    || !pixels_ok(*edge_width)
                    || !pixels_ok(*corners)
                {
                    return fail(format!("{name}'s size, colours or edges are out of range"));
                }
                if !(1..=LONGEST_TYPED).contains(longest) {
                    return fail(format!(
                        "{name} doesn't take from 1 to {LONGEST_TYPED} letters"
                    ));
                }
                if !heard.is_empty() && !crate::bridge::usable_action(heard) {
                    return fail(format!(
                        "{name} is heard as \"{heard}\", which game code can't use as a name"
                    ));
                }
                hint.chars().count().max(font.chars().count())
            }
            Shows::List {
                gap, from, each, ..
            } => {
                if !gap.is_finite() || gap.abs() > FURTHEST {
                    return fail(format!("{name}'s gap is out of range"));
                }
                from.chars().count().max(each.chars().count())
            }
        };
        if !element.reacts.usable() {
            return fail(format!("how {name} reacts is out of range"));
        }
        if !element.sends.is_empty() && !crate::bridge::usable_action(&element.sends) {
            return fail(format!(
                "{name} sends \"{}\", which game code can't use as a name",
                element.sends
            ));
        }
        let ties = [&element.shown_while, &element.colour_from];
        let long = ties
            .map(|t| t.chars().count())
            .into_iter()
            .fold(long, usize::max);
        if long > LONGEST_WORDS {
            return fail(format!("{name}'s words are too long"));
        }
    }
    Ok(Screen {
        design: file.design,
        stays: file.stays,
        keys: file.keys,
        style: file.look,
        steps: file.whole_steps,
        player: file.player,
        elements: file.elements,
    })
}

fn pixels_ok(v: f32) -> bool {
    v.is_finite() && (0.0..=FURTHEST).contains(&v)
}

/// A list's own items, `from`, and what each is, if it says both.
fn own_items<'a>(from: &'a str, each: &'a str) -> Option<(&'a str, &'a str)> {
    let (from, each) = (from.trim(), each.trim());
    (!from.is_empty() && !each.is_empty()).then_some((from, each))
}

/// `words` as shown for a list's `item`: `{item}` is its words.
pub fn with_item(words: &str, item: Option<&str>) -> String {
    match item {
        Some(item) => words.replace("{item}", item),
        None => words.to_string(),
    }
}

/// The size a screen `design` pixels (none for the game's picture's,
/// `resolution`) is drawn at to fit a box `room` across and down, and
/// the gap left of and above it to centre it: (scale, [left, top]).
pub fn fit(design: Option<[u32; 2]>, resolution: [u32; 2], room: [f32; 2]) -> (f32, [f32; 2]) {
    let [w, h] = design.unwrap_or(resolution).map(|v| v.max(1) as f32);
    let scale = (room[0] / w).min(room[1] / h).max(0.0);
    (
        scale,
        [(room[0] - w * scale) / 2.0, (room[1] - h * scale) / 2.0],
    )
}

fn colour_ok(colour: &[f32; 4]) -> bool {
    colour
        .iter()
        .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
}

/// Takes the game code out of `screen`, for a finished game, whose code is
/// compiled ([`code`]): which of its elements have some is still known.
pub fn leave_code_out(screen: &mut Screen) {
    let in_own_list = |e: &Element| screen.items_from(e).is_some();
    let own: Vec<bool> = screen.elements.iter().map(in_own_list).collect();
    for (element, own) in screen.elements.iter_mut().zip(own) {
        for tie in [&mut element.shown_while, &mut element.colour_from] {
            if !tie.trim().is_empty() {
                *tie = "1".to_string();
            }
        }
        match &mut element.shows {
            Shows::Text { words, .. } | Shows::Button { words, .. }
                if own || !words.contains("{item}") =>
            {
                *words = without_code(words);
            }
            Shows::TextBox { hint, .. } => *hint = without_code(hint),
            Shows::List { from, each, .. } => {
                for code in [from, each] {
                    if !code.trim().is_empty() {
                        *code = "1".to_string();
                    }
                }
            }
            Shows::Bar { value, most, .. } => {
                for number in [value, most] {
                    if !number.trim().is_empty() {
                        *number = "1".to_string();
                    }
                }
            }
            _ => {}
        }
    }
}

/// `words` with nothing between their braces.
fn without_code(words: &str) -> String {
    let mut out = String::new();
    let mut deep = 0;
    for c in words.chars() {
        match c {
            '{' => {
                deep += 1;
                if deep == 1 {
                    out.push(c);
                }
            }
            '}' => {
                if deep == 1 {
                    out.push(c);
                }
                deep = (deep - 1).max(0);
            }
            _ if deep > 0 => {}
            _ => out.push(c),
        }
    }
    out
}

/// Cas code reading every screen's values each tick, for the hidden file
/// a project's code is loaded through: a single module whose `update`
/// sets each text with words reading the game (`{…}`), each bar with a
/// value and each list with items of the game's own, through game code's
/// `Screens`. A part in such a list has its words, whether it's shown and its
/// colour worked out for each `item`, `number` being its place from 0.
/// `screens` are each screen's name (as `ScreenFile` names it) and the screen.
/// Each line written is noted
/// with the screen and element it's for, so a mistake Cas finds there can
/// be said as the element's: the lines, counted from 1 within the text.
pub fn code(screens: &[(String, Screen)]) -> (String, Vec<(usize, String, String)>) {
    let mut text = String::from(
        "import Screens, ScreenPart from \"game\";\n\nsingle module ScreenValues {\n    update {\n",
    );
    let mut lines = Vec::new();
    let mut line = 5;
    for (screen, shown) in screens {
        for element in &shown.elements {
            let part = format!("ScreenPart.{screen}.{}", element.name);
            let own = shown.items_from(element);
            let tied = |tie: &String, call: &str, each: (&str, &str, &str)| {
                let tie = one_line(tie.trim());
                (!tie.is_empty()).then(|| match own {
                    Some(own) => for_each(own, &part, &tie, each),
                    None => format!("Screens.{call}({part}, {tie});"),
                })
            };
            let seen = ("bool", "false", "setItemsShown");
            let seen = tied(&element.shown_while, "showPart", seen);
            let colour = ("Colour", "nothing", "setItemColours");
            let colour = tied(&element.colour_from, "setColour", colour);
            let set = match &element.shows {
                // A list's `{item}` is filled in as it's drawn, not by game
                // code.
                Shows::List { from, each, .. } => own_items(from, each)
                    .map(|own| for_each(own, &part, "\"\"", ("string", "\"\"", "setItems"))),
                Shows::Text { words, .. } | Shows::Button { words, .. }
                    if words.contains('{') && own.is_some() =>
                {
                    let words = format!("\"{}\"", cas_text(words));
                    let set = ("string", "\"\"", "setItemWords");
                    own.map(|own| for_each(own, &part, &words, set))
                }
                Shows::Text { words, .. } | Shows::Button { words, .. }
                    if words.contains('{') && !words.contains("{item}") =>
                {
                    Some(format!("Screens.setText({part}, \"{}\");", cas_text(words)))
                }
                Shows::TextBox { hint, .. } if hint.contains('{') => {
                    Some(format!("Screens.setHint({part}, \"{}\");", cas_text(hint)))
                }
                Shows::Bar { value, most, .. } if !value.trim().is_empty() => {
                    let most = if most.trim().is_empty() {
                        "1"
                    } else {
                        most.trim()
                    };
                    Some(format!(
                        "Screens.setBar({part}, {}, {});",
                        one_line(value.trim()),
                        one_line(most)
                    ))
                }
                _ => None,
            };
            for set in [set, seen, colour].into_iter().flatten() {
                text.push_str("        ");
                text.push_str(&set);
                text.push('\n');
                lines.push((line, screen.clone(), element.name.clone()));
                line += 1;
            }
        }
    }
    text.push_str("    }\n}\n");
    (text, lines)
}

/// Cas code giving `part` `value`, worked out for each item of a list's own
/// (`own`: the items, and what each is), all on one line, `item` and `number`
/// being theirs. `set` is the value's type, what it is for an item that's
/// `nothing` where `value` needs one, and the `Screens` call.
fn for_each(own: (&str, &str), part: &str, value: &str, set: (&str, &str, &str)) -> String {
    let (from, each) = (one_line(own.0), one_line(own.1));
    let (ty, none, call) = set;
    let add = match names_item(value) {
        true => {
            format!("is item == nothing? then {{ all.add({none}); }} or {{ all.add({value}); }}")
        }
        false => format!("all.add({value});"),
    };
    format!(
        "loop 1 {{ int number: -1; Array({ty}) all: []; loop ({each} item in {from}) {{ number +: 1; {add} }} Screens.{call}({part}, all); }}"
    )
}

/// Whether `code` reads `item`.
fn names_item(code: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    code.split(|c| !word(c) && c != '.')
        .any(|w| w.split('.').next() == Some("item"))
}

/// Words as they go between Cas's quotes, on one line.
fn cas_text(words: &str) -> String {
    // Its line breaks kept as Cas's `\n`, so the game shows them as the
    // screen page does, the code still one line.
    let mut out = String::with_capacity(words.len());
    // How deep in `{…}` it is: game code there is kept as written, its
    // quotes its own.
    let mut deep = 0usize;
    let mut quoted = false;
    for c in words.chars().filter(|c| *c != '\r') {
        if deep > 0 {
            match c {
                '"' => quoted = !quoted,
                '{' if !quoted => deep += 1,
                '}' if !quoted => deep -= 1,
                _ => {}
            }
            out.push(if c == '\n' { ' ' } else { c });
            continue;
        }
        match c {
            '\\' | '"' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '{' => {
                deep = 1;
                quoted = false;
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// `words` on one line.
fn one_line(words: &str) -> String {
    words.replace(['\n', '\r'], " ")
}

#[cfg(test)]
#[path = "screens_tests.rs"]
mod tests;
