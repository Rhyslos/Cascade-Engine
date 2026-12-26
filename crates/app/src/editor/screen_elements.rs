//! The Screen page's Elements, down the left: a screen's parts, each under
//! the one it sits in, picked, renamed, moved about, copied and taken away.

use super::screen_canvas::pin_ways;
use super::screen_page::{Focus, OpenScreen};
use crate::ui::frame;
use crate::ui::icons::Icon;
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Ui, pos2, vec2};
use game::screens::{self, Element, Screen, Shows};
use game::shapes::Point;
use std::collections::HashMap;

/// How a new part of a kind is made, from its name.
pub(super) type MakePart = fn(&str) -> Element;

/// The kinds of part, as + offers them: their words and how one is made.
pub(super) const KINDS: [(&str, MakePart); 10] = [
    ("Text", Element::text),
    ("Picture", Element::picture),
    ("Bar", Element::bar),
    ("Panel", Element::panel),
    ("Button", Element::button),
    ("Text box", Element::text_box),
    ("Ellipse", Element::ellipse),
    ("Line", Element::line),
    ("List", Element::list),
    ("Pop-up", Element::popup),
];

/// The name a new part of `kind` starts from.
pub(super) fn kind_name(kind: MakePart) -> String {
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
pub(super) fn drop_element(page: &mut OpenScreen, at: usize, onto: Option<usize>) {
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

/// What an element's menu does (its right-click menu, its list row's and
/// its card's ⋯).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    Rename,
    Duplicate,
    Delete,
}

/// An element's menu rows; the one clicked.
pub(super) fn element_menu(ui: &mut Ui) -> Option<Act> {
    ui.set_width(size::FILE_MENU_W);
    let mut act = None;
    if widgets::menu_row(ui, "Rename", "").clicked() {
        act = Some(Act::Rename);
    }
    if widgets::menu_row(ui, "Duplicate", "Ctrl + D").clicked() {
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

/// Does `act` to the element at `at`, and to the others picked with it.
pub(super) fn act_on(page: &mut OpenScreen, at: usize, act: Act) {
    if at >= page.screen.elements.len() {
        return;
    }
    match act {
        Act::Rename => {
            page.picked = Some(at);
            page.typed = None;
            page.focus = Some(Focus::Name);
        }
        Act::Duplicate | Act::Delete => {
            // One of several picked: all of them.
            let several = page.all_picked().contains(&at);
            let names = match several {
                true => page.picked_tops(),
                false => vec![page.screen.elements[at].name.clone()],
            };
            let mut copies = Vec::new();
            for name in names.iter().rev() {
                let Some(at) = page.screen.elements.iter().position(|e| e.name == *name) else {
                    continue;
                };
                match act {
                    Act::Delete => remove_element(page, at),
                    _ => {
                        page.pick(None);
                        duplicate_element(page, at);
                        let copy = page.picked.map(|n| page.screen.elements[n].name.clone());
                        copies.extend(copy);
                    }
                }
            }
            if !copies.is_empty() {
                let place = |name: &String| {
                    let elements = &page.screen.elements;
                    elements.iter().position(|e| e.name == *name)
                };
                let all: Vec<usize> = copies.iter().rev().filter_map(place).collect();
                page.pick_all(&all);
            }
        }
    }
}

/// A copy of the element at `at` and every part in it, each under a free
/// name (`Ticket1` copied is `Ticket2`), the copy a little down and to
/// the right so it doesn't hide the first, sitting where it sits, its
/// parts in it as in the first; the copy is picked. Nothing is copied when
/// the screen hasn't room for them all.
pub(super) fn duplicate_element(page: &mut OpenScreen, at: usize) {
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
                keys: game::screens::Keys::WhileHeld,
                style: Default::default(),
                steps: false,
                player: Default::default(),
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
pub(super) fn remove_element(page: &mut OpenScreen, at: usize) {
    let title = page.screen.elements[at].name.clone();
    let up = page.screen.elements[at].parent.clone();
    for inner in &mut page.screen.elements {
        if inner.parent.as_deref() == Some(title.as_str()) {
            inner.parent.clone_from(&up);
        }
    }
    page.screen.elements.remove(at);
    page.pick(None);
}

/// The icon of what `shows` is.
pub(super) fn kind_icon(shows: &Shows) -> Icon {
    match shows {
        Shows::Text { .. } => Icon::Words,
        Shows::Picture { .. } => Icon::Picture,
        Shows::Bar { .. } => Icon::Sliders,
        Shows::Panel { .. } => Icon::Rectangle,
        Shows::Shape { points, .. } if points.len() <= 2 => Icon::Line,
        Shows::Shape { points, .. } if points.len() == 4 && points.iter().all(Point::bends) => {
            Icon::Ellipse
        }
        Shows::Shape { .. } => Icon::Pen,
        Shows::Button { .. } => Icon::Button,
        Shows::TextBox { .. } => Icon::Pencil,
        Shows::List { .. } => Icon::Lines,
        Shows::Popup { .. } => Icon::Layers,
    }
}

/// What a part's row says at its right: the game's value it shows, or the
/// name game code hears, and whether it's one of those; otherwise its words
/// or where it's pinned.
fn beside(element: &Element) -> (String, bool) {
    let read = |words: &str| {
        let after = words.split_once('{')?.1;
        Some(after.split_once('}')?.0.trim().to_string())
    };
    match &element.shows {
        Shows::Text { words, .. } => match read(words) {
            Some(value) => (value, true),
            None => (screens::plain(words).replace('\n', " "), false),
        },
        Shows::Button { words, heard, .. } => match read(words) {
            Some(value) => (value, true),
            None if !heard.is_empty() => (heard.clone(), true),
            None => (screens::plain(words), false),
        },
        Shows::TextBox { heard, .. } if !heard.is_empty() => (heard.clone(), true),
        Shows::TextBox { hint, .. } => (screens::plain(hint), false),
        Shows::Bar { value, .. } if !value.trim().is_empty() => (value.trim().to_string(), true),
        Shows::List { from, .. } if !from.trim().is_empty() => (from.trim().to_string(), true),
        Shows::List { across, grid, .. } => {
            let way = match (grid, across) {
                (true, _) => "grid",
                (false, true) => "across",
                (false, false) => "down",
            };
            (way.to_string(), false)
        }
        Shows::Shape { points, .. } => (format!("{} points", points.len()), false),
        _ => (element.pin.name().to_lowercase(), false),
    }
}

/// The parts down the left, each under the one it sits in: a row each,
/// folded away with its arrow, a click picking it; the + adds one.
pub(super) fn element_list(ui: &mut Ui, area: Rect, page: &mut OpenScreen) {
    let (head, plus) = frame::column_head_plus(
        ui,
        area,
        "Elements",
        &page.screen.elements.len().to_string(),
        "Add an element",
    );
    let mut wanted = None;
    egui::Popup::menu(&plus).show(|ui| {
        ui.set_width(size::FILE_MENU_W);
        for (word, kind) in KINDS {
            let icon = kind_icon(&kind("").shows);
            if widgets::menu_row_icon(ui, icon, colour::TEXT_LABEL, word, "").clicked() {
                wanted = Some(kind);
                ui.close();
            }
        }
    });
    let foot = Rect::from_min_max(
        pos2(area.left(), area.bottom() - size::COLUMN_HEADER_H),
        area.max,
    );
    let rows = Rect::from_min_max(head.min, pos2(head.right(), foot.top()));
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rows));
    egui::ScrollArea::vertical()
        .id_salt("screen elements")
        .auto_shrink([false, false])
        .show(&mut inside, |ui| element_rows(ui, rows, page));
    ui.painter().hline(
        foot.x_range(),
        foot.top(),
        egui::Stroke::new(size::LINE, colour::LINE),
    );
    widgets::words_cut(
        ui,
        foot.shrink2(vec2(size::ROW_PAD, 0.0)),
        egui::Align2::LEFT_CENTER,
        "Drag one onto another to put it inside",
        text::small(),
        colour::TEXT_META,
    );
    if let Some(kind) = wanted {
        add_element(page, kind(&page.screen.free_name(&kind_name(kind))));
    }
}

/// Puts the new part `element` on the screen: in the panel, list or pop-up
/// picked (a pop-up always on the screen itself), and picks it.
fn add_element(page: &mut OpenScreen, mut element: Element) {
    if page.screen.elements.len() >= screens::MOST_ELEMENTS {
        return;
    }
    let popup = matches!(element.shows, Shows::Popup { .. });
    let holder = page
        .picked
        .and_then(|at| page.screen.elements.get(at))
        .filter(|h| holds(h) && !popup)
        .map(|h| h.name.clone());
    if !popup {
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

/// Whether `at` sits, however deep, in a part folded away.
fn in_a_fold(page: &OpenScreen, at: usize) -> bool {
    let elements = &page.screen.elements;
    page.folded.iter().any(|name| {
        elements
            .iter()
            .position(|e| e.name == *name)
            .is_some_and(|holder| holder != at && holds_part(&page.screen, holder, at))
    })
}

/// The list's rows in `area`: picking, folding, dragging and their menus.
fn element_rows(ui: &mut Ui, area: Rect, page: &mut OpenScreen) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut acted = None;
    let (released, more) = ui.input(|i| (i.pointer.any_released(), i.modifiers.shift));
    let all = page.all_picked();
    let mut dropped: Option<Option<usize>> = None;
    for at in tree_order(&page.screen) {
        if in_a_fold(page, at) {
            continue;
        }
        let element = &page.screen.elements[at];
        let name = element.name.clone();
        let full = page
            .screen
            .elements
            .iter()
            .any(|e| e.parent.as_ref() == Some(&name));
        let folded = full.then(|| page.folded.contains(&name));
        let (words, tied) = beside(element);
        // Where a dragged part would go: into this one if it holds parts,
        // otherwise beside it.
        let next = Rect::from_min_size(
            ui.cursor().min,
            vec2(ui.available_width(), size::TREE_ROW_H),
        );
        let over = page
            .dragged
            .is_some_and(|moving| moving != at && !holds_part(&page.screen, moving, at))
            && ui
                .input(|i| i.pointer.latest_pos())
                .is_some_and(|p| next.contains(p) && area.contains(p));
        let hidden = [(Icon::EyeOff, colour::TEXT_META)];
        let starts_hidden = element.hidden && !matches!(element.shows, Shows::Popup { .. });
        let row = frame::tree_row(
            ui,
            &frame::TreeRow {
                name: &name,
                icon: kind_icon(&element.shows),
                depth: depth(&page.screen, at).min(8),
                fold_room: true,
                folded,
                fold_id: ui.id().with(("fold", &name)),
                picked: all.contains(&at),
                quiet: element.hidden,
                band: None,
                line_above: false,
                drop_here: over,
                marks: if starts_hidden { &hidden } else { &[] },
                count: &words,
                count_ink: if tied {
                    colour::ACCENT
                } else {
                    colour::TEXT_META
                },
                draggable: true,
            },
        );
        if over && released {
            dropped = Some(Some(at));
        }
        if row.fold_clicked && !page.folded.remove(&name) {
            page.folded.insert(name);
        }
        let response = row.response;
        if response.drag_started_by(egui::PointerButton::Primary) {
            page.dragged = Some(at);
            if !all.contains(&at) {
                page.pick(Some(at));
            }
        }
        let clicked = response.clicked() && !row.fold_clicked;
        if clicked && more {
            page.pick_more(at);
        } else if clicked || (response.secondary_clicked() && !all.contains(&at)) {
            page.pick(Some(at));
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
    let rest = Rect::from_min_max(pos2(area.left(), ui.cursor().top()), area.max);
    if page.dragged.is_some()
        && released
        && dropped.is_none()
        && ui
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| rest.contains(p))
    {
        dropped = Some(None);
    }
    if let (Some(moving), Some(onto)) = (page.dragged, dropped) {
        drop_picked(page, moving, onto);
    }
    if released {
        page.dragged = None;
    }
}

/// Drops the part at `moving` onto `onto` ([`drop_element`]), with the others
/// picked with it, in the list's order.
fn drop_picked(page: &mut OpenScreen, moving: usize, onto: Option<usize>) {
    let name_of = |page: &OpenScreen, at: usize| page.screen.elements[at].name.clone();
    let place = |page: &OpenScreen, name: &String| {
        let elements = &page.screen.elements;
        elements.iter().position(|e| e.name == *name)
    };
    let several = page.all_picked();
    let mut names = match several.contains(&moving) {
        true => page.picked_tops(),
        false => vec![name_of(page, moving)],
    };
    names.sort_by_key(|name| place(page, name));
    let picked: Vec<String> = several.iter().map(|at| name_of(page, *at)).collect();
    let onto = onto.map(|at| name_of(page, at));
    // None into another of them.
    let into = onto.as_ref().and_then(|name| place(page, name));
    let taken = names.iter().filter_map(|name| place(page, name));
    if into.is_some_and(|into| taken.clone().any(|at| holds_part(&page.screen, at, into))) {
        return;
    }
    for name in &names {
        if let Some(at) = place(page, name) {
            let onto = onto.as_ref().and_then(|name| place(page, name));
            drop_element(page, at, onto);
        }
    }
    let all: Vec<usize> = picked.iter().filter_map(|name| place(page, name)).collect();
    page.pick_all(&all);
}

/// Whether other parts can sit in `element`: a panel, a list or a pop-up.
pub(super) fn holds(element: &Element) -> bool {
    matches!(
        element.shows,
        Shows::Panel { .. } | Shows::List { .. } | Shows::Popup { .. }
    )
}

/// `screen`'s parts in the order the list shows them: each after the one
/// it sits in, in the file's order; a part sitting in a loop of parts, or
/// in one that isn't there, on the screen.
pub(super) fn tree_order(screen: &Screen) -> Vec<usize> {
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
pub(super) fn depth(screen: &Screen, at: usize) -> usize {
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
pub(super) fn holds_part(screen: &Screen, at: usize, inner: usize) -> bool {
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
