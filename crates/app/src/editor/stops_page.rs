//! What's shown of the game stopped at a line: the bar over its code, the
//! values beside the lines, the cards in Properties (what's here, how it got
//! here, what's looked at), and the Stops tab with every line it stops at.

use super::Editor;
use super::live_cards::{module_cards, named};
use super::stops::Line;
use crate::ui::fields;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::{frame, widgets};
use eframe::egui::{self, Align2, Rect, Ui, pos2, vec2};
use game::bridge::{Answer, Ask, CallFrame, Go, Place, Reason, Shown};
use std::collections::BTreeMap;

/// The ways on, with what each says when pointed at.
const WAYS: [(Go, &str, &str); 4] = [
    (Go::Continue, "Go on", "Play on until the next stop"),
    (
        Go::StepOver,
        "Next line",
        "Run this line, and stop on the next",
    ),
    (
        Go::StepInto,
        "Into it",
        "Stop on the first line of what this line calls",
    ),
    (
        Go::StepOut,
        "Out of it",
        "Run to the end of this, and stop where it was called from",
    ),
];
/// How far up from the line stopped at values are shown beside the lines.
const LINES_UP: usize = 14;
/// The longest a value beside a line may be, in letters.
const SHORT: usize = 28;
/// The most values looked inside of at once.
const MOST_INSIDE: usize = 100;

/// What a call is, without the module it's in: `hurt`, `update`.
fn what(at: &CallFrame) -> &str {
    let name = at.name.split(" in ").next().unwrap_or(&at.name);
    name.rsplit('.').next().unwrap_or(name)
}

/// Where a call is, in words: "in Slime 2's hurt".
fn whose(at: &CallFrame, on: Option<&str>) -> String {
    match on {
        Some(on) => format!("in {on}'s {}", what(at)),
        None => format!("in {}", at.name),
    }
}

/// Whether `name` is a word of its own in `line`.
fn says(line: &str, name: &str) -> bool {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    line.match_indices(name).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        !part(before) && before != Some('.') && !part(line[at + name.len()..].chars().next())
    })
}

/// What the names `known` are, beside the last line at or over `here` that
/// says each, back to where the code running began.
fn beside(code: &str, here: usize, known: &BTreeMap<String, String>) -> BTreeMap<usize, String> {
    let lines: Vec<&str> = code.lines().collect();
    let mut left: Vec<(&String, &String)> = known.iter().collect();
    let mut out = BTreeMap::new();
    for n in (here.saturating_sub(LINES_UP).max(1)..=here).rev() {
        let Some(line) = lines.get(n - 1) else {
            continue;
        };
        let line = line.split("--").next().unwrap_or(line);
        let (said, rest) = left.into_iter().partition(|(name, _)| says(line, name));
        left = rest;
        let said: Vec<(&String, &String)> = said;
        if !said.is_empty() {
            let words: Vec<String> = said.iter().map(|(n, v)| format!("{n} is {v}")).collect();
            out.insert(n, words.join(", "));
        }
        let start = line.trim_start();
        let begins = [
            "method ",
            "async method ",
            "update",
            "init",
            "enter",
            "exit",
        ];
        if begins.iter().any(|b| start.starts_with(b)) {
            break;
        }
    }
    out
}

/// Every short value call `call` of `place` sees, by name.
fn known(place: &Place, call: usize) -> BTreeMap<String, String> {
    let Some(call) = place.calls.get(call) else {
        return BTreeMap::new();
    };
    let fields = call.module.iter().flat_map(|m| &m.fields);
    let fields = fields.map(|f| (f.name.clone(), super::live_cards::shown(&f.value)));
    let own = call.variables.iter();
    // Its own variables over its module's fields of the same name.
    fields
        .chain(own.map(|v| (v.name.clone(), v.text.clone())))
        .filter(|(_, text)| text.chars().count() <= SHORT)
        .collect()
}

impl Editor {
    /// The name of the entity call `n` runs on, where the game has stopped.
    fn stopped_on(&self, n: usize) -> Option<String> {
        let id = self.stops.now.as_ref()?.place().calls.get(n)?.entity?;
        self.world.get(id).map(|e| e.name.clone())
    }

    /// The stops and values beside the lines of the code page's file, shown
    /// as `file` with the text `code`.
    pub(super) fn line_marks(&mut self, file: &str, code: &str) -> crate::ui::code_lines::Marks {
        let mut marks = crate::ui::code_lines::Marks::default();
        for line in self.stops.lines.iter().filter(|l| l.stop.file == file) {
            marks.stops.insert(line.stop.line, line.on);
        }
        if let Some(now) = &self.stops.now {
            let place = now.place();
            let at = place.pause.frames.get(self.stops.call);
            if let Some(at) = at.filter(|f| f.file_name == file) {
                marks.here = Some(at.line);
                marks.beside = beside(code, at.line, &known(place, self.stops.call));
                marks.show = self.stops.show.take();
            }
        }
        marks
    }

    /// The bar saying where the game has stopped, with the ways on; how one
    /// was asked for.
    pub(super) fn stopped_bar(&self, ui: &mut Ui) -> Option<Go> {
        let place = self.stops.now.as_ref()?.place();
        let at = place.pause.frames.first()?;
        let mut asked = None;
        let (bar, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), size::PAGE_BUTTON_H + size::GAP),
            egui::Sense::hover(),
        );
        ui.painter()
            .rect_filled(bar, size::radius::SMALL, colour::CLASH_FILL);
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar.shrink2(vec2(size::ROW_PAD, 0.0)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        row.spacing_mut().item_spacing.x = size::GAP;
        for (go, words, hint) in WAYS.into_iter().rev() {
            if widgets::plain(&mut row, words)
                .on_hover_text(hint)
                .clicked()
            {
                asked = Some(go);
            }
        }
        let left = Rect::from_min_max(
            bar.min + vec2(size::ROW_PAD, 0.0),
            pos2(row.min_rect().left() - size::GAP, bar.bottom()),
        );
        let title = format!("Stopped at line {}", at.line);
        let wide = widgets::width_of(ui, &title, text::card_title()) + size::GAP * 1.5;
        let (font, ink) = (text::card_title(), colour::WARNING);
        widgets::words_cut(ui, left, Align2::LEFT_CENTER, &title, font, ink);
        let mut said = whose(at, self.stopped_on(0).as_deref());
        if place.pause.reason == Reason::Problem
            && let Some(why) = &place.pause.message
        {
            said = format!("{said}: {why}");
        }
        widgets::words_cut(
            ui,
            left.with_min_x(left.left() + wide),
            Align2::LEFT_CENTER,
            &said,
            text::row(),
            colour::TEXT_BODY,
        );
        asked
    }

    /// Properties while the game is stopped: what's here, how it got here,
    /// and what's looked at.
    pub(super) fn stopped_properties(&mut self, ui: &mut Ui, area: Rect) {
        let head = frame::column_head(ui, area, "Stopped", "", "");
        let Some(place) = self.stops.now.as_ref().map(|n| n.place().clone()) else {
            return;
        };
        let call = self.stops.call.min(place.calls.len().saturating_sub(1));
        let on = self.stopped_on(call);
        let (mut tried, mut picked, mut inside) = (None, None, None);
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("stopped")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                let (Some(at), Some(here)) = (place.pause.frames.get(call), place.calls.get(call))
                else {
                    return;
                };
                fields::card(ui, &format!("Here, in {}", what(at)), |ui| {
                    if here.variables.is_empty() {
                        widgets::sentence(ui, "No variables of its own yet.");
                    }
                    for value in &here.variables {
                        self.shown_value(ui, value, 0, &mut inside);
                    }
                });
                if let Some(module) = &here.module {
                    let mut module = named(vec![module.clone()], &self.world);
                    if let (Some(module), Some(on)) = (module.first_mut(), &on) {
                        module.name = format!("{on}'s {}", module.name);
                    }
                    tried = module_cards(ui, &module);
                    widgets::sentence(ui, "Type a new value to try it, then go on.");
                    ui.add_space(size::GAP);
                }
                fields::card(ui, "How it got here", |ui| {
                    for (n, at) in place.pause.frames.iter().enumerate() {
                        let quiet = format!("{}, line {}", at.file_name, at.line);
                        let (_, row) = frame::list_row(ui, None, &at.name, &quiet, 0, n == call);
                        if row.clicked() && n < place.calls.len() {
                            picked = Some(n);
                        }
                    }
                });
                self.looked_card(ui);
            });
        if let Some((_, field, value)) = tried {
            let ask = Ask::Set(call, field.clone(), value.clone());
            match self.ask_stopped(ask) {
                Some(Answer::Cannot(why)) => {
                    let value = super::live_cards::shown(&value);
                    self.message = Some(format!("{field} can't be {value}: {why}"));
                }
                _ => {
                    self.stops.inside.clear();
                    self.look_again();
                }
            }
        }
        if let Some(reference) = inside {
            self.look_inside(reference);
        }
        if let Some(n) = picked {
            self.stops.call = n;
            self.look_again();
            if let Some(at) = place.pause.frames.get(n) {
                self.open_stopped_code(at);
            }
        }
    }

    /// A value's row, and what's in it under it while it's open; one clicked
    /// is given back in `clicked`.
    fn shown_value(&self, ui: &mut Ui, value: &Shown, depth: usize, clicked: &mut Option<usize>) {
        fields::row(ui, &value.name, |ui| {
            let words = widgets::label(ui, &value.text, text::mono(), colour::TEXT_BODY);
            let words = words.on_hover_text(&value.ty);
            if let Some(reference) = value.reference {
                let open = self.stops.inside.contains_key(&reference);
                let (icon, hint) = match open {
                    true => (Icon::ChevronDown, "Close it"),
                    false => (Icon::ChevronRight, "See what's in it"),
                };
                if fields::icon_button(ui, icon, hint).clicked() || words.clicked() {
                    *clicked = Some(reference);
                }
            }
        });
        let within = value.reference.and_then(|r| self.stops.inside.get(&r));
        if let Some(within) = within.filter(|_| depth < 6) {
            ui.indent(("inside", value.reference), |ui| {
                for value in within {
                    self.shown_value(ui, value, depth + 1, clicked);
                }
                if within.is_empty() {
                    widgets::sentence(ui, "Nothing in it.");
                }
            });
        }
    }

    /// Opens the value numbered `reference`, or closes it.
    fn look_inside(&mut self, reference: usize) {
        if self.stops.inside.remove(&reference).is_some() {
            return;
        }
        if let Some(Answer::Inside(page)) = self.ask_stopped(Ask::Inside(reference, 0, MOST_INSIDE))
        {
            self.stops.inside.insert(reference, page.values);
        }
    }

    /// The card of names looked at each time the game stops.
    fn looked_card(&mut self, ui: &mut Ui) {
        let (mut gone, mut added) = (None, false);
        fields::card(ui, "Look at", |ui| {
            for (n, (name, is)) in self.stops.looked.iter().enumerate() {
                fields::row(ui, name, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if fields::icon_button(ui, Icon::Close, "Look at it no more").clicked() {
                            gone = Some(n);
                        }
                        let (words, ink) = match is {
                            Ok(is) => (is, colour::TEXT_BODY),
                            Err(why) => (why, colour::TEXT_META),
                        };
                        widgets::shortened(ui, words, text::mono(), ink);
                    });
                });
            }
            let typed = fields::text_box(
                ui,
                "Something to look at",
                &mut self.stops.looking,
                "hp, or entity.position.x",
                f32::INFINITY,
            );
            added = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            fields::tip_line(
                ui,
                "Enter adds it. It's kept, and looked at each time the game stops.",
            );
        });
        if let Some(n) = gone {
            drop(self.stops.looked.remove(n));
        }
        let name = self.stops.looking.trim().to_string();
        if added && !name.is_empty() {
            self.stops.looking.clear();
            if self.stops.looked.iter().all(|(n, _)| *n != name) {
                self.stops.looked.push((name, Ok(String::new())));
            }
            self.look_again();
        }
    }

    /// The Stops tab: every line the game stops at, and whether it stops at
    /// a mistake.
    pub(super) fn stops_panel(&mut self, ui: &mut Ui, area: Rect) {
        let mut open = None;
        let mut lines = std::mem::take(&mut self.stops.lines);
        let before: Vec<_> = lines.iter().map(told).collect();
        let mistakes = self.stops.mistakes;
        let mut inside = ui.new_child(
            egui::UiBuilder::new().max_rect(area.shrink2(vec2(size::PROBLEM_ROW_PAD, size::GAP))),
        );
        egui::ScrollArea::vertical()
            .id_salt("stops")
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                if lines.is_empty() {
                    widgets::sentence(
                        ui,
                        "No lines to stop at yet: click beside a line's number in the game's code.",
                    );
                }
                lines.retain_mut(|line| {
                    let mut stays = true;
                    let id = (line.stop.file.clone(), line.stop.line);
                    ui.push_id(id, |ui| {
                        stays = stop_row(ui, line, &mut open);
                    });
                    stays
                });
                widgets::menu_line(ui);
                fields::checkbox_row(ui, "Stop at a mistake", &mut self.stops.mistakes);
                widgets::sentence(
                    ui,
                    "The game stops on the line that went wrong, with its values. A game that can stop runs a little slower, so Play makes it able to only when something here is ticked.",
                );
            });
        self.stops.lines = lines;
        let after: Vec<_> = self.stops.lines.iter().map(told).collect();
        if after != before || mistakes != self.stops.mistakes {
            self.give_stops();
        }
        if let Some((file, line)) = open {
            self.open_stopped_code(&CallFrame {
                name: String::new(),
                kind: "top",
                module: None,
                file: 0,
                file_name: file,
                line,
            });
        }
    }
}

/// What the game is told of `line`.
fn told(line: &Line) -> (String, usize, bool, Option<String>) {
    let when = line.only_when.then(|| line.stop.when.clone());
    (line.stop.file.clone(), line.stop.line, line.on, when)
}

/// A stop's row: whether it's on, where it is (a click opens it, in
/// `open`), its code, and when it stops. Whether it stays.
fn stop_row(ui: &mut Ui, line: &mut Line, open: &mut Option<(String, usize)>) -> bool {
    let mut stays = true;
    ui.horizontal(|ui| {
        ui.set_height(size::FIELD_H + size::GAP / 2.0);
        ui.spacing_mut().item_spacing.x = size::GAP;
        let place = format!("{}, line {}", line.stop.file, line.stop.line);
        fields::checkbox(ui, &format!("Stop at {place}"), &mut line.on);
        if widgets::clickable_words(ui, &place, colour::ACCENT)
            .on_hover_text("Show the line")
            .clicked()
        {
            *open = Some((line.stop.file.clone(), line.stop.line));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if fields::icon_button(ui, Icon::Close, "Take the stop away").clicked() {
                stays = false;
            }
            if line.only_when {
                let trouble = game::bridge::when_trouble(&line.stop.when);
                fields::text_box(ui, "Only when", &mut line.stop.when, "hp < 0", 180.0);
                if let Some(why) = trouble {
                    fields::icon_button(ui, Icon::WarningOutline, why);
                }
            }
            let mut chosen = usize::from(line.only_when);
            let words = ["Every time", "Only when"];
            if fields::dropdown(ui, "When it stops", &mut chosen, &words, 110.0) {
                line.only_when = chosen == 1;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                widgets::shortened(ui, &line.code, text::mono(), colour::TEXT_META);
            });
        });
    });
    stays
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_stand_beside_the_last_line_that_says_each_back_to_where_it_began() {
        let code = "module Slime {\n    int hp: 3;\n    method hurt(int much) {\n        int left: hp - much; -- hp\n        entity.hp: left;\n    }\n}\nend\n";
        let known = [("hp", "3"), ("much", "1"), ("left", "2")]
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .into();
        let shown = beside(code, 5, &known);
        assert_eq!(shown[&5], "left is 2", "entity.hp isn't its own hp");
        assert_eq!(shown[&4], "hp is 3, much is 1");
        assert_eq!(shown.len(), 2, "nothing over the method: {shown:?}");
    }
}
