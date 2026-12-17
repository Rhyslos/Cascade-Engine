//! The ribbon under the tab bar: groups of buttons side by side, each
//! with its label underneath and a line after it, and the Play group
//! pushed to the right end. A group holds large buttons (an icon over a
//! word) and small rows (an icon and a word, two or three stacked).

use super::icons::{self, Icon};
use super::theme::{colour, size, text};
use super::widgets::{width_of, words};
use eframe::egui::{
    Align2, CornerRadius, Rect, Response, Sense, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2,
};

/// A small button showing only `icon`, found and pointed at as `name`
/// (Undo, Redo). Faint while `ui` is disabled.
pub(crate) fn icon_row(ui: &mut Ui, icon: Icon, name: &str) -> Response {
    let side = size::RIBBON_ROW_H + 2.0;
    let (rect, response) = ui.allocate_exact_size(vec2(side, size::RIBBON_ROW_H), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, name));
    if ui.is_rect_visible(rect) {
        let ink = if !enabled {
            colour::TEXT_FAINT
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(size::radius::SMALL), colour::HOVER);
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_BODY
        };
        let spot = Rect::from_center_size(
            rect.center(),
            vec2(size::RIBBON_ROW_ICON, size::RIBBON_ROW_ICON),
        );
        icons::icon(ui.painter(), spot, icon, ink);
    }
    response
}

/// A thin upright line between two parts of the one-row ribbon.
pub(crate) fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(
            size::RIBBON_GROUP_PAD * 2.0 + size::LINE,
            size::RIBBON_ROW_H,
        ),
        Sense::hover(),
    );
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(size::LINE, colour::LINE),
    );
}

/// A part's name in the one-row ribbon, quiet, before its buttons
/// (Create).
pub(crate) fn part_name(ui: &mut Ui, name: &str) {
    let width = width_of(ui, name, text::ribbon_label()) + size::GAP;
    let (rect, _) = ui.allocate_exact_size(vec2(width, size::RIBBON_ROW_H), Sense::hover());
    words(
        ui,
        rect,
        Align2::LEFT_CENTER,
        name,
        text::ribbon_label(),
        colour::TEXT_META,
    );
}

/// A small row: `icon` and `label`, for a few stacked in a column.
/// Faint while `ui` is disabled.
pub(crate) fn row(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let width = 2.0 * size::RIBBON_ROW_PAD
        + size::RIBBON_ROW_ICON
        + size::GAP
        + width_of(ui, label, text::ribbon_button());
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::RIBBON_ROW_H), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let ink = if !enabled {
            colour::TEXT_FAINT
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(size::radius::SMALL), colour::HOVER);
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_BODY
        };
        let spot = Rect::from_center_size(
            pos2(
                rect.left() + size::RIBBON_ROW_PAD + size::RIBBON_ROW_ICON / 2.0,
                rect.center().y,
            ),
            vec2(size::RIBBON_ROW_ICON, size::RIBBON_ROW_ICON),
        );
        icons::icon(ui.painter(), spot, icon, ink);
        let room = Rect::from_min_max(pos2(spot.right() + size::GAP, rect.top()), rect.max);
        words(
            ui,
            room,
            Align2::LEFT_CENTER,
            label,
            text::ribbon_button(),
            ink,
        );
    }
    response
}

/// A ribbon button that opens a menu: `label` and a small down arrow after
/// it (File, at the ribbon's left end). Lit while its menu is open.
pub(crate) fn menu_row(ui: &mut Ui, label: &str, open: bool) -> Response {
    let arrow = size::FOLD_ICON;
    let width =
        2.0 * size::RIBBON_ROW_PAD + width_of(ui, label, text::ribbon_button()) + size::GAP + arrow;
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::RIBBON_ROW_H), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let lit = open || response.hovered();
        if lit {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(size::radius::SMALL), colour::HOVER);
        }
        let ink = if lit {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_BODY
        };
        let room = rect.shrink2(vec2(size::RIBBON_ROW_PAD, 0.0));
        words(
            ui,
            room,
            Align2::LEFT_CENTER,
            label,
            text::ribbon_button(),
            ink,
        );
        let spot = Rect::from_center_size(
            pos2(room.right() - arrow / 2.0, rect.center().y),
            vec2(arrow, arrow),
        );
        icons::icon(ui.painter(), spot, Icon::ChevronDown, ink);
    }
    response
}

/// One cell of a [`cell_bar`]: its icon, its word (if any), whether it
/// can be pressed, and its name on hover.
pub(crate) struct Cell<'a> {
    pub(crate) icon: Icon,
    pub(crate) word: Option<&'a str>,
    pub(crate) enabled: bool,
    pub(crate) hint: &'a str,
}

/// A bar filling the ribbon's band over a column (Properties'), top to
/// bottom, as wide as the column: `cells` side by side in equal parts, a
/// thin line between each and one on its left.
/// The cell pressed, if any.
pub(crate) fn cell_bar(
    ui: &mut Ui,
    band: Rect,
    over: eframe::egui::Rangef,
    cells: &[Cell<'_>],
) -> Option<usize> {
    let bar = Rect::from_x_y_ranges(over, band.y_range());
    let painter = ui.painter_at(bar.expand(1.0));
    painter.rect_filled(bar, 0.0, colour::PANEL);
    let mut pressed = None;
    let width = bar.width() / cells.len().max(1) as f32;
    for (n, cell) in cells.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(bar.left() + n as f32 * width, bar.top()),
            vec2(width, bar.height()),
        );
        let sense = if cell.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, ui.id().with(("cell", cell.hint)), sense);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, cell.enabled, cell.hint));
        if cell.enabled && response.hovered() {
            painter.rect_filled(rect, 0.0, colour::HOVER);
        }
        let ink = if !cell.enabled {
            colour::TEXT_FAINT
        } else if response.hovered() {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_PRIMARY
        };
        let font = text::row();
        let words_w = cell
            .word
            .map_or(0.0, |w| width_of(ui, w, font.clone()) + 4.0);
        let left = rect.center().x - (size::ICON_SMALL + words_w) / 2.0;
        let spot = Rect::from_center_size(
            pos2(left + size::ICON_SMALL / 2.0, rect.center().y),
            vec2(size::ICON_SMALL, size::ICON_SMALL),
        );
        icons::icon(&painter, spot, cell.icon, ink);
        if let Some(word) = cell.word {
            painter.text(
                pos2(spot.right() + 4.0, rect.center().y),
                Align2::LEFT_CENTER,
                word,
                font,
                ink,
            );
        }
        if n > 0 {
            painter.vline(
                rect.left() - 0.5,
                rect.y_range(),
                Stroke::new(size::LINE, colour::LINE),
            );
        }
        #[cfg(test)]
        super::test_window::note(&response, cell.hint);
        if response.clicked() {
            pressed = Some(n);
        }
        response.on_hover_text(cell.hint);
    }
    ui.painter().vline(
        over.min - 0.5,
        band.y_range(),
        Stroke::new(size::LINE, colour::LINE),
    );
    pressed
}

/// A compact row of the ribbon with a checkbox: its box and `label`,
/// clickable as one, as Solis's grid group's rows. An empty box keeps an
/// outline that shows.
pub(crate) fn check_row(ui: &mut Ui, label: &str, on: &mut bool) -> Response {
    let font = text::ribbon_label();
    let width = size::RIBBON_CHECK + size::GAP * 1.5 + width_of(ui, label, font.clone());
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(width, size::RIBBON_ROW_H), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let enabled = ui.is_enabled();
    let checked = *on;
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, checked, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let mark = Rect::from_min_size(
            pos2(rect.left(), rect.center().y - size::RIBBON_CHECK / 2.0),
            vec2(size::RIBBON_CHECK, size::RIBBON_CHECK),
        );
        let radius = CornerRadius::same(size::radius::SMALL - 1);
        if checked {
            painter.rect_filled(mark, radius, colour::ACCENT);
            icons::icon(painter, mark.shrink(1.0), Icon::Check, colour::ON_ACCENT);
        } else {
            let edge = if response.hovered() {
                colour::TEXT_BODY
            } else {
                colour::TEXT_META
            };
            painter.rect_stroke(
                mark,
                radius,
                Stroke::new(size::LINE, edge),
                eframe::egui::StrokeKind::Inside,
            );
        }
        super::widgets::focus_ring(ui, mark.expand(2.0), &response, radius);
        let ink = if !enabled {
            colour::TEXT_FAINT
        } else if response.hovered() {
            colour::TEXT_PRIMARY
        } else {
            colour::TEXT_BODY
        };
        painter.text(
            pos2(mark.right() + size::GAP * 1.5, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            ink,
        );
    }
    response
}
