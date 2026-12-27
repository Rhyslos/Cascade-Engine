//! Drawing a screen: on its page, and over the game while it plays.

use super::Editor;
use super::doc_tabs::Front;
use super::screen_elements::holds_part;
use super::screen_looks::{Brush, curved, words_shrunk};
use crate::library::AssetId;
use crate::ui::theme::{colour, size};
use eframe::egui::{self, Color32, Rect, Ui, pos2, vec2};
use game::screens::{self, Element, Screen, Shows};
use game::shapes::{is_on, outline, triangles};
use std::collections::HashMap;

/// What a screen shows from the game while it plays: the words set on a
/// text and a bar's value and most, by the element's path (`Hud.Gold`).
#[derive(Default)]
pub(super) struct Values<'a> {
    pub(super) texts: Option<&'a std::collections::BTreeMap<String, String>>,
    pub(super) bars: Option<&'a std::collections::BTreeMap<String, (f64, f64)>>,
    pub(super) parts: Option<&'a std::collections::BTreeMap<String, bool>>,
    pub(super) items: Option<&'a std::collections::BTreeMap<String, Vec<String>>>,
    /// Whether parts in lists are shown, and their colours, for each item.
    pub(super) item_shown: Option<&'a std::collections::BTreeMap<String, Vec<bool>>>,
    pub(super) item_colours: Option<&'a std::collections::BTreeMap<String, Vec<Option<[f32; 4]>>>>,
    /// The words of parts in lists, for each item.
    pub(super) item_words: Option<&'a std::collections::BTreeMap<String, Vec<String>>>,
    pub(super) looks: Option<&'a std::collections::BTreeMap<String, screens::PartLook>>,
    /// Colours in place of parts' own, by path.
    pub(super) colours: Option<&'a std::collections::BTreeMap<String, [f32; 4]>>,
    /// Texts typing out, by path.
    pub(super) typing: Option<&'a std::collections::BTreeMap<String, game::bridge::Typing>>,
    /// Saved games' pictures shown in picture parts, by path.
    pub(super) saves: Option<&'a std::collections::BTreeMap<String, Vec<String>>>,
    /// The project's fonts the window has.
    pub(super) fonts: Option<&'a super::screen_fonts::ScreenFonts>,
    /// In the Screen page, the part picked: a hidden part is drawn while
    /// it, or a part in it, is picked.
    pub(super) picked: Option<usize>,
    /// In the Screen page, the parts that what's tried there hides.
    pub(super) gone: Option<&'a std::collections::BTreeSet<String>>,
    /// Whether nothing answers the mouse, as on the Screen page.
    pub(super) still: bool,
    /// The button the player's keys are on, lit in place of the mouse's.
    pub(super) on_button: Option<&'a game::bridge::OnButton>,
    /// What text boxes say while they're empty, by path.
    pub(super) hints: Option<&'a std::collections::BTreeMap<String, String>>,
    /// The text box the player is typing in.
    pub(super) typing_in: Option<&'a game::bridge::TypingIn>,
}

/// The pictures screens show, ready to draw: by picture and piece, its
/// texture and the part of it shown (0 to 1 each way).
pub(super) type Pictures = HashMap<(String, Option<String>), (egui::TextureId, Rect)>;

/// An egui colour from a screen's.
pub(super) fn ink(rgba: [f32; 4]) -> Color32 {
    let [r, g, b, a] = rgba.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// The game's picture, as screens are drawn over it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Frame {
    /// Where the whole picture is on the screen.
    pub(super) rect: Rect,
    /// The game's own resolution.
    pub(super) resolution: [u32; 2],
    /// How many game pixels the picture shows: more than its own on a
    /// window of another shape, in a game that shows more there.
    pub(super) seen: [u32; 2],
    /// How many of the window's pixels a point is.
    pub(super) dots: f32,
    /// How big the player has words and whole screens.
    pub(super) sizes: screens::Sizes,
}

/// Where a screen is laid out on a [`Frame`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ground {
    /// Its top left corner.
    pub(super) origin: egui::Pos2,
    /// How many points one of its pixels takes.
    pub(super) scale: f32,
    /// Its size, in its own pixels.
    pub(super) size: [f32; 2],
}

impl Frame {
    /// Where `screen` goes, made on its design size or the game's own: scaled to fit the game's own picture, and as much bigger as the
    /// picture shows more, so what's pinned to an edge is at the window's.
    pub(super) fn ground(&self, screen: &Screen) -> Ground {
        let design = screen.design;
        let per = [
            self.rect.width() / self.seen[0].max(1) as f32,
            self.rect.height() / self.seen[1].max(1) as f32,
        ];
        let own = [0, 1].map(|n| self.resolution[n] as f32 * per[n]);
        let (scale, gap) = screens::fit(design, self.resolution, own);
        let fitted = scale.max(0.001);
        // As big as the player wants it: its edges stay where they were.
        let mut scale = fitted * screen.player.given(self.sizes).screen;
        let steps = (scale * self.dots + 0.01).floor();
        if screen.steps && steps >= 1.0 {
            scale = steps / self.dots;
        }
        let made = design.unwrap_or(self.resolution);
        let size = [0, 1].map(|n| {
            let more = self.seen[n] as f32 - self.resolution[n] as f32;
            ((made[n].max(1) as f32 * fitted + more * per[n]) / scale).max(1.0)
        });
        Ground {
            origin: self.rect.min + vec2(gap[0], gap[1]),
            scale,
            size,
        }
    }
}

/// Draws `screen` (called `name`) over the game's picture, `frame`: laid
/// out on its design size (the game's if it has none), scaled to fit and
/// centred ([`Frame::ground`]). Pictures come
/// from `pictures` (by picture and piece); texts, bars, parts and lists
/// show what `values` says, or as written; a list shows three items as
/// made, while nothing has set them. What was drawn, in order (a list's
/// parts once for each item).
pub(super) fn draw(
    ui: &Ui,
    frame: &Frame,
    name: &str,
    screen: &Screen,
    pictures: &Pictures,
    values: &Values<'_>,
) -> Vec<Drawn> {
    let Ground {
        origin,
        scale,
        size: design,
    } = frame.ground(screen);
    // Words as big as the player wants them.
    let worded = screen.player.given(frame.sizes).text;
    let painter = ui
        .painter()
        .with_clip_rect(frame.rect.intersect(ui.clip_rect()));
    let path = |element: &Element| format!("{name}.{}", element.name);
    // The list an element is in, if any, to find its item's words.
    let items_of = |list: &Element| -> Vec<String> {
        match values.items.and_then(|i| i.get(&path(list))) {
            Some(items) => items.clone(),
            None if values.items.is_none() => (1..=3).map(|n| format!("Item {n}")).collect(),
            None => Vec::new(),
        }
    };
    let words_of = |element: &Element, words: &str, item: Option<usize>| -> String {
        let set = values.texts.and_then(|t| t.get(&path(element)));
        let words = set.map_or(words, String::as_str);
        let own = values.item_words.and_then(|w| w.get(&path(element)));
        if let Some((own, n)) = own.zip(item) {
            return own.get(n).cloned().unwrap_or_default();
        }
        let item = screen.list_of(element).zip(item);
        match item {
            Some((list, n)) => {
                let items = items_of(list);
                screens::with_item(words, Some(items.get(n).map_or("", String::as_str)))
            }
            None => words.to_string(),
        }
    };
    let families = |font: &str| match values.fonts {
        Some(fonts) => fonts.families(font),
        None => super::screen_fonts::ScreenFonts::default().families(""),
    };
    // On the screen's own pixels, words are laid out at their own size.
    let per_point = ui.ctx().pixels_per_point();
    let shrunk = words_shrunk(&screen.style, scale, per_point);
    let text_size = |element: &Element, item: Option<usize>| -> [f32; 2] {
        match &element.shows {
            Shows::Text {
                words,
                text_size,
                font,
                curve,
                ..
            } => {
                let galley = painter.layout_job(words_job(
                    &words_of(element, words, item),
                    &Lettering {
                        size: (text_size * worded * scale).max(1.0) / shrunk,
                        colour: Color32::WHITE,
                        fade: 1.0,
                        families: families(font),
                        align: screens::Align::Left,
                        typed: None,
                    },
                    None,
                ));
                let galley = curved(galley, *curve, scale / shrunk);
                [galley.size().x, galley.size().y].map(|v| v * shrunk / scale)
            }
            _ => [0.0, 0.0],
        }
    };
    // A button grows for words the player wants bigger than made.
    let button_height = |element: &Element, item: Option<usize>, width: f32| {
        let (words, text_size, font) = match &element.shows {
            Shows::Button {
                words,
                text_size,
                font,
                ..
            } => (words.as_str(), text_size, font),
            // One line, whatever is typed.
            Shows::TextBox {
                text_size, font, ..
            } => ("A", text_size, font),
            _ => return None,
        };
        let lettering = Lettering {
            size: (text_size * worded * scale).max(1.0) / shrunk,
            colour: Color32::WHITE,
            fade: 1.0,
            families: families(font),
            align: screens::Align::Left,
            typed: None,
        };
        let words = (worded > 1.0).then(|| words_of(element, words, item))?;
        let (galley, _) = as_asked(&painter, &words, lettering, width * scale / shrunk)?;
        Some(galley.size().y * shrunk / scale + 2.0 * ABOVE)
    };
    let each = |element: &Element, item: Option<usize>| {
        let all = values.item_shown?.get(&path(element))?;
        all.get(item?).copied()
    };
    let shown = |element: &Element, item: Option<usize>| match values.parts {
        Some(parts) => each(element, item)
            .or_else(|| parts.get(&path(element)).copied())
            .unwrap_or(!element.hidden),
        None => {
            // On its page, one shown only while something is so can be tried
            // both ways.
            let gone = values.gone.is_some_and(|g| g.contains(&path(element)));
            (!element.hidden && !gone)
                || values.picked.is_some_and(|picked| {
                    screen
                        .elements
                        .iter()
                        .position(|e| std::ptr::eq(e, element))
                        .is_some_and(|at| holds_part(screen, at, picked))
                })
        }
    };
    let items = |element: &Element| items_of(element).len();
    // How much bigger a part reacting was as last drawn: by the list's item
    // it's for, if it's in one.
    let reacting = |element: &Element, item: Option<usize>| {
        egui::Id::new(("screen reaction", path(element), item))
    };
    let grown = |id: egui::Id| ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(1.0);
    let look = |element: &Element| {
        let mut look = values
            .looks
            .and_then(|l| l.get(&path(element)).copied())
            .unwrap_or_default();
        // Here so what it holds grows with it; in a list each item on its own.
        if element.reacts != screens::Reacts::default() && screen.list_of(element).is_none() {
            look.scale *= grown(reacting(element, None));
        }
        look
    };
    let laid = screen.layout(
        design,
        &screens::Asks {
            text_size: &text_size,
            shown: &shown,
            items: &items,
            look: &look,
            button_height: &button_height,
        },
    );
    let mut waving = false;
    let mut boxes = Vec::with_capacity(laid.len());
    for at in laid {
        let element = &screen.elements[at.element];
        let [x, y, w, h] = at.rect;
        let rect = Rect::from_min_size(origin + vec2(x, y) * scale, vec2(w, h) * scale);
        // Faded and scaled with what it sits in, as game code set them.
        let ink = |c: [f32; 4]| ink([c[0], c[1], c[2], c[3] * at.fade]);
        // The colour the game gives it, in place of its own.
        let each = values.item_colours.zip(at.item);
        let each = each.and_then(|(c, n)| c.get(&path(element))?.get(n).copied().flatten());
        let whole = || values.colours.and_then(|c| c.get(&path(element)).copied());
        let tied = each.or_else(whole);
        // Clicked where it's drawn, but never on less than it is as made: one
        // that shrinks when it's pressed would slip from under the mouse.
        let id = reacting(element, at.item);
        let was = grown(id);
        let more = match at.item {
            Some(_) => was.max(1.0),
            None => (1.0 / was.max(0.01)).max(1.0),
        };
        let hit = Rect::from_center_size(rect.center(), rect.size() * more);
        let reaction = react(ui, element, &at, hit, id, values, &path);
        let (rect, scale) = match at.item {
            Some(_) => (
                Rect::from_center_size(rect.center(), rect.size() * reaction.size),
                scale * reaction.size,
            ),
            None => (rect, scale),
        };
        let filled_as = |own: [f32; 4]| reaction.colour(tied.unwrap_or(own));
        let scale = scale * at.scale;
        let shrunk = words_shrunk(&screen.style, scale, per_point);
        let brush = Brush {
            ctx: ui.ctx(),
            painter: &painter,
            style: screen.style,
            scale,
            origin,
            fade: at.fade,
        };
        match &element.shows {
            Shows::Text {
                words,
                text_size,
                colour,
                font,
                fit,
                align,
                typing,
                curve,
                ..
            } => {
                // While the game types it out, only the letters out yet.
                let typed = (*typing > 0.0)
                    .then(|| values.typing.and_then(|t| t.get(&path(element))))
                    .flatten()
                    .map(|t| t.shown);
                let lettering = Lettering {
                    size: (text_size * worded * scale).max(1.0) / shrunk,
                    colour: ink(tied.unwrap_or(*colour)),
                    fade: at.fade,
                    families: families(font),
                    align: *align,
                    typed,
                };
                let words = words_of(element, words, at.item);
                let shade = lettering.colour;
                let room = Rect::from_min_size(rect.min, rect.size() / shrunk);
                let (galley, size) = fitted(&painter, &words, lettering.clone(), *fit, room);
                let galley = curved(galley, *curve, scale / shrunk);
                let x = match align {
                    screens::Align::Left => rect.left(),
                    screens::Align::Middle => rect.center().x,
                    screens::Align::Right => rect.right(),
                };
                let origin = pos2(x, rect.top());
                brush.words(&galley, origin, shrunk, shade);
                let lettering = Lettering { size, ..lettering };
                let place = Placed { at: origin, shrunk };
                waving |= draw_extras(&brush, ui, place, &galley, &words, &lettering, pictures);
            }
            Shows::Picture { picture, piece } => {
                let save = values.saves.and_then(|s| s.get(&path(element)));
                let key = match save {
                    Some(names) => {
                        let name = names.get(at.item.unwrap_or(0));
                        (
                            super::save_pictures::key(name.map_or("", String::as_str)),
                            None,
                        )
                    }
                    None => (picture.clone(), piece.clone()),
                };
                match pictures.get(&key) {
                    Some((texture, part)) => {
                        egui::Image::new((*texture, rect.size()))
                            .uv(*part)
                            .tint(Color32::WHITE.gamma_multiply(at.fade))
                            .texture_options(egui::TextureOptions::NEAREST)
                            .paint_at(ui, rect);
                    }
                    // A slot with no save, or one with no picture, is left bare.
                    None if save.is_some() => {}
                    None => {
                        painter.rect_stroke(
                            rect,
                            0.0,
                            egui::Stroke::new(size::LINE, colour::TEXT_FAINT),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }
            Shows::Shape {
                points,
                closed,
                fill,
                edge,
                edge_width,
            } => {
                let line = outline(points, *closed, box_of(rect));
                // The game's colour is its fill, or an open one's line.
                let fill = filled_as(*fill);
                let edge = tied.filter(|_| !closed).unwrap_or(*edge);
                brush.shape(&line, *closed, fill, (edge, *edge_width));
            }
            Shows::Bar {
                fill,
                back,
                low,
                low_at,
                ..
            } => {
                let share = values.bars.and_then(|b| b.get(&path(element))).map_or(
                    0.65,
                    |(value, most)| {
                        if *most > 0.0 {
                            (value / most).clamp(0.0, 1.0) as f32
                        } else {
                            0.0
                        }
                    },
                );
                brush.boxed(rect, 0.0, *back, ([0.0; 4], 0.0));
                let filled = rect.with_max_x(rect.left() + rect.width() * share);
                let low = low.filter(|_| share <= *low_at);
                let fill = tied.or(low).unwrap_or(*fill);
                painter.rect_filled(filled, 0.0, ink(fill));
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
                brush.boxed(rect, *corners, filled_as(*fill), (*edge, *edge_width));
            }
            Shows::Button {
                words,
                text_size,
                colour,
                font,
                fill,
                corners,
                align,
                ..
            } => {
                brush.boxed(rect, *corners, filled_as(*fill), ([0.0; 4], 0.0));
                let lettering = Lettering {
                    size: (text_size * worded * scale).max(1.0) / shrunk,
                    colour: ink(*colour),
                    fade: at.fade,
                    families: families(font),
                    align: *align,
                    typed: None,
                };
                let words = words_of(element, words, at.item);
                // Its words always inside it: smaller, on more lines, where
                // they'd run out (a long choice in a conversation); or as big
                // as the player wants them, in a button that grew for them.
                let side = align.side();
                let room = rect.shrink2(vec2(side, ABOVE) * scale);
                let room = Rect::from_min_size(room.min, room.size() / shrunk);
                let bigger = at.words.and_then(|width| {
                    let width = width * scale / shrunk;
                    as_asked(&painter, &words, lettering.clone(), width)
                });
                let (galley, fitted_size) = bigger.unwrap_or_else(|| {
                    let fit = screens::Fit::Shrink;
                    fitted(&painter, &words, lettering.clone(), fit, room)
                });
                let lettering = Lettering {
                    size: fitted_size,
                    ..lettering
                };
                let top = rect.center().y - galley.size().y * shrunk / 2.0;
                let x = match align {
                    screens::Align::Left => rect.left() + side * scale,
                    screens::Align::Middle => rect.center().x,
                    screens::Align::Right => rect.right() - side * scale,
                };
                let origin = pos2(x, top);
                brush.words(&galley, origin, shrunk, lettering.colour);
                let place = Placed { at: origin, shrunk };
                waving |= draw_extras(&brush, ui, place, &galley, &words, &lettering, pictures);
            }
            Shows::TextBox {
                hint,
                text_size,
                colour,
                font,
                fill,
                edge,
                typed_edge,
                edge_width,
                corners,
                ..
            } => {
                let its = path(element);
                let caret = values.typing_in.filter(|t| t.part == its).map(|t| t.caret);
                let on = values.on_button.is_some_and(|b| b.part == its);
                let edge = match on || caret.is_some() {
                    true => typed_edge,
                    false => edge,
                };
                brush.boxed(rect, *corners, filled_as(*fill), (*edge, *edge_width));
                let words = values.texts.and_then(|t| t.get(&its));
                let words = words.map_or("", String::as_str);
                let hint = values.hints.and_then(|h| h.get(&its)).unwrap_or(hint);
                let empty = words.is_empty();
                let faint = [colour[0], colour[1], colour[2], colour[3] * HINT];
                let font = egui::FontId::new(
                    (text_size * worded * scale).max(1.0) / shrunk,
                    families(font).0,
                );
                let shade = ink(if empty { faint } else { *colour });
                let line =
                    |words: &str| painter.layout_no_wrap(words.to_string(), font.clone(), shade);
                // As it's typed: no markup in it.
                let galley = line(if empty { hint } else { words });
                let room = rect.shrink2(vec2(screens::Align::Left.side() * scale, 0.0));
                let before: String = words.chars().take(caret.unwrap_or(0)).collect();
                let to_caret = line(&before).size().x * shrunk;
                // Long words slide, so the caret is always seen.
                let slid = (to_caret + scale - room.width()).max(0.0);
                let top = rect.center().y - galley.size().y * shrunk / 2.0;
                let inside = painter.with_clip_rect(painter.clip_rect().intersect(room));
                let brush = Brush {
                    painter: &inside,
                    ..brush
                };
                brush.words(&galley, pos2(room.left() - slid, top), shrunk, shade);
                if caret.is_some() {
                    let tall = galley.size().y * shrunk;
                    let at = pos2(room.left() - slid + to_caret, top);
                    let caret = Rect::from_min_size(at, vec2(scale.max(1.0), tall));
                    if ui.input(|i| i.time) % BLINKS < BLINKS / 2.0 {
                        inside.rect_filled(caret, 0.0, ink(*colour));
                    }
                    waving = true;
                    // Where the computer shows letters being put together.
                    ui.output_mut(|o| {
                        o.ime = Some(egui::output::IMEOutput {
                            purpose: egui::IMEPurpose::Normal,
                            rect,
                            cursor_rect: caret,
                            should_interrupt_composition: false,
                        });
                    });
                }
            }
            Shows::List { .. } => {}
        }
        let words = match &element.shows {
            Shows::Button { words, .. } | Shows::Text { words, .. } => {
                words_of(element, words, at.item)
            }
            _ => String::new(),
        };
        boxes.push(Drawn {
            element: at.element,
            rect: hit,
            item: at.item,
            words,
            fade: at.fade,
        });
    }
    if waving {
        ui.ctx().request_repaint();
    }
    boxes
}

/// How far a part has gone towards how it looks pointed at and pressed.
struct Reacting {
    /// How big it is now: 1 as made.
    size: f32,
    /// The colours it goes to, and how far.
    to: [Option<([f32; 4], f32)>; 2],
}

impl Reacting {
    /// `own`, its colour as made, as it is now.
    fn colour(&self, own: [f32; 4]) -> [f32; 4] {
        self.to.iter().flatten().fold(own, |from, (to, share)| {
            [0, 1, 2, 3].map(|n| from[n] + (to[n] - from[n]) * share)
        })
    }
}

/// Moves `element`, clicked in `rect` as `at` says, on towards how it looks
/// pointed at or pressed, or back, keeping how big it is by `id`.
fn react(
    ui: &Ui,
    element: &Element,
    at: &screens::Laid,
    rect: Rect,
    id: egui::Id,
    values: &Values<'_>,
    path: &impl Fn(&Element) -> String,
) -> Reacting {
    let reacts = element.reacts;
    // A button's own colour for being pointed at, unless it has a reaction's.
    let button = match &element.shows {
        Shows::Button { pointed, .. } => Some(*pointed),
        _ => None,
    };
    let plain = Reacting {
        size: 1.0,
        to: [None, None],
    };
    if (button.is_none() && reacts == screens::Reacts::default()) || values.still {
        return plain;
    }
    // One part lit at a time: the keys', if they're on one.
    let over = match values.on_button {
        Some(on) => on.item == at.item && on.part == path(element),
        None => ui
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|p| is_over(element, rect, p)),
    };
    let held = over
        && ui.input(|i| {
            let from = i.pointer.press_origin();
            i.pointer.primary_down() && from.is_some_and(|p| is_over(element, rect, p))
        });
    let towards = |name: &str, on: bool| {
        ui.ctx()
            .animate_bool_with_time(id.with(name), on, reacts.takes)
    };
    let (pointed, pressed) = (towards("pointed", over), towards("pressed", held));
    let size_of = |r: Option<screens::Reaction>| r.map(|r| r.size);
    let first = 1.0 + (size_of(reacts.pointed).unwrap_or(1.0) - 1.0) * pointed;
    let size = match size_of(reacts.pressed) {
        Some(to) => first + (to - first) * pressed,
        None => first,
    };
    ui.ctx().data_mut(|d| d.insert_temp(id, size));
    let colour_of = |r: Option<screens::Reaction>| r.and_then(|r| r.colour);
    let lit = colour_of(reacts.pointed).or(button);
    Reacting {
        size,
        to: [
            lit.map(|c| (c, pointed)),
            colour_of(reacts.pressed).map(|c| (c, pressed)),
        ],
    }
}

/// Whether `at` is on `element` drawn in `rect`: a shape by its outline, not
/// the box round it.
fn is_over(element: &Element, rect: Rect, at: egui::Pos2) -> bool {
    match &element.shows {
        Shows::Shape {
            points,
            closed,
            edge_width,
            ..
        } => {
            let line = outline(points, *closed, box_of(rect));
            rect.expand(edge_width + 2.0).contains(at)
                && is_on(&line, *closed, at.into(), edge_width / 2.0 + 2.0)
        }
        _ => rect.contains(at),
    }
}

/// `rect` as left, top, width and height.
pub(super) fn box_of(rect: Rect) -> [f32; 4] {
    [rect.left(), rect.top(), rect.width(), rect.height()]
}

/// Draws a shape by its `line`, filled if it has a `fill`, and edged.
pub(super) fn draw_shape(
    painter: &egui::Painter,
    line: &[[f32; 2]],
    fill: Option<Color32>,
    edge: egui::Stroke,
) {
    let points: Vec<egui::Pos2> = line.iter().map(|&p| p.into()).collect();
    let closed = fill.is_some();
    if let Some(fill) = fill.filter(|f| f.a() > 0) {
        let mut mesh = egui::Mesh::default();
        for point in &points {
            mesh.colored_vertex(*point, fill);
        }
        for [a, b, c] in triangles(line) {
            mesh.add_triangle(a, b, c);
        }
        painter.add(egui::Shape::mesh(mesh));
        // Its rim smoothed, where no edge covers it. A see-through one
        // would show twice there.
        if edge.width <= 0.0 && fill.a() == 255 {
            let rim = egui::Stroke::new(1.0, fill);
            painter.add(egui::Shape::closed_line(points.clone(), rim));
        }
    }
    if edge.width > 0.0 && points.len() > 1 {
        painter.add(match closed {
            true => egui::Shape::closed_line(points, edge),
            false => egui::Shape::line(points, edge),
        });
    }
}

/// Where the game's picture is on the screen: `resolution` pixels of it,
/// `per_unit` to a unit, its middle at `centre` in the world.
pub(super) fn frame_on_screen(
    view: &super::viewport::View,
    centre: [f32; 2],
    resolution: [u32; 2],
    per_unit: f32,
) -> Rect {
    let [x, y] = centre;
    let [w, h] = resolution.map(|v| v as f32 / per_unit / 2.0);
    Rect::from_two_pos(
        view.screen_of([x - w, y + h]),
        view.screen_of([x + w, y - h]),
    )
}

/// How a text's words are lettered: their size on the screen, colour
/// (where markup gives none) and fade, the font's families (plain and
/// bold), and which way its lines line up.
#[derive(Clone)]
pub(super) struct Lettering {
    size: f32,
    colour: Color32,
    fade: f32,
    families: (egui::FontFamily, egui::FontFamily),
    align: screens::Align,
    /// How many letters are out, while typing out: the rest keep their
    /// place unseen.
    typed: Option<usize>,
}

/// `words`, with their markup, laid out as `lettering` says: on one line,
/// or broken to `wrap`'s width, at most its rows, ending with "…" where
/// they run out.
pub(super) fn words_job(
    words: &str,
    lettering: &Lettering,
    wrap: Option<(f32, usize)>,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for (run, family, color) in styled_runs(words, lettering) {
        // Waving letters and pictures are drawn on their own over the
        // words (`draw_extras`): here they only keep their place.
        let color = if run.wave || run.icon.is_some() {
            Color32::TRANSPARENT
        } else {
            color
        };
        let words = if run.icon.is_some() {
            ICON_SPACE.to_string()
        } else {
            run.words
        };
        job.append(
            &words,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::new(lettering.size, family),
                color,
                ..Default::default()
            },
        );
    }
    job.halign = match lettering.align {
        screens::Align::Left => egui::Align::LEFT,
        screens::Align::Middle => egui::Align::Center,
        screens::Align::Right => egui::Align::RIGHT,
    };
    if let Some((width, rows)) = wrap {
        job.wrap.max_width = width.max(1.0);
        job.wrap.max_rows = rows.max(1);
        job.wrap.overflow_character = Some('…');
    }
    job
}

/// What stands in a picture's place among the words: a space as wide as a
/// letter is tall.
pub(super) const ICON_SPACE: char = '\u{2003}';

/// `words`' runs, each with the family and colour it's drawn in: a run
/// split where typing out has got to, and those not out yet unseen.
pub(super) fn styled_runs(
    words: &str,
    lettering: &Lettering,
) -> Vec<(screens::Run, egui::FontFamily, Color32)> {
    let mut left = lettering.typed.unwrap_or(usize::MAX);
    let mut found = Vec::new();
    for run in screens::runs(words) {
        let family = if run.bold {
            lettering.families.1.clone()
        } else {
            lettering.families.0.clone()
        };
        let color = match run.colour {
            Some([r, g, b, a]) => ink([r, g, b, a * lettering.fade]),
            None => lettering.colour,
        };
        let letters = run.letters();
        if letters <= left {
            left -= letters;
            found.push((run, family, color));
        } else if left == 0 || run.icon.is_some() {
            found.push((run, family, Color32::TRANSPARENT));
        } else {
            // Split where typing has got to.
            let at = run
                .words
                .char_indices()
                .nth(left)
                .map_or(run.words.len(), |(i, _)| i);
            let (out, not) = run.words.split_at(at);
            let shown = screens::Run {
                words: out.to_string(),
                ..run.clone()
            };
            let unseen = screens::Run {
                words: not.to_string(),
                ..run
            };
            found.push((shown, family.clone(), color));
            found.push((unseen, family, Color32::TRANSPARENT));
            left = 0;
        }
    }
    found
}

/// A letter drawn on its own over laid-out words: one that waves (its
/// family and colour), or a picture (by its name).
pub(super) enum Extra {
    Wave(egui::FontFamily, Color32),
    Icon(String),
}

/// Where laid-out words are drawn, and how much bigger than laid out.
#[derive(Clone, Copy)]
struct Placed {
    at: egui::Pos2,
    shrunk: f32,
}

/// Draws the waving letters and the pictures among `words`, laid out as
/// `galley` at `at` as `lettering` says, waving as the window's clock
/// goes. Each of the galley's letters is matched to the words' in
/// order, so letters a line break left out are passed over. Whether any
/// waved, so the caller can draw again soon.
fn draw_extras(
    brush: &Brush<'_>,
    ui: &Ui,
    Placed { at, shrunk }: Placed,
    galley: &egui::Galley,
    words: &str,
    lettering: &Lettering,
    pictures: &Pictures,
) -> bool {
    let painter = brush.painter;
    let time = ui.input(|i| i.time);
    // Every letter of the words, with what's drawn on its own.
    let mut letters: Vec<(char, Option<Extra>)> = Vec::new();
    for (run, family, color) in styled_runs(words, lettering) {
        // Not out yet: kept in place, unseen.
        let unseen = color == Color32::TRANSPARENT;
        if let Some(icon) = run.icon {
            letters.push((ICON_SPACE, (!unseen).then_some(Extra::Icon(icon))));
        } else if unseen {
            letters.extend(run.words.chars().map(|c| (c, None)));
        } else {
            for c in run.words.chars() {
                let extra = run.wave.then(|| Extra::Wave(family.clone(), color));
                letters.push((c, extra));
            }
        }
    }
    if letters.iter().all(|(_, e)| e.is_none()) {
        return false;
    }
    let mut next = 0;
    let mut waved = false;
    let mut count = 0usize;
    for row in &galley.rows {
        for glyph in &row.row.glyphs {
            while next < letters.len() && letters[next].0 != glyph.chr {
                next += 1;
            }
            let Some((c, extra)) = letters.get(next) else {
                return waved;
            };
            next += 1;
            count += 1;
            let top = row.pos.to_vec2() + vec2(glyph.pos.x, glyph.pos.y - glyph.font_ascent);
            let top = at + top * shrunk;
            match extra {
                Some(Extra::Wave(family, color)) => {
                    let lift = (time as f32 * 6.0 - count as f32 * 0.6).sin()
                        * lettering.size
                        * shrunk
                        * 0.15;
                    let letter = painter.layout_no_wrap(
                        c.to_string(),
                        egui::FontId::new(lettering.size, family.clone()),
                        *color,
                    );
                    brush.words(&letter, top + vec2(0.0, lift), shrunk, *color);
                    waved = true;
                }
                Some(Extra::Icon(name)) => {
                    let side = glyph.font_height.min(glyph.advance_width.max(1.0)) * shrunk;
                    let middle = vec2(glyph.advance_width, glyph.font_height) / 2.0;
                    let middle = top + middle * shrunk;
                    let rect = Rect::from_center_size(middle, vec2(side, side));
                    if let Some((texture, part)) = pictures.get(&(icon_key(name), None)) {
                        egui::Image::new((*texture, rect.size()))
                            .uv(*part)
                            .tint(Color32::WHITE.gamma_multiply(lettering.fade))
                            .texture_options(egui::TextureOptions::NEAREST)
                            .paint_at(ui, rect);
                    } else {
                        painter.rect_stroke(
                            rect,
                            0.0,
                            egui::Stroke::new(size::LINE, colour::TEXT_FAINT),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
                None => {}
            }
        }
    }
    waved
}

/// The words of `screen` (called `name`) that may have pictures among them,
/// as they're shown: those the game has `set` in place of its own, and an
/// item's in place of `{item}`.
pub(super) fn words_with_pictures(
    name: &str,
    screen: &Screen,
    set: Option<&game::bridge::ScreenState>,
) -> Vec<String> {
    const MARK: &str = "[icon=";
    let path = |element: &Element| format!("{name}.{}", element.name);
    let mut found = Vec::new();
    for element in &screen.elements {
        let (Shows::Text { words, .. } | Shows::Button { words, .. }) = &element.shows else {
            continue;
        };
        if let Some(own) = set.and_then(|set| set.item_words.get(&path(element))) {
            found.extend(own.iter().filter(|w| w.contains(MARK)).cloned());
            continue;
        }
        let words = set
            .and_then(|set| set.texts.get(&path(element)))
            .unwrap_or(words);
        let items = set
            .zip(screen.list_of(element))
            .and_then(|(set, list)| set.items.get(&path(list)));
        match items {
            Some(items) if words.contains("{item}") => {
                let with = |item: &String| words.contains(MARK) || item.contains(MARK);
                let shown = items.iter().filter(|item| with(item));
                found.extend(shown.map(|item| screens::with_item(words, Some(item))));
            }
            _ if words.contains(MARK) => found.push(words.clone()),
            _ => {}
        }
    }
    found
}

/// The key a picture among words is kept under in [`Pictures`].
pub(super) fn icon_key(name: &str) -> String {
    format!("icon: {name}")
}

/// A text's words laid out to fit `rect` as `fit` says: on one line,
/// broken to its width, made smaller until they fit its height too, or
/// ending with "…" where its height runs out.
pub(super) fn fitted(
    painter: &egui::Painter,
    words: &str,
    lettering: Lettering,
    fit: screens::Fit,
    rect: Rect,
) -> (std::sync::Arc<egui::Galley>, f32) {
    use screens::Fit;
    let width = rect.width();
    let rows_in = |lettering: &Lettering| {
        let line = painter
            .layout_job(words_job("Ag", lettering, None))
            .size()
            .y;
        ((rect.height() + 0.5) / line.max(1.0)).floor().max(1.0) as usize
    };
    match fit {
        Fit::OneLine => (
            painter.layout_job(words_job(words, &lettering, None)),
            lettering.size,
        ),
        Fit::Wrap => (
            painter.layout_job(words_job(words, &lettering, Some((width, usize::MAX)))),
            lettering.size,
        ),
        Fit::End => {
            let rows = rows_in(&lettering);
            (
                painter.layout_job(words_job(words, &lettering, Some((width, rows)))),
                lettering.size,
            )
        }
        Fit::Shrink => {
            // The biggest size, no bigger than its own, whose lines all
            // fit: halved and halved again between the least and its own.
            let fits = |size: f32| {
                let tried = Lettering {
                    size,
                    ..lettering.clone()
                };
                let galley =
                    painter.layout_job(words_job(words, &tried, Some((width, usize::MAX))));
                (galley.size().y <= rect.height() + 0.5, galley)
            };
            let (fit, galley) = fits(lettering.size);
            if fit {
                return (galley, lettering.size);
            }
            let (mut low, mut high) = (1.0_f32, lettering.size);
            for _ in 0..10 {
                let middle = (low + high) / 2.0;
                if fits(middle).0 {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            let small = Lettering {
                size: low,
                ..lettering
            };
            let rows = rows_in(&small);
            (
                painter.layout_job(words_job(words, &small, Some((width, rows)))),
                low,
            )
        }
    }
}

/// How solid what an empty text box says is, of its words' colour.
const HINT: f32 = 0.5;
/// How long a caret takes to go and come back, in seconds.
const BLINKS: f64 = 1.0;

/// How far a button's words stay from its top and bottom.
const ABOVE: f32 = 2.0;

/// A button's words as big as `lettering` asks, broken to `width`, and the
/// size they came to: smaller only where a word is wider than that by itself.
/// None for pictures alone, which nobody has to read.
fn as_asked(
    painter: &egui::Painter,
    words: &str,
    lettering: Lettering,
    width: f32,
) -> Option<(std::sync::Arc<egui::Galley>, f32)> {
    let whole = painter.layout_job(words_job(words, &lettering, None));
    if whole.job.text.trim().is_empty() {
        return None;
    }
    let mut widest = 1.0_f32;
    for row in &whole.rows {
        let mut from = None;
        for glyph in &row.glyphs {
            if glyph.chr.is_whitespace() {
                from = None;
                continue;
            }
            let start = *from.get_or_insert(glyph.pos.x);
            widest = widest.max(glyph.pos.x + glyph.advance_width - start);
        }
    }
    let width = width.max(1.0);
    let size = match widest > width {
        // A little less, as letters are set on whole pixels.
        true => lettering.size * width / widest * 0.97,
        false => lettering.size,
    };
    let lettering = Lettering { size, ..lettering };
    let wrap = Some((width + 0.5, usize::MAX));
    Some((painter.layout_job(words_job(words, &lettering, wrap)), size))
}

/// One part drawn by [`draw`]: which, its box on the screen (to click on), the list
/// item it's drawn for, and a text's or button's words as shown.
pub(super) struct Drawn {
    pub(super) element: usize,
    pub(super) rect: Rect,
    pub(super) item: Option<usize>,
    pub(super) words: String,
    /// How solid it was drawn: one faded right out takes no clicks.
    pub(super) fade: f32,
}

/// Whether game code hears `drawn`, a part of `screen`, clicked.
fn takes_clicks(screen: &Screen, drawn: &Drawn) -> bool {
    drawn.fade > 0.01 && screen.elements[drawn.element].heard().is_some()
}

/// What the mouse at `at` is on, among `drawn` parts of `screen` (called
/// `name`): the last drawn of those that take it (a panel, a pop-up, and
/// anything game code hears clicked), if any.
pub(super) fn on_screen(
    name: &str,
    screen: &Screen,
    drawn: &[Drawn],
    at: egui::Pos2,
) -> Option<game::input::OnScreen> {
    let keeps_clicks = drawn.iter().any(|d| takes_clicks(screen, d));
    drawn.iter().rev().find_map(|d| {
        let element = &screen.elements[d.element];
        let takes = element.is_box() || element.heard().is_some();
        (takes && d.fade > 0.01 && is_over(element, d.rect, at)).then(|| game::input::OnScreen {
            part: format!("{name}.{}", element.name),
            item: d.item,
            button: element.heard().map(|heard| match &element.shows {
                Shows::Button { .. } => (heard.to_string(), d.words.clone()),
                Shows::TextBox { .. } => {
                    let path = format!("{name}.{}", element.name);
                    (game::typing::heard_as(&path), element.name.clone())
                }
                _ => (heard.to_string(), element.name.clone()),
            }),
            keeps_clicks,
        })
    })
}

impl<'a> Values<'a> {
    /// What `state`, the game as it plays, says, in `fonts`.
    pub(super) fn of(
        state: &'a game::bridge::ScreenState,
        fonts: &'a super::screen_fonts::ScreenFonts,
    ) -> Self {
        Self {
            texts: Some(&state.texts),
            bars: Some(&state.bars),
            parts: Some(&state.parts),
            items: Some(&state.items),
            item_words: Some(&state.item_words),
            item_shown: Some(&state.item_shown),
            item_colours: Some(&state.item_colours),
            looks: Some(&state.looks),
            colours: Some(&state.colours),
            typing: Some(&state.typing),
            saves: Some(&state.save_pictures),
            fonts: Some(fonts),
            picked: None,
            gone: None,
            still: false,
            on_button: state.on_button.as_ref(),
            hints: Some(&state.hints),
            typing_in: state.typing_in.as_ref(),
        }
    }
}

impl Editor {
    /// The screens the game shows as `state` says, by name, the last on top.
    pub(super) fn screens_shown(&self, state: &game::bridge::ScreenState) -> Vec<(String, Screen)> {
        let mut screens: Vec<(String, Screen)> = self
            .play
            .shown_screens(|name| state.shown.iter().any(|n| n == name));
        // In the order shown: the level's own in its Level card's order,
        // then those code showed, the last on top.
        screens.sort_by_key(|(name, _)| state.shown.place(name));
        // Pictures game code or the engine shows in place of a part's own
        // (the dialogue box's portrait).
        for (name, screen) in &mut screens {
            for element in &mut screen.elements {
                if let Shows::Picture { picture, piece } = &mut element.shows
                    && let Some(id) = state.pictures.get(&format!("{name}.{}", element.name))
                {
                    picture.clone_from(id);
                    *piece = None;
                }
            }
        }
        // The keyboard a player types on, over them all.
        let keyboard = state.keyboard.as_deref().cloned();
        screens.extend(keyboard.map(|made| (game::keyboard::SCREEN.to_string(), made)));
        screens
    }

    /// While the game plays, the screens it shows drawn over the game's
    /// picture as the active camera sees it, with what game code set.
    /// `zoom` is how far the game's camera is zoomed in `view`, which the
    /// screens don't grow with, and `seen` how many game pixels it shows.
    pub(super) fn hud(&mut self, ui: &Ui, view: &super::viewport::View, zoom: f32, seen: [u32; 2]) {
        if !self.running() {
            return;
        }
        let per_unit = self.pixels.per_unit.max(1.0);
        let game = frame_on_screen(view, self.camera.centre, seen, per_unit * zoom);
        self.hud_in(ui, game, seen);
    }

    /// The screens the game shows, drawn in `game`, that shows `seen` game
    /// pixels.
    pub(super) fn hud_in(&mut self, ui: &Ui, game: Rect, seen: [u32; 2]) {
        self.held_mouse.needed = false;
        let Some(bridge) = &self.game else {
            return;
        };
        let (state, sizes) = (bridge.screen_state(), bridge.sizes());
        let screens = self.screens_shown(&state);
        if screens.is_empty() {
            // Nothing on the screens: clicks land on nothing.
            self.devices.set_on_screen(None);
            return;
        }
        let mut pictures = self.screen_pictures(ui.ctx(), &screens, Some(&state));
        self.add_save_pictures(ui.ctx(), &state, &mut pictures);
        let resolution = self.pixels.resolution;
        let frame = Frame {
            rect: game,
            resolution,
            seen,
            dots: ui.ctx().pixels_per_point(),
            sizes,
        };
        let values = Values::of(&state, &self.screen_fonts);
        let pointer = ui
            .ctx()
            .pointer_latest_pos()
            .filter(|p| game.contains(*p) && self.front() == Front::Game)
            .filter(|_| !self.held_mouse.is_held());
        let (mut on, mut needed) = (None, false);
        for (name, screen) in &screens {
            let drawn = draw(ui, &frame, name, screen, &pictures, &values);
            needed |= drawn.iter().any(|d| takes_clicks(screen, d));
            if let Some(at) = pointer
                && let Some(mut found) = on_screen(name, screen, &drawn, at)
            {
                // A later screen is drawn over an earlier one.
                let under = on.take();
                found.keeps_clicks |= under.is_some_and(|u: game::input::OnScreen| u.keeps_clicks);
                on = Some(found);
            }
        }
        self.held_mouse.needed = needed;
        self.devices.set_on_screen(on);
    }

    /// The ID of the first picture with a piece called `piece`.
    fn picture_with(&self, piece: &str) -> Option<String> {
        let mut pictures = self.library.as_ref()?.pictures();
        let entry = pictures.find(|e| e.pieces.iter().any(|p| p.name == piece))?;
        Some(entry.id.as_ref()?.as_str().to_string())
    }

    /// The pictures `screens` show, ready to draw: each the whole picture
    /// or the piece named. A missing picture or piece is left out, and
    /// drawn as an outline. `set` is what the game has set on them, whose
    /// words can have pictures the screens' own don't.
    pub(super) fn screen_pictures(
        &mut self,
        ctx: &egui::Context,
        screens: &[(String, Screen)],
        set: Option<&game::bridge::ScreenState>,
    ) -> Pictures {
        let mut wanted: Vec<(String, Option<String>)> = screens
            .iter()
            .flat_map(|(_, s)| s.elements.iter())
            .filter_map(|e| match &e.shows {
                Shows::Picture { picture, piece } if !picture.is_empty() => {
                    Some((picture.clone(), piece.clone()))
                }
                _ => None,
            })
            .collect();
        // Pictures among words (`[icon=Coin]`, `[icon=Ui.Coin]`), by the
        // picture's name: kept under their own key, `icon_key`.
        let words: Vec<String> = screens
            .iter()
            .flat_map(|(name, screen)| words_with_pictures(name, screen, set))
            .collect();
        // Every picture's name, only looked up when words name one.
        let named = match words.is_empty() {
            true => Vec::new(),
            false => self.picture_choices(),
        };
        let mut icons: Vec<(String, String, Option<String>)> = Vec::new();
        for words in words {
            for run in screens::runs(&words) {
                let Some(icon) = run.icon else {
                    continue;
                };
                let (picture, piece) = match icon.split_once('.') {
                    Some((picture, piece)) => (picture, Some(piece.to_string())),
                    None => (icon.as_str(), None),
                };
                if icons.iter().any(|(n, _, _)| *n == icon) {
                    continue;
                }
                let whole = named.iter().skip(1).find(|(_, name)| name == picture);
                if let Some((key, _)) = whole {
                    icons.push((icon.clone(), key.clone(), piece));
                } else if piece.is_none()
                    && let Some(key) = self.picture_with(&icon)
                {
                    icons.push((icon.clone(), key, Some(icon.clone())));
                }
            }
        }
        wanted.extend(
            icons
                .iter()
                .map(|(_, key, piece)| (key.clone(), piece.clone())),
        );
        let mut found = Pictures::new();
        for (picture, piece) in wanted {
            let Some(id) = AssetId::parse(&picture) else {
                continue;
            };
            let Some((texture, [w, h])) = self.full_texture(ctx, &id) else {
                continue;
            };
            let part = match &piece {
                None => Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Some(name) => {
                    let Some(cut) = self.pieces_of(&picture).iter().find(|p| &p.name == name)
                    else {
                        continue;
                    };
                    let [x, y, pw, ph] = cut.rect().map(|v| v as f32);
                    let [w, h] = [w.max(1) as f32, h.max(1) as f32];
                    Rect::from_min_size(pos2(x / w, y / h), vec2(pw / w, ph / h))
                }
            };
            found.insert((picture, piece), (texture, part));
        }
        for (icon, key, piece) in icons {
            if let Some(seen) = found.get(&(key, piece)).copied() {
                found.insert((icon_key(&icon), None), seen);
            }
        }
        found
    }
}

#[cfg(test)]
#[path = "screen_draw_tests.rs"]
mod tests;
