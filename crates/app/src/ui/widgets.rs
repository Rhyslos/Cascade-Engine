//! The interface's shared parts, remade from the earlier engine's: every
//! window uses these, never its own version, so each kind of element looks
//! and behaves the same everywhere. A part comes over when a feature first
//! needs it.

use super::icons::{self, Icon};
use super::theme::{colour, size, text};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2,
};

/// What a button looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A grey fill with a border: for most actions.
    Plain,
    /// The accent's fill: for the one main step of a page.
    Primary,
}

/// A button for an ordinary action.
pub(crate) fn plain(ui: &mut Ui, label: &str) -> Response {
    button(ui, label, Kind::Plain)
}

/// The button for a page's one main step.
pub(crate) fn primary(ui: &mut Ui, label: &str) -> Response {
    button(ui, label, Kind::Primary)
}

/// A plain button that opens a menu: `label` and a small drawn arrow after
/// it (the fonts lack ▾), as Solis's "+ Column ▾".
pub(crate) fn menu_button(ui: &mut Ui, label: &str) -> Response {
    let font = text::tab_active();
    let arrow = size::PILL_ARROW + size::GAP;
    let width = width_of(ui, label, font.clone()) + 2.0 * size::PAGE_BUTTON_PAD + arrow;
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::PAGE_BUTTON_H), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let fill = if response.is_pointer_button_down_on() {
        colour::STRONG_LINE
    } else if response.hovered() {
        colour::PRESSED
    } else {
        colour::LINE
    };
    let radius = CornerRadius::same(size::radius::TAB);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(size::LINE, colour::STRONG_LINE),
        StrokeKind::Inside,
    );
    let ink = colour::TEXT_PRIMARY;
    let room = Rect::from_min_max(rect.min, pos2(rect.right() - arrow, rect.bottom()));
    let shown = painter.text(
        pos2(room.left() + size::PAGE_BUTTON_PAD, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        ink,
    );
    let half = size::PILL_ARROW / 2.0;
    let (x, y) = (shown.right() + size::GAP + half, rect.center().y + 1.0);
    painter.add(Shape::convex_polygon(
        vec![
            pos2(x - half, y - half / 2.0),
            pos2(x + half, y - half / 2.0),
            pos2(x, y + half / 2.0),
        ],
        ink,
        Stroke::NONE,
    ));
    focus_ring(ui, rect, &response, radius);
    #[cfg(test)]
    super::test_window::note(&response, label);
    response
}

/// How wide a plain button saying `label` is.
pub(crate) fn plain_width(ui: &Ui, label: &str) -> f32 {
    width_of(ui, label, text::tab_active()) + 2.0 * size::PAGE_BUTTON_PAD
}

fn button(ui: &mut Ui, label: &str, kind: Kind) -> Response {
    let font = match kind {
        Kind::Plain => text::tab_active(),
        Kind::Primary => text::button_primary(),
    };
    let width = width_of(ui, label, font.clone()) + 2.0 * size::PAGE_BUTTON_PAD;
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::PAGE_BUTTON_H), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (fill, ink) = match kind {
        Kind::Plain if response.is_pointer_button_down_on() => {
            (colour::STRONG_LINE, colour::TEXT_PRIMARY)
        }
        Kind::Plain if response.hovered() => (colour::PRESSED, colour::TEXT_PRIMARY),
        Kind::Plain => (colour::LINE, colour::TEXT_PRIMARY),
        Kind::Primary if response.hovered() => (lifted(colour::ACCENT), colour::ON_ACCENT),
        Kind::Primary => (colour::ACCENT, colour::ON_ACCENT),
    };
    let ink = if ui.is_enabled() {
        ink
    } else {
        colour::TEXT_FAINT
    };
    let radius = CornerRadius::same(size::radius::TAB);
    ui.painter().rect_filled(rect, radius, fill);
    if kind == Kind::Plain {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(size::LINE, colour::STRONG_LINE),
            StrokeKind::Inside,
        );
    }
    focus_ring(ui, rect, &response, radius);
    words(ui, rect, Align2::CENTER_CENTER, label, font, ink);
    #[cfg(test)]
    super::test_window::note(&response, label);
    response
}

/// A tool's button in its own colour `hue`: a tinted fill and edge, its
/// `label`, and its key after it in fainter words (none for ""). `on`
/// fills it more strongly, for a tool that stays up until put down.
/// Greyed when the ui is disabled.
pub(crate) fn hue_button(ui: &mut Ui, label: &str, key: &str, hue: Color32, on: bool) -> Response {
    let font = text::tab_active();
    let key_w = if key.is_empty() {
        0.0
    } else {
        width_of(ui, key, text::small()) + size::GAP
    };
    let label_w = width_of(ui, label, font.clone());
    let width = label_w + key_w + 2.0 * size::PAGE_BUTTON_PAD;
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::PAGE_BUTTON_H), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    #[cfg(test)]
    super::test_window::note(&response, label);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let enabled = ui.is_enabled();
    let share = match (enabled, on, response.hovered()) {
        (false, _, _) => 0.0,
        (true, true, _) => 0.34,
        (true, false, true) => 0.22,
        (true, false, false) => 0.12,
    };
    let fill = super::theme::mix(hue, colour::PANEL, share);
    let edge = if enabled { hue } else { colour::STRONG_LINE };
    let ink = if enabled {
        super::theme::mix(hue, colour::TEXT_EMPHASIS, 0.45)
    } else {
        colour::TEXT_FAINT
    };
    let radius = CornerRadius::same(size::radius::TAB);
    ui.painter().rect_filled(rect, radius, fill);
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(size::LINE, edge),
        StrokeKind::Inside,
    );
    let left = rect.left() + size::PAGE_BUTTON_PAD;
    words(
        ui,
        Rect::from_min_max(pos2(left, rect.top()), pos2(left + label_w, rect.bottom())),
        Align2::LEFT_CENTER,
        label,
        font,
        ink,
    );
    if !key.is_empty() {
        let at = left + label_w + size::GAP;
        words(
            ui,
            Rect::from_min_max(pos2(at, rect.top()), pos2(rect.right(), rect.bottom())),
            Align2::LEFT_CENTER,
            key,
            text::small(),
            if enabled {
                super::theme::mix(hue, colour::TEXT_META, 0.4)
            } else {
                colour::TEXT_FAINT
            },
        );
    }
    focus_ring(ui, rect, &response, radius);
    response
}

/// The accent ring round `rect` while the keyboard is on `response`
/// (moved there with Tab), so it's clear what Enter or Space will press.
pub(crate) fn focus_ring(ui: &Ui, rect: Rect, response: &Response, radius: CornerRadius) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(size::LINE, colour::ACCENT),
            StrokeKind::Inside,
        );
    }
}

/// A filled button's colour under the pointer: a touch lighter.
fn lifted(fill: Color32) -> Color32 {
    let lift = |c: u8| c.saturating_add(((255 - u16::from(c)) * 12 / 100) as u8);
    Color32::from_rgb(lift(fill.r()), lift(fill.g()), lift(fill.b()))
}

/// A row of a menu down the side: an icon and a word, lit while `front`
/// (its page shows) or under the pointer.
pub(crate) fn menu_item(ui: &mut Ui, icon: Icon, label: &str, front: bool) -> Response {
    let wanted = vec2(ui.available_width(), size::MENU_ITEM_H);
    let (rect, response) = ui.allocate_exact_size(wanted, Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, front, label));
    if ui.is_rect_visible(rect) {
        if front || response.hovered() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(size::radius::MENU),
                colour::GROUP_GAP,
            );
        }
        let ink = if front {
            colour::TEXT_EMPHASIS
        } else if response.hovered() {
            colour::TEXT_PRIMARY
        } else if icon == Icon::ChevronLeft {
            // Back to the editor is a shade brighter than the rows under it.
            colour::TEXT_BODY
        } else {
            colour::TEXT_LABEL
        };
        let spot = Rect::from_min_size(
            pos2(
                rect.left() + size::MENU_ITEM_PAD,
                rect.center().y - size::TOOL_ICON / 2.0,
            ),
            vec2(size::TOOL_ICON, size::TOOL_ICON),
        );
        icons::icon(ui.painter(), spot, icon, ink);
        let room = Rect::from_min_max(
            pos2(spot.right() + size::MENU_ITEM_GAP, rect.top()),
            rect.right_bottom(),
        );
        words(ui, room, Align2::LEFT_CENTER, label, text::menu_item(), ink);
    }
    response
}

/// A dropdown menu's row: `label`, and quiet `after` words at its right
/// (its key) if any. Greyed out while the menu's `ui` is disabled.
pub(crate) fn menu_row(ui: &mut Ui, label: &str, after: &str) -> Response {
    menu_row_of(ui, None, label, after)
}

/// A dropdown menu's row with an icon before its `label`, in its own
/// colour (a kind of file's, in the Library's New menu), so rows are told
/// apart at a glance.
pub(crate) fn menu_row_icon(
    ui: &mut Ui,
    icon: Icon,
    ink: Color32,
    label: &str,
    after: &str,
) -> Response {
    menu_row_of(ui, Some((icon, ink)), label, after)
}

/// A menu row with a small `picture` (its texture and size in pixels,
/// fitted into the icon's square) before its label: a choice of picture
/// seen, not only named. With no picture, an empty square keeps the rows
/// lined up.
pub(crate) fn menu_row_picture(
    ui: &mut Ui,
    picture: Option<(egui::TextureId, [u32; 2])>,
    label: &str,
    after: &str,
) -> Response {
    let response = menu_row_of(ui, Some((Icon::Empty, Color32::TRANSPARENT)), label, after);
    if let Some((texture, [w, h])) = picture
        && ui.is_rect_visible(response.rect)
    {
        let room = response.rect.shrink2(vec2(size::MENU_ROW_PAD, 0.0));
        let side = size::ICON_SMALL;
        let spot = Rect::from_min_size(
            pos2(room.left(), room.center().y - side / 2.0),
            vec2(side, side),
        );
        let scale = side / (w.max(h).max(1) as f32);
        let fitted =
            Rect::from_center_size(spot.center(), vec2(w as f32 * scale, h as f32 * scale));
        egui::Image::new((texture, fitted.size()))
            .texture_options(egui::TextureOptions::NEAREST)
            .paint_at(ui, fitted);
    }
    response
}

fn menu_row_of(ui: &mut Ui, icon: Option<(Icon, Color32)>, label: &str, after: &str) -> Response {
    let icon_w = if icon.is_some() {
        size::ICON_SMALL + size::GAP
    } else {
        0.0
    };
    let widest = width_of(ui, label, text::menu_item())
        + icon_w
        + 2.0 * size::MENU_ROW_PAD
        + size::MENU_AFTER_W
        + width_of(ui, after, text::mono());
    let width = ui.available_width().max(widest);
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::MENU_ROW_H), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let lit = ui.is_enabled() && response.hovered();
        if lit {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(size::radius::SMALL), colour::HOVER);
        }
        let ink = if !ui.is_enabled() {
            colour::TEXT_FAINT
        } else if lit {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_PRIMARY
        };
        let room = rect.shrink2(vec2(size::MENU_ROW_PAD, 0.0));
        let mut words_room = room;
        if let Some((icon, tint)) = icon {
            let spot = Rect::from_min_size(
                pos2(room.left(), room.center().y - size::ICON_SMALL / 2.0),
                vec2(size::ICON_SMALL, size::ICON_SMALL),
            );
            let tint = if ui.is_enabled() {
                tint
            } else {
                colour::TEXT_FAINT
            };
            icons::icon(ui.painter(), spot, icon, tint);
            words_room = room.with_min_x(spot.right() + size::GAP);
        }
        words(
            ui,
            words_room,
            Align2::LEFT_CENTER,
            label,
            text::menu_item(),
            ink,
        );
        if !after.is_empty() {
            let quiet = if ui.is_enabled() {
                colour::TEXT_META
            } else {
                colour::TEXT_FAINT
            };
            words(ui, room, Align2::RIGHT_CENTER, after, text::mono(), quiet);
        }
    }
    focus_ring(
        ui,
        response.rect,
        &response,
        CornerRadius::same(size::radius::SMALL),
    );
    #[cfg(test)]
    super::test_window::note(&response, label);
    response
}

/// A line between a dropdown menu's groups of rows.
pub(crate) fn menu_line(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), 2.0 * size::MENU_PAD + size::LINE),
        Sense::hover(),
    );
    ui.painter().hline(
        rect.shrink2(vec2(size::MENU_ROW_PAD, 0.0)).x_range(),
        rect.center().y,
        Stroke::new(size::LINE, colour::LINE),
    );
}

/// A quiet heading over a group of a dropdown menu's rows, lined up with
/// their words.
pub(crate) fn menu_heading(ui: &mut Ui, words_in: &str) {
    let font = text::small();
    let height = ui.fonts_mut(|f| f.row_height(&font)) + 2.0 * size::MENU_PAD;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    words(
        ui,
        rect.shrink2(vec2(size::MENU_ROW_PAD, 0.0)),
        Align2::LEFT_CENTER,
        words_in,
        font,
        colour::TEXT_META,
    );
}

/// A segmented switch: a few choices side by side in a dark well, the
/// chosen one lifted on a lighter fill. `name` tells it from others in the
/// same place. Whether another choice was made.
pub(crate) fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    chosen: &mut T,
    choices: &[(T, &str)],
) -> bool {
    segmented_some(ui, name, chosen, choices, |_| true)
}

/// How wide a [`segmented`] switch of `choices` is.
pub(crate) fn segmented_width<T>(ui: &Ui, choices: &[(T, &str)]) -> f32 {
    let wide = |word: &str| width_of(ui, word, text::segment()) + 2.0 * size::SEGMENT_PAD;
    let all: f32 = choices.iter().map(|(_, word)| wide(word)).sum();
    all + 2.0 * size::SEGMENT_WELL_PAD
}

/// A [`segmented`] switch whose choices `can` say no to are greyed and
/// can't be clicked, kept in their place so nothing moves.
pub(crate) fn segmented_some<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    chosen: &mut T,
    choices: &[(T, &str)],
    can: impl Fn(T) -> bool,
) -> bool {
    let font = text::segment();
    let widths: Vec<f32> = choices
        .iter()
        .map(|(_, word)| width_of(ui, word, font.clone()) + 2.0 * size::SEGMENT_PAD)
        .collect();
    let well = vec2(
        widths.iter().sum::<f32>() + 2.0 * size::SEGMENT_WELL_PAD,
        size::SEGMENT_H + 2.0 * size::SEGMENT_WELL_PAD,
    );
    let (rect, _) = ui.allocate_exact_size(well, Sense::hover());
    let radius = CornerRadius::same(size::radius::TAB);
    ui.painter().rect_filled(rect, radius, colour::APP);
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(size::LINE, colour::LINE),
        StrokeKind::Inside,
    );
    let before = *chosen;
    let mut left = rect.left() + size::SEGMENT_WELL_PAD;
    for (index, ((value, word), width)) in choices.iter().zip(&widths).enumerate() {
        let segment = Rect::from_min_size(
            pos2(left, rect.top() + size::SEGMENT_WELL_PAD),
            vec2(*width, size::SEGMENT_H),
        );
        left += width;
        let open = can(*value);
        let sense = if open { Sense::click() } else { Sense::hover() };
        let response = ui.interact(segment, ui.id().with((name, index)), sense);
        #[cfg(test)]
        crate::ui::test_window::note(&response, &format!("{name}: {word}"));
        if open && response.clicked() {
            *chosen = *value;
        }
        let on = *chosen == *value;
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled() && open, on, *word)
        });
        let ink = if !open && !on {
            colour::TEXT_FAINT
        } else if on {
            ui.painter().rect_filled(
                segment,
                CornerRadius::same(size::radius::SMALL),
                colour::FIELD_BORDER,
            );
            colour::TEXT_EMPHASIS
        } else if response.hovered() {
            colour::TEXT_PRIMARY
        } else {
            colour::TEXT_LABEL
        };
        words(ui, segment, Align2::CENTER_CENTER, word, font.clone(), ink);
    }
    *chosen != before
}

/// A page's heading: its title, the line under it, and `tools` (its
/// buttons) at the right.
pub(crate) fn page_head(ui: &mut Ui, title: &str, subtitle: &str, tools: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = size::GAP;
            label(ui, title, text::page_title(), colour::TEXT_EMPHASIS);
            label(ui, subtitle, text::page_subtitle(), colour::TEXT_META);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
            tools(ui);
        });
    });
}

/// A card: a raised, bordered box holding `add`.
pub(crate) fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(colour::CARD)
        .stroke(Stroke::new(size::LINE, colour::CARD_BORDER))
        .corner_radius(CornerRadius::same(size::radius::CARD))
        .inner_margin(Margin::same(size::CARD_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A table's card: raised and bordered as a card, with no room inside,
/// so its rows reach its edges.
pub(crate) fn table_card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(colour::CARD)
        .stroke(Stroke::new(size::LINE, colour::CARD_BORDER))
        .corner_radius(CornerRadius::same(size::radius::CARD))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Words that can't be selected, in `font` and `ink`.
pub(crate) fn label(ui: &mut Ui, words: &str, font: FontId, ink: Color32) -> Response {
    ui.add(egui::Label::new(RichText::new(words).font(font).color(ink)).selectable(false))
}

/// Quiet words that wrap: a card's or a section's sentence.
pub(crate) fn sentence(ui: &mut Ui, words: &str) {
    ui.add(
        egui::Label::new(
            RichText::new(words)
                .font(text::setting_hint())
                .line_height(Some(11.5 * 1.45))
                .color(colour::TEXT_META),
        )
        .selectable(false)
        .wrap(),
    );
}

/// The logo in its light tile, `side` points square, at `corner`.
pub(crate) fn logo_tile(ui: &Ui, corner: egui::Pos2, side: f32, logo: Option<egui::TextureId>) {
    let tile = Rect::from_min_size(corner, vec2(side, side));
    ui.painter().rect_filled(
        tile,
        CornerRadius::same(size::radius::CONTROL),
        colour::LOGO_TILE,
    );
    if let Some(logo) = logo {
        let inside = tile.shrink(size::LOGO_INSET);
        egui::Image::new((logo, inside.size())).paint_at(ui, inside);
    }
}

/// How wide `words` is in `font`.
pub(crate) fn width_of(ui: &Ui, words: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(words.to_string(), font, Color32::WHITE)
        .size()
        .x
}

/// Paints `words` in `room`, placed by `align`.
pub(crate) fn words(ui: &Ui, room: Rect, align: Align2, words: &str, font: FontId, ink: Color32) {
    let at = align.pos_in_rect(&room);
    ui.painter().text(at, align, words, font, ink);
}

/// `words` painted in `room` like [`words`], but cut with "…" where they
/// would run past its width, so they never draw over what's beside them.
pub(crate) fn words_cut(
    ui: &Ui,
    room: Rect,
    align: Align2,
    words: &str,
    font: FontId,
    ink: Color32,
) {
    words_cut_by(ui.painter(), room, align, words, font, ink);
}

/// [`words_cut`] by a `painter` that keeps to a part of the window.
pub(crate) fn words_cut_by(
    painter: &egui::Painter,
    room: Rect,
    align: Align2,
    words: &str,
    font: FontId,
    ink: Color32,
) {
    if room.width() <= 0.0 {
        return;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(words.to_string(), font, ink);
    job.wrap = egui::text::TextWrapping {
        max_width: room.width(),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = painter.layout_job(job);
    let at = align.align_size_within_rect(galley.size(), room).min;
    painter.galley(at, galley, ink);
}

/// A pop-up's card: the ribbon's grey, a strong line round it, rounded as
/// a card, with the dialog's room inside. Every pop-up uses it.
pub(crate) fn dialog_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(colour::RIBBON)
        .stroke(egui::Stroke::new(size::LINE, colour::STRONG_LINE))
        .corner_radius(egui::CornerRadius::same(size::radius::CARD))
        .inner_margin(egui::Margin::same(size::DIALOG_PAD as i8))
}

/// How wide a view pill with `words` (and a menu's arrow, if `menu`) is.
pub(crate) fn pill_width(ui: &Ui, words: &str, menu: bool) -> f32 {
    let arrow = if menu {
        size::PILL_ARROW + size::GAP
    } else {
        0.0
    };
    width_of(ui, words, text::small()) + 2.0 * size::PILL_PAD + arrow
}

/// `words` in the room left, shortened with "…" when they don't fit,
/// the whole of them shown on hover: the one rule for words that may be
/// too long.
pub(crate) fn shortened(ui: &mut Ui, words: &str, font: FontId, ink: Color32) -> Response {
    ui.add(
        egui::Label::new(egui::RichText::new(words).font(font).color(ink))
            .truncate()
            .selectable(false),
    )
}

/// A pill floating on the view, as Solis's: `words` on a dark plate with
/// no edge, a small arrow after them if it opens a `menu`, an accent edge
/// while `on`.
pub(crate) fn pill(ui: &Ui, spot: Rect, words: &str, menu: bool, on: bool, id: &str) -> Response {
    let response = ui.interact(spot, egui::Id::new(id), Sense::click());
    let painter = ui.painter();
    let radius = CornerRadius::same(size::radius::CONTROL);
    let fill = if response.hovered() {
        colour::PRESSED
    } else {
        colour::PILL
    };
    painter.rect_filled(spot, radius, fill);
    if on {
        painter.rect_stroke(
            spot,
            radius,
            egui::Stroke::new(size::LINE, colour::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    let ink = if on {
        colour::TEXT_PRIMARY
    } else {
        colour::TEXT_BODY
    };
    let words_at = egui::pos2(spot.left() + size::PILL_PAD, spot.center().y);
    let shown = painter.text(words_at, Align2::LEFT_CENTER, words, text::small(), ink);
    if menu {
        let x = shown.right() + size::GAP + size::PILL_ARROW / 2.0;
        let y = spot.center().y + 1.0;
        let half = size::PILL_ARROW / 2.0;
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(x - half, y - half / 2.0),
                egui::pos2(x + half, y - half / 2.0),
                egui::pos2(x, y + half / 2.0),
            ],
            ink,
            egui::Stroke::NONE,
        ));
    }
    response
}

/// What a keycap is saying.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cap {
    /// A bound key or button.
    Bound,
    /// One that sets off two actions: in the warning's amber.
    Clash,
    /// Waiting for a key to be pressed: the accent, dashed.
    Listening,
}

/// A keycap reading `key`, as the input settings show a binding: a small
/// raised cap, its edge thicker along its foot. With `removable`, a × at
/// its right end takes it away. The cap's response, and whether the ×
/// was clicked.
pub(crate) fn keycap(ui: &mut Ui, key: &str, cap: Cap, removable: bool) -> (Response, bool) {
    let font = text::mono();
    let cross_w = if removable { size::KEYCAP_CROSS } else { 0.0 };
    let width =
        (width_of(ui, key, font.clone()) + 2.0 * size::KEYCAP_PAD + cross_w).max(size::KEYCAP);
    let sense = if removable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::KEYCAP), sense);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), key));
    if !ui.is_rect_visible(rect) {
        return (response, false);
    }
    let round = CornerRadius::same(size::radius::SMALL);
    let (fill, edge, ink) = match cap {
        Cap::Bound => (colour::PRESSED, colour::STRONG_LINE, colour::TEXT_PRIMARY),
        Cap::Clash => (colour::CLASH_FILL, colour::WARNING, colour::WARNING),
        Cap::Listening => (colour::ACTIVE_BUTTON, colour::ACCENT, colour::TEXT_EMPHASIS),
    };
    let painter = ui.painter();
    if cap == Cap::Listening {
        painter.rect_filled(rect, round, fill);
        dashed_outline(ui, rect, edge);
    } else {
        painter.rect_filled(rect, round, edge);
        let face = Rect::from_min_max(
            rect.min + vec2(size::LINE, size::LINE),
            pos2(rect.right() - size::LINE, rect.bottom() - 2.0 * size::LINE),
        );
        painter.rect_filled(face, round, fill);
    }
    let words_room = Rect::from_min_max(rect.min, pos2(rect.right() - cross_w, rect.bottom()));
    words(ui, words_room, Align2::CENTER_CENTER, key, font, ink);
    let mut removed = false;
    if removable {
        let cross = Rect::from_min_max(pos2(rect.right() - cross_w, rect.top()), rect.max);
        let over = response
            .hover_pos()
            .is_some_and(|at| cross.expand(1.0).contains(at));
        let spot = Rect::from_center_size(
            cross.center() - vec2(size::LINE, 0.0),
            vec2(size::KEYCAP_CROSS_ICON, size::KEYCAP_CROSS_ICON),
        );
        let cross_ink = if over {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_META
        };
        icons::icon(ui.painter(), spot, Icon::Close, cross_ink);
        removed = response.clicked() && over;
        if over {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    (response, removed)
}

/// A quiet button with a dashed edge, for adding one more of something:
/// `+ Add binding`.
pub(crate) fn dashed_button(ui: &mut Ui, label: &str) -> Response {
    let font = text::row();
    let width = width_of(ui, label, font.clone()) + 2.0 * size::KEYCAP_PAD;
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::KEYCAP), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let (edge, ink) = if response.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(size::radius::SMALL), colour::HOVER);
            (colour::TEXT_META, colour::TEXT_PRIMARY)
        } else {
            (colour::STRONG_LINE, colour::TEXT_META)
        };
        dashed_outline(ui, rect, edge);
        words(ui, rect, Align2::CENTER_CENTER, label, font, ink);
        focus_ring(ui, rect, &response, CornerRadius::same(size::radius::SMALL));
    }
    response
}

/// A dashed line round `rect`, in `ink`.
fn dashed_outline(ui: &Ui, rect: Rect, ink: Color32) {
    let r = rect.shrink(size::LINE / 2.0);
    let points = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    ui.painter().extend(Shape::dashed_line(
        &points,
        Stroke::new(size::LINE, ink),
        size::DASH,
        size::DASH,
    ));
}

/// A tag's chip: its name on a quiet rounded fill, with a × that takes
/// it off when `removable`. The chip's response, and whether the × was
/// clicked.
pub(crate) fn tag_chip(ui: &mut Ui, name: &str, removable: bool) -> (Response, bool) {
    let font = text::small();
    let cross_w = if removable { size::KEYCAP_CROSS } else { 0.0 };
    let width = width_of(ui, name, font.clone()) + 2.0 * size::KEYCAP_PAD + cross_w;
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::KEYCAP), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    if !ui.is_rect_visible(rect) {
        return (response, false);
    }
    let round = CornerRadius::same(size::radius::CONTROL);
    ui.painter().rect_filled(rect, round, colour::PRESSED);
    let words_room = Rect::from_min_max(rect.min, pos2(rect.right() - cross_w, rect.bottom()));
    words(
        ui,
        words_room,
        Align2::CENTER_CENTER,
        name,
        font,
        colour::TEXT_PRIMARY,
    );
    let mut removed = false;
    if removable {
        let cross = Rect::from_min_max(pos2(rect.right() - cross_w, rect.top()), rect.max);
        let over = response
            .hover_pos()
            .is_some_and(|at| cross.expand(1.0).contains(at));
        let spot = Rect::from_center_size(
            cross.center() - vec2(size::LINE, 0.0),
            vec2(size::KEYCAP_CROSS_ICON, size::KEYCAP_CROSS_ICON),
        );
        let ink = if over {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_META
        };
        icons::icon(ui.painter(), spot, Icon::Close, ink);
        removed = response.clicked() && over;
    }
    (response, removed)
}

/// A search's result row (the command search's, a graph's search for what
/// to join): lit while `chosen`, an `icon` if it has one, its `name`, a
/// `detail` greyed after it, and `right` quietly at the right.
pub(crate) fn result_row(
    ui: &mut Ui,
    icon: Option<Icon>,
    name: &str,
    detail: &str,
    right: &str,
    chosen: bool,
) -> Response {
    let (row, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), size::SEARCH_ROW_H),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, chosen, name));
    let painter = ui.painter();
    if chosen {
        painter.rect_filled(
            row,
            CornerRadius::same(size::radius::CONTROL),
            colour::SELECT_ROW,
        );
    }
    let mut x = row.left() + size::GAP * 2.0;
    if let Some(icon) = icon {
        let spot = Rect::from_min_size(
            pos2(
                row.left() + size::GAP,
                row.center().y - size::ICON_SMALL / 2.0,
            ),
            vec2(size::ICON_SMALL, size::ICON_SMALL),
        );
        icons::icon(painter, spot, icon, colour::TEXT_LABEL);
        x = spot.right() + size::GAP * 2.0;
    }
    let named = painter.text(
        pos2(x, row.center().y),
        Align2::LEFT_CENTER,
        name,
        text::row(),
        colour::TEXT_PRIMARY,
    );
    if !detail.is_empty() {
        painter.text(
            pos2(named.right() + size::GAP * 2.0, row.center().y),
            Align2::LEFT_CENTER,
            detail,
            text::small(),
            colour::TEXT_FAINT,
        );
    }
    if !right.is_empty() {
        painter.text(
            pos2(row.right() - size::GAP, row.center().y),
            Align2::RIGHT_CENTER,
            right,
            text::small(),
            colour::TEXT_META,
        );
    }
    response
}

/// A small rounded badge reading `words`, its left edge at `left`, centred
/// on `middle` down: a quiet mark beside a name ("main"). Its box.
pub(crate) fn badge(ui: &Ui, left: f32, middle: f32, words_in: &str) -> Rect {
    let font = text::small();
    let width = width_of(ui, words_in, font.clone()) + 12.0;
    let rect = Rect::from_min_size(pos2(left, middle - 9.0), vec2(width, 18.0));
    ui.painter().rect_filled(rect, 9.0, colour::SELECT_ROW);
    words(
        ui,
        rect,
        Align2::CENTER_CENTER,
        words_in,
        font,
        colour::TEXT_BODY,
    );
    rect
}

/// A thin bar in `rect` filled `share` of the way (0 to 1) in `ink`, the
/// rest a dark well: how far something has got (a language translated).
pub(crate) fn progress_bar(ui: &Ui, rect: Rect, share: f32, ink: egui::Color32) {
    let share = if share.is_finite() {
        share.clamp(0.0, 1.0)
    } else {
        0.0
    };
    ui.painter().rect_filled(rect, 2.0, colour::FIELD);
    ui.painter().rect_filled(
        rect.with_max_x(rect.left() + rect.width() * share),
        2.0,
        ink,
    );
}

/// Words that wrap and can be clicked, in `ink`: a problem that picks
/// what it's about.
pub(crate) fn clickable_words(ui: &mut Ui, words_in: &str, ink: Color32) -> Response {
    let response = ui.add(
        egui::Label::new(RichText::new(words_in).font(text::row()).color(ink))
            .selectable(false)
            .wrap()
            .sense(Sense::click()),
    );
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

/// How a [`filter_chip`] is coloured while it's on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ChipInk {
    /// Plain words.
    Plain,
    /// Quieter words: on, but with nothing to show.
    Quiet,
    /// In a colour of its own (errors' red, warnings' amber).
    Tint(Color32),
}

/// How wide a [`filter_chip`] reading `label` is.
pub(crate) fn filter_chip_width(ui: &Ui, label: &str) -> f32 {
    size::GAP * 3.0 + size::ICON_SMALL + width_of(ui, label, text::small())
}

/// A chip that shows or hides something, as the Console's levels do: its
/// icon and `label`, lit while `on`, in `ink` while on; outlined under the
/// pointer. `name` is what it does ("Show errors").
pub(crate) fn filter_chip(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    name: &str,
    on: bool,
    ink: ChipInk,
) -> Response {
    let font = text::small();
    let width = filter_chip_width(ui, label);
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::CHIP_H), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let radius = CornerRadius::same(size::radius::CONTROL);
        let (fill, words_ink) = match (on, ink) {
            (false, _) => (colour::FIELD, colour::TEXT_FAINT),
            (true, ChipInk::Plain) => (colour::PRESSED, colour::TEXT_PRIMARY),
            (true, ChipInk::Quiet) => (colour::PRESSED, colour::TEXT_LABEL),
            (true, ChipInk::Tint(tint)) => (tint.gamma_multiply(0.22), tint),
        };
        painter.rect_filled(rect, radius, fill);
        if response.hovered() {
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(size::LINE, colour::TEXT_META),
                egui::StrokeKind::Inside,
            );
        }
        focus_ring(ui, rect, &response, radius);
        let spot = Rect::from_min_size(
            pos2(
                rect.left() + size::GAP,
                rect.center().y - size::ICON_SMALL / 2.0,
            ),
            vec2(size::ICON_SMALL, size::ICON_SMALL),
        );
        icons::icon(painter, spot, icon, words_ink);
        painter.text(
            pos2(spot.right() + size::GAP, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            words_ink,
        );
    }
    response
}

/// Paints `part` of a picture (`size` pixels, as `texture`) inside `room`:
/// stretched to fill it when `fill`, otherwise as large as fits, in whole
/// steps when `whole_steps` and it fits at all (pixel art stays sharp).
/// Where it was painted, and how much it was scaled.
/// Where [`paint_piece`] fits `part` of a picture `size` across into
/// `room` (centred, whole steps bigger while `whole_steps`), and how many
/// screen points a pixel is, without drawing it.
pub(crate) fn fitted_piece(
    room: Rect,
    size: [u32; 2],
    part: [u32; 4],
    whole_steps: bool,
) -> (Rect, f32) {
    let [_, _, w, h] = render::shown_part(Some(part), size);
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let fit = (room.width() / w).min(room.height() / h);
    let fit = if whole_steps && fit >= 1.0 {
        fit.floor()
    } else {
        fit
    };
    (Rect::from_center_size(room.center(), vec2(w, h) * fit), fit)
}

pub(crate) fn paint_piece(
    ui: &Ui,
    room: Rect,
    texture: egui::TextureId,
    size: [u32; 2],
    part: [u32; 4],
    fill: bool,
    whole_steps: bool,
) -> (Rect, f32) {
    paint_piece_facing(ui, room, texture, size, part, fill, whole_steps, false)
}

/// As [`paint_piece`], mirrored when `flipped`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_piece_facing(
    ui: &Ui,
    room: Rect,
    texture: egui::TextureId,
    size: [u32; 2],
    part: [u32; 4],
    fill: bool,
    whole_steps: bool,
    flipped: bool,
) -> (Rect, f32) {
    let [x, y, w, h] = render::shown_part(Some(part), size);
    let (shown, fit) = if fill {
        (room, room.width() / w.max(1) as f32)
    } else {
        fitted_piece(room, size, part, whole_steps)
    };
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let (across, down) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let mut uv = Rect::from_min_max(
        pos2(x as f32 / across, y as f32 / down),
        pos2((x as f32 + w) / across, (y as f32 + h) / down),
    );
    if flipped {
        std::mem::swap(&mut uv.min.x, &mut uv.max.x);
    }
    egui::Image::new((texture, shown.size()))
        .uv(uv)
        .paint_at(ui, shown);
    (shown, fit)
}

/// The back of a picture's or a file's square tile (the Library's files,
/// a clip's frames, a tile map's pieces to paint with): a raised square,
/// lighter under the pointer, lit with the accent's edge while `chosen`.
pub(crate) fn tile_back(ui: &Ui, rect: Rect, chosen: bool, pointed: bool) {
    let round = CornerRadius::same(size::radius::TAB);
    let fill = if chosen {
        colour::SELECT_ROW
    } else if pointed {
        colour::PRESSED
    } else {
        colour::HOVER
    };
    ui.painter().rect_filled(rect, round, fill);
    if chosen {
        ui.painter().rect_stroke(
            rect,
            round,
            Stroke::new(2.0, colour::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
}

/// A card that sums something up and picks it when clicked (an effect's
/// parts, down its column): its `title`, then a row for each of `rows`
/// (a quiet label, then its value), outlined in the accent while
/// `picked`. Its response, and the room inside it (for a picture the page
/// draws on it, such as a colour ramp under the title).
pub(crate) fn summary_card(
    ui: &mut Ui,
    title: &str,
    rows: &[(&str, &str)],
    picked: bool,
) -> (Response, Rect) {
    let height = size::FIELD_H + rows.len() as f32 * 18.0 + size::GAP;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, picked, title));
    let edge = if picked {
        Stroke::new(size::LINE * 2.0, colour::ACCENT)
    } else if response.hovered() {
        Stroke::new(size::LINE, colour::STRONG_LINE)
    } else {
        Stroke::new(size::LINE, colour::CARD_BORDER)
    };
    ui.painter().rect(
        rect,
        size::radius::CONTROL,
        colour::CARD,
        edge,
        egui::StrokeKind::Inside,
    );
    let room = rect.shrink2(vec2(size::GAP * 1.5, size::GAP / 2.0));
    words(
        ui,
        Rect::from_min_size(room.min, vec2(room.width(), size::FIELD_H - 4.0)),
        Align2::LEFT_CENTER,
        title,
        text::card_title(),
        colour::TEXT_PRIMARY,
    );
    for (n, (label, value)) in rows.iter().enumerate() {
        let y = room.top() + size::FIELD_H - 4.0 + n as f32 * 18.0;
        let line = Rect::from_min_size(pos2(room.left(), y), vec2(room.width(), 18.0));
        words(
            ui,
            line,
            Align2::LEFT_CENTER,
            label,
            text::small(),
            colour::TEXT_LABEL,
        );
        let value_room = Rect::from_min_max(pos2(room.left() + 80.0, y), line.max);
        words(
            ui,
            value_room,
            Align2::LEFT_CENTER,
            value,
            text::mono(),
            colour::TEXT_BODY,
        );
    }
    (response, room)
}

/// An empty square tile `side` across with a + in it, dashed as the
/// dashed button is: adds one more to a row of tiles (a clip's frames).
/// `name` is what it adds ("Add a frame"), said under the pointer.
pub(crate) fn add_tile(ui: &mut Ui, side: f32, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    let (edge, ink) = if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(size::radius::TAB), colour::HOVER);
        (colour::TEXT_META, colour::TEXT_PRIMARY)
    } else {
        (colour::STRONG_LINE, colour::TEXT_META)
    };
    dashed_outline(ui, rect, edge);
    let spot = Rect::from_center_size(rect.center(), vec2(size::ICON_SMALL, size::ICON_SMALL));
    icons::icon(ui.painter(), spot, Icon::Plus, ink);
    focus_ring(ui, rect, &response, CornerRadius::same(size::radius::TAB));
    response.on_hover_text(name)
}

/// A template to start from, in a row of them (New entity's): a square
/// `width` across with its `icon` in the middle, lit with the accent's edge
/// while `chosen`, and its `name` under it. `dashed` edges one that starts
/// empty, as the design draws a blank template.
pub(crate) fn template_tile(
    ui: &mut Ui,
    width: f32,
    icon: Icon,
    name: &str,
    chosen: bool,
    dashed: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, size::TEMPLATE_TILE_H + size::TEMPLATE_WORDS_H),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, chosen, name));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let picture = Rect::from_min_size(rect.min, vec2(width, size::TEMPLATE_TILE_H));
    tile_back(ui, picture, chosen, response.hovered());
    if dashed && !chosen {
        dashed_outline(ui, picture, colour::STRONG_LINE);
    }
    let ink = if chosen || response.hovered() {
        colour::TEXT_EMPHASIS
    } else {
        colour::TEXT_META
    };
    let spot = Rect::from_center_size(
        picture.center(),
        vec2(size::LIBRARY_ICON, size::LIBRARY_ICON),
    );
    icons::icon(ui.painter(), spot, icon, ink);
    let under = Rect::from_min_max(pos2(rect.left(), picture.bottom()), rect.max);
    words_cut(
        ui,
        under,
        Align2::CENTER_CENTER,
        name,
        text::small(),
        if chosen {
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_PRIMARY
        },
    );
    focus_ring(
        ui,
        picture,
        &response,
        CornerRadius::same(size::radius::TAB),
    );
    response
}

/// One row of a [`result_list`]: an icon if it has one, its name, a detail
/// greyed after it, and words at its right.
pub(crate) struct Result<'a> {
    pub(crate) icon: Option<Icon>,
    pub(crate) name: &'a str,
    pub(crate) detail: &'a str,
    pub(crate) right: &'a str,
}

/// A pop-up's list that scrolls once it's higher than `most_high`. A pop-up
/// keeps the room it last needed, so without this one that got small never
/// grew back.
pub(crate) fn popup_list(most_high: f32) -> egui::ScrollArea {
    egui::ScrollArea::vertical()
        .max_height(most_high)
        .min_scrolled_height(most_high)
}

/// A search's results under its box, `most_high` at most before it
/// scrolls: a [`result_row`] each, the `chosen` one lit; the pointer
/// chooses only as it moves, so one resting over the list leaves the
/// first chosen. With none, `nothing` quietly. The place of the one
/// clicked.
pub(crate) fn result_list(
    ui: &mut Ui,
    results: &[Result<'_>],
    chosen: &mut usize,
    most_high: f32,
    nothing: &str,
) -> Option<usize> {
    ui.spacing_mut().item_spacing.y = 0.0;
    if results.is_empty() {
        label(ui, nothing, text::row(), colour::TEXT_META);
        return None;
    }
    let mut clicked = None;
    popup_list(most_high).show(ui, |ui| {
        for (n, found) in results.iter().enumerate() {
            let response = result_row(
                ui,
                found.icon,
                found.name,
                found.detail,
                found.right,
                n == *chosen,
            );
            let moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
            if response.hovered() && moved {
                *chosen = n;
            }
            if response.clicked() {
                clicked = Some(n);
            }
        }
    });
    clicked
}

/// What the person did in a [`name_dialog`] this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameAnswer {
    /// Still typing, or nothing yet.
    Typing,
    /// Make it with the name typed.
    Make,
    /// Leave it: nothing is made.
    Cancel,
}

/// A small window asking for a new thing's name before it's made: its
/// `icon` in its colour and `title` ("New code file"), a box holding
/// `typed` (all of it chosen on the `first` frame, so typing replaces it),
/// `note` quietly under it (what will be made) or `why` in red when the
/// name can't be used, and Cancel and Make (Make greyed while there's a
/// `why`). Enter makes it, Escape or a click outside leaves it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn name_dialog(
    ctx: &egui::Context,
    id: &str,
    icon: Icon,
    ink: Color32,
    title: &str,
    typed: &mut String,
    first: bool,
    note: &str,
    why: Option<&str>,
) -> NameAnswer {
    let head = DialogHead {
        id,
        icon,
        ink,
        title,
        width: size::NEW_PROJECT_W,
    };
    name_dialog_with(ctx, &head, |_| {}, typed, first, note, why)
}

/// A [`name_dialog_with`]'s window: its id, its title with its icon in its
/// colour, and its width.
pub(crate) struct DialogHead<'a> {
    pub(crate) id: &'a str,
    pub(crate) icon: Icon,
    pub(crate) ink: Color32,
    pub(crate) title: &'a str,
    pub(crate) width: f32,
}

/// A [`name_dialog`] with more over the name: `above` draws it under the
/// title (New entity's templates to start from), and the name's box gets
/// its own heading.
pub(crate) fn name_dialog_with(
    ctx: &egui::Context,
    head: &DialogHead<'_>,
    mut above: impl FnMut(&mut Ui),
    typed: &mut String,
    first: bool,
    note: &str,
    why: Option<&str>,
) -> NameAnswer {
    let mut answer = NameAnswer::Typing;
    let modal = egui::Modal::new(egui::Id::new(head.id))
        .frame(dialog_frame())
        .show(ctx, |ui| {
            ui.set_width(head.width);
            ui.spacing_mut().item_spacing.y = size::GAP;
            ui.horizontal(|ui| {
                let (spot, _) = ui
                    .allocate_exact_size(vec2(size::ICON_SMALL, size::ICON_SMALL), Sense::hover());
                icons::icon(ui.painter(), spot, head.icon, head.ink);
                label(ui, head.title, text::card_name(), colour::TEXT_EMPHASIS);
            });
            let before = ui.min_rect().bottom();
            above(ui);
            if ui.min_rect().bottom() > before + 1.0 {
                ui.add_space(size::GAP);
                label(ui, "Name", text::small(), colour::TEXT_META);
            }
            // Keys typed as the window opens, before its box has the keys,
            // start the name instead of being lost.
            let early: String = if first {
                ui.input(|i| {
                    i.events
                        .iter()
                        .filter_map(|e| match e {
                            egui::Event::Text(t) => Some(t.as_str()),
                            _ => None,
                        })
                        .collect()
                })
            } else {
                String::new()
            };
            let field = super::fields::text_box(ui, "Name", typed, "Name", f32::INFINITY);
            if first && early.is_empty() {
                super::fields::choose_all(ui, &field, typed);
            } else if first {
                *typed = early;
                super::fields::cursor_at_end(ui, &field, typed);
            }
            match why {
                Some(why) => super::fields::tip_line_in(ui, why, colour::ERROR_TEXT),
                None => super::fields::tip_line_in(ui, note, colour::TEXT_META),
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if enter && why.is_none() {
                answer = NameAnswer::Make;
            }
            ui.add_space(size::GAP);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                if ui
                    .add_enabled_ui(why.is_none(), |ui| primary(ui, "Make"))
                    .inner
                    .clicked()
                {
                    answer = NameAnswer::Make;
                }
                if plain(ui, "Cancel").clicked() {
                    answer = NameAnswer::Cancel;
                }
            });
        });
    if modal.should_close() && answer == NameAnswer::Typing {
        answer = NameAnswer::Cancel;
    }
    answer
}

/// Whether Delete (or Backspace) was pressed on its own this frame while
/// nothing is being typed in: a page's key to take away what's picked.
pub(crate) fn delete_pressed(ui: &Ui) -> bool {
    !ui.ctx().text_edit_focused()
        && ui.input(|i| {
            i.modifiers.is_none()
                && (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
        })
}

/// Whether `key` was pressed on its own this frame: by the modifiers held
/// with that very press, not as they are at the frame's end. Ctrl + S
/// pressed and let go within a frame is a save, never an S as well.
pub(crate) fn pressed_alone(input: &egui::InputState, key: egui::Key) -> bool {
    input.events.iter().any(|event| {
        matches!(
            event,
            egui::Event::Key {
                key: k,
                pressed: true,
                modifiers,
                ..
            } if *k == key && modifiers.is_none()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_window::Window;

    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn a_key_counts_alone_by_the_modifiers_held_with_its_own_press() {
        let mut window = Window::new();
        let alone = std::cell::Cell::new(false);
        let mut draw = |ui: &mut Ui| {
            alone.set(ui.input(|i| pressed_alone(i, egui::Key::S)));
        };
        window.frame(vec![key(egui::Key::S, egui::Modifiers::NONE)], &mut draw);
        assert!(alone.get());
        // Ctrl + S pressed and let go within one frame: the frame ends with
        // no modifiers held, but the S was Ctrl's.
        window.frame(vec![key(egui::Key::S, egui::Modifiers::COMMAND)], &mut draw);
        assert!(!alone.get());
        window.frame(vec![], &mut draw);
        assert!(!alone.get());
    }
}
