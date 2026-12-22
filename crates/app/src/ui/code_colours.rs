//! Cas code in colour, the way Ledger colours it in its dark look:
//! green for the words that give code its shape (`module`, `init`), a
//! softer green for questions and loops (`is`, `loop`), blue for values
//! (words in quotes, numbers, `true`, `nothing`, `self`), teal for names
//! with a capital (modules, states), a lighter blue for types, a quiet
//! blue-grey for comments, grey for punctuation, and purple for the
//! game's input actions (`Action.Jump`), so they stand out where input is
//! read. Words Cas keeps only
//! in one place (`from`, `then`) are plain, as they're names elsewhere.

use super::theme::text;
use eframe::egui::{Color32, FontId, text::LayoutJob, text::TextFormat};

const STRUCTURE: &[&str] = &[
    "module", "assembly", "data", "attach", "state", "method", "new", "init", "lock", "like",
    "update", "enter", "exit", "event", "send", "link", "unlink", "async", "tween", "destroy",
    "test", "export", "import", "end", "single", "private", "static", "base", "ability",
];
const FLOW: &[&str] = &[
    "is", "or", "either", "check", "loop", "stop", "skip", "return", "quit", "not", "in", "try",
    "assert", "wait", "await", "after", "every",
];
const TYPES: &[&str] = &[
    "int",
    "bigInt",
    "float",
    "bool",
    "string",
    "Array",
    "Vector2",
    "Vector3",
    "Rotation",
    "Colour",
    "Color",
    "key",
    "Grid",
    "Timer",
    "Cooldown",
    "Task",
    "Blueprint",
    "Spring",
    "Tween",
];
const VALUES: &[&str] = &["true", "false", "nothing", "delta", "dt", "self"];

const SHAPE: Color32 = Color32::from_rgb(0x4f, 0xd1, 0x8a);
const STEER: Color32 = Color32::from_rgb(0x8f, 0xd9, 0xb6);
const VALUE: Color32 = Color32::from_rgb(0x74, 0xc3, 0xea);
const COMMENT: Color32 = Color32::from_rgb(0x7f, 0x9a, 0xa8);
const TYPE: Color32 = Color32::from_rgb(0x7f, 0xb8, 0xdc);
const NAMED: Color32 = Color32::from_rgb(0x5c, 0xc8, 0xcc);
const PUNCTUATION: Color32 = Color32::from_rgb(0x7c, 0x7f, 0x83);
const INPUT: Color32 = Color32::from_rgb(0xb8, 0x9c, 0xf5);

/// What a piece of Cas code is, for its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Piece {
    Shape,
    Steer,
    Value,
    Comment,
    Type,
    Named,
    Punctuation,
    Plain,
    /// One of the game's input actions, `Action.` and its name.
    Input,
}

/// `code` cut into its pieces, each a byte range and what it is, in
/// order, covering all of it.
pub(crate) fn pieces(code: &str) -> Vec<(std::ops::Range<usize>, Piece)> {
    let bytes = code.as_bytes();
    let mut out: Vec<(std::ops::Range<usize>, Piece)> = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        let c = code[at..].chars().next().unwrap_or(' ');
        let piece = if code[at..].starts_with("--[[") {
            at = code[at..].find("]]").map_or(bytes.len(), |n| at + n + 2);
            Piece::Comment
        } else if code[at..].starts_with("--") {
            at = code[at..].find('\n').map_or(bytes.len(), |n| at + n);
            Piece::Comment
        } else if c == '"' || c == '\'' {
            at += 1;
            while at < bytes.len() {
                let d = code[at..].chars().next().unwrap_or(c);
                at += d.len_utf8();
                if d == '\\' {
                    at += code[at..].chars().next().map_or(0, char::len_utf8);
                } else if d == c || d == '\n' {
                    break;
                }
            }
            Piece::Value
        } else if c.is_ascii_digit() {
            while at < bytes.len()
                && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'.' || bytes[at] == b'_')
            {
                at += 1;
            }
            Piece::Value
        } else if c.is_alphabetic() || c == '_' {
            while at < bytes.len() {
                let d = code[at..].chars().next().unwrap_or(' ');
                if !(d.is_alphanumeric() || d == '_') {
                    break;
                }
                at += d.len_utf8();
            }
            let action = &code[start..at] == "Action"
                && code[at..].starts_with('.')
                && code[at + 1..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphabetic);
            if action {
                at += 1;
                while at < bytes.len() {
                    let d = code[at..].chars().next().unwrap_or(' ');
                    if !(d.is_alphanumeric() || d == '_') {
                        break;
                    }
                    at += d.len_utf8();
                }
                Piece::Input
            } else {
                word(&code[start..at])
            }
        } else if c.is_whitespace() {
            at += c.len_utf8();
            Piece::Plain
        } else {
            at += c.len_utf8();
            Piece::Punctuation
        };
        match out.last_mut() {
            Some((range, last)) if *last == piece => range.end = at,
            _ => out.push((start..at, piece)),
        }
    }
    out
}

fn word(w: &str) -> Piece {
    if STRUCTURE.contains(&w) {
        Piece::Shape
    } else if FLOW.contains(&w) {
        Piece::Steer
    } else if TYPES.contains(&w) {
        Piece::Type
    } else if VALUES.contains(&w) {
        Piece::Value
    } else if w.chars().next().is_some_and(char::is_uppercase) {
        Piece::Named
    } else {
        Piece::Plain
    }
}

/// `code` laid out in colour in the fixed-width type, `plain` for what's
/// plain, wrapping at `width`.
pub(crate) fn job(code: &str, plain: Color32, width: f32) -> LayoutJob {
    let font: FontId = text::mono();
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (range, piece) in pieces(code) {
        let colour = match piece {
            Piece::Shape => SHAPE,
            Piece::Steer => STEER,
            Piece::Value => VALUE,
            Piece::Comment => COMMENT,
            Piece::Type => TYPE,
            Piece::Named => NAMED,
            Piece::Punctuation => PUNCTUATION,
            Piece::Plain => plain,
            Piece::Input => INPUT,
        };
        job.append(
            &code[range],
            0.0,
            TextFormat {
                font_id: font.clone(),
                color: colour,
                italics: piece == Piece::Comment,
                ..TextFormat::default()
            },
        );
    }
    job
}

#[cfg(test)]
#[path = "code_colours_tests.rs"]
mod tests;
