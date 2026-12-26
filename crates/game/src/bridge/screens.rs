//! Screens in game code: the states `ScreenFile` (the project's screens)
//! and `ScreenPart` (each screen's elements, `ScreenPart.Hud.Gold`), and
//! the single module `Screens`, showing and hiding screens and their
//! parts, setting a text's words or a bar's value and giving a list its
//! items. What's shown and set is kept for the
//! editor to draw over the game ([`ScreenState`]).

use super::context::{context, real, wide};
use crate::screens::{Element, Screen};
use cas::mlua::{self, Lua};
use std::collections::{BTreeMap, BTreeSet};

/// Options standing in when the game has no screens, or none with
/// elements, so `ScreenFile` and `ScreenPart` are always there to import.
const NO_SCREENS: &str = "NoScreenFilesYet";
const NO_PARTS: &str = "NoScreenPartsYet";

/// Screens shown, by name, each once, in the order they were shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShownScreens(Vec<String>);

impl ShownScreens {
    /// Shows `name`, after the others; one shown already keeps its place.
    pub fn insert(&mut self, name: String) {
        if !self.contains(&name) {
            self.0.push(name);
        }
    }

    /// Hides `name`.
    pub fn remove(&mut self, name: &str) {
        self.0.retain(|n| n != name);
    }

    /// Whether `name` is shown.
    pub fn contains(&self, name: &str) -> bool {
        self.0.iter().any(|n| n == name)
    }

    /// Shows each of `names`, in order.
    pub fn extend(&mut self, names: impl IntoIterator<Item = String>) {
        for name in names {
            self.insert(name);
        }
    }

    /// The screens shown, in the order they were shown.
    pub fn iter(&self) -> impl Iterator<Item = &String> {
        self.0.iter()
    }

    /// Where `name` is among them, if it's shown.
    pub fn place(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|n| n == name)
    }
}

/// What game code has done to the screens: which are shown, and the
/// words and bars it set, by each element's path (`Hud.Gold`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScreenState {
    /// The screens shown, by name, in the order they were shown: the
    /// level's own in its Level card's order, then each game code shows.
    /// Drawn in that order, the last on top.
    pub shown: ShownScreens,
    /// Texts' words set by code.
    pub texts: BTreeMap<String, String>,
    /// Bars' values and most set by code.
    pub bars: BTreeMap<String, (f64, f64)>,
    /// Parts shown (true) or hidden (false) by code, overriding how they
    /// start.
    pub parts: BTreeMap<String, bool>,
    /// Colours set by code, in place of the parts' own: a fill, or a
    /// text's words.
    pub colours: BTreeMap<String, [f32; 4]>,
    /// Lists' items set by code.
    pub items: BTreeMap<String, Vec<String>>,
    /// The words of a part in a list, one for each of the list's items, set
    /// by code or the game's own: in place of the part's own.
    pub item_words: BTreeMap<String, Vec<String>>,
    /// Whether a part in a list is shown, for each of the list's items, in
    /// place of `parts`.
    pub item_shown: BTreeMap<String, Vec<bool>>,
    /// The colour of a part in a list for each of the list's items, none for
    /// its own, in place of `colours`.
    pub item_colours: BTreeMap<String, Vec<Option<[f32; 4]>>>,
    /// Parts moved, faded and scaled by code (through a `ScreenLook`).
    pub looks: BTreeMap<String, crate::screens::PartLook>,
    /// Texts typing out, or typed out, by path.
    pub typing: BTreeMap<String, Typing>,
    /// Pictures shown in place of a part's own, by path: a picture's ID
    /// (the dialogue box's portrait).
    pub pictures: BTreeMap<String, String>,
    /// Picture parts showing saved games' pictures, by path: the saves'
    /// names, one for each item in a list, the first elsewhere.
    pub save_pictures: BTreeMap<String, Vec<String>>,
    /// What text boxes say while they're empty, set by code.
    pub hints: BTreeMap<String, String>,
    /// The text box the player is typing in.
    pub typing_in: Option<super::typing::TypingIn>,
    /// The keyboard on the screen, while a player types on it: drawn over the
    /// screens shown.
    pub keyboard: Option<std::sync::Arc<Screen>>,
    /// The button the player's keys or gamepad are on, in a menu.
    pub on_button: Option<super::menus::OnButton>,
}

impl ScreenState {
    /// Forgets what game code set on the screen `name` and its parts, so
    /// it shows as it starts: its parts hidden or shown as made, its words
    /// and bars as made.
    pub fn start_afresh(&mut self, name: &str) {
        let inside = format!("{name}.");
        let its = |path: &String| path == name || path.starts_with(&inside);
        self.texts.retain(|path, _| !its(path));
        self.hints.retain(|path, _| !its(path));
        self.bars.retain(|path, _| !its(path));
        self.parts.retain(|path, _| !its(path));
        self.items.retain(|path, _| !its(path));
        self.item_words.retain(|path, _| !its(path));
        self.item_shown.retain(|path, _| !its(path));
        self.item_colours.retain(|path, _| !its(path));
        self.colours.retain(|path, _| !its(path));
        self.looks.retain(|path, _| !its(path));
        self.typing.retain(|path, _| !its(path));
        self.pictures.retain(|path, _| !its(path));
        self.save_pictures.retain(|path, _| !its(path));
    }
}

impl ScreenState {
    /// Whether code shows (true) or hides the part at `path`, for its list's
    /// `item` if it's in one; none where it says neither.
    pub fn shows(&self, path: &str, item: Option<usize>) -> Option<bool> {
        let each = item.and_then(|n| self.item_shown.get(path)?.get(n).copied());
        each.or_else(|| self.parts.get(path).copied())
    }

    /// The colour code gives the part at `path`, for its list's `item` if
    /// it's in one.
    pub fn colour(&self, path: &str, item: Option<usize>) -> Option<[f32; 4]> {
        let each = item.and_then(|n| self.item_colours.get(path)?.get(n).copied().flatten());
        each.or_else(|| self.colours.get(path).copied())
    }
}

/// A text typing out: the words it's typing, for how long so far, and how
/// many of their letters are out of how many.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Typing {
    /// The words it's typing: new words start it again.
    pub words: String,
    /// How long it's been typing, in seconds.
    pub seconds: f64,
    /// How many letters are out (a picture counts as one).
    pub shown: usize,
    /// How many letters there are.
    pub total: usize,
    /// Whether it's finished, and game code told.
    pub done: bool,
}

/// Its states and module in game code's library: `screens` are each
/// screen's name and its elements' names.
pub(super) fn library(
    screens: &[(String, Vec<String>)],
    heard: &[String],
    kept: &[String],
) -> String {
    let usable = |n: &String| super::usable_action(n);
    let files: Vec<String> = screens
        .iter()
        .map(|(n, _)| n.clone())
        .filter(usable)
        .collect();
    let groups: Vec<String> = screens
        .iter()
        .filter(|(n, _)| usable(n))
        .filter_map(|(name, parts)| {
            let parts: Vec<&String> = parts.iter().filter(|p| usable(p)).collect();
            (!parts.is_empty()).then(|| {
                let inner: Vec<&str> = parts.iter().map(|p| p.as_str()).collect();
                format!("{name} [{}]", inner.join(", "))
            })
        })
        .collect();
    let files = if files.is_empty() {
        NO_SCREENS.to_string()
    } else {
        files.join(", ")
    };
    let parts = if groups.is_empty() {
        NO_PARTS.to_string()
    } else {
        groups.join(", ")
    };
    // Each button's event once, those Cas can't use left out; then each text
    // box's, but for those that are a button's too.
    let heard: BTreeSet<&String> = heard.iter().filter(|n| usable(n)).collect();
    let kept = kept.iter().filter(|n| usable(n) && !heard.contains(n));
    let kept: BTreeSet<&String> = kept.collect();
    let kept = kept.iter().map(|n| {
        format!(
            "-- Sent as the words of the text box {n} is heard from are kept, with them.
export event {n}(string words);\n"
        )
    });
    let events: String = heard
        .iter()
        .map(|n| {
            format!(
                "-- Sent as the button {n} is heard from is pressed: its list's item (0 for one
-- not in a list) and its words.
export event {n}(int item, string words);\n"
            )
        })
        .chain(kept)
        .collect();
    format!(
        "-- The game's screens, as named in the Library.
export state ScreenFile = [{files}];
-- The parts of the game's screens, by screen.
export state ScreenPart = [{parts}];

-- Showing screens over the game, and setting what they say.
export single module Screens {{
    -- Shows a screen over the game.
    method show(ScreenFile screen) {{ }}
    -- Hides a screen.
    method hide(ScreenFile screen) {{ }}
    -- Whether a screen is shown.
    method bool isShown(ScreenFile screen) {{ return false; }}
    -- Sets a text's words, or a text box's.
    method setText(ScreenPart part, string words) {{ }}
    -- Sets how full a bar is: a value, out of the most.
    method setBar(ScreenPart part, float value, float most) {{ }}
    -- The words in a text box, as the player has them.
    method string wordsIn(ScreenPart part) {{ return \"\"; }}
    -- Sets what a text box says while it's empty.
    method setHint(ScreenPart part, string words) {{ }}
    -- Shows one part of a screen, and all it holds; or hides it, given false.
    method showPart(ScreenPart part, bool shown: true) {{ }}
    -- Hides one part of a screen, and all it holds.
    method hidePart(ScreenPart part) {{ }}
    -- Gives a part another colour: a panel's, button's or bar's fill, or a text's words.
    method setColour(ScreenPart part, Colour colour) {{ }}
    -- Gives a list its items, as words.
    method setItems(ScreenPart list, Array(string) items) {{ }}
    -- Gives a text or button in a list its own words for each of the list's items.
    method setItemWords(ScreenPart part, Array(string) words) {{ }}
    -- Shows or hides a part in a list, for each of the list's items.
    method setItemsShown(ScreenPart part, Array(bool) shown) {{ }}
    -- Gives a part in a list a colour for each of the list's items; nothing is its own.
    method setItemColours(ScreenPart part, Array(Colour) colours) {{ }}
    -- Shows a saved game's picture in a picture part, by the save's name.
    method setSavePicture(ScreenPart part, string name) {{ }}
    -- Shows saved games' pictures in a list's picture part, one for each of its items.
    method setSavePictures(ScreenPart part, Array(string) names) {{ }}
    -- A part's look, to move, fade or scale it.
    method ScreenLook look(ScreenPart part) {{ return nothing; }}
    -- Shows the rest of a text's words at once.
    method finishTyping(ScreenPart part) {{ }}
    -- The button the player is on, by keys, gamepad or mouse; nothing when they're on none.
    method ScreenPart pointedAt() {{ return nothing; }}
    -- Which of its list's items that button is for, from 0.
    method int pointedItem() {{ return 0; }}
    -- Sends the keys and gamepad to a button; in a list, to the one for an item.
    method pointAt(ScreenPart button, int item: 0) {{ }}
    -- Whether a text is still typing its words out.
    method bool isTyping(ScreenPart part) {{ return false; }}
}}

-- A text with a typing speed has typed all its words out (or game code
-- finished it with `Screens.finishTyping`).
export event TypingFinished(ScreenPart part);

-- A part's look while the game runs: set, or slid with `tween`, it moves,
-- fades and scales the part and all it holds.
export module ScreenLook {{
    -- How far it's moved, in pixels, across and down.
    Vector2 offset: [0, 0];
    -- How solid it is: 1 is solid, 0 can't be seen.
    float fade: 1;
    -- How big it is, about its middle: 1 as made.
    float scale: 1;
}}

{events}"
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local named = E.named
local SCREENS = "screens, like `ScreenFile.Hud`"
local PARTS = "a screen's elements, like `ScreenPart.Hud.Gold`"

-- Each part's `ScreenLook`, by its path, always the same one; and each one's path.
local looks = {}
local paths = setmetatable({}, { __mode = "k" })
local function look_field(n: number)
	return function(l)
		return (select(n, engine.part_look(paths[l])))
	end
end
local function set_look(l, offset, fade, scale)
	local x, y, f, s = engine.part_look(paths[l])
	if offset ~= nil then
		x, y = offset.x, offset.y
	end
	engine.set_part_look(paths[l], x, y, fade or f, scale or s)
end

-- A list's items, each as words.
local function words_of(items)
	local words = {}
	if items ~= nil then
		for _, item in V.each(items) do
			words[#words + 1] = tostring(item)
		end
	end
	return words
end

return {
	hosted = {
		Screens = {
			show = function(_, screen)
				engine.show_screen(named(screen, "Screens.show( … )", SCREENS), true)
			end,
			hide = function(_, screen)
				engine.show_screen(named(screen, "Screens.hide( … )", SCREENS), false)
			end,
			isShown = function(_, screen)
				return engine.screen_shown(named(screen, "Screens.isShown( … )", SCREENS))
			end,
			setText = function(_, part, words)
				engine.set_text(named(part, "Screens.setText( … )", PARTS), words or "")
			end,
			setBar = function(_, part, value, most)
				engine.set_bar(named(part, "Screens.setBar( … )", PARTS), value, most)
			end,
			showPart = function(_, part, shown)
				engine.show_part(named(part, "Screens.showPart( … )", PARTS), shown ~= false)
			end,
			setColour = function(_, part, colour)
				local path = named(part, "Screens.setColour( … )", PARTS)
				if colour == nil then
					V.stop("Screens.setColour( … ) was given nothing for the colour: give it one, like `[1, 0.85, 0.3]`.")
				end
				engine.set_part_colour(path, colour.r, colour.g, colour.b, colour.a)
			end,
			hidePart = function(_, part)
				engine.show_part(named(part, "Screens.hidePart( … )", PARTS), false)
			end,
			finishTyping = function(_, part)
				engine.finish_typing(named(part, "Screens.finishTyping( … )", PARTS))
			end,
			setHint = function(_, part, words)
				engine.set_hint(named(part, "Screens.setHint( … )", PARTS), words or "")
			end,
			wordsIn = function(_, part)
				local path = named(part, "Screens.wordsIn( … )", PARTS)
				local words = engine.words_in(path)
				if words == nil then
					V.stop(`Screens.wordsIn( … ) was given {path}, which isn't a text box: it gives the words a player types in one.`)
				end
				return words
			end,
			pointedAt = function(_)
				local part = engine.button_lit()
				return if part ~= nil then E.option("ScreenPart", part) else nil
			end,
			pointedItem = function(_)
				local _, item = engine.button_lit()
				return item
			end,
			pointAt = function(_, button, item)
				local path = named(button, "Screens.pointAt( … )", PARTS)
				if not engine.light_button(path, item or 0) then
					V.stop(`Screens.pointAt( … ) was given {path}, which isn't something to press: give it a button, or a part with a name under When clicked.`)
				end
			end,
			isTyping = function(_, part)
				return engine.is_typing(named(part, "Screens.isTyping( … )", PARTS))
			end,
			setSavePicture = function(_, part, name)
				engine.set_save_pictures(named(part, "Screens.setSavePicture( … )", PARTS), { name or "" })
			end,
			setSavePictures = function(_, part, names)
				engine.set_save_pictures(named(part, "Screens.setSavePictures( … )", PARTS), words_of(names))
			end,
			look = function(_, part)
				local path = named(part, "Screens.look( … )", PARTS)
				local found = looks[path]
				if found == nil then
					found = V.stand_in("ScreenLook", function()
						return false
					end)
					paths[found] = path
					looks[path] = found
				end
				return found
			end,
			setItemWords = function(_, part, words)
				engine.set_item_words(named(part, "Screens.setItemWords( … )", PARTS), words_of(words))
			end,
			setItemsShown = function(_, part, shown)
				local all = {}
				for _, one in V.each(shown or V.list({}, "bool")) do
					all[#all + 1] = one == true
				end
				engine.set_items_shown(named(part, "Screens.setItemsShown( … )", PARTS), all)
			end,
			setItemColours = function(_, part, colours)
				local all = {}
				for _, c in V.each(colours or V.list({}, "Colour")) do
					all[#all + 1] = if c == nil then {} else { c.r, c.g, c.b, c.a }
				end
				engine.set_item_colours(named(part, "Screens.setItemColours( … )", PARTS), all)
			end,
			setItems = function(_, list, items)
				engine.set_items(named(list, "Screens.setItems( … )", PARTS), words_of(items))
			end,
		},
		ScreenLook = {
			fields = {
				offset = {
					get = function(l)
						local x, y = engine.part_look(paths[l])
						return E.v2(x, y)
					end,
					set = function(l, value)
						set_look(l, value, nil, nil)
					end,
				},
				fade = {
					get = look_field(3),
					set = function(l, value)
						set_look(l, nil, value, nil)
					end,
				},
				scale = {
					get = look_field(4),
					set = function(l, value)
						set_look(l, nil, nil, value)
					end,
				},
			},
		},
	},
}
"#;

/// The most words a text may be set to, in characters.
const LONGEST: usize = 2_000;
/// The most items a list keeps (it shows fewer: see
/// [`crate::screens::MOST_ITEMS`]).
const MOST_ITEMS: usize = 1_000;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(
        lua,
        engine,
        "show_screen",
        |lua, (name, on): (String, bool)| {
            context(lua, |c| {
                if on {
                    c.screens.shown.insert(name);
                } else {
                    c.screens.shown.remove(&name);
                }
            })
        }
    );
    call!(lua, engine, "screen_shown", |lua, name: String| {
        context(lua, |c| c.screens.shown.contains(&name))
    });
    call!(lua, engine, "set_text", |lua,
                                    (part, words): (
        String,
        String
    )| {
        let words: String = words.chars().take(LONGEST).collect();
        context(lua, |c| {
            c.screens.texts.insert(part, words);
        })
    });
    call!(lua, engine, "set_save_pictures", |lua,
                                             (part, mut names): (
        String,
        Vec<String>
    )| {
        names.truncate(MOST_ITEMS);
        context(lua, |c| {
            c.screens.save_pictures.insert(part, names);
        })
    });
    call!(lua, engine, "set_bar", |lua,
                                   (part, value, most): (
        String,
        f64,
        f64
    )| {
        let [value, most] = real("Screens.setBar", [value, most])?;
        context(lua, |c| {
            c.screens.bars.insert(part, (value, most));
        })
    });
    call!(
        lua,
        engine,
        "show_part",
        |lua, (part, on): (String, bool)| {
            context(lua, |c| {
                c.screens.parts.insert(part, on);
            })
        }
    );
    call!(lua, engine, "set_part_colour", |lua,
                                           (part, r, g, b, a): (
        String,
        f64,
        f64,
        f64,
        f64
    )| {
        let colour = real("Screens.setColour", [r, g, b, a])?;
        context(lua, |c| {
            let colour = colour.map(|v| v.clamp(0.0, 1.0) as f32);
            c.screens.colours.insert(part, colour);
        })
    });
    call!(lua, engine, "button_lit", |lua, (): ()| {
        context(lua, |c| {
            let on = c.lit();
            let item = on.as_ref().and_then(|on| on.item).unwrap_or(0);
            (on.map(|on| on.part), item)
        })
    });
    call!(lua, engine, "light_button", |lua,
                                        (part, item): (
        String,
        i64
    )| {
        context(lua, |c| {
            let can = c.can_be_pressed(&part);
            if can {
                c.send_keys(part, usize::try_from(item).unwrap_or(0));
            }
            can
        })
    });
    call!(lua, engine, "finish_typing", |lua, part: String| {
        context(lua, |c| {
            if let Some(typing) = c.screens.typing.get_mut(&part) {
                typing.seconds = f64::INFINITY;
                typing.shown = typing.total;
            }
        })
    });
    call!(lua, engine, "is_typing", |lua, part: String| {
        context(lua, |c| {
            c.screens
                .typing
                .get(&part)
                .is_some_and(|t| !t.done && t.shown < t.total)
        })
    });
    call!(lua, engine, "part_look", |lua, part: String| {
        context(lua, |c| {
            let look = c.screens.looks.get(&part).copied().unwrap_or_default();
            (
                wide(look.offset[0]),
                wide(look.offset[1]),
                wide(look.fade),
                wide(look.scale),
            )
        })
    });
    call!(
        lua,
        engine,
        "set_part_look",
        |lua, (part, x, y, fade, scale): (String, f64, f64, f64, f64)| {
            let [x, y, fade, scale] = real("A ScreenLook", [x, y, fade, scale])?;
            context(lua, |c| {
                c.screens.looks.insert(
                    part,
                    crate::screens::PartLook {
                        offset: [x as f32, y as f32],
                        fade: fade.clamp(0.0, 1.0) as f32,
                        scale: scale.clamp(0.0, 100.0) as f32,
                    },
                );
            })
        }
    );
    call!(lua, engine, "set_items", |lua,
                                     (list, items): (
        String,
        Vec<String>
    )| {
        context(lua, |c| {
            c.screens.items.insert(list, within_limits(items));
        })
    });
    call!(lua, engine, "set_hint", |lua,
                                    (part, words): (
        String,
        String
    )| {
        let words: String = words.chars().take(LONGEST).collect();
        context(lua, |c| {
            c.screens.hints.insert(part, words);
        })
    });
    call!(lua, engine, "words_in", |lua, part: String| {
        context(lua, |c| {
            c.text_box(&part)?;
            Some(c.screens.texts.get(&part).cloned().unwrap_or_default())
        })
    });
    call!(lua, engine, "set_items_shown", |lua,
                                           (part, mut shown): (
        String,
        Vec<bool>
    )| {
        shown.truncate(MOST_ITEMS);
        context(lua, |c| {
            c.screens.item_shown.insert(part, shown);
        })
    });
    call!(lua, engine, "set_item_colours", |lua,
                                            (part, colours): (
        String,
        Vec<Vec<f64>>
    )| {
        let mut all = Vec::with_capacity(colours.len().min(MOST_ITEMS));
        for one in colours.into_iter().take(MOST_ITEMS) {
            all.push(match one[..] {
                [r, g, b, a] => {
                    let colour = real("Screens.setItemColours", [r, g, b, a])?;
                    Some(colour.map(|v| v.clamp(0.0, 1.0) as f32))
                }
                _ => None,
            });
        }
        context(lua, |c| {
            c.screens.item_colours.insert(part, all);
        })
    });
    call!(lua, engine, "set_item_words", |lua,
                                          (part, words): (
        String,
        Vec<String>
    )| {
        context(lua, |c| {
            c.screens.item_words.insert(part, within_limits(words));
        })
    });
    Ok(())
}

impl super::context::Context {
    /// Types out the texts on screens shown that have a typing speed, a
    /// tick's worth: each starts again when its words change, plays its
    /// sound on a tick a new letter comes out (but a space), and once all
    /// are out is noted to tell game code (`TypingFinished`). A text in a
    /// list, or in a part that's hidden, isn't typed.
    pub(super) fn type_out(&mut self) {
        use crate::screens::{Shows, typed};
        let delta = self.delta();
        for (name, screen) in &self.screen_files {
            if !self.screens.shown.contains(name) {
                continue;
            }
            for element in &screen.elements {
                let Shows::Text {
                    words,
                    typing,
                    typing_sound,
                    ..
                } = &element.shows
                else {
                    continue;
                };
                if *typing <= 0.0 || in_list(screen, element) {
                    continue;
                }
                let path = format!("{name}.{}", element.name);
                if !on_view(screen, element, |part| {
                    let path = format!("{name}.{}", part.name);
                    let set = self.screens.parts.get(&path).copied();
                    set.unwrap_or(!part.hidden)
                }) {
                    continue;
                }
                let words = self.screens.texts.get(&path).unwrap_or(words);
                let entry = self.screens.typing.entry(path.clone()).or_default();
                if entry.words != *words {
                    *entry = Typing {
                        words: words.clone(),
                        ..Typing::default()
                    };
                } else if !entry.done {
                    entry.seconds += delta * f64::from(self.settings.text_speed);
                }
                if entry.done {
                    continue;
                }
                let (out, total) = typed(&entry.words, *typing, entry.seconds);
                let before = entry.shown;
                entry.shown = out.max(entry.shown);
                entry.total = total;
                let fresh = crate::screens::plain(&entry.words)
                    .chars()
                    .skip(before)
                    .take(entry.shown.saturating_sub(before))
                    .any(|c| !c.is_whitespace());
                if fresh && !typing_sound.is_empty() && entry.shown > before {
                    self.sounds.push(super::sounds::SoundAsk::Play {
                        sound: typing_sound.clone(),
                        volume: 1.0,
                        at: None,
                    });
                }
                if entry.shown >= entry.total {
                    entry.done = true;
                    self.typed_out.push(path);
                }
            }
        }
    }
}

/// `words` with no more of them, and none longer, than a list may have.
fn within_limits(words: Vec<String>) -> Vec<String> {
    let cut = |words: String| match words.char_indices().nth(LONGEST) {
        Some((at, _)) => words[..at].to_string(),
        None => words,
    };
    words.into_iter().take(MOST_ITEMS).map(cut).collect()
}

/// What `element` sits in, in `screen`: its parent, that one's, and so on.
fn above<'a>(screen: &'a Screen, element: &Element) -> impl Iterator<Item = &'a Element> {
    let named = |name: &Option<String>| {
        let name = name.as_ref()?;
        screen.elements.iter().find(|e| e.name == *name)
    };
    std::iter::successors(named(&element.parent), move |e| named(&e.parent))
        .take(screen.elements.len())
}

/// Whether `element` is in a list, which repeats it, in `screen`.
fn in_list(screen: &Screen, element: &Element) -> bool {
    above(screen, element).any(|e| matches!(e.shows, crate::screens::Shows::List { .. }))
}

/// Whether `element` is on view in `screen`: it and all it sits in `shown`.
fn on_view(screen: &Screen, element: &Element, shown: impl Fn(&Element) -> bool) -> bool {
    shown(element) && above(screen, element).all(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_starts_afresh_others_keep_what_code_set() {
        let mut state = ScreenState::default();
        state.parts.insert("Hud.GameOver".into(), true);
        state.texts.insert("Hud.Score".into(), "90".into());
        state.parts.insert("Hudson.Box".into(), true);
        state.parts.insert("Shop.Box".into(), false);
        state.start_afresh("Hud");
        assert!(!state.parts.contains_key("Hud.GameOver"), "as it starts");
        assert!(state.texts.is_empty());
        assert_eq!(state.parts.get("Hudson.Box"), Some(&true), "not Hud's");
        assert_eq!(state.parts.get("Shop.Box"), Some(&false));
    }
}
