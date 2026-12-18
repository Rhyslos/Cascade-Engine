//! The game's languages and their lines in the editor (Milestone 3.7):
//! what Project settings › Languages and the Translations page work on.
//! Each language's lines are kept here as its file has them
//! (`text/<code>.ctext`), and written back at every change. The working
//! parts are here, without the window, so they can be tested; the pages
//! are drawn by `translations_page.rs`.

use game::lines::{Lines, Translations, usable_key};

/// Languages the + Language menu offers, by code, with their names.
pub(super) const KNOWN: [(&str, &str); 20] = [
    ("en", "English"),
    ("nb", "Norsk"),
    ("nn", "Nynorsk"),
    ("sv", "Svenska"),
    ("da", "Dansk"),
    ("fi", "Suomi"),
    ("de", "Deutsch"),
    ("nl", "Nederlands"),
    ("fr", "Français"),
    ("es", "Español"),
    ("it", "Italiano"),
    ("pt", "Português"),
    ("pt-BR", "Português (Brasil)"),
    ("pl", "Polski"),
    ("cs", "Čeština"),
    ("ru", "Russian"),
    ("uk", "Ukrainian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("zh", "Chinese"),
];

/// A language's name, by its code: its own name when known, otherwise
/// its code.
pub(super) fn language_name(code: &str) -> String {
    KNOWN
        .iter()
        .find(|(c, _)| c.eq_ignore_ascii_case(code))
        .map_or_else(|| code.to_string(), |(_, name)| name.to_string())
}

/// One row of the Translations grid: a key, and whether only languages
/// other than the main one have it (a line the main language lacks).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) key: String,
    pub(super) not_in_main: bool,
}

/// The lines being worked on: every language's, the main one first.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Working {
    pub(super) all: Translations,
    /// The conversations' lines and options, by key, with their words in
    /// the main language as the conversations hold them: shown and
    /// exported with the rest, their main words changed on their page.
    pub(super) spoken: std::collections::BTreeMap<String, String>,
}

impl Working {
    /// The rows the grid shows: every key (the main language's, then any
    /// only another has), in order, those whose key or words contain
    /// `search` (any case), and with `missing_only`, those `beside` (a
    /// language's place) lacks.
    pub(super) fn rows(&self, search: &str, missing_only: bool, beside: usize) -> Vec<Row> {
        let mut keys: Vec<Row> = Vec::new();
        if let Some((_, main)) = self.all.languages.first() {
            keys.extend(main.0.keys().map(|k| Row {
                key: k.clone(),
                not_in_main: false,
            }));
        }
        // The conversations' lines, after the main language's own.
        for key in self.spoken.keys() {
            if !keys.iter().any(|r| &r.key == key) {
                keys.push(Row {
                    key: key.clone(),
                    not_in_main: false,
                });
            }
        }
        let mut others: Vec<&String> = self
            .all
            .languages
            .iter()
            .skip(1)
            .flat_map(|(_, lines)| lines.0.keys())
            .filter(|k| !keys.iter().any(|r| &r.key == *k))
            .collect();
        others.sort();
        others.dedup();
        keys.extend(others.into_iter().map(|k| Row {
            key: k.clone(),
            not_in_main: true,
        }));
        let search = search.trim().to_lowercase();
        keys.retain(|row| {
            let found = search.is_empty()
                || row.key.to_lowercase().contains(&search)
                || self.all.languages.iter().any(|(_, l)| {
                    l.0.get(&row.key)
                        .is_some_and(|w| w.to_lowercase().contains(&search))
                });
            let missing = !missing_only
                || self
                    .all
                    .languages
                    .get(beside)
                    .is_some_and(|(_, l)| !l.0.contains_key(&row.key));
            found && missing
        });
        keys
    }

    /// The line `key` in the language at `at`, if it has one.
    pub(super) fn line(&self, at: usize, key: &str) -> Option<&str> {
        self.all
            .languages
            .get(at)
            .and_then(|(_, l)| l.0.get(key))
            .or_else(|| (at == 0).then(|| self.spoken.get(key)).flatten())
            .map(String::as_str)
    }

    /// Whether `key` is a conversation's, its main words changed on its
    /// page rather than here.
    pub(super) fn is_spoken(&self, key: &str) -> bool {
        self.spoken.contains_key(key)
    }

    /// Sets the line `key` in the language at `at` to `words`; empty words
    /// take the line out. Whether anything changed.
    pub(super) fn set_line(&mut self, at: usize, key: &str, words: &str) -> bool {
        // A conversation's own words are its, changed on its page.
        if at == 0 && self.is_spoken(key) {
            return false;
        }
        let Some((_, lines)) = self.all.languages.get_mut(at) else {
            return false;
        };
        if words.is_empty() {
            return lines.0.remove(key).is_some();
        }
        let words = words
            .chars()
            .take(game::lines::LONGEST_LINE)
            .collect::<String>();
        lines.0.insert(key.to_string(), words.clone()) != Some(words)
    }

    /// A new key, `New.Line` (or `New.Line2` and on), with empty words in
    /// the main language… which would be no line, so it's written with its
    /// key as its words, to change.
    pub(super) fn add_key(&mut self) -> Option<String> {
        let taken = |k: &str| self.all.languages.iter().any(|(_, l)| l.0.contains_key(k));
        let key = (1..)
            .map(|n| {
                if n == 1 {
                    "New.Line".to_string()
                } else {
                    format!("New.Line{n}")
                }
            })
            .find(|k| !taken(k))?;
        let (_, main) = self.all.languages.first_mut()?;
        main.0.insert(key.clone(), "New line".to_string());
        Some(key)
    }

    /// Renames the key `was` to `now` in every language, or says why not.
    pub(super) fn rename_key(&mut self, was: &str, now: &str) -> Result<(), String> {
        if was == now {
            return Ok(());
        }
        if !usable_key(now) {
            return Err(format!(
                "\"{now}\" can't be a line's key: use parts of letters, digits and _, each starting with a letter, joined by dots, like Shop.Welcome."
            ));
        }
        if self
            .all
            .languages
            .iter()
            .any(|(_, l)| l.0.contains_key(now))
        {
            return Err(format!("There's a line called {now} already."));
        }
        for (_, lines) in &mut self.all.languages {
            if let Some(words) = lines.0.remove(was) {
                lines.0.insert(now.to_string(), words);
            }
        }
        Ok(())
    }

    /// Takes the key out of every language.
    pub(super) fn delete_key(&mut self, key: &str) {
        for (_, lines) in &mut self.all.languages {
            lines.0.remove(key);
        }
    }

    /// The spreadsheet of every line: a key column, then one for each
    /// language, its code at the top; a row for each key.
    pub(super) fn to_csv(&self) -> String {
        let mut head = vec!["key".to_string()];
        head.extend(self.all.languages.iter().map(|(c, _)| c.clone()));
        let mut rows = vec![head];
        for row in self.rows("", false, 0) {
            let mut cells = vec![row.key.clone()];
            for at in 0..self.all.languages.len() {
                cells.push(self.line(at, &row.key).unwrap_or_default().to_string());
            }
            rows.push(cells);
        }
        game::tables_text::write(&rows, ',')
    }

    /// Reads a spreadsheet written by [`Working::to_csv`] (or edited
    /// elsewhere) back in: each column named after one of the languages
    /// sets their lines, an empty cell leaving a line as it is. Keys that
    /// can't be keys, and columns for languages the game hasn't, are left
    /// out. How many lines changed, or why it can't be read.
    pub(super) fn import_csv(&mut self, text: &str) -> Result<usize, String> {
        let table = game::tables_text::parse(text, ',')
            .map_err(|why| format!("it can't be read as a spreadsheet: {why}"))?;
        let mut rows = table.into_iter();
        let Some(head) = rows.next() else {
            return Err("it's empty".to_string());
        };
        if head.first().map(|h| h.trim().to_lowercase()) != Some("key".to_string()) {
            return Err("its first column isn't called key".to_string());
        }
        let columns: Vec<Option<usize>> = head
            .iter()
            .skip(1)
            .map(|code| {
                self.all
                    .languages
                    .iter()
                    .position(|(c, _)| c.eq_ignore_ascii_case(code.trim()))
            })
            .collect();
        let mut changed = 0;
        for row in rows {
            let Some(key) = row.first().map(|k| k.trim().to_string()) else {
                continue;
            };
            if !usable_key(&key) {
                continue;
            }
            for (cell, column) in row.iter().skip(1).zip(&columns) {
                if let Some(at) = column
                    && !cell.is_empty()
                    && self.set_line(*at, &key, cell)
                {
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }
}

/// The lines file of `lines`.
pub(super) fn write_lines(lines: &Lines) -> String {
    game::lines::write(lines)
}

#[cfg(test)]
#[path = "translations_tests.rs"]
mod tests;
