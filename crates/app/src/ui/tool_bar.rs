//! A tool bar floating over the view: a row of square buttons, each an
//! icon with its key in a corner, the one in hand lit with the accent.
//! The transform tools sit in one at the view's foot, and the painting
//! tools in another just above it while a tile map is picked.

use super::icons::{self, Icon};
use super::theme::{colour, size, text};
use super::widgets;
use eframe::egui::{self, Align2, Rect, Sense, Stroke, pos2, vec2};

/// One button of a tool bar.
pub(crate) struct ToolButton<'a> {
    pub(crate) icon: Icon,
    /// Its name, said when pointed at and found by.
    pub(crate) name: &'a str,
    /// Its key, written in its corner, if it has one.
    pub(crate) key: Option<egui::Key>,
    /// Whether it's the tool in hand.
    pub(crate) on: bool,
}

/// How wide and high a bar of `count` buttons is.
pub(crate) fn bar_size(count: usize) -> egui::Vec2 {
    let count = count as f32;
    vec2(
        count * size::TOOL_BUTTON + (count - 1.0).max(0.0) * size::TOOL_GAP + 2.0 * size::TOOL_PAD,
        size::TOOL_BUTTON + 2.0 * size::TOOL_PAD,
    )
}

/// A tool bar of `buttons`, centred across `area` with its foot at
/// `bottom`. Gives its place, which button was clicked, if one was, and
/// each button's response (for a button that opens a menu).
/// Clicks anywhere on the bar are its own, never the view's beneath.
pub(crate) fn tool_bar(
    ui: &mut egui::Ui,
    area: Rect,
    bottom: f32,
    id: &str,
    buttons: &[ToolButton<'_>],
) -> (Rect, Option<usize>, Vec<egui::Response>) {
    let room = bar_size(buttons.len());
    let bar = Rect::from_center_size(pos2(area.center().x, bottom - room.y / 2.0), room);
    bar_at(ui, bar, false, id, buttons)
}

/// A [`tool_bar`] standing up, its top left at `at`: which button was
/// clicked, if one was.
pub(crate) fn tool_column(
    ui: &mut egui::Ui,
    at: egui::Pos2,
    id: &str,
    buttons: &[ToolButton<'_>],
) -> Option<usize> {
    let bar = Rect::from_min_size(at, bar_size(buttons.len()).yx());
    bar_at(ui, bar, true, id, buttons).1
}

fn bar_at(
    ui: &mut egui::Ui,
    bar: Rect,
    down: bool,
    id: &str,
    buttons: &[ToolButton<'_>],
) -> (Rect, Option<usize>, Vec<egui::Response>) {
    ui.painter().rect(
        bar,
        size::radius::CARD,
        colour::TOOL_BAR,
        Stroke::new(size::LINE, colour::STRONG_LINE),
        egui::StrokeKind::Inside,
    );
    // Clicks on the bar between its buttons are its own, not the view's.
    // Taken first: of two places under the pointer, the one taken last
    // gets the click, and that must be the button.
    ui.interact(bar, ui.id().with((id, "bar")), Sense::click_and_drag());
    let mut clicked = None;
    let mut responses = Vec::with_capacity(buttons.len());
    for (n, button) in buttons.iter().enumerate() {
        let along = n as f32 * (size::TOOL_BUTTON + size::TOOL_GAP);
        let along = if down {
            vec2(0.0, along)
        } else {
            vec2(along, 0.0)
        };
        let spot = Rect::from_min_size(
            bar.min + vec2(size::TOOL_PAD, size::TOOL_PAD) + along,
            vec2(size::TOOL_BUTTON, size::TOOL_BUTTON),
        );
        let hint = match button.key {
            Some(key) => format!("{} ({})", button.name, key.name()),
            None => button.name.to_string(),
        };
        let response = ui
            .interact(spot, ui.id().with((id, button.name)), Sense::click())
            .on_hover_text(hint);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, button.on, button.name)
        });
        #[cfg(test)]
        crate::ui::test_window::note(&response, button.name);
        if response.clicked() {
            clicked = Some(n);
        }
        responses.push(response.clone());
        let painter = ui.painter();
        if button.on {
            painter.rect_filled(spot, size::radius::CONTROL, colour::ACCENT);
        } else if response.hovered() {
            painter.rect_filled(spot, size::radius::CONTROL, colour::HOVER);
        }
        let ink = if button.on {
            colour::ON_ACCENT
        } else {
            colour::TEXT_PRIMARY
        };
        icons::icon(
            painter,
            Rect::from_center_size(spot.center(), vec2(size::TOOL_ICON, size::TOOL_ICON)),
            button.icon,
            ink,
        );
        if let Some(key) = button.key {
            painter.text(
                spot.right_bottom() - vec2(2.0, 1.0),
                Align2::RIGHT_BOTTOM,
                key.name(),
                text::tool_key(),
                if button.on {
                    colour::ON_ACCENT
                } else {
                    colour::TEXT_META
                },
            );
        }
    }
    (bar, clicked, responses)
}

/// One button of a [`named_bar`].
pub(crate) struct NamedButton<'a> {
    pub(crate) icon: Option<Icon>,
    pub(crate) name: &'a str,
    /// Its key, written in its corner, if it has one.
    pub(crate) key: Option<egui::Key>,
    /// What it does, said when it's pointed at.
    pub(crate) what: &'a str,
    /// Whether it's the one in hand.
    pub(crate) on: bool,
}

/// A tool bar whose buttons have their names on them, in groups with a line between,
/// centred across `area` with its foot at `bottom`, and room for something `after` wide
/// at its end: its place, that room, and which was clicked, counted through all the
/// groups.
pub(crate) fn named_bar(
    ui: &mut egui::Ui,
    area: Rect,
    bottom: f32,
    id: &str,
    groups: &[&[NamedButton<'_>]],
    after: f32,
) -> (Rect, Rect, Option<usize>) {
    let icon_w = |button: &NamedButton<'_>| match button.icon {
        Some(_) => size::TOOL_ICON + size::GAP,
        None => 0.0,
    };
    let wide = |button: &NamedButton<'_>| {
        let word = widgets::width_of(ui, button.name, text::tab_active());
        (icon_w(button) + word + 2.0 * NAMED_PAD).ceil()
    };
    let all = || groups.iter().flat_map(|group| group.iter());
    let gaps = all().count().saturating_sub(1) as f32 * size::TOOL_GAP;
    let ends = if after > 0.0 {
        2.0 * size::TOOL_PAD + after
    } else {
        0.0
    };
    let lines = groups.len().saturating_sub(1) as f32 * 2.0 * size::TOOL_PAD + ends;
    let room = vec2(
        all().map(&wide).sum::<f32>() + gaps + lines + 2.0 * size::TOOL_PAD,
        size::TOOL_BUTTON + 2.0 * size::TOOL_PAD,
    );
    let widths: Vec<f32> = all().map(&wide).collect();
    let bar = Rect::from_center_size(pos2(area.center().x, bottom - room.y / 2.0), room);
    let edge = Stroke::new(size::LINE, colour::STRONG_LINE);
    let inside = egui::StrokeKind::Inside;
    ui.painter()
        .rect(bar, size::radius::CARD, colour::TOOL_BAR, edge, inside);
    ui.interact(bar, ui.id().with((id, "bar")), Sense::click_and_drag());
    let mut clicked = None;
    let mut x = bar.left() + size::TOOL_PAD;
    let mut n = 0;
    for (which, group) in groups.iter().enumerate() {
        if which > 0 {
            x += size::TOOL_PAD;
            let down = bar.y_range().shrink(2.0 * size::TOOL_PAD);
            ui.painter().vline(x - 0.5 * size::TOOL_GAP, down, edge);
            x += size::TOOL_PAD;
        }
        for button in *group {
            let spot = Rect::from_min_size(
                pos2(x, bar.top() + size::TOOL_PAD),
                vec2(widths[n], size::TOOL_BUTTON),
            );
            let response = ui
                .interact(spot, ui.id().with((id, button.name)), Sense::click())
                .on_hover_text(match button.key {
                    Some(key) => format!("{} ({})", button.what, key.name()),
                    None => button.what.to_string(),
                });
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, button.on, button.name)
            });
            #[cfg(test)]
            crate::ui::test_window::note(&response, button.name);
            if response.clicked() {
                clicked = Some(n);
            }
            let painter = ui.painter();
            let radius = size::radius::CONTROL;
            if button.on {
                let lit = colour::ACCENT.gamma_multiply(0.25);
                let round = Stroke::new(size::LINE, colour::ACCENT);
                painter.rect(spot, radius, lit, round, inside);
            } else if response.hovered() {
                painter.rect_filled(spot, radius, colour::HOVER);
            }
            let ink = colour::TEXT_PRIMARY;
            let mut at = spot.left_center() + vec2(NAMED_PAD, 0.0);
            if let Some(icon) = button.icon {
                let side = egui::Vec2::splat(size::TOOL_ICON);
                let room = Rect::from_center_size(at + vec2(0.5 * side.x, 0.0), side);
                icons::icon(painter, room, icon, ink);
                at.x += icon_w(button);
            }
            painter.text(
                at,
                Align2::LEFT_CENTER,
                button.name,
                text::tab_active(),
                ink,
            );
            if let Some(key) = button.key {
                let at = spot.right_bottom() - vec2(3.0, 1.0);
                let ink = colour::TEXT_META;
                painter.text(at, Align2::RIGHT_BOTTOM, key.name(), text::tool_key(), ink);
            }
            x = spot.right() + size::TOOL_GAP;
            n += 1;
        }
    }
    if after > 0.0 {
        let down = bar.y_range().shrink(2.0 * size::TOOL_PAD);
        let line = x + size::TOOL_PAD - 0.5 * size::TOOL_GAP;
        ui.painter().vline(line, down, edge);
    }
    let inside = bar.shrink(size::TOOL_PAD);
    let end = Rect::from_min_max(pos2(inside.right() - after, inside.top()), inside.max);
    (bar, end, clicked)
}

/// The room at each end of a button with its name on it.
const NAMED_PAD: f32 = 10.0;

/// What the keys do in a view, on one pill at `area`'s foot, its bottom at
/// `bottom`: each a key and what it does. Left out where it hasn't room.
pub(crate) fn key_hints(ui: &egui::Ui, area: Rect, bottom: f32, hints: &[(&str, &str)]) {
    let key_w = |key: &str| widgets::width_of(ui, key, text::mono()) + 2.0 * KEY_PAD;
    let word_w = |word: &str| widgets::width_of(ui, word, text::small());
    let width = hints
        .iter()
        .map(|(key, word)| key_w(key) + size::GAP + word_w(word))
        .sum::<f32>()
        + 2.0 * size::GAP * (hints.len().saturating_sub(1)) as f32
        + 2.0 * size::PILL_PAD;
    if width > area.width() {
        return;
    }
    let middle = pos2(area.center().x, bottom - size::PILL_H / 2.0);
    let pill = Rect::from_center_size(middle, vec2(width, size::PILL_H));
    let painter = ui.painter();
    painter.rect_filled(pill, size::radius::CONTROL, colour::TOOL_BAR);
    let mut x = pill.left() + size::PILL_PAD;
    for (key, word) in hints {
        let cap = Rect::from_min_size(
            pos2(x, pill.top() + KEY_INSET),
            vec2(key_w(key), pill.height() - 2.0 * KEY_INSET),
        );
        painter.rect_filled(cap, size::radius::SMALL, colour::HOVER);
        let ink = colour::TEXT_PRIMARY;
        painter.text(cap.center(), Align2::CENTER_CENTER, key, text::mono(), ink);
        let at = pos2(cap.right() + size::GAP, pill.center().y);
        let ink = colour::TEXT_LABEL;
        painter.text(at, Align2::LEFT_CENTER, word, text::small(), ink);
        x = at.x + word_w(word) + 2.0 * size::GAP;
    }
}

/// The room round a key's name on its cap, and round the cap on its pill.
const KEY_PAD: f32 = 4.0;
const KEY_INSET: f32 = 3.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::{Window, click};

    #[test]
    fn clicking_a_button_on_the_bar_picks_it() {
        let mut window = Window::new();
        let mut picked = None;
        let mut draw = |ui: &mut egui::Ui| {
            let buttons = [
                ToolButton {
                    icon: Icon::Select,
                    name: "Select",
                    key: Some(egui::Key::Q),
                    on: true,
                },
                ToolButton {
                    icon: Icon::Move,
                    name: "Move",
                    key: Some(egui::Key::W),
                    on: false,
                },
            ];
            let area = ui.max_rect();
            let (_, clicked, _) = tool_bar(ui, area, area.bottom() - 10.0, "test bar", &buttons);
            if clicked.is_some() {
                picked = clicked;
            }
        };
        window.frame(vec![], &mut draw);
        let spot = window.find("Move");
        assert!(spot.width() > 0.0);
        click(&mut window, spot.center(), &mut draw);
        assert_eq!(picked, Some(1));
    }
}
