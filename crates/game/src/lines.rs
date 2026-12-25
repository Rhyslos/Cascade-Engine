//! A game's words in each of its languages: a lines file per language
//! (`text/<code>.ctext`, TOML), each line by its key (`Shop.Welcome`).
//! Game code asks for a line by its key in the player's language, and gets
//! the main language's where that one has no line yet, so a game works
//! before it's translated. A line's `{name}` is filled with game code's
//! value called `name`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The extension of a lines file.
pub const EXTENSION: &str = "ctext";
/// The folder lines files are in, in a project.
pub const FOLDER: &str = "text";
/// The largest lines file read, in bytes.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
/// The most lines a file holds.
pub const MOST_LINES: usize = 50_000;
/// The longest line, in characters.
pub const LONGEST_LINE: usize = 10_000;
/// The most parts a key has (`Shop.Welcome` has two).
pub const MOST_PARTS: usize = 8;
/// The language a new game is written in.
pub const FIRST_LANGUAGE: &str = "en";

/// One language's lines, by key.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lines(pub BTreeMap<String, String>);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    #[serde(default)]
    lines: BTreeMap<String, String>,
}

const FORMAT: u32 = 1;

/// Why a lines file couldn't be read, in plain words.
#[derive(Debug, Clone, PartialEq)]
pub struct LinesError(pub String);

/// Whether `key` can name a line: parts of letters, digits and `_`, each
/// starting with a letter, joined by `.`, and none of them one of Cas's
/// own words, so game code can write `Text.Shop.Welcome`.
pub fn usable_key(key: &str) -> bool {
    let parts: Vec<&str> = key.split('.').collect();
    !key.is_empty()
        && parts.len() <= MOST_PARTS
        && parts.iter().all(|p| crate::bridge::usable_action(p))
}

/// A lines file's text, refused in plain words when it's damaged.
pub fn read(text: &str) -> Result<Lines, LinesError> {
    let fail = |why: String| Err(LinesError(why));
    if text.len() > MAX_BYTES {
        return fail("it's too big to be a lines file".to_string());
    }
    let file: File = match toml::from_str(text) {
        Ok(file) => file,
        Err(why) => return fail(format!("it's damaged: {}", why.message())),
    };
    if file.format > FORMAT {
        return fail("it was made by a newer Cascade Engine".to_string());
    }
    if file.lines.len() > MOST_LINES {
        return fail(format!("it has more than {MOST_LINES} lines"));
    }
    for (key, words) in &file.lines {
        if !usable_key(key) {
            return fail(format!(
                "\"{key}\" can't be a line's key: use parts of letters, digits and _, each starting with a letter, joined by dots, like Shop.Welcome"
            ));
        }
        if words.chars().count() > LONGEST_LINE {
            return fail(format!("{key} is longer than {LONGEST_LINE} characters"));
        }
    }
    Ok(Lines(file.lines))
}

/// A lines file's text for `lines`.
pub fn write(lines: &Lines) -> String {
    toml::to_string(&File {
        format: FORMAT,
        lines: lines.0.clone(),
    })
    .unwrap_or_default()
}

/// The keys of `keys` that are also the start of another's, which game
/// code can't tell apart (`Shop` and `Shop.Welcome`): left out of `Text`.
pub fn clashing(keys: &[String]) -> Vec<String> {
    keys.iter()
        .filter(|k| {
            let start = format!("{k}.");
            keys.iter().any(|other| other.starts_with(&start))
        })
        .cloned()
        .collect()
}

/// `words` with each `{name}` filled with `values`' `name`; a `{name}`
/// with no value is left as written.
pub fn fill(words: &str, values: &[(String, String)]) -> String {
    let mut out = String::with_capacity(words.len());
    let mut rest = words;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let name = after[..close].trim();
                match values.iter().find(|(n, _)| n == name) {
                    Some((_, value)) => out.push_str(value),
                    None => out.push_str(&rest[open..open + close + 2]),
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// The names between `words`' braces, each once, in order, as [`fill`] finds
/// them.
pub fn holes(words: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for after in words.split('{').skip(1) {
        let name = after.split_once('}').map_or("", |(name, _)| name.trim());
        if !name.is_empty() && !found.iter().any(|f| f == name) {
            found.push(name.to_string());
        }
    }
    found
}

/// The game's lines in every language: the main one first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Translations {
    /// Each language's code and lines, the main one first.
    pub languages: Vec<(String, Lines)>,
}

impl Translations {
    /// The main language's code, if there's any language.
    pub fn main(&self) -> Option<&str> {
        self.languages.first().map(|(code, _)| code.as_str())
    }

    /// The line `key` in `language`, or the main language's where it has
    /// none, or the key itself where neither has it.
    pub fn text(&self, language: &str, key: &str) -> String {
        self.find(language, key).unwrap_or_else(|| key.to_string())
    }

    /// The line `key` in `language`, or in the main language where it has
    /// none; `None` when neither has it.
    pub fn find(&self, language: &str, key: &str) -> Option<String> {
        let find = |code: &str| {
            self.languages
                .iter()
                .find(|(c, _)| c == code)
                .and_then(|(_, lines)| lines.0.get(key))
        };
        find(language)
            .or_else(|| self.main().and_then(find))
            .cloned()
    }

    /// How many of the main language's lines `language` lacks.
    pub fn missing(&self, language: &str) -> usize {
        let Some((_, main)) = self.languages.first() else {
            return 0;
        };
        let Some((_, lines)) = self.languages.iter().find(|(c, _)| c == language) else {
            return main.0.len();
        };
        main.0.keys().filter(|k| !lines.0.contains_key(*k)).count()
    }
}

/// A language's code as an option of game code's `Lang`: `en` is `En`,
/// `pt-BR` is `PtBr`.
pub fn option_name(code: &str) -> String {
    code.split(['-', '_'])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            match c.next() {
                Some(first) => first
                    .to_uppercase()
                    .chain(c.flat_map(char::to_lowercase))
                    .collect(),
                None => String::new(),
            }
        })
        .collect()
}

/// Whether `code` can be a language's code: letters, then perhaps `-` and
/// letters or digits (`en`, `nb`, `pt-BR`), as its option names it.
pub fn usable_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 16
        && code.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && crate::bridge::usable_action(&option_name(code))
}

#[cfg(test)]
#[path = "lines_tests.rs"]
mod tests;
