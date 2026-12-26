//! The Screen page's Properties: the picked part's settings, or the whole
//! screen's while none is picked.

use super::look_card::{chosen_piece, piece_names};
use super::screen_draw::{box_of, draw_shape};
use super::screen_elements::{Act, act_on, element_menu, holds, holds_part};
use super::screen_looks::{Brush, words_shrunk};
use super::screen_page::{Focus, OpenScreen};
use super::screen_pen::{bend, remove_point};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Ui, vec2};
use game::code::Lists;
use game::screens::{self, Drawing, Element, Flow, ForPlayer, Keys, Pin, Reaction, Shows, Style};
use std::ops::RangeInclusive;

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

/// How the whole screen looks: a picture of each way to pick, and the picked
/// one's colour, reach and strength.
fn style_card(ui: &mut Ui, style: &mut Style) {
    const WAYS: [(Drawing, &str); 4] = [
        (Drawing::Plain, "Plain"),
        (Drawing::Outline, "Outline"),
        (Drawing::Glow, "Glow"),
        (Drawing::Pixel, "Pixel art"),
    ];
    fields::card(ui, "Look of the whole screen", |ui| {
        let wide = fields::share_of(ui, 2);
        for pair in WAYS.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = size::GAP;
                for (drawing, name) in pair {
                    let on = style.drawing == *drawing;
                    let own = if on { *style } else { Style::of(*drawing) };
                    if style_tile(ui, name, own, wide, on) && !on {
                        *style = own;
                    }
                }
            });
        }
        match style.drawing {
            Drawing::Plain => return,
            Drawing::Pixel => {
                fields::tip_line(
                    ui,
                    "Words and shapes drawn on the pixels of the screen's own size. Letters read best from 12 px up, or in a pixel font of the project's.",
                );
                return;
            }
            Drawing::Outline | Drawing::Glow => {}
        }
        fields::row(ui, "Colour", |ui| {
            fields::colour_box(ui, "Look's colour", &mut style.colour, false);
        });
        let most = f64::from(screens::FURTHEST_REACH);
        slid_row(ui, "Reach", &mut style.reach, 0.0..=24.0, 0.0..=most);
        if style.drawing == Drawing::Glow {
            slid_row(ui, "Strength", &mut style.strength, 0.0..=1.0, 0.0..=1.0);
        }
    });
}

/// A row with a slider over `usual`, and the number itself within `any`.
fn slid_row(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    usual: RangeInclusive<f64>,
    any: RangeInclusive<f64>,
) {
    let (low, far) = usual.into_inner();
    fields::row(ui, label, |ui| {
        ui.spacing_mut().item_spacing.x = size::GAP;
        let wide = (ui.available_width() - size::SLIDER_NUMBER_W - size::GAP).max(0.0);
        let mut now = f64::from(*value);
        ui.allocate_ui(vec2(wide, size::FIELD_H), |ui| {
            fields::slider(ui, label, &mut now, low, far);
        });
        // Steps of a tenth, a whole one where it goes far, or a hundredth
        // where all of it is 1.
        let step = match far {
            ..=1.0 => 100.0,
            ..50.0 => 10.0,
            _ => 1.0,
        };
        if now != f64::from(*value) {
            *value = ((now * step).round() / step) as f32;
        }
        let number = Number {
            speed: far / 200.0,
            range: any,
            ..Number::default()
        };
        fields::number_box(ui, label, value, &number, size::SLIDER_NUMBER_W);
    });
}

/// A small picture of words drawn in `style`, called `name`, lit while it's
/// the one `on`. Whether it was clicked.
fn style_tile(ui: &mut Ui, name: &str, style: Style, wide: f32, on: bool) -> bool {
    let wanted = vec2(wide, STYLE_H + size::MENU_ROW_H);
    let (spot, response) = ui.allocate_exact_size(wanted, egui::Sense::click());
    #[cfg(test)]
    crate::ui::test_window::note(&response, name);
    let tile = Rect::from_min_size(spot.min, vec2(wide, STYLE_H));
    widgets::tile_back(ui, tile, on, response.hovered());
    let painter = ui.painter().with_clip_rect(tile);
    // Twice as big as it's made, so its pixels show.
    let scale = 2.0;
    let shrunk = words_shrunk(&style, scale, ui.ctx().pixels_per_point());
    let font = text::regular(12.0 * scale / shrunk);
    let ink = colour::TEXT_EMPHASIS;
    let words = painter.layout_no_wrap("Aa".to_string(), font, ink);
    let brush = Brush {
        ctx: ui.ctx(),
        painter: &painter,
        style: Style {
            reach: style.reach.min(5.0),
            ..style
        },
        scale,
        origin: tile.min,
        fade: 1.0,
    };
    let at = tile.center() - words.size() * shrunk / 2.0;
    brush.words(&words, at, shrunk, ink);
    let under = Rect::from_min_max(egui::pos2(spot.left(), tile.bottom()), spot.max);
    let words_ink = if on {
        colour::TEXT_EMPHASIS
    } else {
        colour::TEXT_META
    };
    let middle = egui::Align2::CENTER_CENTER;
    widgets::words_cut(ui, under, middle, name, text::small(), words_ink);
    response.clicked()
}

/// How high a look's small picture is.
const STYLE_H: f32 = 54.0;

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
        fields::row(ui, "Fits by", |ui| {
            let ways = [(false, "Growing"), (true, "Whole steps")];
            widgets::segmented(ui, "Fits by", &mut page.screen.steps, &ways);
        });
        if page.screen.steps {
            fields::tip_line(
                ui,
                "Two, three or four times its size, never between, so pixel pictures stay even.",
            );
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
        fields::row(ui, "Keys", |ui| {
            let when = [
                (Keys::WhileHeld, "While held"),
                (Keys::Always, "Always"),
                (Keys::Never, "Never"),
            ];
            widgets::segmented(ui, "Keys", &mut page.screen.keys, &when);
        });
        fields::tip_line(
            ui,
            match page.screen.keys {
                Keys::WhileHeld => {
                    "By keys or gamepad, Move goes between its buttons and Accept (or Jump) presses one while the game is held still, as by a pause menu."
                }
                Keys::Always => {
                    "By keys or gamepad, Move goes between its buttons and Accept (or Jump) presses one while the game runs too, as on a title screen."
                }
                Keys::Never => {
                    "Only the mouse presses its buttons, as for a hotbar, so Accept can't press one by accident."
                }
            },
        );
    });
}

/// How small and how big a player may have the screen.
fn player_card(ui: &mut Ui, player: &mut ForPlayer) {
    fields::card(ui, "For the player", |ui| {
        size_range(ui, "Text size", &mut player.text);
        size_range(ui, "Screen size", &mut player.screen);
        fields::tip_line(
            ui,
            "What a player may change, once your settings menu calls Settings.setTextSize and Settings.setScreenSize. Try them with Text in the bar above.",
        );
    });
}

/// A row with the least and the most a size may be, in hundredths.
fn size_range(ui: &mut Ui, label: &str, range: &mut [f32; 2]) {
    let limits = [(screens::SIZES.0, 1.0), (1.0, screens::SIZES.1)];
    fields::row(ui, label, |ui| {
        let width = fields::share_of(ui, 2);
        for ((value, (low, high)), end) in range.iter_mut().zip(limits).zip(["least", "most"]) {
            let mut shown = (*value * 100.0).round();
            let [low, high] = [low, high].map(|v| f64::from(v) * 100.0);
            let number = Number::whole(low, high).unit(" %");
            let name = format!("{label}, {end}");
            if fields::number_box(ui, &name, &mut shown, &number, width).changed() {
                *value = shown / 100.0;
            }
        }
    });
}

/// The cards of the picked part: its name and what it sits in, where it is
/// and how big, how it looks, and what it has to do with the game.
pub(super) fn settings_card(
    ui: &mut Ui,
    page: &mut OpenScreen,
    pictures: &[(String, String)],
    pieces: &[String],
    fonts: &[String],
    sounds: &[String],
    lists: &Lists,
) {
    let Some(at) = page.picked.filter(|at| *at < page.screen.elements.len()) else {
        ui.spacing_mut().item_spacing.y = size::CARD_GAP;
        style_card(ui, &mut page.screen.style);
        design_card(ui, page);
        player_card(ui, &mut page.screen.player);
        widgets::sentence(
            ui,
            "Pick a part in the list or on the picture, or add one with the + over the list. A new part goes in the panel, list or pop-up picked.",
        );
        return;
    };
    ui.spacing_mut().item_spacing.y = size::CARD_GAP;
    if page.all_picked().len() > 1 {
        several_card(ui, page, at);
        return;
    }
    let focus = page.focus.take();
    name_card(ui, page, at, focus);
    let Some(at) = page.picked.filter(|at| *at < page.screen.elements.len()) else {
        return;
    };
    // How the part it's in puts it there, if it's in a row or a column.
    let parent = page.screen.elements[at].parent.clone();
    let holder = page
        .screen
        .elements
        .iter()
        .find(|e| Some(&e.name) == parent.as_ref());
    let holder = Holder {
        name: holder.map(|h| h.name.clone()),
        flows: holder.and_then(Element::flows),
    };
    let drawn = page.picked_size;
    let in_list = page.screen.items_from(&page.screen.elements[at]).is_some();
    let element = &mut page.screen.elements[at];
    place_card(ui, element, &holder, drawn);
    match &element.shows {
        Shows::Text { .. } | Shows::Button { .. } => {
            words_card(ui, element, fonts, focus == Some(Focus::Words), in_list);
        }
        Shows::TextBox { .. } => {
            let words = focus == Some(Focus::Words);
            text_box_card(ui, element, fonts, words, &page.name);
        }
        Shows::Picture { .. } => picture_card(ui, element, pictures, pieces),
        _ => {}
    }
    if let Some(n) = page.pen.point {
        point_card(ui, element, n, drawn);
    }
    look_card(ui, element);
    reacts_card(ui, element, &mut page.reacting);
    game_card(ui, element, sounds, lists);
    sends_card(ui, element);
    ties_card(ui, element, in_list);
    shares_card(ui, element);
}

/// Several parts picked together: which, and what's done to them all.
fn several_card(ui: &mut Ui, page: &mut OpenScreen, at: usize) {
    let all = page.all_picked();
    let mut acted = None;
    fields::card(ui, &format!("{} parts", all.len()), |ui| {
        let names: Vec<&str> = all
            .iter()
            .map(|at| page.screen.elements[*at].name.as_str())
            .collect();
        widgets::sentence(ui, &names.join(", "));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP;
            if widgets::plain(ui, "Duplicate").clicked() {
                acted = Some(Act::Duplicate);
            }
            if widgets::plain(ui, "Delete").clicked() {
                acted = Some(Act::Delete);
            }
        });
    });
    widgets::sentence(
        ui,
        "A drag or the arrows move them together. Click one to see its settings, or Shift + click to let go of it alone.",
    );
    if widgets::delete_pressed(ui) {
        acted = Some(Act::Delete);
    }
    if let Some(act) = acted {
        act_on(page, at, act);
    }
}

/// What the picked part sits in.
struct Holder {
    /// Its name, if it isn't the screen itself.
    name: Option<String>,
    /// The way its parts follow each other, if they do.
    flows: Option<usize>,
}

/// The first card: the part's name, what it sits in and whether it starts
/// hidden, with its menu.
fn name_card(ui: &mut Ui, page: &mut OpenScreen, at: usize, focus: Option<Focus>) {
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
            if !popup {
                fields::checkbox_row(ui, "Starts hidden", &mut element.hidden);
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
    // A shape's picked point goes before the shape.
    if widgets::delete_pressed(ui) && !remove_point(page) {
        acted = Some(Act::Delete);
    }
    if let Some(act) = acted {
        act_on(page, at, act);
    }
}

/// How big a part is one way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// As what's in it needs.
    Fit,
    /// So many pixels.
    Set,
    /// All of what it sits in, or of what's left there.
    Fill,
}

/// How big `element` is across (0) or down (1).
pub(super) fn way_of(element: &Element, n: usize) -> Way {
    if element.fits[n] && element.is_box() {
        Way::Fit
    } else if element.size_share[n] == 1.0 {
        Way::Fill
    } else {
        Way::Set
    }
}

/// Makes `element` as big one way as `way` says; `drawn` is how big it is
/// now, which a size being set starts from.
pub(super) fn set_way(element: &mut Element, n: usize, way: Way, drawn: Option<[f32; 2]>) {
    element.fits[n] = way == Way::Fit;
    element.size_share[n] = if way == Way::Fill { 1.0 } else { 0.0 };
    match way {
        Way::Fit => {}
        Way::Set => {
            if let Some(drawn) = drawn {
                element.size[n] = drawn[n].round().max(1.0);
            }
        }
        Way::Fill => {
            element.size[n] = 0.0;
            element.offset[n] = 0.0;
            element.offset_share[n] = 0.0;
        }
    }
}

/// Size and place: how wide and high it is, what it's pinned to and how far
/// from it, and how the parts in it go together.
fn place_card(ui: &mut Ui, element: &mut Element, holder: &Holder, drawn: Option<[f32; 2]>) {
    let far = f64::from(screens::FURTHEST);
    fields::card(ui, "Size and place", |ui| {
        let one_line = Shows::is_one_line(&element.shows) && element.size_share == [0.0, 0.0];
        if one_line {
            fields::tip_line(
                ui,
                "As big as its words. To fit, under Words, gives it a box.",
            );
        }
        for (n, label) in [(0, "Width"), (1, "Height")] {
            if one_line {
                break;
            }
            fields::row(ui, label, |ui| {
                ui.spacing_mut().item_spacing.x = size::GAP;
                let mut way = way_of(element, n);
                let ways = [(Way::Fit, "Fit"), (Way::Set, "Set"), (Way::Fill, "Fill")];
                let can = |way| way != Way::Fit || element.is_box();
                if widgets::segmented_some(ui, label, &mut way, &ways, can) {
                    set_way(element, n, way, drawn);
                }
                let width = ui.available_width();
                match way {
                    Way::Fit => {}
                    Way::Set => {
                        let least = if element.size_share[n] == 0.0 {
                            1.0
                        } else {
                            -far
                        };
                        let number = Number::whole(least, far).unit(" px");
                        fields::number_box(ui, label, &mut element.size[n], &number, width);
                    }
                    Way::Fill => {
                        // Kept as less than all of it.
                        let mut less = -element.size[n];
                        let number = Number::whole(-far, far).unit(" less");
                        if fields::number_box(ui, label, &mut less, &number, width).changed() {
                            element.size[n] = -less;
                        }
                    }
                }
            });
        }
        let within = holder.name.as_deref().unwrap_or("the screen");
        let mut chosen = Pin::ALL.iter().position(|p| *p == element.pin).unwrap_or(0);
        fields::tall_row(ui, "Pinned to", |ui| {
            if fields::pin_pad(ui, "Pinned to", &mut chosen, Pin::ALL.map(Pin::name)) {
                element.pin = Pin::ALL[chosen];
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let name = Pin::ALL[chosen].name();
                widgets::label(ui, name, text::row(), colour::TEXT_PRIMARY);
                let words = match holder.flows {
                    None => format!("of {within}, however big it is"),
                    Some(0) => format!(
                        "{within} puts its parts in a row: only top, middle and bottom count"
                    ),
                    Some(_) => format!(
                        "{within} puts its parts in a column: only left, middle and right count"
                    ),
                };
                fields::tip_line_in(ui, &words, colour::TEXT_META);
            });
        });
        let pixels = Number::whole(-far, far).unit(" px");
        fields::row(ui, "Away from it", |ui| {
            let width = fields::share_of(ui, 2);
            for (n, axis, name) in [(0, Axis::X, "Offset across"), (1, Axis::Y, "Offset down")] {
                let number = pixels.clone().on(axis);
                ui.add_enabled_ui(holder.flows != Some(n), |ui| {
                    fields::number_box(ui, name, &mut element.offset[n], &number, width);
                });
            }
        });
        if element.is_box() {
            let room = Number::whole(0.0, far).unit(" px");
            fields::row(ui, "Inside space", |ui| {
                fields::number_box(ui, "Inside space", &mut element.pad, &room, f32::INFINITY);
            });
            fields::row(ui, "Parts inside", |ui| {
                let flows = [
                    (Flow::Free, "Free"),
                    (Flow::Row, "Row"),
                    (Flow::Column, "Column"),
                ];
                widgets::segmented(ui, "Parts inside", &mut element.flow, &flows);
            });
            if element.flow != Flow::Free {
                fields::row(ui, "Between them", |ui| {
                    let apart = &mut element.apart;
                    fields::number_box(ui, "Between them", apart, &pixels, f32::INFINITY);
                });
            }
        }
    });
}

/// The words of a text or a button.
/// `in_list` is for one in a list of the game's own things.
fn words_card(ui: &mut Ui, element: &mut Element, fonts: &[String], focus: bool, in_list: bool) {
    let (text_size, tint, font, words, align, lines) = match &mut element.shows {
        Shows::Text {
            text_size,
            colour,
            font,
            words,
            fit,
            align,
            curve,
            ..
        } => (text_size, colour, font, words, align, Some((fit, curve))),
        Shows::Button {
            text_size,
            colour,
            font,
            words,
            align,
            ..
        } => (text_size, colour, font, words, align, None),
        _ => return,
    };
    let least = f64::from(screens::TEXT_SIZE.0);
    let number = Number::whole(least, f64::from(screens::TEXT_SIZE.1)).unit(" px");
    fields::card(ui, "Words", |ui| {
        fields::row(ui, "Words", |ui| {
            let hint = match in_list {
                true => "{item.count}",
                false => "Gold {Score.coins}",
            };
            let field = fields::text_box(ui, "Words", words, hint, f32::INFINITY);
            if focus {
                field.request_focus();
            }
        });
        fields::tip_line(
            ui,
            match in_list {
                true => {
                    "{item.count} shows what one of the list's items has, and [icon={item.kind.icon}] its picture. {Score.coins} works too."
                }
                false => {
                    "{Score.coins} shows a single module's field, as Cas text does. [b]bold[/b] and [colour=#e05050]red[/colour] change how words look."
                }
            },
        );
        font_row(ui, font, fonts);
        colour_and(ui, "Colour", "Words colour", tint, |ui, width| {
            fields::number_box(ui, "Text size", text_size, &number, width);
        });
        let (mut fit, curve) = lines.unzip();
        if let Some(fit) = &mut fit {
            fields::row(ui, "To fit", |ui| {
                let mut chosen = screens::Fit::ALL
                    .iter()
                    .position(|f| f == *fit)
                    .unwrap_or(0);
                let words = screens::Fit::ALL.map(screens::Fit::name);
                if fields::dropdown(ui, "To fit", &mut chosen, &words, f32::INFINITY) {
                    **fit = screens::Fit::ALL[chosen];
                }
            });
            if **fit != screens::Fit::OneLine {
                fields::tip_line(ui, "Fits the box its Size sets.");
            }
        }
        fields::row(ui, "Line up", |ui| {
            let ways = screens::Align::ALL.map(|a| (a, a.name()));
            widgets::segmented(ui, "Line up", align, &ways);
        });
        if let Some(curve) = curve {
            let most = f64::from(screens::MOST_CURVE);
            slid_row(ui, "Curve", curve, -90.0..=90.0, -most..=most);
            if *curve != 0.0 {
                fields::tip_line(
                    ui,
                    "Longer words go further round the same curve. Below 0 they hang down in the middle.",
                );
            }
        }
    });
}

/// What a text box says while it's empty, how much it takes and what game
/// code hears. `screen` is its screen's name.
fn text_box_card(ui: &mut Ui, element: &mut Element, fonts: &[String], focus: bool, screen: &str) {
    let name = element.name.clone();
    let Shows::TextBox {
        hint,
        longest,
        text_size,
        colour,
        font,
        heard,
        ..
    } = &mut element.shows
    else {
        return;
    };
    let least = f64::from(screens::TEXT_SIZE.0);
    let size = Number::whole(least, f64::from(screens::TEXT_SIZE.1)).unit(" px");
    fields::card(ui, "Text box", |ui| {
        fields::row(ui, "While empty", |ui| {
            let field = fields::text_box(ui, "While empty", hint, "Your name", f32::INFINITY);
            if focus {
                field.request_focus();
            }
        });
        fields::row(ui, "Longest", |ui| {
            let mut letters = *longest as f32;
            let number = Number::whole(1.0, f64::from(screens::LONGEST_TYPED)).unit(" letters");
            if fields::number_box(ui, "Longest", &mut letters, &number, f32::INFINITY).changed() {
                *longest = letters.round() as u32;
            }
        });
        fields::row(ui, "When kept", |ui| {
            fields::text_box(ui, "Words are heard as", heard, "NameTyped", f32::INFINITY);
        });
        let sent = if heard.is_empty() { "NameTyped" } else { heard };
        fields::tip_line(
            ui,
            &format!(
                "Game code hears {sent}(string words) as the player keeps them. Screens.wordsIn(ScreenPart.{screen}.{name}) is what's in it at any time."
            ),
        );
        font_row(ui, font, fonts);
        colour_and(ui, "Colour", "Words colour", colour, |ui, width| {
            fields::number_box(ui, "Text size", text_size, &size, width);
        });
    });
}

/// A row with a colour, and a narrow field after it for `beside`, given how
/// wide it is.
fn colour_and(
    ui: &mut Ui,
    label: &str,
    name: &str,
    colour: &mut [f32; 4],
    beside: impl FnOnce(&mut Ui, f32),
) {
    fields::row(ui, label, |ui| {
        ui.spacing_mut().item_spacing.x = size::GAP;
        let narrow = size::SLIDER_NUMBER_W;
        let wide = (ui.available_width() - narrow - size::GAP).max(0.0);
        ui.allocate_ui(vec2(wide, size::FIELD_H), |ui| {
            fields::colour_box(ui, name, colour, false);
        });
        beside(ui, narrow);
    });
}

/// The picture a picture part shows, and which piece of it.
fn picture_card(
    ui: &mut Ui,
    element: &mut Element,
    pictures: &[(String, String)],
    pieces: &[String],
) {
    let Shows::Picture { picture, piece } = &mut element.shows else {
        return;
    };
    fields::card(ui, "Picture", |ui| {
        fields::row(ui, "Picture", |ui| {
            let mut chosen = pictures
                .iter()
                .position(|(key, _)| key == picture)
                .unwrap_or(0);
            let words: Vec<&str> = pictures.iter().map(|(_, name)| name.as_str()).collect();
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
    });
}

/// The point picked of a shape, the `n`th: sharp or round, and where it is
/// in the shape's box, `drawn` big.
fn point_card(ui: &mut Ui, element: &mut Element, n: usize, drawn: Option<[f32; 2]>) {
    let size = drawn.unwrap_or(element.size).map(|v| v.max(1.0));
    let Shows::Shape { points, closed, .. } = &mut element.shows else {
        return;
    };
    let Some(point) = points.get(n).copied() else {
        return;
    };
    fields::card(ui, &format!("Point {}", n + 1), |ui| {
        fields::row(ui, "Line there", |ui| {
            let mut round = point.bends();
            let ways = [(false, "Sharp"), (true, "Round")];
            if widgets::segmented(ui, "Line there", &mut round, &ways) {
                bend(points, n, *closed, round);
            }
        });
        fields::row(ui, "Place", |ui| {
            let width = fields::share_of(ui, 2);
            let far = f64::from(screens::FURTHEST);
            for (k, axis, name) in [(0, Axis::X, "Point across"), (1, Axis::Y, "Point down")] {
                let mut at = points[n].at[k] * size[k];
                let number = Number::whole(-far, far).unit(" px").on(axis);
                if fields::number_box(ui, name, &mut at, &number, width).changed() {
                    points[n].at[k] = at / size[k];
                }
            }
        });
        fields::tip_line(
            ui,
            "From the shape's top left. Delete takes the point away.",
        );
    });
}

/// How a panel, a pop-up, a button or a bar looks.
fn look_card(ui: &mut Ui, element: &mut Element) {
    let pixels = Number::whole(0.0, 64.0).unit(" px");
    let corners_row = |ui: &mut Ui, corners: &mut f32| {
        fields::row(ui, "Corners", |ui| {
            fields::number_box(ui, "Corners", corners, &pixels, f32::INFINITY);
        });
    };
    let colour_row = |ui: &mut Ui, label: &str, name: &str, ink: &mut [f32; 4]| {
        fields::row(ui, label, |ui| {
            fields::colour_box(ui, name, ink, false);
        });
    };
    match &mut element.shows {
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
            fields::card(ui, "Look", |ui| {
                colour_row(ui, "Fill", "Fill", fill);
                colour_and(ui, "Edge", "Edge colour", edge, |ui, width| {
                    fields::number_box(ui, "Edge width", edge_width, &pixels, width);
                });
                corners_row(ui, corners);
            });
        }
        Shows::Shape {
            closed,
            fill,
            edge,
            edge_width,
            ..
        } => {
            fields::card(ui, "Look", |ui| {
                if *closed {
                    colour_row(ui, "Fill", "Fill", fill);
                }
                let label = if *closed { "Edge" } else { "Line" };
                colour_and(ui, label, "Edge colour", edge, |ui, width| {
                    fields::number_box(ui, "Edge width", edge_width, &pixels, width);
                });
                fields::checkbox_row(ui, "Closed and filled", closed);
            });
        }
        Shows::Button { fill, corners, .. } => {
            fields::card(ui, "Look", |ui| {
                colour_row(ui, "Fill", "Fill", fill);
                corners_row(ui, corners);
            });
        }
        Shows::TextBox {
            fill,
            edge,
            typed_edge,
            edge_width,
            corners,
            ..
        } => {
            fields::card(ui, "Look", |ui| {
                colour_row(ui, "Fill", "Fill", fill);
                colour_and(ui, "Edge", "Edge colour", edge, |ui, width| {
                    fields::number_box(ui, "Edge width", edge_width, &pixels, width);
                });
                colour_row(ui, "Typed in", "Edge colour while typed in", typed_edge);
                corners_row(ui, corners);
            });
        }
        Shows::Bar {
            fill,
            back,
            low,
            low_at,
            ..
        } => {
            fields::card(ui, "Look", |ui| {
                colour_row(ui, "Filled", "Bar's filled colour", fill);
                colour_row(ui, "Empty", "Bar's empty colour", back);
                let mut own = low.is_some();
                if fields::checkbox_row(ui, "Another colour when low", &mut own).changed() {
                    *low = own.then_some([0.85, 0.33, 0.29, 1.0]);
                }
                if let Some(low) = low {
                    colour_and(ui, "When low", "Bar's low colour", low, |ui, width| {
                        let mut percent = (*low_at * 100.0).round();
                        let number = Number::whole(0.0, 100.0).unit(" %");
                        if fields::number_box(ui, "Low at", &mut percent, &number, width).changed()
                        {
                            *low_at = percent / 100.0;
                        }
                    });
                }
            });
        }
        _ => {}
    }
}

/// What the part has to do with the game: the value a bar shows, what code
/// hears as a button is pressed, a list's items, and words typing out.
fn game_card(ui: &mut Ui, element: &mut Element, sounds: &[String], lists: &Lists) {
    match &mut element.shows {
        Shows::Bar { value, most, .. } => {
            fields::card(ui, "Tied to the game", |ui| {
                fields::row(ui, "Shows", |ui| {
                    fields::text_box(ui, "Bar's value", value, "Player.hp", f32::INFINITY);
                });
                fields::row(ui, "Out of", |ui| {
                    fields::text_box(ui, "Bar's most", most, "Player.maxHp", f32::INFINITY);
                });
                fields::tip_line(
                    ui,
                    "Cas numbers, read every tick: a single module's field, or a number. Empty for a bar code sets.",
                );
            });
        }
        Shows::List {
            gap,
            across,
            grid,
            from,
            each,
        } => {
            fields::card(ui, "Its items", |ui| {
                fields::row(ui, "Items", |ui| {
                    let field = fields::text_box(ui, "Items", from, "Bag.slots", f32::INFINITY);
                    let kept = lists.kept.iter().find(|(list, _)| list == from.trim());
                    if field.changed()
                        && let Some((_, is)) = kept
                    {
                        each.clone_from(is);
                    } else if field.changed() && lists.types.iter().any(|t| t == from.trim()) {
                        // A table's rows, or a state's options.
                        *each = from.trim().to_string();
                    }
                });
                if !from.trim().is_empty() {
                    fields::row(ui, "Each is a", |ui| {
                        let mut types = lists.types.clone();
                        if !types.contains(each) {
                            types.insert(0, each.clone());
                        }
                        let mut chosen = types.iter().position(|t| t == each).unwrap_or(0);
                        let shown: Vec<&str> = types.iter().map(String::as_str).collect();
                        if fields::dropdown(ui, "Each is a", &mut chosen, &shown, f32::INFINITY) {
                            each.clone_from(&types[chosen]);
                        }
                    });
                }
                fields::tip_line(
                    ui,
                    match from.trim().is_empty() {
                        true => {
                            "A list the game's code keeps, or a table's rows. Empty, code gives them as words with Screens.setItems, each {item}."
                        }
                        false => {
                            "The game's own list, read as it changes. The parts in this list repeat for each, showing what it has: {item.count}."
                        }
                    },
                );
                fields::row(ui, "Items go", |ui| {
                    let mut way = match (*grid, *across) {
                        (true, _) => 2,
                        (false, true) => 0,
                        (false, false) => 1,
                    };
                    let ways = [(0, "Across"), (1, "Down"), (2, "Grid")];
                    if widgets::segmented(ui, "Items go", &mut way, &ways) {
                        (*across, *grid) = (way != 1, way == 2);
                    }
                });
                if *grid {
                    fields::tip_line(ui, "Fills its box across, then goes on below.");
                }
                fields::row(ui, "Between them", |ui| {
                    let pixels = Number::whole(0.0, 200.0).unit(" px");
                    fields::number_box(ui, "Gap", gap, &pixels, f32::INFINITY);
                });
            });
        }
        Shows::Text {
            typing,
            typing_sound,
            ..
        } => {
            fields::card(ui, "While the game runs", |ui| {
                fields::row(ui, "Typing", |ui| {
                    let speed =
                        Number::whole(0.0, f64::from(screens::FASTEST_TYPING)).unit(" letters/s");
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
                        if fields::dropdown(ui, "Typing sound", &mut chosen, &words, f32::INFINITY)
                        {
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
            });
        }
        _ => {}
    }
}

/// What game code hears when the part is clicked.
fn sends_card(ui: &mut Ui, element: &mut Element) {
    let shape = matches!(element.shows, Shows::Shape { .. });
    let sends = match &mut element.shows {
        Shows::Button { heard, .. } => heard,
        Shows::Shape { .. } | Shows::Picture { .. } | Shows::Panel { .. } => &mut element.sends,
        _ => return,
    };
    fields::card(ui, "When clicked", |ui| {
        fields::row(ui, "Sends", |ui| {
            fields::text_box(ui, "Game code hears", sends, "BuyPressed", f32::INFINITY);
        });
        let words = if shape {
            "Game code hears this name, by the mouse, keys or a gamepad. Clicks land on the drawn shape, not the box round it."
        } else {
            "Game code hears this name, by the mouse, keys or a gamepad."
        };
        fields::tip_line(ui, words);
    });
}

/// How the part answers being pointed at and pressed: a picture of each to
/// pick, and the picked one's colour and size.
fn reacts_card(ui: &mut Ui, element: &mut Element, shown: &mut usize) {
    let own = match &element.shows {
        Shows::Shape { fill, .. } | Shows::Panel { fill, .. } | Shows::Button { fill, .. } => {
            Some(*fill)
        }
        Shows::Picture { .. } => None,
        _ => return,
    };
    let looks = |element: &Element| -> [Reaction; 3] {
        let reacts = element.reacts;
        let mut pointed = reacts.pointed.unwrap_or_default();
        if let Shows::Button { pointed: lit, .. } = &element.shows {
            pointed.colour = pointed.colour.or(Some(*lit));
        }
        let mut pressed = reacts.pressed.unwrap_or(pointed);
        pressed.colour = pressed.colour.or(pointed.colour);
        [Reaction::default(), pointed, pressed]
    };
    fields::card(ui, "Reacts", |ui| {
        let wide = fields::share_of(ui, 3);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP;
            for (n, name) in ["Normal", "Pointed at", "Pressed"].into_iter().enumerate() {
                let look = looks(element)[n];
                let colour = look.colour.or(own);
                if reaction_tile(ui, element, name, wide, colour, look.size, *shown == n) {
                    *shown = n;
                }
            }
        });
        if *shown == 0 {
            fields::tip_line(
                ui,
                "Pick Pointed at or Pressed to give it another look then.",
            );
            return;
        }
        let now = looks(element)[*shown];
        let mut new = now;
        if let Some(own) = own {
            let mut colour = now.colour.unwrap_or(own);
            fields::row(ui, "Fill", |ui| {
                fields::colour_box(ui, "Fill then", &mut colour, false);
            });
            if colour != now.colour.unwrap_or(own) {
                new.colour = Some(colour);
            }
        }
        fields::row(ui, "Grows to", |ui| {
            let mut percent = (now.size * 100.0).round();
            let most = f64::from(screens::BIGGEST_REACTION) * 100.0;
            let number = Number::whole(0.0, most).unit(" %");
            if fields::number_box(ui, "Grows to", &mut percent, &number, f32::INFINITY).changed() {
                new.size = percent / 100.0;
            }
        });
        if new != now {
            let reaction = match *shown {
                1 => &mut element.reacts.pointed,
                _ => &mut element.reacts.pressed,
            };
            *reaction = Some(new);
        }
        fields::row(ui, "Takes", |ui| {
            let number = Number {
                speed: 0.01,
                range: 0.0..=f64::from(screens::SLOWEST_REACTION),
                unit: " s",
                ..Number::default()
            };
            let takes = &mut element.reacts.takes;
            fields::number_box(ui, "Takes", takes, &number, f32::INFINITY);
        });
        let given = [element.reacts.pointed, element.reacts.pressed][*shown - 1].is_some();
        if given && widgets::plain(ui, "As made").clicked() {
            let reaction = match *shown {
                1 => &mut element.reacts.pointed,
                _ => &mut element.reacts.pressed,
            };
            *reaction = None;
        }
    });
}

/// A small picture of `element` as it looks `name`: in `colour`, `grown` so
/// big, lit while it's the one `shown`. Whether it was clicked.
fn reaction_tile(
    ui: &mut Ui,
    element: &Element,
    name: &str,
    wide: f32,
    colour: Option<[f32; 4]>,
    grown: f32,
    shown: bool,
) -> bool {
    let wanted = vec2(wide, REACTION_H + size::MENU_ROW_H);
    let (spot, response) = ui.allocate_exact_size(wanted, egui::Sense::click());
    #[cfg(test)]
    crate::ui::test_window::note(&response, name);
    let tile = Rect::from_min_size(spot.min, vec2(wide, REACTION_H));
    widgets::tile_back(ui, tile, shown, response.hovered());
    let painter = ui.painter().with_clip_rect(tile);
    let [w, h] = element.size.map(|v| v.max(1.0));
    let room = tile.size() * 0.62;
    let fit = (room.x / w).min(room.y / h) * grown.min(1.6);
    let rect = Rect::from_center_size(tile.center(), vec2(w, h) * fit);
    let ink = super::screen_draw::ink(colour.unwrap_or([0.5, 0.5, 0.5, 1.0]));
    match &element.shows {
        Shows::Shape { points, closed, .. } => {
            let line = game::shapes::outline(points, *closed, box_of(rect));
            let edge = egui::Stroke::new(if *closed { 0.0 } else { 1.5 }, ink);
            draw_shape(&painter, &line, closed.then_some(ink), edge);
        }
        _ => {
            painter.rect_filled(rect, size::radius::SMALL as f32, ink);
        }
    }
    let under = Rect::from_min_max(egui::pos2(spot.left(), tile.bottom()), spot.max);
    let words_ink = if shown {
        colour::TEXT_EMPHASIS
    } else {
        colour::TEXT_META
    };
    let middle = egui::Align2::CENTER_CENTER;
    widgets::words_cut(ui, under, middle, name, text::small(), words_ink);
    response.clicked()
}

/// How high a reaction's small picture is.
const REACTION_H: f32 = 46.0;

/// When the part is shown, and its colour, read from the game; `in_list`, for
/// each of its list's own items.
fn ties_card(ui: &mut Ui, element: &mut Element, in_list: bool) {
    let popup = matches!(element.shows, Shows::Popup { .. });
    let coloured = !matches!(element.shows, Shows::Picture { .. } | Shows::List { .. });
    if popup && !coloured {
        return;
    }
    let title = match element.shows {
        Shows::Bar { .. } => "Also tied to the game",
        _ => "Tied to the game",
    };
    fields::card(ui, title, |ui| {
        if !popup {
            fields::row(ui, "Shown while", |ui| {
                let tie = &mut element.shown_while;
                fields::text_box(ui, "Shown while", tie, "Always", f32::INFINITY);
            });
        }
        if coloured {
            fields::row(ui, "Colour", |ui| {
                let tie = &mut element.colour_from;
                fields::text_box(ui, "Colour from", tie, "Its own", f32::INFINITY);
            });
        }
        let words = match (popup, coloured) {
            _ if in_list => {
                "For each item in the list: item.count > 0, or number == Bag.held for the one in hand, number being its place from 0."
            }
            (false, true) => {
                "Read every tick: a yes or no, such as Bag.isFull(), and a colour, such as Clock.sky."
            }
            (false, false) => "Read every tick: a yes or no, such as Bag.isFull().",
            _ => "Read every tick: a colour, such as Clock.sky.",
        };
        fields::tip_line(ui, words);
    });
}

/// Its place and size as shares of what it sits in, folded away until
/// they're wanted.
fn shares_card(ui: &mut Ui, element: &mut Element) {
    fields::card_put_away(ui, "As shares of what it's in", |ui| {
        share_row(ui, "Place", &mut element.offset_share);
        if !(Shows::is_one_line(&element.shows)) {
            share_row(ui, "Size", &mut element.size_share);
        }
        fields::tip_line(
            ui,
            "Added to its pixels: 50 % wide is half of what it sits in.",
        );
    });
}
