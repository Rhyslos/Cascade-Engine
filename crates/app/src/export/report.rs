//! What making a finished game did, in words: a line for each thing.

use super::making::{Changed, Done};
use super::trying::Tried;

/// How a thing went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Good {
    Yes,
    /// Nothing's wrong, and it's worth knowing.
    Note,
    /// It works, and could be better.
    Hint,
    No,
}

impl Good {
    /// As the command line says it.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Yes => "ok",
            Self::Note => "note",
            Self::Hint => "look",
            Self::No => "FAIL",
        }
    }
}

/// How it went, what was done, and how much of it.
pub(crate) type Line = (Good, String, String);

/// `n` things, in words: "1 level", "3 levels".
pub(crate) fn count(n: usize, thing: &str) -> String {
    match n {
        1 => format!("1 {thing}"),
        _ => format!("{n} {thing}s"),
    }
}

impl Done {
    /// What it did, and what came of trying it.
    pub(crate) fn lines(&self) -> Vec<Line> {
        let mut lines = self.did();
        lines.extend(self.tried_lines());
        lines
    }

    /// Whether it drew in every way it was tried that this computer has.
    pub(crate) fn works(&self) -> bool {
        !self
            .tried
            .iter()
            .any(|(_, t)| matches!(t, Tried::Failed(_)))
    }

    /// What it did.
    pub(crate) fn did(&self) -> Vec<Line> {
        let line = |good, what: &str, words: String| (good, what.to_string(), words);
        let pictures = self.written.pictures;
        let mut lines = vec![
            line(
                Good::Yes,
                "Checked the game",
                format!("no mistakes, {}", count(self.levels, "level")),
            ),
            line(Good::Yes, "Compiled the code", count(self.code, "file")),
        ];
        if pictures.pictures > 0 {
            lines.push(line(
                Good::Yes,
                "Made the pictures ready",
                format!(
                    "{} on {}",
                    count(pictures.pictures, "picture"),
                    count(pictures.sheets, "sheet")
                ),
            ));
        }
        if self.sounds > 0 {
            lines.push(line(
                Good::Yes,
                "Made the sounds ready",
                count(self.sounds, "sound"),
            ));
        }
        if !self.written.unused.is_empty() {
            let many = count(self.written.unused.len(), "file");
            lines.push(line(Good::Yes, "Left out", format!("{many} nothing uses")));
        }
        if let Some(changed) = &self.changed {
            lines.push(line(Good::Note, "Since the last export", changed.words()));
        }
        lines.push(if self.is_signed {
            line(
                Good::Yes,
                "Signed it",
                "Windows knows whose it is".to_string(),
            )
        } else {
            let words = "Windows may warn players the first time they start it";
            line(Good::Hint, "Not signed", words.to_string())
        });
        if !super::contents::has_notices() {
            let words = "this engine was built from its code, and has no list of its libraries' licences to put in the game: export from the installed one before sharing it";
            lines.push(line(Good::Hint, "Licences", words.to_string()));
        }
        lines
    }

    /// What came of trying it, a line for each way of drawing.
    pub(crate) fn tried_lines(&self) -> Vec<Line> {
        self.tried
            .iter()
            .map(|(mode, tried)| {
                let (good, words) = match tried {
                    Tried::Drew { each, wrong } if wrong.is_empty() => (
                        Good::Yes,
                        format!("drew its first level, {each:.1} ms a frame"),
                    ),
                    Tried::Drew { wrong, .. } => (
                        Good::Hint,
                        format!("drew its first level, and said: {}", wrong.join(" ")),
                    ),
                    Tried::NotHere => (
                        Good::Note,
                        "this computer has nothing to draw that way with, so it wasn't tried"
                            .to_string(),
                    ),
                    Tried::Failed(why) => (Good::No, format!("it didn't draw: {why}")),
                };
                (good, mode.name().to_string(), words)
            })
            .collect()
    }
}

impl Changed {
    /// What changed, in words.
    fn words(&self) -> String {
        let mut parts = Vec::new();
        for (n, thing) in [
            (self.levels, "level"),
            (self.pictures, "picture"),
            (self.sounds, "sound"),
            (self.others, "other file"),
        ] {
            if n > 0 {
                parts.push(count(n, thing));
            }
        }
        if self.code {
            parts.push("the code".to_string());
        }
        match parts.as_slice() {
            [] => "nothing changed".to_string(),
            parts => format!("{}: players download only these", parts.join(", ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changed_is_said_in_words() {
        assert_eq!(Changed::default().words(), "nothing changed");
        let changed = Changed {
            levels: 2,
            pictures: 1,
            code: true,
            ..Changed::default()
        };
        assert_eq!(
            changed.words(),
            "2 levels, 1 picture, the code: players download only these"
        );
    }
}
