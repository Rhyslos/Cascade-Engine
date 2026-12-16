//! The Screen page (roadmap step 47): a screen file (`.vscreen`) opened on
//! a tab of its own, as the mock-up the project lead approved: its
//! elements listed down the left (+ Text, + Picture, + Bar), the game's
//! picture in the middle with the screen drawn on it (a click picks an
//! element, a drag moves it), and the picked element's settings on the
//! right. Every change is saved at once, as the clips page's are.
//!
//! `draw` draws a screen over a picture of the game, here and over the
//! game while it plays (`viewport.rs`).

use super::Editor;
use super::properties::{chosen_piece, piece_names};
use super::steps::Steps;
use crate::library::AssetId;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use game::screens::{self, Element, Pin, Screen, Shows};
use std::collections::HashMap;

/// A screen open on its tab.
#[derive(Debug)]
pub(crate) struct OpenScreen {
    /// Its place in the project.
    path: String,
    /// Its name, as game code names it.
    name: String,
    screen: Screen,
    /// The element picked, by its place in the list.
    picked: Option<usize>,
    /// The picked element's name as it's being typed, and why it can't be.
    typed: Option<(String, Option<String>)>,
    /// Earlier and undone versions, for undo and redo.
    steps: Steps<Screen>,
}

impl OpenScreen {
    /// Its name, for its tab.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// Whether there's a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }

    /// Undoes (`back`) or redoes the last change; whether there was one.
    /// What's picked stays within the screen.
    pub(super) fn step(&mut self, back: bool) -> bool {
        if !self.steps.step(back, &mut self.screen) {
            return false;
        }
        self.picked = self.picked.filter(|&at| at < self.screen.elements.len());
        self.typed = None;
        true
    }
}

/// What a screen shows from the game while it plays: the words set on a
/// text and a bar's value and most, by the element's path (`Hud.Gold`).
#[derive(Default)]
pub(super) struct Values<'a> {
    pub(super) texts: Option<&'a std::collections::BTreeMap<String, String>>,
    pub(super) bars: Option<&'a std::collections::BTreeMap<String, (f64, f64)>>,
    pub(super) parts: Option<&'a std::collections::BTreeMap<String, bool>>,
    pub(super) items: Option<&'a std::collections::BTreeMap<String, Vec<String>>>,
    pub(super) looks: Option<&'a std::collections::BTreeMap<String, screens::PartLook>>,
    /// Texts typing out, by path.
    pub(super) typing: Option<&'a std::collections::BTreeMap<String, game::bridge::Typing>>,
    /// The project's fonts the window has.
    pub(super) fonts: Option<&'a super::screen_fonts::ScreenFonts>,
    /// In the Screen page, the part picked: a hidden part is drawn while
    /// it, or a part in it, is picked.
    pub(super) picked: Option<usize>,
}

/// The pictures screens show, ready to draw: by picture and piece, its
/// texture and the part of it shown (0 to 1 each way).
pub(super) type Pictures = HashMap<(String, Option<String>), (egui::TextureId, Rect)>;

/// An egui colour from a screen's.
fn ink(rgba: [f32; 4]) -> Color32 {
    let [r, g, b, a] = rgba.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Draws `screen` (called `name`) over the game's picture at `game`, a
/// picture `resolution` game pixels across: laid out on its design size
/// (the game's if it has none), scaled to fit and centred. Pictures come
/// from `pictures` (by picture and piece); texts, bars, parts and lists
/// show what `values` says, or as written; a list shows three items as
/// made, while nothing has set them. What was drawn, in order (a list's
/// parts once for each item).
pub(super) fn draw(
    ui: &Ui,
    game: Rect,
    resolution: [u32; 2],
    name: &str,
    screen: &Screen,
    pictures: &Pictures,
    values: &Values<'_>,
) -> Vec<Drawn> {
    let design = screen.design.unwrap_or(resolution).map(|v| v.max(1) as f32);
    let (scale, gap) = screens::fit(screen.design, resolution, [game.width(), game.height()]);
    let scale = scale.max(0.001);
    let origin = game.min + vec2(gap[0], gap[1]);
    let painter = ui.painter().with_clip_rect(game);
    let path = |element: &Element| format!("{name}.{}", element.name);
    // The list an element is in, if any, to find its item's words.
    let list_of = |element: &Element| -> Option<&Element> {
        let mut up = element.parent.as_deref();
        for _ in 0..screen.elements.len() {
            let parent = screen
                .elements
                .iter()
                .find(|e| Some(e.name.as_str()) == up)?;
            if matches!(parent.shows, Shows::List { .. }) {
                return Some(parent);
            }
            up = parent.parent.as_deref();
        }
        None
    };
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
        let item = list_of(element).zip(item);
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
    let text_size = |element: &Element, item: Option<usize>| -> [f32; 2] {
        match &element.shows {
            Shows::Text {
                words,
                text_size,
                font,
                ..
            } => {
                let galley = painter.layout_job(words_job(
                    &words_of(element, words, item),
                    &Lettering {
                        size: (text_size * scale).max(1.0),
                        colour: Color32::WHITE,
                        fade: 1.0,
                        families: families(font),
                        align: screens::Align::Left,
                        typed: None,
                    },
                    None,
                ));
                [galley.size().x / scale, galley.size().y / scale]
            }
            _ => [0.0, 0.0],
        }
    };
    let shown = |element: &Element| match values.parts {
        Some(parts) => parts
            .get(&path(element))
            .copied()
            .unwrap_or(!element.hidden),
        None => {
            !element.hidden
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
    let look = |element: &Element| {
        values
            .looks
            .and_then(|l| l.get(&path(element)).copied())
            .unwrap_or_default()
    };
    let laid = screen.layout(
        design,
        &screens::Asks {
            text_size: &text_size,
            shown: &shown,
            items: &items,
            look: &look,
        },
    );
    let pointer = ui.ctx().pointer_hover_pos();
    let mut waving = false;
    let mut boxes = Vec::with_capacity(laid.len());
    for at in laid {
        let element = &screen.elements[at.element];
        let [x, y, w, h] = at.rect;
        let rect = Rect::from_min_size(origin + vec2(x, y) * scale, vec2(w, h) * scale);
        // Faded and scaled with what it sits in, as game code set them.
        let ink = |c: [f32; 4]| ink([c[0], c[1], c[2], c[3] * at.fade]);
        let scale = scale * at.scale;
        match &element.shows {
            Shows::Text {
                words,
                text_size,
                colour,
                font,
                fit,
                align,
                typing,
                ..
            } => {
                // While the game types it out, only the letters out yet.
                let typed = (*typing > 0.0)
                    .then(|| values.typing.and_then(|t| t.get(&path(element))))
                    .flatten()
                    .map(|t| t.shown);
                let lettering = Lettering {
                    size: (text_size * scale).max(1.0),
                    colour: ink(*colour),
                    fade: at.fade,
                    families: families(font),
                    align: *align,
                    typed,
                };
                let words = words_of(element, words, at.item);
                let shade = lettering.colour;
                let (galley, size) = fitted(&painter, &words, lettering.clone(), *fit, rect);
                let x = match align {
                    screens::Align::Left => rect.left(),
                    screens::Align::Middle => rect.center().x,
                    screens::Align::Right => rect.right(),
                };
                let origin = pos2(x, rect.top());
                painter.galley(origin, galley.clone(), shade);
                let lettering = Lettering { size, ..lettering };
                waving |= draw_extras(&painter, ui, origin, &galley, &words, &lettering, pictures);
            }
            Shows::Picture { picture, piece } => {
                match pictures.get(&(picture.clone(), piece.clone())) {
                    Some((texture, part)) => {
                        egui::Image::new((*texture, rect.size()))
                            .uv(*part)
                            .tint(Color32::WHITE.gamma_multiply(at.fade))
                            .texture_options(egui::TextureOptions::NEAREST)
                            .paint_at(ui, rect);
                    }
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
            Shows::Bar { fill, back, .. } => {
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
                painter.rect_filled(rect, 0.0, ink(*back));
                let filled = rect.with_max_x(rect.left() + rect.width() * share);
                painter.rect_filled(filled, 0.0, ink(*fill));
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
                painter.rect(
                    rect,
                    corners * scale,
                    ink(*fill),
                    egui::Stroke::new(edge_width * scale, ink(*edge)),
                    egui::StrokeKind::Inside,
                );
            }
            Shows::Button {
                words,
                text_size,
                colour,
                font,
                fill,
                pointed,
                corners,
                ..
            } => {
                let over = pointer.is_some_and(|p| rect.contains(p));
                let back = if over { pointed } else { fill };
                painter.rect_filled(rect, corners * scale, ink(*back));
                let lettering = Lettering {
                    size: (text_size * scale).max(1.0),
                    colour: ink(*colour),
                    fade: at.fade,
                    families: families(font),
                    align: screens::Align::Middle,
                    typed: None,
                };
                let words = words_of(element, words, at.item);
                let galley = painter.layout_job(words_job(&words, &lettering, None));
                let top = rect.center().y - galley.size().y / 2.0;
                let origin = pos2(rect.center().x, top);
                painter.galley(origin, galley.clone(), lettering.colour);
                waving |= draw_extras(&painter, ui, origin, &galley, &words, &lettering, pictures);
            }
            Shows::List { .. } => {}
        }
        let words = match &element.shows {
            Shows::Button { words, .. } => words_of(element, words, at.item),
            _ => String::new(),
        };
        boxes.push(Drawn {
            element: at.element,
            rect,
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

/// How a text's words are lettered: their size on the screen, colour
/// (where markup gives none) and fade, the font's families (plain and
/// bold), and which way its lines line up.
#[derive(Clone)]
struct Lettering {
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
fn words_job(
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
const ICON_SPACE: char = '\u{2003}';

/// `words`' runs, each with the family and colour it's drawn in: a run
/// split where typing out has got to, and those not out yet unseen.
fn styled_runs(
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
enum Extra {
    Wave(egui::FontFamily, Color32),
    Icon(String),
}

/// Draws the waving letters and the pictures among `words`, laid out as
/// `galley` at `at` as `lettering` says, waving as the window's clock
/// goes. Each of the galley's letters is matched to the words' in
/// order, so letters a line break left out are passed over. Whether any
/// waved, so the caller can draw again soon.
fn draw_extras(
    painter: &egui::Painter,
    ui: &Ui,
    at: egui::Pos2,
    galley: &egui::Galley,
    words: &str,
    lettering: &Lettering,
    pictures: &Pictures,
) -> bool {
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
            let top = at + row.pos.to_vec2() + vec2(glyph.pos.x, glyph.pos.y - glyph.font_ascent);
            match extra {
                Some(Extra::Wave(family, color)) => {
                    let lift =
                        (time as f32 * 6.0 - count as f32 * 0.6).sin() * lettering.size * 0.15;
                    let letter = painter.layout_no_wrap(
                        c.to_string(),
                        egui::FontId::new(lettering.size, family.clone()),
                        *color,
                    );
                    painter.galley(top + vec2(0.0, lift), letter, *color);
                    waved = true;
                }
                Some(Extra::Icon(name)) => {
                    let side = glyph.font_height.min(glyph.advance_width.max(1.0));
                    let middle = top + vec2(glyph.advance_width / 2.0, glyph.font_height / 2.0);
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

/// The key a picture among words is kept under in [`Pictures`].
fn icon_key(name: &str) -> String {
    format!("icon: {name}")
}

/// A text's words laid out to fit `rect` as `fit` says: on one line,
/// broken to its width, made smaller until they fit its height too, or
/// ending with "…" where its height runs out.
fn fitted(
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

/// One part drawn by [`draw`]: which, its box on the screen, the list
/// item it's drawn for, and a button's words as shown.
pub(super) struct Drawn {
    pub(super) element: usize,
    pub(super) rect: Rect,
    pub(super) item: Option<usize>,
    pub(super) words: String,
    /// How solid it was drawn: one faded right out takes no clicks.
    pub(super) fade: f32,
}

/// What the mouse at `at` is on, among `drawn` parts of `screen` (called
/// `name`): the last drawn of those that take it (a panel, a button or a
/// pop-up), if any.
pub(super) fn on_screen(
    name: &str,
    screen: &Screen,
    drawn: &[Drawn],
    at: egui::Pos2,
) -> Option<game::input::OnScreen> {
    drawn.iter().rev().find_map(|d| {
        let element = &screen.elements[d.element];
        let takes = matches!(
            element.shows,
            Shows::Panel { .. } | Shows::Button { .. } | Shows::Popup { .. }
        );
        (takes && d.fade > 0.01 && d.rect.contains(at)).then(|| game::input::OnScreen {
            part: format!("{name}.{}", element.name),
            item: d.item,
            button: match &element.shows {
                Shows::Button { heard, .. } => Some((heard.clone(), d.words.clone())),
                _ => None,
            },
        })
    })
}

impl Editor {
    /// While the game plays, the screens it shows drawn over the game's
    /// picture as the active camera sees it, with what game code set.
    pub(super) fn hud(&mut self, ui: &Ui, view: &super::viewport::View) {
        if !self.running() {
            return;
        }
        let Some(bridge) = &self.game else {
            return;
        };
        let state = bridge.screen_state();
        let mut screens: Vec<(String, Screen)> = self
            .play
            .screens()
            .into_iter()
            .filter(|(name, _)| state.shown.contains(name))
            .collect();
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
        if screens.is_empty() {
            return;
        }
        let pictures = self.screen_pictures(ui.ctx(), screens.iter().map(|(_, s)| s));
        let per_unit = self.pixels.per_unit.max(1.0);
        let resolution = self.pixels.resolution;
        let half = [
            resolution[0] as f32 / per_unit / 2.0,
            resolution[1] as f32 / per_unit / 2.0,
        ];
        let [x, y] = self.camera.centre;
        let game = Rect::from_two_pos(
            view.screen_of([x - half[0], y + half[1]]),
            view.screen_of([x + half[0], y - half[1]]),
        );
        let values = Values {
            texts: Some(&state.texts),
            bars: Some(&state.bars),
            parts: Some(&state.parts),
            items: Some(&state.items),
            looks: Some(&state.looks),
            typing: Some(&state.typing),
            fonts: Some(&self.screen_fonts),
            picked: None,
        };
        let pointer = ui
            .ctx()
            .pointer_latest_pos()
            .filter(|p| game.contains(*p) && self.front_game);
        let mut on = None;
        for (name, screen) in &screens {
            let drawn = draw(ui, game, resolution, name, screen, &pictures, &values);
            if let Some(at) = pointer
                && let Some(found) = on_screen(name, screen, &drawn, at)
            {
                // A later screen is drawn over an earlier one.
                on = Some(found);
            }
        }
        self.devices.set_on_screen(on);
    }

    /// The pictures `screens` show, ready to draw: each the whole picture
    /// or the piece named. A missing picture or piece is left out, and
    /// drawn as an outline.
    pub(super) fn screen_pictures<'a>(
        &mut self,
        ctx: &egui::Context,
        screens: impl Iterator<Item = &'a Screen>,
    ) -> Pictures {
        let screens: Vec<&Screen> = screens.collect();
        let mut wanted: Vec<(String, Option<String>)> = screens
            .iter()
            .flat_map(|s| s.elements.iter())
            .filter_map(|e| match &e.shows {
                Shows::Picture { picture, piece } if !picture.is_empty() => {
                    Some((picture.clone(), piece.clone()))
                }
                _ => None,
            })
            .collect();
        // Pictures among words (`[icon=Coin]`, `[icon=Ui.Coin]`), by the
        // picture's name: kept under their own key, `icon_key`.
        let named: Vec<(String, String)> = self.picture_choices();
        let mut icons: Vec<(String, String, Option<String>)> = Vec::new();
        for element in screens.iter().flat_map(|s| s.elements.iter()) {
            let (Shows::Text { words, .. } | Shows::Button { words, .. }) = &element.shows else {
                continue;
            };
            for run in screens::runs(words) {
                let Some(icon) = run.icon else {
                    continue;
                };
                let (picture, piece) = match icon.split_once('.') {
                    Some((picture, piece)) => (picture, Some(piece.to_string())),
                    None => (icon.as_str(), None),
                };
                if let Some((key, _)) = named.iter().skip(1).find(|(_, name)| name == picture)
                    && !icons.iter().any(|(n, _, _)| *n == icon)
                {
                    icons.push((icon.clone(), key.clone(), piece));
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

    /// Opens the screen at `path` in the project on its tab.
    pub(super) fn open_screen(&mut self, path: &str) {
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let full = library.full_path(entry);
        let name = entry.stem().to_string();
        match crate::files::read_text(&full, screens::MAX_BYTES)
            .and_then(|text| screens::read(&text).map_err(|e| e.0))
        {
            Ok(screen) => {
                self.screen_page = Some(OpenScreen {
                    path: path.to_string(),
                    name,
                    screen,
                    picked: None,
                    typed: None,
                    steps: Steps::default(),
                });
                self.front_screen = true;
                self.front_clips = false;
                self.front_game = false;
                self.front_skeleton = false;
                self.front_settings = false;
                self.front_table = None;
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a new screen in the Library's folder, "Screen" (or
    /// "Screen2"…), with a text on it, and opens it.
    pub(super) fn new_screen_file(&mut self) {
        let Some(library) = &mut self.library else {
            return;
        };
        let folder = self.library_panel.folder.clone();
        let extension = screens::EXTENSION;
        let mut name = format!("Screen.{extension}");
        let mut n = 2;
        while library.root().join(&folder).join(&name).exists() {
            name = format!("Screen{n}.{extension}");
            n += 1;
        }
        let full = library.root().join(&folder).join(&name);
        let screen = Screen {
            design: None,
            elements: vec![Element::text("Title")],
        };
        if let Err(why) = std::fs::write(&full, screens::write(&screen)) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        self.message = Some(format!("Made {name}"));
        self.open_screen(&path);
    }

    /// Undoes (`back`) or redoes a change to the open screen, saving it;
    /// what the status bar says.
    pub(super) fn step_screen(&mut self, back: bool) -> String {
        let Some(page) = &mut self.screen_page else {
            return String::new();
        };
        let done = page.step(back);
        let name = page.name.clone();
        if done {
            self.save_screen();
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the open screen at once.
    fn save_screen(&mut self) {
        let (Some(page), Some(library)) = (&self.screen_page, &self.library) else {
            return;
        };
        let full = library.root().join(&page.path);
        if let Err(why) = std::fs::write(&full, screens::write(&page.screen)) {
            self.message = Some(format!("Couldn't save {}: {why}", page.name));
        }
    }

    /// Draws the Screen page over `area`.
    pub(super) fn screen_page(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let shown: Vec<Screen> = self.screen_page.iter().map(|p| p.screen.clone()).collect();
        let pictures = self.screen_pictures(ui.ctx(), shown.iter());
        let picture_choices = self.picture_choices();
        let sounds: Vec<String> = self
            .library
            .as_ref()
            .map(|l| {
                super::code_cards::sound_files(l)
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect()
            })
            .unwrap_or_default();
        let resolution = self.pixels.resolution;
        // The pieces of the picked element's picture, for its Piece row.
        let picked_picture = self.screen_page.as_ref().and_then(|page| {
            match &page.screen.elements.get(page.picked?)?.shows {
                Shows::Picture { picture, .. } => Some(picture.clone()),
                _ => None,
            }
        });
        let pieces: Vec<String> = picked_picture
            .map(|key| {
                self.pieces_of(&key)
                    .iter()
                    .map(|p| p.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let Some(page) = &mut self.screen_page else {
            return;
        };
        let before = page.screen.clone();
        let list_w = size::CLIPS_LIST_W.min(area.width() / 4.0);
        let settings_w = size::CLIPS_SETTINGS_W.min(area.width() / 3.0);
        let list = Rect::from_min_max(area.min, pos2(area.left() + list_w, area.bottom()));
        let settings = Rect::from_min_max(pos2(area.right() - settings_w, area.top()), area.max);
        let middle = Rect::from_min_max(
            pos2(list.right(), area.top()),
            pos2(settings.left(), area.bottom()),
        );
        let line = egui::Stroke::new(size::LINE, colour::LINE);
        ui.painter().vline(list.right(), area.y_range(), line);
        ui.painter().vline(settings.left(), area.y_range(), line);
        element_list(ui, list, page);
        let fonts = &self.screen_fonts;
        canvas(ui, middle, resolution, page, &pictures, fonts);
        let mut side =
            ui.new_child(egui::UiBuilder::new().max_rect(settings.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("screen settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                settings_card(ui, page, &picture_choices, &pieces, fonts.names(), &sounds);
            });
        // A drag or a field being typed in is one step, noted as it ends.
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let changed = page.screen != before;
        page.steps.watch(before, &page.screen, settled);
        if changed {
            self.save_screen();
        }
    }
}

/// The parts down the left, each under the one it sits in: a row each (a
/// click picks it), then a button to add each kind.
fn element_list(ui: &mut Ui, area: Rect, page: &mut OpenScreen) {
    let head = crate::ui::frame::column_head(
        ui,
        area,
        "Elements",
        "",
        &page.screen.elements.len().to_string(),
    );
    let mut inside =
        ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
    inside.spacing_mut().item_spacing.y = 0.0;
    for at in tree_order(&page.screen) {
        let element = &page.screen.elements[at];
        let (row, response) = inside.allocate_exact_size(
            vec2(inside.available_width(), size::TREE_ROW_H),
            Sense::click(),
        );
        let picked = page.picked == Some(at);
        if picked {
            inside
                .painter()
                .rect_filled(row, size::radius::SMALL, colour::SELECT_ROW);
        } else if response.hovered() {
            inside
                .painter()
                .rect_filled(row, size::radius::SMALL, colour::ROW_HOVER);
        }
        let kind = match element.shows {
            Shows::Text { .. } => "Text",
            Shows::Picture { .. } => "Picture",
            Shows::Bar { .. } => "Bar",
            Shows::Panel { .. } => "Panel",
            Shows::Button { .. } => "Button",
            Shows::List { .. } => "List",
            Shows::Popup { .. } => "Pop-up",
        };
        let words = row.shrink2(vec2(size::GAP, 0.0));
        let indent = depth(&page.screen, at).min(8) as f32 * size::TREE_LEVEL;
        widgets::words(
            &inside,
            words.with_min_x(words.min.x + indent),
            Align2::LEFT_CENTER,
            &element.name,
            text::row(),
            colour::TEXT_PRIMARY,
        );
        widgets::words(
            &inside,
            words,
            Align2::RIGHT_CENTER,
            kind,
            text::small(),
            colour::TEXT_META,
        );
        if response.clicked() {
            page.picked = Some(at);
            page.typed = None;
        }
    }
    inside.add_space(size::CARD_GAP);
    let full = page.screen.elements.len() >= screens::MOST_ELEMENTS;
    inside.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(size::ROW_GAP, size::ROW_GAP);
        let mut add = None;
        if widgets::dashed_button(ui, "+ Text").clicked() {
            add = Some(Element::text(&page.screen.free_name("Text")));
        }
        if widgets::dashed_button(ui, "+ Picture").clicked() {
            add = Some(Element::picture(&page.screen.free_name("Picture")));
        }
        if widgets::dashed_button(ui, "+ Bar").clicked() {
            add = Some(Element::bar(&page.screen.free_name("Bar")));
        }
        if widgets::dashed_button(ui, "+ Panel").clicked() {
            add = Some(Element::panel(&page.screen.free_name("Panel")));
        }
        if widgets::dashed_button(ui, "+ Button").clicked() {
            add = Some(Element::button(&page.screen.free_name("Button")));
        }
        if widgets::dashed_button(ui, "+ List").clicked() {
            add = Some(Element::list(&page.screen.free_name("List")));
        }
        if widgets::dashed_button(ui, "+ Pop-up").clicked() {
            add = Some(Element::popup(&page.screen.free_name("Popup")));
        }
        if let Some(mut element) = add.filter(|_| !full) {
            // A new part goes in the panel, list or pop-up picked; a
            // pop-up always on the screen itself.
            let holder = page
                .picked
                .and_then(|at| page.screen.elements.get(at))
                .filter(|h| holds(h) && !matches!(element.shows, Shows::Popup { .. }))
                .map(|h| h.name.clone());
            if !matches!(element.shows, Shows::Popup { .. }) {
                // Each new one a line below the last, so none hides another.
                let below = (page.screen.elements.len() % 10) as f32 * 14.0;
                element.offset = if holder.is_some() {
                    [8.0, 8.0]
                } else {
                    [8.0, 8.0 + below]
                };
            }
            element.parent = holder;
            page.screen.elements.push(element);
            page.picked = Some(page.screen.elements.len() - 1);
            page.typed = None;
        }
    });
}

/// The font row: the editor's own, or one of the project's `fonts` (a font
/// that's gone still shown, by name, until another is picked).
fn font_row(ui: &mut Ui, font: &mut String, fonts: &[String]) {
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
fn share_row(ui: &mut Ui, label: &str, share: &mut [f32; 2]) {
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
fn design_card(ui: &mut Ui, page: &mut OpenScreen) {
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
    });
}

/// Whether other parts can sit in `element`: a panel, a list or a pop-up.
fn holds(element: &Element) -> bool {
    matches!(
        element.shows,
        Shows::Panel { .. } | Shows::List { .. } | Shows::Popup { .. }
    )
}

/// `screen`'s parts in the order the list shows them: each after the one
/// it sits in, in the file's order; a part sitting in a loop of parts, or
/// in one that isn't there, on the screen.
fn tree_order(screen: &Screen) -> Vec<usize> {
    let count = screen.elements.len();
    let parent = |at: usize| {
        screen.elements[at]
            .parent
            .as_deref()
            .and_then(|n| screen.elements.iter().position(|e| e.name == n))
            .filter(|p| !holds_part(screen, at, *p))
    };
    let mut order = Vec::with_capacity(count);
    let mut stack: Vec<usize> = (0..count)
        .filter(|at| parent(*at).is_none())
        .rev()
        .collect();
    while let Some(at) = stack.pop() {
        order.push(at);
        stack.extend((0..count).filter(|c| parent(*c) == Some(at)).rev());
    }
    order
}

/// How deep `at` sits in other parts of `screen`: 0 on the screen.
fn depth(screen: &Screen, at: usize) -> usize {
    let mut up = screen.elements[at].parent.as_deref();
    let mut deep = 0;
    while let Some(name) = up
        && deep < screen.elements.len()
    {
        let Some(parent) = screen.elements.iter().find(|e| e.name == name) else {
            break;
        };
        deep += 1;
        up = parent.parent.as_deref();
    }
    deep
}

/// Whether `at` is `inner` or holds it, in `screen`.
fn holds_part(screen: &Screen, at: usize, inner: usize) -> bool {
    let mut now = inner;
    for _ in 0..=screen.elements.len() {
        if now == at {
            return true;
        }
        let Some(up) = screen.elements[now].parent.as_deref() else {
            return false;
        };
        match screen.elements.iter().position(|e| e.name == up) {
            Some(next) => now = next,
            None => return false,
        }
    }
    false
}

/// The game's picture in the middle, the screen drawn on it: a click
/// picks an element, a drag moves the picked one.
fn canvas(
    ui: &mut Ui,
    area: Rect,
    resolution: [u32; 2],
    page: &mut OpenScreen,
    pictures: &Pictures,
    fonts: &super::screen_fonts::ScreenFonts,
) {
    let room = area.shrink(size::CARD_GAP * 2.0);
    let [w, h] = page
        .screen
        .design
        .unwrap_or(resolution)
        .map(|v| v.max(1) as f32);
    let scale = (room.width() / w).min(room.height() / h).max(0.01);
    let game = Rect::from_center_size(room.center(), vec2(w, h) * scale);
    let response = ui.interact(game, ui.id().with("screen canvas"), Sense::click_and_drag());
    ui.painter().rect_filled(game, 0.0, colour::VIEWPORT);
    ui.painter().rect_stroke(
        game,
        0.0,
        egui::Stroke::new(size::LINE, colour::STRONG_LINE),
        egui::StrokeKind::Outside,
    );
    let boxes = draw(
        ui,
        game,
        resolution,
        &page.name,
        &page.screen,
        pictures,
        &Values {
            picked: page.picked,
            fonts: Some(fonts),
            ..Values::default()
        },
    );
    for drawn in boxes.iter().filter(|d| Some(d.element) == page.picked) {
        ui.painter().rect_stroke(
            drawn.rect.expand(1.0),
            0.0,
            egui::Stroke::new(size::LINE, colour::ACCENT),
            egui::StrokeKind::Outside,
        );
    }
    // Picked where the press began: a drag has moved on by the time it
    // counts as one.
    if (response.clicked() || response.drag_started())
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        page.picked = boxes
            .iter()
            .rev()
            .find(|d| d.rect.contains(at))
            .map(|d| d.element);
        page.typed = None;
    }
    if response.dragged()
        && let Some(at) = page.picked
        && let Some(element) = page.screen.elements.get_mut(at)
    {
        let moved = response.drag_delta() / scale;
        let [across, down] = pin_ways(element.pin);
        element.offset[0] = (element.offset[0] + moved.x * across).round();
        element.offset[1] = (element.offset[1] + moved.y * down).round();
    }
}

/// Which way an offset goes for a move right and down, at `pin`: from a
/// right or bottom edge, an offset points the other way.
fn pin_ways(pin: Pin) -> [f32; 2] {
    let across = match pin {
        Pin::TopRight | Pin::Right | Pin::BottomRight => -1.0,
        _ => 1.0,
    };
    let down = match pin {
        Pin::BottomLeft | Pin::Bottom | Pin::BottomRight => -1.0,
        _ => 1.0,
    };
    [across, down]
}

/// The picked element's card: its name, Pinned to, Offset, Size, and what
/// it shows; its ⋯ menu removes it.
fn settings_card(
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
            "Pick a part in the list or on the picture, or add one with the buttons under the list. A new part goes in the panel, list or pop-up picked.",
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
    let element = &mut page.screen.elements[at];
    let mut remove = false;
    let title = element.name.clone();
    let mut renamed = None;
    fields::card_with_menu(
        ui,
        &title,
        |ui| {
            if widgets::menu_row(ui, "Remove the element", "").clicked() {
                remove = true;
                ui.close();
            }
        },
        |ui| {
            let (mut typed, mut why) = page.typed.take().unwrap_or_else(|| (title.clone(), None));
            let done = fields::row(ui, "Name", |ui| {
                let field =
                    fields::text_box(ui, "Element's name", &mut typed, "Gold", f32::INFINITY);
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
                ui.colored_label(colour::ERROR_TEXT, why);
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
                        fields::text_box(ui, "Words", words, "Gold {Score.coins}", f32::INFINITY);
                    });
                    fields::tip_line(
                        ui,
                        "{Score.coins} shows a single module's field, as Veer text does. [b]bold[/b] and [colour=#e05050]red[/colour] change how words look.",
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
                        "Veer numbers, read every tick: a single module's field, or a number. Empty for a bar code sets.",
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
                        fields::colour_box(ui, "Fill", fill, true);
                    });
                    fields::row(ui, "Edge", |ui| {
                        fields::colour_box(ui, "Edge colour", edge, true);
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
                        fields::text_box(ui, "Words", words, "Buy", f32::INFINITY);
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
                        fields::colour_box(ui, "Fill", fill, true);
                    });
                    fields::row(ui, "Pointed at", |ui| {
                        fields::colour_box(ui, "Fill when pointed at", pointed, true);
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
    if remove {
        // The parts in it move to where it sat.
        let up = page.screen.elements[at].parent.clone();
        for inner in &mut page.screen.elements {
            if inner.parent.as_deref() == Some(title.as_str()) {
                inner.parent.clone_from(&up);
            }
        }
        page.screen.elements.remove(at);
        page.picked = None;
        page.typed = None;
    }
}
