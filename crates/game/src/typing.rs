//! Typing on a screen: what the player's keys do to the words of a text box,
//! and how a press on a text box is told from a button's.

/// Something typed, as it reaches a text box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Typed {
    /// Letters, typed or pasted.
    Letters(String),
    /// Takes away the letter before the caret.
    Back,
    /// Takes away the letter after it.
    Delete,
    /// The caret goes a letter back.
    Left,
    /// The caret goes a letter on.
    Right,
    /// The caret goes to the start.
    Start,
    /// The caret goes to the end.
    End,
    /// The words are kept, and typing ends.
    Keep,
    /// What was there is put back, and typing ends.
    PutBack,
    /// The words are kept, and the next part is gone to.
    Next,
}

impl Typed {
    /// What the key called `name` does to a text box, if it does anything
    /// there besides writing letters.
    pub fn of_key(name: &str) -> Option<Self> {
        Some(match name {
            "Backspace" => Self::Back,
            "Delete" => Self::Delete,
            "Left" => Self::Left,
            "Right" => Self::Right,
            "Home" => Self::Start,
            "End" => Self::End,
            "Enter" => Self::Keep,
            "Escape" => Self::PutBack,
            "Tab" => Self::Next,
            _ => return None,
        })
    }

    /// Whether its key goes on doing it while it's held.
    pub fn repeats(&self) -> bool {
        matches!(self, Self::Back | Self::Delete | Self::Left | Self::Right)
    }
}

/// A line of words being typed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Line {
    letters: Vec<char>,
    caret: usize,
    longest: usize,
}

impl Line {
    /// `words`, at most `longest` letters, the caret after them.
    pub fn new(words: &str, longest: usize) -> Self {
        let mut line = Self {
            longest,
            ..Self::default()
        };
        line.write(words);
        line
    }

    /// Its words.
    pub fn words(&self) -> String {
        self.letters.iter().collect()
    }

    /// How many letters are before the caret.
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Puts `letters` in at the caret, as many as there's room for.
    fn write(&mut self, letters: &str) {
        let as_one_line = letters.chars().map(|c| match c {
            '\n' | '\t' => ' ',
            c => c,
        });
        for letter in as_one_line.filter(|c| !c.is_control()) {
            if self.letters.len() >= self.longest {
                return;
            }
            self.letters.insert(self.caret, letter);
            self.caret += 1;
        }
    }

    /// Does what was `typed` to it; ending the typing is for who holds it.
    pub fn take(&mut self, typed: &Typed) {
        match typed {
            Typed::Letters(letters) => self.write(letters),
            Typed::Back if self.caret > 0 => {
                self.caret -= 1;
                self.letters.remove(self.caret);
            }
            Typed::Delete if self.caret < self.letters.len() => {
                self.letters.remove(self.caret);
            }
            Typed::Left => self.caret = self.caret.saturating_sub(1),
            Typed::Right => self.caret = (self.caret + 1).min(self.letters.len()),
            Typed::Start => self.caret = 0,
            Typed::End => self.caret = self.letters.len(),
            _ => {}
        }
    }
}

/// Before a text box's path in what a press on it is heard as: no event of
/// the game's can have a space.
const TYPE_IN: &str = "type in ";

/// What a press on the text box at `path` (`Title.Name`) is heard as.
pub fn heard_as(path: &str) -> String {
    format!("{TYPE_IN}{path}")
}

/// The text box pressed, by its path, if `heard` is one's.
pub fn box_pressed(heard: &str) -> Option<&str> {
    heard.strip_prefix(TYPE_IN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_typed_in_at_its_caret_and_never_too_long() {
        let mut line = Line::new("Åse", 6);
        let mut now = |typed: Typed| {
            line.take(&typed);
            (line.words(), line.caret())
        };
        assert_eq!(now(Typed::Letters("s".into())), ("Åses".into(), 4));
        assert_eq!(now(Typed::Start), ("Åses".into(), 0));
        assert_eq!(now(Typed::Back), ("Åses".into(), 0));
        assert_eq!(now(Typed::Delete), ("ses".into(), 0));
        assert_eq!(now(Typed::Right), ("ses".into(), 1));
        assert_eq!(now(Typed::Back), ("es".into(), 0));
        assert_eq!(now(Typed::Left), ("es".into(), 0));
        assert_eq!(now(Typed::End), ("es".into(), 2));
        assert_eq!(now(Typed::Right), ("es".into(), 2));
        assert_eq!(now(Typed::Delete), ("es".into(), 2));
        // Pasted lines become one, up to the longest it may be.
        assert_eq!(
            now(Typed::Letters("\r\na\u{7}bcd".into())),
            ("es abc".into(), 6)
        );
        assert_eq!(now(Typed::Letters("x".into())).0, "es abc");
    }

    #[test]
    fn a_text_box_s_press_is_told_from_a_button_s() {
        assert_eq!(box_pressed(&heard_as("Title.Name")), Some("Title.Name"));
        assert_eq!(box_pressed("BuyPressed"), None);
        assert_eq!(Typed::of_key("Enter"), Some(Typed::Keep));
        assert_eq!(Typed::of_key("E"), None);
    }
}
