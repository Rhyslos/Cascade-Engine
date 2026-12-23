//! Translations in game code: the states `Text` (each line's key, as the
//! main language has them: `Text.Shop.Welcome`) and `Lang` (the game's
//! languages: `Lang.En`), and the single module `Language`: `text(key,
//! values)`, the line in the player's language (the main language's where
//! it has none) with its `{name}`s filled from `values`; `use(language)`;
//! and `current()`.

use super::context::context;
use crate::lines::{clashing, option_name, usable_code, usable_key};
use cas::mlua::{self, Lua};

/// Options standing in when the game has no lines yet, or no languages.
const NO_LINES: &str = "NoLinesYet";
const NO_LANGUAGES: &str = "NoLanguagesYet";

/// The most values a line is given.
const MOST_VALUES: usize = 64;
/// The longest value, in characters.
const LONGEST_VALUE: usize = 2_000;

/// `keys` as a state's options, grouped by their parts: `Shop.Welcome` and
/// `Shop.Bye` are `Shop [Welcome, Bye]`.
fn grouped(keys: &[Vec<&str>]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < keys.len() {
        let head = keys[i][0];
        let mut j = i;
        let mut inner: Vec<Vec<&str>> = Vec::new();
        while j < keys.len() && keys[j][0] == head {
            if keys[j].len() > 1 {
                inner.push(keys[j][1..].to_vec());
            }
            j += 1;
        }
        if inner.is_empty() {
            out.push(head.to_string());
        } else {
            out.push(format!("{head} [{}]", grouped(&inner)));
        }
        i = j;
    }
    out.join(", ")
}

/// Its states and module in game code's library: `keys` are the main
/// language's lines' keys, `languages` the game's languages' codes, the
/// main one first. Keys and codes game code can't use, and a key that's the
/// start of another (`Shop` beside `Shop.Welcome`), are left out.
pub(super) fn library(keys: &[String], languages: &[String]) -> String {
    let mut usable: Vec<String> = keys.iter().filter(|k| usable_key(k)).cloned().collect();
    usable.sort();
    usable.dedup();
    let clash = clashing(&usable);
    usable.retain(|k| !clash.contains(k));
    let split: Vec<Vec<&str>> = usable.iter().map(|k| k.split('.').collect()).collect();
    let text = if split.is_empty() {
        NO_LINES.to_string()
    } else {
        grouped(&split)
    };
    let mut langs: Vec<String> = Vec::new();
    for code in languages.iter().filter(|c| usable_code(c)) {
        let option = option_name(code);
        if !langs.contains(&option) {
            langs.push(option);
        }
    }
    let langs = if langs.is_empty() {
        NO_LANGUAGES.to_string()
    } else {
        langs.join(", ")
    };
    format!(
        "-- The game's lines, by key.
export state Text = [{text}];
-- The game's languages.
export state Lang = [{langs}];

-- The game's words in the player's language.
export single module Language {{
    -- A line's words in the player's language, its {{name}}s filled from the values.
    method string text(Text line, Array values: nothing) {{ return \"\"; }}
    -- Changes the player's language.
    method use(Lang language) {{ }}
    -- The player's language.
    method Lang current() {{ return nothing; }}
}}
"
    )
}

/// Its side of game code's library in Luau.
pub(super) const LUAU: &str = r#"
local V, E = ...
local named = E.named
local TEXTS = "the game's lines, like `Text.Shop.Welcome`"
local LANGS = "the game's languages, like `Lang.En`"

return {
	hosted = {
		Language = {
			text = function(_, key, values)
				local path = named(key, "Language.text( … )", TEXTS)
				local names, given = {}, {}
				if values ~= nil then
					for name, value in V.each(values) do
						names[#names + 1] = tostring(name)
						given[#given + 1] = if type(value) == "string" then value else tostring(value)
					end
				end
				return engine.line(path, names, given)
			end,
			use = function(_, language)
				engine.use_language(named(language, "Language.use( … )", LANGS))
			end,
			current = function(_)
				return E.option("Lang", engine.language())
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    call!(lua, engine, "line", |lua,
                                (key, names, given): (
        String,
        Vec<String>,
        Vec<String>
    )| {
        let values: Vec<(String, String)> = names
            .into_iter()
            .zip(given)
            .take(MOST_VALUES)
            .map(|(n, v)| (n, v.chars().take(LONGEST_VALUE).collect()))
            .collect();
        context(lua, |c| {
            let words = c.translations.text(&c.language, &key);
            crate::lines::fill(&words, &values)
        })
    });
    call!(lua, engine, "use_language", |lua, option: String| {
        context(lua, |c| {
            if let Some((code, _)) = c
                .translations
                .languages
                .iter()
                .find(|(code, _)| option_name(code) == option)
            {
                c.language = code.clone();
                // Kept for the next run.
                c.settings.language = code.clone();
                c.keep_settings();
            }
        })
    });
    call!(lua, engine, "language", |lua, (): ()| {
        context(lua, |c| option_name(&c.language))
    });
    Ok(())
}
