//! The keyboard on the screen a player without one types on, with a gamepad
//! or the mouse: a screen of its own, in the text box's colours, with the
//! letters of the player's language.

use crate::screens::{Align, Element, ForPlayer, Keys, Pin, Screen, Shows};

/// Its name among the screens shown: none of the game's own can have it.
pub const SCREEN: &str = "On-screen keyboard";
/// Its list of letters, and what turns capitals on and off.
pub const LETTERS: &str = "Letters";
/// The key that turns capitals on and off.
pub const SHIFT: &str = "Shift";

/// How many letters a row has.
const ACROSS: usize = 10;
/// How tall a key is, of the screen's height, and of its width at most.
const TALL: f32 = 0.078;
const WIDE: f32 = 1.0 / 11.5;

/// One of its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A letter, by its place in [`letters`].
    Letter(usize),
    /// Capitals on or off.
    Shift,
    /// A space.
    Space,
    /// Takes away the letter before the caret.
    Back,
    /// Keeps the words.
    Done,
}

/// What each key but the letters is called and heard as.
const OTHERS: [(&str, &str, Key); 4] = [
    (SHIFT, "key shift", Key::Shift),
    ("Space", "key space", Key::Space),
    ("Back", "key back", Key::Back),
    ("Done", "key done", Key::Done),
];
const A_LETTER: &str = "key letter";

/// The key pressed, if a press `heard` so, on a list's `item`, is one's.
pub fn key_pressed(heard: &str, item: usize) -> Option<Key> {
    if heard == A_LETTER {
        return Some(Key::Letter(item));
    }
    let found = OTHERS.iter().find(|(_, its, _)| *its == heard);
    found.map(|(_, _, key)| *key)
}

/// What a language adds: its codes, its own letters, and what its keyboard
/// calls a space and being done.
type Language = (
    &'static [&'static str],
    &'static str,
    &'static str,
    &'static str,
);

const LANGUAGES: [Language; 16] = [
    (&["nb", "nn", "no"], "åøæ", "Mellomrom", "Ferdig"),
    (&["da"], "åøæ", "Mellemrum", "Færdig"),
    (&["sv"], "åäö", "Mellanslag", "Klar"),
    (&["fi"], "åäö", "Välilyönti", "Valmis"),
    (&["is"], "áðéíóúýþæö", "Bil", "Búið"),
    (&["de"], "äöüß", "Leerzeichen", "Fertig"),
    (&["nl"], "éëï", "Spatie", "Klaar"),
    (&["fr"], "éèêëàâçîôù", "Espace", "OK"),
    (&["es"], "ñáéíóúü", "Espacio", "Listo"),
    (&["pt"], "ãõáâàçéêíóôú", "Espaço", "Pronto"),
    (&["it"], "àèéìòù", "Spazio", "Fatto"),
    (&["pl"], "ąćęłńóśźż", "Spacja", "Gotowe"),
    (&["cs", "sk"], "áäčďéěíĺľňóôŕřšťúůýž", "Mezera", "Hotovo"),
    (&["hu"], "áéíóöőúüű", "Szóköz", "Kész"),
    (&["ro"], "ăâîșț", "Spațiu", "Gata"),
    (&["tr"], "çğıöşü", "Boşluk", "Tamam"),
];

/// What the language `code` (`nb`, `pt-BR`) adds, if it's known.
fn language(code: &str) -> Option<&'static Language> {
    let code = code.split(['-', '_']).next()?.to_lowercase();
    LANGUAGES
        .iter()
        .find(|(codes, ..)| codes.contains(&code.as_str()))
}

/// The letters on it for the player's language, by its code, ten a row.
pub fn letters(code: &str) -> Vec<char> {
    let own: Vec<char> = language(code).map_or(Vec::new(), |(_, own, ..)| own.chars().collect());
    // A few fit after the others; more have rows of their own.
    let fits = own.len() <= 3;
    let mut ends = own
        .iter()
        .copied()
        .filter(|_| fits)
        .chain(['-', '\'', '.', ',']);
    let mut all: Vec<char> = "1234567890qwertyuiopasdfghjkl".chars().collect();
    all.extend(ends.next());
    all.extend("zxcvbnm".chars());
    all.extend(ends.take(3));
    all.extend(own.into_iter().filter(|_| !fits));
    all
}

fn mix(a: [f32; 4], b: [f32; 4], share: f32) -> [f32; 4] {
    [0, 1, 2, 3].map(|n| a[n] + (b[n] - a[n]) * share)
}

/// The keyboard for the text box `typed_in` on `screen`, whose size is
/// `design`: along the bottom of it, or the top (`above`), with the letters
/// for the language `code`.
pub fn made(
    screen: &Screen,
    typed_in: &Element,
    design: [f32; 2],
    above: bool,
    code: &str,
) -> Option<Screen> {
    let Shows::TextBox {
        colour,
        font,
        fill,
        edge,
        typed_edge,
        edge_width,
        corners,
        ..
    } = &typed_in.shows
    else {
        return None;
    };
    let solid = |c: [f32; 4]| [c[0], c[1], c[2], 1.0];
    let key = (design[1] * TALL).min(design[0] * WIDE).floor().max(4.0);
    let gap = (key / 9.0).round().max(1.0);
    let pad = (key / 3.0).round();
    let step = key + gap;
    let rows = letters(code).len().div_ceil(ACROSS) as f32;
    let across = ACROSS as f32 * step - gap;
    let panel = Element {
        pin: if above { Pin::Top } else { Pin::Bottom },
        offset: [0.0, pad],
        size: [across + 2.0 * pad, (rows + 1.0) * step - gap + 2.0 * pad],
        shows: Shows::Panel {
            fill: solid(mix(*fill, *colour, 0.2)),
            edge: *edge,
            edge_width: edge_width.max(1.0),
            corners: corners * 1.5,
        },
        ..Element::panel("Keys")
    };
    let inside = |at: [f32; 2], size: [f32; 2], element: Element| Element {
        parent: Some("Keys".to_string()),
        pin: Pin::TopLeft,
        offset: at.map(|v| v + pad),
        size,
        ..element
    };
    let mut list = inside(
        [0.0; 2],
        [across, rows * step - gap],
        Element::list(LETTERS),
    );
    if let Shows::List { gap: its, grid, .. } = &mut list.shows {
        (*its, *grid) = (gap, true);
    }
    let button = |name: &str, words: &str, heard: &str, share: f32| {
        let mut made = Element::button(name);
        made.shows = Shows::Button {
            words: words.to_string(),
            text_size: key * share,
            colour: solid(*colour),
            font: font.clone(),
            fill: solid(*fill),
            pointed: solid(mix(*fill, *typed_edge, 0.45)),
            corners: *corners,
            heard: heard.to_string(),
            align: Align::Middle,
        };
        made
    };
    let letter = Element {
        parent: Some(LETTERS.to_string()),
        offset: [0.0; 2],
        size: [key; 2],
        ..button("Letter", "{item}", A_LETTER, 0.55)
    };
    let (space, done) = language(code).map_or(("Space", "Done"), |(.., space, done)| (space, done));
    let mut elements = vec![panel, list, letter];
    let mut at = 0.0;
    let words = ["ABC", space, "⌫", done];
    for (((name, heard, _), words), keys) in OTHERS.iter().zip(words).zip([2.0, 4.0, 2.0, 2.0]) {
        let size = [keys * step - gap, key];
        elements.push(inside(
            [at, rows * step],
            size,
            button(name, words, heard, 0.45),
        ));
        at += keys * step;
    }
    Some(Screen {
        elements,
        keys: Keys::Always,
        stays: true,
        // Its keys are as big as there's room for.
        player: ForPlayer {
            text: [1.0, 1.0],
            ..screen.player
        },
        ..screen.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_all_its_letters_once_in_even_rows() {
        let plain = letters("en");
        assert_eq!(plain.len(), 40);
        assert_eq!(plain, letters(""));
        let norwegian = letters("nb-NO");
        assert_eq!(norwegian.len(), 40);
        assert_eq!(
            norwegian[29..],
            ['å', 'z', 'x', 'c', 'v', 'b', 'n', 'm', 'ø', 'æ', '-']
        );
        for (codes, own, ..) in LANGUAGES {
            let all = letters(codes[0]);
            let mut once = all.clone();
            once.sort_unstable();
            once.dedup();
            assert_eq!(once.len(), all.len(), "{codes:?}");
            assert!(own.chars().all(|c| all.contains(&c)), "{codes:?}");
            assert!(
                "abcdefghijklmnopqrstuvwxyz"
                    .chars()
                    .all(|c| all.contains(&c))
            );
        }
    }

    #[test]
    fn it_fits_any_screen_and_its_keys_are_told_apart() {
        let typed_in = Element::text_box("Name");
        for design in [[320.0, 180.0], [1920.0, 1080.0], [180.0, 320.0]] {
            for code in ["en", "cs"] {
                let made = made(&Screen::default(), &typed_in, design, false, code).unwrap();
                let [w, h] = made.elements[0].size;
                assert!(
                    w < design[0] && h < design[1] * 0.75,
                    "{w} {h} on {design:?}"
                );
                let heard: Vec<Option<Key>> = made
                    .elements
                    .iter()
                    .filter_map(|e| Some(key_pressed(e.heard()?, 7)))
                    .collect();
                let keys = [Key::Letter(7), Key::Shift, Key::Space, Key::Back, Key::Done];
                assert_eq!(heard, keys.map(Some));
            }
        }
        assert!(
            made(
                &Screen::default(),
                &Element::button("Go"),
                [9.0; 2],
                true,
                ""
            )
            .is_none()
        );
        assert_eq!(key_pressed("BuyPressed", 0), None);
    }
}
