//! Values to try on the Screen page: what a screen's words, bars and lists
//! show there in place of the game's. Each starts as the game last showed
//! it, if it has been played, and none is ever saved.

use super::Editor;
use super::screen_draw::Drawn;
use super::screen_page::OpenScreen;
use crate::ui::fields::{self, Number};
use crate::ui::icons::{self, Icon};
use crate::ui::theme::{colour, size, text};
use crate::ui::{ribbon, widgets};
use eframe::egui::{self, Align2, Rect, Ui, pos2, vec2};
use game::bridge::ScreenState;
use game::screens::{self, Fit, Screen, Shows};
use std::collections::{BTreeMap, BTreeSet};

/// What's being tried on a screen, in place of what the game last showed.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Trying {
    /// The game's values, by the code that reads them (`Bag.gold`).
    values: BTreeMap<String, String>,
    /// How many items lists have, by the list's name.
    items: BTreeMap<String, usize>,
}

/// How many items a list shows while nothing says.
const SOME_ITEMS: usize = 3;
/// How many it has when everything is at its longest.
const MANY_ITEMS: usize = 12;
/// How wide the window of values is.
const WIDE: f32 = 340.0;
/// How wide a value's name is there, and a number's box.
const NAME_W: f32 = 116.0;
const NUMBER_W: f32 = 72.0;

/// `words` split at the code in them: what's written before each `{…}`,
/// the code in it, and what's written after the last.
fn parts(words: &str) -> (Vec<(String, String)>, String) {
    let mut found = Vec::new();
    let mut plain = String::new();
    let mut code = String::new();
    let mut deep = 0_usize;
    let mut quoted = false;
    for c in words.chars() {
        match c {
            '"' if deep > 0 => {
                quoted = !quoted;
                code.push(c);
            }
            '{' if !quoted => {
                if deep > 0 {
                    code.push(c);
                }
                deep += 1;
            }
            '}' if !quoted && deep > 0 => {
                deep -= 1;
                if deep > 0 {
                    code.push(c);
                } else {
                    let read = std::mem::take(&mut code);
                    found.push((std::mem::take(&mut plain), read.trim().to_string()));
                }
            }
            _ if deep > 0 => code.push(c),
            _ => plain.push(c),
        }
    }
    // Braces never closed are words like any other.
    if deep > 0 {
        plain.push('{');
        plain.push_str(&code);
    }
    (found, plain)
}

/// `words` with the code in them replaced by what `value` says it is; a
/// list's `{item}` is left for the list.
fn filled(words: &str, value: impl Fn(&str) -> String) -> String {
    let (found, rest) = parts(words);
    let mut out = String::new();
    for (plain, code) in found {
        out.push_str(&plain);
        if code == "item" {
            out.push_str("{item}");
        } else {
            out.push_str(&value(&code));
        }
    }
    out + &rest
}

/// What the code in `words` came to, from `shown`, the words the game made
/// of them. Nothing where that can't be told.
fn read_back(words: &str, shown: &str) -> Vec<(String, String)> {
    let (found, rest) = parts(words);
    let mut left = shown;
    let mut values = Vec::new();
    for (n, (plain, code)) in found.iter().enumerate() {
        let Some(after) = left.strip_prefix(plain.as_str()) else {
            return Vec::new();
        };
        let (next, last) = match found.get(n + 1) {
            Some((next, _)) => (next, false),
            None => (&rest, true),
        };
        let end = match (next.is_empty(), last) {
            (true, true) => Some(after.len()),
            // Two values with nothing between them.
            (true, false) => None,
            (false, true) => after
                .ends_with(next.as_str())
                .then(|| after.len() - next.len()),
            (false, false) => after.find(next.as_str()),
        };
        let Some(end) = end else {
            return Vec::new();
        };
        values.push((code.clone(), after[..end].to_string()));
        left = &after[end..];
    }
    values
}

/// A name for `code` to stand in for its value: `Bag.gold` shows as gold.
fn stand_in(code: &str) -> String {
    // Of a longer piece of code, the first thing it reads.
    let reads = code
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
        .find(|w| w.contains('.') && w.starts_with(char::is_alphabetic));
    let code = match code.contains(char::is_whitespace) {
        true => reads.unwrap_or(code),
        false => code,
    };
    let name = code
        .split(['(', ':'])
        .next()
        .unwrap_or(code)
        .rsplit('.')
        .next()
        .unwrap_or(code);
    name.trim().to_string()
}

/// Yes and no, as code writes them.
const YES: &str = "true";
const NO: &str = "false";

/// Whether `value` is a yes or a no.
fn is_yes_or_no(value: Option<&String>) -> bool {
    value.is_some_and(|v| v == YES || v == NO)
}

/// The parts of a screen that `state` hides, by path.
pub(super) fn hidden_by(state: &ScreenState) -> BTreeSet<String> {
    let hidden = state.parts.iter().filter(|(_, shown)| !**shown);
    hidden.map(|(path, _)| path.clone()).collect()
}

/// `value` as a number, if it's one.
fn number(value: &str) -> Option<f64> {
    let value: f64 = value.trim().parse().ok()?;
    value.is_finite().then_some(value)
}

/// `value` as people write it: whole where it's whole.
fn written(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
    }
}

/// What a screen reads from the game, in the order its parts have it.
#[derive(Debug, Clone, PartialEq)]
struct Reads {
    /// The code read, and what the game last showed for it, if known.
    values: Vec<(String, Option<String>)>,
    /// The lists, and the items the game last gave each.
    lists: Vec<(String, Option<Vec<String>>)>,
}

/// What `screen` (called `name`) reads from the game, `played` being the
/// screens as it last showed them.
fn reads(name: &str, screen: &Screen, played: &ScreenState) -> Reads {
    let mut found = Reads {
        values: Vec::new(),
        lists: Vec::new(),
    };
    let mut add = |code: &str, value: Option<String>| {
        let known = found.values.iter_mut().find(|(c, _)| c == code);
        match known {
            Some((_, was)) => {
                if was.is_none() {
                    *was = value;
                }
            }
            None => found.values.push((code.to_string(), value)),
        }
    };
    for element in &screen.elements {
        let path = format!("{name}.{}", element.name);
        match &element.shows {
            Shows::Text { words, .. } | Shows::Button { words, .. } => {
                let shown = played.texts.get(&path);
                let values = shown.map_or(Vec::new(), |shown| read_back(words, shown));
                for (_, code) in parts(words).0.iter().filter(|(_, c)| c != "item") {
                    let value = values.iter().find(|(c, _)| c == code);
                    add(code, value.map(|(_, v)| v.clone()));
                }
            }
            Shows::TextBox { hint, .. } => {
                let shown = played.hints.get(&path);
                let values = shown.map_or(Vec::new(), |shown| read_back(hint, shown));
                for (_, code) in &parts(hint).0 {
                    let value = values.iter().find(|(c, _)| c == code);
                    add(code, value.map(|(_, v)| v.clone()));
                }
            }
            Shows::Bar { value, most, .. } => {
                let shown = played.bars.get(&path);
                for (code, value) in [(value, shown.map(|b| b.0)), (most, shown.map(|b| b.1))] {
                    let code = code.trim();
                    if !code.is_empty() && number(code).is_none() {
                        add(code, value.map(written));
                    }
                }
            }
            _ => {}
        }
        let shown = played.parts.get(&path);
        let tie = element.shown_while.trim();
        if !tie.is_empty() {
            add(tie, Some(shown.copied().unwrap_or(true).to_string()));
        }
    }
    for element in &screen.elements {
        if matches!(element.shows, Shows::List { .. }) {
            let items = played.items.get(&format!("{name}.{}", element.name));
            found.lists.push((element.name.clone(), items.cloned()));
        }
    }
    found
}

impl Trying {
    /// How many values and lists are being tried.
    pub(super) fn count(&self) -> usize {
        self.values.len() + self.items.len()
    }

    /// Whether a value read in `words` is being tried.
    fn has(&self, words: &str) -> bool {
        let read = parts(words).0;
        read.iter().any(|(_, code)| self.values.contains_key(code))
    }

    /// The screen of `page` as it's shown there: its words, bars and lists
    /// with the values tried, and what the game last showed for the rest.
    pub(super) fn state(&self, page: &OpenScreen, played: &ScreenState) -> ScreenState {
        let reads = reads(&page.name, &page.screen, played);
        let known = |code: &str| -> Option<&String> {
            self.values.get(code).or_else(|| {
                let (_, value) = reads.values.iter().find(|(c, _)| c == code)?;
                value.as_ref()
            })
        };
        let mut state = ScreenState::default();
        for element in &page.screen.elements {
            let path = format!("{}.{}", page.name, element.name);
            let tie = element.shown_while.trim();
            let own = page.screen.items_from(element).is_some();
            if own && !self.values.contains_key(tie) {
                if let Some(shown) = played.item_shown.get(&path) {
                    state.item_shown.insert(path.clone(), shown.clone());
                }
            } else if known(tie).is_some_and(|shown| shown == NO) {
                state.parts.insert(path.clone(), false);
            }
            if let Some(colours) = played.item_colours.get(&path).filter(|_| own) {
                state.item_colours.insert(path.clone(), colours.clone());
            }
            if !element.colour_from.trim().is_empty()
                && let Some(colour) = played.colours.get(&path)
            {
                state.colours.insert(path.clone(), *colour);
            }
            match &element.shows {
                Shows::Text { words, .. } | Shows::Button { words, .. } => {
                    let shown = filled(words, |code| {
                        known(code).cloned().unwrap_or_else(|| stand_in(code))
                    });
                    let own = page.screen.items_from(element).and_then(|_| {
                        let list = page.screen.list_of(element)?;
                        let last = played.items.get(&format!("{}.{}", page.name, list.name));
                        Some((list, last.map(Vec::len)))
                    });
                    if let Some((list, last)) = own {
                        // Each item's, as the game last had it.
                        let many = self.items.get(&list.name).copied();
                        let was = played.item_words.get(&path);
                        let made = (0..many.unwrap_or(last.unwrap_or(some_items(list)))).map(|n| {
                            let was = was.filter(|w| !w.is_empty()).map(|w| &w[n % w.len()]);
                            let values = was.map_or(Vec::new(), |was| read_back(words, was));
                            if was.is_some_and(String::is_empty) && !self.has(words) {
                                return String::new();
                            }
                            filled(words, |code| {
                                let read = values.iter().find(|(c, _)| c == code);
                                let tried = self.values.get(code);
                                tried
                                    .or(read.map(|(_, v)| v))
                                    .cloned()
                                    .unwrap_or_else(|| stand_in(code))
                            })
                        });
                        state.item_words.insert(path, made.collect());
                        continue;
                    }
                    // Words code itself set, where nothing's written.
                    let set = words.is_empty().then(|| played.texts.get(&path)).flatten();
                    state.texts.insert(path, set.cloned().unwrap_or(shown));
                }
                Shows::TextBox { hint, .. } => {
                    let shown = filled(hint, |code| {
                        known(code).cloned().unwrap_or_else(|| stand_in(code))
                    });
                    state.hints.insert(path, shown);
                }
                Shows::Bar { value, most, .. } => {
                    let of = |code: &str| {
                        number(code).or_else(|| known(code.trim()).and_then(|v| number(v)))
                    };
                    let most = if most.trim().is_empty() { "1" } else { most };
                    let shown = of(value).zip(of(most));
                    if let Some(shown) = shown.or_else(|| played.bars.get(&path).copied()) {
                        state.bars.insert(path, shown);
                    }
                }
                Shows::List { .. } => {
                    let last = played.items.get(&path);
                    let many = self.items.get(&element.name).copied();
                    let many = many.or(last.is_none().then(|| some_items(element)));
                    state.items.insert(path, items(many, last));
                }
                _ => {}
            }
        }
        state
    }

    /// Everything as long as it might get: numbers with more digits, words
    /// twice as long, lists of many items.
    fn longest(&mut self, reads: &Reads) {
        for (code, last) in reads
            .values
            .iter()
            .filter(|(_, v)| !is_yes_or_no(v.as_ref()))
        {
            let now = self.values.get(code).or(last.as_ref());
            let long = match now {
                Some(value) if number(value).is_some() => "9".repeat(value.trim().len() + 2),
                Some(words) if !words.trim().is_empty() => format!("{words} {words}"),
                _ => format!("{0} {0} {0}", stand_in(code)),
            };
            self.values.insert(code.clone(), long);
        }
        for (list, last) in &reads.lists {
            let many = last.as_ref().map_or(0, |l| l.len() * 2).max(MANY_ITEMS);
            self.items
                .insert(list.clone(), many.min(screens::MOST_ITEMS));
        }
    }

    /// Everything empty: no words, nothing in lists, and 0 for numbers.
    fn empty(&mut self, reads: &Reads) {
        for (code, last) in reads
            .values
            .iter()
            .filter(|(_, v)| !is_yes_or_no(v.as_ref()))
        {
            let now = self.values.get(code).or(last.as_ref());
            let none = match now.is_some_and(|v| number(v).is_some()) {
                true => "0",
                false => "",
            };
            self.values.insert(code.clone(), none.to_string());
        }
        for (list, _) in &reads.lists {
            self.items.insert(list.clone(), 0);
        }
    }
}

/// How many items `list` shows before the game has given it any.
fn some_items(list: &screens::Element) -> usize {
    match list.shows {
        Shows::List { grid: true, .. } => MANY_ITEMS,
        _ => SOME_ITEMS,
    }
}

/// A list's items: those it `last` had, or made-up ones; as `many` as
/// asked, gone round again where there aren't enough.
fn items(many: Option<usize>, last: Option<&Vec<String>>) -> Vec<String> {
    let known = last.filter(|items| !items.is_empty());
    let many = many.unwrap_or_else(|| last.map_or(SOME_ITEMS, Vec::len));
    (0..many)
        .map(|n| match known {
            Some(items) => items[n % items.len()].clone(),
            None => format!("Item {}", n + 1),
        })
        .collect()
}

impl Editor {
    /// Keeps what the game's screens showed as it stops, for their pages to
    /// start from.
    pub(super) fn keep_played_screens(&mut self) {
        if let Some(game) = &self.game {
            self.screens_played = game.screen_state();
        }
    }

    /// Values to try, on the ribbon: its button and the window it opens.
    pub(super) fn values_button(&mut self, row: &mut Ui) {
        let button = ribbon::row(row, Icon::Sliders, "Values to try")
            .on_hover_text("Try a long name or a big number: only on this page, and never saved");
        let Some(page) = &mut self.screen_page else {
            return;
        };
        let reads = reads(&page.name, &page.screen, &self.screens_played);
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            // To the left, clear of what's pinned to the screen's right.
            .align(egui::RectAlign::BOTTOM_END)
            .show(|ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::same(size::GAP as i8))
                    .show(ui, |ui| {
                        ui.set_width(WIDE);
                        let down = egui::Layout::top_down(egui::Align::Min);
                        ui.with_layout(down, |ui| values_window(ui, &mut page.trying, &reads));
                    });
            });
    }
}

/// The window of values: a row each, and buttons for all of them.
fn values_window(ui: &mut Ui, trying: &mut Trying, reads: &Reads) {
    ui.spacing_mut().item_spacing.y = size::ROW_GAP;
    widgets::label(
        ui,
        "Values to try",
        text::column_title(),
        colour::TEXT_EMPHASIS,
    );
    widgets::sentence(
        ui,
        "What the screen shows while you draw it. Never saved, and never in your game.",
    );
    if reads.values.is_empty() && reads.lists.is_empty() {
        widgets::sentence(
            ui,
            "This screen shows nothing from the game yet. Words like Gold {Bag.gold}, a bar's value and a list would be here.",
        );
        return;
    }
    let row = |ui: &mut Ui, name: &str, add: &mut dyn FnMut(&mut Ui)| {
        let wanted = vec2(ui.available_width(), size::FIELD_H);
        let across = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(wanted, across, |ui| {
            ui.spacing_mut().item_spacing.x = size::GAP;
            let (spot, _) =
                ui.allocate_exact_size(vec2(NAME_W, size::FIELD_H), egui::Sense::hover());
            let ink = colour::ACCENT;
            widgets::words_cut(ui, spot, Align2::LEFT_CENTER, name, text::mono(), ink);
            add(ui);
        });
    };
    egui::ScrollArea::vertical()
        .id_salt("values to try")
        .max_height(size::SEARCH_LIST_H)
        .show(ui, |ui| {
            for (code, last) in &reads.values {
                let now = trying.values.get(code).or(last.as_ref()).cloned();
                row(ui, code, &mut |ui| {
                    if let Some(changed) = value_field(ui, code, now.clone(), last.as_deref()) {
                        trying.values.insert(code.clone(), changed);
                    }
                });
            }
            for (list, last) in &reads.lists {
                let was = last.as_ref().map_or(SOME_ITEMS, Vec::len);
                let mut many = trying.items.get(list).copied().unwrap_or(was) as f64;
                let most = (was * 2).max(MANY_ITEMS * 2) as f64;
                row(ui, list, &mut |ui| {
                    let whole = Number::whole(0.0, screens::MOST_ITEMS as f64).unit(" items");
                    if slid_number(ui, list, &mut many, most, &whole) {
                        trying.items.insert(list.clone(), many.round() as usize);
                    }
                });
            }
        });
    widgets::menu_line(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP;
        if widgets::plain(ui, "As last played")
            .on_hover_text("What the game showed when it was last stopped, or the values' names")
            .clicked()
        {
            *trying = Trying::default();
        }
        if widgets::plain(ui, "Longest").clicked() {
            trying.longest(reads);
        }
        if widgets::plain(ui, "Empty").clicked() {
            trying.empty(reads);
        }
    });
}

/// One value's field: a slider and its number for a number, a line to type
/// in for words. What it's changed to, if it was.
fn value_field(ui: &mut Ui, code: &str, now: Option<String>, last: Option<&str>) -> Option<String> {
    if is_yes_or_no(now.as_ref()) {
        let mut shown = now.as_deref() == Some(YES);
        let ways = [(true, "Yes"), (false, "No")];
        return widgets::segmented(ui, code, &mut shown, &ways)
            .then(|| if shown { YES } else { NO }.to_string());
    }
    let as_number = now.as_deref().and_then(number);
    if let Some(mut value) = as_number {
        // The same however far it's slid: from what the game last showed.
        let from = last.and_then(number).unwrap_or(value).abs();
        let most = (from * 2.0).clamp(100.0, 1e9);
        let any = Number::whole(-1e9, 1e9);
        return slid_number(ui, code, &mut value, most, &any).then(|| written(value));
    }
    let mut words = now.unwrap_or_default();
    let hint = stand_in(code);
    fields::text_box(ui, code, &mut words, &hint, f32::INFINITY)
        .changed()
        .then_some(words)
}

/// A slider up to `most` and the number beside it; whether either changed
/// `value`.
fn slid_number(ui: &mut Ui, name: &str, value: &mut f64, most: f64, number: &Number) -> bool {
    let wide = (ui.available_width() - NUMBER_W - size::GAP).max(size::SLIDER_KNOB * 2.0);
    let slid = ui
        .allocate_ui(vec2(wide, size::FIELD_H), |ui| {
            fields::slider(ui, name, value, 0.0, most).changed()
        })
        .inner;
    if slid {
        *value = value.round();
    }
    fields::number_box(ui, name, value, number, NUMBER_W).changed() | slid
}

/// The parts of `screen` whose words run into each other as `drawn`, two by
/// two: those in the same part, one of them words on a line of their own.
fn overlaps(screen: &Screen, drawn: &[Drawn]) -> Vec<(usize, usize, Rect)> {
    let line = |d: &Drawn| {
        let one = matches!(
            screen.elements[d.element].shows,
            Shows::Text {
                fit: Fit::OneLine,
                ..
            }
        );
        one && !d.words.trim().is_empty()
    };
    let seen = |d: &Drawn| match screen.elements[d.element].shows {
        Shows::Text { .. } => !d.words.trim().is_empty(),
        Shows::Picture { .. } | Shows::Button { .. } | Shows::TextBox { .. } => true,
        _ => false,
    };
    let seen: Vec<&Drawn> = drawn.iter().filter(|d| d.fade > 0.01 && seen(d)).collect();
    let mut found: Vec<(usize, usize, Rect)> = Vec::new();
    for (n, a) in seen.iter().enumerate() {
        for b in &seen[n + 1..] {
            let [one, other] = [a, b].map(|d| &screen.elements[d.element]);
            // The same words twice are a shadow.
            let beside = one.parent == other.parent && a.item == b.item && a.words != b.words;
            if !beside || !(line(a) || line(b)) {
                continue;
            }
            let both = a.rect.intersect(b.rect);
            // Letters have room over and under them: a little of that shared
            // is nothing.
            let low = a.rect.height().min(b.rect.height());
            if both.is_positive() && both.width() > 1.0 && both.height() > low * 0.3 {
                let known = |f: &(usize, usize, Rect)| (f.0, f.1) == (a.element, b.element);
                if !found.iter().any(known) {
                    found.push((a.element, b.element, a.rect.union(b.rect)));
                }
            }
        }
    }
    found
}

/// Says which parts of `page`'s screen, as `drawn`, run into each other:
/// under what the first two sit in, within `room`.
pub(super) fn say_overlaps(ui: &Ui, room: Rect, page: &OpenScreen, drawn: &[Drawn]) {
    let screen = &page.screen;
    let found = overlaps(screen, drawn);
    let Some(&(a, b, both)) = found.first() else {
        return;
    };
    let parent = screen.elements[a].parent.as_ref();
    let holder = drawn
        .iter()
        .find(|d| Some(&screen.elements[d.element].name) == parent);
    let at = holder.map_or(both, |d| d.rect);
    // Under the picked part's own pill, if that's what holds them.
    let under = match holder.is_some_and(|d| page.picked == Some(d.element)) {
        true => 2.0 * (size::PILL_H + size::GAP),
        false => size::GAP,
    };
    let [a, b] = [a, b].map(|n| &screen.elements[n].name);
    let more = match found.len() - 1 {
        0 => String::new(),
        n => format!(", and {n} more"),
    };
    let words = format!("{a} and {b} overlap here{more}");
    let painter = ui.painter();
    let icon_w = size::ICON_SMALL + size::GAP;
    let wide = widgets::width_of(ui, &words, text::small()) + icon_w + 2.0 * size::PILL_PAD;
    let right = at.right().clamp(
        (room.left() + wide).min(room.right()),
        room.right() - size::GAP,
    );
    let mut pill = Rect::from_min_size(
        pos2(right - wide, at.bottom() + under),
        vec2(wide, size::PILL_H),
    );
    if pill.bottom() > room.bottom() {
        pill = pill.translate(vec2(0.0, at.top() - under - pill.bottom()));
    }
    painter.rect(
        pill,
        size::radius::CONTROL,
        colour::PILL,
        egui::Stroke::new(size::LINE, colour::WARNING),
        egui::StrokeKind::Inside,
    );
    let spot = Rect::from_center_size(
        pos2(
            pill.left() + size::PILL_PAD + size::ICON_SMALL / 2.0,
            pill.center().y,
        ),
        vec2(size::ICON_SMALL, size::ICON_SMALL),
    );
    icons::icon(painter, spot, Icon::WarningOutline, colour::WARNING);
    let left = pos2(spot.right() + size::GAP, pill.center().y);
    let ink = colour::TEXT_PRIMARY;
    painter.text(left, Align2::LEFT_CENTER, words, text::small(), ink);
}

#[cfg(test)]
#[path = "screen_values_tests.rs"]
mod tests;
