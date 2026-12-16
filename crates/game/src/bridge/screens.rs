//! Screens in game code: the states `ScreenFile` (the project's screens)
//! and `ScreenPart` (each screen's elements, `ScreenPart.Hud.Gold`), and
//! the single module `Screens`, showing and hiding screens and their
//! parts, setting a text's words or a bar's value and giving a list its
//! items. What's shown and set is kept for the
//! editor to draw over the game ([`ScreenState`]).

use super::context::{context, real};
use std::collections::{BTreeMap, BTreeSet};
use veer::mlua::{self, Lua};

/// Options standing in when the game has no screens, or none with
/// elements, so `ScreenFile` and `ScreenPart` are always there to import.
const NO_SCREENS: &str = "NoScreenFilesYet";
const NO_PARTS: &str = "NoScreenPartsYet";

/// What game code has done to the screens: which are shown, and the
/// words and bars it set, by each element's path (`Hud.Gold`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScreenState {
    /// The screens shown, by name.
    pub shown: BTreeSet<String>,
    /// Texts' words set by code.
    pub texts: BTreeMap<String, String>,
    /// Bars' values and most set by code.
    pub bars: BTreeMap<String, (f64, f64)>,
    /// Parts shown (true) or hidden (false) by code, overriding how they
    /// start.
    pub parts: BTreeMap<String, bool>,
    /// Lists' items set by code.
    pub items: BTreeMap<String, Vec<String>>,
}

/// Its states and module in game code's library: `screens` are each
/// screen's name and its elements' names.
pub(super) fn library(screens: &[(String, Vec<String>)], heard: &[String]) -> String {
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
    // Each button's event once, those Veer can't use left out.
    let heard: BTreeSet<&String> = heard.iter().filter(|n| usable(n)).collect();
    let events: String = heard
        .iter()
        .map(|n| format!("export event {n}(int item, string words);\n"))
        .collect();
    format!(
        "-- The game's screens and their elements, as made in the Screen page.
export state ScreenFile = [{files}];
export state ScreenPart = [{parts}];

-- Showing screens over the game, and setting what they say.
export single module Screens {{
    method show(ScreenFile screen) {{ }}
    method hide(ScreenFile screen) {{ }}
    method bool isShown(ScreenFile screen) {{ return false; }}
    method setText(ScreenPart part, string words) {{ }}
    method setBar(ScreenPart part, float value, float most) {{ }}
    method showPart(ScreenPart part) {{ }}
    method hidePart(ScreenPart part) {{ }}
    method setItems(ScreenPart list, Array(string) items) {{ }}
}}

-- What the screens' buttons are heard as: the item of the button's list
-- (0 for one not in a list) and its words.
{events}"
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local named = E.named
local SCREENS = "screens, like `ScreenFile.Hud`"
local PARTS = "a screen's elements, like `ScreenPart.Hud.Gold`"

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
			showPart = function(_, part)
				engine.show_part(named(part, "Screens.showPart( … )", PARTS), true)
			end,
			hidePart = function(_, part)
				engine.show_part(named(part, "Screens.hidePart( … )", PARTS), false)
			end,
			setItems = function(_, list, items)
				local words = {}
				if items ~= nil then
					for _, item in V.each(items) do
						words[#words + 1] = tostring(item)
					end
				end
				engine.set_items(named(list, "Screens.setItems( … )", PARTS), words)
			end,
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
    call!(lua, engine, "set_items", |lua,
                                     (list, items): (
        String,
        Vec<String>
    )| {
        let items: Vec<String> = items
            .into_iter()
            .take(MOST_ITEMS)
            .map(|i| i.chars().take(LONGEST).collect())
            .collect();
        context(lua, |c| {
            c.screens.items.insert(list, items);
        })
    });
    Ok(())
}
