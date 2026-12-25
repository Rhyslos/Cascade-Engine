//! The Screen page's Properties: the picked part's settings, or the whole
//! screen's while none is picked.

use super::look_card::{chosen_piece, piece_names};
use super::screen_elements::{Act, act_on, element_menu, holds, holds_part};
use super::screen_page::{Focus, OpenScreen};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::colour;
use crate::ui::widgets;
use eframe::egui::Ui;
use game::screens::{self, Pin, Shows};

/// The font row: the editor's own, or one of the project's `fonts` (a font
/// that's gone still shown, by name, until another is picked).
pub(super) fn font_row(ui: &mut Ui, font: &mut String, fonts: &[String]) {
    fields::row(ui, "Font", |ui| {
        let mut names: Vec<String> = vec!["The editor's own".to_string()];
        names.extend(fonts.iter().cloned());
        if !font.is_empty() && !fonts.contains(font) {
            names.push(format!("{font} (missing)"));
        }
        let mut chosen = if font.is_empty() {
            0
        } else {
            fonts
                .iter()
                .position(|f| f == font)
                .map_or(names.len() - 1, |n| n + 1)
        };
        let words: Vec<&str> = names.iter().map(String::as_str).collect();
        if fields::dropdown(ui, "Font", &mut chosen, &words, f32::INFINITY) {
            match chosen {
                0 => font.clear(),
                n if n <= fonts.len() => *font = fonts[n - 1].clone(),
                _ => {}
            }
        }
    });
    if fonts.is_empty() {
        fields::tip_line(
            ui,
            "Put a .ttf or .otf file in the project to use its font.",
        );
    }
}

/// A share of the parent across and down, shown and typed as percentages.
pub(super) fn share_row(ui: &mut Ui, label: &str, share: &mut [f32; 2]) {
    let most = f64::from(screens::FURTHEST_SHARE) * 100.0;
    let number = Number::whole(-most, most).unit(" %");
    fields::row(ui, label, |ui| {
        let width = fields::share_of(ui, 2);
        for (n, axis) in [(0, Axis::X), (1, Axis::Y)] {
            let mut percent = (share[n] * 100.0).round();
            if fields::number_box(ui, label, &mut percent, &number.clone().on(axis), width)
                .changed()
            {
                share[n] = percent / 100.0;
            }
        }
    });
}

/// The screen's own card, while no part is picked: its design size.
pub(super) fn design_card(ui: &mut Ui, page: &mut OpenScreen) {
    fields::card(ui, "Screen", |ui| {
        let mut own = page.screen.design.is_some();
        if fields::checkbox_row(ui, "Own design size", &mut own).changed() {
            page.screen.design = own.then_some([640, 360]);
        }
        if let Some(design) = &mut page.screen.design {
            let number = Number::whole(f64::from(screens::DESIGN.0), f64::from(screens::DESIGN.1))
                .unit(" px");
            fields::row(ui, "Design size", |ui| {
                let width = fields::share_of(ui, 2);
                fields::number_box(
                    ui,
                    "Design width",
                    &mut design[0],
                    &number.clone().on(Axis::W),
                    width,
                );
                fields::number_box(
                    ui,
                    "Design height",
                    &mut design[1],
                    &number.clone().on(Axis::H),
                    width,
                );
            });
            fields::tip_line(
                ui,
                "Laid out on this size and scaled to fit the game's picture.",
            );
        } else {
            fields::tip_line(ui, "Laid out on the game's picture, pixel for pixel.");
        }
        fields::checkbox_row(ui, "Stays when the level changes", &mut page.screen.stays);
        fields::tip_line(
            ui,
            if page.screen.stays {
                "Stays shown in the next level, as a HUD does, until code hides it."
            } else {
                "Hidden when the game goes to another level, whoever showed it."
            },
        );
        fields::checkbox_row(ui, "Keys work while the game runs", &mut page.screen.keys);
        fields::tip_line(
            ui,
            "Move goes between its buttons and Accept (or Jump) presses one, by keys or gamepad. While the game is held still, as by a pause menu, they always do. Tick this for a title screen.",
        );
    });
}

/// The picked element's card: its name, Pinned to, Offset, Size, and what
/// it shows; its ⋯ menu removes it.
pub(super) fn settings_card(
    ui: &mut Ui,
    page: &mut OpenScreen,
    pictures: &[(String, String)],
    pieces: &[String],
    fonts: &[String],
    sounds: &[String],
) {
    let Some(at) = page.picked.filter(|at| *at < page.screen.elements.len()) else {
        design_card(ui, page);
        widgets::sentence(
            ui,
            "Pick a part in the list or on the picture, or add one with the + over the list. A new part goes in the panel, list or pop-up picked.",
        );
        return;
    };
    // The parts it can sit in: a panel, list or pop-up that isn't it or
    // in it.
    let holders: Vec<String> = page
        .screen
        .elements
        .iter()
        .enumerate()
        .filter(|(h, e)| holds(e) && !holds_part(&page.screen, at, *h))
        .map(|(_, e)| e.name.clone())
        .collect();
    let popup = matches!(page.screen.elements[at].shows, Shows::Popup { .. });
    let names: Vec<String> = page
        .screen
        .elements
        .iter()
        .map(|e| e.name.clone())
        .collect();
    let focus = page.focus.take();
    let element = &mut page.screen.elements[at];
    let mut acted = None;
    let title = element.name.clone();
    let mut renamed = None;
    fields::card_with_menu(
        ui,
        &title,
        |ui| acted = element_menu(ui),
        |ui| {
            let (mut typed, mut why) = page.typed.take().unwrap_or_else(|| (title.clone(), None));
            let done = fields::row(ui, "Name", |ui| {
                let field =
                    fields::text_box(ui, "Element's name", &mut typed, "Gold", f32::INFINITY);
                if focus == Some(Focus::Name) {
                    field.request_focus();
                }
                if field.changed() {
                    let wanted = typed.trim();
                    why = if wanted == title {
                        None
                    } else if names.iter().any(|n| n == wanted) {
                        Some(format!("There's an element called {wanted} already."))
                    } else if !game::bridge::usable_action(wanted) {
                        Some("Use letters, digits and _, starting with a letter.".to_string())
                    } else {
                        None
                    };
                }
                field.lost_focus()
            });
            if let Some(why) = &why {
                fields::tip_line_in(ui, why, colour::ERROR_TEXT);
            }
            if done {
                if why.is_none() && typed.trim() != title {
                    renamed = Some(typed.trim().to_string());
                }
            } else {
                page.typed = Some((typed, why));
            }
            if !popup {
                fields::row(ui, "Sits in", |ui| {
                    let mut words = vec!["The screen".to_string()];
                    words.extend(holders.iter().cloned());
                    let mut chosen = element
                        .parent
                        .as_ref()
                        .and_then(|p| holders.iter().position(|h| h == p))
                        .map_or(0, |n| n + 1);
                    let words: Vec<&str> = words.iter().map(String::as_str).collect();
                    if fields::dropdown(ui, "Sits in", &mut chosen, &words, f32::INFINITY) {
                        element.parent = chosen.checked_sub(1).map(|n| holders[n].clone());
                    }
                });
            }
            fields::row(ui, "Pinned to", |ui| {
                let mut chosen = Pin::ALL.iter().position(|p| *p == element.pin).unwrap_or(0);
                let words = Pin::ALL.map(Pin::name);
                if fields::dropdown(ui, "Pinned to", &mut chosen, &words, f32::INFINITY) {
                    element.pin = Pin::ALL[chosen];
                }
            });
            let pixels = Number::whole(-f64::from(screens::FURTHEST), f64::from(screens::FURTHEST))
                .unit(" px");
            fields::row(ui, "Offset", |ui| {
                let width = fields::share_of(ui, 2);
                fields::number_box(
                    ui,
                    "Offset across",
                    &mut element.offset[0],
                    &pixels.clone().on(Axis::X),
                    width,
                );
                fields::number_box(
                    ui,
                    "Offset down",
                    &mut element.offset[1],
                    &pixels.clone().on(Axis::Y),
                    width,
                );
            });
            share_row(ui, "Offset share", &mut element.offset_share);
            // A text on one line sizes itself; fitted, its box is its size.
            if !matches!(
                element.shows,
                Shows::Text {
                    fit: screens::Fit::OneLine,
                    ..
                }
            ) {
                // A size less than nothing only means something with a
                // share: all the parent less some pixels fills the rest.
                let least = if element.size_share == [0.0, 0.0] {
                    1.0
                } else {
                    -f64::from(screens::FURTHEST)
                };
                let sized = Number::whole(least, f64::from(screens::FURTHEST)).unit(" px");
                fields::row(ui, "Size", |ui| {
                    let width = fields::share_of(ui, 2);
                    fields::number_box(
                        ui,
                        "Width",
                        &mut element.size[0],
                        &sized.clone().on(Axis::W),
                        width,
                    );
                    fields::number_box(
                        ui,
                        "Height",
                        &mut element.size[1],
                        &sized.clone().on(Axis::H),
                        width,
                    );
                });
                share_row(ui, "Size share", &mut element.size_share);
                fields::tip_line(
                    ui,
                    "Shares are of the part it sits in: 100 % and −16 px fills it but for 8 px each side.",
                );
            }
            if !popup {
                fields::checkbox_row(ui, "Starts hidden", &mut element.hidden);
            }
            match &mut element.shows {
                Shows::Text {
                    words,
                    text_size,
                    colour: tint,
                    font,
                    fit,
                    align,
                    typing,
                    typing_sound,
                } => {
                    fields::row(ui, "Words", |ui| {
                        let field = fields::text_box(
                            ui,
                            "Words",
                            words,
                            "Gold {Score.coins}",
                            f32::INFINITY,
                        );
                        if focus == Some(Focus::Words) {
                            field.request_focus();
                        }
                    });
                    fields::tip_line(
                        ui,
                        "{Score.coins} shows a single module's field, as Cas text does. [b]bold[/b] and [colour=#e05050]red[/colour] change how words look.",
                    );
                    font_row(ui, font, fonts);
                    fields::row(ui, "To fit", |ui| {
                        let mut chosen =
                            screens::Fit::ALL.iter().position(|f| f == fit).unwrap_or(0);
                        let words = screens::Fit::ALL.map(screens::Fit::name);
                        if fields::dropdown(ui, "To fit", &mut chosen, &words, f32::INFINITY) {
                            *fit = screens::Fit::ALL[chosen];
                        }
                    });
                    if *fit != screens::Fit::OneLine {
                        fields::tip_line(ui, "Fits the box its Size sets.");
                    }
                    fields::row(ui, "Line up", |ui| {
                        let mut chosen = screens::Align::ALL
                            .iter()
                            .position(|a| a == align)
                            .unwrap_or(0);
                        let words = screens::Align::ALL.map(screens::Align::name);
                        if fields::dropdown(ui, "Line up", &mut chosen, &words, f32::INFINITY) {
                            *align = screens::Align::ALL[chosen];
                        }
                    });
                    fields::row(ui, "Typing", |ui| {
                        let speed = Number::whole(0.0, f64::from(screens::FASTEST_TYPING))
                            .unit(" letters/s");
                        fields::number_box(ui, "Typing speed", typing, &speed, f32::INFINITY);
                    });
                    if *typing > 0.0 {
                        fields::row(ui, "Typing sound", |ui| {
                            let mut names = vec!["None".to_string()];
                            names.extend(sounds.iter().cloned());
                            if !typing_sound.is_empty() && !sounds.contains(typing_sound) {
                                names.push(format!("{typing_sound} (missing)"));
                            }
                            let mut chosen = if typing_sound.is_empty() {
                                0
                            } else {
                                sounds
                                    .iter()
                                    .position(|n| n == typing_sound)
                                    .map_or(names.len() - 1, |n| n + 1)
                            };
                            let words: Vec<&str> = names.iter().map(String::as_str).collect();
                            if fields::dropdown(
                                ui,
                                "Typing sound",
                                &mut chosen,
                                &words,
                                f32::INFINITY,
                            ) {
                                match chosen {
                                    0 => typing_sound.clear(),
                                    n if n <= sounds.len() => *typing_sound = sounds[n - 1].clone(),
                                    _ => {}
                                }
                            }
                        });
                    }
                    fields::tip_line(
                        ui,
                        "Types out while the game runs, again whenever its words change: 0 shows them at once. Game code hears TypingFinished.",
                    );
                    fields::row(ui, "Text size", |ui| {
                        let number = Number::whole(
                            f64::from(screens::TEXT_SIZE.0),
                            f64::from(screens::TEXT_SIZE.1),
                        )
                        .unit(" px");
                        fields::number_box(ui, "Text size", text_size, &number, f32::INFINITY);
                    });
                    fields::row(ui, "Colour", |ui| {
                        fields::colour_box(ui, "Text colour", tint, false);
                    });
                }
                Shows::Picture { picture, piece } => {
                    fields::row(ui, "Picture", |ui| {
                        let mut chosen = pictures
                            .iter()
                            .position(|(key, _)| key == picture)
                            .unwrap_or(0);
                        let words: Vec<&str> =
                            pictures.iter().map(|(_, name)| name.as_str()).collect();
                        if fields::dropdown(ui, "Picture", &mut chosen, &words, f32::INFINITY)
                            && let Some((key, _)) = pictures.get(chosen)
                        {
                            *picture = if key == game::world::NO_PICTURE {
                                String::new()
                            } else {
                                key.clone()
                            };
                            *piece = None;
                        }
                    });
                    if !pieces.is_empty() || piece.is_some() {
                        fields::row(ui, "Piece", |ui| {
                            let (names, mut chosen) = piece_names(pieces, piece.as_deref());
                            if fields::dropdown(ui, "Piece", &mut chosen, &names, f32::INFINITY)
                                && let Some(now) = chosen_piece(pieces, piece.as_deref(), chosen)
                            {
                                *piece = now;
                            }
                        });
                    }
                }
                Shows::Bar {
                    value,
                    most,
                    fill,
                    back,
                } => {
                    fields::row(ui, "Value", |ui| {
                        fields::text_box(ui, "Bar's value", value, "Player.hp", f32::INFINITY);
                    });
                    fields::row(ui, "Most", |ui| {
                        fields::text_box(ui, "Bar's most", most, "Player.maxHp", f32::INFINITY);
                    });
                    fields::tip_line(
                        ui,
                        "Cas numbers, read every tick: a single module's field, or a number. Empty for a bar code sets.",
                    );
                    fields::row(ui, "Filled", |ui| {
                        fields::colour_box(ui, "Bar's filled colour", fill, false);
                    });
                    fields::row(ui, "Empty", |ui| {
                        fields::colour_box(ui, "Bar's empty colour", back, false);
                    });
                }
                Shows::Panel {
                    fill,
                    edge,
                    edge_width,
                    corners,
                }
                | Shows::Popup {
                    fill,
                    edge,
                    edge_width,
                    corners,
                } => {
                    let pixels = Number::whole(0.0, 64.0).unit(" px");
                    fields::row(ui, "Fill", |ui| {
                        fields::colour_box(ui, "Fill", fill, false);
                    });
                    fields::row(ui, "Edge", |ui| {
                        fields::colour_box(ui, "Edge colour", edge, false);
                    });
                    fields::row(ui, "Edge width", |ui| {
                        fields::number_box(ui, "Edge width", edge_width, &pixels, f32::INFINITY);
                    });
                    fields::row(ui, "Corners", |ui| {
                        fields::number_box(ui, "Corners", corners, &pixels, f32::INFINITY);
                    });
                }
                Shows::Button {
                    words,
                    text_size,
                    colour: tint,
                    font,
                    fill,
                    pointed,
                    corners,
                    heard,
                } => {
                    fields::row(ui, "Words", |ui| {
                        let field = fields::text_box(ui, "Words", words, "Buy", f32::INFINITY);
                        if focus == Some(Focus::Words) {
                            field.request_focus();
                        }
                    });
                    font_row(ui, font, fonts);
                    fields::row(ui, "Text size", |ui| {
                        let number = Number::whole(
                            f64::from(screens::TEXT_SIZE.0),
                            f64::from(screens::TEXT_SIZE.1),
                        )
                        .unit(" px");
                        fields::number_box(ui, "Text size", text_size, &number, f32::INFINITY);
                    });
                    fields::row(ui, "Words colour", |ui| {
                        fields::colour_box(ui, "Words colour", tint, false);
                    });
                    fields::row(ui, "Fill", |ui| {
                        fields::colour_box(ui, "Fill", fill, false);
                    });
                    fields::row(ui, "Pointed at", |ui| {
                        fields::colour_box(ui, "Fill when pointed at", pointed, false);
                    });
                    fields::row(ui, "Corners", |ui| {
                        let pixels = Number::whole(0.0, 64.0).unit(" px");
                        fields::number_box(ui, "Corners", corners, &pixels, f32::INFINITY);
                    });
                    fields::row(ui, "Pressed", |ui| {
                        fields::text_box(ui, "Game code hears", heard, "BuyPressed", f32::INFINITY);
                    });
                    fields::tip_line(ui, "Game code hears this name when the button is pressed.");
                }
                Shows::List { gap, across } => {
                    fields::row(ui, "Gap", |ui| {
                        let pixels = Number::whole(0.0, 200.0).unit(" px");
                        fields::number_box(ui, "Gap", gap, &pixels, f32::INFINITY);
                    });
                    fields::checkbox_row(ui, "Items go across", across);
                    fields::tip_line(
                        ui,
                        "The parts in a list repeat for each item game code gives it. {item} in their words shows the item.",
                    );
                }
            }
            let path = format!("ScreenPart.{}.{}", page.name, title);
            fields::tip_line(ui, &format!("In code: {path}"));
        },
    );
    if let Some(name) = renamed {
        // The parts in it keep sitting in it.
        for inner in &mut page.screen.elements {
            if inner.parent.as_deref() == Some(title.as_str()) {
                inner.parent = Some(name.clone());
            }
        }
        page.screen.elements[at].name = name;
    }
    if widgets::delete_pressed(ui) {
        acted = Some(Act::Delete);
    }
    if let Some(act) = acted {
        act_on(page, at, act);
    }
}
