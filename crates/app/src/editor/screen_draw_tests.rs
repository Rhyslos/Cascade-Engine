//! Tests of where a screen goes on the game's picture.

use super::*;
use crate::ui::test_window::Window;
use game::screens::Sizes;

fn frame(rect: [f32; 2], seen: [u32; 2]) -> Frame {
    Frame {
        rect: Rect::from_min_size(pos2(10.0, 20.0), rect.into()),
        resolution: [320, 180],
        seen,
        dots: 1.0,
        sizes: Sizes::default(),
    }
}

/// An empty screen made on `design`.
fn made(design: Option<[u32; 2]>) -> Screen {
    Screen {
        design,
        ..Screen::default()
    }
}

#[test]
fn a_player_s_size_grows_a_screen_and_keeps_its_edges() {
    let mut on = frame([640.0, 360.0], [320, 180]);
    on.sizes.screen = 1.25;
    let ground = on.ground(&made(None));
    assert_eq!((ground.scale, ground.size), (2.5, [256.0, 144.0]));
    // No further than the screen lets them.
    on.sizes.screen = 3.0;
    assert_eq!(on.ground(&made(None)), ground);
    // In whole steps of the window's own pixels, two to a point here.
    on.dots = 2.0;
    let steps = Screen {
        steps: true,
        ..made(Some([300, 180]))
    };
    let ground = on.ground(&steps);
    assert_eq!((ground.scale, ground.size), (2.5, [240.0, 144.0]));
    on.dots = 1.0;
    assert_eq!(on.ground(&steps).scale, 2.0);
}

#[test]
fn a_screen_covers_the_game_s_own_picture() {
    let ground = frame([640.0, 360.0], [320, 180]).ground(&made(None));
    assert_eq!(ground.origin, pos2(10.0, 20.0));
    assert_eq!((ground.scale, ground.size), (2.0, [320.0, 180.0]));
    // Its own design size, scaled to it.
    let ground = frame([640.0, 360.0], [320, 180]).ground(&made(Some([1280, 720])));
    assert_eq!((ground.scale, ground.size), (0.5, [1280.0, 720.0]));
}

#[test]
fn a_window_showing_more_takes_the_screen_to_its_edges() {
    // Wider than the game: as big as before, out to both sides.
    let ground = frame([800.0, 360.0], [400, 180]).ground(&made(None));
    assert_eq!(ground.origin, pos2(10.0, 20.0));
    assert_eq!((ground.scale, ground.size), (2.0, [400.0, 180.0]));
    // On its own design size too, and down as well as across.
    let ground = frame([640.0, 480.0], [320, 240]).ground(&made(Some([640, 360])));
    assert_eq!((ground.scale, ground.size), (1.0, [640.0, 480.0]));
}

#[test]
fn a_stretched_picture_keeps_the_screen_s_shape_in_its_middle() {
    let ground = frame([960.0, 360.0], [320, 180]).ground(&made(None));
    assert_eq!((ground.scale, ground.origin), (2.0, pos2(170.0, 20.0)));
    assert_eq!(ground.size, [320.0, 180.0]);
}

/// A round button in the middle of a window's picture, 40 across, that
/// grows by half when it's pointed at.
fn round() -> Screen {
    let mut sun = Element::ellipse("Sun");
    sun.sends = "SunPicked".to_string();
    (sun.offset, sun.size) = ([100.0, 100.0], [40.0, 40.0]);
    sun.reacts.pointed = Some(screens::Reaction {
        colour: None,
        size: 1.5,
    });
    sun.reacts.takes = 0.0;
    Screen {
        design: Some([320, 180]),
        elements: vec![sun],
        ..Screen::default()
    }
}

#[test]
fn a_shape_is_clicked_on_itself_not_the_box_round_it_and_grows_when_pointed_at() {
    let mut window = Window::new();
    let screen = round();
    let frame = Frame {
        rect: Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 180.0)),
        resolution: [320, 180],
        seen: [320, 180],
        dots: 1.0,
        sizes: Sizes::default(),
    };
    let mut drawn = Vec::new();
    let mut draw_at = |at: egui::Pos2| {
        for _ in 0..3 {
            window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
                let values = Values::default();
                drawn = draw(ui, &frame, "Sky", &screen, &Pictures::new(), &values);
            });
        }
        (drawn[0].rect, on_screen("Sky", &screen, &drawn, at))
    };
    // The box's corner is off the sun.
    let (rect, on) = draw_at(pos2(102.0, 102.0));
    assert_eq!((rect.width(), on), (40.0, None));
    let (rect, on) = draw_at(pos2(120.0, 120.0));
    assert_eq!(rect.width(), 60.0);
    let on = on.unwrap();
    assert_eq!(on.button, Some(("SunPicked".into(), "Sun".into())));
}

#[test]
fn a_part_that_shrinks_when_pointed_at_stays_under_the_mouse() {
    let mut screen = round();
    screen.elements[0].reacts.pointed = Some(screens::Reaction {
        colour: None,
        size: 0.5,
    });
    let frame = Frame {
        rect: Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 180.0)),
        resolution: [320, 180],
        seen: [320, 180],
        dots: 1.0,
        sizes: Sizes::default(),
    };
    let mut window = Window::new();
    // On it as made, but off it at half the size: still on it, every frame.
    let at = pos2(120.0, 103.0);
    for n in 0..6 {
        window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
            let values = Values::default();
            let drawn = draw(ui, &frame, "Sky", &screen, &Pictures::new(), &values);
            assert!(on_screen("Sky", &screen, &drawn, at).is_some(), "frame {n}");
        });
    }
}

#[test]
fn a_button_is_as_tall_as_the_words_a_player_wants_bigger() {
    let mut go = Element::button("Go");
    (go.offset, go.size) = ([10.0, 10.0], [90.0, 16.0]);
    let mut window = Window::new();
    let mut tall = |words: &str, text: f32| {
        let mut go = go.clone();
        if let screens::Shows::Button {
            words: its,
            text_size,
            ..
        } = &mut go.shows
        {
            (*its, *text_size) = (words.to_string(), 12.0);
        }
        let screen = Screen {
            design: Some([320, 180]),
            elements: vec![go],
            ..Screen::default()
        };
        let frame = Frame {
            rect: Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 180.0)),
            resolution: [320, 180],
            seen: [320, 180],
            dots: 1.0,
            sizes: Sizes {
                text,
                ..Sizes::default()
            },
        };
        let mut tall = 0.0;
        window.frame(Vec::new(), |ui| {
            let values = Values::default();
            let drawn = draw(ui, &frame, "Shop", &screen, &Pictures::new(), &values);
            tall = drawn[0].rect.height();
        });
        tall
    };
    // As made, whatever they are: too many are drawn smaller.
    assert_eq!(tall("Turnip", 1.0), 16.0);
    assert_eq!(tall("Some very fresh eggs from the hens", 1.0), 16.0);
    let one = tall("Turnip", 1.5);
    assert!((20.0..30.0).contains(&one), "{one}");
    let more = tall("Very fresh egg from here", 1.5);
    assert!(more > one * 1.6, "{more} on more lines than {one}");
    // A long word is made to fit rather than broken, and a picture alone
    // stays as made.
    assert!(tall("Strawberryjampancakes", 1.5) < one + 1.0);
    assert_eq!(tall("[icon=Items.Egg]", 1.5), 16.0);
}

#[test]
fn a_text_box_is_pressed_as_one_and_shows_its_caret_only_while_typed_in() {
    let screen = Screen {
        design: Some([320, 180]),
        elements: vec![Element::text_box("Name")],
        ..Screen::default()
    };
    let frame = Frame {
        rect: Rect::from_min_size(egui::Pos2::ZERO, vec2(320.0, 180.0)),
        resolution: [320, 180],
        seen: [320, 180],
        dots: 1.0,
        sizes: Sizes::default(),
    };
    let mut window = Window::new();
    let mut state = game::bridge::ScreenState::default();
    // Far longer than the box, and with what'd be markup elsewhere.
    let words = "[b]".to_string() + &"wide words ".repeat(12);
    state.texts.insert("Title.Name".into(), words.clone());
    for typing in [false, true] {
        state.typing_in = typing.then(|| game::bridge::TypingIn {
            part: "Title.Name".into(),
            caret: words.chars().count(),
        });
        window.frame(Vec::new(), |ui| {
            let fonts = crate::editor::screen_fonts::ScreenFonts::default();
            let values = Values::of(&state, &fonts);
            let drawn = draw(ui, &frame, "Title", &screen, &Pictures::new(), &values);
            let middle = drawn[0].rect.center();
            let on = on_screen("Title", &screen, &drawn, middle).unwrap();
            let (heard, _) = on.button.unwrap();
            assert_eq!(game::typing::box_pressed(&heard), Some("Title.Name"));
            let ime = ui.output(|o| o.ime);
            assert_eq!(ime.is_some(), typing);
            if let Some(ime) = ime {
                let at = ime.cursor_rect;
                assert!(drawn[0].rect.contains_rect(at), "{at:?} stays inside");
            }
        });
    }
}
