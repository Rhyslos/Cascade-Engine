//! What opens over a graph: the menu of nodes, found by typing or by
//! group, and a slot's box being filled in where it is.

use super::graph::{Done, Dragging, End, FrameAct, Given, Graph, GraphView, Held, Laid, slot_of};
use super::icons::Icon;
use super::theme::{colour, size, text};
use super::{fields, graph_draw as draw, widgets};
use eframe::egui::{self, Color32, Pos2, Rect, Ui, Vec2, pos2, vec2};

/// The menu of nodes, open: for the line let go there, or for anything.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Searching {
    /// The slot the line in hand is from, if one was let go.
    pub(crate) loose: Option<End>,
    /// Where it's open, in the graph: where the new node goes.
    pub(crate) at: Pos2,
    pub(crate) typed: String,
    pub(crate) chosen: usize,
    /// The group whose nodes are listed.
    group: Option<String>,
    /// The box takes the keyboard on the frame it opens.
    focus: bool,
}

impl Searching {
    pub(crate) fn new(loose: Option<End>, at: Pos2) -> Self {
        Self {
            loose,
            at,
            typed: String::new(),
            chosen: 0,
            group: None,
            focus: true,
        }
    }
}

/// Something the menu offers.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Offer {
    pub(crate) label: String,
    /// A quiet word after it.
    pub(crate) detail: String,
    /// The group it's listed in; none for one listed at once.
    pub(crate) group: String,
    pub(crate) icon: Option<Icon>,
    pub(crate) tint: Option<Color32>,
}

/// Whether every word of `typed` is in `offer`'s words.
pub(crate) fn matches(offer: &Offer, typed: &str) -> bool {
    let words = format!("{} {} {}", offer.label, offer.detail, offer.group).to_lowercase();
    typed
        .to_lowercase()
        .split_whitespace()
        .all(|w| words.contains(w))
}

/// How well `offer` answers `typed`: its name starting with it first.
fn rank(offer: &Offer, typed: &str) -> u8 {
    let (label, typed) = (offer.label.to_lowercase(), typed.trim().to_lowercase());
    if label.starts_with(&typed) {
        0
    } else if label.contains(&typed) {
        1
    } else {
        2
    }
}

/// A row of the menu.
enum Row<'a> {
    /// The offer at this place.
    Offer(usize),
    /// A group, opened by a click.
    Group(&'a str),
    /// Back out of the group open.
    Back(&'a str),
}

/// The menu open over a graph, its first line (`says`) what it lists:
/// the slot a line is from, where it's open (in the graph), and the place
/// in `offers` of what was taken. Up, Down and Enter choose, Right opens a
/// group and Left leaves it, Esc or a click elsewhere closes the menu.
pub(crate) fn menu(
    ui: &mut Ui,
    area: Rect,
    view: &GraphView,
    dragging: &mut Dragging,
    says: &str,
    offers: &[Offer],
) -> Option<(Option<End>, Pos2, usize)> {
    let searching = dragging.searching.as_mut()?;
    let typing = !searching.typed.trim().is_empty();
    let mut rows: Vec<Row<'_>> = Vec::new();
    if typing {
        let mut found: Vec<usize> = (0..offers.len())
            .filter(|&n| matches(&offers[n], &searching.typed))
            .collect();
        found.sort_by_key(|&n| rank(&offers[n], &searching.typed));
        rows.extend(found.into_iter().map(Row::Offer));
    } else if let Some(group) = &searching.group {
        rows.push(Row::Back(group));
        let inside = (0..offers.len()).filter(|&n| offers[n].group == *group);
        rows.extend(inside.map(Row::Offer));
    } else {
        let plain = (0..offers.len()).filter(|&n| offers[n].group.is_empty());
        rows.extend(plain.map(Row::Offer));
        let mut groups: Vec<&str> = Vec::new();
        for offer in offers {
            if !offer.group.is_empty() && !groups.contains(&offer.group.as_str()) {
                groups.push(&offer.group);
            }
        }
        rows.extend(groups.into_iter().map(Row::Group));
    }
    let count = rows.len();
    let none = egui::Modifiers::NONE;
    let (up, down, enter, escape, right, left) = ui.input_mut(|i| {
        (
            i.consume_key(none, egui::Key::ArrowUp),
            i.consume_key(none, egui::Key::ArrowDown),
            i.consume_key(none, egui::Key::Enter),
            i.consume_key(none, egui::Key::Escape),
            !typing && i.consume_key(none, egui::Key::ArrowRight),
            !typing && i.consume_key(none, egui::Key::ArrowLeft),
        )
    });
    if down && count > 0 {
        searching.chosen = (searching.chosen + 1) % count;
    }
    if up && count > 0 {
        searching.chosen = (searching.chosen + count - 1) % count;
    }
    searching.chosen = searching.chosen.min(count.saturating_sub(1));
    let keyed = up || down;
    let mut taken = (enter || right).then_some(searching.chosen);
    let width = 224.0;
    let popup_id = ui.id().with("graph menu");
    let height = ui
        .ctx()
        .memory(|m| m.area_rect(popup_id))
        .map_or(MENU_H, |r| r.height());
    let corner = corner(
        area,
        view.on_screen(area, searching.at),
        vec2(width + 2.0 * size::MENU_PAD, height),
    );
    let popup = egui::Area::new(popup_id)
        .order(egui::Order::Foreground)
        .fixed_pos(corner)
        .show(ui.ctx(), |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_width(width);
                let field = fields::search_box(
                    ui,
                    "Find a node",
                    &mut searching.typed,
                    "Search",
                    f32::INFINITY,
                );
                if searching.focus {
                    field.request_focus();
                }
                if field.changed() {
                    searching.chosen = 0;
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(size::GAP);
                if !says.is_empty() && !typing && searching.group.is_none() {
                    widgets::label(ui, says, text::small(), colour::TEXT_META);
                    ui.add_space(4.0);
                }
                egui::ScrollArea::vertical()
                    .id_salt(("graph menu rows", &searching.group, typing))
                    .max_height(size::SEARCH_LIST_H)
                    .show(ui, |ui| {
                        if rows.is_empty() {
                            widgets::label(ui, "Nothing fits.", text::row(), colour::TEXT_META);
                        }
                        let mut had_plain = false;
                        let mut in_groups = false;
                        for (n, row) in rows.iter().enumerate() {
                            if matches!(row, Row::Group(_)) && had_plain && !in_groups {
                                widgets::menu_line(ui);
                            }
                            in_groups = matches!(row, Row::Group(_));
                            had_plain |= matches!(row, Row::Offer(_));
                            let chosen = n == searching.chosen;
                            let response = match row {
                                Row::Offer(o) => {
                                    let offer = &offers[*o];
                                    let detail = if typing && offer.detail.is_empty() {
                                        &offer.group
                                    } else {
                                        &offer.detail
                                    };
                                    offer_row(ui, offer, detail, chosen)
                                }
                                Row::Group(name) => {
                                    widgets::result_row(ui, None, name, "", "›", chosen)
                                }
                                Row::Back(name) => widgets::result_row(
                                    ui,
                                    None,
                                    &format!("‹  {name}"),
                                    "",
                                    "",
                                    chosen,
                                ),
                            };
                            if chosen && keyed {
                                response.scroll_to_me(None);
                            }
                            #[cfg(test)]
                            super::test_window::note(&response, &row_name(row, offers));
                            let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
                            if response.hovered() && moved {
                                searching.chosen = n;
                            }
                            if response.clicked() {
                                taken = Some(n);
                            }
                        }
                    });
            });
        });
    let mut pick = None;
    match taken.and_then(|n| rows.get(n)) {
        Some(Row::Offer(n)) if !right => pick = Some(*n),
        Some(Row::Group(name)) => {
            let name = name.to_string();
            drop(rows);
            searching.group = Some(name);
            searching.chosen = 1;
        }
        Some(Row::Back(_)) if !right => {
            drop(rows);
            searching.group = None;
            searching.chosen = 0;
        }
        _ if left && searching.group.is_some() => {
            drop(rows);
            searching.group = None;
            searching.chosen = 0;
        }
        _ => {}
    }
    // The press that opened it may be in this same frame.
    let first = std::mem::take(&mut searching.focus);
    let away =
        !first && ui.input(|i| i.pointer.any_pressed()) && !popup.response.contains_pointer();
    let (loose, at) = (searching.loose, searching.at);
    if escape || away || pick.is_some() {
        dragging.searching = None;
    }
    pick.map(|n| (loose, at, n))
}

/// What a row is called, for tests to find it.
#[cfg(test)]
fn row_name(row: &Row<'_>, offers: &[Offer]) -> String {
    match row {
        Row::Offer(n) => format!("menu {}", offers[*n].label),
        Row::Group(name) => format!("menu {name} ›"),
        Row::Back(_) => "menu back".to_string(),
    }
}

/// An offer's row, its mark in its colour.
fn offer_row(ui: &mut Ui, offer: &Offer, detail: &str, chosen: bool) -> egui::Response {
    let marked = offer.tint.is_some() || offer.icon.is_some();
    // Its name after the mark, as one with an icon has it.
    let response = widgets::result_row(
        ui,
        None,
        &format!("{}{}", if marked { "      " } else { "" }, offer.label),
        detail,
        "",
        chosen,
    );
    let rect = response.rect;
    let spot = Rect::from_center_size(
        pos2(rect.left() + size::GAP + 9.0, rect.center().y),
        Vec2::splat(17.0),
    );
    if let Some(tint) = offer.tint {
        match offer.icon {
            Some(icon) => {
                ui.painter().rect_filled(spot, 4.0, tint);
                super::icons::icon(ui.painter(), spot.shrink(3.0), icon, Color32::WHITE);
            }
            None => {
                // A grey head's colour would hardly show as a dot.
                let grey = tint == super::theme::node::VALUE;
                let tint = if grey { colour::TEXT_META } else { tint };
                ui.painter().circle_filled(spot.center(), 4.0, tint);
            }
        }
    }
    response
}

/// How high the menu is before it's first drawn.
const MENU_H: f32 = 340.0;

/// Where something of `size` goes to open at `at`: under it, or over it
/// where there's no room under, always wholly inside `area`.
pub(crate) fn corner(area: Rect, at: Pos2, size: Vec2) -> Pos2 {
    let y = if at.y + size.y > area.bottom() {
        at.y - size.y
    } else {
        at.y
    };
    pos2(
        at.x.min(area.right() - size.x).max(area.left()),
        y.min(area.bottom() - size.y).max(area.top()),
    )
}

/// A box being filled in: a slot's, or a note's title.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Editing {
    what: What,
    typed: String,
    /// Which of a place's two numbers.
    part: usize,
    chosen: usize,
    /// It opened this frame: it takes the keyboard, everything chosen.
    first: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Slot(End),
    Frame(usize),
}

impl Editing {
    /// A note's title.
    pub(crate) fn name(frame: usize, title: &str) -> Self {
        Self::new(What::Frame(frame), title.to_string())
    }

    fn new(what: What, typed: String) -> Self {
        Self {
            what,
            typed,
            part: 0,
            chosen: 0,
            first: true,
        }
    }
}

/// A click on a slot's box: a tick turns, anything else opens to be filled
/// in where it is.
pub(crate) fn open_box(graph: &Graph<'_>, end: End, dragging: &mut Dragging, done: &mut Done) {
    let Some(held) = slot_of(graph.nodes, end).and_then(|s| s.held.as_ref()) else {
        return;
    };
    let typed = match held {
        Held::Tick(on) => {
            done.given = Some((end, Given::Tick(!on)));
            return;
        }
        Held::Words(words) => words.clone(),
        Held::Number(n) => draw::number(*n),
        Held::Place(xy) => draw::number(xy[0]),
        Held::Choice(..) | Held::Colour(_) => String::new(),
    };
    dragging.editing = Some(Editing::new(What::Slot(end), typed));
}

/// The box being filled in, drawn over the graph: Enter or a click
/// elsewhere keeps what's typed, Esc leaves it as it was.
pub(crate) fn boxes(
    ui: &mut Ui,
    area: Rect,
    graph: &Graph<'_>,
    laid: &[Laid],
    view: &GraphView,
    dragging: &mut Dragging,
    done: &mut Done,
) {
    let Some(mut editing) = dragging.editing.take() else {
        return;
    };
    let keep = match editing.what {
        What::Frame(f) => {
            let Some(frame) = graph.frames.get(f) else {
                return;
            };
            let head = Rect::from_min_size(
                frame.rect.min,
                vec2(frame.rect.width(), super::graph::FRAME_HEAD),
            );
            let room = view.rect_on_screen(area, head).shrink(3.0);
            match typed_in(ui, room, view.zoom, &mut editing) {
                Typed::Still => true,
                Typed::Kept => {
                    done.frame = Some((f, FrameAct::Name(editing.typed.trim().to_string())));
                    false
                }
                Typed::Left => false,
            }
        }
        What::Slot(end) => {
            let held = slot_of(graph.nodes, end).and_then(|s| s.held.as_ref());
            let room = laid
                .get(end.node)
                .and_then(|l| l.boxes.get(end.slot).copied().flatten());
            let (Some(held), Some(room)) = (held, room) else {
                return;
            };
            let room = view.rect_on_screen(area, room);
            slot_box(ui, area, graph, end, held, room, view, &mut editing, done)
        }
    };
    if keep && dragging.editing.is_none() {
        editing.first = false;
        dragging.editing = Some(editing);
    }
}

/// A slot's box open at `room`; whether it stays open.
#[allow(clippy::too_many_arguments)]
fn slot_box(
    ui: &mut Ui,
    area: Rect,
    graph: &Graph<'_>,
    end: End,
    held: &Held,
    room: Rect,
    view: &GraphView,
    editing: &mut Editing,
    done: &mut Done,
) -> bool {
    match held {
        Held::Tick(_) => false,
        Held::Words(_) => match typed_in(ui, room, view.zoom, editing) {
            Typed::Still => true,
            Typed::Kept => {
                done.given = Some((end, Given::Words(editing.typed.clone())));
                false
            }
            Typed::Left => false,
        },
        Held::Number(_) => match typed_in(ui, room, view.zoom, editing) {
            Typed::Still => true,
            Typed::Kept => {
                if let Some(n) = fields::read_number(&editing.typed) {
                    done.given = Some((end, Given::Number(n)));
                }
                false
            }
            Typed::Left => false,
        },
        Held::Place(xy) => {
            let tab = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab));
            let half = draw::halves(room)[editing.part.min(1)];
            let still = typed_in(ui, half, view.zoom, editing);
            if still == Typed::Left {
                return false;
            }
            if still == Typed::Still && !tab {
                return true;
            }
            let mut now = *xy;
            if let Some(n) = fields::read_number(&editing.typed) {
                now[editing.part.min(1)] = n;
            }
            done.given = Some((end, Given::Place(now)));
            // Tab, or Enter in the first, goes on to the second.
            let clicked = ui.input(|i| i.pointer.any_pressed());
            if editing.part == 0 && !clicked {
                *editing = Editing {
                    part: 1,
                    ..Editing::new(editing.what, draw::number(xy[1]))
                };
                return true;
            }
            false
        }
        Held::Colour(rgba) => {
            let mut now = *rgba;
            let id = ui.id().with("graph colour");
            let at = corner(
                area,
                room.left_bottom() + vec2(0.0, 4.0),
                vec2(230.0, 260.0),
            );
            let popup = egui::Area::new(id)
                .order(egui::Order::Foreground)
                .fixed_pos(at)
                .show(ui.ctx(), |ui| {
                    egui::Frame::menu(ui.style())
                        .show(ui, |ui| super::colour_picker::picker(ui, id, &mut now))
                        .inner
                });
            if popup.inner {
                done.given = Some((end, Given::Colour(now)));
            }
            !closed(ui, &popup.response, editing.first)
        }
        Held::Choice(..) => {
            let choices = (graph.choices)(end);
            choose(ui, area, room, end, &choices, editing, done)
        }
    }
}

/// Whether a pop-up is to close: Esc, or a press elsewhere.
fn closed(ui: &Ui, popup: &egui::Response, first: bool) -> bool {
    let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let away = ui.input(|i| i.pointer.any_pressed()) && !popup.contains_pointer();
    escape || (away && !first)
}

/// The list of a slot's choices, open under its box; whether it stays open.
fn choose(
    ui: &mut Ui,
    area: Rect,
    room: Rect,
    end: End,
    choices: &[super::graph::Choice],
    editing: &mut Editing,
    done: &mut Done,
) -> bool {
    let shown: Vec<usize> = (0..choices.len())
        .filter(|&n| fields::matches(&choices[n].label, &editing.typed))
        .collect();
    let none = egui::Modifiers::NONE;
    let (up, down, enter) = ui.input_mut(|i| {
        (
            i.consume_key(none, egui::Key::ArrowUp),
            i.consume_key(none, egui::Key::ArrowDown),
            i.consume_key(none, egui::Key::Enter),
        )
    });
    let count = shown.len();
    if count > 0 {
        if down {
            editing.chosen = (editing.chosen + 1) % count;
        }
        if up {
            editing.chosen = (editing.chosen + count - 1) % count;
        }
    }
    editing.chosen = editing.chosen.min(count.saturating_sub(1));
    let mut taken = enter.then(|| shown.get(editing.chosen).copied()).flatten();
    let long = choices.len() > fields::HANDFUL;
    let width = room.width().max(150.0);
    let high = (count.max(1) as f32 * size::SEARCH_ROW_H).min(size::SEARCH_LIST_H)
        + if long { size::FIELD_H + size::GAP } else { 0.0 }
        + 2.0 * size::MENU_PAD;
    let under = room.left_bottom() + vec2(0.0, 3.0);
    let mut at = corner(area, under, vec2(width + 2.0 * size::MENU_PAD, high));
    if at.y < under.y && at.y + high > room.top() {
        at.y = (room.top() - 3.0 - high).max(area.top());
    }
    let popup = egui::Area::new(ui.id().with("graph choices"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ui.ctx(), |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_width(width);
                if long {
                    let field =
                        fields::text_box(ui, "Find", &mut editing.typed, "Find…", f32::INFINITY);
                    if editing.first {
                        field.request_focus();
                    }
                    if field.changed() {
                        editing.chosen = 0;
                    }
                    ui.add_space(size::GAP);
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::vertical()
                    .max_height(size::SEARCH_LIST_H)
                    .show(ui, |ui| {
                        if shown.is_empty() {
                            let words = if choices.is_empty() {
                                "There are none in this game yet."
                            } else {
                                "Nothing matches."
                            };
                            widgets::label(ui, words, text::row(), colour::TEXT_META);
                        }
                        for (row, &n) in shown.iter().enumerate() {
                            let choice = &choices[n];
                            let offer = Offer {
                                label: choice.label.clone(),
                                tint: choice.dot,
                                ..Offer::default()
                            };
                            let on = row == editing.chosen;
                            let response = offer_row(ui, &offer, &choice.detail, on);
                            #[cfg(test)]
                            super::test_window::note(
                                &response,
                                &format!("choice {}", choice.label),
                            );
                            if on && (up || down) {
                                response.scroll_to_me(None);
                            }
                            if response.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                                editing.chosen = row;
                            }
                            if response.clicked() {
                                taken = Some(n);
                            }
                        }
                    });
            });
        });
    if let Some(n) = taken {
        done.given = Some((end, Given::Pick(n)));
        return false;
    }
    !closed(ui, &popup.response, editing.first)
}

/// How typing in a box stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Typed {
    Still,
    /// Enter, or a press elsewhere.
    Kept,
    /// Esc.
    Left,
}

/// A line to type on over `room`, as big as the graph is zoomed.
fn typed_in(ui: &mut Ui, room: Rect, zoom: f32, editing: &mut Editing) -> Typed {
    let none = egui::Modifiers::NONE;
    let (enter, escape) = ui.input_mut(|i| {
        (
            i.consume_key(none, egui::Key::Enter),
            i.consume_key(none, egui::Key::Escape),
        )
    });
    if escape {
        return Typed::Left;
    }
    let area = egui::Area::new(ui.id().with("graph box"))
        .order(egui::Order::Foreground)
        .fixed_pos(room.min)
        .show(ui.ctx(), |ui| {
            let (rect, _) = ui.allocate_exact_size(room.size(), egui::Sense::click());
            ui.painter().rect(
                rect,
                egui::CornerRadius::same(size::radius::CONTROL),
                colour::FIELD,
                egui::Stroke::new(1.5, colour::ACCENT),
                egui::StrokeKind::Inside,
            );
            let mut inner = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect.shrink2(vec2(7.0 * zoom.min(1.4), 0.0)))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            let font = egui::FontId::proportional((11.5 * zoom).max(9.0));
            let field = fields::bare_line(&mut inner, "Node's box", &mut editing.typed, "", font);
            if editing.first {
                fields::choose_all(ui, &field, &editing.typed);
            }
        });
    let away = ui.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer();
    if enter || (away && !editing.first) {
        Typed::Kept
    } else {
        Typed::Still
    }
}
