//! The dialogue box: a screen like any other, made of the
//! parts screens already have, that the engine fills while a conversation
//! runs. A box along the bottom holds the speaker's portrait, their name
//! and their words, typing out; the choices sit above it on the right, a
//! button each, a locked one said so in words.
//!
//! A project restyles it by making its own screen called `Dialogue` with
//! parts of the same names (`Box`, `Portrait`, `Name`, `Words`, `Choices`,
//! and a button in `Choices` whose words show `{item}` and which is heard
//! as `DialogueChose`): the engine fills those instead of its own.

use crate::screens::{Align, Element, Fit, Pin, Screen, Shows};

/// The box's screen's name, and its own screen's, if a project makes one.
pub const SCREEN: &str = "Dialogue";
/// The panel along the bottom.
pub const BOX: &str = "Box";
/// The speaker's portrait, in the box.
pub const PORTRAIT: &str = "Portrait";
/// The speaker's name, in the box.
pub const NAME: &str = "Name";
/// The words, typing out, in the box.
pub const WORDS: &str = "Words";
/// The list of choices, a button each.
pub const CHOICES: &str = "Choices";
/// What a choice's button is heard as: the engine's, never game code's.
pub const CHOSE: &str = "DialogueChose";
/// How far the name and words move left when there's no portrait.
pub const NO_PORTRAIT_SHIFT: f32 = -50.0;
/// The ready-made box's typing speed, in letters a second.
pub const TYPING: f32 = 40.0;
/// The colour a locked choice's words are greyed to: no words of a
/// language of their own, so every game's players read it alike.
pub const LOCKED_COLOUR: &str = "#7a7a7a";
/// A locked choice's colour while the keys are on it: the focus's,
/// dimmed.
pub const LOCKED_FOCUS_COLOUR: &str = "#8a7840";
/// The colour markup around the choice the keys are on.
pub const FOCUS_COLOUR: &str = "#f2c94c";

/// The part `part` of the box, as screens' paths have it: `Dialogue.Words`.
pub fn path(part: &str) -> String {
    format!("{SCREEN}.{part}")
}

/// The ready-made box, made for a game picture of any size: it spans the
/// bottom, whatever the width.
pub fn ready_made() -> Screen {
    let text = |name: &str, size: f32, colour: [f32; 4], fit: Fit, typing: f32| Element {
        parent: Some(BOX.to_string()),
        ..Element {
            shows: Shows::Text {
                words: String::new(),
                text_size: size,
                colour,
                font: String::new(),
                fit,
                align: Align::Left,
                typing,
                typing_sound: String::new(),
                curve: 0.0,
            },
            ..Element::text(name)
        }
    };
    let panel = Element {
        pin: Pin::Bottom,
        offset: [0.0, 6.0],
        size: [-12.0, 58.0],
        size_share: [1.0, 0.0],
        ..Element::panel(BOX)
    };
    let portrait = Element {
        parent: Some(BOX.to_string()),
        pin: Pin::Left,
        offset: [7.0, 0.0],
        size: [44.0, 44.0],
        ..Element::picture(PORTRAIT)
    };
    let name = Element {
        offset: [58.0, 5.0],
        ..text(NAME, 9.0, [0.95, 0.79, 0.3, 1.0], Fit::OneLine, 0.0)
    };
    let words = Element {
        offset: [58.0, 17.0],
        size: [-66.0, 36.0],
        size_share: [1.0, 0.0],
        ..text(WORDS, 9.0, [1.0, 1.0, 1.0, 1.0], Fit::Shrink, TYPING)
    };
    let choices = Element {
        pin: Pin::BottomRight,
        offset: [6.0, 68.0],
        size: [150.0, 64.0],
        ..Element::list(CHOICES)
    };
    let mut choice = Element {
        parent: Some(CHOICES.to_string()),
        size: [150.0, 14.0],
        offset: [0.0, 0.0],
        ..Element::button("Choice")
    };
    if let Shows::Button {
        words,
        text_size,
        heard,
        ..
    } = &mut choice.shows
    {
        *words = "{item}".to_string();
        *text_size = 8.0;
        *heard = CHOSE.to_string();
    }
    Screen {
        design: None,
        stays: false,
        keys: crate::screens::Keys::WhileHeld,
        style: Default::default(),
        steps: false,
        player: Default::default(),
        elements: vec![panel, portrait, name, words, choices, choice],
    }
}

/// The screens to play with: `own`, with the ready-made box added unless
/// the project made its own.
pub fn with_box(own: &[(String, Screen)]) -> Vec<(String, Screen)> {
    let mut all = own.to_vec();
    if !all.iter().any(|(name, _)| name == SCREEN) {
        all.push((SCREEN.to_string(), ready_made()));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ready_made_box_reads_back_and_is_added_once() {
        let made = ready_made();
        assert_eq!(
            crate::screens::read(&crate::screens::write(&made)).unwrap(),
            made
        );
        let names: Vec<&str> = made.elements.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, [BOX, PORTRAIT, NAME, WORDS, CHOICES, "Choice"]);
        assert_eq!(with_box(&[]).len(), 1);
        // A project's own box is used in its place.
        let own = vec![(SCREEN.to_string(), Screen::default())];
        assert_eq!(with_box(&own), own);
    }

    #[test]
    fn the_box_spans_the_bottom_of_any_picture() {
        let made = ready_made();
        for resolution in [[320, 180], [640, 360], [1920, 1080]] {
            let [w, h] = resolution.map(|v| v as f32);
            let rect = made.elements[0].place_in([0.0, 0.0, w, h], [0.0, 0.0]);
            assert_eq!(rect, [6.0, h - 64.0, w - 12.0, 58.0]);
        }
    }
}
