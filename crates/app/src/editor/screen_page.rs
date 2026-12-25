//! The Screen page: a screen file (`.cscreen`) opened on
//! a tab of its own, as the mock-up the project lead approved: its
//! elements listed down the left (+ Text, + Picture, + Bar), the game's
//! picture in the middle with the screen drawn on it (a click picks an
//! element, a drag moves it), and the picked element's settings on the
//! right. Saved with Ctrl + S, as every page is.
//!
//! `draw` draws a screen over a picture of the game, here and over the
//! game while it plays (`viewport.rs`).

use super::Editor;
use super::doc_tabs::Front;
use super::look_card::{chosen_piece, piece_names};
use super::steps::Steps;
use crate::library::AssetId;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use eframe::egui::{self, Color32, Rect, Sense, Ui, pos2, vec2};
use game::screens::{self, Element, Pin, Screen, Shows};
use std::collections::HashMap;

/// A screen open on its tab.
#[derive(Debug)]
pub(crate) struct OpenScreen {
    /// Whether it has changes not saved yet (Ctrl + S saves them).
    pub(super) unsaved: bool,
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
    /// How the canvas is looked at over its fit: moved and zoomed.
    look: crate::ui::look_around::Look,
    /// A field of the picked element's card to type in next frame.
    focus: Option<Focus>,
    /// A part's row being dragged in the list.
    dragged: Option<usize>,
    /// The file's text as last read or written here: a file whose text
    /// differs was changed outside, and is taken in.
    written: String,
}

/// How a new part of a kind is made, from its name.
type MakePart = fn(&str) -> Element;

/// The kinds of part, as + offers them: their words and how one is made.
const KINDS: [(&str, MakePart); 7] = [
    ("Text", Element::text),
    ("Picture", Element::picture),
    ("Bar", Element::bar),
    ("Panel", Element::panel),
    ("Button", Element::button),
    ("List", Element::list),
    ("Pop-up", Element::popup),
];

/// The name a new part of `kind` starts from.
fn kind_name(kind: MakePart) -> String {
    KINDS
        .iter()
        .find(|(_, k)| std::ptr::fn_addr_eq(*k, kind))
        .map_or("Part", |(w, _)| w)
        .replace('-', "")
}

/// Moves the part at `at` where it was dropped in the list: into the
/// part `onto` if that holds parts (a pop-up stays on the screen), beside
/// it otherwise (sitting where it sits, just before it), or onto the
/// screen itself (`None`). Never into itself or a part inside it.
fn drop_element(page: &mut OpenScreen, at: usize, onto: Option<usize>) {
    if onto.is_some_and(|o| o == at || holds_part(&page.screen, at, o)) {
        return;
    }
    let popup = matches!(page.screen.elements[at].shows, Shows::Popup { .. });
    let into = onto.and_then(|o| page.screen.elements.get(o)).cloned();
    let parent = match &into {
        Some(o) if holds(o) && !popup => Some(o.name.clone()),
        Some(o) if !popup => o.parent.clone(),
        _ => None,
    };
    let mut element = page.screen.elements.remove(at);
    element.parent = parent;
    let place = match (&into, onto) {
        (Some(o), Some(_)) if !holds(o) || popup => page
            .screen
            .elements
            .iter()
            .position(|e| e.name == o.name)
            .unwrap_or(page.screen.elements.len()),
        _ => page.screen.elements.len(),
    };
    page.screen.elements.insert(place, element);
    page.picked = Some(place);
    page.typed = None;
}

/// A field of the picked element's card brought into focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Name,
    Words,
}

/// What an element's menu does (its right-click menu, its list row's and
/// its card's ⋯).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Rename,
    Duplicate,
    Delete,
}

/// An element's menu rows; the one clicked.
fn element_menu(ui: &mut Ui) -> Option<Act> {
    ui.set_width(size::FILE_MENU_W);
    let mut act = None;
    if widgets::menu_row(ui, "Rename", "").clicked() {
        act = Some(Act::Rename);
    }
    if widgets::menu_row(ui, "Duplicate", "").clicked() {
        act = Some(Act::Duplicate);
    }
    widgets::menu_line(ui);
    if widgets::menu_row(ui, "Delete", "Delete").clicked() {
        act = Some(Act::Delete);
    }
    if act.is_some() {
        ui.close();
    }
    act
}

/// Does `act` to the element at `at`.
fn act_on(page: &mut OpenScreen, at: usize, act: Act) {
    if at >= page.screen.elements.len() {
        return;
    }
    match act {
        Act::Rename => {
            page.picked = Some(at);
            page.typed = None;
            page.focus = Some(Focus::Name);
        }
        Act::Duplicate => duplicate_element(page, at),
        Act::Delete => remove_element(page, at),
    }
}

/// A copy of the element at `at` and every part in it, each under a free
/// name (`Ticket1` copied is `Ticket2`), the copy a little down and to
/// the right so it doesn't hide the first, sitting where it sits, its
/// parts in it as in the first; the copy is picked. Nothing is copied when
/// the screen hasn't room for them all.
fn duplicate_element(page: &mut OpenScreen, at: usize) {
    let elements = &page.screen.elements;
    // The element and the parts in it, at any depth, in the list's order.
    let mut family: Vec<String> = vec![elements[at].name.clone()];
    loop {
        let more: Vec<String> = elements
            .iter()
            .filter(|e| {
                e.parent.as_ref().is_some_and(|p| family.contains(p)) && !family.contains(&e.name)
            })
            .map(|e| e.name.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        family.extend(more);
    }
    if elements.len() + family.len() > screens::MOST_ELEMENTS {
        return;
    }
    let mut renamed: HashMap<String, String> = HashMap::new();
    let mut copies: Vec<Element> = Vec::new();
    for element in elements.iter().filter(|e| family.contains(&e.name)) {
        let mut copy = element.clone();
        // Free among the screen's names and the copies made so far.
        let mut name = page.screen.free_name(&copy.name);
        while copies.iter().any(|c| c.name == name) {
            let taken = Screen {
                design: None,
                stays: false,
                keys: false,
                elements: page
                    .screen
                    .elements
                    .iter()
                    .chain(copies.iter())
                    .cloned()
                    .collect(),
            };
            name = taken.free_name(&copy.name);
        }
        renamed.insert(copy.name.clone(), name.clone());
        copy.name = name;
        copies.push(copy);
    }
    for copy in &mut copies {
        if let Some(parent) = copy.parent.as_mut()
            && let Some(new) = renamed.get(parent)
        {
            *parent = new.clone();
        }
    }
    if let Some(top) = copies
        .iter_mut()
        .find(|c| renamed.get(&page.screen.elements[at].name) == Some(&c.name))
    {
        let [across, down] = pin_ways(top.pin);
        top.offset[0] += 8.0 * across;
        top.offset[1] += 8.0 * down;
    }
    // After the last of the first's family, so the list keeps them apart.
    let after = page
        .screen
        .elements
        .iter()
        .rposition(|e| family.contains(&e.name))
        .unwrap_or(at);
    let place = after + 1;
    let top_name = renamed[&page.screen.elements[at].name].clone();
    for (n, copy) in copies.into_iter().enumerate() {
        page.screen.elements.insert(place + n, copy);
    }
    page.picked = page.screen.elements.iter().position(|e| e.name == top_name);
    page.typed = None;
}

/// Takes away the element at `at`; the parts in it move to where it sat.
fn remove_element(page: &mut OpenScreen, at: usize) {
    let title = page.screen.elements[at].name.clone();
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

impl OpenScreen {
    /// Follows its file moved or renamed from `from` to `to` (or its
    /// folder's): it saves there, under its new name.
    pub(super) fn moved(&mut self, from: &str, to: &str) {
        if super::table_page::follow_path(&mut self.path, from, to) {
            let file = self.path.rsplit('/').next().unwrap_or(&self.path);
            self.name = file.split('.').next().unwrap_or(file).to_string();
        }
    }

    /// Its file's place in the project.
    pub(super) fn file(&self) -> &str {
        &self.path
    }

    /// The part picked, by its place in the list.
    pub(super) fn picked(&self) -> Option<usize> {
        self.picked
    }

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
    /// Saved games' pictures shown in picture parts, by path.
    pub(super) saves: Option<&'a std::collections::BTreeMap<String, Vec<String>>>,
    /// The project's fonts the window has.
    pub(super) fonts: Option<&'a super::screen_fonts::ScreenFonts>,
    /// In the Screen page, the part picked: a hidden part is drawn while
    /// it, or a part in it, is picked.
    pub(super) picked: Option<usize>,
    /// The button the player's keys are on, lit in place of the mouse's.
    pub(super) on_button: Option<&'a game::bridge::OnButton>,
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
        let item = list_round(screen, element).zip(item);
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
                // One button lit at a time: the keys', if they're on one.
                let over = match values.on_button {
                    Some(on) => on.item == at.item && on.part == path(element),
                    None => pointer.is_some_and(|p| rect.contains(p)),
                };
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
                // Its words always inside it: smaller, on more lines, where
                // they'd run out (a long choice in a conversation).
                let room = rect.shrink(2.0 * scale);
                let (galley, fitted_size) = fitted(
                    &painter,
                    &words,
                    lettering.clone(),
                    screens::Fit::Shrink,
                    room,
                );
                let lettering = Lettering {
                    size: fitted_size,
                    ..lettering
                };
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

/// Where the game's picture is on the screen: `resolution` pixels of it,
/// `per_unit` to a unit, its middle at `centre` in the world.
fn frame_on_screen(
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

/// The list `element` is in, if it's in one.
fn list_round<'a>(screen: &'a Screen, element: &Element) -> Option<&'a Element> {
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
}

/// The words of `screen` (called `name`) that may have pictures among them,
/// as they're shown: those the game has `set` in place of its own, and an
/// item's in place of `{item}`.
fn words_with_pictures(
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
        let words = set
            .and_then(|set| set.texts.get(&path(element)))
            .unwrap_or(words);
        let items = set
            .zip(list_round(screen, element))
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
    /// `zoom` is how far the game's camera is zoomed in `view`, which the
    /// screens don't grow with.
    pub(super) fn hud(&mut self, ui: &Ui, view: &super::viewport::View, zoom: f32) {
        if !self.running() {
            return;
        }
        let Some(bridge) = &self.game else {
            return;
        };
        let state = bridge.screen_state();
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
        if screens.is_empty() {
            // Nothing on the screens: clicks land on nothing.
            self.devices.set_on_screen(None);
            return;
        }
        let mut pictures = self.screen_pictures(ui.ctx(), &screens, Some(&state));
        self.add_save_pictures(ui.ctx(), &state, &mut pictures);
        let per_unit = self.pixels.per_unit.max(1.0);
        let resolution = self.pixels.resolution;
        let game = frame_on_screen(view, self.camera.centre, resolution, per_unit * zoom);
        let values = Values {
            texts: Some(&state.texts),
            bars: Some(&state.bars),
            parts: Some(&state.parts),
            items: Some(&state.items),
            looks: Some(&state.looks),
            typing: Some(&state.typing),
            saves: Some(&state.save_pictures),
            fonts: Some(&self.screen_fonts),
            picked: None,
            on_button: state.on_button.as_ref(),
        };
        let pointer = ui
            .ctx()
            .pointer_latest_pos()
            .filter(|p| game.contains(*p) && self.front() == Front::Game);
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
        // Open already in front: brought forward as it is.
        if self.screen_page.as_ref().is_some_and(|p| p.path == path) {
            self.in_front = Front::Screen;
            return;
        }
        // The one in front goes behind, on its own tab, changes and undo
        // kept for when it comes back.
        if let Some(page) = self.screen_page.take() {
            self.screens_behind.push(page);
        }
        // One open behind comes forward as it was left.
        if let Some(at) = self.screens_behind.iter().position(|p| p.path == path) {
            self.screen_page = Some(self.screens_behind.remove(at));
            self.screen_in_front();
            return;
        }
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let full = library.full_path(entry);
        let name = entry.stem().to_string();
        match crate::files::read_text(&full, screens::MAX_BYTES)
            .and_then(|text| Ok((screens::read(&text).map_err(|e| e.0)?, text)))
        {
            Ok((screen, written)) => {
                self.screen_page = Some(OpenScreen {
                    unsaved: false,
                    path: path.to_string(),
                    name,
                    screen,
                    picked: None,
                    typed: None,
                    steps: Steps::default(),
                    look: crate::ui::look_around::Look::default(),
                    focus: None,
                    dragged: None,
                    written,
                });
                self.screen_in_front();
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Puts the screen's tab in front.
    fn screen_in_front(&mut self) {
        self.in_front = Front::Screen;
    }

    /// Makes a new screen in the folder asked for, "Screen" (or
    /// "Screen2"…), with a text on it, and opens it.
    pub(super) fn new_screen_file(&mut self, stem: &str) {
        let folder = self.new_file_folder();
        let Some(library) = &mut self.library else {
            return;
        };
        let extension = screens::EXTENSION;
        let name = format!("{stem}.{extension}");
        let full = library.root().join(&folder).join(&name);
        let screen = Screen {
            design: None,
            stays: false,
            keys: false,
            elements: vec![Element::text("Title")],
        };
        if let Err(why) = crate::files::write_whole(&full, screens::write(&screen)) {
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
            page.unsaved = true;
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the open screen; whether it's saved.
    pub(super) fn save_screen(&mut self) -> bool {
        let (Some(page), Some(library)) = (&mut self.screen_page, &self.library) else {
            return false;
        };
        let full = library.root().join(&page.path);
        let text = screens::write(&page.screen);
        match crate::files::write_whole(&full, &text) {
            Ok(()) => {
                page.written = text;
                page.unsaved = false;
                true
            }
            Err(why) => {
                self.message = Some(format!("Couldn't save {}: {why}", page.name));
                false
            }
        }
    }

    /// Takes in the open screen's file when it was changed outside the
    /// editor (its text differs from what was last read or written here),
    /// as a step Ctrl + Z can take back; a file that doesn't read is left
    /// alone, and the screen as it's shown kept.
    pub(super) fn follow_screen_file(&mut self) {
        let (Some(page), Some(library)) = (&mut self.screen_page, &self.library) else {
            return;
        };
        let full = library.root().join(&page.path);
        let Ok(text) = crate::files::read_text(&full, screens::MAX_BYTES) else {
            return;
        };
        if text == page.written {
            return;
        }
        let Ok(screen) = screens::read(&text) else {
            return;
        };
        let was = std::mem::replace(&mut page.screen, screen);
        page.steps.note(was);
        page.written = text;
        page.typed = None;
        page.focus = None;
        page.dragged = None;
        if page
            .picked
            .is_some_and(|at| at >= page.screen.elements.len())
        {
            page.picked = None;
        }
        self.message = Some(format!("{} changed outside, taken in", page.name));
    }

    /// Draws the Screen page over `area`.
    /// What the screen's Properties offer: the Library's pictures, the
    /// picked picture element's pieces, and the project's sounds.
    fn screen_choices(&self) -> (Vec<(String, String)>, Vec<String>, Vec<String>) {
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
        (picture_choices, pieces, sounds)
    }

    /// The screen's settings in the Properties slot, where everything else
    /// is edited: the screen's own, or the picked element's.
    pub(super) fn screen_properties(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let (picture_choices, pieces, sounds) = self.screen_choices();
        let Some(page) = &mut self.screen_page else {
            return;
        };
        let quiet = page
            .picked
            .and_then(|n| page.screen.elements.get(n))
            .map_or_else(|| "The screen".to_string(), |e| e.name.clone());
        let head = crate::ui::frame::column_head(ui, area, "Properties", &quiet, "");
        let before = page.screen.clone();
        let fonts = &self.screen_fonts;
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("screen settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                settings_card(ui, page, &picture_choices, &pieces, fonts.names(), &sounds);
            });
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let changed = page.screen != before;
        page.steps.watch(before, &page.screen, settled);
        if changed {
            page.unsaved = true;
        }
    }

    pub(super) fn screen_page(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let shown: Vec<(String, Screen)> = self
            .screen_page
            .iter()
            .map(|p| (String::new(), p.screen.clone()))
            .collect();
        let pictures = self.screen_pictures(ui.ctx(), &shown, None);
        let resolution = self.pixels.resolution;
        let Some(page) = &mut self.screen_page else {
            return;
        };
        let before = page.screen.clone();
        // The parts down the left, the screen in the middle; its settings
        // are in Properties (`screen_properties`).
        let list_w = size::CLIPS_LIST_W.min(area.width() / 4.0);
        let list = Rect::from_min_max(area.min, pos2(area.left() + list_w, area.bottom()));
        let middle = Rect::from_min_max(pos2(list.right(), area.top()), area.max);
        let line = egui::Stroke::new(size::LINE, colour::LINE);
        ui.painter().vline(list.right(), area.y_range(), line);
        element_list(ui, list, page);
        let fonts = &self.screen_fonts;
        canvas(ui, middle, resolution, page, &pictures, fonts);
        // A drag or a field being typed in is one step, noted as it ends.
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let changed = page.screen != before;
        page.steps.watch(before, &page.screen, settled);
        if changed {
            page.unsaved = true;
        }
    }
}

/// The parts down the left, each under the one it sits in: a row each (a
/// click picks it), then a button to add each kind.
fn element_list(ui: &mut Ui, area: Rect, page: &mut OpenScreen) {
    let (head, plus) = crate::ui::frame::column_head_plus(
        ui,
        area,
        "Elements",
        &page.screen.elements.len().to_string(),
        "Add an element",
    );
    // The +'s menu: each kind, as the buttons under the list.
    let mut add_from_head = None;
    egui::Popup::menu(&plus).show(|ui| {
        ui.set_width(size::FILE_MENU_W);
        for (word, kind) in KINDS {
            if widgets::menu_row(ui, word, "").clicked() {
                add_from_head = Some(kind);
                ui.close();
            }
        }
    });
    let mut inside =
        ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
    inside.spacing_mut().item_spacing.y = 0.0;
    let mut acted = None;
    let released = inside.input(|i| i.pointer.any_released());
    let mut dropped: Option<Option<usize>> = None;
    for at in tree_order(&page.screen) {
        let element = &page.screen.elements[at];
        let picked = page.picked == Some(at);
        let kind = match element.shows {
            Shows::Text { .. } => "Text",
            Shows::Picture { .. } => "Picture",
            Shows::Bar { .. } => "Bar",
            Shows::Panel { .. } => "Panel",
            Shows::Button { .. } => "Button",
            Shows::List { .. } => "List",
            Shows::Popup { .. } => "Pop-up",
        };
        let depth = depth(&page.screen, at).min(8);
        let (row, response) = crate::ui::frame::list_row_sensing(
            &mut inside,
            None,
            &element.name,
            kind,
            depth,
            picked,
            Sense::click_and_drag(),
        );
        if response.drag_started_by(egui::PointerButton::Primary) {
            page.dragged = Some(at);
            page.picked = Some(at);
        }
        // Where a dragged part would go: into this one if it holds parts,
        // otherwise beside it, lit along the row.
        if let Some(moving) = page.dragged
            && moving != at
            && response.contains_pointer()
            && !holds_part(&page.screen, moving, at)
        {
            inside.painter().rect_stroke(
                row,
                egui::CornerRadius::same(size::radius::SMALL),
                egui::Stroke::new(size::LINE, colour::ACCENT),
                egui::StrokeKind::Inside,
            );
            if released {
                dropped = Some(Some(at));
            }
        }
        if response.clicked() || response.secondary_clicked() {
            page.picked = Some(at);
            page.typed = None;
        }
        if response.double_clicked() {
            act_on(page, at, Act::Rename);
        }
        response.context_menu(|ui| {
            if let Some(act) = element_menu(ui) {
                acted = Some((at, act));
            }
        });
    }
    if let Some((at, act)) = acted {
        act_on(page, at, act);
    }
    // Let go under the rows: it sits on the screen itself.
    let rest = Rect::from_min_max(pos2(head.left(), inside.cursor().top()), head.max);
    if page.dragged.is_some()
        && released
        && dropped.is_none()
        && inside
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| rest.contains(p))
    {
        dropped = Some(None);
    }
    if let (Some(moving), Some(onto)) = (page.dragged, dropped) {
        drop_element(page, moving, onto);
    }
    if released {
        page.dragged = None;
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
        if let Some(kind) = add_from_head {
            add = Some(kind(&page.screen.free_name(&kind_name(kind))));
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
    let fit = (room.width() / w).min(room.height() / h).max(0.01);
    let fitted = Rect::from_center_size(room.center(), vec2(w, h) * fit);
    // Looked around as every view is: middle or right drag, the wheel, F.
    let response = ui.interact(room, ui.id().with("screen canvas"), Sense::click_and_drag());
    page.look.steer(ui, &response, room, true);
    let game = page.look.rect(room, fitted);
    let scale = fit * page.look.zoom;
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room));
    inside.set_clip_rect(room.intersect(ui.clip_rect()));
    let ui = &mut inside;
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
            on_button: None,
            fonts: Some(fonts),
            ..Values::default()
        },
    );
    // The element under the pointer: the last drawn there.
    let under = |at: egui::Pos2| {
        boxes
            .iter()
            .rev()
            .find(|d| d.item.is_none() && d.rect.contains(at))
            .or_else(|| boxes.iter().rev().find(|d| d.rect.contains(at)))
            .map(|d| d.element)
    };
    let picked_rect = boxes
        .iter()
        .find(|d| Some(d.element) == page.picked && d.item.is_none())
        .map(|d| d.rect);
    // The picked element's handles, where it can be resized from.
    let handles: Vec<(Grab, Rect)> = picked_rect
        .filter(|_| {
            page.picked
                .is_some_and(|at| resizable(&page.screen.elements[at]))
        })
        .map(|rect| {
            Grab::ALL
                .iter()
                .map(|g| {
                    (
                        *g,
                        Rect::from_center_size(g.spot(rect), vec2(HANDLE, HANDLE)),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let pointer = response.hover_pos();
    let on_handle = |at: egui::Pos2| {
        handles
            .iter()
            .find(|(_, r)| r.expand(2.0).contains(at))
            .map(|(g, _)| *g)
    };
    let held_id = ui.id().with("screen resize");
    let held: Option<(Grab, [f32; 2], [f32; 2])> = ui.data(|d| d.get_temp(held_id));
    // The hover light: a softer line round what a click would pick.
    if held.is_none()
        && !response.dragged()
        && let Some(at) = pointer.filter(|p| on_handle(*p).is_none()).and_then(under)
        && Some(at) != page.picked
    {
        for drawn in boxes.iter().filter(|d| d.element == at && d.item.is_none()) {
            ui.painter().rect_stroke(
                drawn.rect.expand(1.0),
                0.0,
                egui::Stroke::new(size::LINE, colour::ACCENT.gamma_multiply(0.5)),
                egui::StrokeKind::Outside,
            );
        }
    }
    for drawn in boxes.iter().filter(|d| Some(d.element) == page.picked) {
        ui.painter().rect_stroke(
            drawn.rect.expand(1.0),
            0.0,
            egui::Stroke::new(size::LINE, colour::ACCENT),
            egui::StrokeKind::Outside,
        );
    }
    for (_, rect) in &handles {
        ui.painter().rect_filled(*rect, 0.0, colour::PANEL);
        ui.painter().rect_stroke(
            *rect,
            0.0,
            egui::Stroke::new(size::LINE, colour::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(grab) = held
        .map(|(g, _, _)| g)
        .or_else(|| pointer.and_then(on_handle))
    {
        ui.ctx().set_cursor_icon(grab.cursor());
    }
    // Picked where the press began: a drag has moved on by the time it
    // counts as one. Only the left button picks and moves, as in every
    // view; a press on a handle resizes instead.
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
        && let Some(grab) = on_handle(at)
        && let Some(picked) = page.picked
    {
        let element = &page.screen.elements[picked];
        ui.data_mut(|d| d.insert_temp(held_id, (grab, element.offset, element.size)));
    } else if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        page.picked = under(at);
        page.typed = None;
    }
    if (response.clicked() || response.secondary_clicked())
        && let Some(at) = response.interact_pointer_pos()
    {
        page.picked = under(at);
        page.typed = None;
    }
    if response.double_clicked()
        && let Some(at) = page.picked
    {
        let words = matches!(
            page.screen.elements[at].shows,
            Shows::Text { .. } | Shows::Button { .. }
        );
        page.focus = Some(if words { Focus::Words } else { Focus::Name });
    }
    if page.picked.is_some() {
        let mut acted = None;
        response.context_menu(|ui| acted = element_menu(ui));
        if let (Some(act), Some(at)) = (acted, page.picked) {
            act_on(page, at, act);
        }
    }
    let held = ui.data(|d| d.get_temp::<(Grab, [f32; 2], [f32; 2])>(held_id));
    if let Some((grab, offset, size)) = held {
        // Measured from the press, while it's held: whole pixels, none lost.
        let moved = ui.input(|i| Some(i.pointer.latest_pos()? - i.pointer.press_origin()?));
        if let Some(moved) = moved
            && let Some(element) = page.picked.and_then(|at| page.screen.elements.get_mut(at))
        {
            (element.offset, element.size) =
                resized(element.pin, offset, size, grab, moved / scale);
        }
        if !response.dragged() {
            ui.data_mut(|d| d.remove::<(Grab, [f32; 2], [f32; 2])>(held_id));
        }
    } else if response.dragged_by(egui::PointerButton::Primary)
        && let Some(at) = page.picked
        && let Some(element) = page.screen.elements.get_mut(at)
    {
        let moved = response.drag_delta() / scale;
        let [across, down] = pin_ways(element.pin);
        element.offset[0] = (element.offset[0] + moved.x * across).round();
        element.offset[1] = (element.offset[1] + moved.y * down).round();
    }
}

/// How big a resize handle is drawn, in points.
const HANDLE: f32 = 7.0;

/// A handle of the picked element: a corner or the middle of a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grab {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

impl Grab {
    const ALL: [Grab; 8] = [
        Grab::TopLeft,
        Grab::Top,
        Grab::TopRight,
        Grab::Right,
        Grab::BottomRight,
        Grab::Bottom,
        Grab::BottomLeft,
        Grab::Left,
    ];

    /// Which sides it moves: across (-1 left, 1 right, 0 neither) and
    /// down (-1 top, 1 bottom).
    fn sides(self) -> [i8; 2] {
        match self {
            Grab::TopLeft => [-1, -1],
            Grab::Top => [0, -1],
            Grab::TopRight => [1, -1],
            Grab::Right => [1, 0],
            Grab::BottomRight => [1, 1],
            Grab::Bottom => [0, 1],
            Grab::BottomLeft => [-1, 1],
            Grab::Left => [-1, 0],
        }
    }

    /// Where it's drawn on a box.
    fn spot(self, rect: Rect) -> egui::Pos2 {
        let [x, y] = self.sides().map(|s| (f32::from(s) + 1.0) / 2.0);
        rect.min + rect.size() * vec2(x, y)
    }

    /// The pointer's look over it.
    fn cursor(self) -> egui::CursorIcon {
        match self {
            Grab::TopLeft | Grab::BottomRight => egui::CursorIcon::ResizeNwSe,
            Grab::TopRight | Grab::BottomLeft => egui::CursorIcon::ResizeNeSw,
            Grab::Top | Grab::Bottom => egui::CursorIcon::ResizeVertical,
            Grab::Left | Grab::Right => egui::CursorIcon::ResizeHorizontal,
        }
    }
}

/// Whether an element's size is its own to change: a one-line text sizes
/// itself to its words.
fn resizable(element: &Element) -> bool {
    !matches!(
        element.shows,
        Shows::Text {
            fit: screens::Fit::OneLine,
            ..
        }
    ) || element.size_share != [0.0, 0.0]
}

/// An element's offset and size after its `grab` handle has been dragged
/// `moved` game pixels from where it was (`offset`, `size`): the sides
/// not dragged stay put, whatever it's pinned to. Whole pixels, at least
/// one each way.
fn resized(
    pin: Pin,
    offset: [f32; 2],
    size: [f32; 2],
    grab: Grab,
    moved: egui::Vec2,
) -> ([f32; 2], [f32; 2]) {
    let mut offset = offset;
    let mut size = size;
    let pin_at = match pin {
        Pin::TopLeft => [0, 0],
        Pin::Top => [1, 0],
        Pin::TopRight => [2, 0],
        Pin::Left => [0, 1],
        Pin::Middle => [1, 1],
        Pin::Right => [2, 1],
        Pin::BottomLeft => [0, 2],
        Pin::Bottom => [1, 2],
        Pin::BottomRight => [2, 2],
    };
    for way in 0..2 {
        let by = moved[way].round();
        let side = grab.sides()[way];
        // How far the start (left, top) and end (right, bottom) move,
        // kept from turning the box inside out.
        let (start, end) = match side {
            -1 => (by.min(size[way] - 1.0), 0.0),
            1 => (0.0, by.max(1.0 - size[way])),
            _ => continue,
        };
        size[way] += end - start;
        offset[way] += match pin_at[way] {
            0 => start,
            2 => -end,
            _ => (start + end) / 2.0,
        };
    }
    (offset, size)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, click, press, release};

    fn page(elements: Vec<Element>) -> OpenScreen {
        OpenScreen {
            unsaved: false,
            path: "hud.cscreen".to_string(),
            name: "Hud".to_string(),
            screen: Screen {
                design: Some([320, 180]),
                stays: false,
                keys: false,
                elements,
            },
            picked: None,
            typed: None,
            steps: Steps::default(),
            look: crate::ui::look_around::Look::default(),
            focus: None,
            dragged: None,
            written: String::new(),
        }
    }

    #[test]
    fn duplicating_a_part_copies_the_parts_in_it_counting_on_from_its_number() {
        let mut price = Element::text("Price");
        price.parent = Some("Ticket1".to_string());
        let mut coin = Element::picture("Coin");
        coin.parent = Some("Price".to_string());
        let mut page = page(vec![
            Element::panel("Ticket1"),
            price,
            coin,
            Element::text("Title"),
        ]);
        act_on(&mut page, 0, Act::Duplicate);
        let names: Vec<(&str, Option<&str>)> = page
            .screen
            .elements
            .iter()
            .map(|e| (e.name.as_str(), e.parent.as_deref()))
            .collect();
        assert_eq!(
            names,
            [
                ("Ticket1", None),
                ("Price", Some("Ticket1")),
                ("Coin", Some("Price")),
                ("Ticket2", None),
                ("Price2", Some("Ticket2")),
                ("Coin2", Some("Price2")),
                ("Title", None),
            ]
        );
        assert_eq!(page.picked, Some(3));
        // Only the copy at the top moves aside.
        assert_ne!(
            page.screen.elements[3].offset,
            page.screen.elements[0].offset
        );
        assert_eq!(
            page.screen.elements[4].offset,
            page.screen.elements[1].offset
        );
    }

    #[test]
    fn a_screen_changed_outside_is_taken_in_and_its_own_save_is_not() {
        let folder =
            std::env::temp_dir().join(format!("cas-screen-outside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let first = Screen {
            design: Some([320, 180]),
            stays: false,
            keys: false,
            elements: vec![Element::text("Gold")],
        };
        std::fs::write(folder.join("hud.cscreen"), screens::write(&first)).unwrap();
        let mut editor = Editor::headless();
        editor.library = Some(crate::library::Library::open(&folder));
        editor.open_screen("hud.cscreen");
        // Saved here: nothing to take in.
        editor.save_screen();
        editor.message = None;
        editor.follow_screen_file();
        assert_eq!(editor.message, None);
        // Changed outside: taken in, and Ctrl + Z takes it back.
        let mut changed = first.clone();
        changed.elements.push(Element::text("Lives"));
        std::fs::write(folder.join("hud.cscreen"), screens::write(&changed)).unwrap();
        editor.follow_screen_file();
        let page = editor.screen_page.as_ref().unwrap();
        assert_eq!(page.screen.elements.len(), 2);
        assert_eq!(
            editor.message.as_deref(),
            Some("hud changed outside, taken in")
        );
        editor.step_screen(true);
        assert_eq!(
            editor.screen_page.as_ref().unwrap().screen.elements.len(),
            1
        );
        // A file that doesn't read is left alone.
        std::fs::write(folder.join("hud.cscreen"), "not a screen {").unwrap();
        editor.follow_screen_file();
        assert_eq!(
            editor.screen_page.as_ref().unwrap().screen.elements.len(),
            1
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_screen_s_settings_are_in_properties_and_a_change_there_is_a_step() {
        let mut editor = Editor::headless();
        editor.screen_page = Some(page(vec![Element::text("Gold")]));
        editor.screen_page.as_mut().unwrap().picked = Some(0);
        let mut window = Window::high(800.0);
        let slot = Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 780.0));
        let mut draw = |ui: &mut Ui| editor.screen_properties(ui, slot);
        window.frame(vec![], &mut draw);
        let name = window.find("Element's name");
        assert!(name.is_positive(), "the picked element's settings show");
        click(&mut window, name.center(), &mut draw);
        window.frame(
            vec![eframe::egui::Event::Key {
                key: eframe::egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: eframe::egui::Modifiers::COMMAND,
            }],
            &mut draw,
        );
        window.frame(vec![eframe::egui::Event::Text("Coins".into())], &mut draw);
        window.frame(
            crate::ui::test_window::key(eframe::egui::Key::Enter),
            &mut draw,
        );
        window.frame(vec![], &mut draw);
        let page = editor.screen_page.as_mut().unwrap();
        assert_eq!(page.screen.elements[0].name, "Coins");
        let mut now = page.screen.clone();
        assert!(page.steps.step(true, &mut now), "one step to undo");
    }

    #[test]
    fn a_screen_behind_another_keeps_its_undo() {
        let folder = std::env::temp_dir().join(format!("cas-undo-behind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let screen = |words: &str| {
            screens::write(&Screen {
                design: None,
                stays: false,
                keys: false,
                elements: vec![Element::text(words)],
            })
        };
        std::fs::write(folder.join("Hud.cscreen"), screen("Gold")).unwrap();
        std::fs::write(folder.join("Shop.cscreen"), screen("Buy")).unwrap();
        let mut editor = Editor::headless();
        editor.library = Some(crate::library::Library::open(&folder));
        editor.open_screen("Hud.cscreen");
        let page = editor.screen_page.as_mut().unwrap();
        let was = page.screen.clone();
        page.screen.elements.clear();
        page.steps.note(was);
        editor.open_screen("Shop.cscreen");
        editor.open_screen("Hud.cscreen");
        let hud = editor.screen_page.as_mut().unwrap();
        assert!(hud.step(true), "Hud's undo came back with it");
        assert_eq!(hud.screen.elements.len(), 1);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_hex_typed_for_a_panel_s_fill_is_kept_with_enter() {
        let mut editor = Editor::headless();
        editor.screen_page = Some(page(vec![Element::panel("Box")]));
        editor.screen_page.as_mut().unwrap().picked = Some(0);
        let mut window = Window::high(800.0);
        let slot = Rect::from_min_size(pos2(0.0, 0.0), vec2(320.0, 780.0));
        let mut draw = |ui: &mut Ui| editor.screen_properties(ui, slot);
        window.frame(vec![], &mut draw);
        let fill = window.find("Fill").center();
        click(&mut window, fill, &mut draw);
        window.frame(vec![], &mut draw);
        window.frame(vec![], &mut draw);
        let hex = window.find("Hex").center();
        click(&mut window, hex, &mut draw);
        window.frame(
            vec![eframe::egui::Event::Key {
                key: eframe::egui::Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: eframe::egui::Modifiers::COMMAND,
            }],
            &mut draw,
        );
        window.frame(vec![eframe::egui::Event::Text("#204060".into())], &mut draw);
        window.frame(
            crate::ui::test_window::key(eframe::egui::Key::Enter),
            &mut draw,
        );
        for _ in 0..3 {
            window.frame(vec![], &mut draw);
        }
        let Shows::Panel { fill, .. } =
            &editor.screen_page.as_ref().unwrap().screen.elements[0].shows
        else {
            panic!("a panel");
        };
        assert_eq!(
            [fill[0], fill[1], fill[2]].map(|v| (v * 255.0).round() as u8),
            [0x20, 0x40, 0x60]
        );
    }

    #[test]
    fn a_corner_dragged_moves_only_its_own_sides_whatever_the_pin() {
        let moved = vec2(10.0, 4.0);
        // Pinned top left: the right and bottom grow, the offset stays.
        let (off, size) = resized(
            Pin::TopLeft,
            [5.0, 5.0],
            [20.0, 10.0],
            Grab::BottomRight,
            moved,
        );
        assert_eq!((off, size), ([5.0, 5.0], [30.0, 14.0]));
        // Pinned bottom right: its offset is from there, so it shrinks.
        let (off, size) = resized(
            Pin::BottomRight,
            [5.0, 5.0],
            [20.0, 10.0],
            Grab::BottomRight,
            moved,
        );
        assert_eq!((off, size), ([-5.0, 1.0], [30.0, 14.0]));
        // Pinned top left, dragging the top-left corner moves the offset.
        let (off, size) = resized(Pin::TopLeft, [5.0, 5.0], [20.0, 10.0], Grab::TopLeft, moved);
        assert_eq!((off, size), ([15.0, 9.0], [10.0, 6.0]));
        // In the middle, half of it.
        let (off, size) = resized(Pin::Middle, [0.0, 0.0], [20.0, 10.0], Grab::Right, moved);
        assert_eq!((off, size), ([5.0, 0.0], [30.0, 10.0]));
    }

    #[test]
    fn a_box_never_turns_inside_out() {
        let (off, size) = resized(
            Pin::TopLeft,
            [5.0, 5.0],
            [20.0, 10.0],
            Grab::Left,
            vec2(100.0, 0.0),
        );
        assert_eq!(size, [1.0, 10.0]);
        assert_eq!(off, [24.0, 5.0]);
        let (_, size) = resized(
            Pin::TopLeft,
            [5.0, 5.0],
            [20.0, 10.0],
            Grab::Bottom,
            vec2(0.0, -50.0),
        );
        assert_eq!(size, [20.0, 1.0]);
    }

    #[test]
    fn a_one_line_text_sizes_itself_unless_it_shares_its_parent() {
        let mut gold = Element::text("Gold");
        if let Shows::Text { fit, .. } = &mut gold.shows {
            *fit = screens::Fit::OneLine;
        }
        assert!(!resizable(&gold));
        gold.size_share = [1.0, 0.0];
        assert!(resizable(&gold), "a share of its parent sizes it");
        assert!(resizable(&Element::picture("Coin")));
    }

    #[test]
    fn duplicating_and_deleting_from_the_menu() {
        let mut panel = Element::panel("Box");
        panel.offset = [10.0, 10.0];
        let mut inside = Element::picture("Coin");
        inside.parent = Some("Box".to_string());
        let mut page = page(vec![panel, inside]);
        act_on(&mut page, 0, Act::Duplicate);
        // The box and the coin in it, copied after them.
        assert_eq!(page.screen.elements.len(), 4);
        assert_eq!(page.picked, Some(2));
        let copy = &page.screen.elements[2];
        assert_eq!(copy.name, "Box2");
        assert_eq!(copy.offset, [18.0, 18.0]);
        assert_eq!(page.screen.elements[3].parent.as_deref(), Some("Box2"));
        // Deleting the first: what sat in it sits on the screen.
        act_on(&mut page, 0, Act::Delete);
        assert_eq!(page.screen.elements.len(), 3);
        assert_eq!(page.screen.elements[0].parent, None);
        assert_eq!(page.picked, None);
        act_on(&mut page, 0, Act::Rename);
        assert_eq!((page.picked, page.focus), (Some(0), Some(Focus::Name)));
    }

    #[test]
    fn a_part_dropped_in_the_list_goes_into_a_holder_or_beside_a_part() {
        let mut panel = Element::panel("Box");
        panel.offset = [1.0, 1.0];
        let gold = Element::text("Gold");
        let coin = Element::picture("Coin");
        let mut page = page(vec![panel, gold, coin]);
        // Onto the panel: it sits in it.
        drop_element(&mut page, 2, Some(0));
        let coin = page
            .screen
            .elements
            .iter()
            .find(|e| e.name == "Coin")
            .unwrap();
        assert_eq!(coin.parent.as_deref(), Some("Box"));
        // Onto the text: beside it, just before it, on the screen.
        let at = page
            .screen
            .elements
            .iter()
            .position(|e| e.name == "Coin")
            .unwrap();
        let gold_at = page
            .screen
            .elements
            .iter()
            .position(|e| e.name == "Gold")
            .unwrap();
        drop_element(&mut page, at, Some(gold_at));
        let names: Vec<&str> = page
            .screen
            .elements
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(names, ["Box", "Coin", "Gold"]);
        assert_eq!(page.screen.elements[1].parent, None);
        // The panel can't go into a part inside it.
        drop_element(&mut page, 1, Some(0));
        drop_element(&mut page, 0, Some(2));
        assert_eq!(page.screen.elements[0].name, "Box");
        assert_eq!(page.screen.elements[0].parent, None);
        // Under the rows: onto the screen.
        drop_element(&mut page, 2, None);
        assert_eq!(page.screen.elements[2].parent, None);
        assert_eq!(kind_name(Element::popup), "Popup");
    }

    #[test]
    fn the_picked_element_s_corner_resizes_it() {
        let mut coin = Element::panel("Coin");
        coin.offset = [40.0, 40.0];
        coin.size = [40.0, 40.0];
        let page = std::cell::RefCell::new(page(vec![coin]));
        let mut window = Window::high(500.0);
        let area = std::cell::Cell::new(Rect::NOTHING);
        let mut draw = |ui: &mut Ui| {
            let room = ui.max_rect();
            area.set(room);
            canvas(
                ui,
                room,
                [320, 180],
                &mut page.borrow_mut(),
                &Pictures::new(),
                &super::super::screen_fonts::ScreenFonts::default(),
            );
        };
        window.frame(vec![], &mut draw);
        // Where the game's picture is, and the coin on it.
        let room = area.get().shrink(size::CARD_GAP * 2.0);
        let fit = (room.width() / 320.0).min(room.height() / 180.0);
        let game = Rect::from_center_size(room.center(), vec2(320.0, 180.0) * fit);
        let middle = game.min + vec2(60.0, 60.0) * fit;
        click(&mut window, middle, &mut draw);
        assert_eq!(page.borrow().picked, Some(0));
        let corner = game.min + vec2(80.0, 80.0) * fit;
        let to = corner + vec2(20.0, 10.0) * fit;
        window.frame(press(corner), &mut draw);
        window.frame(
            vec![egui::Event::PointerMoved(corner + vec2(5.0, 5.0))],
            &mut draw,
        );
        window.frame(vec![egui::Event::PointerMoved(to)], &mut draw);
        window.frame(release(to), &mut draw);
        let page = page.borrow();
        let coin = &page.screen.elements[0];
        assert_eq!(coin.offset, [40.0, 40.0], "the top left stays");
        assert_eq!(coin.size, [60.0, 50.0]);
    }

    #[test]
    fn pictures_among_words_the_game_sets_are_found_too() {
        let worded = |mut part: Element, words_in: &str| {
            if let Shows::Text { words, .. } | Shows::Button { words, .. } = &mut part.shows {
                *words = words_in.to_string();
            }
            part
        };
        let mut slot = worded(Element::button("Slot"), "[icon=Items.{item}]");
        slot.parent = Some("Slots".to_string());
        let screen = Screen {
            elements: vec![
                worded(Element::text("Gold"), "[icon=Items.Gold] 5"),
                worded(Element::text("Day"), "Monday"),
                Element::list("Slots"),
                slot,
            ],
            ..Screen::default()
        };
        let found = |set: Option<&game::bridge::ScreenState>| -> Vec<String> {
            words_with_pictures("Hud", &screen, set)
        };
        // On its own page, those written in it.
        assert_eq!(found(None)[0], "[icon=Items.Gold] 5");
        // Playing, those shown: code's words, and each of a list's items.
        let mut state = game::bridge::ScreenState::default();
        state
            .texts
            .insert("Hud.Day".into(), "[icon=Items.Sun] Monday".into());
        state
            .items
            .insert("Hud.Slots".into(), vec!["Hoe".into(), "Can".into()]);
        assert_eq!(
            found(Some(&state)),
            [
                "[icon=Items.Gold] 5",
                "[icon=Items.Sun] Monday",
                "[icon=Items.Hoe]",
                "[icon=Items.Can]"
            ]
        );
        // What's set in place of a picture has none, and another screen's
        // words aren't this one's.
        state.texts.insert("Hud.Gold".into(), "broke".into());
        state
            .texts
            .insert("Shop.Day".into(), "[icon=Items.Hay]".into());
        assert!(
            found(Some(&state))
                .iter()
                .all(|words| !words.contains("Gold") && !words.contains("Hay"))
        );
    }

    /// A screen with no pictures of its own still loads those code puts in
    /// its words.
    #[test]
    fn a_picture_only_code_names_is_loaded() {
        let folder = std::env::temp_dir().join(format!("cas-code-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        image::RgbaImage::new(4, 4)
            .save(folder.join("Coin.png"))
            .unwrap();
        let mut editor = Editor::headless();
        editor.library = Some(crate::library::Library::open(&folder));
        let shown = [(
            "Hud".to_string(),
            Screen {
                elements: vec![Element::text("Gold")],
                ..Screen::default()
            },
        )];
        let mut state = game::bridge::ScreenState::default();
        state
            .texts
            .insert("Hud.Gold".into(), "[icon=Coin] 5".into());
        let ctx = egui::Context::default();
        let key = (icon_key("Coin"), None);
        assert!(
            !editor
                .screen_pictures(&ctx, &shown, None)
                .contains_key(&key)
        );
        assert!(
            editor
                .screen_pictures(&ctx, &shown, Some(&state))
                .contains_key(&key)
        );
        let _ = std::fs::remove_dir_all(&folder);
    }
}
